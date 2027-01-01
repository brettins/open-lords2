//! C469.

use super::*;

/// Ablations, run: the `!small_menus` block in `decode`; the `-1` in `value_of`.
#[test]
fn the_sizes_come_back_and_an_old_file_gets_its_modes_start() {
    let old = "[Options]\nMagic=2028\nTipScreens=junk\n";
    assert_eq!(decode(old).small_menus, None);
    assert_eq!(decode(&format!("{old}Experience=Classic\n")).small_menus, Some(false));
    for small_menus in [None, Some(false), Some(true)] {
        let p = Prefs { small_menus, small_panel: true, ..Prefs::default() };
        let back = decode(&encode(&p));
        assert_eq!((back.small_menus, back.small_panel), (small_menus, true));
    }
}
