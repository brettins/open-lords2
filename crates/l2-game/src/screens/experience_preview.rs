//! C414, `[D]` ours: the cards' pictures. Each is this install's own battle screen as its choice
//! draws it, a quarter of the frame's size: 640 x 480 for Classic, 852 x 480 for Enhanced.

use l2_formats::Palette;
use l2_sim::runner::{Army, BattleRunner};
use l2_sim::terrain::{CELLS, DIM};
use l2_sim::Troop;
use l2_view::canvas::{Clip, HEIGHT, WIDTH};
use l2_view::fine::{Ratio, FINE};
use l2_view::ink::nearest;
use l2_view::scene::OVERVIEW_ROWS_PER_FRAME;
use l2_view::Canvas;

use crate::battlefield::{LiveBattle, VIEW_COLS, VIEW_ROWS};
use crate::game::{Experience, Game};
use crate::screen::{Ctx, Frame, Screen};
use crate::screens::battlefield::BattlefieldScreen;
use crate::shell::font;

const SHRINK: usize = 4;
pub const H: i32 = (HEIGHT / SHRINK) as i32;
const SEED: u64 = 7;
/// The two armies' start cells, `terrain::build`'s layer codes `0x04` and `0x0F`, and the camera's middle between them.
const STARTS: [(u8, (usize, usize)); 2] = [(0x04, (40, 38)), (0x0F, (40, 29))];
const MIDDLE: (i32, i32) = (40, 34);
/// Water, code `0x09`: x, y, columns, rows.
const LAKE: [(usize, usize, usize, usize); 3] = [(10, 10, 14, 60), (24, 22, 3, 21), (27, 27, 2, 9)];
const TICKS: usize = 90;
const MINE: [(Troop, u16); 4] =
    [(Troop::Swordsmen, 12), (Troop::Pikemen, 8), (Troop::Archers, 8), (Troop::Knights, 6)];
const THEIRS: [(Troop, u16); 4] =
    [(Troop::Macemen, 12), (Troop::Swordsmen, 8), (Troop::Crossbowmen, 8), (Troop::Peasants, 8)];

const fn frame_w(e: Experience) -> usize {
    match e {
        Experience::Classic => WIDTH,
        Experience::Enhanced => 852,
    }
}

pub const fn width(e: Experience) -> i32 {
    (frame_w(e) / SHRINK) as i32
}

/// C414: drawn on C291's plane. #639: at [`Ratio::zoomed`] of the window's scale, so each of
/// its pixels is whole screen pixels.
pub struct Picture {
    w: i32,
    ratio: Ratio,
    pixels: Vec<u8>,
}

impl Picture {
    pub fn of(e: Experience, ctx: &Ctx, ratio: Ratio, palette: &Palette) -> Option<Picture> {
        let art = ctx.assets.battle.as_ref()?;
        let mut game = staged(e);
        let mut frame = Canvas::new(frame_w(e), HEIGHT);
        frame.origin = Frame::wide_origin(frame_w(e) as i32);
        let ctx = Ctx { game: &mut game, assets: ctx.assets };
        let mut battle = BattlefieldScreen::new();
        battle.picture = Some(if ctx.game.battle_zoomed_out() { Ratio::FINE } else { Ratio::ONE });
        // `Overview_Step` (`0x004BC1D1`) paints it whole, `0x004BCBDC` flags the view's edge, twenty steps of four rows paint that.
        for _ in 0..=DIM / OVERVIEW_ROWS_PER_FRAME {
            battle.step_overview(&ctx, Some(frame_w(e) as i32));
        }
        battle.draw(&ctx, &mut frame);
        let mut rgba = vec![0; frame.width * FINE * HEIGHT * FINE * 4];
        frame.to_rgba_at(art.palette(), FINE, &mut rgba);
        let to = (ratio.to_plane_up(width(e)) as usize, ratio.to_plane_up(H) as usize);
        let pixels = shrink(&rgba, (frame.width * FINE, HEIGHT * FINE), to, palette);
        Some(Picture { w: width(e), ratio, pixels })
    }

    pub fn draw(&self, canvas: &mut Canvas, x: i32, y: i32) {
        canvas.fill_rect(x - 1, y - 1, self.w + 2, H + 2, font::TEXT);
        let r = self.ratio;
        let (w, h) = (r.to_plane_up(self.w), r.to_plane_up(H));
        canvas.fine_page(r, Clip::new(x, y, x + self.w, y + H), |col, row| {
            self.pixels[(row.min(h - 1) * w + col.min(w - 1)) as usize]
        });
    }
}

fn shrink(rgba: &[u8], from: (usize, usize), to: (usize, usize), palette: &Palette) -> Vec<u8> {
    let mut known = vec![None; 1 << 15];
    l2_view::shrink::sums(from, to, |x, y| std::array::from_fn(|c| rgba[(y * from.0 + x) * 4 + c]))
        .map(|(sum, n)| {
            let [r, g, b] = sum.map(|c| c / n / 8);
            let known = &mut known[(r << 10 | g << 5 | b) as usize];
            *known.get_or_insert_with(|| nearest(palette, [r, g, b].map(|c| (c * 8 + 4) as u8)))
        })
        .collect()
}

/// C414: the pictures' own battle and `Game`.
fn staged(e: Experience) -> Game {
    let mut layer = vec![0; CELLS];
    for (x, y, w, h) in LAKE {
        (y..y + h).for_each(|row| layer[row * DIM + x..row * DIM + x + w].fill(0x09));
    }
    STARTS.iter().for_each(|&(code, (x, y))| layer[y * DIM + x] = code);
    let field = l2_sim::terrain::build(&layer, SEED as u32);
    let mut runner = BattleRunner::deploy_armies(
        field,
        SEED,
        Army { troops: &THEIRS, owner: 2, human: false },
        Army { troops: &MINE, owner: 1, human: false },
    );
    [1, 2].into_iter().for_each(|owner| runner.charge_all(owner));
    (0..TICKS).for_each(|_| runner.step());
    let mut game = Game::new(SEED);
    game.player = 1;
    e.apply(&mut game.prefs);
    game.kingdom.realms[1].shield_index = 5;
    game.kingdom.realms[2].shield_index = 1;
    let mut live = LiveBattle::new(runner, 1, 2, 0, None, 1, 1);
    live.paused = false;
    live.cam = (MIDDLE.0 - VIEW_COLS / 2, MIDDLE.1 - VIEW_ROWS / 2);
    live.latch_controls(game.prefs.battle_controls);
    live.select_all();
    game.battle = Some(Box::new(live));
    game
}
