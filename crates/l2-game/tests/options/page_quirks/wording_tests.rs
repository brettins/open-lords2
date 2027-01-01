use super::*;

/// #153, C444: Advanced's word, from the bugs' side. Ablation: `quirk_fixes_word` counting the rule changes too.
#[test]
fn the_advanced_row_says_whether_the_bugs_are_fixed() {
    let (mut game, _) = world();
    assert_eq!(options::quirk_fixes_word(&game), "All kept");
    options::set_quirk_choice(0, &mut game);
    assert_eq!(options::quirk_fixes_word(&game), "Fixed");
    let rows = options::quirk_rows();
    let [bug, rule] = [false, true].map(|r| rows.iter().copied().find(|q| options::quirk_changes_play(*q) == r).unwrap());
    options::set_quirk(rule, false, &mut game);
    assert_eq!(options::quirk_fixes_word(&game), "Fixed", "a rule change is no bug");
    options::set_quirk(bug, true, &mut game);
    assert_eq!(options::quirk_fixes_word(&game), "1 kept");
}

/// #153: a tick is a fix. Ablation: `quirk_ticked` without its `!`.
#[test]
fn a_tick_is_a_fix() {
    let (mut game, _) = world();
    let row = options::quirk_rows()[0];
    assert!(!options::quirk_ticked(row, &game));
    options::set_quirk(row, false, &mut game);
    assert!(!options::quirk_reproduced(row, &game) && options::quirk_ticked(row, &game), "{} was not fixed", row.entry);
}

/// C444: the rule changes stand in a group of their own, at the end, and say which choice turns them on.
/// Ablation: `enhanced_changes` out of `quirk_why`; `changes_play` out of `Quirk::section` or `quirk_rows`.
#[test]
fn rule_changes_are_apart_from_the_plain_bugs() {
    let rows = options::quirk_rows();
    let first = rows.iter().position(|r| options::quirk_changes_play(*r)).unwrap();
    assert!(rows[first..].iter().all(|r| options::quirk_changes_play(*r)));
    let why = |entry: &str| options::quirk_why(*rows.iter().find(|r| r.entry == entry).unwrap());
    assert_eq!(why("B267"), None);
    assert_eq!(why("B2").as_deref(), Some("Fixed in Enhanced only."));
    assert_eq!(why("B1").as_deref(), Some("Not fixed in Classic or Enhanced."));
    assert_eq!(why("B280"), why("B1"));
    assert_eq!(why("B349"), why("B2"), "C429");
}

/// #153: the page and its window title carry no developer wording.
/// Ablation: "Reproduce every bug" in `CHOICE_WORDS`, or " — ours" in `title`.
#[test]
fn the_page_speaks_a_players_words() {
    let (mut game, assets) = world();
    let screen = OptionsScreen::new(Page::Quirks);
    let ctx = Ctx { game: &mut game, assets: &assets };
    for s in options::CHOICE_WORDS.map(String::from).into_iter().chain([screen.title(&ctx)]) {
        let low = s.to_lowercase();
        assert!(!low.contains("reproduc") && !low.contains("ours") && !low.contains("quirk"), "{s}");
    }
}

/// #153: every row says what the bug does, so a tick reads "fixed" on each; a field
/// name such as "units in depth order" reads as the fix instead.
/// Ablation: a `PRESENTATION` field without its arm in `Quirks::summary`.
#[test]
fn every_row_names_the_bug_not_the_field() {
    for (field, entry, _) in PRESENTATION {
        let summary = l2_game::game::Quirks::summary(field);
        assert_ne!(summary, *field, "{entry} {field} has no summary in Quirks::summary");
        assert!(!summary.contains('_'), "{entry}: {summary}");
    }
    for row in options::quirk_rows() {
        assert!(!options::quirk_summary(row).contains('_'), "{}", row.entry);
    }
}

/// #371. Ablation: "With Classic battle controls," out of the B322 explanation.
#[test]
fn the_box_wrap_row_names_classic_controls() {
    assert!(l2_net::Quirk::BoxWrapsPastLastColumn.detail().contains("Classic"));
}
