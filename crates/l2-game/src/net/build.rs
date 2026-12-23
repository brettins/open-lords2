//! #35 UX pass: the joiner's words when its build and the host's differ. `[D]` ours;
//! the lobby is not the original's (`docs/netcode.md` §7).

use core::cmp::Ordering;

/// #35: [`super::start::engine`]'s format; a release before #35 sends no save numbers.
fn parts(engine: &str) -> Option<(&str, Option<(u32, u32)>)> {
    let rest = engine.strip_prefix("lords2 ")?;
    let Some((release, saves)) = rest.split_once(" save ") else { return Some((rest, None)) };
    let (kingdom, game) = saves.split_once('.')?;
    Some((release, Some((kingdom.parse().ok()?, game.parse().ok()?))))
}

/// `[D]` #358: a release as numbers, so 0.3.10 is above 0.3.9; a pre-release has none.
fn release(r: &str) -> Option<Vec<u32>> {
    r.split('.').map(|n| n.parse().ok()).collect()
}

/// `[I]` a higher save `VERSION` is the newer build: it only rises on `main`; and a
/// build with no save numbers predates them.
fn by_saves(mine: Option<(u32, u32)>, host: Option<(u32, u32)>) -> Option<Ordering> {
    match (mine, host) {
        (Some(_), None) => Some(Ordering::Greater),
        (None, Some(_)) => Some(Ordering::Less),
        (None, None) => Some(Ordering::Equal),
        (Some((mk, mg)), Some((hk, hg))) => match (mk.cmp(&hk), mg.cmp(&hg)) {
            (Ordering::Greater, Ordering::Less) | (Ordering::Less, Ordering::Greater) => None,
            (a, b) => Some(a.then(b)),
        },
    }
}

/// `[D]` #358: the newer build by release, which the save numbers must not contradict
/// (a build off `main` can carry the newer release with older saves, or the reverse); `None` when the two cannot be ordered.
pub(super) fn newer(mine: &str, host: &str) -> Option<Ordering> {
    let (mr, ms) = parts(mine)?;
    let (hr, hs) = parts(host)?;
    let saves = by_saves(ms, hs)?;
    let by_release = match (release(mr), release(hr)) {
        (Some(a), Some(b)) => a.cmp(&b),
        _ if mr == hr => Ordering::Equal,
        _ => return None,
    };
    match (by_release, saves) {
        (Ordering::Equal, s) => Some(s),
        (r, Ordering::Equal) => Some(r),
        (r, s) if r == s => Some(r),
        _ => None,
    }
}

const HOST_OLDER: &str = "The host's copy is older than yours: the host must update.";
const MINE_OLDER: &str = "Your copy is older than the host's: update it to join.";
const DIFFERENT: &str = "The host has a different build: you both need the same one.";

/// `[D]` #35 UX: `mine` is `Mismatch::Engine`'s `theirs`, since `Hello::check` runs on the host.
pub fn refused_build(mine: &str, host: &str) -> String {
    let lead = match newer(mine, host) {
        Some(Ordering::Greater) => HOST_OLDER,
        Some(Ordering::Less) => MINE_OLDER,
        _ => DIFFERENT,
    };
    let (m, h) = (parts(mine), parts(host));
    let same = matches!((m, h), (Some((a, _)), Some((b, _))) if a == b);
    let show = |p: Option<(&str, Option<(u32, u32)>)>, raw: &str| match p {
        Some((_, Some((k, g)))) if same => format!("{k}.{g}"),
        Some((_, None)) if same => "none".to_string(),
        Some((r, _)) => r.to_string(),
        None => raw.to_string(),
    };
    format!("{lead} (Yours {}, host's {}.)", show(m, mine), show(h, host))
}

/// `[D]` #123: this build as the entry page shows it, the numbers a refusal quotes as "Yours".
pub fn yours() -> String {
    match parts(&super::start::engine()) {
        Some((release, Some((k, g)))) => format!("Your copy: {release} (save format {k}.{g})"),
        Some((release, None)) => format!("Your copy: {release}"),
        None => "Your copy: unknown".into(),
    }
}

/// `[D]` #35 UX: as [`refused_build`], for `Mismatch::Protocol`.
pub fn refused_protocol(mine: u16, host: u16) -> String {
    let lead = match mine.cmp(&host) {
        Ordering::Greater => HOST_OLDER,
        Ordering::Less => MINE_OLDER,
        Ordering::Equal => DIFFERENT,
    };
    lead.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #35 UX. Ablation: the `newer` arms, or `(Some(_), None)`, in `newer`.
    #[test]
    fn the_joiner_is_told_whose_copy_to_update() {
        let (old, new) = ("lords2 0.2.0 save 36.12", "lords2 0.2.0 save 37.12");
        assert_eq!(refused_build(new, old), format!("{HOST_OLDER} (Yours 37.12, host's 36.12.)"));
        assert_eq!(refused_build(old, new), format!("{MINE_OLDER} (Yours 36.12, host's 37.12.)"));
        let crossed = refused_build("lords2 0.2.0 save 37.11", old);
        assert!(crossed.starts_with(DIFFERENT), "{crossed}");
        let release = refused_build("lords2 0.3.0 save 37.12", old);
        assert_eq!(release, format!("{HOST_OLDER} (Yours 0.3.0, host's 0.2.0.)"));
        let pre35 = refused_build(new, "lords2 0.2.0");
        assert_eq!(pre35, format!("{HOST_OLDER} (Yours 37.12, host's none.)"));
        let unparsed = refused_build(new, "something else");
        assert_eq!(unparsed, format!("{DIFFERENT} (Yours 0.2.0, host's something else.)"));
    }

    /// #123. Ablation: another format in `yours`.
    #[test]
    fn the_entry_page_line_quotes_the_numbers_a_refusal_does() {
        let line = yours();
        let engine = super::super::start::engine();
        let (release, saves) = parts(&engine).unwrap();
        let (k, g) = saves.unwrap();
        assert_eq!(line, format!("Your copy: {release} (save format {k}.{g})"));
        let refused = refused_build(&engine, "lords2 0.0.1 save 1.1");
        assert!(refused.contains(&format!("Yours {release}")) || refused.contains(&format!("Yours {k}.{g}")), "{refused}");
    }

    /// #358. Ablation: the `mr != hr` early return put back in `newer`; `release` as text.
    #[test]
    fn a_newer_release_is_the_newer_copy() {
        let at = |r: &str, k: u32| format!("lords2 {r} save {k}.12");
        assert!(refused_build(&at("0.3.1", 37), &at("0.3.0", 37)).starts_with(HOST_OLDER));
        assert!(refused_build(&at("0.3.0", 37), &at("0.3.1", 37)).starts_with(MINE_OLDER));
        assert!(refused_build(&at("0.3.10", 37), &at("0.3.9", 37)).starts_with(HOST_OLDER), "numbers, not text");
        assert!(refused_build(&at("0.3.1", 36), &at("0.3.0", 37)).starts_with(DIFFERENT), "saves disagree");
        assert!(refused_build("lords2 0.1.0-pre.2", "lords2 0.1.0-pre.1").starts_with(DIFFERENT));
    }

    /// #35 review. Ablation: the `" save "` separator in `start::engine` or `parts`.
    #[test]
    fn this_builds_engine_string_is_one_parts_reads() {
        assert!(matches!(parts(&super::super::start::engine()), Some((_, Some(_)))));
    }

    /// #35 UX. Ablation: the `mine.cmp(&host)` arms in `refused_protocol`.
    #[test]
    fn a_protocol_mismatch_also_says_whose_copy_to_update() {
        assert_eq!(refused_protocol(7, 6), HOST_OLDER);
        assert_eq!(refused_protocol(6, 7), MINE_OLDER);
    }
}
