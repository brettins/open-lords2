use super::*;

pub struct Machine {
    pub(crate) stack: Vec<Box<dyn Screen>>,
    /// [D] ours: steps follow g_optGameSpeed's clock (`crate::screen::pace`) only where the app
    /// sets this; a test's machine runs one step a frame, so its frame numbers are tick numbers.
    pub pace_by_speed: bool,
    pub(crate) quit: bool,
    pub(crate) dirty: bool,
    pub(crate) clicks: u32,
    pub(crate) pointer: (i32, i32),
    /// C285: false after `Event::PointerLeft`.
    pub(crate) pointer_in: bool,
    /// **`g_mouseInputChanged`** — the pointer moved or a button changed since
    /// the last tick. `FUN_004B191E` recomputes it once a frame, so it is taken
    /// once a tick, by [`Machine::run_tooltips`].
    pub(crate) pointer_changed: bool,
    /// **The tool tips** — `FUN_00476E95`'s state. Here and not on
    /// [`Game`], because it counts frames and `Game` is compared whole by the
    /// save round trips. See [`crate::tooltip`].
    pub(crate) tooltips: crate::tooltip::Tooltips,
    /// The screens the last tick painted, to see a repaint — `Screen_Draw`
    /// opens with `FUN_0047703A`.
    pub(crate) tooltip_screens: Vec<ScreenId>,
    pub(crate) tool_tips_seen: Option<bool>,
    /// **A `Save_RotateAndWrite` (`0x0049A453`) is owed**, drained out of the
/// screens. See [`Screen::take_autosave`] and
    /// [`crate::saves::run_pending`].
    pub(crate) autosave: bool,
    /// The screen the tip host was seated over — what `Tip_Show`
    /// (`0x00476DA9`) saved in `_DAT_004F0350`. See
    /// [`Machine::seat_tip_host`].
    pub(crate) tip_seat: Option<ScreenId>,
    /// The lockstep clock's `remaining` last frame: [`crate::turn_clock::seat_saw_expiry`].
    pub(crate) clock_seen: Option<i32>,
    /// [D] ours, #155: presentation, never on [`Game`], so never in the save or the digest.
    pub(crate) pan_keys: crate::edge_scroll::PanKeys,
    /// `Msg_HandleInput` (`0x0047685D`) returned 1 since the last frame's `Map_EdgeScroll`: the frame
    /// reaches none (`00420000.c:6787-6788`). #132.
    pub(crate) msg_took_input: bool,
    /// `[D]` C472: how far the chat is in front of a box, and how long it stays ([`chat`](super)).
    pub(crate) chat_front: u32,
    /// The chat took the left button's press, the right's, so their releases too.
    pub(crate) chat_pressed: (bool, bool),
    /// The last picture has `net::chat::INK` in it.
    pub(crate) chat_ink: bool,
    /// C476: `Some` while the watch button shows, `true` with the pointer on it ([`watch`](super)).
    pub(crate) watch_seen: Option<bool>,
}


