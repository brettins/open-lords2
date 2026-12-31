//! The room (`Phase::Lobby`): the code, where the host is reached, the roster,
//! Start game or I'm ready, Leave (C255). The C252/C254 sentences are kept.

use l2_view::Canvas;

use super::draw::{self, Heading, Look, Pens, BUTTON_H, BUTTON_W, LEFT, LOBBY_WINDOW, WIDTH};
use super::Item;
use crate::input::Rect;
use crate::net::{Link, Phase, PortMap, DEFAULT_PORT};
use crate::screen::Ctx;
use crate::shell::{font, Pen};

pub const CODE_CAPTION: &str = "Tell your friends this code";
const MESSAGE_COLS: usize = 44;
pub const CODE_Y: i32 = 0x6C;
const CODE_CELL: i32 = 32;
const CODE_CELL_H: i32 = 24;
const REACH_Y: i32 = 0xA2;
/// `[D]` C342.
pub const STILL_PLAYED: &str = "The others are still playing. You will all be back here when their game ends.";
/// `[D]` C402: the host's game runs the others', so leaving stops it.
const HOST_STAYS: &str = "If you leave now, their game stops.";
const CODE_HINT: &str = "They choose Join a game and type it.";
const ROSTER_Y: i32 = 0xC4;
const ROW: i32 = 22;
const STATE_X: i32 = LEFT + 0x110;
const BUTTON_Y: i32 = 0x13C;
const CAPTION_Y: i32 = BUTTON_Y + BUTTON_H + 6;

/// `[D]` #123: the host's refusal line goes where the refused player's row would have been;
/// with the roster too long for that, under the buttons, below Start's own caption if it has one.
pub fn turned_y(roster_y: i32, seated: i32, height: i32, blocked: bool) -> i32 {
    let below = roster_y + ROW * seated + 2;
    if below + height <= BUTTON_Y - 2 {
        return below;
    }
    let (_, top, _, rows) = LOBBY_WINDOW;
    (CAPTION_Y + if blocked { height } else { 0 }).min(top + rows * 16 - height)
}

/// `[D]` #123: the refusal line on one row; a name too wide for it is cut and ends "..".
pub fn one_row(pen: &Pen, line: &str) -> String {
    let Some((head, why)) = line.rsplit_once(": ") else { return line.to_string() };
    let mut head = head.to_string();
    while pen.wrap(&format!("{head}: {why}"), WIDTH).len() > 1 && head.pop().is_some() {
        head.push_str("..");
        let fits = pen.wrap(&format!("{head}: {why}"), WIDTH).len() == 1;
        if fits {
            break;
        }
        head.truncate(head.len() - 2);
    }
    format!("{head}: {why}")
}

/// The host's whereabouts, one sentence: the relay's refusal (C254) and the
/// port's state (C252). `None` for a joiner, or before the lobby.
pub fn reach_text(link: &Link) -> Option<String> {
    if link.phase != Phase::Lobby || !link.hosting {
        return None;
    }
    let at: Vec<String> = link.reach.iter().map(|a| a.to_string()).collect();
    let at = at.join(" or ");
    let port = link.reach.first().map_or(DEFAULT_PORT, |a| a.port());
    const FIREWALL: &str = "If Windows asks, allow the game through its firewall.";
    let text = match &link.port {
        PortMap::Off => format!("Others join at {at}. {FIREWALL}"),
        PortMap::Asking => format!(
            "On your network, others join at {at}. Asking your router to open port {port} for the internet..."
        ),
        PortMap::Open { public, via, lifetime } => {
            let span = if *lifetime == 0 { "until you leave".to_string() } else { format!("for {} hours", lifetime / 3600) };
            format!(
                "On your network, others join at {at}. Over the internet, at {public} ({via} opened the port {span}). {FIREWALL}"
            )
        }
        PortMap::Shut(why) => format!(
            "On your network, others join at {at}. Over the internet: {why}. Forward TCP port {port} on your router to this machine by hand, then give your public address. {FIREWALL}"
        ),
    };
    match (&link.code, &link.relay) {
        (None, Some(why)) => Some(format!("{why} {text}")),
        _ => Some(text),
    }
}

/// The lines a test reads: the code first (C254), then [`reach_text`] wrapped;
/// a joiner's failure or connect as it stands.
pub fn message(link: &Link) -> Vec<String> {
    let mut lines = Vec::new();
    match &link.phase {
        Phase::Failed(why) => return crate::net::wrap(why, MESSAGE_COLS),
        Phase::Connecting(to) => return crate::net::wrap(&format!("Connecting to {to}..."), MESSAGE_COLS),
        _ => {}
    }
    if let (Some(code), true, Phase::Lobby) = (&link.code, link.hosting, &link.phase) {
        lines.push(format!("Join code: {code}"));
    }
    if let Some(text) = reach_text(link) {
        lines.extend(crate::net::wrap(&text, MESSAGE_COLS));
    }
    lines
}

pub fn waiting_for(link: &Link) -> Option<String> {
    link.roster.players.iter().find(|p| !p.is_host && !p.ready).map(|p| crate::text::shown_name(&p.name).to_string())
}

/// What keeps Start greyed, as its caption: a player not ready, or C263's unseated one.
pub fn blocker(link: &Link) -> Option<String> {
    if let Some(name) = waiting_for(link) {
        return Some(format!("Waiting for {name}"));
    }
    link.roster.unseated().map(|p| format!("Choose a realm for {}", crate::text::shown_name(&p.name)))
}

/// C263: the saved realm row at (x, y), rows from `top`.
pub fn realm_at(link: &Link, top: i32, x: i32, y: i32) -> Option<u8> {
    let row = (y - top).div_euclid(ROW);
    let hit = x >= LEFT && x < LEFT + WIDTH && y >= top;
    link.roster.saved.get(row as usize).filter(|_| hit).map(|r| r.realm)
}

/// C263: the host's click on a realm hands it to the next player waiting for one, in
/// slot order after its holder; with nobody waiting, to the computer. `[D]` ours.
pub fn next_holder(link: &Link, realm: u8) -> Option<crate::net::Request> {
    let holder = link.roster.holder(realm);
    let after = holder.map_or(0, |h| h.slot.index() + 1);
    let waiting: Vec<_> = link.roster.players.iter().filter(|p| p.realm == 0).collect();
    let next = waiting.iter().find(|p| p.slot.index() >= after).or(waiting.first());
    match (next, holder) {
        (Some(p), _) => Some(crate::net::Request::Assign { slot: p.slot, realm }),
        (None, Some(h)) => Some(crate::net::Request::Assign { slot: h.slot, realm: 0 }),
        (None, None) => None,
    }
}

pub(crate) fn host_name(link: &Link) -> Option<String> {
    link.roster.host().map(|p| crate::text::shown_name(&p.name).to_string())
}

/// C342, C402: this seat's game is over and the others' is not.
pub(super) fn waits(link: &Link) -> bool {
    link.back_to.is_some() || link.others_play
}

pub(super) fn items(link: &Link, host: bool) -> Vec<Item> {
    match &link.phase {
        Phase::Failed(_) => vec![Item::Leave],
        _ if waits(link) => vec![Item::Leave],
        _ if host => vec![Item::Start, Item::Leave],
        _ => {
            let me = link.me.and_then(|s| link.roster.get(s));
            let ready = me.is_some_and(|p| p.ready);
            vec![if ready { Item::NotReady } else { Item::Ready }, Item::Leave]
        }
    }
}

pub(super) fn rects(link: &Link, host: bool) -> Vec<Rect> {
    let leave = Rect::new(LEFT + WIDTH - BUTTON_W, BUTTON_Y, BUTTON_W, BUTTON_H);
    match items(link, host).len() {
        1 => vec![leave],
        _ => vec![Rect::new(LEFT, BUTTON_Y, BUTTON_W, BUTTON_H), leave],
    }
}

/// [D] #300: no `L2.eng` group covers these two lines: whose settings, then the rule
/// bugs fixed and C291's zoom. None for a host, whose room code is drawn there.
pub fn settings_lines(link: &Link) -> Option<[String; 2]> {
    // The roster is the host's once it names this seat.
    if link.hosting || link.me.is_none() {
        return None;
    }
    let (kept, all) = crate::net::fixes(&link.roster).tally();
    let whose = match host_name(link) {
        _ if !link.roster.saved.is_empty() => "The game's settings".to_string(),
        Some(name) => format!("{name}'s settings"),
        None => "The host's settings".to_string(),
    };
    let zoom = if link.roster.far_battles { "zoomed out" } else { "not zoomed out" };
    Some([format!("{whose}:"), format!("{} original bugs fixed, battlefield {zoom}", all - kept)])
}

pub fn heading(link: &Link, host: bool) -> String {
    match host_name(link).or_else(|| link.back_to.as_ref().map(|n| crate::text::shown_name(n).to_string())) {
        _ if host => "Your game".to_string(),
        Some(name) => format!("{name}'s game"),
        None => "Joining".to_string(),
    }
}

pub(super) fn roster_top(ctx: &Ctx, pens: &Pens, host: bool) -> i32 {
    let link = &ctx.game.net;
    if matches!(link.phase, Phase::Failed(_)) || (link.code.is_some() && host) {
        return ROSTER_Y;
    }
    let Some(text) = reach_text(link) else { return ROSTER_Y };
    ROSTER_Y.max(CODE_Y + pens.body.wrapped_height(&text, WIDTH) + 8)
}

pub(super) fn draw(ctx: &Ctx, canvas: &mut Canvas, pens: &Pens, host: bool, selected: usize) {
    let link = &ctx.game.net;
    draw::backdrop(ctx, canvas, pens, Heading::Text(&heading(link, host)));
    let roster_y = roster_top(ctx, pens, host);
    if let Phase::Failed(why) = &link.phase {
        pens.body.body_wrapped(canvas, LEFT, ROSTER_Y, WIDTH, why, font::TEXT);
    } else if waits(link) {
        let why = if link.others_play { format!("{STILL_PLAYED} {HOST_STAYS}") } else { STILL_PLAYED.into() };
        pens.body.body_wrapped(canvas, LEFT, ROSTER_Y, WIDTH, &why, font::TEXT);
    } else {
        match (&link.code, host) {
            (Some(code), true) => {
                pens.body.body_centred(canvas, LEFT, CODE_Y, WIDTH, CODE_CAPTION, font::TEXT);
                let x0 = LEFT + (WIDTH - CODE_CELL * code.len() as i32) / 2;
                for (i, c) in code.chars().enumerate() {
                    let cell = Rect::new(x0 + i as i32 * CODE_CELL, CODE_Y + 0x10, CODE_CELL - 4, CODE_CELL_H);
                    crate::shell::button_recess(canvas, cell.x, cell.y, cell.w, cell.h);
                    draw::symbol(canvas, pens, cell, c, font::TEXT);
                }
                pens.body.body_centred(canvas, LEFT, REACH_Y, WIDTH, CODE_HINT, font::TEXT);
            }
            _ => {
                if let Some(text) = reach_text(link) {
                    pens.body.body_wrapped(canvas, LEFT, CODE_Y, WIDTH, &text, font::TEXT);
                }
            }
        }
        for (i, line) in settings_lines(link).iter().flatten().enumerate() {
            pens.body.body_centred(canvas, LEFT, CODE_Y + 10 + 16 * i as i32, WIDTH, line, font::TEXT);
        }
        if link.roster.saved.is_empty() {
            draw_roster(canvas, pens, link, roster_y);
        } else {
            draw_saved(canvas, pens, link, roster_y);
        }
    }
    if let (true, Some(line)) = (host, &link.turned_away) {
        let high = ctx.assets.shell.body.as_ref().map_or(16, |f| f.line);
        let seated = link.roster.players.len().max(link.roster.saved.len()) as i32;
        let y = turned_y(roster_y, seated, high, blocker(link).is_some());
        pens.body.body_centred(canvas, LEFT, y, WIDTH, &one_row(&pens.body, line), font::TEXT);
    }
    let shown = items(link, host);
    for (i, (item, r)) in shown.iter().zip(rects(link, host)).enumerate() {
        let enabled = *item != Item::Start || blocker(link).is_none();
        let look = match (enabled, i == selected) {
            (false, _) => Look::Disabled,
            // `[D]` a page's only button needs no mark of which one Enter presses.
            (true, true) if shown.len() > 1 => Look::Selected,
            _ => Look::Plain,
        };
        draw::button(canvas, &pens.body, r, item.label(), look);
        if *item == Item::Start {
            if let Some(caption) = blocker(link) {
                pens.body.body_centred(canvas, r.x, CAPTION_Y, r.w, &caption, font::TEXT);
            }
        }
    }
}

/// C263: the saved game's realms, each with the player the host seated on it.
fn draw_saved(canvas: &mut Canvas, pens: &Pens, link: &Link, top: i32) {
    for (i, r) in link.roster.saved.iter().enumerate() {
        let y = top + ROW * i as i32;
        let holder = link.roster.holder(r.realm);
        let mine = holder.is_some_and(|p| Some(p.slot) == link.me);
        let ink = if mine { font::HIGHLIGHT } else { font::TEXT };
        draw::plaque(canvas, &pens.body, r.shield, LEFT, y + 1);
        pens.body.body(canvas, LEFT + 22, y + 2, &r.name, ink);
        match holder {
            Some(p) => {
                let name = crate::text::shown_name(&p.name);
                let who = if mine { format!("{name} (you)") } else { name.to_string() };
                if p.ready || p.is_host {
                    draw::tick(canvas, STATE_X - 20, y + 1);
                }
                pens.body.body(canvas, STATE_X, y + 2, &who, ink);
            }
            None => {
                pens.body.body(canvas, STATE_X, y + 2, "computer", ink);
            }
        }
    }
}

fn draw_roster(canvas: &mut Canvas, pens: &Pens, link: &Link, top: i32) {
    for (i, p) in link.roster.players.iter().enumerate() {
        let y = top + ROW * i as i32;
        let mine = Some(p.slot) == link.me;
        let ink = if mine { font::HIGHLIGHT } else { font::TEXT };
        draw::plaque(canvas, &pens.body, p.shield, LEFT, y + 1);
        let shown = crate::text::shown_name(&p.name);
        let name = if mine { format!("{shown} (you)") } else { shown.to_string() };
        pens.body.body(canvas, LEFT + 22, y + 2, &name, ink);
        if p.is_host {
            pens.body.body(canvas, STATE_X, y + 2, "host", ink);
        } else if p.ready {
            draw::tick(canvas, STATE_X, y + 1);
            pens.body.body(canvas, STATE_X + 20, y + 2, "ready", ink);
        } else {
            pens.body.body(canvas, STATE_X, y + 2, "not ready yet", ink);
        }
    }
}
