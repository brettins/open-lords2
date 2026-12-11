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

/// `[I]` a higher save `VERSION` is the newer build: it only rises on `main`; and a
/// build with no save numbers predates them.
fn newer(mine: &str, host: &str) -> Option<Ordering> {
    let (mr, ms) = parts(mine)?;
    let (hr, hs) = parts(host)?;
    if mr != hr {
        return None;
    }
    match (ms, hs) {
        (Some(_), None) => Some(Ordering::Greater),
        (None, Some(_)) => Some(Ordering::Less),
        (None, None) => None,
        (Some((mk, mg)), Some((hk, hg))) => match (mk.cmp(&hk), mg.cmp(&hg)) {
            (Ordering::Greater, Ordering::Less) | (Ordering::Less, Ordering::Greater) => None,
            (a, b) => Some(a.then(b)),
        },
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

/// `[D]` #35 UX: as [`refused_build`], for `Mismatch::Protocol`.
pub fn refused_protocol(mine: u16, host: u16) -> String {
    let lead = match mine.cmp(&host) {
        Ordering::Greater => HOST_OLDER,
        Ordering::Less => MINE_OLDER,
        Ordering::Equal => DIFFERENT,
    };
    lead.to_string()
}

/// `[D]` #153: as [`refused_build`], for `Mismatch::Quirks`; three entries, then a count.
pub fn refused_fixes(host: l2_net::Quirks, mine: l2_net::Quirks) -> String {
    let differ: Vec<&str> =
        l2_net::Quirk::ALL.iter().filter(|q| host.is_fixed(**q) != mine.is_fixed(**q)).map(|q| q.entry()).collect();
    let mut list = differ.iter().take(3).copied().collect::<Vec<_>>().join(", ");
    if differ.len() > 3 {
        list += &format!(" and {} more", differ.len() - 3);
    }
    let lead = "The host fixes different original bugs: you both need the same fixes.";
    if differ.is_empty() {
        return lead.to_string();
    }
    format!("{lead} ({list}.)")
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
        assert_eq!(release, format!("{DIFFERENT} (Yours 0.3.0, host's 0.2.0.)"));
        let pre35 = refused_build(new, "lords2 0.2.0");
        assert_eq!(pre35, format!("{HOST_OLDER} (Yours 37.12, host's none.)"));
        let unparsed = refused_build(new, "something else");
        assert_eq!(unparsed, format!("{DIFFERENT} (Yours 0.2.0, host's something else.)"));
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
