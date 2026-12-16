//! C311: a world whose castle link `decode` would refuse is not written.

use super::isolation::{file, Saves};
use l2_game::{saves, Game};
use l2_kingdom::station::{self, StationError};
use l2_kingdom::unit::{Unit, UnitKind};

/// Its ablation: the `loadable` call in `saves::write`.
#[test]
fn a_garrison_on_the_move_is_not_saved_over_the_last_good_save() {
    let own = Saves::new("unsaveable");
    let mut game = Game::new(5);
    let k = &mut game.kingdom;
    let a = k.campaign.units.spawn(Unit::new(UnitKind::Army, 1, 5, 5)).expect("a free slot");
    station::restore(&mut k.counties, &mut k.campaign.units, &[(a, 1)]).expect("one garrison");
    saves::write("kept", &game).expect("a whole link saves");
    game.kingdom.campaign.units.get_mut(a).expect("the garrison").path = vec![(6, 5)];

    let refused = saves::write("broken", &game);

    assert!(matches!(refused, Err(saves::Error::Unsaveable(StationError::GarrisonOnTheMove { unit })) if unit == a));
    assert_eq!(own.files(), vec![file("kept")]);
}
