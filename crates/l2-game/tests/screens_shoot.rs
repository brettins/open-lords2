
#[macro_use]
mod common;

use common::*;

use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::screen::Ctx;
use l2_game::screen::Machine;
use l2_game::screen::ScreenId;
use l2_game::screen::Transition;
use l2_game::screens::county::{self as county};
use l2_game::screens::map::MapScreen;
use l2_view::Canvas;


/// **PNG, not raw RGBA.** `docs/decisions.md` C21's conclusion is *show screens
/// early, to someone who knows the game*, and it cost this project a whole map
/// screen to learn. A `.rgb` dump does not do that — it needs a converter and a
/// remembered width before anyone can glance at it, which is enough friction
/// that nobody glances.
pub(crate) mod png {
    fn crc32(data: &[u8]) -> u32 {
        let mut table = [0u32; 256];
        for (i, e) in table.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *e = c;
        }
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
        }
        c ^ 0xFFFF_FFFF
    }

    fn adler32(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &x in data {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let mut all = kind.to_vec();
        all.extend_from_slice(body);
        out.extend_from_slice(&all);
        out.extend_from_slice(&crc32(&all).to_be_bytes());
    }

    pub fn encode(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
        let mut raw = Vec::with_capacity(h * (1 + w * 3));
        for y in 0..h {
            raw.push(0);
            raw.extend_from_slice(&rgb[y * w * 3..(y + 1) * w * 3]);
        }
        let mut z = vec![0x78, 0x01];
        for (i, block) in raw.chunks(65_535).enumerate() {
            let last = (i + 1) * 65_535 >= raw.len();
            z.push(u8::from(last));
            z.extend_from_slice(&(block.len() as u16).to_le_bytes());
            z.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
            z.extend_from_slice(block);
        }
        z.extend_from_slice(&adler32(&raw).to_be_bytes());

        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&(w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(h as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &z);
        chunk(&mut out, b"IEND", &[]);
        out
    }
}

fn save_png(canvas: &Canvas, assets: &Assets, name: &str) {
    let mut rgba = vec![0u8; 640 * 480 * 4];
    canvas.to_rgba(&assets.palette, &mut rgba);
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    std::fs::create_dir_all("out").unwrap();
    std::fs::write(format!("out/{name}.png"), png::encode(640, 480, &rgb)).unwrap();
}

#[test]
#[ignore]
fn shoot() {
    let (mut game, assets) = world!();
    let mut screen = MapScreen::new();
    for (name, zoomed) in [("near", false), ("far", true)] {
        if zoomed {
            send(&mut screen, &mut game, &assets, l2_game::screens::map::MINIMAP_MODE_BUTTONS[3].click());
        }
        let canvas = draw(&mut screen, &mut game, &assets);
        save_png(&canvas, &assets, &format!("campaign_{name}"));
    }

    let county = (1..=game.kingdom.county_count as u8)
        .find(|&id| game.is_players(id))
        .expect("the player holds a county");
    game.select(county);
    let (tile, _) = game
        .kingdom
        .field_tiles(county as usize)
        .into_iter()
        .find(|&(_, k)| k == l2_kingdom::field::FieldType::Fallow)
        .expect("a fallow field");

    let mut screen = MapScreen::new();
    let (x, y) = on_screen(&mut screen, tile);
    let canvas = draw(&mut screen, &mut game, &assets);
    save_png(&canvas, &assets, "brush_before");

    let opened = send(&mut screen, &mut game, &assets, Event::Click { x, y });
    let target = l2_game::screens::info::Target::Tile(tile);
    assert_eq!(opened, Transition::Push(ScreenId::Info(target)));
    let mut panel = l2_game::screens::info::InfoScreen::new(target);
    let mut canvas = draw(&mut screen, &mut game, &assets);
    {
        let ctx = Ctx { game: &mut game, assets: &assets };
        panel.draw(&ctx, &mut canvas);
    }
    save_png(&canvas, &assets, "brush_open");

    send(&mut panel, &mut game, &assets, Event::Click { x: 328, y: 400 });
    let canvas = draw(&mut screen, &mut game, &assets);
    save_png(&canvas, &assets, "brush_after");

    let mut screen = MapScreen::new();
    let ctx = Ctx { game: &mut game, assets: &assets };
    if let Some(&tile) = MapScreen::town(&ctx, county).first() {
        let (tx, ty) = l2_kingdom::map::coords(tile);
        screen.centre_on_tile(tx as usize, ty as usize);
    }
    let canvas = draw(&mut screen, &mut game, &assets);
    save_png(&canvas, &assets, "county_town");

    {
        let realm = game.kingdom.realms[game.player as usize].clone();
        let basket = l2_kingdom::LevyBasket::seed(&realm, 300);
        let _ = game.raise_army(county, &basket, 10, None);
        let (ax, ay) = {
            let c = &game.kingdom.counties[county as usize];
            (c.anchor_x, c.anchor_y)
        };
        let merchant = game
            .kingdom
            .campaign
            .units
            .iter()
            .find(|(_, u)| u.kind == l2_kingdom::UnitKind::Merchant)
            .map(|(id, _)| id);
        if let Some(u) = merchant.and_then(|id| game.kingdom.campaign.units.get_mut(id)) {
            u.x = ax.saturating_sub(1);
            u.y = ay;
            u.county = county;
        }
        let mut screen = MapScreen::new();
        let canvas = draw(&mut screen, &mut game, &assets);
        save_png(&canvas, &assets, "units_and_flags");
    }

    {
        let c = &mut game.kingdom.counties[county as usize];
        let cattle = l2_kingdom::tables::JOB_CATTLE_FARMING;
        c.labour[l2_kingdom::tables::JOB_IDLE_TOWNSFOLK] = 40;
        c.labour[cattle] = c.labour[cattle].max(120);
        c.labour_useful[cattle] = 40;
        c.labour_wanted[cattle] = -1;
        c.herd = c.herd.max(300);
        c.fields_cattle = c.fields_cattle.max(3);
    }
    let mut m = Machine::new(ScreenId::Campaign);
    let mut c = Ctx { game: &mut game, assets: &assets };
    let mut canvas = Canvas::screen();
    m.draw(&c, &mut canvas);
    let _ = &mut c;
    save_png(&canvas, &assets, "sidebar_blue_outline");

    for panel in county::PANELS {
        let mut m = Machine::new(ScreenId::County(county, panel));
        let mut c = Ctx { game: &mut game, assets: &assets };
        let mut canvas = Canvas::screen();
        m.draw(&c, &mut canvas);
        let _ = &mut c;
        save_png(&canvas, &assets, &format!("panel_{panel:?}").to_lowercase());
    }
}

#[test]
#[ignore]
fn shoot_options() {
    use l2_game::screen::Screen as _;
    use l2_game::screens::options::{OptionsScreen, Page};
    let (mut game, assets) = world!();
    for (name, page, windowed) in [
        ("options_advanced", Page::Advanced, false),
        ("options_display", Page::Display, false),
        ("options_display_windowed", Page::Display, true),
        ("options_help", Page::Help, false),
    ] {
        game.prefs.full_screen = !windowed;
        let mut map = MapScreen::new();
        let mut canvas = draw(&mut map, &mut game, &assets);
        let mut panel = OptionsScreen::new(page);
        let ctx = Ctx { game: &mut game, assets: &assets };
        panel.draw(&ctx, &mut canvas);
        save_png(&canvas, &assets, name);
    }
}

/// Issues #107, #108, #110, #276: the bugs page at the top, scrolled to the end, in a network game, and with a bug pointed at.
#[test]
#[ignore]
fn shoot_quirks_page() {
    use l2_game::screen::Screen as _;
    use l2_game::screens::options::{OptionsScreen, Page, QUIRK_SCROLL};
    let (mut game, assets) = world!();
    for (name, lockstep, down, point) in [
        ("quirks_top", false, 0, false),
        ("quirks_end", false, 11, false),
        ("quirks_online", true, 0, false),
        ("quirks_online_end", true, 11, false),
        ("quirks_pointed", false, 0, true),
    ] {
        game.net.lockstep = lockstep;
        game.kingdom.options.quirks =
            if lockstep { l2_kingdom::Quirks::FAITHFUL.online() } else { l2_kingdom::Quirks::FAITHFUL };
        let mut map = MapScreen::new();
        let mut canvas = draw(&mut map, &mut game, &assets);
        let mut panel = OptionsScreen::new(Page::Quirks);
        let (x, y) = (QUIRK_SCROLL[1].0 + 12, QUIRK_SCROLL[1].1 + 12);
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        for _ in 0..down {
            panel.handle(Event::Click { x, y }, &mut ctx);
            panel.handle(Event::Release { x, y }, &mut ctx);
        }
        if point {
            // #276: the pointer on the fourth line, so the strip explains that bug.
            let r = OptionsScreen::quirk_hit(false, 0, 3);
            panel.handle(Event::Pointer { x: r.x + 40, y: r.y + r.h / 2 }, &mut ctx);
        }
        panel.draw(&ctx, &mut canvas);
        save_png(&canvas, &assets, name);
    }
}

/// Issues #107-#111: the bugs page over the map through `Machine`, at 640 and two wide frames.
#[test]
#[ignore]
fn shoot_quirks_page_wide() {
    use l2_game::screens::options::Page;
    let (mut game, mut assets) = world!();
    for fw in [640usize, 854, 1138] {
        assets.frame_w = fw as i32;
        let mut m = Machine::new(ScreenId::Campaign);
        m.push(ScreenId::Options(Page::Quirks));
        let mut canvas = Canvas::new(fw, 480);
        m.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
        let mut rgba = vec![0u8; fw * 480 * 4];
        m.present(&assets, &canvas, &mut rgba);
        let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        std::fs::create_dir_all("out").unwrap();
        std::fs::write(format!("out/quirks_wide_{fw}.png"), png::encode(fw, 480, &rgb)).unwrap();
    }
}

/// #300: the lobby's room as a joiner and as a host see it.
#[test]
#[ignore]
fn shoot_lobby_room() {
    use l2_game::net::{Link, Phase};
    use l2_game::screen::Screen as _;
    use l2_net::{Player, PlayerSlot, Roster};
    let (mut game, assets) = world!();
    let seat = |i: u8, name: &str, ready| {
        Player { slot: PlayerSlot::new(i), name: name.into(), ready, is_host: i == 0, shield: i + 1, realm: 0 }
    };
    let players = vec![seat(0, "Richard", true), seat(1, "Matilda", false), seat(2, "Edmund", true)];
    for (name, me, code) in [("lobby_host", 0, Some("K7M2QX".to_string())), ("lobby_joiner", 1, None)] {
        let roster = Roster { players: players.clone(), ..Roster::default() };
        let me = Some(PlayerSlot::new(me));
        game.net = Link { phase: Phase::Lobby, hosting: code.is_some(), roster, me, code, ..Link::default() };
        let mut screen = l2_game::screens::lobby::LobbyScreen::new();
        screen.update(&mut Ctx { game: &mut game, assets: &assets });
        let canvas = draw(&mut screen, &mut game, &assets);
        save_png(&canvas, &assets, name);
    }
    let (fw, mut wide) = (1138usize, assets);
    wide.frame_w = fw as i32;
    let mut m = Machine::new(ScreenId::Lobby);
    m.update(&mut Ctx { game: &mut game, assets: &wide });
    let mut canvas = Canvas::new(fw, 480);
    m.draw(&Ctx { game: &mut game, assets: &wide }, &mut canvas);
    let mut rgba = vec![0u8; fw * 480 * 4];
    m.present(&wide, &canvas, &mut rgba);
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    std::fs::write(format!("out/lobby_joiner_wide_{fw}.png"), png::encode(fw, 480, &rgb)).unwrap();
}
