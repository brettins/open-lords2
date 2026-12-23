use super::*;

/// #153: the state is counted from the fixes' side.
/// Ablation: `quirk_fixes_word` matching on `kept` instead of `total - kept`.
#[test]
fn the_state_is_counted_from_the_fixes_side() {
    let (mut game, _) = world();
    let rows = options::quirk_rows();
    let total = rows.len();
    assert_eq!(options::quirk_fixes_word(&game, true), "None");
    for row in rows.iter().take(3) {
        options::set_quirk(*row, false, &mut game);
    }
    assert_eq!(options::quirk_fixes_word(&game, false), format!("3 of {total}"));
    options::set_all_quirks(false, &mut game);
    assert_eq!(options::quirk_fixes_word(&game, true), format!("All {total}"));
}

/// #153: a tick is a fix, on a row and on the parent.
/// Ablation: `tri` back to `AllReproduced => 1`; `quirk_ticked` without its `!`.
#[test]
fn a_tick_is_a_fix() {
    let (mut game, _) = world();
    let rows = options::quirk_rows();
    assert_eq!(options::quirk_parent_tick(&game), 0, "nothing fixed, nothing ticked");
    assert!(!options::quirk_ticked(rows[0], &game));
    options::set_quirk(rows[0], false, &mut game);
    assert!(!options::quirk_reproduced(rows[0], &game), "{} was not fixed", rows[0].entry);
    assert!(options::quirk_ticked(rows[0], &game));
    assert_eq!(options::quirk_parent_tick(&game), 2, "some fixed is the mixed mark");
    options::set_all_quirks(false, &mut game);
    assert_eq!(options::quirk_parent_tick(&game), 1, "all fixed, ticked");
}

/// #153: the page and its window title carry no developer wording.
/// Ablation: "Reproducing all of them" back in `draw_quirks`'s note, or " — ours" in `title`.
#[test]
fn the_page_speaks_a_players_words() {
    let (mut game, assets) = world();
    let screen = OptionsScreen::new(Page::Quirks);
    let ctx = Ctx { game: &mut game, assets: &assets };
    for s in [options::QUIRK_NOTE.to_string(), screen.title(&ctx)] {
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
