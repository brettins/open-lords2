use super::*;
use l2_kingdom::tables::Tables;

/// `County_UpdateDwellings` (`0x004684C6`) at End Turn: every dwelling plot of every pair's after
/// save, content, plot bit and bank, is ours. Ablation: the `update_dwellings` loop in
/// `population_update`: battle 3->4 county 1 crosses 601 and its dwelling stays unbuilt.
#[test]
fn every_pairs_dwellings_after_end_turn_are_the_original_s() {
    if l2_testkit::fixtures_dir().is_none() {
        l2_testkit::skip!("no fixture directory");
    }
    let seen = !0x20u8;
    let mut plots = 0;
    for pair in PAIRS {
        let (Ok(b), Ok(a)) = (l2_testkit::fixture_save(pair.before), l2_testkit::fixture_save(pair.after)) else {
            l2_testkit::skip!("{} or {} is not in the fixture directory", pair.before, pair.after);
        };
        let mut ours = l2_game::scenario::from_save(&b, Tables::DEFAULT).expect("imports");
        l2_game::turn::end_turn_to_autosave(&mut ours).expect("the turn comes round");
        let theirs = l2_game::scenario::from_save(&a, Tables::DEFAULT).expect("imports");
        let (k, t) = (&ours.kingdom, &theirs.kingdom);
        for id in 1..=k.county_count {
            for p in k.counties[id].dwelling_plots.map(usize::from) {
                let (m, s) = (&k.campaign.map, &t.campaign.map);
                assert_eq!(
                    (m.terrain[p], m.flags[p], m.bank[p] & seen),
                    (s.terrain[p], s.flags[p], s.bank[p] & seen),
                    "{} county {id} ({} people, theirs {}) tile {p}",
                    pair.label,
                    k.counties[id].population,
                    t.counties[id].population
                );
                plots += 1;
            }
        }
    }
    eprintln!("{plots} dwelling plots agree");
}
