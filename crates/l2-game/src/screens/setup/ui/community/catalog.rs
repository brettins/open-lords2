//! Read-only Lord Editor v1 client. No cookies, file names or destination URLs
//! from the catalogue. A preview never requests the counted map download.
use std::io::Cursor;

use l2_formats::{l2map::BINARY_LEN, maps::Plane, L2Map, Palette};
use serde::Deserialize;

const BASE: &str = "https://lord-editor.200.work/api/v1/maps";
pub(super) const PAGE: usize = 50;
pub(super) const WIDTH: usize = 132;
pub(super) const HEIGHT: usize = 124;
const MAP_LIMIT: usize = 256 * 1024;

#[derive(Deserialize)]
pub(super) struct Author {
    pub name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Entry {
    pub slug: String,
    pub title: String,
    pub author: Author,
    pub players: u8,
    pub counties: u8,
    pub description: String,
    pub downloads: u64,
    pub size_bytes: Option<usize>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Catalogue {
    pub maps: Vec<Entry>,
    pub next_offset: Option<usize>,
}

pub(super) enum Request {
    List(usize),
    Preview(String, Box<Palette>),
    Download(String, Option<usize>),
}

pub(super) enum Reply {
    Listed(Catalogue),
    Preview(Vec<u8>),
    Downloaded(String, Vec<u8>),
}

fn valid_slug(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && !s.starts_with('-')
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn label(s: &mut String, max: usize) {
    *s = s
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .map(|c| if c.is_control() || c as u32 > 255 { '?' } else { c })
        .collect();
}

fn catalogue(bytes: &[u8], offset: usize) -> Option<Catalogue> {
    let mut list: Catalogue = serde_json::from_slice(bytes).ok()?;
    if list.maps.len() > PAGE
        || list
            .next_offset
            .is_some_and(|n| list.maps.len() != PAGE || offset.checked_add(PAGE) != Some(n) || n > 999_999_999)
    {
        return None;
    }
    for m in &mut list.maps {
        if !valid_slug(&m.slug) || !(1..=16).contains(&m.counties) || !(1..=5).contains(&m.players) {
            return None;
        }
        label(&mut m.title, 80);
        label(&mut m.author.name, 64);
        label(&mut m.description, 1200);
        if m.title.is_empty() {
            m.title.clone_from(&m.slug);
        }
    }
    Some(list)
}

// The local importer also accepts older partial files. The website always
// supplies the complete tail (title, outside, 16 counties) and a county raster.
fn valid_map(bytes: &[u8], size: Option<usize>) -> bool {
    if bytes.len() > MAP_LIMIT || size.is_some_and(|n| n != bytes.len()) {
        return false;
    }
    let Ok(map) = L2Map::parse(bytes) else { return false };
    let mut strings = bytes[BINARY_LEN..].split_inclusive(|&b| b == 0);
    (0..18).all(|_| {
        strings
            .next()
            .is_some_and(|s| s.last() == Some(&0) && s.len() <= 256 && s[..s.len() - 1].iter().all(|&b| b >= 32))
    }) && !map.name.trim().is_empty()
        && map.slot().county_count() > 0
        && map.slot().plane(Plane::County).iter().all(|&id| id <= 16 || id == 32)
        && map.minimap_counties.iter().all(|&id| id <= 16)
}

fn preview(bytes: &[u8], palette: &Palette) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(png::Limits { bytes: 2 * 1024 * 1024 });
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    if (info.width, info.height) != (WIDTH as u32, HEIGHT as u32) || info.animation_control.is_some() {
        return None;
    }
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    let channels = frame.color_type.samples();
    Some(
        pixels[..frame.buffer_size()]
            .chunks_exact(channels)
            .map(|px| {
                let rgb = if channels < 3 { [px[0]; 3] } else { [px[0], px[1], px[2]] };
                l2_view::ink::nearest(palette, rgb)
            })
            .collect(),
    )
}

fn get(path: &str, limit: usize) -> Option<Vec<u8>> {
    l2_update::get_bounded(&format!("{BASE}{path}"), limit)
}

impl Request {
    pub fn fetch(self) -> Option<Reply> {
        self.fetch_with(get)
    }

    pub(super) fn fetch_with(self, read: impl FnOnce(&str, usize) -> Option<Vec<u8>>) -> Option<Reply> {
        match self {
            Self::List(offset) => {
                let bytes = read(&format!("?offset={offset}"), 2 * 1024 * 1024)?;
                Some(Reply::Listed(catalogue(&bytes, offset)?))
            }
            Self::Preview(slug, palette) if valid_slug(&slug) => {
                let bytes = read(&format!("/{slug}/preview"), 512 * 1024)?;
                Some(Reply::Preview(preview(&bytes, &palette)?))
            }
            Self::Download(slug, size) if valid_slug(&slug) => {
                let bytes = read(&format!("/{slug}/download"), MAP_LIMIT)?;
                valid_map(&bytes, size).then_some(Reply::Downloaded(slug, bytes))
            }
            _ => None,
        }
    }
}
