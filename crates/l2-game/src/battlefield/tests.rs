#[cfg(test)]
use super::*;
#[cfg(test)]
use super::view::*;

#[cfg(test)]
use l2_sim::runner::BattleRunner;
#[cfg(test)]
use l2_sim::terrain::DIM;
#[cfg(test)]
use crate::input::Rect;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_five_buttons_tile_the_bottom_of_the_panel_and_nothing_else() {
        let mut last = BUTTON_ORIGIN.0;
        for b in Button::ALL {
            let r = b.rect();
            assert_eq!(r.x, last, "{b:?} does not abut its neighbour");
            assert_eq!((r.y, r.w, r.h), (0x1C0, 32, 32));
            last = r.x + r.w;
        }
        assert_eq!(last, 640, "the five buttons end at the right edge");
        assert_eq!(Button::at(0x1E0, 0x1C0), Some(Button::Pause));
        assert_eq!(Button::at(639, 479), Some(Button::Autocalc));
        assert_eq!(Button::at(0x1DF, 0x1C0), None, "one pixel left of the strip");
        assert_eq!(Button::at(0x1E0, 0x1BF), None, "one pixel above it");
    }

    /// The three banner layouts, straight out of `DAT_004D31F4`: the first
    /// three rectangles of each, the slot counts, and that none of them
    /// overlaps the overview panel above or the buttons below.
    #[test]
    fn the_banner_layouts_match_the_table_and_stay_between_the_panels() {
        assert_eq!(BannerLayout::for_count(0).slots, 12);
        assert_eq!(BannerLayout::for_count(12).slots, 12);
        assert_eq!(BannerLayout::for_count(13).slots, 18);
        assert_eq!(BannerLayout::for_count(18).slots, 18);
        assert_eq!(BannerLayout::for_count(19).slots, 50);
        assert_eq!(BannerLayout::for_count(80).slots, 50);

        assert_eq!(BANNERS_FEW.rect(0), Rect::new(488, 189, 45, 50));
        assert_eq!(BANNERS_FEW.rect(1), Rect::new(541, 189, 45, 50));
        assert_eq!(BANNERS_FEW.rect(3), Rect::new(488, 244, 45, 50));
        assert_eq!(BANNERS_SOME.rect(0), Rect::new(488, 186, 45, 35));
        assert_eq!(BANNERS_SOME.rect(1), Rect::new(541, 186, 45, 35));
        assert_eq!(BANNERS_SOME.rect(3), Rect::new(488, 223, 45, 35));
        assert_eq!(BANNERS_MANY.rect(0), Rect::new(484, 185, 22, 18));
        assert_eq!(BANNERS_MANY.rect(1), Rect::new(510, 185, 22, 18));
        assert_eq!(BANNERS_MANY.rect(6), Rect::new(484, 204, 22, 18));

        for l in [&BANNERS_FEW, &BANNERS_SOME, &BANNERS_MANY] {
            let last = l.rect(l.slots - 1);
            assert!(l.rect(0).y > OVERVIEW.y + OVERVIEW.h - 1, "banners start under the overview");
            assert!(last.y + last.h <= 0x1C0, "banners end above the buttons");
        }
    }

    /// `OVERVIEW` and `l2_view::scene`'s overview constants are the same four
    /// numbers out of `FUN_004BC107(…, 0x1E0, 0x18, 2)` and `FUN_004BC020(…,
    /// 0x50, 0x50, …)`, so they may not drift apart: the painter uses one and
    /// `BattleMap_Click` uses the other.
    #[test]
    fn the_overview_rect_is_the_raster_the_painter_fills() {
        use l2_view::scene::{OVERVIEW_ORIGIN_X, OVERVIEW_ORIGIN_Y, OVERVIEW_SCALE, OVERVIEW_SIDE};
        assert_eq!((OVERVIEW.x, OVERVIEW.y), (OVERVIEW_ORIGIN_X, OVERVIEW_ORIGIN_Y));
        assert_eq!((OVERVIEW.w, OVERVIEW.h), (OVERVIEW_SIDE as i32, OVERVIEW_SIDE as i32));
        assert_eq!(OVERVIEW_SCALE * l2_sim::terrain::DIM as i32, OVERVIEW_SIDE as i32);
        assert_eq!(OVERVIEW.y + OVERVIEW.h, 0xB8);
    }

    #[test]
    fn only_the_nine_digit_keys_are_control_groups() {
        assert_eq!(group_slot(b'1'), Some(0));
        assert_eq!(group_slot(b'9'), Some(8));
        assert_eq!(group_slot(b'0'), None, "0x30 is below the original's bound");
        assert_eq!(group_slot(b'A'), None);
    }

    #[test]
    fn the_viewport_is_fifteen_by_fourteen_tiles_at_the_top_left() {
        assert_eq!(VIEW, Rect::new(0, 24, 480, 448));
        assert!(!VIEW.contains(480, 100), "the panel is not the field");
        assert!(!VIEW.contains(100, 23), "nor the menu bar");
        assert!(VIEW.contains(479, 471));
    }

    #[test]
    fn the_camera_clamps_the_same_way_on_both_sides() {
        for (x, y) in [(-5, -5), (0, 0), (40, 40), (200, 200)] {
            let ours = (
                x.clamp(0, DIM as i32 - VIEW_COLS),
                y.clamp(0, DIM as i32 - VIEW_ROWS),
            );
            let theirs = l2_view::scene::Camera::clamped(x, y);
            assert_eq!((ours.0 as usize, ours.1 as usize), (theirs.x, theirs.y), "at {x},{y}");
        }
    }

    fn chasing(b: &LiveBattle, realm: u8) -> bool {
        let figs = &b.runner.sim.figures;
        b.runner.fighters.iter().filter(|f| figs[f.sim].owner == realm)
            .all(|f| figs[f.sim].state == l2_sim::State::Chasing)
    }

    /// `DAT_0055322C` is per process (Battle_ChargeButton 0x0043BD02), so each seat charges once.
    /// Ablation: `self.has_charged(realm)` in ops.rs -> `self.charged != 0`, and this fails.
    #[test]
    fn the_first_seat_to_charge_leaves_the_others_charge() {
        use l2_sim::{runner::Army, Troop};
        let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
        let a = [(Troop::Peasants, 20u16)];
        let runner = BattleRunner::deploy_armies(
            field,
            0x5EED,
            Army { troops: &a, owner: 2, human: true },
            Army { troops: &a, owner: 1, human: true },
        );
        let mut b = LiveBattle::new(runner, 0, 0, 0, None, 1, 1);
        b.apply(1, BattleOp::Charge);
        assert!(chasing(&b, 1) && !chasing(&b, 2));
        b.apply(2, BattleOp::Charge);
        assert!(chasing(&b, 2), "seat 2's charge was used up by seat 1's");
        assert!(b.has_charged(1) && b.has_charged(2));
        assert!(!b.press_charge(), "seat 1 has had its charge");
    }
}

