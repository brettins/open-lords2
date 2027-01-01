//! B388: the happiness page's *"From events"* (county `+0x17`, `L2.eng` 85/9).
use super::super::*;
use super::{Q, T};
use crate::happiness;
use crate::map::CampaignMap;

fn county_at(happiness: i32) -> County {
    let mut c = County::new();
    c.owner = 1;
    c.population = 300;
    c.happiness = happiness;
    (c.d_hap_tax, c.d_hap_ration) = (5, 4);
    c
}

fn season_with(kind: EventKind, happiness: i32) -> County {
    let mut c = county_at(happiness);
    let mut purse = RealmPurse::default();
    assert!(fire(&mut c, 1, &mut purse, kind, Season::Summer, Q, &mut CampaignMap::default()));
    happiness::update(&mut c, true, 1, Q);
    c
}

/// Ablations: the `shown_events +=` in `apply`, or the `- county.shown_events` in `update`.
#[test]
fn an_event_has_its_own_row_and_last_season_is_last_seasons() {
    let rows = [(EventKind::Witch, 10), (EventKind::HolyRelic, 5), (EventKind::NoSongs, -7)];
    for (kind, moved) in rows {
        let c = season_with(kind, 67);
        assert_eq!((c.happiness_last, c.shown_events), (67, moved), "{kind:?}");
        assert_eq!(c.happiness, 67 + 5 + 4 + moved, "{kind:?}");
    }
}

/// Ablation: the `shown_events = 0` in `roll_all`.
#[test]
fn a_season_without_an_event_clears_the_row() {
    let mut counties = vec![county_at(67); 2];
    counties[1].shown_events = 10;
    let mut purses = vec![RealmPurse::default(); 6];
    let year = T.event.first_year;
    roll_all(
        T, &mut counties, 1, &|_| true, &mut purses, year, Season::Summer,
        &mut Pcg32::from_seed(1), Q, true, &mut CampaignMap::default(), &mut Vec::new(),
    );
    happiness::update(&mut counties[1], true, 1, Q);
    assert_eq!((counties[1].happiness_last, counties[1].shown_events), (67, 0));
}

/// Ablation: `roll_all` clearing `shown_events` after `fire` instead of before it.
#[test]
fn a_witch_from_the_deck_reaches_the_page() {
    let year = T.event.first_year + 1;
    let found = (0..2_000).any(|seed| {
        let mut counties = vec![county_at(67); 2];
        let mut purses = vec![RealmPurse::default(); 6];
        roll_all(
            T, &mut counties, 1, &|_| true, &mut purses, year, Season::Summer,
            &mut Pcg32::from_seed(seed), Q, true, &mut CampaignMap::default(), &mut Vec::new(),
        );
        let c = &mut counties[1];
        if c.event_id != EventKind::Witch.id() {
            return false;
        }
        happiness::update(c, true, 1, Q);
        assert_eq!((c.happiness_last, c.shown_events), (67, 10));
        true
    });
    assert!(found, "no seed dealt a witch");
}
