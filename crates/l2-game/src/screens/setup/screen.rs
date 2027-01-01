use super::*;
use crate::screen::Ctx;
use crate::setup::SetupOptions;


pub struct SetupScreen {
    pub(crate) page: SetupPage,
    /// Which item the pointer or the keyboard is on — `DAT_00553114`, the
    /// global the painters compare against to pick `0xF9` over `0x3F`.
    pub(crate) selected: usize,
    /// Which page the drop-down is open over: `DAT_00553E5C`.
    pub(crate) under: SetupPage,
    /// Which of the twelve options is open: `DAT_0055306C`.
    pub(crate) open: usize,
    /// This used to be a bare `[usize; 12]` with a comment saying nothing read
    /// it. It is [`SetupOptions`] — `0x0053F288 … 0x0053F2B4`, the block
    /// `Setup_SetOption` writes — and pressing *Start* puts it through
    /// [`SetupOptions::commit`] and applies the result. `crate::setup` is what
    /// each of the twelve does.
    pub(crate) options: SetupOptions,
    /// Which of the five shields page 4 has picked. Realm `+0x0A` in the
    /// original, one-based there and zero-based here because this is an index
    /// into the five frame pairs and nothing else yet.
    pub(crate) shield: usize,
    /// `DAT_0053E90C`, the first row shown, an index into `DAT_0050A460`.
    pub(crate) map_top: usize,
    /// `DAT_0057CACC`, the lit row of the five.
    pub(crate) map_row: usize,
    pub(crate) map: usize,
    pub(crate) player_starts: usize,
    pub(crate) map_read: bool,
    /// What the last *Start* could not honour, as `L2.eng` group 102 indices —
    /// [`crate::setup::Settings::unhonoured`]. Drawn under the grid, in our own
    /// font. `docs/decisions.md` C21.
    pub(crate) unhonoured: Vec<usize>,
    pub(crate) failure: Option<String>,
    /// A player reported *"I can't type my name in the start menu?"*, and this
    /// is the field they were looking for. Both arms that open page 4 —
    /// `FUN_00432B05`'s hotspot 2 and `FUN_00432CC8`'s hotspots 3 and 5 — run
    /// `Edit_Begin(&g_options, 0x10, 0xC0, 0)` before anything else, so the
    /// field is seeded with the name you already have, sixteen characters, one
    /// hundred and ninety-two pixels, free text. [`crate::text`] is the engine
    /// and `docs/arms.json`'s `text` group is the inventory.
    pub(crate) name: crate::text::TextField,
    /// **`DAT_0057D320` — whether *Continue* on page 4 starts a campaign.**
    ///
    /// Page 4 is reached from four places and the button at the bottom of it
    /// means something different depending on which. This is the flag the
    /// original uses to tell them apart, and it is written by every one of
    /// those arms: `Setup_ChooseCampaign` (`0x00433461`) sets it to **1**, and
    /// `FUN_00432B05` (page 1) and three arms of `FUN_00432CC8` (page 2) set it
    /// to **0**. [`SetupScreen::continue_pressed`] is what reads it.
    ///
    /// Without it, our page 4 started the map list's slot whichever way the
    /// person had arrived — so *Play Now!* built England instead of
    /// Quaintville. `docs/decisions.md` C117.
    pub(crate) campaign: bool,
    /// `DAT_0055302C == 3`: FUN_00432CC8 0x00432CC8 hotspot 5 opened page 4. [V]
    pub(crate) via_skirmish: bool,
    /// Arrived by *Multiple players*: *Start* opens the lobby. [D] ours.
    pub(crate) network: bool,
    /// **A `Save_RotateAndWrite` is owed** — `Game_NewGame`'s own call to it
    /// (`0x00497E2B`), raised when *Start* has built a world. See
    /// [`crate::screen::Screen::take_autosave`].
    pub(crate) autosave: bool,
    /// `g_campaignTrack` (`DAT_0053F640`) — which of the two campaigns page 5
    /// chose. `Setup_ChooseCampaign` stores the hotspot here.
    pub(crate) track: crate::victory::Track,
    /// C455: set between two campaign maps; `None` takes the campaign's default.
    pub(crate) siege_pack_events: Option<bool>,
    pub(crate) saved_name: String,
    /// B79 fixed.
    pub(crate) typing_replaces: bool,
    pub(crate) clock_minute: Option<i64>,
    pub(crate) skirmish: skirmish::Skirmish,
    /// `g_troopsTable`, as `Troops_Load` (`0x0042AC0C`) would have filled it.
    pub(crate) troops: skirmish::TroopsTable,
    /// Which of the three files the table above came from, so the reload on
    /// the side swap (`00430000.c:8126`) can be seen to have happened.
    pub(crate) troops_file: Option<&'static str>,
    /// `DAT_004D31E8` and `_DAT_004D31EC` — `FUN_00420D40`'s twelve-frame
    /// counter and the `timeGetTime()` it last advanced on.
    pub(crate) banner: usize,
    pub(crate) banner_ms: u32,
    /// The twenty `ScenarioText` records of the chosen `.skr`, which
    /// `FUN_0042AB82` (`0x0042AB82`) indexes instead of `BATTLES.ENG` when the
    /// category is 3: `DAT_00521CA0 + row * 0xB7`, `+0x0D` and `+0x2A`.
    pub(crate) skr_text: Vec<l2_formats::ScenarioText>,
    /// The `.skr` files page 13 lists — `DAT_004E8790`, 0x41 bytes a name,
    /// counted by `DAT_004EB25C`. Nothing scans a directory for them yet.
    pub(crate) skirmish_files: Vec<String>,
    /// `g_fileListTop` (`0x004EA1A0`) — the index page 13's ten rows start at.
    pub(crate) skirmish_file_top: usize,
    /// The battlefield picture of pages 12 and 13; `None` until one is drawn.
    pub(crate) field_picture: Option<super::ui::FieldPicture>,
    pub(crate) clock_redraw: bool,
    /// The 320 ms pulse of `Hotspot_Test` (`0x0040E3EE`) kind 2, which five of
    /// the records in the widget table at `0x004DCF68` are. `held_kind` says
    /// which five.
    pub(crate) press: crate::press::Press,
    pub(crate) prefs_read: bool,
    /// Page 3's box, `FUN_004148E4` + `SaveLoad_DrawStatus` at (0x60, 10). [V]
    pub(crate) load: Option<crate::screens::saveload::SaveLoadScreen>,
    /// DAT_00553E5C: FUN_00432CC8 hotspot 2 and FUN_004335F0 hotspot 4 store `g_setupPage`. [V]
    pub(crate) load_opener: SetupPage,
    /// FUN_0043400B(1) this frame: a left press on a listed file. [V]
    pub(crate) load_list_hit: bool,
    /// `DAT_0053F648`: last frame's hover; `None` is the -1 the page handlers reset it to.
    pub(crate) hover_stored: Option<i32>,
    pub(crate) hover_reset: bool,
    pub(crate) pointer: Option<(i32, i32)>,
    /// #100: page 7's Import.
    pub(crate) import: super::ui::Import,
}

impl SetupScreen {
    /// The page reads `g_options` and `g_setupOpt*` in place, so ours seeds
    /// from [`crate::prefs::Kept`] on first touch and writes back.
    pub(crate) fn read_prefs(&mut self, ctx: &Ctx) {
        if core::mem::replace(&mut self.prefs_read, true) {
            return;
        }
        let kept = &ctx.game.prefs.kept;
        self.options = kept.setup;
        self.saved_name = kept.player_name.as_str();
        self.typing_replaces = ctx.game.presentation_quirks.typing_replaces_the_name;
        self.open_name();
    }

    /// `Edit_Begin` (`0x00402009`) `(&g_options, 0x10, 0xC0, 0)`; B79 fixed, with the name selected.
    pub(crate) fn open_name(&mut self) {
        self.name = begin_name(&self.saved_name);
        if self.typing_replaces {
            self.name.select_seed();
        }
    }

    pub(crate) fn keep_prefs(&self, ctx: &mut Ctx) {
        let kept = &mut ctx.game.prefs.kept;
        kept.setup = self.options;
        kept.player_name = crate::text::PlayerName::new(&self.saved_name);
    }
}

