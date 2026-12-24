use super::*;

const PLOTS: [u16; DWELLING_PLOTS] = [100, 200, 300, 400];

fn plotted() -> CampaignMap {
    let mut m = CampaignMap::empty();
    m.frame = vec![0x13; MAP_TILES];
    m.saved_frame = vec![0; MAP_TILES];
    for (n, &t) in PLOTS.iter().enumerate() {
        let t = t as usize;
        m.flags[t] = flags::PLOT;
        m.county[t] = 1;
        m.saved_frame[t] = 6 + n as u8;
        m.frame[t] = 6 + n as u8;
    }
    m
}

/// Ablation: `(0x579, 2)` → `(0x578, 2)` and 1400 people want three.
#[test]
fn the_dwelling_count_follows_population_update_alls_five_bands() {
    for (pop, n) in [(0, 0), (600, 0), (601, 1), (1000, 1), (1001, 2), (1400, 2), (1401, 3), (1600, 3), (1601, 4), (9999, 4)] {
        assert_eq!(dwellings_wanted(pop), n, "{pop} people");
    }
}

/// Ablation: drop `self.flags[t] &= !flags::PLOT` and the razed plots keep their bit.
#[test]
fn the_first_wanted_plots_are_built_and_the_rest_razed_back_to_their_ground() {
    let mut m = plotted();
    m.flags[400] |= flags::BOUNDARY;
    m.bank[100] = 0x20;
    m.update_dwellings(&PLOTS, 2);
    for t in [100, 200] {
        assert_eq!(m.terrain[t], terrain::DWELLING, "tile {t}");
        assert_eq!(m.flags[t] & flags::PLOT, flags::PLOT, "tile {t}");
        assert_eq!(m.frame[t], 0x3B, "tile {t}");
    }
    assert_eq!(m.bank[100], 0xAC, "advfarm-lastturn.sav county 2 plot 0: 0x20 kept, Town and the overlay bit");
    assert_eq!(m.bank[200], 0x8C);
    for (t, ground, bank) in [(300, 8, 0x00), (400, 9, 0x08)] {
        assert_eq!(m.terrain[t], 0, "tile {t}");
        assert_eq!(m.flags[t] & flags::PLOT, 0, "tile {t}");
        assert_eq!(m.frame[t], ground, "tile {t}: savedFrame");
        assert_eq!(m.bank[t], bank, "tile {t}: Roads only on a boundary plot");
    }
    m.update_dwellings(&PLOTS, 0);
    assert_eq!((m.terrain[100], m.frame[100], m.bank[100]), (0, 6, 0x20), "a fall in population razes it");
}

/// Ablation: `terrain::DWELLING_BURNT => 0x12` → `=> terrain::DWELLING` and a burnt dwelling is whole next season.
#[test]
fn a_burnt_dwelling_is_rebuilt_over_three_seasons() {
    let mut m = plotted();
    m.update_dwellings(&PLOTS, 1);
    m.terrain[100] = terrain::DWELLING_BURNT;
    let mut seen = Vec::new();
    for _ in 0..4 {
        m.update_dwellings(&PLOTS, 1);
        seen.push((m.terrain[100], m.frame[100]));
    }
    assert_eq!(seen, [(0x12, 0x3C), (0x11, 0x3C), (0x10, 0x3B), (0x10, 0x3B)]);
}

/// Ablation: `if t == 0 { continue }` at the head of the `update_dwellings` loop and tile 0 is never built.
#[test]
fn a_three_plot_county_builds_its_fourth_dwelling_on_tile_zero() {
    let mut m = plotted();
    m.flags[400] = 0;
    let plots = m.find_dwelling_plots(1);
    assert_eq!(plots, [100, 200, 300, 0]);
    m.update_dwellings(&plots, 4);
    assert_eq!((m.terrain[0], m.flags[0] & flags::PLOT, m.frame[0]), (terrain::DWELLING, flags::PLOT, 0x3B));
    m.update_dwellings(&plots, 3);
    assert_eq!((m.terrain[0], m.flags[0], m.frame[0]), (0, 0, 0), "razed to tile 0's savedFrame, 0");
}

/// Ablation: drop the `saved_frame.get(t)` guard and a map without the plane panics.
#[test]
fn a_map_without_frame_planes_still_raises_and_razes() {
    let mut m = plotted();
    m.frame.clear();
    m.saved_frame.clear();
    m.update_dwellings(&PLOTS, 1);
    assert_eq!((m.terrain[100], m.terrain[200]), (terrain::DWELLING, 0));
}
