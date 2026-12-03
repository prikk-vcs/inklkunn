#![allow(clippy::expect_used, clippy::unwrap_used)]
//! RFC 012 D-5 – D-8 end to end, on the real server over a real prikk: **what the log holds** (criterion 7: the capture test), **what
//! `/-/health` and `inklkunn status` say** with a wiki's keys gone (criteria 5 and 6), **a prikk under the floor and a flagged wiki** on the real server, and **the status file** the running server writes.
//! Every test needs prikk and prints `skipping: prikk not on PATH` without it.

use inklkunn_store::ActStore;

use super::api::{API, api, json_field};
use super::knowledge::signed_into_history;
use super::*;

/// What a person typed, what a page said and what prikk answered: planted, so that a search of the log can find them.
const MARK_PAGE: &str = "PLANTEDPAGETEXT7";
const MARK_COMMENT: &str = "PLANTEDCOMMENT7";
const MARK_NAME: &str = "PLANTEDNAME7";
const MARK_EMAIL: &str = "planted7@example.test";
const MARK_PATH: &str = "PLANTEDPATH7";
const MARK_QUERY: &str = "PLANTEDQUERY7";
const MARK_SIGNATURE: &str = "PLANTEDSIG7";
const MARK_PRIKK: &str = "PLANTEDPRIKKPATH7";

/// A `prikk` that is the real one until the test makes `<dir>/fail` exist, and then answers every call but `--version` with a
/// refusal that names a planted path (a failing prikk call over a path; prikk's own message is the operator's, and never a log's).
fn failing_on_demand(world: &mut World) -> PathBuf {
    let flag = world.tmp.0.join("fail");
    let wrapper = world.tmp.0.join("prikk-wrapper");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nif [ \"$1\" != \"--version\" ] && [ -e '{}' ]; then echo 'error: precondition not met: /srv/wikis/{MARK_PRIKK}/secret' >&2; exit 1; fi\nexec '{}' \"$@\"\n",
            flag.display(),
            world.settings.prikk.to_string_lossy()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    world.settings.prikk = wrapper.into_os_string();
    flag
}

/// The lines of the log: every one is logfmt of this server's own, and none holds a line break.
fn well_formed(lines: &[String]) {
    for line in lines {
        assert!(line.starts_with("level="), "{line}");
        assert!(
            line.contains(" event="),
            "a line with no event of its own: {line}"
        );
        assert!(
            !line.contains(['\n', '\r']),
            "a line that is more than one: {line:?}"
        );
    }
}

/// Criterion 7. The end-to-end flow runs with a log capture: a page, a comment, a name, an email address, a path, a signed-address-shaped
/// query and a failing prikk call over a planted path. **It fails on any planted marker in any line**, and on an address, a host or a
/// session.
#[test]
fn nothing_planted_in_a_page_a_name_an_address_a_path_a_query_or_a_prikk_message_reaches_the_log() {
    let Some(mut world) = World::new("logs") else {
        return;
    };
    let fail = failing_on_demand(&mut world);
    let running = Running::start(&world);
    let mut maya = join(
        &world,
        &running,
        "maya",
        "PLANTEDNAME7 Maintainer",
        Role::Maintainer,
    );
    let mut noor = join(
        &world,
        &running,
        "noor",
        "Noor PLANTEDNAME7",
        Role::Contributor,
    );
    // A proposal whose text, summary and comment carry the markers; reviewed and accepted through the pages.
    let id = propose_edit(&mut noor, "Help", MARK_EMAIL, |text| {
        format!("{text}\n\n{MARK_PAGE} in a paragraph of its own.\n")
    });
    assert_eq!(comment(&mut noor, &id, MARK_COMMENT).status, 303);
    let page = maya.browser.get(&proposal_page(&id));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(&id)));
    form.set("body", MARK_COMMENT);
    assert_eq!(
        maya.browser.submit(&form, Some(("op", "approve"))).status,
        303
    );
    let shown = maya.browser.get(&proposal_page(&id));
    let accept = form_to(&shown, &format!("{}/accept", proposal_page(&id)));
    signed_into_history(&maya.browser.submit(&accept, None));
    // A sign-in that fails, by an email address typed as the name; an address that is no page; the content origin asked for a file
    // with a signed-address-shaped query; the API asked with a planted path and query.
    let mut stranger = running.browser();
    let sign_in_page = stranger.get("/-/sign-in");
    let mut attempt = form_to(&sign_in_page, "/-/sign-in");
    attempt.set("login", MARK_EMAIL).set("password", "wrong");
    let refused = stranger.submit(&attempt, None);
    assert_ne!(refused.status, 303, "{}", refused.body);
    assert_eq!(stranger.get(&format!("/handbook/{MARK_PATH}")).status, 404);
    // (Both origins are one listener; the content origin is the one the `Host` names.)
    let on_content = wire(
        running.port,
        "GET",
        &format!("/handbook/-/file/{MARK_PATH}/x.png?sig={MARK_SIGNATURE}&exp=1700000000"),
        &[(
            "Host".to_owned(),
            format!("localhost:{}", running.content_port),
        )],
        b"",
    );
    assert_eq!(on_content.status, 404, "{}", on_content.body);
    let token = running
        .services
        .auth
        .clone()
        .expect("sign-in is served")
        .issue_token(
            &world.account_of("maya"),
            Scope::Read,
            "script",
            3600,
            now(),
        )
        .unwrap()
        .secret
        .as_str()
        .to_owned();
    let planted_api = api(
        &running,
        "GET",
        &format!("{API}/pages/{MARK_PATH}?q={MARK_QUERY}"),
        Some(&token),
        None,
        None,
    );
    // (The API refuses a parameter it does not know, with the parameter's name and never its value.)
    assert_ne!(planted_api.status, 200, "{}", planted_api.body);
    let planted_page = api(
        &running,
        "GET",
        &format!("{API}/pages/{MARK_PATH}"),
        Some(&token),
        None,
        None,
    );
    assert_eq!(planted_page.status, 404, "{}", planted_page.body);
    // prikk fails, over a path it names: a page, a history, the changes, the pages' list and a proposal's page are each read again.
    std::fs::write(&fail, b"").unwrap();
    for path in [
        "/handbook/-/changes",
        "/handbook/-/history/Help",
        "/handbook/Help",
        "/handbook/-/search?q=PLANTEDQUERY7",
    ] {
        let _ = stranger.get(path);
    }
    let _ = api(
        &running,
        "GET",
        &format!("{API}/changes"),
        Some(&token),
        None,
        None,
    );
    let _ = api(
        &running,
        "GET",
        &format!("{API}/pages/Help"),
        Some(&token),
        None,
        None,
    );
    std::fs::remove_file(&fail).unwrap();
    let lines = running.log.lock().unwrap().clone();
    let _ = running.stop();

    well_formed(&lines);
    let everything = lines.join("\n");
    // The test saw what it plants: requests, and a failing read of prikk, by kind.
    assert!(
        lines
            .iter()
            .filter(|l| l.starts_with("level=info event=request "))
            .count()
            >= 20,
        "{everything}"
    );
    assert!(
        lines.iter().any(|l| l.contains("kind=prikk.refused")),
        "no failing prikk call was logged by its kind: {everything}"
    );
    // ... and none of what it planted is in a line.
    for planted in [
        MARK_PAGE,
        MARK_COMMENT,
        MARK_NAME,
        MARK_EMAIL,
        "example.test",
        MARK_PATH,
        MARK_QUERY,
        MARK_SIGNATURE,
        MARK_PRIKK,
        "precondition not met",
        "/srv/",
        "sig=",
        "exp=1700000000",
        // The addresses and the hosts of the requests, and the people's sign-in names and their sessions.
        "127.0.0.1",
        "localhost",
        "maya",
        "noor",
        "Help",
        "handbook",
        "__Host-",
    ] {
        assert!(
            !everything.contains(planted),
            "{planted} is in the log:\n{everything}"
        );
    }
    // A request is its method and its route's declared pattern, with the placeholders as declared (N-16).
    assert!(
        everything.contains("method=GET route=/{slug}/{title}")
            || everything.contains("method=GET route=/{slug}/{*title}"),
        "no page route among: {everything}"
    );
}

/// The status file: written by the running server at once, read by `inklkunn status` with its age, and gone when the server stops.
#[test]
fn the_running_server_writes_its_counters_and_status_reads_them_and_a_clean_stop_removes_the_file()
{
    let Some(world) = World::new("status-file") else {
        return;
    };
    let before = inklkunn_prikk::counters::counts();
    let running = Running::start(&world);
    let file = world.settings.data_dir.join("status.json");
    // Some traffic that asks prikk, so that the counters have something to say; the file is rewritten every ten seconds.
    let mut visitor = running.browser();
    assert_eq!(visitor.get("/handbook/Help").status, 200);
    until_seeing(
        "the status file with a count of prikk's calls",
        || match crate::status::file::read(&world.settings.data_dir) {
            Ok(Some(s)) if s.counters.prikk_calls > before.calls => Ok(()),
            other => Err(format!("{other:?}")),
        },
    );
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let (status, out, err) = world.cli(&["status"]);
    assert_eq!(status, 0, "{err}");
    assert!(out.contains("server: counters written "), "{out}");
    assert!(out.contains("prikk calls "), "{out}");
    assert!(out.contains("wiki handbook ("), "{out}");
    assert!(out.contains("  key records: present"), "{out}");
    assert!(out.contains("  verification: verified"), "{out}");
    let _ = running.stop();
    assert!(!file.exists(), "a clean stop removes the status file");
    // The same command after the stop says there is no server's file, and shows no count.
    let (status, out, _) = world.cli(&["status"]);
    assert_eq!(status, 0);
    assert!(
        out.contains("server: no counters. The server is not running"),
        "{out}"
    );
    assert!(!out.contains("prikk calls"), "{out}");
}

/// Criteria 5 and 6 with one wiki's key records gone: `/-/health` is `degraded` with `200` (the server serves its other wikis), `status`
/// says it in the operator's sentence, the log says it once, and a person who asks for a change gets the contributor's.
#[test]
fn a_wiki_whose_keys_are_gone_is_degraded_with_200_named_to_the_operator_and_refused_in_the_contributors_words()
 {
    let Some(world) = World::new("keys-gone") else {
        return;
    };
    let running = Running::start(&world);
    let mut maya = join(
        &world,
        &running,
        "maya",
        "Maya Maintainer",
        Role::Maintainer,
    );
    let mut noor = join(
        &world,
        &running,
        "noor",
        "Noor Contributor",
        Role::Contributor,
    );
    let health = |running: &Running| wire(running.port, "GET", "/-/health", &[], b"");
    let first = health(&running);
    assert_eq!(
        (first.status, first.body.as_str()),
        (200, "ok\n"),
        "{}",
        first.head
    );
    // A proposal, approved: only its acceptance needs the keys.
    let id = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    let page = maya.browser.get(&proposal_page(&id));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(&id)));
    form.set("body", "Read.");
    assert_eq!(
        maya.browser.submit(&form, Some(("op", "approve"))).status,
        303
    );
    let blocks = world.blocks();
    // The wiki's key records are lost.
    let record = world
        .settings
        .key_dir
        .join(format!("{}.key.json", world.wiki.id));
    let kept = std::fs::read(&record).unwrap();
    std::fs::remove_file(&record).unwrap();
    // `/-/health` follows within its interval (ten seconds): `degraded`, and still `200`, with no wiki, no path and no count in it.
    until_seeing("health to say degraded", || {
        let now = health(&running);
        if (now.status, now.body.as_str()) == (200, "degraded\n") {
            Ok(())
        } else {
            Err(format!("{} {}", now.status, now.body))
        }
    });
    let degraded = health(&running);
    assert_eq!(degraded.body, "degraded\n");
    assert!(!degraded.head.contains("handbook"));
    // The operator is told, by `status` and by the log, in the sentence of the RFC.
    let (status, out, err) = world.cli(&["status"]);
    assert_eq!(status, 0, "{err}");
    assert!(
        out.contains(
            "key records: MISSING. the key records of wiki handbook are missing: restore the key directory from a backup (KEYS.md); re-keying is not available yet"
        ),
        "{out}"
    );
    let said: Vec<String> = running
        .log
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l.contains("event=keys.missing"))
        .cloned()
        .collect();
    assert_eq!(said.len(), 1, "once: {said:?}");
    assert!(
        said.first()
            .unwrap()
            .contains(&format!("wiki={}", world.wiki.id))
            && said
                .first()
                .unwrap()
                .contains("re-keying is not available yet"),
        "{said:?}"
    );
    // The person who asks for a change is told in the contributor's words, on the page, on the page that makes a view, and in the API;
    // nothing is written, and none of the operator's words is shown.
    let sentence = "This wiki cannot take changes until the person who runs it restores its keys";
    let shown = maya.browser.get(&proposal_page(&id));
    let accept = form_to(&shown, &format!("{}/accept", proposal_page(&id)));
    let refused = maya.browser.submit(&accept, None);
    assert_eq!(refused.status, 503, "{}\n{}", refused.head, refused.body);
    assert!(refused.body.contains(sentence), "{}", refused.body);
    assert!(
        !refused.body.contains("KEYS.md") && !refused.body.contains("re-keying"),
        "{}",
        refused.body
    );
    let views = maya.browser.get("/handbook/-/views/new");
    let mut new_view = form_to(&views, "/handbook/-/views/new");
    new_view
        .set("name", "reading")
        .check("kind", "interpretation")
        .set("from", "main");
    let no_view = maya.browser.submit(&new_view, None);
    assert_eq!(no_view.status, 503, "{}\n{}", no_view.head, no_view.body);
    assert!(no_view.body.contains(sentence), "{}", no_view.body);
    let token = running
        .services
        .auth
        .clone()
        .expect("sign-in is served")
        .issue_token(
            &world.account_of("maya"),
            Scope::Accept,
            "script",
            3600,
            now(),
        )
        .unwrap()
        .secret
        .as_str()
        .to_owned();
    let tag = api(
        &running,
        "GET",
        &format!("{API}/proposals/{id}"),
        Some(&token),
        None,
        None,
    )
    .header("etag")
    .expect("an ETag");
    let scripted = api(
        &running,
        "POST",
        &format!("{API}/proposals/{id}/acceptances"),
        Some(&token),
        Some(&tag),
        Some("{}"),
    );
    assert_eq!(scripted.status, 503, "{}\n{}", scripted.head, scripted.body);
    assert_eq!(
        json_field(&scripted.body, "reason").as_deref(),
        Some("keys-missing"),
        "{}",
        scripted.body
    );
    // N-15: only the operator mends it, so it does not say to ask again.
    assert!(
        scripted.header("retry-after").is_none(),
        "{}",
        scripted.head
    );
    // N-14: an account that may not accept is told what a sound wiki tells it, not that this one lost its keys.
    let noor_token = running
        .services
        .auth
        .clone()
        .expect("sign-in is served")
        .issue_token(
            &world.account_of("noor"),
            Scope::Accept,
            "script",
            3600,
            now(),
        )
        .unwrap()
        .secret
        .as_str()
        .to_owned();
    let not_allowed = |running: &Running| {
        api(
            running,
            "POST",
            &format!("{API}/proposals/{id}/acceptances"),
            Some(&noor_token),
            Some(&tag),
            Some("{}"),
        )
    };
    let without_keys = not_allowed(&running);
    assert_eq!(
        without_keys.status, 403,
        "{}\n{}",
        without_keys.head, without_keys.body
    );
    assert!(
        !without_keys.body.contains("keys-missing") && !without_keys.body.contains(sentence),
        "{}",
        without_keys.body
    );
    assert!(
        json_field(&scripted.body, "detail").is_some_and(|d| d.starts_with(sentence)),
        "{}",
        scripted.body
    );
    assert_eq!(world.blocks(), blocks, "nothing was written");
    // Reads and proposals go on as before.
    assert_eq!(noor.browser.get("/handbook/Help").status, 200);
    // The records are back (restored while the server runs): the health follows within its interval, and the acceptance is signed.
    std::fs::write(&record, kept).unwrap();
    std::fs::set_permissions(&record, std::fs::Permissions::from_mode(0o600)).unwrap();
    until_seeing("health to say ok again", || {
        let now = health(&running);
        if (now.status, now.body.as_str()) == (200, "ok\n") {
            Ok(())
        } else {
            Err(format!("{} {}", now.status, now.body))
        }
    });
    // The account that may not accept hears the same on the sound wiki as it did without the keys.
    let sound = not_allowed(&running);
    assert_eq!(
        (sound.status, sound.body.as_str()),
        (without_keys.status, without_keys.body.as_str()),
        "the same answer with the keys back"
    );
    let shown = maya.browser.get(&proposal_page(&id));
    let accept = form_to(&shown, &format!("{}/accept", proposal_page(&id)));
    signed_into_history(&maya.browser.submit(&accept, None));
    let _ = running.stop();
}

/// A `prikk` that is the real one until the test makes `<dir>/old` exist, and then answers `--version` as a release under the floor
/// (`prikk 0.50.0`) and every other call as the real one does: the binary the health check asks is the real one's, and its version
/// is the only thing that changes.
fn under_the_floor_on_demand(world: &mut World) -> PathBuf {
    let flag = world.tmp.0.join("old");
    let wrapper = world.tmp.0.join("prikk-old-version");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ] && [ -e '{}' ]; then echo 'prikk 0.50.0'; exit 0; fi\nexec '{}' \"$@\"\n",
            flag.display(),
            world.settings.prikk.to_string_lossy()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    world.settings.prikk = wrapper.into_os_string();
    flag
}

/// Criterion 5 (`503`) and criterion 6 (a flagged wiki) on the real server over a real prikk, and the line between them: **a prikk under
/// the floor makes the server `degraded` with `503`; a flagged wiki makes `status` say so and does not touch `/-/health`** (D-5).
///
/// The wrapper answers `--version` as a release under the floor while its flag file exists, and as the real prikk otherwise: the
/// server's start-up probe runs with no flag. The health check is made at most every ten seconds, so each answer after a change is
/// waited for by asking again, and **every answer waited for is a check made after the change** (the first request of a check is
/// the one that makes it; the kept answer is at most ten seconds old, and the wait is for a different one).
///
/// The store not answering is not shown here (it cannot be done to a running server without breaking it): the probe's own test
/// `each_check_has_its_answer_and_the_body_is_the_one_word` holds that answer.
#[test]
fn a_server_whose_prikk_falls_under_the_floor_is_degraded_with_503_and_a_flagged_wiki_is_named_by_status()
 {
    let Some(mut world) = World::new("under-the-floor") else {
        return;
    };
    let old_version = under_the_floor_on_demand(&mut world);
    let running = Running::start(&world);
    let health = |running: &Running| wire(running.port, "GET", "/-/health", &[], b"");
    let said = |what: &str, running: &Running, status: u16, body: &str| {
        until_seeing(what, || {
            let now = health(running);
            if (now.status, now.body.as_str()) == (status, body) {
                Ok(())
            } else {
                Err(format!("{} {}", now.status, now.body))
            }
        });
    };

    // ---- a sound server: ok, and status says its wiki is verified and not flagged
    let first = health(&running);
    assert_eq!(
        (first.status, first.body.as_str()),
        (200, "ok\n"),
        "{}",
        first.head
    );
    let (status, out, err) = world.cli(&["status"]);
    assert_eq!(status, 0, "{err}");
    assert!(out.contains("wiki handbook ("), "{out}");
    assert!(out.contains("  verification: verified"), "{out}");
    assert!(out.contains("  flagged: no"), "{out}");

    // ---- the wiki is flagged (its last check failed): status says so and what to read
    world
        .store
        .set_verification(
            &world.wiki.id,
            inklkunn_store::Verification {
                state: inklkunn_store::VerificationState::Failed,
                at: Some(now()),
            },
        )
        .unwrap();
    let (status, out, err) = world.cli(&["status"]);
    assert_eq!(status, 0, "{err}");
    assert!(out.contains("  verification: failed"), "{out}");
    assert!(
        out.contains("  flagged: yes: the last check failed; `inklkunn wiki recover handbook --plan` and docs/RECOVERY.md say what to do"),
        "{out}"
    );

    // ---- and the wiki flagged for recovery (a change committed and not sealed): RECOVERY.md's words, which come before the check's
    assert!(
        world
            .store
            .set_recovery_flag(&inklkunn_store::RecoveryFlag {
                wiki: world.wiki.id.clone(),
                reason: inklkunn_store::RecoveryReason::Queued,
                act: None,
                since: now(),
            })
            .unwrap()
    );
    let (status, out, err) = world.cli(&["status"]);
    assert_eq!(status, 0, "{err}");
    assert!(
        out.contains("  flagged: yes: needs recovery: a change was committed and not sealed (a patch is queued); `inklkunn wiki recover handbook --plan` says what it would do (docs/RECOVERY.md)"),
        "{out}"
    );

    // ---- prikk falls under the floor: `503 degraded`, and the head and the body name no wiki, no path and no count
    std::fs::write(&old_version, b"").unwrap();
    said(
        "health to say degraded with 503",
        &running,
        503,
        "degraded\n",
    );
    let degraded = health(&running);
    assert_eq!(degraded.body, "degraded\n");
    for word in ["handbook", "0.50", "wikis"] {
        assert!(
            !degraded.head.contains(word) && !degraded.body.contains(word),
            "{word} in {}\n{}",
            degraded.head,
            degraded.body
        );
    }
    // The server answers its readers all the same: only the answer to a monitor changed.
    assert_eq!(running.browser().get("/handbook/Help").status, 200);

    // ---- prikk is back at its version: `200 ok` again **with the wiki still flagged for recovery**: the check that said so was made
    //      after the flag, and a flagged wiki is no degraded server
    std::fs::remove_file(&old_version).unwrap();
    said("health to say ok again", &running, 200, "ok\n");
    let (status, out, err) = world.cli(&["status"]);
    assert_eq!(status, 0, "{err}");
    assert!(out.contains("  flagged: yes: needs recovery"), "{out}");
    let _ = running.stop();
}
