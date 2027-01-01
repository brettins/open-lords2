//! `CLAUDE.md` rule 5. The middle column is `Screen_FrameInput`'s
//! (`0x0042FF10`) own dispatch order, which is a **ladder of guards**: the first
//! one that consumes the input ends the frame. Ours is the same ladder in the
//! same order, and where a guard declines we fall through.
//!
//! | # | arm | the original |
//! |---|---|---|
//! | 1 | the menu bar's three titles | `Menu_OpenDropdown` `0x0040DECA` — [`crate::screens::menubar`] |
//! | 2 | the pointer at the edge of the screen scrolls one cell | `Map_EdgeScroll` `0x00432221` |
//! | 3 | five buttons at (480, 448) | `FUN_004329A4` `0x004329A4`, table `0x004DC710` |
//! | 4 | left press on the field starts a box | `FUN_0043BF07` `0x0043BF07` |
//! | 5 | left release on the ground orders | `FUN_0043C57D` `0x0043C57D` |
//! | 6 | left press on a banner drops that man | `FUN_0043C2A9` `0x0043C2A9` |
//! | 7 | **right release clears the selection** | `FUN_0043C55C` `0x0043C55C` |
//! | 8 | the overview panel orders, or looks | `BattleMap_Click` `0x00432443` |
//! | 9 | the pointer picks one of four cursors | `Battle_Frame` `0x004B99C0`'s ladder |
//! | 10 | `1` … `9` recall a group | `FUN_0043C910` `0x0043C910` |
//! | 11 | `Ctrl` + `1` … `9` store one | `FUN_0043C885` `0x0043C885` |
//! | 12 | `H` forms a line | `FUN_0043C77A(0)` `0x0043C77A` |
//! | 13 | `V` forms a column | `FUN_0043C77A(1)` |
//! | 14 | `F2` cycles the debug panel | `0x004B29BE` — [`crate::debug_keys`] |
//! | 15 | the arrow keys walk the debug figure | `0x004B29BE` — [`crate::debug_keys`] |
//! | 16 | a right release dismisses the message scroll | `FUN_0047685D` — not this screen's |
//!
//! | # | arm | the original |
//! |---|---|---|
//! | 17 | the box follows the pointer | `FUN_0043BF07`'s held branch |
//! | 18 | release commits it | `FUN_0043BF07`'s release branch, `FUN_00479CF7` |
//! | 19 | **a double click commits it too** | the same branch's second test |
//! | 20 | right release cancels | inline, `g_screenId = 0x29` |
//! | 21 | the pointer leaving the field cancels | inline, `g_battleHoverOnField == 0` |
//! | 22 | the cursor is forced to the plain arrow | `Battle_Frame`'s ladder |
//!
//! | # | arm | the original |
//! |---|---|---|
//! | 23 | a right release skips the five-thousand-frame wait | inline, `DAT_00568470 = 0x1389` |
//! | 24 | the wait itself | `Battle_CheckOutcome` `0x00477DFC` |
//!
//! **The bar was not drawn here at all.** `Screen_DrawMenuBar` (`0x00419C78`)
//! guards itself on a list of screen ids it *refuses* — `0x08 … 0x0D`, `0x17`,
//! `0x1B … 0x20`, `0x22`, `0x2C … 0x2F` — and `0x29`, `0x2A` and `0x2B` are in
//! none of them, so the original paints the bar through the whole of a battle.
//!
//! The
//! drop-down painter, `FUN_0040C725`, is a two-way branch per row — `0x18` on a
//! plate for the row under the pointer, `0x3F` for every other — with no third
//! colour, no skip and no flag; `FUN_0040E099` hit-tests every row and
//! `FUN_0040DD92` dispatches whatever it returns. Not one of the sixteen
//! handlers reads `g_battlePhase`, and neither does `Menu_OpenDropdown`. So
//! **File > Save, File > Load, File > New Game and File > Quit are live in a
//! battle**, as are all five Options rows and all seven Help rows.
//!
//! The game *does* ship a greyed-item widget — `FUN_0040CB7C` paints a third
//! colour, `1`, when `FUN_0040CB4E(DAT_0058FCC0[id])` is set, over 20-byte
//! records with a visibility short at `+0x0E` — and it is **dead code**:
//!
//! `FUN_0040E12E`, its only entry point, has no callers anywhere in the binary,
//! and `DAT_0058FCC0` is written by nothing outside that cluster. **[V]**
//!
//! What a battle *does* take off the bar is two things, both inside
//! `Screen_DrawMenuBar` itself and both on `g_battlePhase == 0`: the per-realm
//! shield banners, and the year with its season. Four more painters check the
//! same flag and none of them is a menu: `Screen_DrawEndTurn` (`0x0041A734`),
//! the turn timer (`FUN_0041A639`), the minimap (`FUN_00410F4B`) and
//! `CountyStrip_Draw` (`0x0040F7D3`), which returns at once when
//! `g_battlePhase != 0`. The last two are why the campaign sidebar is not on
//! this screen: the frame loop paints both every frame whatever the screen id
//! is, and a battle is the one thing that stops them.
//!
//! Two of the five buttons open `Ui_OpenConfirm` (`0x0040E6F2`), screen `0x1E`:
//! [`crate::screens::confirm`], prompts 10/12, 10/11, 10/9. `Battle_Frame`
//! 0x004B99C0 steps the men while `g_screenId < 0x2B`, so the fight runs under it.
//!
//! `Screen_BattleOutcome` (`0x00423241`) has three arms. The short window is
//! the one with animations off. The animated arm — `g_optAnimations` set and
//! the local player one of the two sides — dims the field, draws a taller
//! window with a 402 × 194 recess at (39, 72) and moves its text down 168
//! pixels, and `Battle_CheckOutcome` then plays one of
//! [`crate::movie::battle_films`] in the recess; when the film ends the banner
//! goes with it. The third arm — `g_battleChoiceOwner == 0`, a battle between
//! two other realms — is the neutral pair 12/13. Which pair is
//! `Battle_SelectOutcomeBanner`'s four-way siege reading, [`outcome_banner`].

mod view;
pub use view::*;

use l2_sim::terrain::DIM;

use crate::battlefield::{
    Button, LiveBattle,
};
use crate::input::{Event, Rect};
use crate::press::Widget;
use crate::screen::{Ctx, ScreenId, Transition};
use crate::screens::confirm::Ask;
use crate::turn::TurnStep;

/// `L2.eng` group 10 — the game's directory of confirmable actions.
pub const GROUP_CONFIRM: usize = 10;
/// `L2.eng` group 32 index 0 — what `FUN_00423B4F` prints across the bottom of
/// a paused battlefield.
pub const GROUP_PAUSED: usize = 32;
/// `FUN_00423B4F`: "Battle Paused", in the heading font at (0x10E, 0x1AE). [V]
pub const PAUSED_Y: i32 = 0x1AE;
/// `L2.eng` group 82 — the seven outcome heading/body pairs, drawn on `0x2B`.
pub const GROUP_BANNER: usize = 82;

/// `Ui_OpenConfirm(prompt, 0xA0, 0xA0, …)` and `Screen_ConfirmBox`
/// (`0x0040CCFA`): a 14 × 8 cell box at `(0xA0 − 0x10, 0xA0 − 0x10)`.
pub const CONFIRM_BOX: Rect = Rect::new(0xA0 - 0x10, 0xA0 - 0x10, 14 * 16, 8 * 16);
pub const CONFIRM_COLS: i32 = 14;
pub const CONFIRM_ROWS: i32 = 8;
/// `g_confirmWidgets` (`0x004DD310`), offset by `(g_confirmX, g_confirmY)`.
pub const CONFIRM_YES: Rect = Rect::new(0xA0 + 64, 0xA0 + 46, 32, 32);
pub const CONFIRM_NO: Rect = Rect::new(0xA0 + 112, 0xA0 + 50, 32, 32);

/// Both are `Widget_Test` kind **5**, read out of `0x004DD310` and `0x004DD328`:
///
/// Order matters: index 0 is hotspot id **1**, the tick, and index 1 is id
/// **0**, the cross. `Ui_ConfirmClicked` (`0x00434E1F`) is
/// `g_confirmAnswer = g_uiHotspotId; (*g_confirmCallback)();` — the answer *is*
/// the hotspot id.
pub const CONFIRM_WIDGETS: [Widget; 2] = [
    Widget::new(CONFIRM_YES, crate::arm!("0x00434E1F/confirm-yes", Delayed)),
    Widget::new(CONFIRM_NO, crate::arm!("0x00434E1F/confirm-no", Delayed)),
];

/// `Screen_BattleOutcome` (`0x00423241`)'s short window —
/// `FUN_004093E0(0x10, 0x90, 0x1C, 0x0A)` — and the three things inside it.
pub const OUTCOME_BOX: Rect = Rect::new(0x10, 0x90, 0x1C * 16, 0x0A * 16);
pub const OUTCOME_COLS: i32 = 0x1C;
pub const OUTCOME_ROWS: i32 = 0x0A;
pub const OUTCOME_OK: (i32, i32) = (0x1A0, 0x100);
pub const OUTCOME_HEAD: (i32, i32) = (0x30, 0xA8);
/// `FUN_0040328E(0x52, pair*2 + 1, 0x30, 0xE0, 0x180, 100, 0, 0, …)`.
pub const OUTCOME_BODY: (i32, i32, i32) = (0x30, 0xE0, 0x180);

pub struct BattlefieldScreen {
    redraw: bool,
    outcome_seen: bool,
    overview: Overview,
    /// **Which tile sheets and which palette this battle runs under** —
    /// `Battle_LoadAssets`' `g_battleIsSiege` / `DAT_0057C910` ladder, cached
    /// because [`Screen::palette`] is handed no world. Written by
    /// [`Screen::update`] and by [`Screen::draw`], both of which the presenter
    /// runs before it asks for a palette.
    ground: l2_view::scene::Ground,
    /// `DAT_004E5B18`, the keep banner's eight-frame cycle —
    /// `BattleBanner_Draw` (`0x004BD574`) steps it on `g_pulse80` and wraps it
    /// past 7. Stepped here because `Screen::draw` is handed no clock.
    banner: Banner,
    icons: view::icons::IconPlates,
    /// C414, #639: a card's battle is drawn at this zoom, not the window's.
    pub(crate) picture: Option<l2_view::fine::Ratio>,
}

impl BattlefieldScreen {
    pub fn new() -> BattlefieldScreen {
        BattlefieldScreen {
            redraw: true,
            outcome_seen: false,
            overview: Overview::new(),
            ground: l2_view::scene::Ground::Field,
            banner: Banner::default(),
            icons: Default::default(),
            picture: None,
        }
    }

    /// `g_units[g_battleArmyB] + 0x02` — the garrison's shield, a copy of its
    /// realm's `+0x0A`. `g_battleArmyB` is the side-0 army, which in a siege is
    /// the defender. A field battle has no keep cell, so it has no banner.
    fn banner_of(&self, ctx: &Ctx) -> Option<(u8, u8)> {
        let live = ctx.game.battle.as_ref()?;
        if !live.is_siege() {
            return None;
        }
        // [V] `FUN_0042BA40` (`0x0042BA40`) writes `g_units[g_battleArmyB].shield` from the defending realm.
        let owner = crate::command::side_owner(ctx.game, live, l2_sim::SIDE_A)?;
        let shield = ctx.game.kingdom.realms.get(owner as usize)?.shield_index;
        Some((shield, self.banner.phase))
    }

    fn note_ground(&mut self, ctx: &Ctx) -> bool {
        let was = self.ground;
        self.ground = ground_of(ctx.game.battle.as_deref());
        was != self.ground
    }

    /// `None` is `Screen_DrawBattlefield`'s pass (`0x004233F7`); else one `Battle_Frame` (`0x004B99C0`) of a frame so wide.
    pub(crate) fn step_overview(&mut self, ctx: &Ctx, frame_w: Option<i32>) -> bool {
        let Some(live) = ctx.game.battle.as_ref() else { return false };
        let Some(sheets) =
            ctx.assets.battle.as_ref().and_then(|a| a.ground(self.ground).overview.as_ref())
        else {
            return false;
        };
        let occupants = overview_occupants(ctx.game, live);
        let Some(frame_w) = frame_w else {
            return self.overview.enter(live, &occupants, sheets);
        };
        // [D] C307: our own *Minimap box* stands in the outline's place.
        let outlined = !ctx.game.prefs.minimap_view_on();
        let cam = live.camera_at(frame_w, self.zoom_of(ctx));
        self.overview.frame(live, &occupants, sheets, cam, outlined);
        true
    }

    fn zoom_of(&self, ctx: &Ctx) -> l2_view::fine::Ratio {
        self.picture.unwrap_or_else(|| zoom(ctx.game, ctx.assets))
    }

    fn live<'a>(ctx: &'a mut Ctx) -> Option<&'a mut LiveBattle> {
        ctx.game.battle.as_deref_mut()
    }

    /// The five buttons, in table order — `FUN_004329A4`'s `Hotspot_Test`.
    ///
    /// // arm: 0x004329A4/buttons left-press
    fn press_button(&mut self, ctx: &mut Ctx, b: Button) -> Transition {
        let is_siege = ctx.game.battle.as_ref().is_some_and(|l| l.is_siege());
        let garrison_is_local = crate::command::holds_garrison(ctx.game, ctx.game.player);
        // #160: a seated battle's other side reads 2 and has no Retreat or Autocalc.
        let chooses = crate::command::battle_choice(ctx.game, ctx.game.player) == 1;
        let Some(live) = BattlefieldScreen::live(ctx) else { return Transition::Pop };
        match b {
            Button::Pause => {
                live.press_pause();
            }
            // Ui_OpenConfirm 0x0040E6F2 is screen 0x1E, the one `ConfirmScreen`.
            Button::Retreat => {
                if let Some(p) = live.press_retreat().filter(|_| chooses) {
                    return Transition::Push(ScreenId::Confirm(Ask::battle(p)));
                }
            }
            Button::Sally => {
                let _ = is_siege;
                let _ = live.press_sally(garrison_is_local);
            }
            Button::Charge => {
                live.press_charge();
            }
            Button::Autocalc => {
                if let Some(p) = live.press_autocalc().filter(|_| chooses) {
                    return Transition::Push(ScreenId::Confirm(Ask::battle(p)));
                }
            }
        }
        self.redraw = true;
        Transition::Stay
    }

    fn settle(&mut self, ctx: &mut Ctx) -> Transition {
        // `Battle_CheckOutcome` (`0x00477DFC`, `00470000.c:3452-3469`) tests
        // `DAT_0057A0F0` before anything else: a skirmish skips
        // `Battle_ReturnToCampaign` and goes to `0x2E`. `screens/ratings/end.rs`.
        if ctx.game.battle.as_ref().is_some_and(|b| b.skirmish) {
            let live = ctx.game.battle.take().expect("tested above");
            // C245: a skirmish starts from setup/, local and never deferred.
            debug_assert!(!live.deferred && !ctx.game.net.lockstep, "a skirmish in a network game");
            crate::engagement::rally_out(&mut ctx.game.kingdom, &live.runner);
            let side = ctx.game.battle_master.local_side();
            let other = if side == l2_sim::SIDE_A { l2_sim::SIDE_B } else { l2_sim::SIDE_A };
            let ending = crate::screens::ratings::ending_of(live.conclusion, side);
            let (mine, theirs) = (live.runner.survivors(side), live.runner.survivors(other));
            // [V] FUN_00433DEB `00430000.c:1226-1232` has no Battle_WriteBackCasualties before
            // FUN_0042C64F; Battle_CheckOutcome `00470000.c:3463` has. [I] so the sheet charges no losses.
            if !live.abandoned {
                ctx.game.battle_master.finish(mine, theirs, ending);
            } else if ctx.game.presentation_quirks.leaving_a_skirmish_is_a_withdrawal {
                // B359 fixed.
                ctx.game.battle_master.last.ending = crate::screens::ratings::Ending::Withdrew { local: true };
            }
            let (a, b) = crate::screens::ratings::score(&ctx.game.battle_master.last);
            let realms = ctx.game.battle_master.last.realms;
            let name = |r: u8| {
                ctx.game.player_names.get(r as usize).map_or(String::new(), |n| n.as_str().into())
            };
            let (mine_name, foe_name) = (name(realms.0), name(realms.1));
            // Score_Defaults (0x0042D179) fills the table once, at App_WinMain; our load builds a fresh `Game` without it. #457
            ctx.game.battle_master.seed_defaults(&ctx.assets.shell);
            let file = crate::screens::ratings::score_dat::path();
            ctx.game.battle_master.record_to_file(file.as_deref(), &mine_name, &foe_name, a, b);
            return Transition::Replace(ScreenId::Ratings);
        }
        match ctx.issue(crate::command::FinishBattle {}) {
            TurnStep::Report(_) => Transition::Replace(ScreenId::BattleResult),
            TurnStep::Ask(_) => Transition::Replace(ScreenId::BattlePrompt),
            TurnStep::Running | TurnStep::Done(_) | TurnStep::Stuck => Transition::Pop,
        }
    }

    /// `Screen_FrameInput`'s **epilogue**, which runs after every arm on every
    /// screen but `0x12`: `if ((left || right) && FUN_004323FE())`, and
    /// `FUN_004323FE` is `BattleMap_Click` while `g_battlePhase == 2`. So the
    /// overview panel is live on the field, during a drag, and under the outcome
    /// banner alike.
    fn epilogue(ctx: &mut Ctx, x: i32, y: i32, right: bool) -> bool {
        match BattlefieldScreen::live(ctx) {
            Some(live) => live.click_overview(x, y, right),
            None => false,
        }
    }

    /// #494: the epilogue under a box whose press reaches it. `BattleMap_Click`
    /// (`0x00432443`) looks or orders and leaves `g_screenId`, so the box stays (`00420000.c:7708`) [V].
    /// [D] Ours: no held pan (C307), and Modern's right press does nothing, because its right button orders (C272).
    pub(crate) fn press_under_a_box(ctx: &mut Ctx, event: Event) -> bool {
        let (x, y, right) = match event {
            Event::Click { x, y } => (x, y, false),
            Event::RightPress { x, y } => (x, y, true),
            _ => return false,
        };
        BattlefieldScreen::refit(ctx, event.at());
        let shift = ctx.game.shift_held;
        let Some(live) = BattlefieldScreen::live(ctx) else { return false };
        // `Battle_Frame` (`0x004B99C0`) runs `Battle_UpdateHover` (`0x0047ED9B`) under any screen
        // (`004b0000.c:6751`), so a pointer on the overview has no enemy or wood under it [V].
        live.point_at(x, y);
        if live.is_modern() {
            return !right && live.m_overview(x, y, false, shift);
        }
        BattlefieldScreen::epilogue(ctx, x, y, right)
    }

    /// C300, C272: the battle takes the frame's width and the seat's scheme before it reads an event.
    /// B399: `at` is the pointer, for the engine drawn under it.
    fn refit(ctx: &mut Ctx, at: Option<(i32, i32)>) {
        let scheme = ctx.game.prefs.battle_controls;
        let zoom = zoom(ctx.game, ctx.assets);
        let forget = ctx.game.presentation_quirks.overview_order_forgets_the_moat;
        if let Some(b) = ctx.game.battle.as_deref_mut() {
            b.fit(ctx.assets.frame_w, zoom);
            b.latch_controls(scheme);
            b.forget_surface = forget;
            let (x, y) = at.unwrap_or(b.pointer);
            let at = (b.wide.scale.to_plane(x), b.wide.scale.to_plane(y));
            let art = ctx.assets.battle.as_ref().filter(|_| b.is_modern() && b.view().contains(x, y));
            b.drawn_engine = art.and_then(|art| {
                l2_view::scene::engine_at(&b.runner, art, b.wide.camera(b.cam.0, b.cam.1), at, |f| b.is_enemy_engine(f))
            });
        }
    }
}

/// C291, #639 `[D]` ours: the zoom a battle is drawn at in this window.
pub fn zoom(game: &crate::game::Game, assets: &crate::game::Assets) -> l2_view::fine::Ratio {
    match game.battle_zoomed_out() {
        true => l2_view::fine::Ratio::zoomed(assets.window_scale),
        false => l2_view::fine::Ratio::ONE,
    }
}

impl Default for BattlefieldScreen {
    fn default() -> Self {
        BattlefieldScreen::new()
    }
}

/// **`Battle_SelectOutcomeBanner` (`0x00478419`)** — which of group 82's pairs,
/// and so which row of [`crate::movie::battle_films`].
fn outcome_banner(game: &crate::Game, live: &LiveBattle) -> usize {
    // Screen_BattleOutcome 0x00423241, `00420000.c:983-984`: owner 0 draws 0xC/0xD.
    if live.choice_owner == 0 {
        return 6;
    }
    let Some(c) = live.conclusion else { return 1 };
    let attacker_won = c.winner == l2_sim::SIDE_B;
    // `g_battleWinnerOwner` is the winner's `g_units[…].owner` (`00470000.c:3336-3383`) [V].
    let mine = crate::command::side_owner(game, live, c.winner) == Some(game.player);
    match (live.is_siege(), mine, attacker_won) {
        (false, true, _) => 0,
        (false, false, _) => 1,
        (true, true, true) => 2,
        (true, true, false) => 4,
        (true, false, true) => 5,
        (true, false, false) => 3,
    }
}


#[cfg(test)]
mod modern_screen_tests;
#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod banner_tests;
#[cfg(test)]
mod pan_tests;
#[cfg(test)]
mod cry_tests;
#[cfg(test)]
mod drag_scroll_tests;

/// C245. Ablation: the `debug_assert!` in `settle`'s skirmish arm.
#[cfg(test)]
#[test]
#[should_panic(expected = "a skirmish in a network game")]
fn a_skirmish_never_settles_under_lockstep() {
    use crate::screen::Screen;
    use l2_sim::{runner::Army, Troop};
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let a = [(Troop::Peasants, 20u16)];
    let runner = l2_sim::runner::BattleRunner::deploy_armies(
        field,
        0x5EED,
        Army { troops: &a, owner: 2, human: true },
        Army { troops: &a, owner: 1, human: true },
    );
    let mut b = crate::battlefield::LiveBattle::new(runner, 0, 0, 0, None, 1, 1);
    (b.skirmish, b.autocalc) = (true, true);
    let mut game = crate::Game::new(1);
    game.battle = Some(Box::new(b));
    game.net.lockstep = true;
    let assets = crate::game::Assets::placeholder();
    let mut s = BattlefieldScreen::new();
    s.update(&mut Ctx { game: &mut game, assets: &assets });
}
