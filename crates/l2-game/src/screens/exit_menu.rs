//! C468 `[D]` ours, Enhanced: leaving a game for the main menu, with a save on the way. `FUN_0043441C`'s yes ends the
//! program `[V]`. The box is [`super::choice_box`]'s (`Diplo_DrawScreen` `0x00416CF3`); the words follow the exit box no
//! caller reaches, `ExitConfirm_Draw` (`0x00414790`), `L2.eng` group 48 `[V]`.

use l2_view::Canvas;

use crate::input::{Event, Key, Rect};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::choice_box::ChoiceBox;
use crate::screens::confirm::{speak, Ask, QUIT_PROMPT};
use crate::Game;

pub const HEADING: &str = "Exit to main menu?";
pub const ROWS: [&str; 3] = ["Save and exit", "Exit without saving", "Return to the game"];
const NOT_SAVED: &str = "The game could not be saved.";

/// What Escape and File, Quit open in a game. `playing`: the map or a battle is under the box.
pub fn ask(game: &Game, playing: bool) -> ScreenId {
    if game.net.lockstep {
        // C257.
        ScreenId::Leave
    } else if !game.prefs.exit_to_menu {
        ScreenId::Confirm(Ask::Quit)
    } else if playing && crate::turn::save_keeps_all(game) && (game.unsaved || game.battle.is_some()) {
        ScreenId::ExitToMenu
    } else {
        ScreenId::Confirm(Ask::ToMenu)
    }
}

/// The title page over the world it starts with, so nothing of this game reaches the next.
pub fn to_menu(ctx: &mut Ctx) -> Transition {
    let (prefs, tables) = (ctx.game.prefs, ctx.game.kingdom.tables);
    match crate::scenario::title_world(ctx.assets, prefs.fixes, tables) {
        Ok(mut title) => {
            // As `SetupScreen::new_game`: these are the process's, not the game's.
            title.tips = ctx.game.tips;
            title.battle_music = ctx.game.battle_music;
            title.chosen_gold = ctx.game.chosen_gold;
            title.worlds = ctx.game.next_world();
            crate::setup::carry_battle_markers(&mut title, crate::setup::battle_process(ctx.game));
            title.keep_prefs(prefs);
            *ctx.game = title;
        }
        Err(e) => eprintln!("the title page's world: {e}"),
    }
    crate::screens::leave::to_front_end(ctx)
}

/// The season and year, and a number when that name is taken: an exit writes over no save.
pub fn save_name(game: &Game) -> String {
    let season = crate::screens::map::season_name(game.kingdom.season);
    let base = match game.battle.as_ref() {
        Some(b) if b.skirmish => "Skirmish".to_string(),
        _ => format!("{} {}", season.chars().take(3).collect::<String>(), game.kingdom.year),
    };
    let taken: Vec<_> = crate::saves::list().into_iter().map(|e| e.name.to_ascii_lowercase()).collect();
    let free = |n: &String| !taken.contains(&n.to_ascii_lowercase());
    std::iter::once(base.clone()).chain((2..).map(|i| format!("{base} {i}"))).find(free).expect("endless")
}

#[derive(Default)]
pub struct ExitMenuScreen {
    drawn: bool,
    spoke: bool,
    failed: bool,
}

impl ExitMenuScreen {
    fn layout(&self, ctx: &Ctx) -> ChoiceBox {
        ChoiceBox::question(ctx, if self.failed { NOT_SAVED } else { "" }, ROWS.len())
    }

    pub fn rects(ctx: &Ctx) -> Vec<Rect> {
        ExitMenuScreen::default().layout(ctx).rects()
    }
}

impl Screen for ExitMenuScreen {
    fn id(&self) -> ScreenId {
        ScreenId::ExitToMenu
    }

    fn title(&self, _ctx: &Ctx) -> String {
        "Exit to main menu".into()
    }

    /// C296, as the leave box.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    fn take_redraw(&mut self) -> bool {
        !std::mem::replace(&mut self.drawn, true)
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        if !std::mem::replace(&mut self.spoke, true) {
            speak(ctx.game, QUIT_PROMPT);
        }
        Transition::Stay
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        if let Event::KeyDown(Key::Escape) | Event::RightClick { .. } = event {
            return Transition::Pop;
        }
        match self.layout(ctx).answer(event) {
            Some(0) => match crate::saves::write(&save_name(ctx.game), ctx.game) {
                Ok(_) => to_menu(ctx),
                Err(e) => {
                    eprintln!("save and exit: {e}");
                    self.failed = true;
                    self.drawn = false;
                    Transition::Stay
                }
            },
            Some(1) => to_menu(ctx),
            Some(_) => Transition::Pop,
            None => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        self.layout(ctx).draw(ctx, canvas, HEADING, &ROWS);
    }
}
