#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;
use std::ffi::OsString;

use super::*;

fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let map: HashMap<String, OsString> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), OsString::from(v)))
        .collect();
    move |k| map.get(k).cloned()
}

#[test]
fn the_required_settings_and_the_defaults() {
    let s = Settings::load(
        env(&[
            ("INKLKUNN_DATA_DIR", "/var/lib/inklkunn"),
            ("INKLKUNN_SECRET_FILE", "/run/secrets/inklkunn"),
        ]),
        false,
    )
    .unwrap();
    assert_eq!(s.key_dir, PathBuf::from("/var/lib/inklkunn/keys"));
    assert_eq!(s.seed_dir, PathBuf::from("/dev/shm/inklkunn"));
    assert_eq!(s.prikk, OsString::from("prikk"));
    assert_eq!(
        s.store_path(),
        PathBuf::from("/var/lib/inklkunn/store.sqlite")
    );
    assert_eq!(s.wikis_root(), PathBuf::from("/var/lib/inklkunn/wikis"));
    assert!(!s.dev_unconfined);
}

#[test]
fn every_setting_can_be_overridden() {
    let s = Settings::load(
        env(&[
            ("INKLKUNN_DATA_DIR", "/data"),
            ("INKLKUNN_SECRET_FILE", "/secret"),
            ("INKLKUNN_KEY_DIR", "/keys"),
            ("INKLKUNN_SEED_DIR", "/run/seeds"),
            ("INKLKUNN_PRIKK", "/opt/prikk/bin/prikk"),
        ]),
        true,
    )
    .unwrap();
    assert_eq!(
        (s.key_dir, s.seed_dir, s.prikk, s.dev_unconfined),
        (
            PathBuf::from("/keys"),
            PathBuf::from("/run/seeds"),
            OsString::from("/opt/prikk/bin/prikk"),
            true
        )
    );
}

#[test]
fn a_refusal_names_the_setting_and_what_is_wanted() {
    let base = [
        ("INKLKUNN_DATA_DIR", "/data"),
        ("INKLKUNN_SECRET_FILE", "/secret"),
    ];
    let with = |extra: (&str, &str)| {
        let mut all = base.to_vec();
        all.push(extra);
        Settings::load(env(&all), false).unwrap_err().0
    };
    let none = Settings::load(env(&[]), false).unwrap_err().0;
    assert!(
        none.contains("INKLKUNN_DATA_DIR") && none.contains("required"),
        "{none}"
    );
    let no_secret = Settings::load(env(&[("INKLKUNN_DATA_DIR", "/data")]), false)
        .unwrap_err()
        .0;
    assert!(no_secret.contains("INKLKUNN_SECRET_FILE"), "{no_secret}");
    let relative = Settings::load(
        env(&[
            ("INKLKUNN_DATA_DIR", "data"),
            ("INKLKUNN_SECRET_FILE", "/secret"),
        ]),
        false,
    )
    .unwrap_err()
    .0;
    assert!(
        relative.contains("INKLKUNN_DATA_DIR") && relative.contains("absolute"),
        "{relative}"
    );
    assert!(with(("INKLKUNN_KEY_DIR", "keys")).contains("INKLKUNN_KEY_DIR"));
    assert!(with(("INKLKUNN_SEED_DIR", "")).contains("INKLKUNN_SEED_DIR"));
    assert!(with(("INKLKUNN_PRIKK", "")).contains("INKLKUNN_PRIKK"));
}

#[test]
fn unconfined_is_a_flag_and_the_sandbox_follows_it() {
    let s = Settings::load(
        env(&[
            ("INKLKUNN_DATA_DIR", "/data"),
            ("INKLKUNN_SECRET_FILE", "/secret"),
        ]),
        true,
    )
    .unwrap();
    assert!(matches!(s.sandbox(), Ok(Sandbox::Unconfined)));
    assert!(UNCONFINED_BANNER.contains("WITHOUT"));
    // The environment cannot turn it on: there is no variable for it.
    let s = Settings::load(
        env(&[
            ("INKLKUNN_DATA_DIR", "/data"),
            ("INKLKUNN_SECRET_FILE", "/secret"),
            ("INKLKUNN_DEV_UNCONFINED", "1"),
        ]),
        false,
    )
    .unwrap();
    assert!(!s.dev_unconfined);
}

#[test]
fn the_web_settings_have_defaults_and_named_refusals() {
    let w = WebSettings::load(&env(&[
        ("INKLKUNN_APP_ORIGIN", "https://wiki.example"),
        ("INKLKUNN_CONTENT_ORIGIN", "https://files.example"),
    ]))
    .unwrap();
    assert_eq!(
        (w.bind.as_str(), w.admission_budget_mib, w.admission_wait_ms),
        ("127.0.0.1:8080", 1024, 2000)
    );
    let e = |extra: &[(&str, &str)]| {
        let mut all = vec![
            ("INKLKUNN_APP_ORIGIN", "https://a.example"),
            ("INKLKUNN_CONTENT_ORIGIN", "https://b.example"),
        ];
        all.extend_from_slice(extra);
        WebSettings::load(&env(&all)).unwrap_err().0
    };
    assert!(
        WebSettings::load(&env(&[]))
            .unwrap_err()
            .0
            .contains("INKLKUNN_APP_ORIGIN")
    );
    assert!(
        WebSettings::load(&env(&[("INKLKUNN_APP_ORIGIN", "https://a.example")]))
            .unwrap_err()
            .0
            .contains("INKLKUNN_CONTENT_ORIGIN")
    );
    assert!(
        e(&[("INKLKUNN_ADMISSION_BUDGET_MIB", "lots")]).contains("INKLKUNN_ADMISSION_BUDGET_MIB")
    );
    assert!(e(&[("INKLKUNN_ADMISSION_BUDGET_MIB", "10")]).contains("256 to"));
    assert!(e(&[("INKLKUNN_ADMISSION_WAIT_MS", "0")]).contains("INKLKUNN_ADMISSION_WAIT_MS"));
}

#[test]
fn the_read_settings_have_the_defaults_the_design_names_and_named_refusals() {
    let base = [
        ("INKLKUNN_APP_ORIGIN", "https://a.example"),
        ("INKLKUNN_CONTENT_ORIGIN", "https://b.example"),
    ];
    let w = WebSettings::load(&env(&base)).unwrap();
    // RFC 003 D-2 concretized: a 5 s hold, 4 GiB and 200,000 files per index build, a 1 MiB page.
    assert_eq!(
        w.read,
        ReadSettings {
            tip_ttl_secs: 5,
            index_max_mib: 4096,
            index_max_files: 200_000,
            page_max_kib: 1024,
            file_max_bytes: ReadConfig::default().file_max_bytes,
            knowledge_review_after_days: 1096
        }
    );
    assert!(w.trusted_proxies.is_empty());
    let with = |extra: &[(&str, &str)]| {
        let mut all = base.to_vec();
        all.extend_from_slice(extra);
        WebSettings::load(&env(&all))
    };
    let w = with(&[
        ("INKLKUNN_TIP_TTL_SECS", "0"),
        ("INKLKUNN_INDEX_MAX_MIB", "512"),
        ("INKLKUNN_INDEX_MAX_FILES", "1000"),
        ("INKLKUNN_PAGE_MAX_KIB", "256"),
        ("INKLKUNN_FILE_MAX_BYTES", "1048576"),
        ("INKLKUNN_KNOWLEDGE_REVIEW_AFTER_DAYS", "365"),
        ("INKLKUNN_TRUSTED_PROXIES", "10.0.0.0/8, 192.0.2.1 ,"),
    ])
    .unwrap();
    assert_eq!(
        w.read,
        ReadSettings {
            tip_ttl_secs: 0,
            index_max_mib: 512,
            index_max_files: 1000,
            page_max_kib: 256,
            file_max_bytes: 1_048_576,
            knowledge_review_after_days: 365
        }
    );
    assert_eq!(w.trusted_proxies, ["10.0.0.0/8", "192.0.2.1"]);
    for (name, bad) in [
        ("INKLKUNN_TIP_TTL_SECS", "-1"),
        ("INKLKUNN_TIP_TTL_SECS", "99999"),
        ("INKLKUNN_INDEX_MAX_MIB", "0"),
        ("INKLKUNN_INDEX_MAX_FILES", "many"),
        ("INKLKUNN_PAGE_MAX_KIB", "0"),
        ("INKLKUNN_FILE_MAX_BYTES", "0"),
        ("INKLKUNN_FILE_MAX_BYTES", "536870913"),
        ("INKLKUNN_FILE_MAX_BYTES", "huge"),
        ("INKLKUNN_KNOWLEDGE_REVIEW_AFTER_DAYS", "0"),
        ("INKLKUNN_KNOWLEDGE_REVIEW_AFTER_DAYS", "36501"),
        ("INKLKUNN_KNOWLEDGE_REVIEW_AFTER_DAYS", "three years"),
    ] {
        let e = with(&[(name, bad)]).unwrap_err().0;
        assert!(e.contains(name), "{name}={bad}: {e}");
    }
    for name in [
        "INKLKUNN_TIP_TTL_SECS",
        "INKLKUNN_INDEX_MAX_MIB",
        "INKLKUNN_INDEX_MAX_FILES",
        "INKLKUNN_PAGE_MAX_KIB",
        "INKLKUNN_FILE_MAX_BYTES",
        "INKLKUNN_KNOWLEDGE_REVIEW_AFTER_DAYS",
        "INKLKUNN_TRUSTED_PROXIES",
    ] {
        assert!(
            KNOWN.contains(&name),
            "{name} is a setting a file may carry"
        );
    }
}

#[test]
fn the_read_limits_are_read_without_the_servers_origins_and_become_the_read_services_config() {
    // `wiki import-folder` sets no origin: it reads only these (handoff 005 K54, V-d).
    let none = ReadSettings::load(&env(&[])).unwrap();
    assert_eq!(none, ReadSettings::default());
    let defaults = ReadConfig::default();
    let config = none.read_config();
    assert_eq!(
        (
            config.tip_ttl,
            config.page_max_bytes,
            config.index_max_bytes,
            config.index_max_files
        ),
        (
            defaults.tip_ttl,
            defaults.page_max_bytes,
            defaults.index_max_bytes,
            defaults.index_max_files
        ),
        "the defaults of the settings are the read service's own"
    );
    let set = ReadSettings::load(&env(&[
        ("INKLKUNN_TIP_TTL_SECS", "0"),
        ("INKLKUNN_INDEX_MAX_MIB", "512"),
        ("INKLKUNN_INDEX_MAX_FILES", "1000"),
        ("INKLKUNN_PAGE_MAX_KIB", "256"),
    ]))
    .unwrap();
    let config = set.read_config();
    assert_eq!(config.tip_ttl, Duration::ZERO);
    assert_eq!(config.index_max_bytes, 512 << 20);
    assert_eq!(config.index_max_files, 1000);
    assert_eq!(config.page_max_bytes, 256 << 10);
    // The server's reading of them is the same one.
    let web = WebSettings::load(&env(&[
        ("INKLKUNN_APP_ORIGIN", "https://a.example"),
        ("INKLKUNN_CONTENT_ORIGIN", "https://b.example"),
        ("INKLKUNN_INDEX_MAX_FILES", "1000"),
    ]))
    .unwrap();
    assert_eq!(web.read.read_config().index_max_files, 1000);
    let e = ReadSettings::load(&env(&[("INKLKUNN_PAGE_MAX_KIB", "0")])).unwrap_err();
    assert!(e.0.contains("INKLKUNN_PAGE_MAX_KIB"), "{}", e.0);
}

#[test]
fn joining_is_off_unless_the_operator_opens_it_and_only_three_words_open_it() {
    let base = [
        ("INKLKUNN_APP_ORIGIN", "https://a.example"),
        ("INKLKUNN_CONTENT_ORIGIN", "https://b.example"),
    ];
    let with = |extra: &[(&str, &str)]| {
        let mut all = base.to_vec();
        all.extend_from_slice(extra);
        WebSettings::load(&env(&all))
    };
    assert_eq!(with(&[]).unwrap().join, JoinPolicy::Off, "the default");
    for (word, policy) in [
        ("off", JoinPolicy::Off),
        ("provider", JoinPolicy::Provider),
        ("anyone", JoinPolicy::Anyone),
    ] {
        assert_eq!(with(&[("INKLKUNN_JOIN", word)]).unwrap().join, policy);
    }
    for bad in ["", "on", "open", "true", "Anyone", "everyone", "off "] {
        let e = with(&[("INKLKUNN_JOIN", bad)]).unwrap_err().0;
        assert!(
            e.contains("INKLKUNN_JOIN") && e.contains("off, provider or anyone"),
            "{bad:?}: {e}"
        );
    }
    assert!(KNOWN.contains(&"INKLKUNN_JOIN"), "a file may carry it");
}

#[test]
fn the_platform_constitutions_two_limits_have_the_defaults_and_named_refusals() {
    // RFC 006 D-3: contributor at most, and ninety days.
    let d = platform_limits(&env(&[])).unwrap();
    assert_eq!(d, PlatformLimits::default());
    assert_eq!((d.entry_max, d.limit_days), (Entry::Contributor, 90));
    for (word, entry) in [
        ("none", Entry::None),
        ("observer", Entry::Observer),
        ("questioner", Entry::Questioner),
        ("contributor", Entry::Contributor),
    ] {
        let l = platform_limits(&env(&[("INKLKUNN_GOVERNANCE_ENTRY_MAX", word)])).unwrap();
        assert_eq!(l.entry_max, entry, "{word}");
        assert_eq!(l.limit_days, 90);
    }
    for (days, n) in [("1", 1), ("30", 30), ("3650", 3650)] {
        let l = platform_limits(&env(&[("INKLKUNN_GOVERNANCE_LIMIT_DAYS", days)])).unwrap();
        assert_eq!(l.limit_days, n);
        assert_eq!(l.entry_max, Entry::Contributor);
    }
    for (name, bad) in [
        ("INKLKUNN_GOVERNANCE_ENTRY_MAX", ""),
        ("INKLKUNN_GOVERNANCE_ENTRY_MAX", "reviewer"),
        ("INKLKUNN_GOVERNANCE_ENTRY_MAX", "maintainer"),
        ("INKLKUNN_GOVERNANCE_ENTRY_MAX", "Contributor"),
        ("INKLKUNN_GOVERNANCE_ENTRY_MAX", "contributor "),
        ("INKLKUNN_GOVERNANCE_LIMIT_DAYS", "0"),
        ("INKLKUNN_GOVERNANCE_LIMIT_DAYS", "3651"),
        ("INKLKUNN_GOVERNANCE_LIMIT_DAYS", "-1"),
        ("INKLKUNN_GOVERNANCE_LIMIT_DAYS", "ninety"),
        ("INKLKUNN_GOVERNANCE_LIMIT_DAYS", ""),
    ] {
        let e = platform_limits(&env(&[(name, bad)])).unwrap_err().0;
        assert!(e.contains(name), "{name}={bad:?}: {e}");
    }
    assert!(
        platform_limits(&env(&[("INKLKUNN_GOVERNANCE_ENTRY_MAX", "x")]))
            .unwrap_err()
            .0
            .contains("none, observer, questioner or contributor")
    );
    for name in [
        "INKLKUNN_GOVERNANCE_ENTRY_MAX",
        "INKLKUNN_GOVERNANCE_LIMIT_DAYS",
    ] {
        assert!(KNOWN.contains(&name), "a file may carry {name}");
    }
    // The configuration file's layering reaches them too.
    let file =
        read_file("INKLKUNN_GOVERNANCE_ENTRY_MAX=questioner\nINKLKUNN_GOVERNANCE_LIMIT_DAYS=7\n")
            .unwrap();
    let none = |_: &str| None;
    let l = platform_limits(&layered(&none, &file)).unwrap();
    assert_eq!((l.entry_max, l.limit_days), (Entry::Questioner, 7));
}

#[test]
fn every_setting_the_file_may_carry_is_documented_in_the_table() {
    // The table at the top of config.rs is the operator's documentation: a setting that is in KNOWN and not in the
    // table is one the operator cannot find.
    let source = include_str!("../config.rs");
    for name in KNOWN {
        assert!(
            source.contains(&format!("//! | `{name}` |")),
            "{name} is in the table"
        );
    }
}

#[test]
fn a_configuration_file_is_name_equals_value_and_a_typo_is_refused() {
    let file = read_file(
        "# a comment\n\nINKLKUNN_DATA_DIR = /var/lib/inklkunn\nINKLKUNN_BIND=0.0.0.0:80\n",
    )
    .unwrap();
    assert_eq!(
        file.get("INKLKUNN_DATA_DIR"),
        Some(&OsString::from("/var/lib/inklkunn"))
    );
    assert_eq!(file.len(), 2);
    for (bad, why) in [
        (
            "INKLKUNN_BNID=1",
            "line 1: `INKLKUNN_BNID` is not a setting",
        ),
        ("INKLKUNN_BIND", "line 1: expected NAME=value"),
        (
            "INKLKUNN_BIND=a\nINKLKUNN_BIND=b",
            "line 2: `INKLKUNN_BIND` is set twice",
        ),
        ("export INKLKUNN_BIND=a", "is not a setting"),
    ] {
        assert!(read_file(bad).unwrap_err().0.contains(why), "{bad:?}");
    }
}

#[test]
fn the_environment_wins_over_the_file() {
    let file = read_file("INKLKUNN_BIND=0.0.0.0:80\nINKLKUNN_PRIKK=/opt/prikk\n").unwrap();
    let environment = env(&[("INKLKUNN_BIND", "127.0.0.1:9000")]);
    let get = layered(&environment, &file);
    assert_eq!(get("INKLKUNN_BIND"), Some(OsString::from("127.0.0.1:9000")));
    assert_eq!(get("INKLKUNN_PRIKK"), Some(OsString::from("/opt/prikk")));
    assert_eq!(get("INKLKUNN_DATA_DIR"), None);
}

#[test]
fn a_provider_is_all_or_nothing_and_every_part_of_it_is_checked() {
    let base = [
        ("INKLKUNN_APP_ORIGIN", "https://a.example"),
        ("INKLKUNN_CONTENT_ORIGIN", "https://b.example"),
    ];
    let with = |extra: &[(&str, &str)]| {
        let mut all = base.to_vec();
        all.extend_from_slice(extra);
        WebSettings::load(&env(&all))
    };
    // None set: no provider.
    assert_eq!(with(&[]).unwrap().oidc, None);
    // The two that make one.
    let w = with(&[
        ("INKLKUNN_OIDC_ISSUER", "https://accounts.example.org"),
        ("INKLKUNN_OIDC_CLIENT_ID", "inklkunn-wiki"),
    ])
    .unwrap();
    assert_eq!(
        w.oidc,
        Some(OidcSettings {
            issuer: "https://accounts.example.org".into(),
            client_id: "inklkunn-wiki".into(),
            client_secret_file: None,
            scopes: Vec::new(),
        })
    );
    // All of them, scopes split on spaces and commas.
    let w = with(&[
        (
            "INKLKUNN_OIDC_ISSUER",
            "https://accounts.example.org/realms/main",
        ),
        ("INKLKUNN_OIDC_CLIENT_ID", "inklkunn-wiki"),
        ("INKLKUNN_OIDC_CLIENT_SECRET_FILE", "/run/secrets/oidc"),
        ("INKLKUNN_OIDC_SCOPES", "profile, groups  email"),
    ])
    .unwrap()
    .oidc
    .unwrap();
    assert_eq!(
        w.client_secret_file,
        Some(PathBuf::from("/run/secrets/oidc"))
    );
    assert_eq!(w.scopes, ["profile", "groups", "email"]);
    // Half a provider names what is missing.
    for (set, named) in [
        ("INKLKUNN_OIDC_ISSUER", "INKLKUNN_OIDC_ISSUER"),
        ("INKLKUNN_OIDC_CLIENT_ID", "INKLKUNN_OIDC_CLIENT_ID"),
        (
            "INKLKUNN_OIDC_CLIENT_SECRET_FILE",
            "INKLKUNN_OIDC_CLIENT_SECRET_FILE",
        ),
        ("INKLKUNN_OIDC_SCOPES", "INKLKUNN_OIDC_SCOPES"),
    ] {
        let value = if set.ends_with("FILE") {
            "/run/secrets/oidc"
        } else if set.ends_with("ISSUER") {
            "https://accounts.example.org"
        } else {
            "x"
        };
        let e = with(&[(set, value)]).unwrap_err().0;
        assert!(
            e.contains(named)
                && e.contains("INKLKUNN_OIDC_ISSUER")
                && e.contains("INKLKUNN_OIDC_CLIENT_ID"),
            "{set}: {e}"
        );
    }
    // The issuer is an https address with no query or fragment.
    for bad in [
        "http://accounts.example.org",
        "accounts.example.org",
        "https://",
        "https:///x",
        "https://a.example/?x=1",
        "https://a.example/#frag",
        "https://a .example",
        "ftp://a.example",
    ] {
        let e = with(&[
            ("INKLKUNN_OIDC_ISSUER", bad),
            ("INKLKUNN_OIDC_CLIENT_ID", "c"),
        ])
        .unwrap_err()
        .0;
        assert!(
            e.contains("INKLKUNN_OIDC_ISSUER") && e.contains("https"),
            "{bad}: {e}"
        );
    }
    // The secret is in a file, by an absolute path; the scopes are scope tokens.
    let e = with(&[
        ("INKLKUNN_OIDC_ISSUER", "https://a.example"),
        ("INKLKUNN_OIDC_CLIENT_ID", "c"),
        ("INKLKUNN_OIDC_CLIENT_SECRET_FILE", "oidc-secret"),
    ])
    .unwrap_err()
    .0;
    assert!(
        e.contains("INKLKUNN_OIDC_CLIENT_SECRET_FILE") && e.contains("absolute"),
        "{e}"
    );
    for bad in ["bad\"scope", "back\\slash", "tab\tscope"] {
        let e = with(&[
            ("INKLKUNN_OIDC_ISSUER", "https://a.example"),
            ("INKLKUNN_OIDC_CLIENT_ID", "c"),
            ("INKLKUNN_OIDC_SCOPES", bad),
        ])
        .unwrap_err()
        .0;
        assert!(e.contains("INKLKUNN_OIDC_SCOPES"), "{bad:?}: {e}");
    }
    for name in [
        "INKLKUNN_OIDC_ISSUER",
        "INKLKUNN_OIDC_CLIENT_ID",
        "INKLKUNN_OIDC_CLIENT_SECRET_FILE",
        "INKLKUNN_OIDC_SCOPES",
    ] {
        assert!(KNOWN.contains(&name), "a file may carry {name}");
    }
}

#[test]
fn the_web_settings_carry_the_platform_limits_and_a_bad_one_is_a_start_up_error() {
    let base = [
        ("INKLKUNN_APP_ORIGIN", "https://a.example"),
        ("INKLKUNN_CONTENT_ORIGIN", "https://b.example"),
    ];
    // Unset: the defaults the RFC names.
    let w = WebSettings::load(&env(&base)).unwrap();
    assert_eq!(w.governance, PlatformLimits::default());
    // Set: the web settings hold them, so that `serve` hands them to the read service and to acceptance.
    let mut all = base.to_vec();
    all.push(("INKLKUNN_GOVERNANCE_ENTRY_MAX", "observer"));
    all.push(("INKLKUNN_GOVERNANCE_LIMIT_DAYS", "30"));
    let w = WebSettings::load(&env(&all)).unwrap();
    assert_eq!(
        (w.governance.entry_max, w.governance.limit_days),
        (Entry::Observer, 30)
    );
    // A bad value stops `serve` before anything is served, and names the variable.
    for (name, bad) in [
        ("INKLKUNN_GOVERNANCE_ENTRY_MAX", "everyone"),
        ("INKLKUNN_GOVERNANCE_LIMIT_DAYS", "0"),
    ] {
        let mut all = base.to_vec();
        all.push((name, bad));
        let e = WebSettings::load(&env(&all)).unwrap_err().0;
        assert!(e.contains(name), "{name}={bad}: {e}");
    }
}

#[test]
fn the_three_limits_on_appeals_have_the_documented_defaults_and_named_refusals() {
    // RFC 006 D-9 and RFC 004 D-11: three a day for one person, five open for one person, fifty open in a wiki.
    let d = appeal_limits(&env(&[])).unwrap();
    assert_eq!(d, inklkunn_core::appeal::AppealLimits::default());
    assert_eq!(
        (d.per_person_per_day, d.open_per_person, d.open_per_wiki),
        (3, 5, 50)
    );
    for (name, good, n) in [
        ("INKLKUNN_APPEAL_PER_PERSON_PER_DAY", "1", 1),
        ("INKLKUNN_APPEAL_PER_PERSON_PER_DAY", "100", 100),
        ("INKLKUNN_APPEAL_OPEN_PER_PERSON", "1", 1),
        ("INKLKUNN_APPEAL_OPEN_PER_PERSON", "50", 50),
        ("INKLKUNN_APPEAL_OPEN_PER_WIKI", "1", 1),
        ("INKLKUNN_APPEAL_OPEN_PER_WIKI", "200", 200),
    ] {
        let l = appeal_limits(&env(&[(name, good)])).unwrap();
        let got = if name.ends_with("DAY") {
            l.per_person_per_day
        } else if name.ends_with("PERSON") {
            l.open_per_person
        } else {
            l.open_per_wiki
        };
        assert_eq!(got, n, "{name}={good}");
    }
    for (name, bad) in [
        ("INKLKUNN_APPEAL_PER_PERSON_PER_DAY", "0"),
        ("INKLKUNN_APPEAL_PER_PERSON_PER_DAY", "101"),
        ("INKLKUNN_APPEAL_PER_PERSON_PER_DAY", "three"),
        ("INKLKUNN_APPEAL_PER_PERSON_PER_DAY", ""),
        ("INKLKUNN_APPEAL_OPEN_PER_PERSON", "0"),
        ("INKLKUNN_APPEAL_OPEN_PER_PERSON", "51"),
        ("INKLKUNN_APPEAL_OPEN_PER_PERSON", "five"),
        ("INKLKUNN_APPEAL_OPEN_PER_WIKI", "0"),
        ("INKLKUNN_APPEAL_OPEN_PER_WIKI", "201"),
        ("INKLKUNN_APPEAL_OPEN_PER_WIKI", "-1"),
    ] {
        let e = appeal_limits(&env(&[(name, bad)])).unwrap_err().0;
        assert!(e.contains(name), "{name}={bad:?}: {e}");
    }
    for name in [
        "INKLKUNN_APPEAL_PER_PERSON_PER_DAY",
        "INKLKUNN_APPEAL_OPEN_PER_PERSON",
        "INKLKUNN_APPEAL_OPEN_PER_WIKI",
    ] {
        assert!(KNOWN.contains(&name), "a file may carry {name}");
    }
    // The web settings carry them, and a bad one is a start-up error that names the variable.
    let base = [
        ("INKLKUNN_APP_ORIGIN", "https://a.example"),
        ("INKLKUNN_CONTENT_ORIGIN", "https://b.example"),
    ];
    assert_eq!(WebSettings::load(&env(&base)).unwrap().appeals, d);
    let mut all = base.to_vec();
    all.push(("INKLKUNN_APPEAL_OPEN_PER_WIKI", "7"));
    assert_eq!(
        WebSettings::load(&env(&all)).unwrap().appeals.open_per_wiki,
        7
    );
    all.push(("INKLKUNN_APPEAL_PER_PERSON_PER_DAY", "0"));
    let e = WebSettings::load(&env(&all)).unwrap_err().0;
    assert!(e.contains("INKLKUNN_APPEAL_PER_PERSON_PER_DAY"), "{e}");
    let mut all = base.to_vec();
    all.push(("INKLKUNN_APPEAL_OPEN_PER_PERSON", "9"));
    assert_eq!(
        WebSettings::load(&env(&all))
            .unwrap()
            .appeals
            .open_per_person,
        9
    );
    all.push(("INKLKUNN_APPEAL_OPEN_PER_WIKI", "999"));
    let e = WebSettings::load(&env(&all)).unwrap_err().0;
    assert!(e.contains("INKLKUNN_APPEAL_OPEN_PER_WIKI"), "{e}");
}
