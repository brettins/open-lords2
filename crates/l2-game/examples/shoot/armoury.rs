use crate::common::*;
use crate::save_with;

/// The levy window standing on the armoury, the armoury alone, and one weapon's rack.
pub fn shoot() {
    let (mut g, a) = world!();
    let county = (1..=g.kingdom.county_count as u8)
        .find(|&id| g.is_players(id))
        .expect("the player holds a county");
    g.selected = county;
    g.kingdom.realms[g.player as usize].weapons = [50, 0, 120, 40, 90, 0];
    g.set_levy_percent(35);

    let palette = a.shell.palette("Armoury.256").unwrap_or(&a.palette);
    let mut m = Machine::new(ScreenId::RaiseArmy(county));
    m.update(&mut Ctx { game: &mut g, assets: &a });
    save_with(&draw_stack(&mut m, &mut g, &a), palette, "levy_on_the_armoury");

    let mut m = Machine::new(ScreenId::Armoury(county));
    save_with(&draw_stack(&mut m, &mut g, &a), palette, "armoury");

    g.levy.basket.equip(l2_kingdom::unit::TroopType::Swordsman, 60);
    let mut m = Machine::new(ScreenId::Armoury(county));
    m.push(ScreenId::Rack(county, 3));
    save_with(&draw_stack(&mut m, &mut g, &a), palette, "armoury_sword_rack");
}
