//! #346, #268: a save keeps the near map view and the zoom; a version-12 save has neither.

use l2_game::{save, Game};
use l2_kingdom::tables::Tables;
use l2_net::canonical::Canonical;

/// Ablation: drop the `view` section from `encode_prefix` and the view comes back empty.
#[test]
fn a_save_keeps_the_near_view_and_the_zoom() {
    let mut game = Game::new(5);
    game.map_near_view = Some((40, 21));
    game.map_zoom_far = true;
    let loaded = save::decode(&save::encode(&game), Tables::DEFAULT).expect("our own bytes");
    assert_eq!(loaded.loaded_view, Some((40, 21)));
    assert!(loaded.loaded_far && loaded.map_zoom_far);
    assert_eq!(loaded.map_near_view, Some((40, 21)));
}

/// The bytes a version-12 build wrote: no `view` section, as `docs/agents.md` *A save format bump*
/// asks the last release's saves to keep loading (#326). Ablation: `MIN_READABLE` at 13, or read
/// the section whatever the version.
#[test]
fn a_version_12_save_loads_with_no_view() {
    let game = Game::new(5);
    let bytes = save::encode(&game);
    let mut view = Canonical::recording();
    view.section("view");
    view.option(None::<&(i32, i32)>, |_, _| {});
    view.bool(false);
    view.end_section();
    let cut = view.finish().bytes.expect("a recording encoder keeps its bytes").len();
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let (prefix, kingdom) = (word(12), word(16));
    let body = &bytes[save::HEADER_LEN..bytes.len() - 8];
    let mut old = bytes[..save::HEADER_LEN].to_vec();
    old[8..12].copy_from_slice(&12u32.to_le_bytes());
    old[12..16].copy_from_slice(&((prefix - cut) as u32).to_le_bytes());
    old.extend_from_slice(&body[..prefix - cut]);
    old.extend_from_slice(&body[prefix..prefix + kingdom]);
    let mut hash = Canonical::hashing();
    hash.raw(&old[save::HEADER_LEN..]);
    old.extend_from_slice(&hash.finish().hash.to_le_bytes());
    let loaded = save::decode(&old, Tables::DEFAULT).expect("12 loads");
    assert_eq!((loaded.loaded_view, loaded.loaded_far, loaded.map_near_view), (None, false, None));
}
