//! #346, #268: a save keeps the near map view and the zoom; a version-12 save has neither.

use l2_game::{save, Game};
use l2_kingdom::tables::Tables;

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
    // `view`: an empty option and a bool; the `skirmish` section after it (#457): an empty option;
    // `music` (C381): two bytes; `siege-sweep` (C447): an empty option.
    let old = crate::older_prefix::as_version(&save::encode(&game), 12, 2 + 1 + 2 + 1 + 1);
    let loaded = save::decode(&old, Tables::DEFAULT).expect("12 loads");
    assert_eq!((loaded.loaded_view, loaded.loaded_far, loaded.map_near_view), (None, false, None));
}
