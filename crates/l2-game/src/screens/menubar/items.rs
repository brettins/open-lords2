use super::*;
use l2_view::text;
use crate::input::Rect;
use crate::screen::Ctx;
use crate::screens::options::Page;
use crate::shell::font;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    NewGame,
    Load,
    Save,
    Quit,
    Options(Page),
    Slider(crate::screens::slider::Spin),
    Help(u32),
    About,
    /// C257: a joiner's Quit.
    LeaveGame,
    /// Ours, issue 205.
    BattleKeys,
    /// C257: the host's Quit.
    EndGame,
}

/// C257: an item with no `L2.eng` string; [`ours`] says it.
pub const OURS: usize = usize::MAX;

/// C257: a network game's File menu. No New Game and no Load (C245: a load would
/// change one seat's world); Save is the host's alone; Quit is *Leave game* for a
/// joiner and *End game for all* for the host. `[D]` ours: the original kept
/// all four on every seat (`Menu_SaveGame` `0x00433F49` globs `.sva`/`.svb` by
/// `g_netIsMaster`; `SaveLoad_Tick` `0x004AD9F0` sends net command `0x17`/`0x18`).
pub const HOST_FILE: &[(i32, usize, Item)] = &[(0, 3, Item::Save), (20, OURS, Item::EndGame)];
pub const JOINER_FILE: &[(i32, usize, Item)] = &[(0, OURS, Item::LeaveGame)];

pub fn rows(game: &crate::Game, menu: usize) -> &'static [(i32, usize, Item)] {
    match (menu, game.net.lockstep, game.net.hosting) {
        (0, true, true) => HOST_FILE,
        (0, true, false) => JOINER_FILE,
        (2, ..) if !game.battle.as_ref().is_some_and(|b| b.is_modern()) => MENUS[2].originals(),
        _ => MENUS[menu].items,
    }
}

/// C257's captions; title case as `L2.eng` group 1 is.
pub fn ours(item: Item) -> &'static str {
    match item {
        Item::LeaveGame => "Leave game",
        // [D] the plate is the original's 192 px; the box it opens says "Everyone goes back to the lobby."
        Item::EndGame => "End game for all",
        Item::BattleKeys => crate::screens::battle_keys::CAPTION,
        Item::Options(Page::Enhanced) => "Enhanced",
        Item::Options(Page::Quirks) => crate::screens::options::TITLE,
        _ => "",
    }
}

/// One drop-down: its `L2.eng` group and its items, `(y, stringIndex, handler)`.
pub struct Menu {
    pub group: usize,
    pub items: &'static [(i32, usize, Item)],
    /// Ours: the caption to fall back on with no `L2.eng` loaded.
    pub fallback: &'static str,
    pub item_fallbacks: &'static [&'static str],
}

/// **`g_menuBarItems` (`0x004DC428`) and its three item tables**, verbatim from
/// `node tools/oracle/widgets.js menu 4dc428 3`.
///
/// Four items, five items, seven items; `L2.eng` groups 1, 2 and 3 hold exactly
/// four, five and seven strings after their label, the `y` column is 0, 20,
/// 40, … with no gaps and the string indices are 1, 2, 3, … with no gaps.
pub const MENUS: [Menu; 3] = [
    Menu {
        group: 1,
        items: &[
            (0, 1, Item::NewGame),
            (20, 2, Item::Load),
            (40, 3, Item::Save),
            (60, 4, Item::Quit),
        ],
        fallback: "FILE",
        item_fallbacks: &["NEW GAME", "LOAD", "SAVE", "QUIT"],
    },
    Menu {
        group: 2,
        items: &[
            (0, 1, Item::Options(Page::Advanced)),
            (20, 2, Item::Options(Page::Sound)),
            (40, 3, Item::Options(Page::Display)),
            (60, 4, Item::Slider(crate::screens::slider::Spin::GameSpeed)),
            (80, 5, Item::Slider(crate::screens::slider::Spin::ScrollSpeed)),
            // [D] C471: ours, after the original's five.
            (100, OURS, Item::Options(Page::Enhanced)),
            (120, OURS, Item::Options(Page::Quirks)),
        ],
        fallback: "OPTIONS",
        item_fallbacks: &["ADVANCED", "SOUNDS", "DISPLAY", "GAME SPEED", "SCROLL SPEED"],
    },
    Menu {
        group: 3,
        items: &[
            (0, 1, Item::Options(Page::Help)),
            (20, 2, Item::Help(0x123)),
            (40, 3, Item::Help(0x124)),
            (60, 4, Item::Help(0x125)),
            (80, 5, Item::Help(0x126)),
            (100, 6, Item::Help(0x127)),
            (120, 7, Item::About),
            (140, OURS, Item::BattleKeys),
        ],
        fallback: "HELP",
        item_fallbacks: &[
            "GAME HELP",
            "HOW DO I...",
            "GROW GRAIN?",
            "BUILD A CASTLE?",
            "MAKE WEAPONS?",
            "MANAGE EACH TURN?",
            "ABOUT",
        ],
    },
];

impl Menu {
    /// The rows `g_menuBarItems` (`0x004DC428`) has, without ours after them (C315).
    pub fn originals(&self) -> &'static [(i32, usize, Item)] {
        let n = self.items.iter().take_while(|r| r.1 != OURS).count();
        &self.items[..n]
    }
}

/// The title caption, from `L2.eng` group `n` index 0 or from the fallback.
pub fn title_text(ctx: &Ctx, menu: usize) -> String {
    let m = &MENUS[menu];
    let s = ctx.assets.shell.text(m.group, 0);
    if s.is_empty() {
        m.fallback.to_string()
    } else {
        s.to_string()
    }
}

pub fn item_text(ctx: &Ctx, menu: usize, item: usize) -> String {
    let m = &MENUS[menu];
    let (_, index, what) = rows(ctx.game, menu)[item];
    if index == OURS {
        return ours(what).to_string();
    }
    let s = ctx.assets.shell.text(m.group, index);
    if s.is_empty() {
        let n = m.items.iter().position(|r| r.1 == index).unwrap_or(0);
        m.item_fallbacks[n].to_string()
    } else {
        // [D] ours: group 3 index 6 is "Manage each turn.?" in `L2.eng` [V], and the three captions above it have no full stop.
        if (m.group, index) == (3, 6) { s.replace(".?", "?") } else { s.to_string() }
    }
}

pub fn titles(ctx: &Ctx) -> [Rect; 3] {
    titles_from(ctx, bar_left(ctx))
}

/// [`titles`] of a bar whose left edge is `left`: a drawing's own canvas (C414).
pub(super) fn titles_from(ctx: &Ctx, left: i32) -> [Rect; 3] {
    let captions = [title_text(ctx, 0), title_text(ctx, 1), title_text(ctx, 2)];
    title_boxes(&captions, |s| match ctx.assets.shell.body.as_ref() {
        Some(f) => f.width(s),
        None => text::width(s),
    })
    .map(|r| Rect::new(r.x + left, r.y, r.w, r.h))
}

/// #81, C296, C300 `[D]` ours: the frame's left edge in the bar's own x. The map
/// and the battlefield both draw the whole frame with their 640 at the right edge.
pub fn bar_left(ctx: &Ctx) -> i32 {
    -crate::screen::Frame::wide_origin(ctx.assets.frame_w)
}

pub fn title_boxes(captions: &[String; 3], measure: impl Fn(&str) -> i32) -> [Rect; 3] {
    let mut out = [Rect::new(0, 0, 0, 0); 3];
    let mut pen = BAR_X;
    for (slot, caption) in out.iter_mut().zip(captions) {
        // Ui_DrawText 0x00402637 00400000.c:1191 `g_penAdvance += 4` after the last glyph;
        // Ui_DrawMenuTitles 0x0040C5B0 stores that pen as measuredX (`items[1]`) [V].
        let w = measure(caption) + font::SPACE_ADVANCE;
        *slot = Rect::new(pen, BAR_Y, w, TITLE_H);
        pen += w + TITLE_GAP;
    }
    out
}

/// C470, B395 `[D]` ours: a word's click block. `Menu_HitTitle` (`0x0040E00A`) answers on [`titles`]' boxes alone.
/// The bar's whole height; half the space between two words each; *File* from the frame's left edge.
pub fn title_blocks(titles: &[Rect; 3], left: i32) -> [Rect; 3] {
    // Ui_DrawText 0x00402637 `g_penAdvance += 4`: the word ends 4 px inside its box.
    let side = (TITLE_GAP + font::SPACE_ADVANCE) / 2;
    std::array::from_fn(|i| {
        let t = titles[i];
        let x0 = if i == 0 { left } else { t.x - side };
        let x1 = titles.get(i + 1).map_or(t.x + t.w - font::SPACE_ADVANCE + side, |next| next.x - side);
        Rect::new(x0, 0, x1 - x0, l2_view::campaign::TOP_BAR_H)
    })
}

/// `Menu_HitTitle` (`0x0040E00A`), zero-based, on [`title_blocks`].
pub fn title_at(ctx: &Ctx, x: i32, y: i32) -> Option<usize> {
    title_blocks(&titles(ctx), bar_left(ctx)).iter().position(|r| r.contains(x, y))
}

/// The rectangle one item of an open drop-down occupies — `FUN_0040E099`.
pub fn item_rect(titles: &[Rect; 3], menu: usize, item: usize) -> Rect {
    row_rect(titles, menu, MENUS[menu].items[item].0)
}

/// C470, B395 `[D]` ours: the plate's width by the 20 px pitch, centred on the 16 px highlight.
/// `FUN_0040E099`'s is 144 x 15 from `y + 0x1F`, with 5 dead rows between items [V].
pub fn row_rect(titles: &[Rect; 3], menu: usize, y: i32) -> Rect {
    let above = (ITEM_PITCH - HIGHLIGHT_H) / 2;
    Rect::new(titles[menu].x, BAR_Y + y + HIGHLIGHT_DY - above, PLATE_COLS * l2_view::chrome::panels::CELL, ITEM_PITCH)
}

/// **The plate `FUN_00409429(x, y + 0x12, 0x0C, h)` draws**, in pixels:
pub fn plate_rect(titles: &[Rect; 3], menu: usize) -> Rect {
    plate_rect_of(titles, menu, MENUS[menu].items.len())
}

/// `FUN_00409429`'s plate for `count` items: `(count * 0x15) / 16 + 2` cells.
pub fn plate_rect_of(titles: &[Rect; 3], menu: usize, count: usize) -> Rect {
    let rows = plate_rows(count);
    Rect::new(
        titles[menu].x,
        BAR_Y + PLATE_DY,
        PLATE_COLS * l2_view::chrome::panels::CELL,
        rows * l2_view::chrome::panels::CELL,
    )
}

