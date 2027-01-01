use super::*;
use crate::fine::Ratio;

/// The rule before #232, one pixel at a time: what the rows must equal.
impl Canvas {
    fn blit_per_pixel(&mut self, frame: &DecodedFrame, ox: i32, oy: i32, mask: bool, mut tags: Option<(&mut Tags, u8)>, clip: Clip) {
        let (fw, fh) = (frame.width as i32, frame.height as i32);
        for y in 0..fh {
            let (ly, cy) = (oy + y, oy + y + self.origin_y);
            if cy < 0 || cy >= self.height as i32 || ly < clip.y0 || ly >= clip.y1 {
                continue;
            }
            for x in 0..fw {
                let lx = ox + x;
                let cx = lx + self.origin;
                if cx < 0 || cx >= self.width as i32 || lx < clip.x0 || lx >= clip.x1 {
                    continue;
                }
                let src = (y * fw + x) as usize;
                if mask && !frame.opaque[src] {
                    continue;
                }
                self.pixels[cy as usize * self.width + cx as usize] = frame.indices[src];
                self.touch(cy as usize * self.width + cx as usize);
                if let Some((tags, id)) = tags.as_mut() {
                    let (tw, th) = (tags.width, tags.height);
                    let tx = lx + tags.origin;
                    if tx >= 0 && (tx as usize) < tw && (cy as usize) < th {
                        tags.ids[cy as usize * tw + tx as usize] = *id;
                    }
                }
            }
        }
    }
}

fn lcg(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *seed >> 8
}

/// Ablations, run: `x1` without `clip.x1` paints past the clip and the canvases differ; C473, `touch_masked`
/// without its `field` leaves that plane over the figure.
#[test]
fn a_blit_by_rows_writes_what_the_per_pixel_blit_wrote() {
    let mut seed = 0x232;
    for case in 0..4000 {
        let mut r = |n: u32| (lcg(&mut seed) % n) as i32;
        let (fw, fh) = (1 + r(9) as u16, 1 + r(9) as u16);
        let n = fw as usize * fh as usize;
        let indices: Vec<u8> = (0..n).map(|_| r(4) as u8).collect();
        let frame = DecodedFrame { width: fw, height: fh, opaque: indices.iter().map(|&i| i != 0).collect(), indices };
        let mut a = Canvas::new(12, 10);
        a.clear(9);
        (a.origin, a.origin_y) = (r(5) - 1, r(4) - 1);
        if r(2) == 0 {
            a.enable_sharp();
            a.sharp.as_mut().unwrap().on.fill(true);
        }
        if r(2) == 0 {
            a.fine_plane();
            a.fine.as_mut().unwrap().on.fill(true);
        }
        if r(2) == 0 {
            a.fine_plane_at(Ratio::zoomed(3));
            a.field.as_mut().unwrap().on.fill(true);
        }
        let mut b = a.clone();
        let (mut ta, mut tb) = (Tags::new(10, 8), Tags::new(10, 8));
        (ta.origin, tb.origin) = (a.origin, a.origin);
        let (ox, oy, mask, tagged) = (r(24) - 8, r(22) - 8, r(2) == 0, r(2) == 0);
        let clip = if r(2) == 0 { Clip::WHOLE } else { Clip::new(r(8) - 2, r(8) - 2, r(14), r(12)) };
        a.blit_full(&frame, ox, oy, mask, tagged.then_some((&mut ta, 5)), clip);
        b.blit_per_pixel(&frame, ox, oy, mask, tagged.then_some((&mut tb, 5)), clip);
        assert!(a == b, "case {case}: {fw}x{fh} at ({ox}, {oy}), mask {mask}, {clip:?}");
        assert_eq!(ta.ids, tb.ids, "case {case}: tags");
    }
}

/// C282. Ablate `x + self.origin` in `remap_rect`: a wide frame's box lands left of its page.
#[test]
fn a_remapped_box_starts_at_the_canvas_origin() {
    let mut c = Canvas::new(12, 10);
    c.clear(1);
    (c.origin, c.origin_y) = (5, 2);
    let mut table = [0u8; 256];
    table[1] = 7;
    c.remap_rect(&table, 1, 1, 3, 2);
    let mut want = c.clone();
    want.clear(1);
    want.fill_rect(1, 1, 3, 2, 7);
    assert!(c == want);
}
