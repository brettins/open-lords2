//! C291, C467: the battle zoom's row on Display.

use super::*;

/// Ablation: `Setting::BattleZoom` arm in `toggle`; its `if ctx.game.net.lockstep` arm.
#[test]
fn displays_last_row_is_the_battle_zoom_and_a_network_game_holds_it() {
    let (mut game, assets) = world();
    assert_eq!(Page::Display.ours_rows(), 4, "C422: the county map's zoom adds a fourth");
    let row = *Page::Display.rows().last().unwrap();
    assert_eq!((row.setting, row.words), (Setting::BattleZoom, options::Words::YesNo));
    let mut screen = OptionsScreen::new(Page::Display);
    let (x, y) = mid(row.hit());
    assert!(!game.prefs.battle_zoomed_out);
    assert_eq!(press_and_wait(&mut screen, &mut game, &assets, x, y), Transition::Stay);
    assert!(game.prefs.battle_zoomed_out);
    // #300
    game.net.lockstep = true;
    assert!(!options::value(Setting::BattleZoom, &Ctx { game: &mut game, assets: &assets }), "the host's, not this seat's");
    assert_eq!(press_and_wait(&mut screen, &mut game, &assets, x, y), Transition::Stay);
    assert!(game.prefs.battle_zoomed_out, "a network game holds the row");
    let said = game.net.notice.take().map(|(text, _)| text);
    assert_eq!(said.as_deref(), Some(l2_game::screens::battlefield::ZOOM_HELD), "and says why");
}

/// C467: a `prefs.ini` from before the white box went. Ablation: refuse an unknown key in `prefs::set`.
#[test]
fn a_prefs_file_with_the_old_minimap_box_loads_and_drops_it() {
    let p = Prefs { battle_zoomed_out: true, ..Prefs::default() };
    let text = l2_game::prefs::encode(&p);
    assert!(!text.contains("MinimapView"));
    for on in ["0", "1"] {
        let old = text.replace("BattleZoomedOut=", &format!("MinimapView={on}\t; ours, C307\nBattleZoomedOut="));
        assert_ne!(old, text);
        let back = l2_game::prefs::decode(&old);
        assert_eq!(back, p);
        assert_eq!(l2_game::prefs::encode(&back), text);
    }
}
