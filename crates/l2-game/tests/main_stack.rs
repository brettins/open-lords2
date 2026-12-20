#![cfg(windows)]

/// #335. Ablation: the two `rustc-link-arg-bins` lines in `main_stack()` in `build.rs`; MSVC then reads 1048576.
#[test]
fn the_executable_reserves_the_main_stack_the_build_asks_for() {
    // Read, never run: `player_folder.rs` counts the joined name as a child to scope.
    let exe = std::fs::read(env!(concat!("CARGO_BIN_EXE", "_l2-game"))).expect("the built game");
    let at = |o: usize, n: usize| {
        let mut b = [0u8; 8];
        b[..n].copy_from_slice(&exe[o..o + n]);
        u64::from_le_bytes(b)
    };
    // e_lfanew at file +0x3C; optional header at e_lfanew +24; SizeOfStackReserve at optional header +72 (PE32+).
    let optional = at(0x3C, 4) as usize + 24;
    assert_eq!(at(optional, 2), 0x20B, "a PE32+ image");
    let want: u64 = env!("L2_MAIN_STACK").parse().expect("a byte count");
    assert_eq!(at(optional + 72, 8), want, "SizeOfStackReserve");
}
