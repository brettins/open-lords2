//! That row was written from the two files the painter loads — `gateway.pl8`
//! and `panels2.pl8` — which are indeed the front end's artwork. The strings
//! settle it the other way. `FUN_0041E1DD` draws **`L2.eng` group 36**, and
//! group 36 is:
//!
//! with two map names out of group 101 between them: the one just fought over
//! (`DAT_00553E78`) and, on a win, the one coming next (`g_scenarioIndex`).
//!
//! **[V]** — three branches, each of which reads as one whole sentence, and the
//! `g_scenarioIndex` lookup only happens in the branch that mentions a *next*
//! country.
//!
//! The third branch is the end of the campaign: when the progress counter
//! `DAT_0053F258` reaches 8 the painter drops indices 2 and 3 and draws 9
//! through 15 instead — *"The whole of Christendom … now lies firmly within
//! your iron fist. You are just too good at this! So may we suggest the custom
//! game option…"* Eight maps, and the counter is compared against 8.
//!
//! ```text
//! Screen_DrawConquest():                                        0x0041E1DD
//!   if (DAT_0055302C == 2) { FUN_004B11CE(); return; }        nothing at all
//!   Music_Play(campaignMap < 8 ? "setup.wav" : "setup2.wav")
//!   File_ReadChunk("gateway.256", 0x004EA8A0, 0x300, 0)          the palette
//!   FUN_00408FCB("gateway.pl8", 0x1E0)             the whole 640 x 480 ground
//!   File_ReadChunk("panels2.pl8", scratch, 160000, 0)
//!   FUN_00409346(panels2, 0x70, 8, 0x1A, campaignMap < 8 ? 0x0E : 0x12)
//!                                       (112, 8), 416 x 224 or 416 x 288
//!   DAT_0058FE2C = 1                        drop capitals on for every line
//!   won:                                              lost:
//!     Ui_DrawCentred(36,  0, 0x70, 0x20, 0x1A0, hd)     (36,  4, … 0x20, hd)
//!     Ui_DrawCentred(36,  1, 0x70, 0x40, 0x1A0, bd)     (36,  5, … 0x40, bd)
//!     Ui_DrawCentred(101, g_campaignLastMap, … 0x58, hd)      the same line
//!     Ui_DrawCentred(36,  2, 0x70, 0x80, 0x1A0, bd)     (36,  6, … 0x80, bd)
//!     Ui_DrawCentred(36,  3, 0x70, 0x98, 0x1A0, bd)     (36,  7, … 0x98, bd)
//!     Ui_DrawCentred(101, g_scenarioIndex, … 0xB0, hd)  (36,  8, … 0xB0, bd)
//!   finished (g_campaignMap >= 8):
//!     Ui_DrawCentred(36,  0, 0x70, 0x20, 0x1A0, hd)
//!     Ui_DrawCentred(36,  1, 0x70, 0x40, 0x1A0, bd)
//!     Ui_DrawCentred(101, g_campaignLastMap, 0x70, 0x58, 0x1A0, hd)
//!     Ui_DrawCentred(36, 9..15, 0x70, 0x80 + 0x14n, 0x1A0, bd)   seven lines
//!   Palette_Set(0x4EA8A0)
//! ```
//!
//! Indices **16, 17 and 18** — *"You have mastered the first challenge."*,
//! *"To continue your campaign however"*, *"you must buy Lords2 !!"* — are the
//! **demo's** nag, and `grep` over the whole decompilation finds no consumer of
//! group 36 outside this painter and no reference to those three indices at
//! all. They are dead text in the retail build, the same shape as `L2.eng`
//! 31/21 *"Morale"*. `[V]`
//!
//! `FUN_00408FCB(name, lines)` (`0x00408FCB`) is
//! `File_ReadChunk(name, g_backBufferBits, g_screenStride * lines, 0x18)` —
//! it seeks 24 bytes into the `.pl8` and reads 640 × 480 bytes **straight into
//! the back buffer**. A
//! full-screen `.pl8` is a raw image with a 24-byte header, and the eleven
//! screens that call it (this one, the armoury, the two Battle Master pages,
//! the castle chooser, the standings, the merchant, the trade goods, the Lords
//! of Magic advertisement) each paint their whole ground with one `read`. `[V]`
//!
//! That is why `Screen_LordsOfMagicAd` (`0x0041E5D0`) makes **zero** draw
//! calls and is still a full screen of artwork, and why a draw-call census over
//! the twenty-six pixel primitives has to count backgrounds separately rather
//! than treat a zero as a missing screen.

use l2_view::Canvas;

use crate::input::Event;
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::shell::{self, font, Pen};
use crate::screens::leave::{self, Leaving};
use crate::screens::setup::{SetupPage, SetupScreen};
use crate::victory::ConquestBranch;

/// `L2.eng` group 36 — **nineteen strings, of which the painter draws sixteen**
/// (0…15). Verified against the words: index 0 is *"Congratulations!!"*, 4
/// *"You have lost."*, 9 *"The whole of Christendom (along with a"*.
pub const GROUP: usize = 36;
/// The highest index group 101 has, and the clamp every lookup here uses.
pub const MAX_MAP: usize = 59;
/// `File_ReadChunk("gateway.256", …)` then `FUN_00408FCB("gateway.pl8", 0x1E0)`
/// — the palette and the whole 640 × 480 ground.
pub const BACKGROUND: &str = "Gateway.pl8";
pub const PALETTE: &str = "Gateway.256";
pub const FINISHED_FIRST: usize = 9;
pub const FINISHED_LAST: usize = 15;
pub const FINISHED_PITCH: i32 = 0x14;

/// The window: `FUN_00409346(panels2, 0x70, 8, 0x1A, h)`, 26 cells wide from
/// x = 112 — 416 pixels, centred on 640 with 112 either side — and 14 cells
/// tall for the two short outcomes, 18 for the long one.
const BOX_X: i32 = 0x70;
const BOX_Y: i32 = 8;
const BOX_COLS: i32 = 0x1A;
const BOX_ROWS_SHORT: i32 = 0x0E;
const BOX_ROWS_LONG: i32 = 0x12;
const TEXT_W: i32 = 0x1A0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
    Finished,
}

impl Outcome {
    pub const ALL: [Outcome; 3] = [Outcome::Won, Outcome::Lost, Outcome::Finished];
}

pub struct ConquestScreen {
    outcome: Outcome,
    adopted: bool,
    autosave: bool,
    /// B343 fixed: the left button went down on this screen.
    pressed: bool,
}

impl ConquestScreen {
    pub fn new() -> ConquestScreen {
        ConquestScreen { outcome: Outcome::Won, adopted: false, autosave: false, pressed: false }
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    fn adopt(&mut self, ctx: &Ctx) {
        if self.adopted {
            return;
        }
        self.adopted = true;
        if !ctx.game.outcome().is_over() {
            return;
        }
        self.outcome = match ctx.game.campaign.branch() {
            ConquestBranch::Won => Outcome::Won,
            ConquestBranch::Lost => Outcome::Lost,
            ConquestBranch::Finished => Outcome::Finished,
        };
    }

    /// Screen_FrameInput 0x0042FF10, 00420000.c:7525-7532: `g_campaignMap < 8` starts
    /// the next row (Setup_StartGame 0x004329EC), else `g_screenId = 0`. [V]
    fn next_game(&mut self, ctx: &mut Ctx) -> Transition {
        let campaign = ctx.game.campaign.clone();
        if campaign.is_complete() {
            // `DAT_005C9274 = 1` (`00420000.c:7531`), so FUN_00497A34 0x00497A34. [V]
            return leave_ending(ctx);
        }
        // [D] Setup_StartGame 0x004329EC runs on the setup globals the last game left set; ours
        // builds a fresh SetupScreen, so the shield (g_realms[local].shieldIndex) and prefs are re-read.
        let local = ctx.game.player as usize;
        let shield = ctx.game.kingdom.realms.get(local).map_or(1, |r| r.shield_index);
        let mut setup = SetupScreen::new(SetupPage::Title);
        setup.read_prefs(ctx);
        setup.track = campaign.track;
        setup.shield = usize::from(shield.clamp(1, 5)) - 1;
        // [D] C456, B387 fixed: Campaign_LoadEntry 0x00499E5D resets these four.
        let keep = ctx.game.presentation_quirks.next_map_keeps_the_rules;
        let played = keep.then_some(ctx.game.kingdom.options);
        let t = setup.start_campaign_row(ctx, campaign, played);
        self.autosave = setup.take_autosave();
        match t {
            Transition::Push(id) => Transition::Replace(id),
            t => t,
        }
    }
}

/// `g_screenId = 0; DAT_005c9274 = 1` (00420000.c:7522, 7530). [V] After a win or loss
/// film `Smk_OnFinished` 0x0042E060 runs `Net_LeaveGame` 0x004B743B (00420000.c:5688-5689). Its
/// DirectPlay arm closes this machine's connection, so `App_IdleFrame` 0x0040E8BB (00400000.c:8173) runs
/// `FUN_00497A34(0)`, the title; its `g_sigs` arm sets the title page itself. With no film
/// (Animations off, or it cannot open) `FUN_00497A34(1)` sets `g_setupPage = 4`, session open.
/// [D] C342: ours goes to the room, session open, film or no film.
/// A joiner whose host is lost goes to the title.
fn leave_ending(ctx: &mut Ctx) -> Transition {
    let net = &ctx.game.net;
    if net.lockstep && (net.hosting || net.room || net.halted.is_none()) {
        return leave::to_room(ctx, Leaving::Over);
    }
    if net.lockstep {
        ctx.game.leaving = Some(Leaving::Leave);
    }
    leave::to_front_end(ctx)
}

impl Default for ConquestScreen {
    fn default() -> Self {
        ConquestScreen::new()
    }
}

impl Screen for ConquestScreen {
    fn id(&self) -> ScreenId {
        ScreenId::Conquest
    }

    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Page
    }

    fn title(&self, _ctx: &Ctx) -> String {
        "Lords of the Realm II — conquest".into()
    }

    fn palette(&self) -> Option<&'static str> {
        Some(PALETTE)
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        match event {
            // App_WndProc 0x004B29BE routes no key to screen 0x1C [V].
            Event::Click { .. } => {
                self.pressed = true;
                Transition::Stay
            }
            // [D] C356, B343 fixed: the release of the press that closed the letter is not a click here
            Event::Release { .. } if !self.pressed && ctx.game.presentation_quirks.end_screen_waits_for_its_click => Transition::Stay,
            // arm: 0x0042FF10/conquest-next-left left-release
            // arm: 0x0042FF10/conquest-next-right right-release
            Event::Release { .. } | Event::RightClick { .. } => self.next_game(ctx),
            _ => Transition::Stay,
        }
    }

    fn take_autosave(&mut self) -> bool {
        core::mem::take(&mut self.autosave)
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        self.adopt(ctx);
        // Screen_FrameInput 0x0042FF10 00420000.c:7521-7523: `DAT_0055302c == 2` leaves on the
        // frame with `DAT_005C9274 = 1`, so FUN_00497A34 0x00497A34. [V]
        // [D] #233: a network save from before `net::new_game` typed its world leaves the same way.
        if ctx.game.game_type == crate::victory::GameType::Custom || ctx.game.net.lockstep {
            return leave_ending(ctx);
        }
        Transition::Stay
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        self.adopt(ctx);
        let a = &ctx.assets.shell;
        // `FUN_0041E1DD` sets `DAT_0058FE2C = 1` around *every* line it draws
        // and never touches `DAT_005AEA40`, so unlike the setup pages this
        // screen is embossed throughout and every capital is in colour 1.
        let pen = Pen {
            assets: a,
            ink: &ctx.assets.ink,
            chrome: ctx.assets.chrome.as_ref(),
            shadow: Some(font::SHADOW_GATEWAY),
            caps: Some(1),
        };
        // `FUN_00408FCB("gateway.pl8", 0x1E0)` — a 640 x 480 raw image read
        // straight into the back buffer, not a sprite draw. See the header.
        if !shell::background(canvas, a, BACKGROUND) {
            canvas.clear(ctx.assets.ink.background);
        }
        let rows = if self.outcome == Outcome::Finished { BOX_ROWS_LONG } else { BOX_ROWS_SHORT };
        pen.window_from(canvas, shell::WINDOW_SHEET, BOX_X, BOX_Y, BOX_COLS, rows);

        // The map just fought over. `DAT_00553E78` is the campaign's own
        // record of it, which this workspace does not keep; the map the
        // scenario loaded is the closest true thing to show, and it is the
        // same lookup — group 101 indexed by a map slot.
        // [D] ours, #47: a custom slot names itself; 59 is the built-in clamp.
        let map = match ctx.assets.custom_map(ctx.game.map_slot) {
            Some(c) => c.slot,
            None => ctx.game.map_slot.min(MAX_MAP),
        };
        let name = a.text(shell::MAP_NAME_GROUP, map).to_string();

        let head = |canvas: &mut Canvas, i: usize, y: i32| {
            pen.eng_heading_centred(canvas, GROUP, i, BOX_X, y, TEXT_W, font::TEXT)
        };
        let body = |canvas: &mut Canvas, i: usize, y: i32| {
            pen.eng_centred(canvas, GROUP, i, BOX_X, y, TEXT_W, font::TEXT)
        };

        match self.outcome {
            Outcome::Won => {
                head(canvas, 0, 0x20);
                body(canvas, 1, 0x40);
                pen.heading_centred(canvas, BOX_X, 0x58, TEXT_W, &name, font::TEXT);
                body(canvas, 2, 0x80);
                body(canvas, 3, 0x98);
                let next = a.text(shell::MAP_NAME_GROUP, next_map(&ctx.game.campaign)).to_string();
                pen.heading_centred(canvas, BOX_X, 0xB0, TEXT_W, &next, font::TEXT);
            }
            Outcome::Lost => {
                head(canvas, 4, 0x20);
                body(canvas, 5, 0x40);
                pen.heading_centred(canvas, BOX_X, 0x58, TEXT_W, &name, font::TEXT);
                body(canvas, 6, 0x80);
                body(canvas, 7, 0x98);
                body(canvas, 8, 0xB0);
            }
            Outcome::Finished => {
                head(canvas, 0, 0x20);
                body(canvas, 1, 0x40);
                pen.heading_centred(canvas, BOX_X, 0x58, TEXT_W, &name, font::TEXT);
                for (n, i) in (FINISHED_FIRST..=FINISHED_LAST).enumerate() {
                    body(canvas, i, 0x80 + n as i32 * FINISHED_PITCH);
                }
            }
        }
    }
}

/// Ui_DrawCentred(0x65, g_scenarioIndex, 0x70, 0xB0) [V]: Campaign_EnterConquest
/// 0x00497879 calls Campaign_LoadEntry, which sets g_scenarioIndex from
/// g_campaignTableA/B[g_campaignMap] (00490000.c:4664/4674) — the next row, not slot + 1.
pub fn next_map(campaign: &crate::victory::Campaign) -> usize {
    campaign.current().map_or(0, |m| m.scenario).min(MAX_MAP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_win_names_the_campaign_tables_next_row() {
        let mut c = crate::victory::Campaign::new(crate::victory::Track::First);
        assert_eq!(next_map(&c), 17, "row 0 is Quaintville, scenario 17");
        c.map = 1;
        assert_eq!(next_map(&c), 12, "row 1 is scenario 12, not 17 + 1");
    }

    #[test]
    fn the_window_is_centred_on_the_screen() {
        assert_eq!(BOX_X + BOX_COLS * 16 + BOX_X, 640, "112 + 416 + 112");
        assert_eq!(BOX_COLS * 16, TEXT_W, "the text is centred in the box's own width");
    }

    #[test]
    fn the_long_outcome_needs_the_taller_box() {
        let last = 0x80 + 6 * 0x14;
        assert!(last < BOX_Y + BOX_ROWS_LONG * 16, "the last line must be inside the box");
        assert!(last > BOX_Y + BOX_ROWS_SHORT * 16, "and outside the short one");
    }
}
