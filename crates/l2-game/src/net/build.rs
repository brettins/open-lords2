//! #35 UX pass: the joiner's words when its build and the host's differ. `[D]` ours;
//! the lobby is not the original's (`docs/netcode.md` §7).

use core::cmp::Ordering;

/// `(release, kingdom save, game save)` out of [`super::start::engine`]'s string.
fn parts(engine: &str) -> Option<(&str, u32, u32)> {
    let rest = engine.strip_prefix("lords2 ")?;
    let (release, saves) = rest.split_once(" save ")?;
    let (kingdom, game) = saves.split_once('.')?;
    Some((release, kingdom.parse().ok()?, game.parse().ok()?))
}

/// `[I]` a higher save `VERSION` is the newer build: it only rises on `main`.
fn newer(mine: &str, host: &str) -> Option<Ordering> {
    let (mr, mk, mg) = parts(mine)?;
    let (hr, hk, hg) = parts(host)?;
    if mr != hr {
        return None;
    }
    match (mk.cmp(&hk), mg.cmp(&hg)) {
        (Ordering::Greater, Ordering::Less) | (Ordering::Less, Ordering::Greater) => None,
        (a, b) => Some(a.then(b)),
    }
}

/// The joiner's sentence for an engine mismatch. `mine` is the joiner's `Hello`,
/// `host` the host's: `Mismatch::Engine`'s `theirs` and `ours` as the host sent them.
pub fn refused_build(mine: &str, host: &str) -> String {
    let lead = match newer(mine, host) {
        Some(Ordering::Greater) => "The host's game is older than yours: the host must update.",
        Some(Ordering::Less) => "Your game is older than the host's: update it to join.",
        _ => "The host has a different build: you both need the same one.",
    };
    let (m, h) = match (parts(mine), parts(host)) {
        (Some((mr, mk, mg)), Some((hr, hk, hg))) if mr == hr => (format!("{mk}.{mg}"), format!("{hk}.{hg}")),
        (Some((mr, ..)), Some((hr, ..))) => (mr.to_string(), hr.to_string()),
        _ => (mine.to_string(), host.to_string()),
    };
    format!("{lead} (Yours {m}, host's {h}.)")
}

/// The joiner's sentence for a protocol mismatch: the wire itself differs.
pub fn refused_protocol(mine: u16, host: u16) -> String {
    let lead = match mine.cmp(&host) {
        Ordering::Greater => "The host's game is older than yours: the host must update.",
        Ordering::Less => "Your game is older than the host's: update it to join.",
        Ordering::Equal => "The host has a different build: you both need the same one.",
    };
    lead.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #35 UX. Ablation: the `newer` arms in `refused_build`.
    #[test]
    fn the_joiner_is_told_whose_copy_to_update() {
        let (old, new) = ("lords2 0.2.0 save 36.12", "lords2 0.2.0 save 37.12");
        assert!(refused_build(new, old).starts_with("The host's game is older"));
        assert!(refused_build(old, new).starts_with("Your game is older"));
        assert!(refused_build(new, old).ends_with("(Yours 37.12, host's 36.12.)"));
        let crossed = refused_build("lords2 0.2.0 save 37.11", "lords2 0.2.0 save 36.12");
        assert!(crossed.starts_with("The host has a different build"), "{crossed}");
        let release = refused_build("lords2 0.3.0 save 37.12", "lords2 0.2.0 save 36.12");
        assert!(release.starts_with("The host has a different build"), "{release}");
        assert!(release.ends_with("(Yours 0.3.0, host's 0.2.0.)"), "{release}");
        let unparsed = refused_build("lords2 0.2.0", "lords2 0.2.0 save 36.12");
        assert!(unparsed.contains("(Yours lords2 0.2.0,"), "{unparsed}");
    }

    /// #35 UX. Ablation: the `mine.cmp(&host)` arms in `refused_protocol`.
    #[test]
    fn a_protocol_mismatch_also_says_whose_copy_to_update() {
        assert!(refused_protocol(7, 6).starts_with("The host's game"));
        assert!(refused_protocol(6, 7).starts_with("Your game"));
    }
}
