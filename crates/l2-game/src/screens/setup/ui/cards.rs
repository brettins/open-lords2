use super::*;
use super::super::*;
use l2_view::Canvas;
use crate::shell::{lord_title, Pen};
use crate::text;

/// `FUN_0041FBCB`: card n is drawn at y = 0x5E n. [D]
const CARD_STEP: i32 = 0x5E;

/// One card of setup page 7, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    pub realm: usize,
    /// Realm `+0x0A`.
    pub shield: u8,
    /// Realm `+0x07`, 0 for the person.
    pub lord: u8,
}

impl SetupScreen {
    /// `FUN_0041FBCB` 0x0041FBCB runs `Realms_AssignLords` on every repaint, then walks realms
    /// 1..=5: the person, and each realm the deal gave a lord. [D]
    /// `Setup_RecountAiLords` 0x00433CC1: g_aiLordCount = (Nobles + 2) - humans. [V] l2h
    /// 2026-12-02: Nobles "two" leaves two cards, and Scotland deals group 1 in single player.
    /// The host's page, the original's 8 (`FUN_0041F77A` 0x0041F77A), calls `FUN_0041FBCB` with g_multiplayer set:
    /// group 0 on every map, C390. [V] Ours comes before the lobby, so no joiner has taken a lord's place yet (C255). [D]
    pub fn cards(&self, assets: &crate::game::Assets) -> Vec<Card> {
        let setup = l2_scenario::newgame::NewGame {
            slot: assets.deal_index(self.map),
            lords: self.options.lords(),
            shield: self.shield(),
            campaign: self.campaign,
            multiplayer: self.network,
            ..Default::default()
        };
        let dealt = l2_scenario::newgame::assign_lords(&setup, setup.lords);
        (1..l2_kingdom::realm::MAX_REALMS)
            .filter(|&r| r == setup.local_player as usize || dealt.lord[r] != 0)
            .map(|r| Card { realm: r, shield: dealt.shield[r], lord: dealt.lord[r] })
            .collect()
    }

    /// `FUN_0041FBCB`: shield `misc_sel` 2s - 2 at (10, y + 6), portrait lord + 9 (0x0E for a
    /// person) at (0x54, y + 10), name centred in 0xA0 at y + 0x50 in realm `+0x08`. [D]
    /// `FUN_004B13ED(8, y + 6, 0x91, 0x5A)` greys a person's card while `DAT_005530E0[realm]
    /// != 1`, which nothing sets in single player. [V] l2h: Player1's card is grey.
    /// ScenarioList_Draw clears DAT_005AEA40 at 0x0041FA9C, so the names are embossed. [D]
    pub(crate) fn paint_cards(&self, ctx: &Ctx, canvas: &mut Canvas, pen: &Pen, page: SetupPage) {
        let pen = Pen { shadow: Some(crate::shell::font::SHADOW_GATEWAY), ..*pen };
        let a = pen.assets;
        let veil = a.palette(page.palette()).map(l2_view::canvas::shade_table);
        for (n, card) in self.cards(ctx.assets).iter().enumerate() {
            let y = n as i32 * CARD_STEP;
            let person = card.lord == 0;
            if let Some(s) = a.sheet(ICON_SHEET) {
                if let Some(f) = s.frame(card.shield as usize * 2 - 2) {
                    canvas.blit(&f, 10, y + 6);
                }
                let portrait = if person { 0x0E } else { card.lord as usize + 9 };
                if let Some(f) = s.frame(portrait) {
                    canvas.blit(&f, 0x54, y + 10);
                }
            }
            let name =
                if person { self.name.commit(text::PLAYER_NAME_LEN) } else { lord_title(a, card.lord) };
            // Realms_AssignLords: +0x08 = g_realmColour[shield * 2] (0x004DC1CE), shield 1..=5. [D]
            let ink = l2_view::chrome::realm_pen(card.shield).expect("the deal hands out shields 1..=5");
            pen.body_centred(canvas, 0, y + 0x50, 0xA0, &name, ink);
            if let (true, Some(t)) = (person, &veil) {
                canvas.remap_rect(t, 8, y + 6, 0x91, 0x5A);
            }
        }
    }
}
