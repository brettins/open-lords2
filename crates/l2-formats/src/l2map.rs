//! `.l2map`: one community map — `docs/formats/l2map.md`. [V] 21 files, 2026-11-28.
//!
//! ```text
//! 0x00000  one L2_maps.dat slot              32,961 bytes
//! 0x080C1  the slot's quarter of mapNN.pl8   49,345 bytes, five raw frames
//! 0x140C2  18 NUL-terminated strings         map, county 0, counties 1..16
//! ```

use crate::maps::{MapSet, MapSlot, SLOT_LEN};
use crate::{Error, Result};

pub const QUARTER_LEN: usize = 49_345;
pub const BINARY_LEN: usize = SLOT_LEN + QUARTER_LEN;
pub const RASTER_LEN: usize = 128 * 128;
pub const NAMED_COUNTIES: usize = 16;

pub struct L2Map {
    slot: Vec<u8>,
    pub minimap_counties: Vec<u8>,
    pub minimap_shades: Vec<u8>,
    pub name: String,
    /// County 0: `L2.eng` group 100 at `slot * 20`.
    pub outside: String,
    pub counties: [String; NAMED_COUNTIES],
}

impl L2Map {
    pub fn parse(bytes: &[u8]) -> Result<L2Map> {
        if bytes.len() < BINARY_LEN {
            return Err(Error::Truncated { needed: BINARY_LEN, have: bytes.len() });
        }
        let quarter = &bytes[SLOT_LEN..BINARY_LEN];
        let mut strings = bytes[BINARY_LEN..].split(|&b| b == 0).map(latin1);
        let mut next = || strings.next().unwrap_or_default();
        let name = next();
        let outside = next();
        let counties = std::array::from_fn(|_| next());
        Ok(L2Map {
            slot: bytes[..SLOT_LEN].to_vec(),
            minimap_counties: quarter[..RASTER_LEN].to_vec(),
            minimap_shades: quarter[RASTER_LEN..2 * RASTER_LEN].to_vec(),
            name,
            outside,
            counties,
        })
    }

    pub fn slot_bytes(&self) -> &[u8] {
        &self.slot
    }

    pub fn slot(&self) -> MapSlot<'_> {
        MapSet::parse(&self.slot).and_then(|s| s.slot(0)).expect("one whole slot")
    }
}

/// #100: the inverse of [`L2Map::parse`]; a char past `0xFF` becomes `?`.
pub fn build(slot: &[u8], quarter: &[u8], strings: &[String]) -> Vec<u8> {
    let mut b = Vec::with_capacity(BINARY_LEN + strings.len() * 16);
    b.extend_from_slice(&slot[..SLOT_LEN]);
    b.extend_from_slice(&quarter[..QUARTER_LEN]);
    for s in strings {
        b.extend(s.chars().map(|c| u8::try_from(c).unwrap_or(b'?')));
        b.push(0);
    }
    b
}

/// `L2.eng`'s bytes are drawn by glyph index, one char per byte (`shell::eng`).
pub fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| char::from(c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(strings: &[&str]) -> Vec<u8> {
        let mut b = vec![0u8; BINARY_LEN];
        b[SLOT_LEN] = 7;
        b[SLOT_LEN + RASTER_LEN] = 63;
        for s in strings {
            b.extend_from_slice(s.as_bytes());
            b.push(0);
        }
        b
    }

    #[test]
    fn the_strings_follow_the_binary_part_in_order() {
        let mut names = vec!["Venice", "Laguna"];
        let counties: Vec<String> = (1..=16).map(|n| format!("C{n}")).collect();
        names.extend(counties.iter().map(String::as_str));
        let m = L2Map::parse(&file(&names)).unwrap();
        assert_eq!((m.name.as_str(), m.outside.as_str()), ("Venice", "Laguna"));
        assert_eq!(m.counties[0], "C1");
        assert_eq!(m.counties[15], "C16");
        assert_eq!((m.minimap_counties[0], m.minimap_shades[0]), (7, 63));
        assert_eq!(m.slot_bytes().len(), SLOT_LEN);
    }

    #[test]
    fn missing_strings_read_as_empty_and_a_short_file_is_refused() {
        let m = L2Map::parse(&file(&["Only a name"])).unwrap();
        assert_eq!(m.outside, "");
        assert_eq!(m.counties[15], "");
        assert_eq!(
            L2Map::parse(&[0u8; 100]).err(),
            Some(Error::Truncated { needed: BINARY_LEN, have: 100 })
        );
    }

    #[test]
    fn a_high_byte_is_one_char() {
        let m = L2Map::parse(&file(&["S\u{e3}o"])).unwrap();
        assert_eq!(m.name.chars().count(), 4, "UTF-8 bytes are read one char each");
    }

    #[test]
    fn build_writes_what_parse_reads() {
        let mut names = vec!["Venice".to_string(), "Laguna".to_string(), "Murano\u{e9}".to_string()];
        names.extend((2..=16).map(|n| format!("C{n}")));
        let source = file(&names.iter().map(String::as_str).collect::<Vec<_>>());
        let built = build(&source[..SLOT_LEN], &source[SLOT_LEN..BINARY_LEN], &names);
        assert_eq!(built[..BINARY_LEN], source[..BINARY_LEN]);
        let m = L2Map::parse(&built).unwrap();
        assert_eq!((m.name.as_str(), m.counties[0].as_str()), ("Venice", "Murano\u{e9}"));
        assert_eq!(m.counties[15], "C16");
        assert_eq!(build(&built[..SLOT_LEN], &built[SLOT_LEN..BINARY_LEN], &["\u{263A}".into()])[BINARY_LEN], b'?');
    }
}
