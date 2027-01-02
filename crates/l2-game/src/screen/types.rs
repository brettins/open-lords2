use super::screen::*;
use crate::game::{Assets, Game};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenId {
    Menu,
    Campaign,
    County(u8, crate::screens::county::Panel),
    Village(u8),
    Job(u8, usize),
    Setup(crate::screens::setup::SetupPage),
    /// Ours: the network lobby. [`crate::screens::lobby`].
    Lobby,
    /// Ours: a network game stopped. [`crate::screens::net_halt`].
    NetHalt,
    /// Ours: a network game waits for a dropped player. [`crate::screens::net_wait`].
    NetWait,
    /// `g_screenId` `0x1E` — **the yes/no box** `Ui_OpenConfirm`
    /// (`0x0040E6F2`) opens. The question is part of the identity because in
    /// the original it is `g_confirmCallback`, and two questions are two
    /// functions. See [`crate::screens::confirm`].
    Confirm(crate::screens::confirm::Ask),
    /// `g_screenId` `0x21`, the value spinner. See [`crate::screens::slider`].
    Slider(crate::screens::slider::Spin),
    Conquest,
    Diplomacy,
    DiploCompose(u8, u8),
    SaveLoad(crate::screens::saveload::Mode),
    Castle(u8),
    Siege(usize),
    RaiseArmy(u8),
    Armoury(u8),
    /// `g_screenId` `0x0D` — one weapon's rack, opened by clicking that weapon
    /// on the armoury's wall. The county and the troop type are both part of
    /// the identity because the original's `DAT_00553F20` is what picks the
    /// sprite sheet, the noun and the basket slot.
    Rack(u8, u8),
    Divide(usize),
    /// `g_screenId` `0x11` from `Msg_GarrisonSplitClicked` (`0x004376BB`): army, county, tile.
    DivideCastle(usize, u8, (u8, u8)),
    /// `DAT_00553C64` is written on the map click and read only by this
    /// screen's plaque and by the panel's price arithmetic. See
    /// [`crate::screens::merchant`].
    Merchant(usize),
    /// `g_screenId` `0x0C` — the trade panel, for one merchant and one
    /// `L2.eng` group 6 good id.
    Trade(usize, u8),
    BattlePrompt,
    BattleResult,
    Options(crate::screens::options::Page),
    Battlefield,
    /// **`g_screenId` `0x32` — a menu-bar drop-down is open**, carrying the
    /// 1-based title index the original keeps in `DAT_00522CB4`.
    ///
    /// It is a screen id in the original too, and a strange one: its painter
    /// (`Menu_RestoreBackdrop`, `0x0040C928`) only puts the 400 × 180 band at
    /// (0, 24) back. See [`crate::screens::menubar`].
    MenuBar(usize),
    /// Ours, C257: leaving or ending a network game. [`crate::screens::leave`].
    Leave,
    /// Ours, C468: leaving a game for the main menu. [`crate::screens::exit_menu`].
    ExitToMenu,
    /// Ours, C315: Classic or Enhanced, asked before the intro. [`crate::screens::experience`].
    Experience,
    About,
    Court,
    /// The category being looked at is **not** part of the identity, for
    /// `ScreenId::Diplomacy`'s reason: `DAT_0055CE7C` is a global the original
    /// keeps outside the screen, it survives the page being closed, and there
/// is one of these open. It is [`Game::nobles_category`]. See
    /// [`crate::screens::nobles`].
    Nobles,
    Supplies(u8),
    Ratings,
    /// `g_screenId` `0x2F` — the skirmish masters' table. Reached only from
    /// `0x2E` (`00420000.c:7500-7508`) and left only to setup page 12
    /// (`FUN_0042B780`). See [`crate::screens::ratings::RankScreen`].
    Rank,
    /// The target is part of the identity because the original keeps it in
    /// `g_pickedTileUnit` and `DAT_0056795C` and picks the painter from them;
    /// a value that had to guess would be a value that guessed. See
    /// [`crate::screens::info`].
    Info(crate::screens::info::Target),
    /// **The message scroll.** Not a `g_screenId` at all: the original paints it
    /// over whatever is up and leaves the screen id alone, and its input arm
    /// (`Msg_HandleInput`, `0x0047685D`) runs *before* every per-screen arm.
    Message,
    /// `Tip_Show` (`0x00476DA9`) does not open a window: it writes
    /// `g_screenId = 0x27` and posts a message, and the window follows because
    /// `Msg_Pump` runs on `0x27`. So the screen the player was on stops answering
    /// input while the tip is up, and comes back when `FUN_00476E21` restores the
    /// byte on the dismissal. [`Machine`] keeps this on the stack exactly while
    /// [`crate::tip::Tips::hosting`] is true — see [`Machine::update`] — and
    /// nothing else pushes it. See [`crate::tip`] and [`crate::screens::tip`].
    Tip,
    /// **`g_screenId` `0x22` — a film is playing.** `Smk_Play` (`0x0042D91B`)
    /// parks the screen id here and `Smk_OnFinished` puts back the one it was
    /// told to return to. The film is the identity because each of `Smk_Play`'s
    /// seven callers decides what the end of it does. See
    /// [`crate::screens::movie`] and [`crate::movie`].
    Movie(crate::movie::Film),
    /// Ours [D]: the help viewer standing in for `WinHelpA`. See [`crate::screens::help`].
    Help,
    /// Ours, issue 205. [`crate::screens::battle_keys`].
    BattleKeys,
    Index,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    Stay,
    Push(ScreenId),
    Pop,
    Replace(ScreenId),
    Quit,
    Pass,
    /// ```text
    /// if ((leftPressed || rightPressed) && g_screenId != 0x12 && FUN_004323FE()) {
    ///     if (g_screenId == 0x0F) { Sound_StopOneShot(); FUN_0041438C(); }
    ///     if (g_battlePhase == 0) g_screenId = 0;
    /// }
    /// ```
    ///
    /// `FUN_004323FE` (`0x004323FE`) is `Minimap_Click` (`0x0043253A`) outside a
    /// battle.
    Reveal,
    /// `Smk_Play` (`0x0042D91B`) stores its fifth argument and
    /// `Smk_OnFinished` (`0x0042E060`) performs it as one statement,
    /// `g_screenId = g_smkReturnScreen;`. That is a *destination*, and it is
    /// neither of the two things our stack could already say: not [`Pop`]
    /// only knows what it is leaving, and not [`Replace`], which leaves
    /// everything underneath standing.
    ///
    /// **Six of the seven `Smk_Play` call sites pass `g_screenId` itself or the
    /// front end's `0x1F`, which in a stack is "come back where you were" —
    /// [`Pop`]. One passes a literal: `CastleBuild_Confirm` (`0x00436B59`)
    /// passes `0`, the campaign map.** `[V]`, read at each call site. So the end
    /// of a castle film is the map, and the chooser that raised it is gone with
    /// it, because the original has no stack to leave it on: `g_screenId` is one
    /// byte.
    Goto(ScreenId),
    /// C342 `[D]`: the title page with this over it, and nothing of the game left.
    OverTitle(ScreenId),
    /// A load: the screens of the game it read, in place of the old game's. `g_battlePhase`
    /// (`0x0057C8FC`) is save block **14** and `g_screenId` (`0x004EAC50`) is in no block, so the original
    /// restores *whether a battle is running* and not *which screen was open*. [V]
    Resume(Landing),
}

/// Where the loader `FUN_004976A1` (`0x004976A1`) leaves a save, as our stack holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    /// `g_battlePhase == 0`: screen 0.
    Map,
    /// `g_battlePhase == 2`: `0x29`, whose end is the map.
    Battle,
    /// `0x29` with `DAT_0057A0F0` (save block 201) set: Battle_CheckOutcome `0x00477DFC` ends it on
    /// `0x2E` with `g_appPhase` 2, the front end, so no map goes under it. [V]
    Skirmish,
}

impl Landing {
    pub fn screens(self) -> &'static [ScreenId] {
        match self {
            Landing::Map => &[ScreenId::Campaign],
            Landing::Battle => &[ScreenId::Campaign, ScreenId::Battlefield],
            Landing::Skirmish => &[ScreenId::Battlefield],
        }
    }
}

pub struct Ctx<'a> {
    pub game: &'a mut Game,
    pub assets: &'a Assets,
}

impl ScreenId {
    /// C410: the screens [`crate::screens::saveload::list`] opens on.
    pub fn has_save_list(self) -> bool {
        matches!(self, ScreenId::SaveLoad(_) | ScreenId::Lobby | ScreenId::Setup(crate::screens::setup::SetupPage::Load))
    }

    /// [D] C410, C444, C422: a save list, the bugs page and C477's list scroll on the wheel and the county map zooms; `App_WndProc` (`0x004B29BE`) has no wheel arm [V].
    pub fn takes_wheel(self) -> bool {
        self.has_save_list() || matches!(self, ScreenId::Campaign | ScreenId::Experience) || matches!(self, ScreenId::Options(page) if page.is_quirks())
    }

    /// [D] C410: a held Enter would answer the question its own first press opened; Escape never repeats (C443, `input::delivers`).
    pub fn takes_repeat(self, key: crate::input::Key) -> bool {
        !(self.has_save_list() && key == crate::input::Key::Enter)
    }

    pub fn build(self) -> Box<dyn Screen> {
        match self {
            ScreenId::Menu => Box::new(crate::screens::menu::MenuScreen::new()),
            ScreenId::Campaign => Box::new(crate::screens::map::MapScreen::new()),
            ScreenId::County(id, panel) => {
                Box::new(crate::screens::county::CountyScreen::new(id, panel))
            }
            ScreenId::Village(id) => Box::new(crate::screens::village::VillageScreen::new(id)),
            ScreenId::Job(id, job) => Box::new(crate::screens::job::JobScreen::new(id, job)),
            ScreenId::Setup(page) => Box::new(crate::screens::setup::SetupScreen::new(page)),
            ScreenId::Lobby => Box::new(crate::screens::lobby::LobbyScreen::new()),
            ScreenId::Leave => Box::new(crate::screens::leave::LeaveScreen::new()),
            ScreenId::ExitToMenu => Box::new(crate::screens::exit_menu::ExitMenuScreen::default()),
            ScreenId::NetHalt => Box::new(crate::screens::net_halt::NetHaltScreen::new()),
            ScreenId::NetWait => Box::new(crate::screens::net_wait::NetWaitScreen::new()),
            ScreenId::Confirm(ask) => Box::new(crate::screens::confirm::ConfirmScreen::new(ask)),
            ScreenId::Slider(spin) => Box::new(crate::screens::slider::SliderScreen::new(spin)),
            ScreenId::Conquest => Box::new(crate::screens::conquest::ConquestScreen::new()),
            ScreenId::Diplomacy => {
                Box::new(crate::screens::diplomacy::DiplomacyScreen::new())
            }
            ScreenId::DiploCompose(target, kind) => {
                Box::new(crate::screens::diplomacy::ComposeScreen::new(target, kind))
            }
            ScreenId::SaveLoad(mode) => {
                Box::new(crate::screens::saveload::SaveLoadScreen::new(mode))
            }
            ScreenId::Castle(county) => {
                Box::new(crate::screens::castle::CastleScreen::new(county))
            }
            ScreenId::Siege(unit) => Box::new(crate::screens::siege::SiegeScreen::new(unit)),
            ScreenId::RaiseArmy(county) => {
                Box::new(crate::screens::army::RaiseArmyScreen::new(county))
            }
            ScreenId::Armoury(county) => {
                Box::new(crate::screens::armoury::ArmouryScreen::new(county))
            }
            ScreenId::Rack(county, troop) => {
                Box::new(crate::screens::armoury::RackScreen::new(county, troop))
            }
            ScreenId::Divide(unit) => Box::new(crate::screens::divide::DivideScreen::new(unit)),
            ScreenId::DivideCastle(unit, county, tile) => {
                Box::new(crate::screens::divide::DivideScreen::into_castle(unit, county, tile))
            }
            ScreenId::Merchant(unit) => {
                Box::new(crate::screens::merchant::MerchantScreen::new(unit))
            }
            ScreenId::Trade(unit, good) => {
                Box::new(crate::screens::merchant::TradeScreen::new(unit, good))
            }
            ScreenId::BattlePrompt => {
                Box::new(crate::screens::battle::BattlePromptScreen::new())
            }
            ScreenId::BattleResult => {
                Box::new(crate::screens::battle::BattleResultScreen::new())
            }
            ScreenId::Battlefield => {
                Box::new(crate::screens::battlefield::BattlefieldScreen::new())
            }
            ScreenId::Options(page) => {
                Box::new(crate::screens::options::OptionsScreen::new(page))
            }
            ScreenId::MenuBar(title) => {
                Box::new(crate::screens::menubar::DropdownScreen::new(title))
            }
            ScreenId::Experience => Box::new(crate::screens::experience::ExperienceScreen::new()),
            ScreenId::About => Box::new(crate::screens::about::AboutScreen::new()),
            ScreenId::Court => Box::new(crate::screens::court::CourtScreen::new()),
            ScreenId::Nobles => Box::new(crate::screens::nobles::NoblesScreen::new()),
            ScreenId::Supplies(to) => {
                Box::new(crate::screens::supplies::SuppliesScreen::new(to))
            }
            ScreenId::Ratings => Box::new(crate::screens::ratings::RatingsScreen::new()),
            ScreenId::Rank => Box::new(crate::screens::ratings::RankScreen::new()),
            ScreenId::Info(target) => Box::new(crate::screens::info::InfoScreen::new(target)),
            ScreenId::Message => Box::new(crate::screens::message::MessageScreen::new()),
            ScreenId::Tip => Box::new(crate::screens::tip::TipScreen::new()),
            ScreenId::Movie(film) => Box::new(crate::screens::movie::MovieScreen::new(film)),
            ScreenId::Index => Box::new(crate::screens::index::IndexScreen::new()),
            ScreenId::BattleKeys => Box::new(crate::screens::battle_keys::BattleKeysScreen),
            ScreenId::Help => Box::new(crate::screens::help::HelpScreen::new()),
        }
    }
}

