/// **Switches that turn one of the original's *presentation* defects off.**
///
/// Every field defaults to `false`, which is the original's behaviour, and
/// `docs/bugs.md` names the switch in the entry for the defect it undoes.
///
/// # Why this is not `Options`
///
/// `docs/bugs.md` §6.3 recommends `Options` as the home for a quirk set, and it
/// is right — for the quirks it is arguing about. Every one of them changes a
/// *rule*, and its three constraints follow from that: the value must reach the
/// simulation, must be agreed in the lobby handshake, and must be stamped into
/// replays, at the cost of a `save::VERSION` bump.
///
/// **None of that applies to the colour of a text shadow.** A quirk here cannot
/// reach `l2-kingdom` or `l2-sim`, is not in the save body, is not in the
/// lockstep state, and two players running with different values here compute
/// identical turns — `docs/netcode.md` D-12 says display state must *not* reach
/// the simulation, so putting a shadow colour in the hashed options would be
/// the wrong answer. It lives on [`Assets`],
/// whose whole definition is *"everything the screens draw with, not part of
/// the world."*
///
/// A behavioural quirk still belongs on [`l2_kingdom::kingdom::Options`] and
/// still costs the bump. `docs/bugs.md` §6.3a has the one-line test that tells
/// them apart — *if flipping it can change a number in a saved game it is
/// behavioural; if it can only change which pixels are painted from the same
/// numbers it is presentation* — and `docs/decisions.md` C62 the argument for
/// the group switch that spans both.
///
/// # The table is how the group switch reaches this half
///
/// [`PRESENTATION`] names every field and the `docs/bugs.md` entry it undoes,
/// and [`Quirks::get`] / [`Quirks::set`] go through it. Rust cannot enumerate a
/// struct's fields, and the quirks page must be able to walk *both* sets to show
/// one tri-state parent — a parent that spoke for only half of them would be a
/// parent a player could not trust. `crates/l2-testkit/tests/quirks_catalogue/main.rs`
/// asserts the table names every field and no others.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Quirks {
    /// Draw a county's **name** on the cloudy plate with the grey emboss the
    /// *Sovereign land* lines beneath it use, instead of the parchment emboss
    /// the original uses everywhere.
    ///
    /// Off by default, and that is the whole design: **a set bit means *fixed*,
    /// so faithful is zero.** `docs/bugs.md` B64 has the defect and
    /// [`crate::shell::font::SHADOW_GREY`] the two palette indices.
    ///
    /// This field and the table around it were built on two branches that
/// met, so the comment standing in this space said *"no
    /// presentation quirk has landed yet"* and named this one as the first.
    pub grey_county_name: bool,
    /// B94: fixed, the thumbs-down on the "split your army?" prompt closes it; the original's `Msg_GarrisonSplitClicked`
    /// (`0x004376BB`) calls `Msg_Dismiss` only on the thumbs-up.
    pub thumbs_down_closes_split_prompt: bool,
    /// B280: Game Speed on an even scale, 12 ms at 90 and times 2^(1/3) a notch, 0 the slowest,
    /// where the original's runs 2 ms at 100 and stops at 0. [`crate::screen::pace::Pace`].
    pub even_game_speed: bool,
    /// B293: the campaign music counts the county just taken. Fixed reads
    /// `PctOf(+0x29, g_countyCount)` at the re-pick instead of the stale `+0x60`.
    pub music_hears_new_county: bool,
    /// B298: the campaign map draws `Sprite_TopIt`'s overlays, the path balls and the units in
    /// one pass by lattice row, so a herd or a flag in front of a unit covers it.
    /// [`crate::screens::map::row_order`].
    pub units_in_depth_order: bool,
    /// B299: fixed, `Msg_Pump` (`0x00472E46`) pulls nothing until the clip of a capture or ending film is over,
    /// so the next message's `Msg_PlayVoice` (`0x004B35C1`) and `Msg_Dismiss` (`0x00476768`) find it over. [`crate::movie::Reel::speech_wait`].
    pub film_waits_for_speech: bool,
    /// B300: fixed, Escape closes an open menu, yes/no box or panel and opens no exit box over it;
    /// the original's `Menu_Quit` (`0x004343F8`) runs on every Escape, so a second Escape locks the box.
    pub escape_closes_what_is_open: bool,
    /// B324: fixed, a bow is drawn facing the way its arrow flies; the original draws the man by `Dir_FromDeltaOctant`
    /// and the arrow by `Missile_Spawn`'s `Dir_FromDelta`, which differ between 2:1 and 3:1.
    pub bow_faces_its_arrow: bool,
    /// B343: fixed, screen `0x1C` closes on the release of a press made on it; the original's (`Screen_FrameInput`,
    /// `0x0042FF10`, `00420000.c:7525`) on any release, the letter's own included.
    pub end_screen_waits_for_its_click: bool,
    /// B344: fixed, an order on the overview cries the plain order; the original's `Battle_OrderSelection` (`0x0043C634`)
    /// reads the surface the pointer last had on the field.
    pub overview_order_forgets_the_moat: bool,
    /// B354: fixed, the castle panel says when the store already covers what the castle owes; the original's
    /// `Castle_DrawStatusBlock` (`0x0041DEDB`) says 71/6 and 71/7, *needed*, and 100 seasons. `[V]`
    pub castle_panel_says_when_it_is_paid: bool,
}

/// `(field, docs/bugs.md entry)` for every field of [`Quirks`], in declaration
/// order.
///
/// **The join between this half of the switch list and the catalogue.** It is
/// prose that a machine reads, which is the only kind of prose that cannot go
/// stale: `quirks_catalogue.rs` fails if a field is missing from it, if a row
/// names a field that does not exist, or if a row cites an entry `docs/bugs.md`
/// does not have.
/// #153: the third column is the bugs page's group; a row does not build without one.
pub const PRESENTATION: &[(&str, &str, l2_net::Section)] = &[
    ("grey_county_name", "B64", l2_net::Section::ScreenAndSound),
    ("thumbs_down_closes_split_prompt", "B94", l2_net::Section::ScreenAndSound),
    ("even_game_speed", "B280", l2_net::Section::ScreenAndSound),
    ("music_hears_new_county", "B293", l2_net::Section::ScreenAndSound),
    ("units_in_depth_order", "B298", l2_net::Section::ScreenAndSound),
    ("film_waits_for_speech", "B299", l2_net::Section::ScreenAndSound),
    ("escape_closes_what_is_open", "B300", l2_net::Section::ScreenAndSound),
    ("bow_faces_its_arrow", "B324", l2_net::Section::ScreenAndSound),
    ("end_screen_waits_for_its_click", "B343", l2_net::Section::ScreenAndSound),
    ("overview_order_forgets_the_moat", "B344", l2_net::Section::ScreenAndSound),
    ("castle_panel_says_when_it_is_paid", "B354", l2_net::Section::ScreenAndSound),
];

impl Quirks {
    /// Whether this defect is **fixed** — the field's own sense, and the
    /// opposite of `l2_net::Quirks::reproduces`, which is the sense the
    /// behavioural half is stored in.
    ///
    /// Named by string because the group switch walks [`PRESENTATION`]; every
    /// drawing site reads its own field directly and never comes through here.
    pub fn is_fixed(&self, field: &str) -> bool {
        // One arm per field, and then the fall-through. A field that reached
        // [`PRESENTATION`] without an arm here would read as *"the original's
        // behaviour"* for ever, silently, which is the one failure this method
// can have — so it is asserted.
        match field {
            "grey_county_name" => self.grey_county_name,
            "even_game_speed" => self.even_game_speed,
            "music_hears_new_county" => self.music_hears_new_county,
            "units_in_depth_order" => self.units_in_depth_order,
            "film_waits_for_speech" => self.film_waits_for_speech,
            "escape_closes_what_is_open" => self.escape_closes_what_is_open,
            "bow_faces_its_arrow" => self.bow_faces_its_arrow,
            "end_screen_waits_for_its_click" => self.end_screen_waits_for_its_click,
            "overview_order_forgets_the_moat" => self.overview_order_forgets_the_moat,
            "castle_panel_says_when_it_is_paid" => self.castle_panel_says_when_it_is_paid,
            "thumbs_down_closes_split_prompt" => self.thumbs_down_closes_split_prompt,
            other => {
                debug_assert!(
                    !PRESENTATION.iter().any(|(f, _, _)| *f == other),
                    "{other} is in PRESENTATION and has no arm in Quirks::is_fixed"
                );
                false
            }
        }
    }

/// Set one field. Unknown names are ignored: the
    /// caller is a click on a checkbox, and a page that could crash the game by
    /// naming a field that has been renamed is worse than one that does
    /// nothing.
    pub fn set_fixed(&mut self, field: &str, fixed: bool) {
        match field {
            "grey_county_name" => self.grey_county_name = fixed,
            "even_game_speed" => self.even_game_speed = fixed,
            "music_hears_new_county" => self.music_hears_new_county = fixed,
            "units_in_depth_order" => self.units_in_depth_order = fixed,
            "film_waits_for_speech" => self.film_waits_for_speech = fixed,
            "escape_closes_what_is_open" => self.escape_closes_what_is_open = fixed,
            "bow_faces_its_arrow" => self.bow_faces_its_arrow = fixed,
            "end_screen_waits_for_its_click" => self.end_screen_waits_for_its_click = fixed,
            "overview_order_forgets_the_moat" => self.overview_order_forgets_the_moat = fixed,
            "castle_panel_says_when_it_is_paid" => self.castle_panel_says_when_it_is_paid = fixed,
            "thumbs_down_closes_split_prompt" => self.thumbs_down_closes_split_prompt = fixed,
            other => debug_assert!(
                !PRESENTATION.iter().any(|(f, _, _)| *f == other),
                "{other} is in PRESENTATION and has no arm in Quirks::set_fixed"
            ),
        }
    }

    /// How many presentation defects are reproduced, of how many there are.
    pub fn tally(&self) -> (usize, usize) {
        let fixed = PRESENTATION.iter().filter(|(f, _, _)| self.is_fixed(f)).count();
        (PRESENTATION.len() - fixed, PRESENTATION.len())
    }

    /// The bugs page's line for one field; issue #108.
    pub fn summary(field: &str) -> &str {
        match field {
            // CountyStrip_Draw 0x0040F7D3, Ui_DrawText 0x00402637.
            "grey_county_name" => "County names use the parchment emboss on the cloudy plate",
            // FUN_004BB978 0x004BB978.
            "even_game_speed" => "Game Speed jumps at the top notch and stops at 0",
            // County_ChangeOwner 0x004A72FE.
            "music_hears_new_county" => "Taking a county moves the music one county late",
            // Map_DrawFrame 0x004050F6: Sprite_TopIt's pass, then Map_DrawArmies 0x00408438.
            "units_in_depth_order" => "Units on the map cover the herds and flags in front of them",
            // Smk_PlayLoop 0x0042DBC7 ends the film and the clip plays on; Msg_Dismiss 0x00476768, Msg_PlayVoice 0x004B35C1 stop it.
            "film_waits_for_speech" => "A message after a film cuts off the film's speech",
            // App_WndProc 0x004B29BE, Menu_Quit 0x004343F8, Ui_OpenConfirm 0x0040E6F2.
            "escape_closes_what_is_open" => "Escape puts the exit box over menus and boxes",
            // BattleMan_FireMissile 0x00483337, Missile_Spawn 0x0046E767, Dir_FromDeltaOctant 0x0046F525.
            "bow_faces_its_arrow" => "Some archers face a different way from their arrow",
            // Msg_HandleInput 0x0047685D closes the letter on the press, Screen_FrameInput 0x0042FF10 screen 0x1C on the release.
            "end_screen_waits_for_its_click" => "\"You have lost.\" can close as soon as it opens",
            // Battle_UpdateHover 0x0047ED9B, Battle_OrderSelection 0x0043C634.
            "overview_order_forgets_the_moat" => "Soldiers sent from the overview can give the moat cry",
            // Castle_DrawStatusBlock 0x0041DEDB, Castle_DeliverMaterials 0x00450CCD.
            "castle_panel_says_when_it_is_paid" => "A castle asks for wood or stone you already have",
            // Msg_GarrisonSplitClicked 0x004376BB, Msg_Dismiss 0x00476768.
            "thumbs_down_closes_split_prompt" => "Thumbs-down on the split-your-army box leaves it up",
            other => {
                debug_assert!(
                    !PRESENTATION.iter().any(|(f, _, _)| *f == other),
                    "{other} is in PRESENTATION and has no arm in Quirks::summary"
                );
                other
            }
        }
    }
    /// [D] #276: the bugs page's longer text for one field, as `l2_net::Quirk::detail`.
    pub fn detail(field: &str) -> &str {
        match field {
            // B64; screens/county/strip/draw/main.rs.
            "grey_county_name" => "On a county you do not own, the name keeps the pale yellow edge made for the parchment of your own counties. Fixed: it gets the black and grey edge of the line beneath it.",
            // B280; screen/pace.rs.
            "even_game_speed" => "Each notch adds little until the last, which jumps from 83 to 500 steps a second, and 0 freezes the turn and the battle. Fixed: every notch is an even step, and 0 still moves.",
            // B293; audio/director/mod.rs.
            "music_hears_new_county" => "The music changes as your share of the map grows, but the county that takes you past a mark is not counted until a later screen. Fixed: it is counted at once.",
            // B298; screens/map/events/methods/screen_impl.rs.
            "units_in_depth_order" => "Armies and merchants are drawn after every herd and flag, so a merchant behind a pasture stands on its cows. Fixed: units, herds and flags are drawn back to front together.",
            // B299; screen/machine/frame.rs, screens/movie.rs.
            "film_waits_for_speech" => "A fallen lord's last words, or the narrator's on a capture, can outlast the film, and the next message cuts them off. Fixed: the next message waits for the speech to end; a click on the film skips the wait.",
            // B300; screen/machine/state.rs, screens/confirm.rs.
            "escape_closes_what_is_open" => "Escape opens the exit box over an open menu. Over a box already up it turns that box into the exit box, which No leaves up: only Yes, which quits or leaves the game, gets out. Fixed: Escape closes an open menu, yes/no box or panel, and the exit box opens only where Escape has nothing to close.",
            // B94; screens/message/mod.rs.
            "thumbs_down_closes_split_prompt" => "When an army is too big for a castle you are asked whether to split it. The thumbs-down leaves the box up; its corner button or the right mouse button closes it. Fixed: the thumbs-down closes it.",
            // B324; l2-view scene/render.rs.
            "bow_faces_its_arrow" => "An archer shooting at a slant can hold his bow on the diagonal while his arrow flies straight along one of the field's lines. Fixed: the bow is drawn facing the way the arrow flies.",
            // B343 (#524); screens/conquest.rs.
            "end_screen_waits_for_its_click" => "With Animations off, clicking OK on the \"Defeat!\" letter opens the end screen, and letting go of the button closes it. Fixed: it stays up until you click it.",
            // B344 (#519); battlefield/logic/methods/view.rs.
            "overview_order_forgets_the_moat" => "With Classic battle controls, take the pointer from a moat straight off the field, then give an order on the overview: the soldiers answer as if sent into the moat. Fixed: they give the plain order cry.",
            // B354; screens/job/castle.rs.
            "castle_panel_says_when_it_is_paid" => "A castle takes its wood and stone at the end of the season, or when you trade with a merchant in its county. Until then its panel says they are needed, however much you have. Fixed: when you have enough, it says they are due at season end and that no builders can work until next season.",
            other => Self::summary(other),
        }
    }
}

