#![cfg(windows)]

/// #338. Ablation: the `rustflags` line in `.cargo/config.toml`; the import table then names `VCRUNTIME140.dll`.
#[test]
fn the_executable_names_no_c_runtime_dll() {
    // Name split so `player_folder.rs` does not take this file for a test that spawns the game; this one only reads the exe.
    let exe = std::fs::read(env!(concat!("CARGO_BIN_EXE", "_l2-game"))).expect("the built game");
    let text = String::from_utf8_lossy(&exe).to_ascii_lowercase();
    assert!(
        !text.contains("vcruntime140"),
        "l2-game.exe names VCRUNTIME140: build with +crt-static (.cargo/config.toml; RUSTFLAGS in the environment replaces it)"
    );
}
