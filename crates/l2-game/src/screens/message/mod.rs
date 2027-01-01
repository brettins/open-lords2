//! **The message scroll** — `Msg_DrawWindow` (`0x0047309E`, 10,915 bytes) and
//! `Msg_HandleInput` (`0x0047685D`), the arm that runs before every other arm
//! in the game.
//!
//! ```c
//! Screen_HitRegion();
//! iVar2 = Msg_HandleInput();                                    /* 0x0047685D */
//! if ((iVar2 == 0) && (iVar2 = Screen_HandleInput(), iVar2 == 0)) {
//!     … the fifty per-screen arms …
//! }
//! ```
//!
//! * **Voice.** `Msg_PlayVoice` (`0x004B35C1`) is a `.wav` lookup and belongs to
//!   the audio branch, and it is built: [`crate::audio::voice_tick`] is the
//!   per-category schedule and [`crate::audio::Director`] fires it. The five
//!   timer values (`0x7C6`, `0x776`, `0x708`, `0x76C`, `0x5A`) were cited here
//!   as *"recorded in `crate::message`"* and **had never been written there** --
//!   a citation that did not resolve, which is a rule with no way in wearing a
//!   doc comment. They live beside `voice_tick` now, with the category each one
//!   belongs to, which was the half nobody had recorded. `docs/decisions.md`
//!   C126.
//!
//! * **The film.** Categories `0x0D` and `0x0E` play `cap_cty<n>.smk` and
//!   `FUN_00475B41`'s choice when `g_optAnimations` is on, and *dismiss
//!   themselves from inside the draw* to do it. This screen only notices and
//!   hands over — [`crate::message::animate`] decides, and
//!   [`crate::screens::movie`] draws the taller window and plays the film in
//!   it. With animations off the ordinary window below is the whole of it.

mod help;
use help::draw_help;
mod county;
pub use county::castle_lines;
mod render;
pub mod season;
pub use render::*;

use l2_view::Canvas;

use crate::input::{Event, Rect};
use crate::press::{Press, Widget};
use crate::message::{self, Prompt, Record, Shape};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::shell::Pen;

/// `Faces.pl8` — the portrait beside a lord's letter, blitted at
/// `(x + 0x10, y + 0x12)` into a `Ui_DrawInsetRect(x + 0xF, y + 0x11, 0x52,
/// 0x4E)` well. `FUN_00475D73` picks the frame: `lord * 3 - 3`, **12 for a
/// human**, 16 for realm 0 and 17 for a realm above 5.
const FACE_AT: (i32, i32) = (0x10, 0x12);
const FACE_WELL: (i32, i32, i32, i32) = (0xF, 0x11, 0x52, 0x4E);

const SHIELD_BASE: usize = 0xFF;

/// **The peasants' own face**, for the county greeting — `Msg_DrawWindow`'s
/// category-`0x02` arm (`0x0047309E`):
///
/// ```c
/// if (*(int *)(&DAT_0053F9D4 + county * 0x300) < 0xF0) FUN_00475d73(6);
/// else                                                 FUN_00475d73(0);
/// ```
///
/// `DAT_0053F9D4` is the county's **population** (`g_levyMen = Pct(*(int
/// *)(&DAT_0053F9D4 + county * 0x300), pct)`, `0x00430BA2`), and neither
/// argument is a realm: they are the two ends of [`face_frame`]'s ladder, so
/// `6` lands on frame `0x11` and `0` on frame `0x10`. The letter carries one of
/// the two non-lord faces in `Faces.pl8`, picked by how many peasants wrote it.
///
/// **[V]** — from the decompiled arm; *which* of the two pictures is the fuller
/// county is inferred from the comparison alone.
pub fn peasant_face_frame(population: i32) -> usize {
    if population < 0xF0 { face_frame(0, false, 6) } else { face_frame(0, false, 0) }
}

/// `FUN_00475D73`'s frame ladder.
pub fn face_frame(lord: u8, is_human: bool, realm: u8) -> usize {
    if realm < 1 {
        return 16;
    }
    if realm > 5 {
        return 17;
    }
    if is_human {
        return 12;
    }
    (lord as usize).saturating_mul(3).saturating_sub(3)
}

pub struct MessageScreen {
    /// **All five prompt tables are `Widget_Test` kind 4**, read out of `+0x0F`
    /// of `0x004DDA90`, `0x004DDAC0`, `0x004DDAF0`, `0x004DDB20` and
    /// `0x004DDB50` — the same pair of mailed hands as the yes/no box and a
/// *different kind*, so the kind has to be read
    /// inferred from the picture. The repeat is unreachable: every one of the
    /// five handlers calls `Msg_Dismiss` first, so the table is gone before a
    /// second fire could come. What kind 4 buys is the pressed picture.
    press: Press,
    season: season::SeasonList,
}

/// **Each prompt is its own table with its own kind byte**, so each carries its
/// own `arm!` — the marker for the handler behind it, and the kind it is
/// answered with. The two ally answers share `FUN_004368FD`'s record.
fn prompt_widgets(prompt: Prompt) -> [Widget; 2] {
    let [yes, no] = prompt.widgets();
    let side = Prompt::SIDE;
    let kind = match prompt {
        // `Diplo_PayHelpClicked`, `0x004DDA90`.
        Prompt::PayForHelp => crate::arm!("0x004367FF/pay-for-help-prompt", Repeat),
        // `FUN_00436872`, `0x004DDAC0`.
        Prompt::AcceptAlliance => crate::arm!("0x00436872/accept-alliance-prompt", Repeat),
        // `FUN_004368FD` at `0x004DDAF0` and `FUN_0043695D` at `0x004DDB20`.
        Prompt::AnswerHelpRequest | Prompt::AnswerAttackRequest => {
            crate::arm!("0x004368FD/answer-help-request", Repeat)
        }
        // `FUN_004376BB`, `0x004DDB50`.
        Prompt::Garrison => crate::arm!("0x004376BB/garrison-split-prompt", Repeat),
    };
    [
        Widget::new(Rect::new(yes.0, yes.1, side, side), kind),
        Widget::new(Rect::new(no.0, no.1, side, side), kind),
    ]
}

impl MessageScreen {
    pub fn new() -> MessageScreen {
        MessageScreen { press: Press::new(), season: Default::default() }
    }

    /// [D] C451: the list takes a press anywhere on it but OK, which `Msg_HandleInput` (`0x0047685D`) answers.
    fn season_event(&mut self, event: Event, ctx: &mut Ctx) -> Option<Transition> {
        let frame = self.season.layout(ctx).frame;
        self.season.press(ctx, &mut self.press, event);
        if !ctx.game.messages.is_open() {
            return Some(Transition::Pop);
        }
        let (Event::Click { x, y } | Event::DoubleClick { x, y }) = event else { return None };
        let on_list = Rect::new(frame.x, frame.y, frame.w, frame.h).contains(x, y);
        (on_list && !frame.ok_hitbox().contains(x, y)).then_some(Transition::Stay)
    }

    pub(crate) fn record(ctx: &Ctx) -> Option<Record> {
        ctx.game.messages.open().copied()
    }
}

impl Default for MessageScreen {
    fn default() -> MessageScreen {
        MessageScreen::new()
    }
}

impl Screen for MessageScreen {
    fn id(&self) -> ScreenId {
        ScreenId::Message
    }

    fn take_clicks(&mut self) -> u8 {
        self.press.take_clicks()
    }

    fn take_redraw(&mut self) -> bool {
        self.press.take_redraw()
    }

    fn title(&self, ctx: &Ctx) -> String {
        match MessageScreen::record(ctx) {
            Some(r) => format!("Message {} — category {:#04x}", r.group, r.category),
            None => "Message".into(),
        }
    }

    /// C282: lords2-hd centres message scrolls over the map or battlefield. `[I]` its README.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    /// **`Msg_HandleInput` (`0x0047685D`), in its own order.**
    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        let Some(record) = MessageScreen::record(ctx) else { return Transition::Pop };
        if record.shape() == Shape::Season {
            if let Some(t) = self.season_event(event, ctx) {
                return t;
            }
        }
        match event {
            // arm: 0x0047685D/message-scroll-dismiss right-release
            Event::RightClick { .. } => leave(ctx),
            Event::Click { x, y } => {
                if let Some(prompt) = record.answer_widgets() {
                    if let Some(i) = self.press.event(&prompt_widgets(prompt), event) {
                        return answer(ctx, prompt, i == 0);
                    }
                }
                let shape = record.shape();
                if shape.has_ok_button() {
                    if let Some(frame) = window_frame(ctx, &record) {
                        if frame.ok_hitbox().contains(x, y) {
                            // `FUN_004B18E3()` consumes the click so the screen
                            // underneath cannot also act on it, then dismisses.
                            //
                            // arm: 0x0047685D/message-ok-dismiss left-press
                            return leave(ctx);
                        }
                    }
                }
                Transition::Pass
            }
            // The five `Widget_Test` tables are kind 4, whose guard is
            // `g_mouseLeftPressed || g_mouseLeftDoubleClick`, and a hit returns
            // 1 and swallows the frame. The 48 × 48 corner opens
            // `if (g_mouseLeftPressed == 0) { uVar1 = 0; }`
            // anywhere else returns 0 and `Screen_FrameInput` offers it to the
            // screen underneath. `[V]` This screen passed every double click
            // down, prompt or not.
            Event::DoubleClick { .. } => {
                if let Some(prompt) = record.answer_widgets() {
                    if let Some(i) = self.press.event(&prompt_widgets(prompt), event) {
                        return answer(ctx, prompt, i == 0);
                    }
                }
                Transition::Pass
            }
            Event::Pointer { .. } => {
                if let Some(prompt) = record.answer_widgets() {
                    self.press.event(&prompt_widgets(prompt), event);
                }
                Transition::Pass
            }
            Event::Release { .. } => {
                self.press.release();
                Transition::Pass
            }
            _ => Transition::Pass,
        }
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        let fired = self.press.tick(&mut ctx.game.pulses);
        if MessageScreen::record(ctx).is_some_and(|r| r.shape() == Shape::Season) {
            let l = self.season.layout(ctx);
            if let Some(i) = fired.into_iter().next() {
                self.season.fire(ctx, &l, i);
            }
        }
        if !ctx.game.messages.is_open() {
            return Transition::Pop;
        }
        if !message::show(ctx.game) {
            if ctx.game.campaign.outcome.is_over() {
                return Transition::Replace(ScreenId::Conquest);
            }
            return Transition::Pop;
        }
        // arm: 0x0047309E/capture-smacker draw
        if let Some(film) = message::animate(ctx.game) {
            return Transition::Replace(ScreenId::Movie(film));
        }
        Transition::Stay
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let Some(record) = MessageScreen::record(ctx) else { return };
        let pen = Pen::for_screen(ctx);
        if let Shape::Paragraphs(n) = record.shape() {
            draw_paragraphs(&pen, ctx, canvas, &record, n);
            return;
        }
        if record.shape() == Shape::Season {
            self.season.draw(&pen, ctx, canvas, &self.press);
        }
        let Some(frame) = window_frame(ctx, &record) else {
            // A category with no geometry of its own — the tip, or one
            // `Msg_DrawWindow` has no arm for. The tip is the only one of them
            // anything enqueues; the help window's four numbers now come out of
            // `g_helpWindowGeom` (`0x004D6EB8`) above.
            draw_tip(&pen, ctx, canvas, &record);
            return;
        };
        if record.shape() != Shape::Season {
            pen.window(canvas, frame.x, frame.y, frame.w / 16, frame.h / 16, crate::shell::BOX_SET);
        }

        match record.shape() {
            Shape::Season => {}
            Shape::Letter | Shape::Prompt => draw_letter(&pen, ctx, canvas, &record, frame),
            Shape::CountyPortrait => draw_county_portrait(&pen, ctx, canvas, &record, frame),
            Shape::Ending => draw_ending(&pen, ctx, canvas, &record, frame),
            Shape::Garrison => draw_garrison(&pen, ctx, canvas, &record, frame),
            Shape::Event => draw_event(&pen, ctx, canvas, &record, frame),
            Shape::Capture => draw_capture(&pen, ctx, canvas, &record, frame),
            Shape::DiplomaticLetter => draw_diplomacy(&pen, ctx, canvas, &record, frame),
            // `Msg_DrawWindow`'s category-0x13 arm; `Menu_HelpHowDoI`
            // (`0x0043480C`) and its four siblings post the records.
            Shape::Help => draw_help(&pen, ctx, canvas, &record, frame),
            Shape::CountyNotice => county::draw_county_notice(&pen, ctx, canvas, &record, frame),
            Shape::Castle => county::draw_castle(&pen, ctx, canvas, &record, frame),
            _ => draw_notice(&pen, ctx, canvas, &record, frame),
        }

        if let Some(prompt) = record.answer_widgets() {
            draw_prompt(&pen, canvas, prompt, &self.press);
        }
        if record.shape().has_ok_button() {
            let (x, y) = frame.ok_button();
            pen.ok_button(canvas, x, y, 0);
        }
    }
}

/// `Msg_Dismiss` (`0x00476768`).
fn leave(ctx: &mut Ctx) -> Transition {
    message::dismiss(ctx.game).end_screen().unwrap_or(Transition::Pop)
}

fn answer(ctx: &mut Ctx, prompt: Prompt, yes: bool) -> Transition {
    match prompt {
        // `Diplo_PayHelpClicked` (`0x004367FF`):
        Prompt::PayForHelp => {
            message::dismiss(ctx.game);
            if yes {
                ctx.issue(crate::command::PayForHelp {});
            }
            Transition::Pop
        }
        // `FUN_00436872` (`0x00436872`):
        Prompt::AcceptAlliance => {
            let offerer = ctx.game.messages.open().map_or(0, |r| r.from);
            message::dismiss(ctx.game);
            if yes && offerer != 0 {
                ctx.issue(crate::command::FormAlliance { offerer });
            }
            Transition::Pop
        }
        // `Diplo_ReplyHelpClicked` (`0x004368FD`) / `Diplo_ReplyAttackClicked` (`0x0043695D`):
        // kinds 7..=10 exist only as opcode 0x49; single player only dismisses. [V]
        Prompt::AnswerHelpRequest | Prompt::AnswerAttackRequest => {
            let open = ctx.game.messages.open().map(|r| (r.from, r.county));
            message::dismiss(ctx.game);
            let Some((to, county)) = open.filter(|_| ctx.game.net.lockstep) else {
                return Transition::Pop;
            };
            // `g_diploKind = hotspot == 0 ? 8 : 7` (help), `? 10 : 9` (attack); `Net_SendCommand(0x49)`. [V]
            // [I] `g_pickedCounty = DAT_0056894C` read as the open letter's county.
            let base = if matches!(prompt, Prompt::AnswerHelpRequest) { 7 } else { 9 };
            let kind = if yes { base } else { base + 1 };
            let me = usize::from(ctx.game.player);
            let text = ctx.game.messages.letters.get(me).cloned().unwrap_or_default();
            ctx.issue(crate::command::SendLetter { to, kind, gold: 0, county, text });
            Transition::Pop
        }
        // `Msg_GarrisonSplitClicked` (`0x004376BB`) — *"Cannot garrison castle."*
        Prompt::Garrison => {
            if !yes {
                // B94: `Msg_Dismiss` sits inside the thumb-up branch; the thumb-down leaves the scroll up.
                if ctx.game.presentation_quirks.thumbs_down_closes_split_prompt {
                    message::dismiss(ctx.game);
                    return Transition::Pop;
                }
                // `Msg_HandleInput` `00470000.c:2504`: a `Widget_Test` hit returns 1, so the click goes no further.
                return Transition::Stay;
            }
            // `DAT_00553F5C`, `DAT_0055CD54`, `DAT_00553F0C`: the variant, the
            // county byte and the payload `g_hoverTileOffset` (`004a0000.c:3913`).
            let open = ctx.game.messages.open().map(|r| (r.variant as usize, r.county, r.payload));
            let (unit, county, tile) = open.unwrap_or((0, 0, 0));
            message::dismiss(ctx.game);
            if unit != 0 && ctx.game.kingdom.campaign.units.get(unit).is_some() {
                // `g_screenId = 0x11`, seeded as `Panel_SplitButton` seeds.
                // 004a0000.c:3844 payload is g_hoverTileOffset, a byte offset (y*64+x)*8 (0x00568974).
                let tile = l2_kingdom::map::coords(tile.max(0) as usize / 8);
                return Transition::Replace(ScreenId::DivideCastle(unit, county, tile));
            }
            Transition::Pop
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `FUN_00475D73`'s ladder, which is four cases and not one.
    #[test]
    fn a_human_rival_shows_the_twelfth_face_and_a_lord_shows_his_own() {
        assert_eq!(face_frame(1, false, 3), 0);
        assert_eq!(face_frame(2, false, 3), 3);
        assert_eq!(face_frame(4, false, 3), 9);
        assert_eq!(face_frame(2, true, 3), 12, "a human rival");
        assert_eq!(face_frame(2, false, 0), 16, "realm 0 is the game itself");
        assert_eq!(face_frame(2, false, 6), 17, "and 6 is the merchant");
    }

    /// Ablation: the `ctx.issue(SendLetter { .. })` in `answer`'s help/attack arm.
    #[test]
    fn a_seats_answer_to_a_plea_for_help_is_a_letter_back() {
        let assets = crate::game::Assets::placeholder();
        let mut game = crate::Game::new(5);
        game.net.lockstep = true;
        let plea = Record { to: 1, from: 2, group: 0xFA, category: 0x0C, county: 4, ..Default::default() };
        game.messages.reopen(plea, 0);
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        answer(&mut ctx, Prompt::AnswerHelpRequest, false);
        let sent = game.net.outbox.iter().find_map(|c| match c {
            crate::command::GameCommand::SendLetter(l) => Some((l.to, l.kind, l.county)),
            _ => None,
        });
        assert_eq!(sent, Some((2, 8, 4)), "thumb-down on 0xFA is kind 8");
    }
    /// #122, C323 `[D]`: at 640 the box keeps `Msg_DrawWindow`'s `0x50..=0xF0`; a wide frame moves the limit and
    /// the flip with the map area, so the box stays beside the click. Ablation: `extra` as 0 in `tip_corner`.
    #[test]
    fn a_tip_stays_beside_the_click_on_a_wide_frame() {
        assert_eq!(tip_corner((200, 150), 640), (232, 182));
        assert_eq!(tip_corner((480, 150), 640), (0xF0, 182), "the right edge of the original's map area");
        for fw in [853, 960, 1280] {
            for ax in [0, 40, 300, 450, 600, fw - 160 - 1] {
                let (x, _) = tip_corner((ax, 150), fw);
                let gap = if ax < x { x - ax } else { ax - (x + 0xB0) };
                assert!(gap <= 0x50, "frame {fw}, click {ax}: box at {x} is {gap} px from it");
            }
        }
    }
}
