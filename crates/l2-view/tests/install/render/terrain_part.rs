#![allow(unused_imports)]
use super::*;
use super::battle_part::*;
use super::ui::*;
use super::sprites::*;
use super::*;
use super::corpus::*;
use super::oracle::*;
use std::{fs, path::{Path, PathBuf}};
use l2_sim::runner::{self as battle, BattleRunner};
use l2_sim::terrain;
use l2_sim::{Troop, SIDE_A, SIDE_B};
use l2_view::campaign;
use l2_view::canvas::Canvas;
use l2_view::chrome;
use l2_view::figures::{self, Anim, Colour};
use l2_view::scene::{self, BattleAssets, Camera};
use l2_view::sheet::Sheet;

#[test]
fn every_shipped_battlefield_asks_only_for_tiles_that_exist() {
    let Some(dir) = asset_dir() else {
        l2_testkit::skip!("LORDS2_DIR not set - skipping");
    };
    let Some(skr) = read(&dir, "USER.SKR") else {
        l2_testkit::skip!("USER.SKR not present - skipping");
    };
    let tiles = Sheet::new(read(&dir, scene::TILESET).expect(scene::TILESET)).unwrap();
    assert_eq!(tiles.frame_count(), 252, "T32_bat1.pl8 should hold 252 frames");

    let skr = l2_formats::Skr::parse(&skr).expect("USER.SKR parses");
    let mut cells = 0usize;
    for map in 0..skr.map_count() {
        let field = terrain::build(skr.terrain(map).unwrap(), 1);
        for c in &field.cells {
            assert!(
                tiles.frame(c.gfx as usize).is_some(),
                "map {map}: graphic {} is not a frame of the tileset",
                c.gfx
            );
            cells += 1;
        }
        assert_ne!(field.home_side0, (0, 0), "map {map} lost its 0x04 marker");
        assert_ne!(field.home_side4, (0, 0), "map {map} lost its 0x0F marker");
    }
    assert_eq!(cells, 20 * 6400);
    eprintln!("battlefields: {cells} cells across 20 maps, every tile present");
}

#[test]
fn the_sample_battlefield_renders_with_no_holes() {
    let Some(dir) = asset_dir() else {
        l2_testkit::skip!("LORDS2_DIR not set - skipping");
    };
    let Some(skr) = read(&dir, "USER.SKR") else {
        l2_testkit::skip!("USER.SKR not present - skipping");
    };
    let tiles = Sheet::new(read(&dir, scene::TILESET).expect(scene::TILESET)).unwrap();
    let skr = l2_formats::Skr::parse(&skr).unwrap();
    let field = terrain::build(skr.terrain(0).unwrap(), 1);

    let ids = terrain::build_with_ids(skr.terrain(0).unwrap(), 1);
    let water = ids.cells.iter().filter(|c| c.terrain == terrain::id::WATER).count();
    let wood = ids.cells.iter().filter(|c| c.terrain == terrain::id::WOODLAND).count();
    assert!(water > 100, "map 0 should be mostly river; found {water} water cells");
    assert!(wood > 0, "map 0 should have woodland");

    let mut canvas = Canvas::screen();
    for cam_y in (0..terrain::DIM - scene::VIEW_ROWS).step_by(7) {
        for cam_x in (0..terrain::DIM - scene::VIEW_COLS).step_by(7) {
            canvas.clear(0);
            let cam = Camera { x: cam_x, y: cam_y, ..Default::default() };
            scene::draw_terrain(&mut canvas, &field, &tiles, None, cam);
            for row in 0..scene::VIEW_ROWS as i32 * scene::TILE {
                for col in 0..scene::VIEW_COLS as i32 * scene::TILE {
                    let y = (scene::ORIGIN_Y + row) as usize;
                    let x = (scene::ORIGIN_X + col) as usize;
                    assert_ne!(
                        canvas.at(x, y),
                        0,
                        "hole at screen ({x}, {y}) with the camera at ({cam_x}, {cam_y})"
                    );
                }
            }
        }
    }
    assert_eq!(canvas.at(0, 0), 0, "the strip above the viewport should be untouched");
    assert_eq!(canvas.at(600, 300), 0, "the panel area should be untouched");
}


/// #213, #270, C305. Ablation, run: `foot` 0 leaves line 479 empty at 853; `placed` as `self` leaves column 0 empty at the west limit; dropping `x + TILE > w.right` from `draw_terrain` spills terrain into the panel.
#[test]
fn a_wide_battlefield_has_no_hole_at_the_frames_west_edge_or_last_line() {
    let Some(dir) = asset_dir() else {
        l2_testkit::skip!("LORDS2_DIR not set - skipping");
    };
    let Some(skr) = read(&dir, "USER.SKR") else {
        l2_testkit::skip!("USER.SKR not present - skipping");
    };
    let tiles = Sheet::new(read(&dir, scene::TILESET).expect(scene::TILESET)).unwrap();
    let field = terrain::build(l2_formats::Skr::parse(&skr).unwrap().terrain(0).unwrap(), 1);
    let w = scene::Wide::of(853);
    let mut canvas = Canvas::new(853, 480);
    for (cx, cy, west) in [(-99, 30, true), (999, 30, false), (-99, 999, true)] {
        canvas.clear(0);
        canvas.origin = -w.left;
        let cam = w.camera(cx, cy);
        scene::draw_terrain(&mut canvas, &field, &tiles, None, cam);
        let (bottom, south) = (canvas.height as i32, cam.y as i32 + cam.wide.last_row() == terrain::DIM as i32 - 1);
        for y in cam.wide.clip().y0..if south { cam.wide.y(cam.wide.last_row() + 1) } else { bottom } {
            canvas.origin = 0;
            for x in (693..724).step_by(6) {
                assert_eq!(canvas.at(x, y as usize), 0, "terrain in the panel at ({x}, {y}), camera ({cx}, {cy})");
            }
            for x in [0usize, 1, 300, 692] {
                assert_ne!(canvas.at(x, y as usize), 0, "hole at ({x}, {y}), camera ({cx}, {cy}), west {west}");
            }
        }
    }
}
