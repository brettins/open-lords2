use l2_sim::castle::{self, CastleSheets};
use l2_sim::runner::{Army, BattleRunner};
use l2_sim::terrain::{flag, DIM};
use l2_sim::Troop;
use l2_view::{scene, Canvas};

/// `FUN_004BD07F` `0x004BD07F`: a cell with flag `0x04` is drawn after the figures, at all five castles.
/// Ablation, run: drop `draw_arches` from `scene::draw`, or `OVER_FIGURES` from `code::TEN` in `castle::builder`.
#[test]
fn a_gates_arch_covers_whoever_is_under_it() {
    let dir = l2_testkit::install!();
    let read = |n: &str| std::fs::read(l2_testkit::find(&dir, n).unwrap_or(dir.join(n))).map_err(|e| format!("{n}: {e}"));
    let assets = scene::BattleAssets::load(read, l2_view::figures::Colour::Red, l2_view::figures::Colour::Blue).unwrap();
    let sheets = CastleSheets::parse(&read("stnfield.pl8").unwrap()).unwrap();
    for level in 0..5u8 {
        let ground = scene::Ground::for_battle(Some(l2_sim::siege::stone_level(level)));
        let art = assets.ground(ground);
        let field = castle::build(level, sheets.get(level).unwrap());
        let over = field.cells.iter().filter(|c| c.flags & flag::OVER_FIGURES != 0).count();
        assert_eq!(over, [4, 8, 28, 16, 28][level as usize], "castle {level}: cells that cover figures");
        // The southernmost arch is the front gate's.
        let arch = field.cells.iter().rposition(|c| c.flags & flag::OVER_FIGURES != 0).unwrap();
        let (ax, ay) = (arch % DIM - 2, arch / DIM);
        for troop in [Troop::Catapults, Troop::BatteringRams, Troop::SiegeTowers, Troop::Knights, Troop::Swordsmen] {
            let mut r = BattleRunner::deploy_armies(
                field.clone(),
                0x5EED,
                Army { troops: &[(troop, 1)], owner: 2, human: false },
                Army { troops: &[(Troop::Swordsmen, 1)], owner: 1, human: true },
            );
            let man = r.fighters.iter().position(|f| f.troop == troop).unwrap();
            for f in &mut r.fighters {
                (f.x, f.y) = (0, 0);
            }
            (r.fighters[man].x, r.fighters[man].y) = (ax as u8, ay as u8);
            let cam = scene::Camera::centred_on(ax, ay);
            let mut bare = Canvas::screen();
            scene::draw_terrain(&mut bare, &r.field, &art.tiles, art.tiles2.as_ref(), cam);
            let mut full = Canvas::screen();
            scene::draw(&mut full, &r, &assets, ground, cam, None);
            let changed = bare.diff_pixels(&full);
            let over = |&&(x, y): &&(i32, i32)| {
                let (cx, cy) = (x / scene::TILE + cam.x as i32, (y - scene::ORIGIN_Y) / scene::TILE + cam.y as i32);
                r.field.at(cx as usize, cy as usize).flags & flag::OVER_FIGURES != 0
            };
            assert_eq!(changed.iter().filter(over).count(), 0, "castle {level}: {troop:?} on the arch");
            let mut men = bare.clone();
            scene::draw_figures(&mut men, &r, &assets, cam);
            assert!(bare.diff_pixels(&men).iter().filter(over).count() > 0, "castle {level}: {troop:?} never reached the arch");
        }
    }
}
