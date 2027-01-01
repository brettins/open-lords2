use super::*;

use crate::input::Rect;
use crate::press::{Kind, Widget};
use crate::screen::Ctx;

impl Page {
    pub fn screen_id(self) -> Option<u8> {
        match self {
            Page::Advanced => Some(0x39),
            Page::Sound => Some(0x42),
            Page::Display => Some(0x43),
            Page::Help => Some(0x31),
            Page::Quirks | Page::Battlefield | Page::Enhanced => None,
        }
    }

    pub fn painter(self) -> Option<u32> {
        match self {
            Page::Advanced => Some(0x0041_4F68),
            Page::Sound => Some(0x0041_515C),
            Page::Display => Some(0x0041_52EA),
            Page::Help => Some(0x0041_54EA),
            Page::Quirks | Page::Battlefield | Page::Enhanced => None,
        }
    }

    /// The `L2.eng` group whose index 0 is the heading.
    pub fn group(self) -> Option<usize> {
        match self {
            Page::Advanced => Some(GROUP_ADVANCED),
            Page::Sound => Some(GROUP_SOUND),
            Page::Display => Some(GROUP_DISPLAY),
            Page::Help => Some(GROUP_HELP),
            Page::Quirks | Page::Battlefield | Page::Enhanced => None,
        }
    }

    /// `Ui_DrawBox(x, y, cols, rows)` in cells of sixteen pixels, and the border
    /// set — all four panels use `FUN_004093E0`, which is set 1.
    /// [D] C283, C290: a page with rows of ours grows by [`Page::ours_shift`], past the
    /// painters' `FUN_004093E0` rows (Screen_AdvancedOptions 0x00414F68, Screen_DisplayOptions 0x004152EA,
    /// Screen_HelpOptions 0x004154EA; C301).
    pub fn window(self) -> (i32, i32, i32, i32, usize) {
        let ours = self.ours_shift() / 16;
        match self {
            Page::Advanced => (0x30, 0x60, 0x18, 0x0D + ours, crate::shell::BOX_SET),
            Page::Sound => (0x30, 0x60, 0x18, 0x0C, crate::shell::BOX_SET),
            Page::Display => (0x30, 0x90, 0x18, 0x0A + ours, crate::shell::BOX_SET),
            Page::Help => (0x60, 0x80, 0x16, 0x0B + ours, crate::shell::BOX_SET),
            Page::Quirks => (0x10, 0x20, 0x26, 0x1C, crate::shell::BOX_SET),
            // [D] C307: Display's box, heading and OK, so the fold covers the panel it opens from.
            Page::Battlefield => Page::Display.window(),
            Page::Enhanced => {
                let (x, y, cols, rows, set) = Page::Advanced.window();
                (x, y, cols, rows + 1 + OURS_ROW_H / 16, set)
            }
        }
    }

    pub fn heading_at(self) -> (i32, i32) {
        match self {
            Page::Advanced => (0x40, 0x74),
            Page::Sound => (0x40, 0x74),
            Page::Display => (0x40, 0xA4),
            Page::Help => (0x80, 0x94),
            // [D] C283: 0x14 under the box top, as the four originals, clear of the line below.
            Page::Quirks => (0x20, 0x34),
            Page::Battlefield => Page::Display.heading_at(),
            Page::Enhanced => (Page::Advanced.heading_at().0, Page::Advanced.heading_at().1 + ENHANCED_DOWN),
        }
    }

    /// [D] C283: `Ui_OkButton`'s literal in Screen_AdvancedOptions 0x00414F68 and
    /// Screen_DisplayOptions 0x004152EA, and Screen_HelpOptions 0x004154EA (C301), moved down by the rows of ours.
    pub fn close_at(self) -> (i32, i32) {
        let ours = self.ours_shift();
        match self {
            Page::Advanced => (0x188, 0x100 + ours),
            Page::Sound => (0x188, 0xF0),
            Page::Display => (0x188, 0x100 + ours),
            Page::Help => (0x194, 0x106 + ours),
            // [D] C283: 16 right of the edge and 24 above the bottom, as Sound's (0x188, 0xF0).
            Page::Quirks => (0x248, 0x1B0),
            Page::Battlefield => Page::Display.close_at(),
            Page::Enhanced => (Page::Advanced.close_at().0, Page::Advanced.close_at().1 + OURS_ROW_H + ENHANCED_DOWN),
        }
    }

    pub fn close_hit(self) -> Rect {
        let (x, y) = self.close_at();
        Rect::new(x, y, WIDGET, WIDGET)
    }

    pub fn rows(self) -> &'static [Row] {
        match self {
            Page::Advanced => ADVANCED,
            Page::Sound => SOUND,
            Page::Display => DISPLAY,
            Page::Help => HELP,
            Page::Quirks => &[],
            Page::Battlefield => BATTLEFIELD,
            Page::Enhanced => ENHANCED,
        }
    }

    /// [D] C306, #115: a page carrying rows of ours centres its box on the map area's height,
    /// y 24..474 (`NEAR`); Sound (`0x0041515C`) keeps its `Ui_DrawBoxStyle1` (`0x004093E0`) y literal.
    pub fn lift(self) -> i32 {
        if self.ours_rows() == 0 && !self.is_ours() {
            return 0;
        }
        let (top, bottom) = (l2_view::campaign::NEAR.top(), l2_view::campaign::NEAR.bottom());
        let (_, by, _, rows, _) = self.window();
        top + (bottom - top - rows * 16) / 2 - by
    }

    pub fn ours_rows(self) -> i32 {
        self.rows().iter().filter(|r| r.is_ours()).count() as i32
    }

    /// [D] C290: the slot's top, one pitch under the original's last row or Display's F5 note.
    pub fn divider_y(self) -> Option<i32> {
        match self {
            Page::Help => Some(0x100 + OURS_ROW_H),
            Page::Display => Some(DISPLAY_DIVIDER_Y),
            _ => None,
        }
    }

    /// [D] C290: how far the box's foot and OK move down, past the divider and the rows of ours.
    pub fn ours_shift(self) -> i32 {
        let Some(y) = self.divider_y() else { return 0 };
        let last = self.rows().iter().filter(|r| !r.is_ours()).last().map_or(0, |r| r.label_at.1);
        y - (last + OURS_ROW_H) + DIVIDER_H + self.ours_rows() * OURS_ROW_H
    }

    pub fn widgets(self) -> Vec<Widget> {
        // SaveLoad_Scroll 0x00434346: its arrows are kind 4, Repeat.
        if self.is_quirks() {
            return QUIRK_SCROLL
                .iter()
                .map(|&(x, y, _)| Widget::new(Rect::new(x, y, WIDGET, WIDGET), Kind::Repeat))
                .collect();
        }
        self.rows().iter().map(Row::widget).collect()
    }

    /// The scrolling list, not rows.
    pub fn is_quirks(self) -> bool {
        self == Page::Quirks
    }

    /// No `g_screenId`: [`Page::Quirks`], C307's [`Page::Battlefield`] and C471's [`Page::Enhanced`].
    pub fn is_ours(self) -> bool {
        self.screen_id().is_none()
    }

    pub const ALL: [Page; 7] =
        [Page::Advanced, Page::Sound, Page::Display, Page::Help, Page::Quirks, Page::Battlefield, Page::Enhanced];
}

/// A row's state word. [D] ours, #192: the Keep mouse row can read "Unavailable".
pub fn state_word(row: &Row, ctx: &Ctx) -> String {
    // [D] ours, #192: the desktop refused the hold the row asks for.
    if row.setting == Setting::KeepPointer && ctx.game.prefs.keep_pointer && ctx.assets.pointer_refused {
        return "Unavailable".to_string();
    }
    if row.setting == Setting::Mode {
        return crate::game::Experience::of(&ctx.game.prefs).map_or("Custom", |e| e.name()).to_string();
    }
    row.words.word(&ctx.assets.shell, value(row.setting, ctx))
}

pub fn value(setting: Setting, ctx: &Ctx) -> bool {
    let o = &ctx.game.kingdom.options;
    match setting {
        Setting::AdvancedFarming => o.advanced_farming,
        Setting::ArmyForaging => o.armies_eat,
        Setting::Exploration => o.exploration,
        Setting::FightHumansOnly => o.fight_humans_only_byte == 0,
        Setting::SiegePackEvents => o.siege_pack_events,
        Setting::Music => ctx.game.prefs.music,
        Setting::SoundEffects => ctx.game.prefs.effects,
        Setting::Speech => ctx.game.prefs.speech,
        Setting::Animations => ctx.game.prefs.animations,
        Setting::TipScreens => ctx.game.prefs.tip_screens,
        Setting::ToolTips => ctx.game.prefs.tool_tips,
        // g_optFullScreen 0x0053F228, read by Screen_DisplayOptions 0x004152EA.
        Setting::FullScreen => ctx.game.prefs.full_screen,
        Setting::Wide => ctx.game.prefs.wide,
        Setting::SharpText => ctx.game.prefs.sharp_text,
        Setting::BattleZoom => ctx.game.battle_zoomed_out(),
        Setting::TipsOnce => ctx.game.prefs.tips_once,
        Setting::MinimapView => ctx.game.prefs.minimap_view_on(),
        Setting::BattleControls => ctx.game.prefs.battle_controls == crate::game::BattleControls::Modern,
        Setting::WasdPan => ctx.game.prefs.wasd_pan,
        Setting::KeepPointer => ctx.game.prefs.keep_pointer,
        Setting::Mode => crate::game::Experience::of(&ctx.game.prefs) == Some(crate::game::Experience::Enhanced),
        Setting::StartGameHelp | Setting::BattleView => true,
    }
}

/// | row | read by, in this engine |
/// |---|---|
/// | Advanced farming | `l2_kingdom` — fertility, weather, the harvest, the AI's planting |
/// | Army foraging | `l2_kingdom::ration`, `unit::starve`, the county panel's OK corner |
/// | Exploration | the map's ground and terrain, `l2_kingdom::explore` |
/// | Fight humans only? | `l2_kingdom::battle::settlement` |
/// | Siege Pack events | `l2_kingdom::event::roll_all`, C455 |
/// | Music, Sound effects, Speech | `audio::Director::listen`, every tick |
/// | Animations | **nothing**. Five readers in the original, none built |
/// | Tip screens, Tips once | `tip::Tips`, `tip::recall` |
/// | Tool tips | **nothing**. The tooltip layer, `FUN_00476E95`, is not built |
/// | Full screen, Wide screen, Sharp text | the app, on the next frame: `App::apply_display`, C283 |
/// | Battle controls | the battlefield, `screen.rs` `scheme` |
/// | WASD scrolls map | `Machine::scroll_dir`, #155 |
/// | Keep mouse in game | the app, `pointer_grab::Grab::sync`, #192 |
/// | Battle zoom-out | the battlefield, `screen.rs` `fit` and `camera_at`, C291 |
/// | Minimap box, drag | the battlefield, `screen.rs` `view_box` and `pan`, C307 |
pub fn toggle(setting: Setting, ctx: &mut Ctx) {
    let on = {
        let read = Ctx { game: ctx.game, assets: ctx.assets };
        value(setting, &read)
    };
    use crate::command::{GameOption, ToggleOption};
    let rule = |option| ToggleOption { option };
    match setting {
        // [D] C257: in a network game the host set it in the room; here it only shows.
        Setting::AdvancedFarming if ctx.game.net.lockstep => {}
        Setting::AdvancedFarming => ctx.issue(rule(GameOption::AdvancedFarming)),
        // #687, and [D] C455 for Siege Pack events: the host's, as `Menu_AdvancedOptions` (0x004344F2) keeps the original's four rules for the master.
        Setting::ArmyForaging | Setting::Exploration | Setting::FightHumansOnly | Setting::SiegePackEvents
            if ctx.game.net.is_joiner() => {}
        Setting::ArmyForaging => ctx.issue(rule(GameOption::ArmyForaging)),
        Setting::Exploration => ctx.issue(rule(GameOption::Exploration)),
        Setting::FightHumansOnly => ctx.issue(rule(GameOption::FightHumansOnly)),
        Setting::SiegePackEvents => ctx.issue(rule(GameOption::SiegePackEvents)),
        Setting::Music => ctx.game.prefs.music = !on,
        Setting::SoundEffects => ctx.game.prefs.effects = !on,
        Setting::Speech => ctx.game.prefs.speech = !on,
        Setting::Animations => ctx.game.prefs.animations = !on,
        // `Opt_ToggleTipScreens` (`0x00434787`) is two statements, and the
        // second is `FUN_00476A5D()`: every tip unshown and twenty frames of
        // quiet, on the flip OFF as well as on.
        Setting::TipScreens => {
            ctx.game.prefs.tip_screens = !on;
            ctx.game.tips.reset();
            // [D] C301: the reset reaches the kept bits, so off and on shows them all again.
            ctx.game.prefs.tips_read = 0;
        }
        Setting::ToolTips => ctx.game.prefs.tool_tips = !on,
        // Opt_ToggleFullScreen 0x00434B10: `g_optFullScreen = (g_optFullScreen == 0)`.
        Setting::FullScreen => ctx.game.prefs.full_screen = !on,
        Setting::Wide => ctx.game.prefs.wide = !on,
        Setting::SharpText => ctx.game.prefs.sharp_text = !on,
        // [D] #300: in a network game the host set it; the row shows it and a click says so.
        Setting::BattleZoom if ctx.game.net.lockstep => {
            ctx.game.net.notice = Some((crate::screens::battlefield::ZOOM_HELD.into(), crate::net::NOTICE));
        }
        Setting::BattleZoom => ctx.game.prefs.battle_zoomed_out = !on,
        // [D] C301: on keeps this run's tips; off keeps none, as `App_WinMain` 00400000.c:8251.
        Setting::TipsOnce => {
            ctx.game.prefs.tips_once = !on;
            ctx.game.prefs.tips_read = if on { 0 } else { ctx.game.tips.read() };
        }
        // C307: a press is the player's own choice from then on; unset follows the controls.
        Setting::MinimapView => ctx.game.prefs.minimap_view = Some(!on),
        Setting::BattleControls => {
            use crate::game::BattleControls;
            ctx.game.prefs.battle_controls = if on { BattleControls::Classic } else { BattleControls::Modern };
        }
        Setting::WasdPan => ctx.game.prefs.wasd_pan = !on,
        Setting::KeepPointer => ctx.game.prefs.keep_pointer = !on,
        Setting::StartGameHelp | Setting::BattleView => {}
        Setting::Mode => {
            use crate::game::Experience as E;
            (if on { E::Classic } else { E::Enhanced }).apply(&mut ctx.game.prefs);
            quirks_follow_prefs(ctx.game);
        }
    }
}


