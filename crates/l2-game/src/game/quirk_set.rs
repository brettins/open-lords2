/// **Switches that turn one of the original's *presentation* defects off.**
///
/// [D] C444: `Default` is all `false`, the original's behaviour; a game takes `prefs.fixes`, all `true` unless kept.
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
    /// B63: fixed, closing a screen opened over the village goes back to the village; the original's `g_screenId` is one byte, and `Screen_FrameInput` (`0x0042FF10`) closes to a constant 0.
    pub village_stays_open: bool,
    /// B81: fixed, a letter says that no cart set out; the original's `Transport_Spawn` (`0x004292AF`) finds no tile and says nothing.
    pub lost_shipment_is_told: bool,
    /// B329: fixed, at the far zoom a click with a letter open goes to `Map_Click` (`0x0043CE1A`), which closes it; the original's `Screen_FrameInput` (`0x0042FF10`) zooms in first.
    pub far_click_closes_letter: bool,
    /// B105: fixed, a county with no castle has room for 0; the original's `Castle_DrawStatusBlock` (`0x0041DEDB`) reads the word before its table.
    pub no_castle_no_barracks: bool,
    /// B13: fixed, the slider moves back to what the county gives; the original's `Levy_SetPercent` (`0x00435EBC`) lowers its own copy.
    pub levy_slider_shows_the_levy: bool,
    /// B89: fixed, asking an ally to attack your own county gets a sentence about your county; the original's `Diplo_SendClicked` (`0x00436408`) sends group 244, about your ally's.
    pub own_county_has_its_own_refusal: bool,
    /// B101: fixed, the "Invasions" tip waits for the tip already up; the original's `Tip_Update` (`0x00476AA7`) clears its flag first.
    pub invasion_tip_waits: bool,
    /// B79: fixed, the name on setup page 4 opens selected, so typing replaces it; the original's `Edit_Insert` (`0x00401D26`) writes over it letter by letter.
    pub typing_replaces_the_name: bool,
    /// B107: fixed, a hidden tool tip waits its second again; the original's `FUN_004770B8` hides it and leaves the time stamp.
    pub tool_tip_rests_again: bool,
    /// B62: fixed, the winner of a battle hears `Ff_win.wav`; no instruction in the original names the file.
    pub won_battle_has_its_fanfare: bool,
    /// B302: fixed, taking the last county sends group 124; the original's `County_ChangeOwner` (`0x004A72FE`) tests for the last but one only.
    pub final_county_has_its_letter: bool,
    /// B357: fixed, an open letter goes back in the ring when a battle or another screen opens, and the ring waits out a battle; the original's `Msg_Pump` (`0x00472E46`) dismisses it.
    pub letters_wait_to_be_read: bool,
    /// B359: fixed, New Game in a skirmish is scored as a withdrawal; the original's `FUN_00433DEB` scores it as a battle fought out.
    pub leaving_a_skirmish_is_a_withdrawal: bool,
    /// B360: fixed, the map and the battle say that Game Speed 0 has stopped them; the original's `FUN_004BB978` just runs no tick.
    pub stopped_game_says_so: bool,
}

/// `(field, docs/bugs.md entry)` for every field of [`Quirks`], by number, as the
/// bugs page lists them.
///
/// **The join between this half of the switch list and the catalogue.** It is
/// prose that a machine reads, which is the only kind of prose that cannot go
/// stale: `quirks_catalogue.rs` fails if a field is missing from it, if a row
/// names a field that does not exist, or if a row cites an entry `docs/bugs.md`
/// does not have.
/// #153: the third column is the bugs page's group; a row does not build without one.
pub const PRESENTATION: &[(&str, &str, l2_net::Section)] = &[
    ("levy_slider_shows_the_levy", "B13", l2_net::Section::ScreenAndSound),
    ("won_battle_has_its_fanfare", "B62", l2_net::Section::ScreenAndSound),
    ("village_stays_open", "B63", l2_net::Section::ScreenAndSound),
    ("grey_county_name", "B64", l2_net::Section::ScreenAndSound),
    ("typing_replaces_the_name", "B79", l2_net::Section::ScreenAndSound),
    ("lost_shipment_is_told", "B81", l2_net::Section::ScreenAndSound),
    ("own_county_has_its_own_refusal", "B89", l2_net::Section::ScreenAndSound),
    ("thumbs_down_closes_split_prompt", "B94", l2_net::Section::ScreenAndSound),
    ("invasion_tip_waits", "B101", l2_net::Section::ScreenAndSound),
    ("no_castle_no_barracks", "B105", l2_net::Section::ScreenAndSound),
    ("tool_tip_rests_again", "B107", l2_net::Section::ScreenAndSound),
    ("even_game_speed", "B280", l2_net::Section::ScreenAndSound),
    ("music_hears_new_county", "B293", l2_net::Section::ScreenAndSound),
    ("units_in_depth_order", "B298", l2_net::Section::ScreenAndSound),
    ("film_waits_for_speech", "B299", l2_net::Section::ScreenAndSound),
    ("escape_closes_what_is_open", "B300", l2_net::Section::ScreenAndSound),
    ("final_county_has_its_letter", "B302", l2_net::Section::ScreenAndSound),
    ("bow_faces_its_arrow", "B324", l2_net::Section::ScreenAndSound),
    ("far_click_closes_letter", "B329", l2_net::Section::ScreenAndSound),
    ("end_screen_waits_for_its_click", "B343", l2_net::Section::ScreenAndSound),
    ("overview_order_forgets_the_moat", "B344", l2_net::Section::ScreenAndSound),
    ("letters_wait_to_be_read", "B357", l2_net::Section::ScreenAndSound),
    ("leaving_a_skirmish_is_a_withdrawal", "B359", l2_net::Section::ScreenAndSound),
    ("stopped_game_says_so", "B360", l2_net::Section::ScreenAndSound),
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
            "village_stays_open" => self.village_stays_open,
            "lost_shipment_is_told" => self.lost_shipment_is_told,
            "far_click_closes_letter" => self.far_click_closes_letter,
            "no_castle_no_barracks" => self.no_castle_no_barracks,
            "levy_slider_shows_the_levy" => self.levy_slider_shows_the_levy,
            "own_county_has_its_own_refusal" => self.own_county_has_its_own_refusal,
            "invasion_tip_waits" => self.invasion_tip_waits,
            "typing_replaces_the_name" => self.typing_replaces_the_name,
            "tool_tip_rests_again" => self.tool_tip_rests_again,
            "won_battle_has_its_fanfare" => self.won_battle_has_its_fanfare,
            "final_county_has_its_letter" => self.final_county_has_its_letter,
            "letters_wait_to_be_read" => self.letters_wait_to_be_read,
            "leaving_a_skirmish_is_a_withdrawal" => self.leaving_a_skirmish_is_a_withdrawal,
            "stopped_game_says_so" => self.stopped_game_says_so,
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
            "village_stays_open" => self.village_stays_open = fixed,
            "lost_shipment_is_told" => self.lost_shipment_is_told = fixed,
            "far_click_closes_letter" => self.far_click_closes_letter = fixed,
            "no_castle_no_barracks" => self.no_castle_no_barracks = fixed,
            "levy_slider_shows_the_levy" => self.levy_slider_shows_the_levy = fixed,
            "own_county_has_its_own_refusal" => self.own_county_has_its_own_refusal = fixed,
            "invasion_tip_waits" => self.invasion_tip_waits = fixed,
            "typing_replaces_the_name" => self.typing_replaces_the_name = fixed,
            "tool_tip_rests_again" => self.tool_tip_rests_again = fixed,
            "won_battle_has_its_fanfare" => self.won_battle_has_its_fanfare = fixed,
            "final_county_has_its_letter" => self.final_county_has_its_letter = fixed,
            "letters_wait_to_be_read" => self.letters_wait_to_be_read = fixed,
            "leaving_a_skirmish_is_a_withdrawal" => self.leaving_a_skirmish_is_a_withdrawal = fixed,
            "stopped_game_says_so" => self.stopped_game_says_so = fixed,
            "thumbs_down_closes_split_prompt" => self.thumbs_down_closes_split_prompt = fixed,
            other => debug_assert!(
                !PRESENTATION.iter().any(|(f, _, _)| *f == other),
                "{other} is in PRESENTATION and has no arm in Quirks::set_fixed"
            ),
        }
    }

    /// [D] C444: `l2_net::Quirk::changes_play` for this half.
    pub fn changes_play(field: &str) -> bool {
        field == "even_game_speed"
    }

    /// [D] C444: `l2_net::Quirks::PLAIN` for this half.
    pub fn plain() -> Quirks {
        let mut q = Quirks::default();
        PRESENTATION.iter().filter(|(f, _, _)| !Quirks::changes_play(f)).for_each(|(f, _, _)| q.set_fixed(f, true));
        q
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
            "grey_county_name" => "The name of a county you do not own has the wrong edge",
            // FUN_004BB978 0x004BB978.
            "even_game_speed" => "Game Speed hardly changes until the top, and stops at 0",
            // County_ChangeOwner 0x004A72FE.
            "music_hears_new_county" => "The music changes one county too late",
            // Map_DrawFrame 0x004050F6: Sprite_TopIt's pass, then Map_DrawArmies 0x00408438.
            "units_in_depth_order" => "Armies are drawn over herds and flags in front of them",
            // Smk_PlayLoop 0x0042DBC7 ends the film and the clip plays on; Msg_Dismiss 0x00476768, Msg_PlayVoice 0x004B35C1 stop it.
            "film_waits_for_speech" => "The next message cuts off a fallen lord's last words",
            // App_WndProc 0x004B29BE, Menu_Quit 0x004343F8, Ui_OpenConfirm 0x0040E6F2.
            "escape_closes_what_is_open" => "Pressing Escape twice leaves you stuck in the exit box",
            // BattleMan_FireMissile 0x00483337, Missile_Spawn 0x0046E767, Dir_FromDeltaOctant 0x0046F525.
            "bow_faces_its_arrow" => "Some archers face one way and shoot another",
            // Msg_HandleInput 0x0047685D closes the letter on the press, Screen_FrameInput 0x0042FF10 screen 0x1C on the release.
            "end_screen_waits_for_its_click" => "The message that you have lost can close before you read it",
            // Battle_UpdateHover 0x0047ED9B, Battle_OrderSelection 0x0043C634.
            "overview_order_forgets_the_moat" => "Orders on the overview can get the moat answer",
            // Screen_FrameInput 0x0042FF10.
            "village_stays_open" => "Closing a screen you opened from the village shuts the village too",
            // Transport_Spawn 0x004292AF.
            "lost_shipment_is_told" => "Supplies that cannot set out are not sent, and nobody tells you",
            // Screen_FrameInput 0x0042FF10, Map_ZoomInAtTile 0x004350A1.
            "far_click_closes_letter" => "On the zoomed-out map, a click zooms in and leaves the message up",
            // Castle_DrawStatusBlock 0x0041DEDB.
            "no_castle_no_barracks" => "A county with no castle says it has barracks for 2500 troops",
            // Levy_SetPercent 0x00435EBC.
            "levy_slider_shows_the_levy" => "The army slider can show more than the county will give",
            // Diplo_SendClicked 0x00436408.
            "own_county_has_its_own_refusal" => "Asking an ally to attack your own county gets the wrong reason",
            // Tip_Update 0x00476AA7.
            "invasion_tip_waits" => "The tip about invading is lost if another tip is on screen",
            // Edit_Insert 0x00401D26.
            "typing_replaces_the_name" => "A short name typed over the old one keeps the old one's ending",
            // ToolTip_Draw 0x00476E95.
            "tool_tip_rests_again" => "A tool tip you move away from comes straight back",
            // Battle_ReturnToCampaign 0x004AB383.
            "won_battle_has_its_fanfare" => "Winning a battle plays no fanfare",
            // County_ChangeOwner 0x004A72FE.
            "final_county_has_its_letter" => "Taking the last county brings an ordinary letter",
            // Msg_Pump 0x00472E46.
            "letters_wait_to_be_read" => "A message is thrown away unread when a battle or a screen opens",
            // FUN_00433DEB 0x00433DEB, FUN_0042C64F 0x0042C64F.
            "leaving_a_skirmish_is_a_withdrawal" => "Leaving a skirmish early is scored as if you had won it",
            // FUN_004BB978 0x004BB978.
            "stopped_game_says_so" => "At Game Speed 0 the game stops and nothing says why",
            // Msg_GarrisonSplitClicked 0x004376BB, Msg_Dismiss 0x00476768.
            "thumbs_down_closes_split_prompt" => "Thumbs-down leaves the split-your-army box open",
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
            // B63; screen/machine/drawing.rs.
            "village_stays_open" => "Open the village, then click a button on the side panel. Closing that screen takes you to the map. Fixed: it takes you back to the village.",
            // B81; screens/supplies/screen.rs.
            "lost_shipment_is_told" => "If there is no free ground near the town for a cart, the supplies stay in the county and nothing says so. Fixed: a message tells you they were not sent.",
            // B329; screens/map/map_click.rs.
            "far_click_closes_letter" => "On the normal map a click closes an open message. Zoomed out, the same click zooms in and the message stays. Fixed: it closes the message, unless the message asks a question.",
            // B105; screens/job/castle.rs.
            "no_castle_no_barracks" => "The castle page of a county that has no castle says \"Barracks for 2500 troops\". Fixed: it says 0.",
            // B13; game/game_methods/game_methods/game_methods.rs.
            "levy_slider_shows_the_levy" => "When you raise an army, the slider can stand at 80% while the county gives only 59%. Fixed: it moves back to what you get.",
            // B89; screens/diplomacy/compose/helper.rs.
            "own_county_has_its_own_refusal" => "The refusal says the county is part of your alliance, which is meant for your ally's counties. Fixed: it says the county is yours.",
            // B101; tip/update_part.rs.
            "invasion_tip_waits" => "With tip screens on, the first army you send into another county brings up a tip. If a different tip is open at that moment, it never appears. Fixed: it waits its turn.",
            // B79; text/select.rs.
            "typing_replaces_the_name" => "At the start of a game, type Ed over Player1 and you are called Edayer1. Fixed: the old name is selected, and typing replaces all of it.",
            // B107; tooltip/mod.rs.
            "tool_tip_rests_again" => "A tool tip appears after the pointer rests for a second. Once one has been up, a small move hides it and it returns at once. Fixed: the pointer has to rest again.",
            // B62; audio/events.rs.
            "won_battle_has_its_fanfare" => "Losing a battle plays a fanfare. The game has one for winning too, and never plays it. Fixed: it plays when you win.",
            // B302; arrival.rs.
            "final_county_has_its_letter" => "The game has a letter for your final victory, and never sends it: the last county gets the letter for any other county. Fixed: it gets the final victory letter.",
            // B357; screen/machine/frame.rs.
            "letters_wait_to_be_read" => "A message that is open when a battle starts, or when you open another screen, is gone for good, and so is every message that arrives in the battle. Fixed: they come back afterwards.",
            // B359; screens/battlefield/mod.rs.
            "leaving_a_skirmish_is_a_withdrawal" => "Choose New Game in the middle of a skirmish and the ratings give you points for a victory. Fixed: it counts as a withdrawal, and you get none.",
            // B360; screen/pace.rs.
            "stopped_game_says_so" => "Game Speed 0 stops the turn and the battle, which looks as if the game has locked up. Fixed: the screen says it is paused.",
            other => Self::summary(other),
        }
    }
}

