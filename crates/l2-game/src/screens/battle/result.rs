use super::*;
use l2_view::Canvas;
use crate::input::Event;
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::shell::{font, Pen};
use crate::turn::{self, TurnStep};


#[derive(Default)]
pub struct BattleResultScreen {
    shown: u32,
}

/// `Battle_ReportTimedOut` (`0x004BBF15`): 5000 ms, multiplayer only [V].
pub const REPORT_FRAMES: u32 = 5000 / crate::TICK_MS;

impl BattleResultScreen {
    pub fn new() -> BattleResultScreen {
        BattleResultScreen::default()
    }

    /// C431: a network game's report is this seat's alone.
    fn close(ctx: &mut Ctx) -> Transition {
        if !ctx.game.net.reports.is_empty() {
            ctx.game.net.reports.remove(0);
            return Transition::Pop;
        }
        match ctx.issue(crate::command::DismissReport {}) {
            TurnStep::Ask(_) => Transition::Replace(ScreenId::BattlePrompt),
            TurnStep::Report(_) => Transition::Stay,
            TurnStep::Running | TurnStep::Done(_) | TurnStep::Stuck => Transition::Pop,
        }
    }
}

impl Screen for BattleResultScreen {
    fn id(&self) -> ScreenId {
        ScreenId::BattleResult
    }

    fn title(&self, _ctx: &Ctx) -> String {
        "The Battle is decided".into()
    }

    /// #81, C296 `[D]`: `draw_frame` at `BOX_X` 0x20, 26 cells: x 32..448, centred on the original's map area, so on the
    /// widened one. At 640 `Centred` and `Inherit` are the same origin.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    /// // arm: 0x0042FF10/dismiss-report right-release
    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        let dismiss = matches!(event, Event::RightClick { .. })
            || matches!(event, Event::Click { x, y } if ok_rect().contains(x, y));
        if !dismiss {
            return Transition::Stay;
        }
        BattleResultScreen::close(ctx)
    }

    /// `[D]` C431: a seat that fought keeps the report until it closes it; only a bystander's takes the original's timeout.
    // arm: 0x0042FF10/report-timeout timer
    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        let me = ctx.game.player;
        let Some(r) = turn::report_shown(ctx.game) else { return Transition::Pop };
        let bystander = ctx.game.net.lockstep && r.attacker_owner != me && r.defender_owner != me;
        self.shown += 1;
        if bystander && self.shown > REPORT_FRAMES { BattleResultScreen::close(ctx) } else { Transition::Stay }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let Some(r) = turn::report_shown(ctx.game) else { return };
        let p = Pen::for_screen(ctx);
        draw_frame(ctx, canvas, r.county, r.attacker_owner, r.defender_owner, r.is_siege);

        let heading = if r.is_siege { 8 } else { 0 };
        let s = ctx.assets.shell.text(GROUP_RESULT, heading).to_string();
        let s = if s.is_empty() { "THE BATTLE IS DECIDED.".to_string() } else { s };
        p.heading(canvas, HEADING.0, HEADING.1, &s, font::TEXT);

        draw_roster(
            ctx,
            canvas,
            (&r.attacker_roster.1, Some(&r.attacker_roster.0)),
            (&r.defender_roster.1, Some(&r.defender_roster.0)),
            (r.attacker_men.1, r.defender_men.1),
        );

        // [V] Screen_BattleResult 0x00422FF1, `00420000.c:925`: `Ui_OkButton(400, 400, 0)`.
        p.ok_button(canvas, OK.0, OK.1, 0);
    }
}

