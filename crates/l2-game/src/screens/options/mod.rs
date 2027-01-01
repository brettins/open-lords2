//! The premise this module was written against was *"find the options screen in
//! the binary and reproduce it"*. There isn't one. The Options drop-down
//! (`L2.eng` group 2) opens **three** separate modal panels, a fourth hangs off
//! the Help menu, and two more entries open the shared value spinner — six
//! controls behind one menu, with three `g_screenId` values between them:
//!
//! | menu item | screen | painter | `L2.eng` |
//! |---|---|---|---|
//! | Options ▸ Advanced | `0x39` | `Screen_AdvancedOptions` `0x00414F68` | 50 |
//! | Options ▸ Sounds | `0x42` | `Screen_SoundOptions` `0x0041515C` | 51 |
//! | Options ▸ Display | `0x43` | `Screen_DisplayOptions` `0x004152EA` | 52 |
//! | Options ▸ Game Speed | `0x21` | `Screen_SliderBox` `0x0040CD58` | 12/1 |
//! | Options ▸ Scroll Speed | `0x21` | the same | 12/2 |
//! | Help ▸ Game Help | `0x31` | `Screen_HelpOptions` `0x004154EA` | 45 |
//!
//! They are one shape four times over: `FUN_004093E0` (which is
//! `Ui_DrawBoxBorder(1, …)` plus `Ui_DrawBoxInterior` inset one cell), a
//! heading, N label rows, N state words out of group 18 or 19, and
//! `Ui_OkButton`. Every coordinate below is a literal in the painter.
//!
//! ```text
//! Screen_HelpOptions():                                         0x004154EA
//!   g_helpOptWidgetCount = 3
//!   FUN_004093E0(0x60, 0x80, 0x16, 0x0B)     border set 1 at (96, 128) 352x176
//!   Eng_DrawString(45, 3, 0x80, 0x100, body)    "Start game help"  (128, 256)
//!   Ui_OkButton(0x194, 0x106, 0)                                   (404, 262)
//!   Eng_DrawString(45, 0, 0x80, 0x94,  heading) "Help Options"     (128, 148)
//!   Eng_DrawString(45, 1, 0x80, 0xC0,  body)    "Tip screens"      (128, 192)
//!   Eng_DrawString(45, 2, 0x80, 0xE0,  body)    "Tool tips"        (128, 224)
//!   Eng_DrawString(18, tipScreens ? 0 : 1, 0x120, 0xC0, body)      (288, 192)
//!   Eng_DrawString(18, toolTips   ? 0 : 1, 0x120, 0xE0, body)      (288, 224)
//!
//! Screen_AdvancedOptions():                                     0x00414F68
//!   FUN_004093E0(0x30, 0x60, 0x18, 0x0D)      set 1 at (48, 96)     384x208
//!   Eng_DrawString(50, 0, 0x40, 0x74,  heading) "Advanced options." (64, 116)
//!   Eng_DrawString(50, 1, 0x60, 0xA0,  body)   "Advanced farming"   (96, 160)
//!   Eng_DrawString(50, 2, 0x60, 0xC0,  body)   "Army foraging"      (96, 192)
//!   Eng_DrawString(50, 3, 0x60, 0xE0,  body)   "Exploration"        (96, 224)
//!   Eng_DrawString(50, 4, 0x60, 0x100, body)   "Fight humans only?" (96, 256)
//!   Eng_DrawString(18, advancedFarming ? 0 : 1, 0x140, 0xA0, body) (320, 160)
//!   Eng_DrawString(18, armiesEat       ? 0 : 1, 0x140, 0xC0, body) (320, 192)
//!   Eng_DrawString(18, exploration     ? 0 : 1, 0x140, 0xE0, body) (320, 224)
//!   Eng_DrawString(18, fightHumansOnly ? 1 : 0, 0x140, 0x100, body)  <- INVERTED
//!   g_advancedOptWidgetCount = 4
//!   Ui_OkButton(0x188, 0x100, 0)                                  (392, 256)
//!
//! Screen_SoundOptions():                                        0x0041515C
//!   FUN_004093E0(0x30, 0x60, 0x18, 0x0C)      set 1 at (48, 96)     384x192
//!   Eng_DrawString(51, 0, 0x40, 0x74, heading) "Sounds"             (64, 116)
//!   Eng_DrawString(51, 1, 0x60, 0xA0, body)    "Music"              (96, 160)
//!   Eng_DrawString(51, 2, 0x60, 0xC0, body)    "Sound effects"      (96, 192)
//!   Eng_DrawString(51, 3, 0x60, 0xE0, body)    "Speech"             (96, 224)
//!   Eng_DrawString(19, music   ? 0 : 1, 0x140, 0xA0, body)         (320, 160)
//!   Eng_DrawString(19, effects ? 0 : 1, 0x140, 0xC0, body)         (320, 192)
//!   Eng_DrawString(19, speech  ? 0 : 1, 0x140, 0xE0, body)         (320, 224)
//!   g_soundOptWidgetCount = 3
//!   Ui_OkButton(0x188, 0xF0, 0)                                    (392, 240)
//!
//! Screen_DisplayOptions():                                      0x004152EA
//!   FUN_004093E0(0x30, 0x90, 0x18, 0x0A)      set 1 at (48, 144)    384x160
//!   Eng_DrawString(52, 2, 0x60, 0xF0, body)    "Full screen"        (96, 240)
//!   Eng_DrawString(18, fullScreen == 1 ? 0 : 1, 0x140, 0xF0, body) (320, 240)
//!   if (!fullScreen)
//!     Eng_DrawString(52, 3, 0x48, 0x108, body) "(F5 key re-sizes…)" (72, 264)
//!   g_displayOptWidgetCount = 2
//!   Ui_OkButton(0x188, 0x100, 0)                                   (392, 256)
//!   Eng_DrawString(52, 0, 0x40, 0xA4, heading) "Display options"    (64, 164)
//!   Eng_DrawString(52, 1, 0x60, 0xD0, body)    "Animations"         (96, 208)
//!   Eng_DrawString(19, animations ? 0 : 1, 0x140, 0xD0, body)      (320, 208)
//! ```
//!
//! Three of that panel's four rows read `if (flag == 0) "No" else "Yes"`. The
//! fourth, *"Fight humans only?"*, reads `if (g_optFightHumansOnly == 0) "Yes"
//! else "No"` — the opposite. `[V]`, and it is the binary's, not a slip here:
//!
//! `FUN_004A6A30` auto-resolves a battle the local player is not in **when the
//! byte is 0**, so the byte is really *"fight everything"* and the panel is
//! printing its negation. [`Setting::FightHumansOnly`] keeps the byte and turns
//! the sense round in exactly one place.
//!
//! ```text
//!   g_advancedOptWidgets 0x004DDC10  4 records, then g_soundOptWidgets    count 4
//!   g_soundOptWidgets    0x004DDC70  3 records, then g_displayOptWidgets  count 3
//!   g_displayOptWidgets  0x004DDCB8  2 records, then g_helpOptWidgets     count 2
//!   g_helpOptWidgets     0x004DDCE8  3 records, then an unnamed table     count 3
//! ```
//!
//! The one thing that turned up is **next door**: `0x004DDD30`, immediately
//! after `g_helpOptWidgets`' three records and before `g_saveLoadWidgets` at
//! `0x004DDD78`, holds **three more 24-byte records** — `(376, 176)`,
//! `(376, 216)` and `(376, 256)`, frame 19, kind 4, handlers `0x0043441C`,
//! `0x004344BA` and `0x004344D6`. The last two are one line each,
//! `g_confirmAnswer = 1` and `g_confirmAnswer = 0`; the first is the callback
//! `Menu_Quit` hands to `Ui_OpenConfirm(0, …)`, *"Exit the game?"*. **No
//! `Widget_Draw` or `Widget_Test` call site anywhere in the image names
//! `0x004DDD30`** — `grep` over the whole decompilation finds the address only
//! in `.data` — so those three buttons exist, cost 72 bytes, and are drawn by
//! nothing. Recorded here
//!
//! Reading `FUN_0043441C` for that settles something else, which belongs to
//! screen `0x45`
//! records it: **answering *yes* to *"Exit the game?"* does not exit.** While
//! `DAT_0053F644` is under 3 it increments it, sets `g_screenId = 0x45` and
//! checks that `lom.256` is on disk — the Lords of Magic advertisement — and
//! only sets `g_quitRequest` if the file is *missing*. `Screen_FrameInput`'s
//! whole `0x45` arm is *any mouse release sets `g_quitRequest = 1`*, so **the
//! advertisement is the last thing the game shows and a click on it is the
//! exit.** `[V]` On the old Sierra service (`DAT_00568464`) it leaves the net game and
//! goes to `0x1F` page 1 instead, and *no* to the box restores
//! `g_screenIdSaved`.
//!
//! Each panel is a `Ui_DrawBox`, a heading, N label rows, and one **24 × 24
//! widget** per row taken from a 24-byte widget table in `.data`, hit-tested at
//! offset (0, 0) so the record's `x`/`y` are absolute screen pixels. The state
//! word is a second string drawn at a second x. `[V]` — the tables were read out
//! of `.data` and their callbacks match the painters' rows one for one:
//!
//! | screen | widget table | rows |
//! |---|---|---|
//! | `0x39` | `g_advancedOptWidgets` `0x004DDC10` | 4 |
//! | `0x42` | `g_soundOptWidgets` `0x004DDC70` | 3 |
//! | `0x43` | `g_displayOptWidgets` `0x004DDCB8` | 2 |
//! | `0x31` | `g_helpOptWidgets` `0x004DDCE8` | 3 |
//!
//! Group 18 is `Yes` / `No` / `Cancel` and group 19 is `On` / `Off` / `Cancel`,
//! and **the Display panel uses both** — *Animations* is On/Off and *Full
//! screen* is Yes/No. That is not tidy and it is what the painter does. `[V]`
//!
//! [`Page::Quirks`] has no `g_screenId`, no painter and no `L2.eng` group,
//! because the original has no such page and could not: to it these are not
//! settings. It is marked on screen, in our own font,
//! [`crate::screens::index`] is. `docs/decisions.md` C62.
//!
//! * only the 24 × 24 widget boxes and the close button are hot. A row's *label*
//! is not a hotspot,
//! * **every** click inside or outside the window is consumed
//!   ([`Transition::Stay`]), never [`Transition::Pass`]. A player has already
//!   reported that *"clicking anywhere inside a window used to close it"*, and
//!   the fall-through version of that fault is worse: it acts on the map behind;
//! * closing is the close button **on the release**, or a right release — the
//!   original's own two (`Screen_FrameInput` tests `g_mouseRightReleased`
//!   before `Ui_OkButtonClicked()` on all four ids, and `L2.eng` group 12 index
//!   0 is *"Click Right to Exit"*) — and `Escape`, which is ours.
//!
//! **All twelve widget records carry kind 5** at `+0x0F`, so a row's picture
//! goes down on the press and its `Opt_Toggle*` runs **twenty frames later**,
//! out of `Widget_Test`'s countdown. Ours acted on the click, which is the
//! gauntlets' defect on a screen that had no `docs/arms.json` record to catch
//! it. [`Row::kind`] declares it and [`Press`] does the rest; the handlers are
//! in [`toggle`] and `OptionsScreen::fire`.

mod page;
pub use page::*;
mod words;
pub use words::*;
mod screen;
pub use screen::*;
mod quirks_page;
pub use quirks_page::*;


use crate::game::PRESENTATION;


#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Advanced,
    Sound,
    Display,
    Help,
    Quirks,
    /// [D] ours, C307: Display's fold (C291), the battlefield's rows of ours.
    Battlefield,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    Behavioural(l2_kingdom::Quirk),
    Presentation(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct QuirkRow {
    pub entry: &'static str,
    pub home: Home,
    pub section: l2_kingdom::Section,
}

/// [D] C444: within a group the bugs that hurt a player most come first; one not named here follows, by number.
const WORST_FIRST: &[&str] = &[
    // Battles.
    "B76", "B278", "B340", "B277", "B325", "B358", "B102", "B267", "B295", "B322",
    // Stuck or lost.
    "B300", "B357", "B99", "B108", "B343", "B81", "B387", "B360", "B94", "B63", "B348", "B329", "B299", "B101",
    // Winning.
    "B53", "B302", "B347", "B359", "B52", "B51",
    // Counties.
    "B275", "B84", "B274", "B339",
    // Words.
    "B354", "B13", "B342", "B341", "B97", "B104", "B89", "B79", "B105", "B15", "B16",
    // Drawing and sound.
    "B298", "B294", "B324", "B62", "B293", "B344", "B107", "B64",
    // Rule changes.
    "B381", "B309", "B276", "B8", "B14", "B279", "B109", "B1", "B2", "B280", "B349", "B4", "B17", "B42", "B3", "B10",
];

/// [D] #153: by group, in `Section::ALL`'s order, then by [`WORST_FIRST`].
pub fn quirk_rows() -> Vec<QuirkRow> {
    // Sorting them at each call made a pointer move over the page cost 5 ms.
    static ROWS: std::sync::LazyLock<Vec<QuirkRow>> = std::sync::LazyLock::new(sorted_rows);
    ROWS.clone()
}

fn sorted_rows() -> Vec<QuirkRow> {
    let mut rows: Vec<QuirkRow> = PRESENTATION
        .iter()
        .map(|(field, entry, section)| QuirkRow { entry, home: Home::Presentation(field), section: if crate::game::Quirks::changes_play(field) { l2_kingdom::Section::RuleChanges } else { *section } })
        .collect();
    rows.extend(
        l2_kingdom::Quirk::ALL
            .iter()
            .map(|q| QuirkRow { entry: q.entry(), home: Home::Behavioural(*q), section: q.section() }),
    );
    let rank = |r: &QuirkRow| WORST_FIRST.iter().position(|e| *e == r.entry).unwrap_or(WORST_FIRST.len());
    rows.sort_by_key(|r| (r.section, rank(r), entry_number(r.entry), r.entry));
    rows
}

/// #153: "B64" sorts before "B280", so a group reads in its entries' order.
fn entry_number(entry: &str) -> u32 {
    entry.trim_start_matches('B').chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}

/// [D] #153, C444: one line of the bugs page's list; a heading's box is its whole group's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuirkItem {
    Heading(l2_kingdom::Section),
    /// An index into [`quirk_rows`].
    Bug(usize),
}

pub fn quirk_items() -> Vec<QuirkItem> {
    static ITEMS: std::sync::LazyLock<Vec<QuirkItem>> = std::sync::LazyLock::new(grouped_items);
    ITEMS.clone()
}

fn grouped_items() -> Vec<QuirkItem> {
    let rows = quirk_rows();
    let mut items = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if i == 0 || rows[i - 1].section != row.section {
            items.push(QuirkItem::Heading(row.section));
        }
        items.push(QuirkItem::Bug(i));
    }
    items
}

pub fn quirk_reproduced(row: QuirkRow, game: &crate::Game) -> bool {
    match row.home {
        Home::Behavioural(q) => game.kingdom.options.quirks.reproduces(q),
        Home::Presentation(field) => !game.presentation_quirks.is_fixed(field),
    }
}

/// #300: a network game keeps its host's rule fixes; presentation rows stay the player's.
pub fn quirk_locked(row: QuirkRow, game: &crate::Game) -> bool {
    matches!(row.home, Home::Behavioural(_)) && game.net.lockstep
}

/// Issue #15: a network game plays these fixed, whatever the host chose.
pub fn quirk_fixed_online(row: QuirkRow, game: &crate::Game) -> bool {
    matches!(row.home, Home::Behavioural(q) if q.fixed_online() && game.net.lockstep)
}

/// [D] #300: what a click on a held rule row says, as `battlefield::ZOOM_HELD`.
pub const QUIRK_HELD: &str = "The host chose this game's fixes.";

/// [D] C464: a tick outside a network game is the player's own choice, for every game.
pub fn set_quirk(row: QuirkRow, reproduced: bool, game: &mut crate::Game) {
    if quirk_locked(row, game) {
        game.net.notice = Some((QUIRK_HELD.into(), crate::net::NOTICE));
        return;
    }
    put_aside(row, false, game);
    match row.home {
        Home::Behavioural(q) => {
            game.issue(crate::command::SetQuirk { quirk: q, reproduced });
            game.prefs.fixes.set_reproduced(q, reproduced);
        }
        Home::Presentation(field) => {
            game.presentation_quirks.set_fixed(field, !reproduced);
            game.prefs.screen_fixes.set_fixed(field, !reproduced);
        }
    }
}

/// C315: after a Classic or Enhanced pick, this game takes the fixes `prefs` holds.
/// A network game's rules are every seat's, so there only the screen fixes follow.
pub fn quirks_follow_prefs(game: &mut crate::Game) {
    let want = game.prefs;
    game.presentation_quirks = want.screen_fixes;
    // #300: `Link::own_fixes` is the player's own set while a host's is played.
    if let Some(own) = &mut game.net.own_fixes {
        *own = want.fixes;
    }
    if game.net.lockstep {
        return;
    }
    for q in l2_net::Quirk::ALL {
        if game.kingdom.options.quirks.is_fixed(*q) != want.fixes.is_fixed(*q) {
            game.issue(crate::command::SetQuirk { quirk: *q, reproduced: !want.fixes.is_fixed(*q) });
        }
    }
}

/// [D] C444: whether a row changes how the original plays, not only a plain bug.
pub fn quirk_changes_play(row: QuirkRow) -> bool {
    row.section == l2_kingdom::Section::RuleChanges
}

/// [D] C444: which of `CHOICE_WORDS` this game plays by; `None` is the player's own mix.
pub fn quirk_choice(game: &crate::Game) -> Option<usize> {
    let rows = quirk_rows();
    if rows.iter().filter(|r| !quirk_changes_play(**r)).all(|r| quirk_ticked(*r, game)) {
        return Some(0);
    }
    rows.iter().all(|r| !quirk_ticked(*r, game)).then_some(1)
}

/// [D] C444: the first choice fixes the plain bugs and leaves the rule changes as they are; the second is the original, whole.
/// C464: the second sets the ticked rule changes aside, and the first puts them back. A row a network game holds is left as it is.
pub fn set_quirk_choice(i: usize, game: &mut crate::Game) {
    let before = game.prefs;
    for row in quirk_rows() {
        let change = quirk_changes_play(row);
        let moves = change && !quirk_locked(row, game);
        let taken = |rules: l2_net::Quirks, screen: crate::game::Quirks| match row.home {
            Home::Behavioural(q) => rules.is_fixed(q),
            Home::Presentation(field) => screen.is_fixed(field),
        };
        let (aside, was) = (taken(before.set_aside.0, before.set_aside.1), taken(before.fixes, before.screen_fixes));
        if i == 1 || !change || (moves && aside) {
            set_quirk(row, i == 1, game);
        }
        if i == 1 && moves && (was || aside) {
            put_aside(row, true, game);
        }
    }
}

/// [D] C464: a rule change set by hand is no longer one to put back.
fn put_aside(row: QuirkRow, aside: bool, game: &mut crate::Game) {
    let (rules, screen) = &mut game.prefs.set_aside;
    match row.home {
        Home::Behavioural(q) => rules.set_reproduced(q, !aside),
        Home::Presentation(field) => screen.set_fixed(field, aside),
    }
}

fn group(section: l2_kingdom::Section) -> impl Iterator<Item = QuirkRow> {
    quirk_rows().into_iter().filter(move |r| r.section == section)
}

/// [D] C444: a group's box: ticked, clear, or `None` for part of it.
pub fn group_ticked(section: l2_kingdom::Section, game: &crate::Game) -> Option<bool> {
    let mut ticks = group(section).map(|r| quirk_ticked(r, game));
    let first = ticks.next()?;
    ticks.all(|t| t == first).then_some(first)
}

/// [D] C444: a press on a group's box ticks every bug in it, or clears them when all it can move are ticked.
/// A network game's held rows stay; [`QUIRK_HELD`] says so when the press would have moved one, or the whole group is held.
pub fn toggle_group(section: l2_kingdom::Section, game: &mut crate::Game) {
    let held = group(section).all(|r| quirk_locked(r, game));
    let clear = group(section).filter(|r| !quirk_locked(*r, game)).all(|r| quirk_ticked(r, game));
    for row in group(section) {
        if held || quirk_ticked(row, game) == clear {
            set_quirk(row, clear, game);
        }
    }
}

/// [D] C444: how many of the plain bugs, or of the rule changes, are ticked, and how many there are.
pub fn quirk_tally(game: &crate::Game, changes_play: bool) -> (usize, usize) {
    let rows: Vec<QuirkRow> = quirk_rows().into_iter().filter(|r| quirk_changes_play(*r) == changes_play).collect();
    (rows.iter().filter(|r| quirk_ticked(**r, game)).count(), rows.len())
}

/// [D] #153, C444: Advanced's word for the row.
pub fn quirk_fixes_word(game: &crate::Game) -> String {
    match (quirk_choice(game), quirk_tally(game, false)) {
        (Some(0), _) => "Fixed".into(),
        (Some(_), _) => "All kept".into(),
        (None, (fixed, all)) => format!("{} kept", all - fixed),
    }
}

/// [D] #267: no such row in the original; the words are not in `L2.eng`.
pub fn battle_view_word(ctx: &crate::screen::Ctx) -> String {
    let rows = Page::Battlefield.rows();
    let on = rows.iter().filter(|r| value(r.setting, ctx)).count();
    match on {
        0 => "None on".to_string(),
        n if n == rows.len() => "Both on".to_string(),
        n => format!("{n} of {} on", rows.len()),
    }
}

/// #153: a tick is a fix.
pub fn quirk_ticked(row: QuirkRow, game: &crate::Game) -> bool {
    !quirk_reproduced(row, game)
}

pub fn quirk_summary(row: QuirkRow) -> &'static str {
    match row.home {
        Home::Behavioural(q) => q.summary(),
        Home::Presentation(field) => crate::game::Quirks::summary(field),
    }
}

/// [D] #276: the longer text the page shows for the row pointed at.
pub fn quirk_detail(row: QuirkRow) -> &'static str {
    match row.home {
        Home::Behavioural(q) => q.detail(),
        Home::Presentation(field) => crate::game::Quirks::detail(field),
    }
}

/// [D] C444: which choice turns a rule change on; a plain bug says nothing, both fix it.
pub fn quirk_why(row: QuirkRow) -> Option<String> {
    if !quirk_changes_play(row) {
        return None;
    }
    let (enhanced, online) = match row.home {
        Home::Behavioural(q) => (crate::game::enhanced_changes(q), q.fixed_online()),
        Home::Presentation(field) => (crate::game::enhanced_changes_screen(field), false),
    };
    let on = if enhanced { "Fixed in Enhanced only." } else { "Not fixed in Classic or Enhanced." };
    Some(format!("{on}{}", if online { " Always fixed in network games." } else { "" }))
}
