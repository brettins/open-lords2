use super::*;

impl SetupScreen {
    /// `DAT_00553114` for the pointer at `(x, y)`: page 9 sets it each frame to the 1-based list
    /// row under the pointer (`FUN_00433CE4`), 0 off the list. Pages 3, 10 and 0xD never write it. [V]
    fn hover_at(&self, x: i32, y: i32) -> i32 {
        if self.page != SetupPage::Dropdown {
            return 0;
        }
        match self.at(x, y) {
            Some((_, Action::Choose(row))) => row as i32 + 1,
            _ => 0,
        }
    }

    /// Screen_FrameInput 0x0042FF10 00420000.c:7447, the `0x1F` arm's `DAT_0053F648 ==
    /// DAT_00553114`: a right release acts only when this frame's hover is last frame's. [V]
    pub(crate) fn same_hover(&self, x: i32, y: i32) -> bool {
        self.hover_stored == Some(self.hover_at(x, y))
    }

    pub(crate) fn note_pointer(&mut self, event: Event) {
        if let Event::Pointer { x, y }
        | Event::Click { x, y }
        | Event::DoubleClick { x, y }
        | Event::Release { x, y }
        | Event::RightClick { x, y }
        | Event::RightPress { x, y } = event
        {
            self.pointer = Some((x, y));
        }
    }

    /// The `else DAT_0053F648 = DAT_00553114` arm, once per frame. [I] our frame is the events
    /// before one `update`.
    pub(crate) fn store_hover(&mut self) {
        if core::mem::take(&mut self.hover_reset) {
            return;
        }
        let (x, y) = self.pointer.unwrap_or((-1, -1));
        self.hover_stored = Some(self.hover_at(x, y));
    }

    /// `DAT_0053F648 = 0xFFFFFFFF`: `FUN_00432B05`, `FUN_00432CC8`, `FUN_00433155`, `FUN_004335F0`
    /// (00430000.c:557, 611, 773, 934) and `FUN_00433998` (:1054). [V]
    ///
    /// The handler runs inside `Hotspot_Test`, which ends the frame before `Screen_FrameInput`
    /// reads the stored value, so the reset survives that frame's store and the next release
    /// is ignored too. [V] 00400000.c `Hotspot_Test`, 00420000.c:6787.
    pub(crate) fn reset_hover(&mut self) {
        self.hover_stored = None;
        self.hover_reset = true;
    }
}
