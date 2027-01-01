use super::*;
use crate::game::{map_import, Assets, Game};
use crate::screen::Screen;
use l2_formats::{l2map::BINARY_LEN, maps::PLANE_LEN};
use serde_json::json;

fn listing(start: usize, n: usize, next: Option<usize>) -> Vec<u8> {
    let maps: Vec<_> = (start..start + n)
        .map(|i| {
            json!({
                "title":format!("Map {i}"), "slug":format!("map-{i}"), "players":4, "counties":5,
                "downloads":7, "description":"A kingdom on an island.", "author":{"name":"Test"},
                "download":"https://example.invalid/ignore", "preview":"file:///ignore"
            })
        })
        .collect();
    serde_json::to_vec(&json!({"maps":maps, "nextOffset":next})).unwrap()
}

fn file() -> Vec<u8> {
    let mut b = vec![0; BINARY_LEN];
    b[5 * PLANE_LEN] = 1;
    b.extend_from_slice(b"Island\0Outside\0North\0");
    b.extend([0; 15]);
    b
}

fn thumbnail() -> Vec<u8> {
    let mut bytes = vec![];
    {
        let mut encoder = png::Encoder::new(&mut bytes, 132, 124);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&vec![128; 132 * 124 * 3]).unwrap();
    }
    bytes
}

// Answer a queued job exactly as the network thread would, without opening a socket.
fn answer(screen: &mut SetupScreen, path: &str, body: Option<Vec<u8>>, ctx: &mut Ctx) {
    let worker = &mut screen.import.browser.worker;
    let request = worker.next.take().expect("a queued request");
    let reply = request.fetch_with(|suffix, _| {
        assert_eq!(suffix, path);
        body
    });
    let (tx, rx) = mpsc::channel();
    tx.send(reply).unwrap();
    worker.running = Some(rx);
    worker.discard = false;
    screen.poll_import(ctx);
}

fn click(r: Rect) -> Event {
    Event::Click { x: r.x + 5, y: r.y + 5 }
}

fn open(ctx: &mut Ctx) -> SetupScreen {
    let mut screen = SetupScreen::new(SetupPage::Custom);
    screen.handle(click(super::super::import::PLATE), ctx);
    assert_eq!(screen.import.browser.view, View::Choose);
    assert!(screen.import.browser.worker.next.is_none());
    screen.handle(click(ONLINE), ctx);
    assert_eq!(screen.import.browser.view, View::Loading);
    screen
}

#[test]
fn community_browse_preview_download_install_and_select() {
    let mut assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut s = open(&mut ctx);
    answer(&mut s, "?offset=0", Some(listing(0, 2, None)), &mut ctx);
    s.handle(Event::KeyDown(Key::Down), &mut ctx);
    answer(&mut s, "/map-1/preview", Some(thumbnail()), &mut ctx);
    assert_eq!(s.import.browser.preview.as_ref().unwrap().len(), 132 * 124);
    assert!(!ctx.game.map_import.pending());
    let mut canvas = Canvas::screen();
    s.draw(&ctx, &mut canvas);
    assert_eq!(canvas.pixels[LIST.y as usize * 640 + 55], font::DISABLED);
    assert_eq!(canvas.pixels[(LIST.y + ROW_H) as usize * 640 + 55], font::TEXT);
    s.handle(click(GET), &mut ctx);
    answer(&mut s, "/map-1/download", Some(file()), &mut ctx);
    assert!(ctx.game.map_import.pending());
    let (slug, bytes) = game.map_import.downloaded.take().unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("open-lords-community-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("lord-editor-map-1.l2map");
    let report = map_import::install_download(&mut assets, Some(&dir), slug.clone(), bytes.clone());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(report.imported.len(), 1);
    let slot = report.first_slot.unwrap();
    let duplicate = map_import::install_download(&mut assets, Some(&dir), slug, bytes);
    assert_eq!(duplicate.first_slot, Some(slot));
    assert_eq!(duplicate.refused[0].1, map_import::Reason::Duplicate);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    // Both names already belong to other files. A collision must not overwrite either.
    let other =
        dir.join(format!("lord-editor-map-1 {:08x}.l2map", crate::game::custom_maps::id_of(&file()) as u32));
    std::fs::write(&other, b"keep me").unwrap();
    assert!(crate::game::custom_maps::store(&dir, "lord-editor-map-1", &file()).is_none());
    assert_eq!(std::fs::read(&other).unwrap(), b"keep me");
    std::fs::remove_file(other).unwrap();
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
    game.map_import.report = Some(report);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    s.poll_import(&mut ctx);
    assert_eq!(s.map, slot);
    assert_eq!(s.import.browser.view, View::Closed);
    assert!(s.import.report.is_some());
}

#[test]
fn community_pages_retry_and_cancel() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut s = open(&mut ctx);
    answer(&mut s, "?offset=0", None, &mut ctx);
    assert_eq!(s.import.browser.view, View::Offline);
    s.handle(click(GET), &mut ctx);
    answer(&mut s, "?offset=0", Some(listing(0, 50, Some(50))), &mut ctx);
    for _ in 0..5 {
        s.handle(click(NEXT), &mut ctx);
    }
    answer(&mut s, "?offset=50", Some(listing(50, 1, None)), &mut ctx);
    answer(&mut s, "/map-50/preview", Some(vec![1]), &mut ctx);
    assert!(s.import.browser.preview_failed);
    s.handle(click(PREV), &mut ctx);
    answer(&mut s, "?offset=0", Some(listing(0, 50, Some(50))), &mut ctx);
    assert_eq!(s.import.browser.selected, 40);
    s.handle(Event::KeyDown(Key::Enter), &mut ctx);
    answer(&mut s, "/map-40/download", Some(vec![0; 12]), &mut ctx);
    assert_eq!(s.import.browser.view, View::Failed);
    assert!(!ctx.game.map_import.pending());
    s.handle(click(GET), &mut ctx);
    let (tx, rx) = mpsc::channel();
    let worker = &mut s.import.browser.worker;
    worker.next = None;
    worker.running = Some(rx);
    assert_eq!(s.handle(Event::KeyDown(Key::Escape), &mut ctx), Transition::Stay);
    tx.send(Some(Reply::Downloaded("stale".into(), file()))).unwrap();
    s.poll_import(&mut ctx);
    assert!(!ctx.game.map_import.pending());
    assert!(!s.import.browser.active());
}

#[test]
fn community_bad_paths_pages_and_bodies() {
    for slug in ["", "-abc", "../x", "a?b", "A", "con:test", "https://example.com"] {
        assert!(Request::Download(slug.into(), None).fetch_with(|_, _| panic!("unexpected fetch")).is_none());
    }
    for body in [listing(0, 51, None), listing(0, 50, Some(0)), vec![0; 80]] {
        assert!(Request::List(0).fetch_with(|_, _| Some(body)).is_none());
    }
    let download = |data| Request::Download("map".into(), None).fetch_with(|_, _| Some(data));
    let mut bad = file();
    bad[5 * PLANE_LEN] = 255;
    assert!(download(bad).is_none());
    assert!(download(vec![0; 300_000]).is_none());
    assert!(download(vec![0; BINARY_LEN]).is_none());
    let mut broken = file();
    broken.pop();
    assert!(download(broken).is_none());
    assert!(Request::Download("map".into(), Some(20)).fetch_with(|_, _| Some(file())).is_none());
}

#[test]
fn community_empty_list_and_keyboard_choice() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut s = SetupScreen::new(SetupPage::Custom);
    s.handle(click(super::super::import::PLATE), &mut ctx);
    s.handle(Event::KeyDown(Key::Down), &mut ctx);
    s.handle(Event::KeyDown(Key::Enter), &mut ctx);
    answer(&mut s, "?offset=0", Some(listing(0, 0, None)), &mut ctx);
    assert!(s.import.browser.worker.next.is_none());
    s.handle(click(GET), &mut ctx);
    assert!(matches!(s.import.browser.worker.next, Some(Request::List(0))));
    s.handle(click(BACK), &mut ctx);
    assert!(s.import.browser.worker.next.is_none());
    assert!(!s.import.browser.active());
}

#[test]
#[ignore = "manual HTTPS check of the public catalogue and one preview; never downloads a map"]
fn community_live_catalogue() {
    let Some(Reply::Listed(list)) = Request::List(0).fetch() else { panic!("catalogue unavailable") };
    if let Some(first) = list.maps.first() {
        let palette = Assets::placeholder().palette;
        assert!(matches!(
            Request::Preview(first.slug.clone(), Box::new(palette)).fetch(),
            Some(Reply::Preview(_))
        ));
    }
}
