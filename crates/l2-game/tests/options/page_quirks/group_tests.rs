use super::*;
use l2_game::screens::options::{group_ticked, quirk_rows, quirk_ticked, QuirkItem};
use l2_kingdom::Section;

fn press_group(screen: &mut OptionsScreen, game: &mut Game, assets: &Assets, section: Section) {
    let at = options::quirk_items().iter().position(|it| *it == QuirkItem::Heading(section)).unwrap();
    while !(screen.quirk_top()..screen.quirk_top() + options::QUIRK_ROWS).contains(&at) {
        arrow(screen, game, assets, true);
    }
    let (x, y) = mid(OptionsScreen::quirk_hit(false, screen.quirk_top(), at - screen.quirk_top()));
    click(screen, game, assets, x, y);
}

/// C444: a heading's box ticks its whole group, from none or part of it, and clears it from all, and moves no other group.
/// Ablation: the `QuirkItem::Heading` arm of `toggle_item`; `== clear` in `toggle_group` turned round.
#[test]
fn a_headings_box_turns_its_group_on_and_off() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    for section in Section::ALL {
        let others = |game: &Game| quirk_rows().into_iter().filter(|r| r.section != section).map(|r| quirk_ticked(r, game)).collect::<Vec<_>>();
        let before = others(&game);
        assert_eq!(group_ticked(section, &game), Some(false));
        press_group(&mut screen, &mut game, &assets, section);
        assert_eq!(group_ticked(section, &game), Some(true), "{section:?}");
        let one = quirk_rows().into_iter().find(|r| r.section == section).unwrap();
        options::set_quirk(one, true, &mut game);
        assert_eq!(group_ticked(section, &game), None, "{section:?}: part of it");
        press_group(&mut screen, &mut game, &assets, section);
        assert_eq!(group_ticked(section, &game), Some(true), "{section:?}: part of it fills");
        press_group(&mut screen, &mut game, &assets, section);
        assert_eq!(group_ticked(section, &game), Some(false), "{section:?}");
        assert_eq!(others(&game), before, "{section:?} moved another group");
    }
}

/// C444: Space on a heading the arrow keys reached. Ablation: `step_quirk` over the bugs alone.
#[test]
fn space_on_a_heading_ticks_its_group() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    for k in [Key::Down, Key::Space] {
        screen.handle(Event::KeyDown(k), &mut Ctx { game: &mut game, assets: &assets });
    }
    assert_eq!(group_ticked(Section::Battles, &game), Some(true));
}

/// C444, #300: in a network game a group's box moves the player's own rows only, both ways, and the held ones say why.
/// Ablation: the `!quirk_locked` filter, or `held ||`, out of `toggle_group`.
#[test]
fn a_groups_box_leaves_a_network_games_held_rows() {
    let (mut game, _) = world();
    game.net.lockstep = true;
    let held = game.kingdom.options.quirks;
    let mut mixed = 0;
    for section in Section::ALL {
        let own: Vec<_> = quirk_rows().into_iter().filter(|r| r.section == section && !options::quirk_locked(*r, &game)).collect();
        mixed += usize::from(!own.is_empty() && own.len() < quirk_rows().iter().filter(|r| r.section == section).count());
        for want in [true, false] {
            game.net.notice = None;
            options::toggle_group(section, &mut game);
            assert!(own.iter().all(|r| quirk_ticked(*r, &game) == want), "{section:?} {want}");
            if own.is_empty() {
                assert_eq!(game.net.notice.take().map(|(t, _)| t).as_deref(), Some(options::QUIRK_HELD), "{section:?}");
            }
        }
    }
    assert!(mixed > 0, "no group has both kinds; this proves less");
    assert_eq!(game.kingdom.options.quirks, held);
    assert!(game.net.outbox.is_empty());
}
