//! C451 with C465: the season's arrow in the top bar is the map's, and an open box keeps its press and its tip.

use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::message::{category, Record};
use l2_game::screen::{Ctx, ScreenId};
use l2_game::screens::{county::Panel, map::SEASON_ARROW};
use l2_game::tooltip;

use super::scroll::{busy, click, close, frames, on_the_map, open};

const ARROW: (i32, i32) = (SEASON_ARROW.x + 2, SEASON_ARROW.y + 2);

/// Ablation: `tips_reach`'s `panel`, for the village and the tax page.
#[test]
fn the_seasons_arrow_answers_only_on_the_bare_map() {
    let a = Assets::placeholder();
    let letter = Record { to: 1, group: 0x10E, ..Record::default() };
    let offer = Record { to: 1, from: 2, group: 248, category: category::ALLIANCE_PROMPT, ..Record::default() };
    for (over, letter) in [
        (None, None),
        (None, Some(letter)),
        (None, Some(offer)),
        (Some(ScreenId::Village(1)), None),
        (Some(ScreenId::County(1, Panel::Tax)), None),
    ] {
        let mut g = busy(true);
        g.prefs.tip_screens = false;
        g.presentation_quirks.letters_wait_to_be_read = true;
        let mut m = on_the_map(&mut g, &a);
        while m.top_id() == Some(ScreenId::Message) {
            close(&mut m, &mut g, &a);
            frames(&mut m, &mut g, &a, 3);
        }
        if let Some(id) = over {
            m.push(id);
        }
        if let Some(r) = letter {
            assert!(g.messages.enqueue(r, 1));
            frames(&mut m, &mut g, &a, 3);
            assert_eq!(m.top_id(), Some(ScreenId::Message));
        }
        let bare = over.is_none() && letter.is_none();
        m.handle(Event::Pointer { x: ARROW.0, y: ARROW.1 }, &mut Ctx { game: &mut g, assets: &a });
        let tip = (0..70).find_map(|_| {
            frames(&mut m, &mut g, &a, 1);
            m.tooltips().shown().map(|t| t.id)
        });
        assert_eq!(tip, bare.then_some(tooltip::SEASON), "{over:?} {letter:?}");
        let before = open(&g);
        click(&mut m, &mut g, &a, ARROW.0, ARROW.1);
        frames(&mut m, &mut g, &a, 3);
        if bare {
            assert_eq!(open(&g).map(|o| o.0), Some(category::SEASON));
        } else {
            assert_eq!(open(&g), before, "{over:?} {letter:?}");
        }
    }
}
