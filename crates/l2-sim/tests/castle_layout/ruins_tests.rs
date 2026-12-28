use super::*;
use l2_sim::castle;
use l2_sim::siege::{lay_ruins, read_ruins};

/// A shipped castle that took no damage, through `castles.dat` and back (`Castle_SaveRuins`, `Castle_LoadRuins`).
#[test]
fn an_undamaged_castle_comes_back_as_it_was_built() {
    let s = sheets!();
    for level in 0..=4u8 {
        let built = castle::build(level, s.get(level).unwrap());
        let mut again = built.clone();
        assert!(lay_ruins(&mut again, &read_ruins(&built)).is_empty(), "level {level}");
        let changed: Vec<_> = (0..built.cells.len()).filter(|&i| built.cells[i] != again.cells[i]).map(|i| (i % 80, i / 80, built.cells[i], again.cells[i])).collect();
        assert!(changed.is_empty(), "level {level}: {} {:?}", changed.len(), changed.first());
    }
}
