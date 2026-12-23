
#[macro_export]
macro_rules! chain_neighbours {
    ($kingdom:expr) => {{
        let k = &mut $kingdom;
        let n = k.county_count;
        for id in 1..=n {
            let c = &mut k.counties[id];
            c.neighbour_count = 0;
            if id > 1 {
                c.add_neighbour(id as u8 - 1);
            }
            if id < n {
                c.add_neighbour(id as u8 + 1);
            }
        }
    }};
}

#[macro_export]
macro_rules! isolated_counties {
    ($kingdom:expr) => {{
        let k = &mut $kingdom;
        for id in 1..=k.county_count {
            k.counties[id].neighbour_count = 0;
        }
    }};
}

/// Six counties in a chain: `$ai` holds 1, 3, 5, 6 and `$other` holds 2 and 4, so counties 1 and 3 are cut off from
/// the populous block 5-6 and secede at the season's end. Both realms are in play at strength 3.
#[macro_export]
macro_rules! secession_chain {
    ($kingdom:expr, ai: $ai:expr, other: $other:expr) => {{
        let k = &mut $kingdom;
        k.set_county_count(6);
        $crate::chain_neighbours!(*k);
        for id in 1..=6usize {
            let c = &mut k.counties[id];
            c.population = if id >= 5 { 900 } else { 200 };
            c.happiness = 70;
            c.grain = 60_000;
            c.owner = if id == 2 || id == 4 { $other } else { $ai };
        }
        for realm in [$ai, $other] {
            let r = &mut k.realms[realm as usize];
            (r.in_play, r.strength, r.gold) = (true, 3, 5_000);
        }
        k.season_next = 2;
    }};
}
