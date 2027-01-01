//! **The castle the player built, read out of `stnfield.pl8`** —
//! `Battlefield_BuildCastle` (`0x0047C4BA`) and `Battlefield_ReadStructureLayer`.


use l2_sim::castle::CastleSheets;

fn layouts(dir: Option<std::path::PathBuf>) -> Option<CastleSheets> {
    file(dir, CastleSheets::FILE)
}

fn file(dir: Option<std::path::PathBuf>, name: &str) -> Option<CastleSheets> {
    let path = l2_testkit::find(&dir?, name)?;
    CastleSheets::parse(&std::fs::read(path).ok()?)
}

macro_rules! sheets {
    () => {
        match layouts(l2_testkit::install_dir()) {
            Some(s) => s,
            None => l2_testkit::skip!(
                "no {} reachable ({} unset or the install is partial)",
                CastleSheets::FILE,
                l2_testkit::INSTALL_VAR
            ),
        }
    };
}

mod objective_tests;
mod layout_tests;
mod ram_home_tests;
mod siege_tests;
mod flag_tests;
mod raised_bridge_tests;
mod skirmish_tests;
mod ruins_tests;


mod garrison_tests;
