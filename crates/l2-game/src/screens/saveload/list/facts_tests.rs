//! C410: what a row and the side say. Each test names the line it fails without.

use super::*;
use crate::battlefield::LiveBattle;
use crate::game::Assets;
use crate::net::InstallId;
use crate::Game;

fn known(game: &mut Game) -> Known {
    let assets = Assets::placeholder();
    Known::of(&Ctx { game, assets: &assets }, &assets.palette)
}

/// Realms 1, 2 and 3 were played by people, 4 by the computer, a county each; 3 has left.
fn network() -> Game {
    let mut game = Game::new(1);
    game.kingdom.county_count = 4;
    for r in 1..=4u8 {
        game.kingdom.realms[r as usize].is_human = r < 3;
        game.kingdom.realms[r as usize].in_play = true;
        game.kingdom.counties[r as usize].owner = r;
    }
    game.owners = (1..=3).map(|r| (r, InstallId([r; 16]))).collect();
    game
}

/// Ablation: `saves::read_as_saved` in `Facts::read` made `read_path_with`, and realm 2 is the computer's;
/// `plays` in `people` made `true`, and realm 3 is a person.
#[test]
fn a_network_save_tells_people_from_the_computer() {
    let dir = std::env::temp_dir().join(format!("l2-savefacts-{}", std::process::id()));
    let _scope = crate::saves::scoped_dir(&dir);
    let path = crate::saves::write("net", &network()).expect("write");
    let (assets, mut game) = (Assets::placeholder(), Game::new(1));
    let Facts::Known(k) = Facts::read(&path, &Ctx { game: &mut game, assets: &assets }, &assets.palette) else { panic!("read") };
    let people: Vec<u8> = k.lords.iter().filter(|l| l.person).map(|l| l.realm).collect();
    assert_eq!((people, k.people), (vec![1, 2], 2));
    assert!(k.row_text().starts_with("2 players, "), "{}", k.row_text());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ablation: `sides.sort_by_key` in `fight`; the `lord` test there, and the people are `REALM 0`.
#[test]
fn a_battle_save_names_the_field_and_both_sides() {
    let mut game = network();
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let army = |owner| l2_sim::runner::Army { troops: &[(l2_sim::Troop::Swordsmen, 4u16)], owner, human: true };
    let runner = l2_sim::runner::BattleRunner::deploy_armies(field, 7, army(1), army(2));
    game.battle = Some(Box::new(LiveBattle::new(runner, 0, 0, 2, None, 1, 1)));
    let k = known(&mut game);
    let f = k.fight.as_ref().expect("a fight");
    let county = f.county.clone().expect("not a skirmish");
    assert_eq!(k.row_text(), format!("2 players, battle in {county}"));
    assert!(f.sides.iter().all(|s| s.name == "The people" && s.person.is_none()), "no army on either side");
    assert_eq!(k.lines()[..2], ["Players: You, REALM 2".to_string(), "Computer: REALM 3, REALM 4".to_string()]);

    let battle = game.battle.as_mut().unwrap();
    battle.skirmish = true;
    game.battle_master.last.realms = (1, 2);
    let k = known(&mut game);
    assert_eq!((k.row_text().as_str(), k.lines().len()), ("Skirmish", 0));
    let own: Vec<bool> = k.fight.unwrap().sides.iter().map(|s| s.name == YOU).collect();
    assert_eq!(own, [true, false]);
}

/// Ablation: `people.len() > 1` in `people`; `x.in_play` there; `people.contains` in `Known::of`.
#[test]
fn a_network_save_carried_on_alone_is_a_plain_one() {
    let mut game = network();
    assert_eq!(known(&mut game).people, 2);
    game.kingdom.counties[2].owner = 0;
    let landless = known(&mut game);
    assert_eq!((landless.people, landless.lords[1].counties, landless.lords[1].person), (2, 0, true), "an army alone still plays");
    game.kingdom.realms[2].in_play = false;
    let k = known(&mut game);
    assert_eq!((k.people, k.lords.iter().filter(|l| l.person).count()), (0, 0));
}
