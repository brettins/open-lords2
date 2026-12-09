//! [D] ours, #192: the pointer kept in the game's window. `Display_Init` (`0x0042E5C0`) forces
//! exclusive full screen, where `Map_EdgeScroll` (`0x00432221`)'s outermost pixel is a wall.

/// [D] ours, #192: `KeepMouse=` in `prefs.ini`, the file's number in declaration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeepPointer {
    Off,
    /// A window's title bar and the desktop beside it stay in reach.
    #[default]
    FullScreen,
    Always,
}

impl KeepPointer {
    const ALL: [KeepPointer; 3] = [KeepPointer::Off, KeepPointer::FullScreen, KeepPointer::Always];

    pub fn index(self) -> i32 {
        self as i32
    }

    /// A number the file does not know is the default.
    pub fn from_index(v: i32) -> KeepPointer {
        KeepPointer::ALL.into_iter().find(|k| k.index() == v).unwrap_or_default()
    }

    pub fn next(self) -> KeepPointer {
        KeepPointer::from_index((self.index() + 1) % KeepPointer::ALL.len() as i32)
    }

    /// The row's state word; no `L2.eng` group names it.
    pub fn word(self) -> &'static str {
        match self {
            KeepPointer::Off => "Off",
            KeepPointer::FullScreen => "Full screen",
            KeepPointer::Always => "Always",
        }
    }

    /// The line under the row's word, only in a mode the setting holds the pointer in:
    /// the way out, or that the desktop said no.
    pub fn note(self, full_screen: bool, refused: bool) -> Option<&'static str> {
        match (self.applies(full_screen), refused) {
            (false, _) => None,
            (true, true) => Some("Unavailable"),
            (true, false) => Some("F10 frees it"),
        }
    }

    pub fn applies(self, full_screen: bool) -> bool {
        match self {
            KeepPointer::Off => false,
            KeepPointer::FullScreen => full_screen,
            KeepPointer::Always => true,
        }
    }
}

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
    pub fn sync(&mut self, keep: KeepPointer, full_screen: bool, surface: &mut impl Surface) -> Option<String> {
        let want = self.focused && !self.let_go && !self.refused && keep.applies(full_screen);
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

    const FS: KeepPointer = KeepPointer::FullScreen;

    /// Ablation, run: drop `self.focused &&` from `sync` and the first row fails.
    #[test]
    fn focus_takes_the_pointer_and_losing_it_lets_go() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.sync(FS, true, &mut s);
        assert!(s.calls.is_empty(), "no focus yet");
        g.focus(true);
        g.sync(FS, true, &mut s);
        g.sync(FS, true, &mut s);
        assert_eq!(s.calls, [true], "one call, not one a frame");
        g.focus(false);
        g.sync(FS, true, &mut s);
        assert_eq!(s.calls, [true, false]);
        assert!(!g.held());
        g.focus(true);
        g.sync(FS, true, &mut s);
        assert_eq!(s.calls, [true, false, true], "focus back");
    }

    /// Ablation, run: `FullScreen => true` in `applies` and the window row fails.
    #[test]
    fn the_setting_decides_by_mode_and_a_change_acts_at_once() {
        for (keep, full, window) in [
            (KeepPointer::Off, false, false),
            (KeepPointer::FullScreen, true, false),
            (KeepPointer::Always, true, true),
        ] {
            assert_eq!((keep.applies(true), keep.applies(false)), (full, window), "{keep:?}");
        }
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(FS, false, &mut s);
        assert!(!g.held(), "a window, by default");
        g.sync(FS.next(), false, &mut s);
        assert!(g.held(), "Always, in a window");
        g.sync(FS.next().next(), true, &mut s);
        assert_eq!(s.calls, [true, false], "Off");
        g.sync(FS, true, &mut s);
        g.sync(FS, false, &mut s);
        assert_eq!(s.calls, [true, false, true, false], "Alt+Enter to a window");
    }

    /// Ablation, run: drop `self.refused = true` and the call count fails.
    #[test]
    fn a_refusal_is_said_once_and_asked_again_only_on_focus_or_a_press() {
        let (mut g, mut s) = (Grab::default(), Fake { refuse: true, ..Fake::default() });
        g.focus(true);
        assert!(g.sync(FS, true, &mut s).is_some(), "said");
        assert_eq!(g.sync(FS, true, &mut s), None);
        assert_eq!(s.calls, [true], "not asked every frame");
        g.focus(true);
        assert_eq!(g.sync(FS, true, &mut s), None, "said once");
        assert_eq!(s.calls, [true, true]);
        s.refuse = false;
        g.press();
        g.sync(FS, true, &mut s);
        assert!(g.held(), "the desktop came round");
    }

    /// Ablation, run: drop `!self.let_go &&` from `sync` and the first row fails.
    #[test]
    fn the_release_key_lets_go_until_a_press_or_the_key_again() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(FS, true, &mut s);
        g.release_key();
        g.sync(FS, true, &mut s);
        assert!(!g.held(), "let go");
        g.press();
        g.sync(FS, true, &mut s);
        assert!(g.held(), "a press takes it back");
        g.release_key();
        g.sync(FS, true, &mut s);
        g.release_key();
        g.sync(FS, true, &mut s);
        assert!(g.held(), "the key again takes it back");
        g.release_key();
        g.focus(false);
        g.focus(true);
        g.sync(FS, true, &mut s);
        assert!(g.held(), "focus back forgets the key");
    }

    /// Ablation, run: drop `surface.confine(false)` from `drop_hold` and the last call fails.
    #[test]
    fn exit_frees_the_pointer_whatever_the_state() {
        let (mut g, mut s) = (Grab::default(), Fake::default());
        g.focus(true);
        g.sync(FS, true, &mut s);
        g.drop_hold(&mut s);
        assert_eq!(s.calls.last(), Some(&false));
        g.sync(FS, true, &mut s);
        assert!(!g.held(), "and stays free");
    }

    /// Ablation, run: `unwrap_or(KeepPointer::Off)` in `from_index` and the junk row fails.
    #[test]
    fn the_file_number_round_trips_and_junk_is_the_default() {
        for k in KeepPointer::ALL {
            assert_eq!(KeepPointer::from_index(k.index()), k);
        }
        assert_eq!(KeepPointer::from_index(9), KeepPointer::FullScreen);
        assert_eq!(KeepPointer::Always.next(), KeepPointer::Off, "the row cycles");
        assert_eq!(KeepPointer::Off.note(true, true), None);
        assert_eq!(FS.note(false, false), None, "a window: nothing is held, nothing to free");
        assert_eq!(FS.note(true, false), Some("F10 frees it"));
        assert_eq!(KeepPointer::Always.note(false, true), Some("Unavailable"));
    }
}
