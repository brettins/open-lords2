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
    pub fn sync(&mut self, keep: bool, surface: &mut impl Surface) -> Option<String> {
        let want = self.focused && !self.let_go && !self.refused && keep;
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
        g.sync(true, &mut s);
        assert!(s.calls.is_empty(), "no focus yet");
        g.focus(true);
        g.sync(true, &mut s);
        g.sync(true, &mut s);
        assert_eq!(s.calls, [true], "one call, not one a frame");
        g.focus(false);
        g.sync(true, &mut s);
        assert_eq!(s.calls, [true, false]);
        assert!(!g.held());
        g.focus(true);
        g.sync(true, &mut s);
        assert_eq!(s.calls, [true, false, true], "focus back");
    }

    /// Ablation, run: drop `&& keep` from `sync` and the Off row fails.
    #[test]
    fn the_setting_acts_at_once_in_a_window_as_in_full_screen() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(false, &mut s);
        assert!(!g.held(), "Off");
        g.sync(true, &mut s);
        assert!(g.held(), "On: no mode is asked about");
        g.sync(false, &mut s);
        assert_eq!(s.calls, [true, false], "Off again");
    }

    /// Ablation, run: drop `self.refused = true` and the call count fails.
    #[test]
    fn a_refusal_is_said_once_and_asked_again_only_on_focus_or_a_press() {
        let (mut g, mut s) = (Grab::default(), Fake { refuse: true, ..Fake::default() });
        g.focus(true);
        assert!(g.sync(true, &mut s).is_some(), "said");
        assert_eq!(g.sync(true, &mut s), None);
        assert_eq!(s.calls, [true], "not asked every frame");
        g.focus(true);
        assert_eq!(g.sync(true, &mut s), None, "said once");
        assert_eq!(s.calls, [true, true]);
        s.refuse = false;
        g.press();
        g.sync(true, &mut s);
        assert!(g.held(), "the desktop came round");
    }

    /// Ablation, run: drop `!self.let_go &&` from `sync` and the first row fails.
    #[test]
    fn the_release_key_lets_go_until_a_press_or_the_key_again() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(true, &mut s);
        g.release_key();
        g.sync(true, &mut s);
        assert!(!g.held(), "let go");
        g.press();
        g.sync(true, &mut s);
        assert!(g.held(), "a press takes it back");
        g.release_key();
        g.sync(true, &mut s);
        g.release_key();
        g.sync(true, &mut s);
        assert!(g.held(), "the key again takes it back");
        g.release_key();
        g.focus(false);
        g.focus(true);
        g.sync(true, &mut s);
        assert!(g.held(), "focus back forgets the key");
    }

    /// Ablation, run: drop `surface.confine(false)` from `drop_hold` and the last call fails.
    #[test]
    fn exit_frees_the_pointer_whatever_the_state() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(true, &mut s);
        g.drop_hold(&mut s);
        assert_eq!(s.calls.last(), Some(&false));
        g.sync(true, &mut s);
        assert!(!g.held(), "and stays free");
    }
}
