use super::*;

fn args(s: &[&str]) -> Vec<String> {
    s.iter().map(|a| (*a).to_owned()).collect()
}

#[test]
fn list_parses_and_anything_else_is_a_usage_error_that_shows_the_usage() {
    assert_eq!(
        parse(&args(&["notes", "--list"])),
        Ok(Command::List {
            wiki: "notes".to_owned()
        })
    );
    for bad in [&[][..], &["--list"], &["notes"], &["notes", "--bogus"]] {
        let Err(Usage(why)) = parse(&args(bad)) else {
            panic!("{bad:?} was understood");
        };
        assert!(why.contains("usage: inklkunn"), "{why}");
    }
}

// ---- against a real prikk, a real key store and a real SQLite store ----

mod real {
    use inklkunn_prikk::{Point, Storage};
    use inklkunn_store::access::Role;
    use inklkunn_store::governance::Actor as GovernanceActor;
    use inklkunn_store::{
        Account, AccountId, AccountStore, DisplayName, GovernanceStore, HiddenItem, HiddenItemKind,
        HiddenParts, ReasonCategory, Slug, TombstoneAct, TombstoneActId, TombstoneEvent,
        TombstoneEventId, WikiStore,
    };

    use crate::admin::tests::world::{World, all_files, world};

    /// A wiki with one hidden revision: the root change, its content and summary and author.
    fn hidden(w: &World) -> (String, String) {
        let (status, _, err) = w.cli(&["wiki", "create", "notes", "--name", "Notes"]);
        assert_eq!(status, 0, "{err}");
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let repo = w.layout().repo_dir(&record.id);
        let root = w
            .storage
            .history(&repo, &Point::View(record.default_view.clone()), None)
            .unwrap()
            .blocks
            .last()
            .unwrap()
            .block_id
            .clone();
        let mona = AccountId::new();
        w.store
            .add_account(&Account {
                id: mona.clone(),
                display_name: DisplayName::new("Mona").unwrap(),
                local: None,
                created_at: 1,
                disabled: false,
            })
            .unwrap();
        let act = TombstoneActId::new();
        w.store
            .record_tombstone_event(&TombstoneEvent {
                id: TombstoneEventId::new(),
                wiki: record.id,
                at: 1_700_000_100,
                act: TombstoneAct::Hide,
                act_id: act.clone(),
                item: HiddenItem {
                    kind: HiddenItemKind::PageRevision,
                    id: root.clone(),
                    reference: None,
                },
                parts: HiddenParts {
                    content: true,
                    summary: true,
                    author: false,
                },
                category: Some(ReasonCategory::PersonalData),
                note: None,
                affected: None,
                by: GovernanceActor {
                    account: mona,
                    rung: Role::Maintainer,
                },
                policy_block: None,
                of_event: None,
                appeal: None,
                declined_transition: None,
            })
            .unwrap();
        (act.to_string(), root)
    }

    fn store_bytes(w: &World) -> Vec<(std::path::PathBuf, Vec<u8>)> {
        all_files(&w.settings.data_dir)
            .into_iter()
            .filter(|(p, _)| p.to_string_lossy().contains("store.sqlite"))
            .collect()
    }

    #[test]
    fn list_prints_each_act_in_force_with_its_fields_and_never_a_content_a_path_or_a_name() {
        let Some(w) = world("rm-list") else { return };
        let (act, root) = hidden(&w);
        let (status, out, err) = w.cli(&["wiki", "remove", "notes", "--list"]);
        assert_eq!(status, 0, "{err}");
        assert!(out.contains("1 hide act(s) in force"), "{out}");
        for needed in [
            act.as_str(),
            root.as_str(),
            "personal-data",
            "content, summary",
            "appeal none",
        ] {
            assert!(out.contains(needed), "{needed}: {out}");
        }
        for never in ["Welcome", "pages/", ".md"] {
            assert!(!out.contains(never), "{never}: {out}");
        }
    }

    #[test]
    fn plan_writes_nothing_and_says_what_is_not_reached_first_and_ends_with_a_digest_the_run_needs()
    {
        let Some(w) = world("rm-plan") else { return };
        let (act, _) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let repo = w.layout().repo_dir(&record.id);
        let (repo_before, store_before) = (all_files(&repo), store_bytes(&w));
        let (status, out, err) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        assert_eq!(status, 0, "{err}\n{out}");
        assert_eq!(
            all_files(&repo),
            repo_before,
            "the repository is byte-equal"
        );
        assert_eq!(store_bytes(&w), store_before, "the store is byte-equal");
        assert!(out.find("does not reach") < out.find("Acts named"), "{out}");
        let token = out
            .lines()
            .find_map(|l| l.strip_prefix("plan digest: "))
            .unwrap_or_else(|| panic!("{out}"));
        let (key, mac) = token.split_once('.').expect("key.digest");
        assert_eq!((key.len(), mac.len()), (32, 64));
        for never in ["Welcome", "pages/", "Home.md"] {
            assert!(!out.contains(never), "{never}: {out}");
        }
        // Two plans never print the same key.
        let (_, again, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        assert_ne!(out, again);
    }

    #[test]
    fn a_plan_that_refuses_says_why_exits_nonzero_and_prints_no_digest() {
        let Some(w) = world("rm-plan-refused") else {
            return;
        };
        let (_, _) = hidden(&w);
        let unknown = TombstoneActId::new().to_string();
        let (status, out, err) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &unknown]);
        assert_ne!(status, 0);
        assert!(
            out.contains("is not in this wiki's moderation log"),
            "{out}"
        );
        assert!(out.contains("There is no digest"), "{out}");
        assert!(!out.contains("plan digest:"), "{out}");
        assert!(err.contains("refused"), "{err}");
    }
}
