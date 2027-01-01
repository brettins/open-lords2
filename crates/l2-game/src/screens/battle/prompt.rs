use super::*;
use l2_view::{text, Canvas};
use crate::engagement::Answer;
use crate::input::Event;
use crate::press::{Press, Widget};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::shell::{self, font, Pen};
use crate::turn::{self, Question, TurnStep};


pub struct BattlePromptScreen {
    press: Press,
}

/// `Battle_PromptTimedOut` (`0x004BBEA7`): 20,000 ms for the seat with the choice, multiplayer only [V].
pub const ANSWER_FRAMES: u32 = 20_000 / crate::TICK_MS;
/// The same, for a seat without it [V]; `[D]` ours only when no seat has it.
pub const BYSTANDER_FRAMES: u32 = 30_000 / crate::TICK_MS;

fn answered(game: &mut crate::Game) {
    if let Some(asked) = game.net.asked.as_mut() {
        (asked.1, asked.2) = (0, true);
    }
}

/// `Battle_PromptTimedOut` in a lockstep game, once a frame from the map: `_DAT_0057a0d0` is stamped at each question
/// (`004a0000.c:2931`, `:2997`, `:3661`) and runs on under a box over the prompt [V].
/// `[D]` C431: an answer restarts the count, so one the world refused is followed by a decline.
// arm: 0x0042FF10/prompt-timeout timer
pub(crate) fn time_the_answer(ctx: &mut Ctx) {
    let me = ctx.game.player;
    let g = &*ctx.game;
    // [D] C431: no tick runs, so an order sent now would wait and meet a later question.
    if g.net.stalled || g.net.awaits() {
        return;
    }
    let limit = |q: &Question| match q.choice_for(g, me) {
        1 => Some(ANSWER_FRAMES),
        // [D] C431: both sides' seats have left. Only the first seat answers; a second order would meet the next question.
        _ if g.unseated(q.attacker_owner, q.defender_owner) && g.seats.first().is_some_and(|s| s.1 == me) => Some(BYSTANDER_FRAMES),
        _ => None,
    };
    let Some((q, limit)) = turn::pending_question(g).and_then(|q| Some((q, limit(&q)?))) else {
        ctx.game.net.asked = None;
        return;
    };
    let (waited, sent) = ctx.game.net.asked.filter(|a| a.0 == q).map_or((0, false), |a| (a.1 + 1, a.2));
    ctx.game.net.asked = Some((q, waited, sent));
    if waited > limit {
        ctx.issue(crate::command::AnswerBattle { answer: Answer::Decline });
        answered(ctx.game);
    }
}

/// **`DAT_004DDBB0` as a table, with the kind byte its two records carry.**
///
/// Both are `Widget_Test` kind **4**, read out of `+0x0F` of `0x004DDBB0` and
/// `0x004DDBC8`. `docs/arms.json` filed this pair as `left-release` — inferred
/// from the shape of the buttons — and the exe
/// says the press. It is the same pair of pictures as the yes/no box and a
/// *different kind*, which is exactly the case that makes the kind a fact to be
/// read.
///
/// The repeat that comes with kind 4 never runs: `Battle_PromptAnswered`
/// (`0x0043B593`) leaves screen `0x12` on the first fire, and a table that is no
/// longer being walked cannot repeat. What the kind buys a player here is the
/// **pressed picture**, the press edge, and a double click being a press:
///
/// `DAT_004DDBB0[0]`, hotspot id 1, is `FUN_0043B593` → `Battle_Start`
/// (`0x004778A0`); `DAT_004DDBB0[1]`, hotspot id 0, is `Battle_Decline`
/// (`0x0043B622`). Both are hit-tested by `Screen_HandleInput`
/// (`0x004BA9C8`), so the arms carry its address.
fn prompt_widgets() -> [Widget; 2] {
    [
        Widget::new(widget_rect(TAKE_THE_FIELD), crate::arm!("0x004BA9C8/prompt-fight", Repeat)),
        Widget::new(widget_rect(DECLINE), crate::arm!("0x004BA9C8/prompt-decline", Repeat)),
    ]
}

impl BattlePromptScreen {
    pub fn new() -> BattlePromptScreen {
        BattlePromptScreen { press: Press::new() }
    }

    fn question(ctx: &Ctx) -> Option<Question> {
        turn::pending_question(ctx.game)
    }

    fn answer(ctx: &mut Ctx, answer: Answer) -> Transition {
        let step = ctx.issue(crate::command::AnswerBattle { answer });
        // C431: the order runs ticks later; until then the question stands.
        if ctx.game.net.lockstep {
            answered(ctx.game);
            return Transition::Stay;
        }
        match step {
            TurnStep::Report(_) => Transition::Replace(ScreenId::BattleResult),
            TurnStep::Ask(_) => Transition::Stay,
            TurnStep::Running | TurnStep::Done(_) | TurnStep::Stuck => Transition::Pop,
        }
    }
}

impl Default for BattlePromptScreen {
    fn default() -> Self {
        BattlePromptScreen::new()
    }
}

impl Screen for BattlePromptScreen {
    fn id(&self) -> ScreenId {
        ScreenId::BattlePrompt
    }

    fn take_clicks(&mut self) -> u8 {
        self.press.take_clicks()
    }

    fn take_redraw(&mut self) -> bool {
        self.press.take_redraw()
    }

    fn title(&self, _ctx: &Ctx) -> String {
        "A Battle is to be fought".into()
    }

    /// #81, C296 `[D]`: `BOX_X` 0x20, 26 cells: x 32..448, centred on the original's map area, so on the
    /// widened one. At 640 `Centred` and `Inherit` are the same origin.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    /// ```c
    /// else if (g_screenId == '\x12') {
    ///     if (DAT_00553fc8 != 0) { Battle_Decline(); … }      /* the sync latch */
    ///     if (FUN_004bbea7() != 0) { Battle_Decline(); … }    /* the answer timeout */
    /// }
    /// ```
    ///
    /// and `FUN_004BBEA7` (`0x004BBEA7`) opens with
    /// `if (g_multiplayer == 0) return 0;`. **In a single-player game the arm
    /// does nothing at all** — no right-button test, no key, no OK corner. The
    /// only two exits are the two widgets of `DAT_004DDBB0`, which
    /// `Screen_HandleInput` (`0x004BA9C8`) hit-tests at offset `(0x20, 0x30)`
    /// with a count of `DAT_00554408`; that count is written by
    /// `Battle_ChooseSettlement` (`0x004A6A30`) and is **2 when
    /// `g_battleChoiceOwner == 1` and 0 otherwise**,
    /// no widgets and no way out but the multiplayer timeout. The table holds
    /// exactly two records — `g_sliderWidgets` begins at `0x004DDBE0`, 48 bytes
    /// on —.
    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        let Some(q) = BattlePromptScreen::question(ctx) else { return Transition::Pop };
        let sent = ctx.game.net.asked.is_some_and(|(of, _, sent)| of == q && sent);
        if q.choice_for(ctx.game, ctx.game.player) != 1 || sent {
            return Transition::Stay;
        }
        let fired = self.press.event(&prompt_widgets(), event);
        if fired.is_some() {
            self.press.release();
        }
        match fired {
            // `DAT_004DDBB0[0]`, hotspot id 1 → `FUN_0043B593` →
            // `Battle_Start` (`0x004778A0`). It raises the battlefield; it does
            // **not** settle the battle. Its arm is declared on
            // [`prompt_widgets`].
            Some(0) => {
                if ctx.issue(crate::command::TakeTheField {}) {
                    answered(ctx.game);
                    Transition::Replace(ScreenId::Battlefield)
                } else {
                    BattlePromptScreen::answer(ctx, Answer::TakeTheField)
                }
            }
            // `DAT_004DDBB0[1]`, hotspot id 0 → `Battle_Decline`
            // (`0x0043B622`),
            Some(_) => BattlePromptScreen::answer(ctx, Answer::Decline),
            None => Transition::Stay,
        }
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        let _ = self.press.tick(&mut ctx.game.pulses);
        // [D] C431: another seat's answer, or this one's at its tick, closes the prompt.
        let gone = ctx.game.net.lockstep && BattlePromptScreen::question(ctx).is_none();
        // [D] C472: 0x3C's reader (`NetCmd_ReadStartBattle` `0x00444A9B`) runs `Battle_Start`, `g_screenId = 0x29` with no test of the seat [V].
        if gone || crate::command::others_fight(ctx.game).is_some() { Transition::Pop } else { Transition::Stay }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let Some(q) = BattlePromptScreen::question(ctx) else { return };
        let p = Pen::for_screen(ctx);
        draw_frame(ctx, canvas, q.county, q.attacker_owner, q.defender_owner, q.is_siege);

        let heading = if q.is_siege { 7 } else { 0 };
        let s = ctx.assets.shell.text(GROUP_PROMPT, heading).to_string();
        let s = if s.is_empty() { "A BATTLE IS TO BE FOUGHT.".to_string() } else { s };
        p.heading(canvas, HEADING.0, HEADING.1, &s, font::TEXT);

        let owner = q.choice_for(ctx.game, ctx.game.player);
        let (index, wrap) = match owner {
            1 => (1usize, 0xB4),
            2 => (2, 0x118),
            _ => (3, 0x118),
        };
        let body = ctx.assets.shell.text(GROUP_PROMPT, index).to_string();
        let body = if body.is_empty() {
            match index {
                1 => "WILL YOU TAKE THE FIELD?".to_string(),
                2 => "YOUR OPPONENT HAS THE CHOICE.".to_string(),
                _ => "THE OPPONENTS ARE DECIDING.".to_string(),
            }
        } else {
            body
        };
        p.body_wrapped(canvas, PARAGRAPH.0, PARAGRAPH.1, wrap, &body, font::TEXT);

        draw_roster(
            ctx,
            canvas,
            (&q.attacker_roster, None),
            (&q.defender_roster, None),
            (q.attacker_men, q.defender_men),
        );

        if owner == 1 {
            // `Widget_Draw`'s `base + 1` while `+0x0D` runs — the thumb goes
            // down when it is pressed.
            for (i, w) in [TAKE_THE_FIELD, DECLINE].into_iter().enumerate() {
                let frame = if self.press.is_pressed(i) { w.2 + 1 } else { w.2 };
                let drawn = ctx
                    .assets
                    .chrome
                    .as_ref()
                    .is_some_and(|c| c.draw_system(canvas, frame, w.0, w.1));
                if !drawn {
                    shell::button_recess(canvas, w.0, w.1, w.3, w.3);
                }
            }
            // OURS: the thumbs are a mailed hand up and down and a modern
            // player has no legend for them. `docs/decisions.md` C21 — visibly
            // ours, in our own font, outside the original's widgets.
            let dim = ctx.assets.ink.dim;
            if ctx.game.prefs.debug_overlay {
                text::draw(canvas, TAKE_THE_FIELD.0 - 4, TAKE_THE_FIELD.1 + 34, "FIGHT", dim);
                text::draw(canvas, DECLINE.0 - 4, DECLINE.1 + 34, "AUTO", dim);
            }
        }
    }
}

