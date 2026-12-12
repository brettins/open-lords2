//! [D] ours, #192: the pointer kept in the game's window. `Display_Init` (`0x0042E5C0`) forces
//! exclusive full screen, where `Map_EdgeScroll` (`0x00432221`)'s outermost pixel is a wall.

/// The window's one call, so [`Grab`] runs without a window.
pub trait Surface {
    fn confine(&mut self, on: bool) -> Result<(), String>;
}

/// [D] ours, #192: when the pointer is held, from focus, the setting and the release key.
#[derive(Debug, Default)]
pub struct Grab {
    focused: bool,
    /// [D] ours, #286: a left press in the game since focus came; a window waits for it.
    pressed: bool,
    /// The release key let it go; a press in the game or the key again takes it back.
    let_go: bool,
    held: bool,
    /// The desktop said no; asked again on the next focus or press.
    refused: bool,
    told: bool,
}

impl Grab {
    pub fn focus(&mut self, on: bool) {
        self.focused = on;
        // #286: only on loss; the press that focuses a window may come before its focus.
        if !on {
            self.pressed = false;
        }
        if on {
            self.let_go = false;
            self.refused = false;
        }
    }

    // arm: ours/pointer-release key
    pub fn release_key(&mut self) {
        self.let_go = !self.let_go;
        self.refused = false;
    }

    pub fn press(&mut self) {
        self.pressed = true;
        self.let_go = false;
        self.refused = false;
    }

    pub fn held(&self) -> bool {
        self.held
    }

    pub fn refused(&self) -> bool {
        self.refused
    }

    /// Brings the window to what is wanted now. The line is the one refusal worth printing.
    /// [D] ours, #286: full screen holds on focus; a window on the first press after it.
    pub fn sync(&mut self, keep: bool, full_screen: bool, surface: &mut impl Surface) -> Option<String> {
        let asked = full_screen || self.pressed || self.held;
        let want = self.focused && !self.let_go && !self.refused && keep && asked;
        if want == self.held {
            return None;
        }
        if !want {
            self.held = false;
            let _ = surface.confine(false);
            return None;
        }
        match surface.confine(true) {
            Ok(()) => {
                self.held = true;
                None
            }
            Err(why) => {
                self.refused = true;
                (!core::mem::replace(&mut self.told, true))
                    .then(|| format!("pointer: this desktop will not keep it in the game ({why})"))
            }
        }
    }

    /// Exit and the crash dialog: whatever the state, the pointer goes free.
    pub fn drop_hold(&mut self, surface: &mut impl Surface) {
        self.held = false;
        self.focused = false;
        let _ = surface.confine(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        calls: Vec<bool>,
        refuse: bool,
    }

    impl Surface for Fake {
        fn confine(&mut self, on: bool) -> Result<(), String> {
            self.calls.push(on);
            if on && self.refuse { Err("no".into()) } else { Ok(()) }
        }
    }

    /// Ablation, run: drop `self.focused &&` from `sync` and the first row fails.
    #[test]
    fn focus_takes_the_pointer_and_losing_it_lets_go() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.sync(true, true, &mut s);
        assert!(s.calls.is_empty(), "no focus yet");
        g.focus(true);
        g.sync(true, true, &mut s);
        g.sync(true, true, &mut s);
        assert_eq!(s.calls, [true], "one call, not one a frame");
        g.focus(false);
        g.sync(true, true, &mut s);
        assert_eq!(s.calls, [true, false]);
        assert!(!g.held());
        g.focus(true);
        g.sync(true, true, &mut s);
        assert_eq!(s.calls, [true, false, true], "focus back");
    }

    /// #286. Ablation, run: `let asked = true;` in `sync` and the focus rows fail.
    #[test]
    fn a_window_waits_for_the_first_press_after_focus() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(true, false, &mut s);
        assert!(s.calls.is_empty(), "focus alone holds nothing in a window");
        g.press();
        g.sync(true, false, &mut s);
        assert!(g.held(), "the first press");
        g.focus(false);
        g.sync(true, false, &mut s);
        g.focus(true);
        g.sync(true, false, &mut s);
        assert_eq!(s.calls, [true, false], "Alt-Tab back waits for a press again");
    }

    /// #286. Ablation, run: clear `pressed` on any focus change and this fails.
    #[test]
    fn the_click_that_focuses_a_window_takes_the_hold_whichever_comes_first() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.press();
        g.sync(true, false, &mut s);
        assert!(s.calls.is_empty(), "no focus yet");
        g.focus(true);
        g.sync(true, false, &mut s);
        assert!(g.held(), "the press came before the focus");
    }

    /// #286. Ablation, run: drop `full_screen ||` from `asked` and the first row fails;
    /// drop `|| self.held` and the last fails.
    #[test]
    fn full_screen_holds_on_focus_and_a_change_of_mode_keeps_a_hold() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(true, false, &mut s);
        g.sync(true, true, &mut s);
        assert!(g.held(), "Alt+Enter to full screen: no press asked for");
        g.sync(true, false, &mut s);
        assert_eq!(s.calls, [true], "back in a window, still held");
    }

    /// Ablation, run: drop `&& keep` from `sync` and the Off row fails.
    #[test]
    fn the_setting_acts_at_once() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(false, true, &mut s);
        assert!(!g.held(), "Off");
        g.sync(true, true, &mut s);
        assert!(g.held(), "On");
        g.sync(false, true, &mut s);
        assert_eq!(s.calls, [true, false], "Off again");
    }

    /// Ablation, run: drop `self.refused = true` and the call count fails.
    #[test]
    fn a_refusal_is_said_once_and_asked_again_only_on_focus_or_a_press() {
        let (mut g, mut s) = (Grab::default(), Fake { refuse: true, ..Fake::default() });
        g.focus(true);
        assert!(g.sync(true, true, &mut s).is_some(), "said");
        assert_eq!(g.sync(true, true, &mut s), None);
        assert_eq!(s.calls, [true], "not asked every frame");
        g.focus(true);
        assert_eq!(g.sync(true, true, &mut s), None, "said once");
        assert_eq!(s.calls, [true, true]);
        s.refuse = false;
        g.press();
        g.sync(true, true, &mut s);
        assert!(g.held(), "the desktop came round");
    }

    /// Ablation, run: drop `!self.let_go &&` from `sync` and the first row fails.
    #[test]
    fn the_release_key_lets_go_until_a_press_or_the_key_again() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(true, true, &mut s);
        g.release_key();
        g.sync(true, true, &mut s);
        assert!(!g.held(), "let go");
        g.press();
        g.sync(true, true, &mut s);
        assert!(g.held(), "a press takes it back");
        g.release_key();
        g.sync(true, true, &mut s);
        g.release_key();
        g.sync(true, true, &mut s);
        assert!(g.held(), "the key again takes it back");
        g.release_key();
        g.focus(false);
        g.focus(true);
        g.sync(true, true, &mut s);
        assert!(g.held(), "focus back forgets the key");
    }

    /// Ablation, run: drop `surface.confine(false)` from `drop_hold` and the last call fails.
    #[test]
    fn exit_frees_the_pointer_whatever_the_state() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(true, true, &mut s);
        g.drop_hold(&mut s);
        assert_eq!(s.calls.last(), Some(&false));
        g.sync(true, true, &mut s);
        assert!(!g.held(), "and stays free");
    }
}
