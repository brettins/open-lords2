//! A save as an older `l2_game::save::VERSION` wrote it.

use l2_game::save;
use l2_net::canonical::Canonical;

/// `bytes` under `version`, its prefix without the last `cut` bytes.
pub fn as_version(bytes: &[u8], version: u32, cut: usize) -> Vec<u8> {
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let prefix = word(12);
    let body = &bytes[save::HEADER_LEN..bytes.len() - 8];
    let mut old = bytes[..save::HEADER_LEN].to_vec();
    old[8..12].copy_from_slice(&version.to_le_bytes());
    old[12..16].copy_from_slice(&((prefix - cut) as u32).to_le_bytes());
    old.extend_from_slice(&body[..prefix - cut]);
    old.extend_from_slice(&body[prefix..]);
    let mut hash = Canonical::hashing();
    hash.raw(&old[save::HEADER_LEN..]);
    old.extend_from_slice(&hash.finish().hash.to_le_bytes());
    old
}
