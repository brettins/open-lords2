use l2_formats::save::{COUNTY_BASE, COUNTY_STRIDE};
use l2_scenario::Scenario;
use l2_testkit::{saves, SaveFile};

/// The importer no longer carries `+0x1FF`, `+0x200` and `+0x201` across: it
/// reads the twenty tiles in `g_countyFieldTiles`, applies
/// `County_RecountFields`' terrain ladder to the tile planes, and lets the
/// kingdom hold what that makes. `CountyState` still carries what the file
/// said, so the two are independent readings of the same thing and this diffs
/// them.
///
/// It runs over **every** save the machine can offer
/// named fixture, because `docs/decisions.md` C26 is what happens when a rule
/// is checked against one value of its input — and the battle saves are a
/// different map with four counties, which is exactly the second value.
#[test]
fn the_field_counts_are_derived_and_they_match_every_save_that_stores_them() {
    let saves = saves!();
    let mut counties_checked = 0;
    for SaveFile { name, save, .. } in &saves {
        let Ok(scenario) = Scenario::from_save(save) else { continue };
        let kingdom = scenario.kingdom(1);
        for id in scenario.county_ids() {
            let Some(stored) = &scenario.counties[id] else { continue };
            let ours = &kingdom.counties[id];
            counties_checked += 1;
            assert_eq!(
                (ours.fields_fallow, ours.fields_cattle, ours.fields_grain),
                (stored.fields_fallow, stored.fields_cattle, stored.fields_grain),
                "{name} county {id}: recounting its {} field tiles disagrees with the file",
                ours.field_slots_used()
            );
        }
    }
    assert!(counties_checked > 14, "only {counties_checked} counties reached");
}


fn pct(v: i32, p: i32) -> i32 {
    v * p / 100
}

/// **`g_castleTaxBase`, written out.** The multiplier for
/// castle types 0 … 5, immediates in `Tax_CollectAll`'s instruction stream
/// (`docs/kingdom.md` §10). Spelled here so that the assertion below does not
/// compute its expected value from the table it is checking — the trap
/// `docs/agents.md` records as *ablating a constant while computing your probe
/// from that same constant*.
const CASTLE_TAX_BASE: [i32; 6] = [320, 480, 560, 640, 720, 800];

/// **`+0x0F` is `5 - taxRate` in every owned county of every turn-boundary save**, which is
/// `Tax_RecomputePreview` (`0x0044B80B`)'s second statement and is what says
/// the offset is the right one. It is a different field from `+0x0E`, which
/// carries the realm's empire term as well. A mid-turn save is skipped: the AI and neutral
/// rate writers (`0x0049D638`, `0x0049F627`) store `+0xB9` without calling it, and the
/// preview is refreshed for every county only at the season's end (`0x00448545`) [V] issue 7.
#[test]
fn the_local_tax_happiness_byte_is_five_minus_the_rate_in_every_save() {
    let mut checked = 0usize;
    for f in l2_testkit::saves!() {
        if !f.at_turn_boundary() {
            continue;
        }
        let s = &f.save;
        for id in 1..17usize {
            let base = COUNTY_BASE + (id * COUNTY_STRIDE) as u32;
            let Ok(owner) = s.u8_at(base + 0x05) else { continue };
            if owner == 0 {
                continue;
            }
            let rate = s.u8_at(base + 0xB9).unwrap() as i32;
            let local = s.i8_at(base + 0x0F).unwrap() as i32;
            assert_eq!(
                local,
                5 - rate,
                "{}: county {id} stores +0x0F = {local} at rate {rate}",
                f.label()
            );
            checked += 1;
        }
    }
    assert!(checked >= 5, "only {checked} counties were reached");
}

/// `+0xC0` is `Pct(Pct(population, castleBase), taxRate)` — the third statement
/// of `Tax_RecomputePreview` — and the saves on this machine carry rates 2, 3,
/// 6 and 8, so the arithmetic can be checked against a number the original
/// wrote. `docs/plan.md` §2.5 says every county in
/// every fixture sits at rate 0; that is true of the England fixture and false
/// of the turn pair and the six siege saves.
#[test]
fn the_tax_preview_byte_is_the_arithmetic_we_implement() {
    let mut agreed = 0usize;
    for f in l2_testkit::saves!() {
        if !f.at_turn_boundary() {
            continue;
        }
        let s = &f.save;
        for id in 1..17usize {
            let base = COUNTY_BASE + (id * COUNTY_STRIDE) as u32;
            let Ok(owner) = s.u8_at(base + 0x05) else { continue };
            if owner == 0 {
                continue;
            }
            let rate = s.u8_at(base + 0xB9).unwrap() as i32;
            if rate == 0 {
                continue;
            }
            let pop = s.i32_at(base + 0x24).unwrap();
            let castle = s.u8_at(base + 0x1C0).unwrap() as usize;
            let shown = s.i32_at(base + 0xC0).unwrap();
            let base_mult = CASTLE_TAX_BASE[castle.min(5)];
            assert_eq!(
                pct(pct(pop, base_mult), rate),
                shown,
                "{}: county {id}, {pop} people at rate {rate} behind castle {castle}",
                f.label()
            );
            agreed += 1;
        }
    }
    if agreed == 0 {
        l2_testkit::skip!(
            "no reachable save carries a county at a non-zero tax rate, so there is \
             nothing to check the preview against"
        );
    }
}


/// **`+0x18` is `+0x1C / g_turnCount` in every county of every save** —
/// `Happiness_UpdateAll` (`0x0044BAEA`) banks the season's happiness into the sum
/// and divides by the turn count, into a signed byte.
#[test]
fn the_happiness_average_is_the_running_sum_over_the_turn_count_in_every_save() {
    let (mut checked, mut differs) = (0usize, 0usize);
    for f in l2_testkit::saves!() {
        let s = &f.save;
        let turns = s.globals().unwrap().turn_count;
        assert!(turns > 0, "{}: turn count {turns}", f.label());
        for id in 1..17usize {
            let base = COUNTY_BASE + (id * COUNTY_STRIDE) as u32;
            if s.i32_at(base + 0x24).unwrap() == 0 {
                continue;
            }
            let avg = s.i8_at(base + 0x18).unwrap() as i32;
            let sum = s.i32_at(base + 0x1C).unwrap();
            assert_eq!(avg, (sum / turns) as i8 as i32, "{}: county {id}, sum {sum} over {turns} turns", f.label());
            checked += 1;
            differs += usize::from(avg != s.i8_at(base + 0x0C).unwrap() as i32);
        }
    }
    assert!(checked >= 14, "only {checked} counties reached");
    assert!(differs > 0, "the average equals the current happiness everywhere, so the old import passed too");
}

/// **`+0x5B` is set exactly where `+0x2C` reaches 6** — `Population_UpdateAll`
/// writes the change percentage and then attributes it only when it is at least
/// six (`docs/kingdom.md` §1.2). Both bytes are written in the same pass, so the
/// relation holds whatever happened to the population afterwards, so
/// this does not also check the percentage against the population.
///
/// The six is written as a literal
/// `l2_kingdom::county::CHANGE_REASON_MIN_PCT`: a probe computed from the constant
/// under test is `docs/agents.md`'s first way to ablate wrongly.
#[test]
fn a_population_change_reason_is_recorded_exactly_where_the_change_reaches_six_percent() {
    let (mut checked, mut reasons) = (0usize, 0usize);
    for f in l2_testkit::saves!() {
        let s = &f.save;
        for id in 1..17usize {
            let base = COUNTY_BASE + (id * COUNTY_STRIDE) as u32;
            if s.i32_at(base + 0x24).unwrap() == 0 {
                continue;
            }
            let pct = s.i32_at(base + 0x2C).unwrap();
            let reason = s.u8_at(base + 0x5B).unwrap();
            assert_eq!(reason != 0, pct >= 6, "{}: county {id}, change {pct}%, reason {reason}", f.label());
            assert!(reason <= 4, "{}: county {id}, reason {reason} names no L2.eng group 65 string", f.label());
            checked += 1;
            reasons += usize::from(reason != 0);
        }
    }
    assert!(checked >= 14 && reasons > 0, "{checked} counties, {reasons} with a reason");
}

/// **At a turn boundary `+0x21` is set only in a human-owned county below thirty happiness**, which
/// identifies it as `Unrest_UpdateAll`'s warning latch (`0x0044AA41`: set when
/// happiness is under `0x1E` and the byte is clear) — the flag
/// `l2_kingdom::county::County::unrest_warned` described without an offset.
/// Mid-turn saves are skipped: `Ale_Apply` (`0x00428C42`) raises `+0x0C` after the latch is set [V] `docs/kingdom.md` §4.4.
/// Counties no human owns are skipped: only the `isHuman` arm of `0x0044AA41` writes the byte
/// (`00440000.c:7567`, `:7571`), so a lost county keeps it [V]; no save here holds such a county.
/// Issue 7. Ablation: the `skip!`, on an install with no fixtures.
#[test]
fn the_unrest_warning_latch_is_set_only_in_a_county_below_thirty_happiness() {
    let mut set = 0usize;
    let saves = l2_testkit::saves!();
    // County 2 of this fixture is warned at happiness 11.
    let has_warned = saves.iter().any(|f| f.name == "fought-lastturn.sav");
    for f in saves {
        if !f.at_turn_boundary() {
            continue;
        }
        let s = &f.save;
        for id in 1..17usize {
            let base = COUNTY_BASE + (id * COUNTY_STRIDE) as u32;
            if s.u8_at(base + 0x21).unwrap() == 0 {
                continue;
            }
            let owner = s.u8_at(base + 0x05).unwrap() as usize;
            if owner == 0 || !s.realm(owner).unwrap().is_human {
                continue;
            }
            let happiness = s.i8_at(base + 0x0C).unwrap();
            assert!(happiness < 30, "{}: county {id} is warned at happiness {happiness}", f.label());
            set += 1;
        }
    }
    if set == 0 && !has_warned {
        l2_testkit::skip!("no reachable turn-boundary save carries the latch, so nothing identifies it");
    }
    assert!(set > 0, "fought-lastturn.sav is here and no warned county was counted");
}
