use super::*;

/// #300: in a network game a rule row is the host's and takes no click, the parent box
/// included; a presentation row is still the player's.
/// Ablations: `Home::Behavioural(_)` in `quirk_locked` back to its `fixed_online` guard;
/// the `lockstep` return in `SetQuirk::run`.
#[test]
fn a_network_game_holds_the_rule_rows_and_leaves_the_presentation_rows() {
    let (mut game, assets) = world();
    game.kingdom.options.quirks = Quirks::FAITHFUL.online();
    game.net.lockstep = true;
    let played = game.kingdom.options.quirks;
    let mut screen = OptionsScreen::new(Page::Quirks);
    for (i, row) in options::quirk_rows().iter().enumerate() {
        let before = options::quirk_ticked(*row, &game);
        let (x, y) = mid(hit(&mut screen, &mut game, &assets, i));
        click(&mut screen, &mut game, &assets, x, y);
        let rule = matches!(row.home, options::Home::Behavioural(_));
        assert_eq!(options::quirk_locked(*row, &game), rule, "{}", row.entry);
        assert_eq!(options::quirk_ticked(*row, &game) == before, rule, "{}", row.entry);
    }
    assert!(game.net.outbox.is_empty(), "a held row sent an order to every seat");
    // Ablation: the `notice` line in `set_quirk`.
    let said = game.net.notice.take().map(|(text, _)| text);
    assert_eq!(said.as_deref(), Some(options::QUIRK_HELD), "a held row says why");
    assert_eq!(game.kingdom.options.quirks, played);
    // C464. Ablation: `quirk_locked` out of `moves` in `set_quirk_choice`.
    l2_game::game::Experience::Enhanced.apply(&mut game.prefs);
    options::quirks_follow_prefs(&mut game);
    options::set_quirk_choice(1, &mut game);
    options::set_quirk_choice(0, &mut game);
    assert_eq!(game.kingdom.options.quirks, played);
    assert_eq!(l2_game::game::Experience::of(&game.prefs), Some(l2_game::game::Experience::Enhanced), "the page lost a rule change online");
    assert_eq!(game.prefs.set_aside, l2_game::game::Prefs::default().set_aside);
    for q in Quirk::ALL {
        l2_game::command::Order::run(l2_game::command::SetQuirk { quirk: *q, reproduced: false }, &mut game);
    }
    assert_eq!(game.kingdom.options.quirks, played, "no seat changes the rules under the others");
    game.net.lockstep = false;
    // Ablation: `restore_own` in `leave::to_front_end`.
    let own = Quirks::FAITHFUL;
    game.net.own_fixes = Some(own);
    game.kingdom.options.quirks = own.online();
    l2_game::screens::leave::to_front_end(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!((game.kingdom.options.quirks, game.net.own_fixes), (own, None), "at the front end the page is the player's own");
}
