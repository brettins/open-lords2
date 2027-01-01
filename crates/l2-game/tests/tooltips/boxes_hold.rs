//! C465: under `Prefs::boxes_hold` a tip shows only where a press would reach what it names.

use super::*;
use l2_game::message::{category, Record};
use l2_game::screens::{confirm::Ask, county, info, options::Page};

/// The first tip over `m` in the 70 ticks after the pointer comes to rest at `at`.
fn tip_at(m: &mut Machine, g: &mut Game, a: &Assets, at: (i32, i32)) -> Option<u8> {
    point(m, g, a, at.0, at.1);
    (0..70).find_map(|_| {
        tick(m, g, a);
        shown(m).map(|s| s.id)
    })
}

/// The Send supplies button, `FUN_00477320`'s id 13.
const SUPPLIES: (i32, i32) = (0x230, 0x1B8);

/// Ablation: `.filter(|_| reach)` in `run_tooltips`.
#[test]
fn an_open_box_shows_no_side_panel_tip() {
    let boxes = [
        ScreenId::Options(Page::Advanced),
        ScreenId::Options(Page::Display),
        ScreenId::Info(info::Target::Tile(0)),
        ScreenId::Confirm(Ask::Quit),
        ScreenId::Court,
        ScreenId::Supplies(1),
        ScreenId::Divide(0),
    ];
    for id in boxes {
        let (mut g, a, mut m) = campaign();
        g.prefs.boxes_hold = true;
        m.push(id);
        assert_eq!(tip_at(&mut m, &mut g, &a, SUPPLIES), None, "{id:?}");
        assert_eq!(m.top_id(), Some(id), "still up");
    }
}

/// Ablation: `Village` or `County` out of `tips_reach`.
#[test]
fn the_side_panels_own_pages_keep_its_tips() {
    let pages = county::PANELS.map(|p| Some(ScreenId::County(1, p))).into_iter().chain([None, Some(ScreenId::Village(1))]);
    for id in pages {
        let (mut g, a, mut m) = campaign();
        g.prefs.boxes_hold = true;
        if let Some(id) = id {
            m.push(id);
        }
        assert_eq!(tip_at(&mut m, &mut g, &a, SUPPLIES), Some(13), "{id:?}");
    }
}

/// *Retreat?* and *Autocalc battle?* over a battle. Ablation: `.filter(|_| reach)` in `run_tooltips`, and the original's
/// campaign tip shows.
#[test]
fn a_battles_box_shows_no_tip() {
    for ask in [Ask::Retreat, Ask::Autocalc] {
        for (holds, want) in [(false, Some(13)), (true, None)] {
            let (mut g, a, mut m) = battle::battlefield();
            g.prefs.boxes_hold = holds;
            m.push(ScreenId::Confirm(ask));
            assert_eq!(tip_at(&mut m, &mut g, &a, SUPPLIES), want, "{ask:?}, holds {holds}");
        }
    }
    let (mut g, a, mut m) = battle::battlefield();
    g.prefs.boxes_hold = true;
    assert_eq!(tip_at(&mut m, &mut g, &a, SUPPLIES), Some(0x19), "the field itself");
}

/// A plain letter takes the tip that was showing and gives none; a lord's request leaves all but End turn's. Ablations: the
/// `drop_tip` under `!reach`; `letter_holds` in `tips_reach`.
#[test]
fn a_letter_shows_the_tips_of_what_it_leaves_open() {
    for (group, category, supplies) in [(130, category::NOTICE, None), (248, category::ALLIANCE_PROMPT, Some(13))] {
        let (mut g, a, mut m) = campaign();
        g.prefs.boxes_hold = true;
        g.presentation_quirks.letters_wait_to_be_read = true;
        assert_eq!(tip_at(&mut m, &mut g, &a, END_TURN), Some(14));
        let player = g.player;
        assert!(g.messages.enqueue(Record { to: player, from: 2, group, category, ..Record::default() }, player));
        ticks(&mut m, &mut g, &a, 4);
        assert_eq!(m.top_id(), Some(ScreenId::Message));
        assert_eq!(shown(&m), None, "{category}: the tip under it goes");
        ticks(&mut m, &mut g, &a, 70);
        assert_eq!(shown(&m), None, "{category}: End turn");
        assert_eq!(tip_at(&mut m, &mut g, &a, SUPPLIES), supplies, "{category}");
    }
}
