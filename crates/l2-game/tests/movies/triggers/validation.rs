use super::*;
use l2_game::movie;


#[test]
fn every_trigger_names_a_film_the_install_ships() {
    let (_p, a) = install!();
    let mut played: Vec<&str> = vec!["intro.smk", "imptitle.smk", "credits.smk", "lom.smk"];
    played.extend(movie::CASTLE_FILMS);
    played.extend(movie::CAPTURE_FILMS);
    played.extend(movie::ENDING_FILMS.iter().flatten());
    played.push(movie::VICTORY_FILM);
    played.extend(movie::BATTLE_FILMS.iter().flatten());
    played.extend(movie::BATTLE_FILMS_SKIRMISH.iter().flatten());
    for name in &played {
        assert!(a.films.path(name).is_some(), "{name} is asked for and not shipped");
    }
    let unplayed: Vec<&str> = a.films.names().filter(|n| !played.contains(n)).collect();
    assert_eq!(
        unplayed,
        vec!["axemen.smk"],
    );
}


