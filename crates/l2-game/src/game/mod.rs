//! The world, and the assets drawn from it.
//!
//! # One `Game`, borrowed by the screens
//!
//! `docs/plan.md`: *"A `Game` holds the kingdom, the active battle if any, and
//! the screen stack. Screens borrow it; they do not each keep a copy of the
//! world."* [`Game`] is that state, and it is a **plain struct of plain
//! fields** — fixed arrays, small integers, and types that are themselves plain
//! (`l2_kingdom::Kingdom` is arrays of counties and realms). No handle, no
//! index into a texture table, no `Rc`, nothing that only means something while
//! this process is running. That is what lets somebody serialise it later
//! without rewriting it first.
//!
//! [`Assets`] is deliberately *not* part of it. Decoded sprite sheets and a
//! palette are what the machine happens to have loaded, not what the world is,
//! and putting them in the same struct is how a save file ends up with a
//! tile-set in it.

mod settings;
pub use settings::*;
mod experience;
pub mod fixes;
pub use experience::*;
mod quirk_set;
pub use quirk_set::*;

mod assets;
pub use assets::*;
pub mod custom_maps;
pub mod map_import;
mod map_pack;

mod unit_frames;
pub use unit_frames::*;
mod levy;
pub use levy::*;
mod game_methods;

use l2_kingdom::county::MAX_COUNTIES;
use l2_kingdom::realm::MAX_REALMS;
use l2_kingdom::{Kingdom, SeasonReport};

/// The highest tax rate the interface will set.
///
/// **It lives in `l2-kingdom` now, and this is a re-export.** It was defined
/// here, in the application crate, which is the wrong side of the seam: 50 is
/// not a widget's range, it is the length of `g_taxHappinessOther` minus one
/// (`l2_kingdom::tables::TAX_HAPPINESS_OTHER`), and a ruleset that replaces
/// that table is entitled to move it. The screens keep importing it under this
/// name; only its home changed.
pub use l2_kingdom::tables::MAX_TAX_RATE;

/// The grain-to-livestock split runs the full width of its slider track.
///
/// `Ration_SliderClick` (`0x0043A379`) clamps `mouseX - 224` to `0 … 100` and
/// the track is
/// geometry are the same number.
///
/// **Re-exported**: the rule moved to `l2-kingdom` with
/// [`l2_kingdom::Kingdom::set_ration_split`], and a bound the rule clamps to a
/// hundred times per drag belongs beside the rule
/// widget.
pub use l2_kingdom::county::MAX_RATION_SPLIT;

/// Sweeps of stops [`Game::march_stops`] holds for the director.
pub const MARCH_STOPS_KEPT: u32 = 8;

/// The world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub kingdom: Kingdom,
    /// `g_localPlayer` — the realm this machine drives.
    pub player: u8,
    /// The map slot the scenario runs on. **`g_scenarioIndex` *is* the slot**,
    /// 0..=59, used unshifted: `Map_LoadLattice` seeks `slot * 0x80C1`, the
    /// slot stride, and `Eng_DrawString(101, g_scenarioIndex, …)` indexes the
    /// 60 slot names in `L2.eng` group 101. An earlier revision shifted it
    /// right by two on the belief that the low bits selected a season; they do
    /// not — the season is its own global, and the low two bits pick which of
    /// four map slots inside a `MAPnn.PL8` the minimap comes from.
    pub map_slot: usize,
    /// #47: which custom map `map_slot` holds, for a save to find it again.
    pub custom_map: Option<custom_maps::MapRef>,
    /// Realm `+0x0A`, **raw**: which colour a realm flies. It picks the banner
    /// in the menu bar and the ramp the minimap tints a county with.
    ///
    /// Stored as the save holds it and clamped only at the point of use, by
    /// [`l2_view::chrome::realm_colour`] — the same 1..=5 clamp `FUN_004171EE`
    /// applies before using it as a frame index. Clamping on load would turn a
    /// misread offset into a plausible colour 1 for every realm, which is
    /// exactly the failure a test cannot see.
    pub realm_colour: [u8; MAX_REALMS],
    /// **`g_playerNames` (`0x00553D54`)** — what each realm's lord is called.
    ///
    /// Six records, indexed by realm, and the index really is the realm:
    ///
    /// `Player_SetHuman` (`0x0049BAE9`) writes `g_realms[p].isHuman` and
    /// `g_playerNames[p]` from the same argument. Two sources fill it and they
    /// are both new-game work:
    ///
    /// * **the human's** is the string a person typed on setup page 4, copied
    ///   out of `g_options` — see [`crate::text`] and
    ///   [`crate::screens::setup::SetupScreen`];
    /// * **an AI lord's** is `Eng_Seek(7, realm.lord)` and sixteen bytes
    ///   copied. `L2.eng` group 7 is *The Knight, The Baron, The Countess, The
    ///   Bishop* — indexed by the **lord**, which is not the realm and not the
    ///   colour (`docs/diplomacy.md` §0.1).
    ///
/// **Here, and it changes what it is covered by.**
    ///
    /// The original keeps names outside `g_realms` too — they are a save block
    /// of their own —
    /// `Canonical::hash_of(kingdom)` and a name cannot change a number. Putting
    /// it in the kingdom would make a cosmetic string a desync source. It is in
    /// the save, in the prefix beside [`Game::realm_colour`], which is the
    /// other per-realm thing the interface draws and the rules never read.
    pub player_names: [crate::text::PlayerName; MAX_REALMS],
    /// The county under the cursor's last click, or 0 for none. County ids are
    /// 1-based in the original, so 0 is a usable "nothing".
    pub selected: u8,
    /// **Which counties' waiting letters this peer has already taken** — the
    /// half of the original's latch that is not the simulation's.
    ///
    /// `Event_Post` (`0x00448D7E`), called by `Battle_Frame` at `0x004BA187`
    /// for `g_selectedCounty`, does `eventFired = 0` on the county it posts.
    ///
    /// The original can write that into `g_counties` because it is **one
    /// machine**: there is one selection, so the write is the same write
    /// everywhere. Here [`Game::selected`] is a per-peer cursor, and
    /// `County::event_fired` is `County+0x000` inside `Encode for County`,
    /// which `l2_kingdom::save::checksum` — `Canonical::hash_of(kingdom)` — is
    /// the per-tick lockstep digest of. Two peers looking at different counties
    /// would clear different bytes and hash differently on the next tick, for a
    /// difference the simulation never reads. `docs/netcode.md` §6.
    ///
    /// **So the clearing moves here and the latch stays as the simulation wrote
    /// it.** `event_fired` is now written only by `Event_RollAll`
    /// (`0x00448819`) and the 24 handlers — the same value on every peer — and
    /// this mirror carries the posting, which is this peer's alone. It is the
    /// same split as [`Game::player_names`] and for the same stated reason: the
    /// digest is over the kingdom, so nothing a single player's interface does
    /// may live in the kingdom.
    ///
    /// Raised by [`crate::message::post_event`], lowered again by
    /// [`crate::turn`] for every county `Event_RollAll` gave a new event to, so
    /// a second letter on a county whose first was read still arrives. In
    /// single player the two together are byte-for-byte the original's latch;
    /// multiplayer is the one place the original is not the authority, and it
    /// has no answer here to copy.
    pub event_posted: [bool; MAX_COUNTIES],
    /// County `+0x6C`, `+0x6D` — each county's anchor tile, which is where its
/// marker is drawn. Two arrays: index order
    /// is the only order anything here is ever walked in.
    pub anchor_x: [u8; MAX_COUNTIES],
    pub anchor_y: [u8; MAX_COUNTIES],
    /// Each realm's treasury as it stood before the last end-of-turn, so the
    /// interface can show which way the money went.
    pub gold_last: [i32; MAX_REALMS],
    /// What the last season did. Plain data: passes, messages and revolts.
    pub last_report: Option<SeasonReport>,
    /// How many turns this session has ended. `Kingdom::turn_count` is the
    /// game's own counter and starts at 1 in the England turn-one fixture; this one counts
    /// what the player did.
    pub turns_played: u32,
    /// **The AI's one grant of the turn has been made**, for the phase-4 arm
    /// the interactive frames run. [`crate::turn::open_players_turn`] clears it;
    /// `TurnProgress::granted` is the same latch for a wind-on.
    ///
    /// not-encoded: turn-local, like `TurnMachine::players_turn_open` beside it.
    ///
    /// An original save is resumed at its saved phase (`scenario::from_save`); one
    /// parked at phase 1 re-opens phase 4 on the first map frame and clears this latch.
    pub ai_granted: bool,
    /// **Whether this game is over, and where it sits in its campaign.**
    ///
    /// The three globals a campaign is made of — `DAT_0053F258`, `DAT_0053F640`
    /// and `DAT_0053F0C4` — plus the ending messages the current map has raised.
    ///
/// It is here because the original keeps it here
    /// too: `Game_NewGame` *clears* the outcome and *does not touch* the campaign
    /// counter, which is exactly the line between "the world" and "the session
    /// playing through it". See [`crate::victory`].
    pub campaign: crate::victory::Campaign,
    /// `DAT_0055302C`, saved (block 197). [`crate::victory::GameType`].
    pub game_type: crate::victory::GameType,
    /// **What to answer *"Will you take the field?"* when nobody is asked.**
    ///
    /// [`crate::turn::end_turn`] is the headless door and cannot raise a screen,
    /// so every prompt it meets is answered with this. Declining is the
    /// original's own autocalc branch — it is a way out of *watching* a battle,
    /// not out of fighting one — so it is the default and nothing about a
    /// headless turn changed when the prompt was built.
    ///
    /// The interactive door ([`crate::turn::begin_turn`]) ignores it and asks.
    ///
    /// not-encoded: session state. A save is written between turns, so no
    /// prompt is outstanding when one is taken.
    pub field_policy: crate::engagement::Answer,
    /// **A turn that stopped to ask.** `None` between turns, which is almost
    /// always.
    ///
/// It is here because a half-run turn is
    /// not something a caller may drop: the kingdom is in a state no rule
    /// describes — two armies on one tile with the battle unresolved — and the
    /// only safe thing to do with it is finish it. See [`crate::turn`].
    ///
    /// not-encoded: session state,
    /// [`Game::field_policy`] — a half-run turn cannot be in a file because the
    /// only door to the save screen is between turns.
    pub(crate) turn: Option<crate::turn::TurnProgress>,
    /// **What this machine is like**, as against what this game is. Never in
    /// the save, never in the digest, never below this crate. See [`Prefs`].
    ///
    /// not-encoded: one person's preferences, not the world's state. A save
    /// that carried them would push them onto whoever loads it.
    pub prefs: Prefs,
    /// not-encoded: see [`crate::debug_keys::DebugKeys`].
    pub debug_keys: crate::debug_keys::DebugKeys,
    /// **The presentation quirks, as the person set them.**
    ///
    /// [`Assets::quirks`] is where the *drawing* code reads them, and it is a
    /// per-frame copy of this. The split is forced, and it is worth naming: a
    /// screen is handed `Ctx { game: &mut Game, assets: &Assets }`, so it can
    /// write the world and only read the assets — which is the property that
    /// makes `draw` unable to change anything (see [`crate::screen`]). A quirks
    /// page that wrote `Assets` directly would need `Ctx` to carry
    /// `&mut Assets`, and then `draw` could mutate too.
    ///
    /// So the setting lives here, where the page can write it, and `main.rs`
    /// pushes it into [`Assets`] before each frame. **One authority, one
    /// projection** — and `crates/l2-game/tests/options/main.rs` asserts the
    /// projection happens, so this cannot become a field the drawing code never
    /// sees, which is the failure `docs/decisions.md` C30 records five of.
    ///
    /// Never in the save and never in the digest, exactly like [`Prefs`].
    ///
    /// not-encoded: presentation. The *behavioural* quirks are the world's and
    /// are in `l2_kingdom::save`; these can only change which pixels are
    /// painted from the same numbers.
    pub presentation_quirks: Quirks,
    /// **The levy in progress** — the original's five globals, which three
    /// screens share and none of them owns.
    ///
    /// Session state, exactly like [`Game::field_policy`] and [`Game::turn`]
    /// above, and not in the save for the same reason: the original saves from
    /// the campaign map and nowhere else,
    /// file is written. See [`LevyOrder`].
    ///
    /// not-encoded: session state. The durable half — the realm's weapon stocks
    /// the basket was seeded from — is in the kingdom already.
    pub levy: LevyOrder,
    /// **The battle the player is watching**, or `None`, which is almost
    /// always.
    ///
    /// `docs/plan.md`: *"A `Game` holds the kingdom, the active battle if any,
/// and the screen stack."* This is that. It is here
    /// [`crate::screens::battlefield::BattlefieldScreen`] for the same reason
/// [`Game::turn`] is here: a screen is
    /// built from a bare [`crate::screen::ScreenId`] with no access to the
    /// world, and a half-fought battle is not something anyone may drop — the
    /// campaign is in a state no rule describes until it is settled.
    ///
    /// **It is saved.** `Save_Write` (`0x004ADE93`) writes `g_battlefield`
    /// (`0x005440E0`), `g_battleMen` (`0x00554480`), the missiles
    /// (`0x0057A100`) and `g_battleUnits` (`0x00566520`) as blocks 1, 7, 8 and 9
    /// of its table, and those four are all-zero in `battle-before.sav`, saved
    /// on the map, and set in `noorders-start.sav`, saved with the battle screen
    /// open. **[V]** — `crate::save::battle`.
    pub battle: Option<Box<crate::battlefield::LiveBattle>>,
    /// **`Map_BeginMoveSelection`, asked for by something that is not the map.**
    ///
    /// `Panel_MoveButton` (`0x004371CE`) is two statements — `g_screenId = 0`
    /// and `Map_BeginMoveSelection()` — because in the original the selection
    /// is a global and the screen is a byte. Ours has neither: move-order mode
    /// is [`crate::screens::map::MapScreen`]'s own state,
    /// panel that holds the button is a *different screen* with no handle on
    /// it. So the panel writes the request here and pops, and the map picks it
    /// up on its next tick — which is the same two steps in the same order.
    ///
    /// `None` almost always: it is consumed by the frame after it is written.
    ///
    /// not-encoded: session state. It cannot outlive the frame that set it, and
    /// the original's `g_selectedUnit` is not saved either.
    pub begin_move_order: Option<usize>,
    /// `g_siegeScreenUnit` (`0x00568ED0`) as `Siege_Link` (`0x004A7E0A`) writes it, `004a0000.c:3294` [V].
    /// not-encoded: session state, like `begin_move_order` above.
    pub siege_ask: Option<usize>,
    /// **`g_mapZoom` (`0x0057CB18`), projected out of the campaign map.**
    ///
    /// The zoom is a global in the original and three arms that are *not* on
    /// the campaign map read it: `Map_EdgeScroll` returns 0 at the far zoom, so
    /// `Screen_FrameInput`'s `0x04` arm cannot close the information panel by
    /// edge-scrolling there, and `FUN_00438ACC` and `FUN_0043893C` both open
    /// `if (g_mapZoom != 2)`. An overlay in our stack cannot see
    /// [`crate::screens::map::MapScreen`] at all, so without this those guards
    /// could not be reproduced and would have been silently dropped.
    ///
    /// **One authority, one projection**, the same shape as
    /// [`Game::presentation_quirks`] → [`Assets::quirks`]: `MapScreen::zoom` is
    /// the authority and every write mirrors into this, so nothing reads a
    /// second copy that drifted. `crates/l2-game/tests/right_column/main.rs` asserts
    /// the projection holds, which is what stops it becoming a field the map
    /// forgets to write.
    ///
    /// Encoded in the save's `view` section (C320): a save made zoomed out loads zoomed out.
    pub map_zoom_far: bool,
    /// `DAT_0052afa4`: Map_ZoomInAtTile 00430000.c:2522 and the overlay closers set it; the next map
    /// release on a tile (Map_Click :7772, FUN_0043CAF4 :7536) spends it [V]. not-encoded: presentation.
    pub map_click_latch: bool,
    /// The near view a load brings, the original's row and column: `g_mapStartRow`/`g_mapStartCol`
    /// (`0x005651B8`/`0x005651B4`, blocks 17/16) of an original save, or what our save keeps;
    /// `FUN_004976A1` (`0x004976A1`) does not re-centre. The map screen takes it. not-encoded: presentation.
    pub loaded_view: Option<(i32, i32)>,
    /// The far view of an original save made zoomed out, which has no near one in it. C320, `[D]`.
    /// not-encoded: presentation.
    pub loaded_far_view: Option<(i32, i32)>,
    /// `g_mapZoom` (`0x0057CB18`, block 15) of a loaded save, 2 = far: `FUN_004976A1` runs `Map_SetZoom(g_mapZoom)` [V].
    /// not-encoded: the save's `map_zoom_far`, which is encoded, read once by the map screen.
    pub loaded_far: bool,
    /// The near view the map shows or returns to, as the original's row and column; the map screen
    /// writes it each frame and a save keeps it, outside the digest. #346.
    pub map_near_view: Option<(i32, i32)>,
    /// **The message ring and the window over it.** `g_messageQueue`,
    /// `g_messageGroup`, `g_messageTimer` and their cursors.
    ///
    /// Out of the digest: `Msg_Enqueue` keeps a record only when `to == 0 || to == g_localPlayer`, so two
    /// peers of one game hold different rings. See [`crate::message`].
    ///
    /// not-encoded: per-peer display state.
    pub messages: crate::message::MessageQueue,
    /// C451: the season's letters about this seat's counties.
    /// not-encoded: per-peer display state, read off `last_report` on a load.
    pub season: crate::message::SeasonLetters,
    /// **The tip screens** — `g_tipShown`, the twenty-frame re-arm, whether
    /// `g_screenId` is the tip's `0x27`, and the invasion flag. See
    /// [`crate::tip`].
    ///
/// not-encoded: per-peer display state, and per *run*.
    /// The original clears it at start-up and on the toggle and never on a new
    /// game or a load, so `screens::setup` and `screens::saveload` carry it
    /// across the two places a whole `Game` is replaced.
    pub tips: crate::tip::Tips,
    /// `g_startingGoldChosen` (`0x0053F278`), not-encoded: per run, like [`Self::tips`].
    /// Setup_CommitOptions 0x00499DC3 sets it; FUN_0049C995 0x0049C995 reads it earlier. [V]
    pub chosen_gold: i32,
    /// **`g_multiplayer`** (`0x00553030`): set by `net::start`, `net::resume` and `net::resync`,
    /// cleared by `net::link`.
    /// not-encoded: a property of the session, not of the world.
    pub multiplayer: bool,
    /// Lobby slot → realm, from `lobby::Start`; empty in single player, where
    /// slot 0 is [`Self::player`]. `docs/netcode.md` §5. Not in the save.
    /// not-encoded: dealt from the lobby's Start on every peer; turn::wind's encode_progress hashes it.
    pub seats: Vec<(l2_net::PlayerSlot, u8)>,
    /// C257: realm and the install that played it, so a resumed network game seats by it.
    pub owners: Vec<(u8, crate::net::InstallId)>,
    /// not-encoded: C257, a seat's ask to leave or end its network game; the app answers it.
    pub leaving: Option<crate::screens::leave::Leaving>,
    /// not-encoded: C257, the host's season autosave, encoded at the tick; the app writes it.
    pub season_save: Option<Vec<u8>>,
    /// not-encoded: C447, the save after a battle; the app writes it.
    pub after_battle: crate::turn::AfterBattle,
    /// not-encoded: C468, an order was given since the game began, was loaded, or was last saved by the player.
    pub unsaved: bool,
    /// not-encoded: the Shift key as the window last reported it; a Modern battle reads it, C272.
    pub shift_held: bool,
    /// not-encoded: the Ctrl key likewise; a Modern battle's click reads it, issue 201.
    pub ctrl_held: bool,
    /// not-encoded: the lobby screen's mailbox, presentation. [`crate::net::Link`].
    pub net: crate::net::Link,
    /// not-encoded: C420, the update box on the title page; the app fills it.
    pub updates: crate::update::Shown,
    /// not-encoded: #100, the custom-game page's Import; the app answers it.
    pub map_import: map_import::Mailbox,
    /// **The turn timer** — `DAT_005440C8` and the three globals beside it. See
    /// [`crate::turn_clock`].
    ///
/// Here because the original counts it in
    /// `Turn_Tick`, which runs whatever screen is up, and because a screen
    /// cannot outlive being replaced.
    ///
    /// not-encoded: session state. `Setup_StartGame` restarts the count on a
    /// start and on a load,
    /// the original throws away; and it is not the world's — the only thing it
    /// can do to the world is press End Turn.
    pub turn_clock: crate::turn_clock::TurnClock,
    /// **`DAT_00553ED4` and `DAT_0053F084`** — which capture film and which of a
    /// battle row's four films come next — and the latch `Smk_OnFinished`'s
    /// return to the battle banner reads. See [`crate::movie::Reel`].
    ///
    /// not-encoded: presentation. Neither counter is in any of the original's
    /// save blocks and neither changes anything but which picture is shown.
    pub films: crate::movie::Reel,
    /// FUN_004BB978's clock half: whether this frame's ticks are due under `g_optGameSpeed`.
    ///
    /// not-encoded: per seat, one frame's pacing; a network game ignores it.
    pub pace: crate::screen::pace::Pace,
    /// `Tick_Pulses` (`0x004BBC80`) and `FUN_00451F1A`, `Battle_Frame`'s first calls each frame
    /// on every screen [V]. C284. not-encoded: presentation, one frame of it.
    pub pulses: l2_view::pulses::Pulses,
    /// `g_mapScrollDir` (`0x005533A4`) as `Map_EdgeScroll` (`0x00432221`) leaves it for the top
    /// screen's `update`; `None` elsewhere. `Machine::update_screens` writes it. C285.
    /// not-encoded: presentation, one frame of it.
    pub scroll_dir: Option<l2_view::campaign::Dir>,

    /// **The frame each unit's tick handler wrote before it stepped** —
    /// `+0x07`, which `Map_DrawArmies` draws. See [`UnitFrames`].
    ///
    /// not-encoded: presentation, and one tick of it. Nothing in the kingdom
    /// reads it, and a loaded game's first sweep writes it afresh.
    pub unit_frames: UnitFrames,

    /// **`DAT_0055CE7C`** — which of the standings page's seven categories is
    /// being looked at, 0…6. See [`crate::screens::nobles`].
    ///
/// Here because **the original's is a global**:
    ///
    /// `Game_NewGame` (`0x00497CED`) zeroes it, `FUN_0043524E` writes it from
    /// the tab that was clicked, and `FUN_004351C4` — the court's button —
    /// *reads* it on the way in, to speak the category's name before the page
    /// is drawn. A screen that kept it to itself could not be read by that
    /// button and could not be read by [`crate::audio::Director`], which is
    /// exactly why `docs/audio.json` files the castle chooser's five spoken
    /// names as `blocked`.
    ///
    /// not-encoded: presentation. Which page of a scoreboard somebody has open
    /// cannot change a number in the world.
    pub nobles_category: u8,
    /// **How many times the standings page has been asked to say its category
    /// out loud**, monotone.
    ///
/// Ours, and it is a mechanism: `FUN_004B3994(category)`
    /// has exactly two callers — `FUN_004351C4`, the court's button, and
    /// `FUN_0043524E`, a tab — and *both* speak unconditionally, including
    /// when the tab pressed is the one already showing. A diff on
    /// [`Game::nobles_category`] would miss that press and would miss an open
    /// that did not change the category, so the edge the director watches is
    /// this counter and not the value. Same shape as
    /// [`crate::screen::Machine::clicks`], for the same reason.
    ///
    /// not-encoded: presentation, and one tick of it.
    pub nobles_spoken: u32,

    /// **A narrator line a screen has already decided on** — a monotone count
    /// and the file, the newest of which [`crate::audio::Director`] plays.
    ///
    /// Ours, and the same mechanism as [`Game::nobles_spoken`] for the same
    /// reason: a screen may not reach [`crate::audio::Audio`]
    /// (`docs/netcode.md` D-3), and six of the original's `Sound_PlayFile`
    /// sites sit *inside* a screen handler with their condition on state the
    /// screen keeps to itself. `SaveLoad_Tick` (`0x004AD9F0`) has two, on the
    /// frame the thumb up's latch is taken up; the merchant's four quantity
    /// handlers — `FUN_00435339`, `FUN_0043543D`, `FUN_00435541`,
    /// `FUN_004355DB` — have one each, on the step that crosses from selling
    /// into buying. Neither condition survives to the next tick,
    /// cannot see it and the screen has to say so.
    ///
    /// The count and not the name is the edge, because two presses of the same
    /// button are two lines: [`Game::nobles_spoken`]'s note is the argument.
    ///
    /// not-encoded: presentation, and one tick of it. What a screen asked the
    /// narrator for cannot change a number in the world.
    pub spoken: (u32, &'static str),
    /// `Music_StartCampaign` (`0x00499ACA`) calls that no scene change shows: `County_ChangeOwner`
    /// (`004a0000.c:3045`) and `FUN_004976A1`'s load (`00490000.c:3149`). Monotone. #57
    ///
    /// not-encoded: presentation.
    pub music_cues: u32,
    /// [`Game::sweep_units`] calls since start-up, wrapping. #417
    ///
    /// not-encoded: presentation.
    pub march_sweeps: u32,
    /// Unit slots that called `Sound_StopSlot(0xc)` in `Unit_Step` (`0x00465D28`) as (sweep, slot) over the last [`MARCH_STOPS_KEPT`] sweeps, in order. #180
    ///
    /// not-encoded: presentation.
    pub march_stops: Vec<(u32, usize)>,
    /// Worlds put in this `Game` since start-up: a load, a new game, a network start,
    /// a network resync. Issue #285.
    ///
    /// not-encoded: presentation.
    pub worlds: u32,
    /// `g_battleTrackField`, `g_battleTrackSiege` (`0x00553D28`, `0x00553540`): `Audio`'s, copied here each frame for the
    /// save. Out of the digest: switching music on in a battle steps that seat's toggle alone. C381
    /// codec-via: `save/music.rs`.
    pub battle_music: crate::audio::track::BattleCycle,
    /// `battle_music` came from a save and `Audio` has not taken it yet. not-encoded: presentation, and one tick of it.
    pub battle_music_loaded: bool,
    /// **The Battle Master's book** — `DAT_0051FBC0`, `DAT_0051FD00`,
    /// `DAT_0051FD28`, `DAT_0053E9E0`, `DAT_00568988`, `DAT_00568214` and the
    /// last skirmish's two scores. Screens `0x2E` and `0x2F` read it and
    /// `FUN_0042CC4A` writes it.
    ///
    /// codec-via: the `skirmish` section (`save/skirmish.rs`) for a running skirmish's side and
    /// starting armies; the score table is in `score.dat` (`FUN_0042D216`, `FUN_0042D2DC`), not in the save.
    pub battle_master: crate::screens::ratings::BattleMaster,
}

#[cfg(test)]
mod tests;


