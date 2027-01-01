//! What GitHub's release list offers this copy of the game.

use crate::{Kind, Version};
use serde_json::Value;

/// One download as GitHub's API lists it. `sha256` is GitHub's own digest of the upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version: Version,
    /// The file the game swaps in by itself.
    pub swap: Asset,
    /// The file a player opens by hand when the game may not write to its folder.
    pub by_hand: Asset,
}

/// No download of ours comes near it; it bounds what a wrong answer can write to disk.
const LARGEST: u64 = 200 << 20;

/// The newest release above `have` that carries this system's files. `json` is one release or a
/// list. A candidate, by its tag or GitHub's own mark, counts only for a copy that is one, and a
/// finished version goes before any candidate. An asset without a digest, or from an address not
/// under `downloads`, is no offer.
pub fn newest(json: &str, have: Version, kind: Kind, downloads: &str) -> Option<Offer> {
    let v: Value = serde_json::from_str(json).ok()?;
    let one = std::slice::from_ref(&v);
    let list = v.as_array().map_or(one, |a| a.as_slice());
    list.iter()
        .filter(|r| r["draft"] != true)
        .filter_map(|r| {
            let version = Version::parse(r["tag_name"].as_str()?)?;
            let early = version.is_candidate() || r["prerelease"] == true;
            if version <= have || (early && !have.is_candidate()) {
                return None;
            }
            let assets: Vec<Asset> = r["assets"].as_array()?.iter().filter_map(|a| asset(a, downloads)).collect();
            let find = |end: &str| assets.iter().find(|a| a.name.ends_with(end)).cloned();
            Some((!early, Offer { version, swap: find(kind.swap_file())?, by_hand: find(kind.by_hand_file())? }))
        })
        .max_by_key(|(finished, o)| (*finished, o.version))
        .map(|(_, o)| o)
}

fn asset(a: &Value, downloads: &str) -> Option<Asset> {
    let name = a["name"].as_str()?.to_string();
    let url = a["browser_download_url"].as_str()?.to_string();
    let size = a["size"].as_u64()?;
    let plain = !name.is_empty() && !name.starts_with('.') && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    if !plain || !url.starts_with(downloads) || size > LARGEST {
        return None;
    }
    Some(Asset { name, url, size, sha256: hex(a["digest"].as_str()?.strip_prefix("sha256:")?)? })
}

fn hex(s: &str) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    for (o, pair) in out.iter_mut().zip(s.as_bytes().chunks(2)) {
        *o = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
#[path = "feed_tests.rs"]
mod tests;
