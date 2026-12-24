use super::*;
use l2_kingdom::map::flags;

/// `County_FindDwellingPlots` (`0x00468C41`): England's county `+0x80` and `savedFrame` in the real
/// game's save equal what a new game sweeps from the map. Ablation: `w.tiles.saved_frame[i] = w.tiles.frame[i]` in `find_dwelling_plots`.
#[test]
fn england_s_dwelling_plots_and_their_ground_are_the_real_games() {
    let save = l2_testkit::england!();
    let maps = maps!();
    let (a, b) = england_pair(&save, &maps);
    let (ka, kb) = (a.kingdom(SEED), b.kingdom(SEED));
    for id in 1..=a.county_count {
        let plots = kb.counties[id].dwelling_plots;
        assert_eq!(ka.counties[id].dwelling_plots, plots, "county {id}");
        assert!(plots.iter().all(|&t| t != 0), "county {id}: England has four plots everywhere");
        for t in plots.map(usize::from) {
            assert_eq!(ka.campaign.map.saved_frame[t], kb.campaign.map.saved_frame[t], "county {id} tile {t}");
        }
    }
}

/// `Population_UpdateAll` (`0x00449EF3`) → `County_UpdateDwellings` (`0x004684C6`) in the opening
/// season: England turn one's save has every plot razed, bit `0x10` cleared [V], so every county
/// was under 601 [I]. Ablation: the `update_dwellings` loop in `population_update`.
#[test]
fn a_new_games_opening_season_razes_every_plot_as_england_turn_one_shows() {
    let save = l2_testkit::england!();
    let maps = maps!();
    let (from_save, from_map) = england_pair(&save, &maps);
    let mut k = from_map.kingdom(SEED);
    k.start_new_game();
    let saved = from_save.kingdom(SEED);
    let seen = !0x20u8;
    for id in 1..=k.county_count {
        for t in k.counties[id].dwelling_plots.map(usize::from) {
            let (m, s) = (&k.campaign.map, &saved.campaign.map);
            assert_eq!(s.flags[t] & flags::PLOT, 0, "county {id} tile {t}: the save's own plot");
            assert_eq!(
                (m.terrain[t], m.flags[t], m.bank[t] & seen),
                (s.terrain[t], s.flags[t], s.bank[t] & seen),
                "county {id} tile {t}"
            );
        }
    }
}
