use super::*;

fn name(s: &str) -> DisplayName {
    DisplayName::new(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}

#[test]
fn ids_are_v7_shaped_unique_and_parse() {
    let a = WikiId::new();
    let b = WikiId::new();
    assert_ne!(a, b);
    assert_eq!(a.as_str().len(), 36);
    assert_eq!(a.as_str().as_bytes().get(14), Some(&b'7'), "{a}");
    assert!(
        matches!(
            a.as_str().as_bytes().get(19),
            Some(b'8' | b'9' | b'a' | b'b')
        ),
        "{a}"
    );
    assert_eq!(WikiId::parse(a.as_str()), Some(a.clone()));
    assert_eq!(WikiId::parse("not-an-id"), None);
    assert_eq!(WikiId::parse(&a.as_str().to_uppercase()), None);
    assert_eq!(a.shard().len(), 2);
    // Many ids drawn quickly are distinct (the random tail is real).
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..2000 {
        assert!(seen.insert(WikiId::new()));
    }
}

#[test]
fn deserialization_goes_through_validation() {
    let bad: Result<WikiId, _> = serde_json::from_str("\"../../etc\"");
    assert!(bad.is_err(), "a malformed id must not deserialize");
    let bad: Result<Slug, _> = serde_json::from_str("\"../etc\"");
    assert!(bad.is_err());
    let bad: Result<DisplayName, _> = serde_json::from_str("\"a\\nAccepted-By: x\"");
    assert!(bad.is_err());
    let ok: WikiId = serde_json::from_str("\"019a0000-0000-7000-8000-000000000001\"")
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(ok.as_str(), "019a0000-0000-7000-8000-000000000001");
    assert_eq!(
        serde_json::to_string(&ok).unwrap_or_default(),
        "\"019a0000-0000-7000-8000-000000000001\""
    );
}

#[test]
fn slugs_are_validated() {
    assert!(Slug::new("my-wiki-2").is_ok());
    assert_eq!(Slug::new(""), Err(SlugError::Length));
    assert_eq!(Slug::new(&"a".repeat(65)), Err(SlugError::Length));
    for bad in ["My-Wiki", "-a", "a-", "a--b", "a_b", "a b", "ä"] {
        assert_eq!(Slug::new(bad), Err(SlugError::Characters), "{bad}");
    }
    assert_eq!(Slug::new("api"), Err(SlugError::Reserved));
    // The reserved answer wins over the character answer, so the user hears the real reason.
    assert_eq!(Slug::new("robots"), Err(SlugError::Reserved));
    assert_eq!(
        Slug::new("019a0000-0000-7000-8000-000000000001"),
        Err(SlugError::LooksLikeId)
    );
    // A stored slug is read back by the character rules only.
    assert!(Slug::from_stored("api").is_ok());
    assert_eq!(Slug::from_stored("A"), Err(SlugError::Characters));
}

#[test]
fn display_names_are_validated() {
    assert!(DisplayName::new("First Wiki").is_ok());
    assert!(DisplayName::new("日本語の名前 (test)").is_ok());
    assert_eq!(DisplayName::new(""), Err(DisplayNameError::Length));
    assert_eq!(
        DisplayName::new(&"x".repeat(121)),
        Err(DisplayNameError::Length)
    );
    assert_eq!(
        DisplayName::new("a\nAccepted-By: system"),
        Err(DisplayNameError::Control)
    );
    assert_eq!(DisplayName::new("a\tb"), Err(DisplayNameError::Control));
    assert_eq!(DisplayName::new(" a"), Err(DisplayNameError::Whitespace));
    assert_eq!(DisplayName::new("a "), Err(DisplayNameError::Whitespace));
}

#[test]
fn records_fill_defaults_and_validate_free_text() {
    let slug = || Slug::new("wiki-w").unwrap_or_else(|e| panic!("{e}"));
    let r = WikiRecord::from_new(WikiId::new(), NewWiki::new(slug(), name("W")), 1)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(r.default_view, "heads/main");
    assert_eq!(r.default_license, "CC-BY-SA-4.0");
    assert_eq!(r.languages, vec!["en"]);
    assert_eq!(r.policy_bootstrap, "default");
    assert_eq!(r.verification.state, VerificationState::Unknown);
    // A check that could not run is not a verdict: its old stored name no longer parses as one.
    assert_eq!(VerificationState::parse("could-not-check"), None);
    assert_eq!(r.last_attempt, None);
    for why in [NotRun::Busy, NotRun::Limit, NotRun::Unavailable] {
        assert_eq!(NotRun::parse(why.as_str()), Some(why));
    }
    assert_eq!(Visibility::parse("internal"), Some(Visibility::Internal));

    let mut n = NewWiki::new(slug(), name("W"));
    n.default_view = Some("main".into());
    assert_eq!(
        WikiRecord::from_new(WikiId::new(), n, 1).err(),
        Some(NewWikiError::DefaultView)
    );
    let mut n = NewWiki::new(slug(), name("W"));
    n.default_license = Some("LicenseRef: x\nfoo".into());
    assert_eq!(
        WikiRecord::from_new(WikiId::new(), n, 1).err(),
        Some(NewWikiError::License)
    );
    let mut n = NewWiki::new(slug(), name("W"));
    n.default_license = Some("MIT OR Apache-2.0".into());
    assert!(WikiRecord::from_new(WikiId::new(), n, 1).is_ok());
    let mut n = NewWiki::new(slug(), name("W"));
    n.languages = vec!["ja".into(), "en-GB".into(), "x y".into()];
    assert_eq!(
        WikiRecord::from_new(WikiId::new(), n, 1).err(),
        Some(NewWikiError::Language("x y".into()))
    );
    let mut n = NewWiki::new(slug(), name("W"));
    n.policy_bootstrap = Some("Default Policy".into());
    assert_eq!(
        WikiRecord::from_new(WikiId::new(), n, 1).err(),
        Some(NewWikiError::PolicyBootstrap)
    );
}

#[test]
fn account_and_proposal_ids_follow_the_wiki_id_rules() {
    let a = AccountId::new();
    assert_eq!(a.as_str().len(), 36);
    assert_eq!(a.as_str().as_bytes().get(14), Some(&b'7'), "{a}");
    assert_eq!(AccountId::parse(a.as_str()), Some(a.clone()));
    assert_eq!(AccountId::parse("anonymous"), None);
    assert_eq!(AccountId::parse("system"), None);
    assert_eq!(AccountId::parse(&a.as_str().to_uppercase()), None);
    assert_eq!(AccountId::parse(&format!("{a} ")), None);
    let p = ProposalId::new();
    assert_eq!(ProposalId::parse(p.as_str()), Some(p.clone()));
    // Fresh ids are distinct, and the two kinds are separate types: an account id is not a proposal id
    // even when the text is the same (the compiler refuses mixing them; this checks the values differ).
    assert_ne!(a.as_str(), p.as_str());
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..1000 {
        assert!(seen.insert(AccountId::new()));
    }
}

#[test]
fn account_and_proposal_ids_deserialize_only_through_validation() {
    for bad in [
        "\"../../etc\"",
        "\"\"",
        "\"system\"",
        "\"A0000000-0000-7000-8000-000000000001\"",
    ] {
        assert!(serde_json::from_str::<AccountId>(bad).is_err(), "{bad}");
        assert!(serde_json::from_str::<ProposalId>(bad).is_err(), "{bad}");
    }
    let id: AccountId = serde_json::from_str("\"019a0000-0000-7000-8000-000000000002\"")
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        serde_json::to_string(&id).unwrap_or_default(),
        "\"019a0000-0000-7000-8000-000000000002\""
    );
}

#[test]
fn a_display_name_has_no_line_break_of_any_kind() {
    // LF, CR, NEL are controls; U+2028 and U+2029 are not, yet readers that split lines on them would see
    // a forged trailer inside a signed message (found writing the patch-message contract, RFC 002 D-5).
    for bad in [
        "a\nb",
        "a\rb",
        "a\u{85}b",
        "a\u{2028}b",
        "a\u{2029}b",
        "a\tb",
        "a\0b",
        "a\u{7f}b",
    ] {
        assert_eq!(
            DisplayName::new(bad),
            Err(DisplayNameError::Control),
            "{bad:?}"
        );
    }
    // Other marks stay: a display name is any script, with the punctuation people use.
    for ok in [
        "Aiko Tanaka",
        "日本語 (にほんご)",
        "قارئ",
        "O'Brien-Smith, Jr.",
        "a\u{200b}b",
    ] {
        assert!(DisplayName::new(ok).is_ok(), "{ok:?}");
    }
}

#[test]
fn rfc3339_writes_utc_to_the_second_across_epochs_and_leap_days() {
    for (secs, text) in [
        (0, "1970-01-01T00:00:00Z"),
        (1_700_000_000, "2023-11-14T22:13:20Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (1_709_164_799, "2024-02-28T23:59:59Z"),
        (1_709_164_800, "2024-02-29T00:00:00Z"),
        (1_709_251_200, "2024-03-01T00:00:00Z"),
        (-1, "1969-12-31T23:59:59Z"),
    ] {
        assert_eq!(rfc3339(secs), text, "{secs}");
    }
}

#[test]
fn the_former_members_form_is_read_through_case_spacing_width_and_invisible_characters() {
    for taken in [
        "former member 1a2b3c4d",
        "Former Member 1A2B3C4D",
        "FormerMember1a2b3c4d",
        "former  member\u{3000}1a2b3c4d",
        "for\u{200b}mer member 1a2b\u{feff}3c4d",
        "ｆｏｒｍｅｒ　ｍｅｍｂｅｒ　１ａ２ｂ３ｃ４ｄ",
        "元メンバー 1a2b3c4d",
        "元メンバー1a2b3c4d",
        "元メンバー １Ａ２Ｂ-３Ｃ４Ｄ",
        // Half-width katakana are the plain ones after normalization.
        "元ﾒﾝﾊﾞｰ 1a2b3c4d",
        // Each class of character that shows nothing, inside either word and the tag.
        "former\u{2066}member 1a2b3c4d",
        "former\u{202a}member\u{202e} 1a2b3c4d",
        "former\u{34f}member 1a2b3c4d",
        "former\u{180e}member 1a2b3c4d",
        "former\u{fe0f}member 1a2b3c4d",
        "former\u{3164}member 1a2b3c4d",
        "former\u{115f}member 1a2b3c4d",
        "former member\u{e0020} 1a2b3c4d",
        "former member 1a2b\u{e0041}3c4d",
        "元\u{2066}メンバー 1a2b3c4d",
        // RM-G1 (b): what shows nothing is left out before the normalization, or it keeps a half-width katakana from composing
        // with its mark; and a mark that normalizes to a separate one (U+309B) is composed again after it.
        "元ﾒﾝﾊ\u{200b}ﾞｰ 1a2b3c4d",
        "元ﾒﾝﾊ\u{309b}ｰ 1a2b3c4d",
        "元ﾒﾝﾊ\u{200b}\u{309b}ｰ 1a2b3c4d",
        // RM-G1 (c): the blank Braille pattern shows as a space.
        "former\u{2800}member 1a2b3c4d",
        "元メンバー\u{2800}1a2b3c4d",
        "former member 1a2b3c4d\u{200b}",
        // A name that only resembles the form is refused too, by design: the tag is any eight hexadecimal digits and hyphens.
        "Former member 2019-2023",
    ] {
        assert!(is_former_member_form(taken), "{taken:?}");
    }
    for free in [
        "former member",
        "former member of the board",
        "former member 1a2b",
        "元メンバー",
        "元メンバーの佐藤",
        "a former member 1a2b3c4d",
        "Former member 2019",
        "Former member 2019-20",
        "former member of 2019-2023",
        "member-1a2b3c",
        "Mika Tanaka",
    ] {
        assert!(!is_former_member_form(free), "{free:?}");
    }
    let id =
        AccountId::parse("019a0000-0000-7000-8000-00001a2b3c4d").unwrap_or_else(|| panic!("an id"));
    assert_eq!(former_member_tag(&id), "1a2b3c4d");
}

/// RM-G1 (a): a name that holds a bidirectional embedding, override or isolate is refused when it is chosen: the reversed words
/// of the form (`"\u{202E}d4c3b2a1 rebmem remrof"`) are shown by a browser as the form itself. A name read from the store
/// or from a signed message is still readable: one chosen before 0.7.0 may hold one.
#[test]
fn a_name_with_a_bidirectional_embedding_is_refused_when_chosen_and_still_read() {
    for c in ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}') {
        let name = format!("Aiko{c}Tanaka");
        assert_eq!(
            DisplayName::new(&name),
            Err(DisplayNameError::Control),
            "{c:?}"
        );
        assert!(DisplayName::from_record(&name).is_ok(), "{c:?} read");
        assert!(
            DisplayName::try_from(name.clone()).is_ok(),
            "{c:?} deserialized"
        );
    }
    let reversed = "\u{202E}d4c3b2a1 rebmem remrof";
    assert_eq!(DisplayName::new(reversed), Err(DisplayNameError::Control));
    // Marks that do not reorder are names (a left-to-right mark in a name in Hebrew, say).
    assert!(DisplayName::new("שלום\u{200e}").is_ok());
}

#[test]
fn a_cleared_author_link_is_nobodys_whoever_asks() {
    // RFC 013 D-1, D-8: no account wrote it, and the signed-out viewer is not its author either (`None` is not `Removed`).
    let someone = AccountId::new();
    let account = Author::Account(someone.clone());
    assert!(account.is(&someone));
    assert!(!account.is(&AccountId::new()));
    assert!(account.is_viewer(Some(&someone)));
    assert!(!account.is_viewer(None));
    assert_eq!(account.account(), Some(&someone));
    assert_eq!(account.stored(), Some(someone.as_str()));

    let removed = Author::Removed;
    assert!(!removed.is(&someone));
    assert!(!removed.is_viewer(Some(&someone)));
    assert!(!removed.is_viewer(None));
    assert_eq!(removed.account(), None);
    assert_eq!(removed.stored(), None);
    // The column: `NULL` is the cleared link, an id is an account, and text that is no id is neither.
    assert_eq!(Author::from_stored(None), Some(Author::Removed));
    assert_eq!(
        Author::from_stored(Some(someone.as_str())),
        Some(Author::Account(someone))
    );
    assert_eq!(Author::from_stored(Some("not an id")), None);
}
