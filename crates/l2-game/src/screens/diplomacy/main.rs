use l2_kingdom::diplomacy::Kind;
use crate::input::Rect;
use crate::press::Widget;
use crate::screen::Ctx;

/// Which of the four menu layouts `g_diploMenuState` holds, and what each one
/// offers. The indices are into `L2.eng` group 72.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    NoAlly,
    Allied,
    AlliedElsewhere,
    Dispatched,
}

impl Menu {
    pub fn of(ctx: &Ctx, target: u8) -> Menu {
        let me = ctx.game.player;
        let realms = &ctx.game.kingdom.realms;
        let Some(theirs) = realms.get(target as usize) else { return Menu::NoAlly };
        if theirs.pair(me).has_mail {
            return Menu::Dispatched;
        }
        let mine = realms.get(me as usize).map_or(0, |r| r.ally);
        if mine == target {
            Menu::Allied
        } else if mine == 0 {
            Menu::NoAlly
        } else {
            Menu::AlliedElsewhere
        }
    }

    /// The group 72 rows this layout draws, top to bottom. `Diplo_DrawScreen`
    /// lists them literally; the widget rectangles come from `g_diploWidgets`
    /// and are the same six regardless, taken from the top.
    pub fn rows(self) -> &'static [usize] {
        match self {
            Menu::NoAlly => &[2, 3, 4, 5],
            Menu::Allied => &[2, 3, 4, 6, 7, 8],
            Menu::AlliedElsewhere => &[2, 3, 4],
            Menu::Dispatched => &[24],
        }
    }

    pub fn inset_height(self) -> Option<i32> {
        match self {
            Menu::NoAlly => Some(0xD0),
            Menu::Allied => Some(0x130),
            Menu::AlliedElsewhere => Some(0xA0),
            Menu::Dispatched => None,
        }
    }

    pub fn draws_seal(self) -> bool {
        self != Menu::Allied
    }

    /// What each row does. `Diplo_OpenAlliance` (`0x00436229`) is **one widget
    /// for two rows** — row 5 *"Offer an alliance"* and row 6 *"Terminate
    /// alliance"* are the same handler, and it picks `g_diploKind` 4 over 3
    /// exactly when the target is already my ally. So the kind follows from the
    /// menu state and not from which row was drawn.
    pub fn kind_of_row(row: usize) -> Option<Kind> {
        match row {
            2 => Some(Kind::Gift),
            3 => Some(Kind::Compliment),
            4 => Some(Kind::Insult),
            5 => Some(Kind::OfferAlliance),
            6 => Some(Kind::EndAlliance),
            7 => Some(Kind::AskHelp),
            8 => Some(Kind::AskAttack),
            _ => None,
        }
    }
}

/// `g_diploWidgets` (`0x004DD940`) — six 32-pixel widgets at (400, 102 + 50n).
pub fn menu_widget(slot: usize) -> Rect {
    Rect::new(400, 102 + slot as i32 * 50, 32, 32)
}

/// `g_diploWidgets` (`0x004DD940`): rows 50 apart. [V]
pub fn menu_row_step() -> i32 {
    menu_widget(1).y - menu_widget(0).y
}

/// `Diplo_DrawScreen` (`0x00416CF3`): from an arrow's left edge to the inset's right one.
pub fn menu_arrow_right() -> i32 {
    super::MENU_INSET_X + super::MENU_INSET_W - menu_widget(0).x
}

pub(super) const MENU_SLOTS: usize = 6;

/// **`g_diploWidgets` as a table** — one record per row the layout draws,
/// every one **kind 5**, read out of `+0x0F` of `0x004DD940` … `0x004DD9B8`.
pub(crate) fn menu_widgets(menu: Menu) -> Vec<Widget> {
    if menu == Menu::Dispatched {
        return Vec::new();
    }
    (0..menu.rows().len().min(MENU_SLOTS))
        .map(|slot| {
            Widget::new(menu_widget(slot), crate::arm!("0x00436141/diplo-open-compose", Delayed))
        })
        .collect()
}

/// The label beside a menu widget. `FUN_0040328E(72, row, 0xE0, y, 0xA0, 100)`
/// puts the text at x = 0xE0 and the first row at y = 0x70, 50 apart — so the
/// text sits 32 pixels above its own widget, which is the original's layout and
/// not a mistake here.
pub fn menu_label_y(slot: usize) -> i32 {
    0x70 + slot as i32 * 50
}

