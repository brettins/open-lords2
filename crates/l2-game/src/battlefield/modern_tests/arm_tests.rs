//! #168, Modern's armed `A`: what the pointer shows and what cancels it. [I] ours, C272.

use super::*;
use crate::input::Event;
use crate::screen::{Ctx, Machine, ScreenId};

/// Ablate `is_armed` in `cursor` or its selection test, the stale drop in `m_key` or `update_hover`, `disarm` in `m_overview`, `Key::Escape` in `m_key`, or `!armed` in `Machine`.
#[test]
fn an_armed_a_shows_the_attack_cursor_and_escape_disarms_before_quitting() {
    let mut b = seat();
    let a = units_of(&b, ME)[0];
    let p = man_px(&mut b, a);
    click(&mut b, p, false);
    let free = (0..VIEW_ROWS * VIEW_COLS)
        .map(|i| ((b.cam.0 + i % VIEW_COLS) as u8, (b.cam.1 + i / VIEW_COLS) as u8))
        .find(|&(x, y)| b.runner.occupant_of(x, y).is_none())
        .expect("an empty cell in view");
    b.pointer = cell_px(&b, free);
    b.update_hover();
    b.m_key(Key::Char('A'), false);
    assert_eq!(b.cursor(), Cursor::Attack, "armed over open ground");
    b.m_right_click(OVERVIEW.x + 4, OVERVIEW.y + 4, false);
    assert!(!b.armed && b.outbox.is_empty(), "right on the overview only disarms");
    b.m_key(Key::Char('A'), false);
    let held = std::mem::take(&mut b.sel);
    b.m_key(Key::Char('Z'), false);
    b.sel = held;
    assert!(!b.is_armed(), "an arm without a live selection is dropped, not revived");
    b.m_key(Key::Char('A'), false);
    let held = std::mem::take(&mut b.sel);
    b.update_hover();
    b.sel = held;
    assert!(!b.is_armed(), "the pointer moving drops a dead arm too");
    b.m_key(Key::Char('A'), false);
    let (mut game, assets) = (crate::Game::new(5), crate::game::Assets::placeholder());
    game.battle = Some(Box::new(b));
    let mut m = Machine::new(ScreenId::Battlefield);
    m.handle(Event::KeyDown(Key::Escape), &mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.ids(), vec![ScreenId::Battlefield], "the first Escape only disarms");
    assert_eq!(game.battle.as_ref().unwrap().cursor(), Cursor::Move);
    m.handle(Event::KeyDown(Key::Escape), &mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.ids().len(), 2, "the second asks to quit");
}

/// C442. Ablate the `aims_at_hut` arm in `cursor`: a hut shows the move cursor. Ablate `side == SIDE_B` in `may_burn`:
/// the garrison's shows the attack one.
#[test]
fn a_hut_under_a_besiegers_pointer_shows_the_attack_cursor() {
    for (side, want) in [(l2_sim::SIDE_B, Cursor::Attack), (l2_sim::SIDE_A, Cursor::Move)] {
        let mut b = seat();
        b.runner.siege.is_siege = true;
        let unit = units_of(&b, ME)[0];
        hold(&mut b, unit);
        for m in b.sel.clone() {
            b.runner.fighters[m as usize].side = side;
        }
        let free = (0..VIEW_ROWS * VIEW_COLS)
            .map(|i| ((b.cam.0 + i % VIEW_COLS) as u8, (b.cam.1 + i / VIEW_COLS) as u8))
            .find(|&(x, y)| b.runner.occupant_of(x, y).is_none())
            .expect("an empty cell in view");
        b.pointer = cell_px(&b, free);
        b.update_hover();
        assert_eq!(b.cursor(), Cursor::Move, "open ground");
        b.runner.field.cells[free.1 as usize * 80 + free.0 as usize].surface = l2_sim::fire::SURFACE_BRIDGE;
        assert_eq!(b.cursor(), want, "{side:?}");
    }
}
