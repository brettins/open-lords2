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
    options::set_all_quirks(true, &mut game);
    assert_eq!(game.kingdom.options.quirks, played);
    for q in Quirk::ALL {
        l2_game::command::Order::run(l2_game::command::SetQuirk { quirk: *q, reproduced: false }, &mut game);
    }
    assert_eq!(game.kingdom.options.quirks, played, "no seat changes the rules under the others");
    assert_eq!(options::quirk_note(&game), options::QUIRK_NOTE_ONLINE);
    game.net.lockstep = false;
    assert_eq!(options::quirk_note(&game), options::QUIRK_NOTE);
    // Ablations: the `Some(_)` arm of `quirk_note`; `restore_own` in `leave::to_front_end`.
    let own = Quirks::FAITHFUL;
    game.net.own_fixes = Some(own);
    game.kingdom.options.quirks = own.online();
    assert_eq!(options::quirk_note(&game), options::QUIRK_NOTE_ALONE);
    l2_game::screens::leave::to_front_end(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!((game.kingdom.options.quirks, game.net.own_fixes), (own, None), "at the front end the page is the player's own");
}
