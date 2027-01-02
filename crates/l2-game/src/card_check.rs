//! [D] ours, #237: the card's picture read back and held to `Canvas::to_rgba_at`, byte
//! for byte. The game runs it once at start and keeps the processor's path on any difference.

use super::{Card, Shot};
#[cfg(test)]
use super::used;
use l2_view::Canvas;
use pixels::wgpu;

/// `target`'s pixels as RGBA rows.
fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::Texture) -> Option<Vec<u8>> {
    let size = target.size();
    let (w, h) = (size.width as usize, size.height as usize);
    // wgpu::COPY_BYTES_PER_ROW_ALIGNMENT: a copy's rows are padded to it.
    let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("l2_card_read_back"),
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("l2_card_read_back") });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row as u32), rows_per_image: Some(size.height) },
        },
        size,
    );
    queue.submit(Some(encoder.finish()));
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = done.clone();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| flag.store(r.is_ok(), std::sync::atomic::Ordering::SeqCst));
    device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(5)) }).ok()?;
    if !done.load(std::sync::atomic::Ordering::SeqCst) {
        return None;
    }
    let data = buffer.slice(..).get_mapped_range();
    let bgra = matches!(target.format(), wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    let mut out = Vec::with_capacity(w * h * 4);
    for line in data.chunks_exact(row) {
        for px in line[..w * 4].chunks_exact(4) {
            let (r, b) = if bgra { (px[2], px[0]) } else { (px[0], px[2]) };
            out.extend_from_slice(&[r, px[1], b, px[3]]);
        }
    }
    Some(out)
}

fn lcg(seed: &mut u32) -> u8 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 16) as u8
}

/// A frame with all three planes showing, and a palette that holds every byte value.
fn pattern() -> (Canvas, l2_formats::Palette) {
    let mut seed = 0x237;
    let mut c = Canvas::new(48, 32);
    c.enable_sharp();
    c.fine_plane();
    c.pixels.iter_mut().for_each(|p| *p = lcg(&mut seed));
    let s = c.sharp.as_mut().unwrap();
    s.hi.iter_mut().for_each(|p| *p = lcg(&mut seed));
    s.on.iter_mut().for_each(|on| *on = lcg(&mut seed) % 3 == 0);
    let f = c.fine.as_mut().unwrap();
    f.plane.pixels.iter_mut().for_each(|p| *p = lcg(&mut seed));
    f.on.iter_mut().for_each(|on| *on = lcg(&mut seed) % 2 == 0);
    let palette = l2_formats::Palette::from_entries(std::array::from_fn(|i| [i as u8, 255 - i as u8, (i * 7) as u8]));
    (c, palette)
}

type Rects<'a> = &'a [(i32, i32, i32, i32)];

/// #298: new bytes in both planes of [`pattern`]'s frame, in use only in these rectangles.
fn part(c: &mut Canvas, seed: &mut u32, sharp: Rects, fine: Rects) {
    let (s, f) = (c.sharp.as_mut().unwrap(), c.fine.as_mut().unwrap());
    s.hi.iter_mut().chain(&mut f.plane.pixels).for_each(|p| *p = lcg(seed));
    s.on.fill(false);
    f.on.fill(false);
    sharp.iter().for_each(|r| c.sharp_claim(r.0, r.1, r.2, r.3));
    fine.iter().for_each(|r| c.fine_claim(l2_view::canvas::Clip::new(r.0, r.1, r.2, r.3)));
}

/// What the processor's path shows for `shot`: `Machine::present`'s picture.
fn expected(shot: &Shot) -> Vec<u8> {
    let (c, k) = (shot.canvas, shot.k as usize);
    let mut rgba = vec![0u8; c.width * k * c.height * k * 4];
    c.to_rgba_at(shot.palette, k, &mut rgba);
    for line in rgba.chunks_exact_mut(c.width * k * 4) {
        for (x, px) in line.chunks_exact_mut(4).enumerate() {
            if x < shot.shown.0 as usize * k || x >= shot.shown.1 as usize * k {
                px.copy_from_slice(&[0, 0, 0, 0xff]);
            }
        }
    }
    rgba
}

fn shows(card: &mut Card, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, shot: &Shot) -> bool {
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("l2_card_check"),
        size: wgpu::Extent3d {
            width: shot.canvas.width as u32 * shot.k,
            height: shot.canvas.height as u32 * shot.k,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    card.upload(device, queue, shot);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("l2_card_check") });
    card.draw(&mut encoder, &target.create_view(&wgpu::TextureViewDescriptor::default()));
    queue.submit(Some(encoder.finish()));
    read_back(device, queue, &target).is_some_and(|got| got == expected(shot))
}

/// The card, when it shows [`pattern`] as the processor does at every scale tried.
fn agreeing(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Option<Card> {
    let mut card = Card::new(device, format)?;
    let (mut canvas, palette) = pattern();
    let same = (1..=6).all(|k| {
        let shot = Shot { canvas: &canvas, palette: &palette, k, origin: (0, 0), shown: (2, 45) };
        shows(&mut card, device, queue, format, &shot)
    });
    // #298: `pattern` goes up whole; the game's copies can be parts of a plane.
    part(&mut canvas, &mut 0x298, &[(5, 3, 9, 5)], &[(2, 8, 31, 20)]);
    let shot = Shot { canvas: &canvas, palette: &palette, k: 3, origin: (0, 0), shown: (0, 48) };
    let same = same && shows(&mut card, device, queue, format, &shot);
    // #639: a battlefield's plane between scales, its origin off the plane's pixels.
    let same = same && [3, 5].into_iter().all(|k| {
        let mut c = Canvas::new(47, 32);
        c.origin = 5;
        let mut seed = 0x639;
        c.fine_plane_at(l2_view::fine::Ratio::zoomed(k)).pixels.iter_mut().for_each(|p| *p = lcg(&mut seed));
        c.fine_claim_at(l2_view::fine::Ratio::zoomed(k), l2_view::canvas::Clip::new(-3, 2, 40, 30));
        c.fine_plane().pixels.iter_mut().for_each(|p| *p = lcg(&mut seed));
        c.fine_claim(l2_view::canvas::Clip::new(4, 9, 21, 17));
        shows(&mut card, device, queue, format, &Shot { canvas: &c, palette: &palette, k, origin: (0, 0), shown: (0, 47) })
    });
    // C469: small art over the frame and a plane between scales, a torn edge off the frame's pixels.
    let same = same && [2, 3, 4, 5].into_iter().all(|k| {
        let r = l2_view::fine::Ratio::zoomed(k);
        let (mut c, mut seed) = (Canvas::new(47, 32), 0x469);
        c.pixels.iter_mut().for_each(|p| *p = lcg(&mut seed));
        c.fine_plane_at(r).pixels.iter_mut().for_each(|p| *p = lcg(&mut seed));
        c.fine_claim_at(r, l2_view::canvas::Clip::new(3, 2, 40, 30));
        let mut art = Canvas::noting(20, 15);
        for (x, y) in (0..15).flat_map(|y| (0..20).map(move |x| (x, y))) {
            if lcg(&mut seed) % 3 != 0 {
                art.put(x, y, lcg(&mut seed));
            }
        }
        c.small_stamp(r, &art, l2_view::canvas::Clip::new(0, 0, 20, 15), (7, 5));
        shows(&mut card, device, queue, format, &Shot { canvas: &c, palette: &palette, k, origin: (0, 0), shown: (0, 47) })
    });
    same.then_some(card)
}

/// The card's path, when this device shows the pattern right; else why not.
/// A device's refusal lands in the scopes, not in wgpu's handler, which panics.
pub(crate) fn checked(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Result<Card, String> {
    // `window::MAX_W` at `sharp::SCALE`: the widest plane `Card::planes` makes.
    let widest = l2_game::input::window::MAX_W * l2_view::sharp::SCALE as u32;
    if device.limits().max_texture_dimension_2d < widest {
        return Err(format!("textures stop at {}", device.limits().max_texture_dimension_2d));
    }
    let scopes = [wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Internal]
        .map(|f| device.push_error_scope(f));
    let card = agreeing(device, queue, format);
    let mut refused = None;
    for scope in scopes.into_iter().rev() {
        refused = refused.or(pollster::block_on(scope.pop()));
    }
    match (card, refused) {
        (_, Some(e)) => Err(e.to_string()),
        (Some(card), None) => Ok(card),
        (None, None) => Err(format!("{format:?} came back different")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
        println!("card check on {:?}", adapter.get_info());
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
    }

    /// Ablation, run: `to_linear` left out of card.wgsl and the sRGB targets differ.
    #[test]
    fn the_card_shows_what_the_processor_shows() {
        let Some((device, queue)) = device() else {
            l2_testkit::skip!("no graphics adapter");
        };
        use wgpu::TextureFormat as F;
        for format in [F::Rgba8UnormSrgb, F::Bgra8UnormSrgb, F::Rgba8Unorm, F::Bgra8Unorm] {
            assert!(checked(&device, &queue, format).is_ok(), "{format:?}");
        }
        assert!(checked(&device, &queue, F::Rgba16Float).is_err(), "a target it cannot write bytes to");
    }

    /// #298: one card, the blocks in use moving, shrinking and vanishing between frames, and the
    /// planes' bytes new each time. Ablation, run: `x0` or `y0` left out of `write_rect`'s
    /// offset; `min(x0)` or `max(x1)` left out of `used`: the test fails.
    #[test]
    fn the_blocks_in_use_reach_the_card_wherever_they_move() {
        let Some((device, queue)) = device() else {
            l2_testkit::skip!("no graphics adapter");
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut card = Card::new(&device, format).unwrap();
        let (mut c, palette) = pattern();
        let mut seed = 0x298;
        let frames: [(Rects, Rects); 6] = [
            (&[(0, 0, 48, 32)], &[]),
            (&[(5, 3, 9, 5), (2, 7, 31, 8), (40, 30, 48, 32)], &[(0, 0, 48, 32)]),
            (&[(6, 4, 8, 6)], &[(11, 2, 37, 29)]),
            (&[], &[(47, 31, 48, 32)]),
            (&[(0, 0, 1, 1), (47, 31, 48, 32)], &[(0, 9, 3, 10), (30, 20, 33, 21)]),
            (&[], &[]),
        ];
        for (n, (sharp, fine)) in frames.into_iter().enumerate() {
            part(&mut c, &mut seed, sharp, fine);
            let shot = Shot { canvas: &c, palette: &palette, k: 3, origin: (0, 0), shown: (0, 48) };
            assert!(shows(&mut card, &device, &queue, format, &shot), "frame {n}");
        }
    }

    /// #298. Ablation, run: `used` returning the whole plane, or `GAP` one more or one less.
    #[test]
    fn only_the_blocks_in_use_go_up() {
        let mut on = vec![false; 10 * 40];
        assert!(used(&on, 10).is_empty());
        for (x, y) in [(3, 2), (5, 3), (1, 12), (7, 22)] {
            on[y * 10 + x] = true;
        }
        assert_eq!(used(&on, 10), [(1, 2, 6, 13), (7, 22, 8, 23)], "8 unused rows join, 9 split");
    }

    /// #298: `cargo test --release -p l2-game --bin l2-game upload_time -- --ignored --nocapture`.
    #[test]
    #[ignore = "a timing, for a person to read"]
    fn upload_time() {
        let Some((device, queue)) = device() else {
            l2_testkit::skip!("no graphics adapter");
        };
        let mut card = Card::new(&device, wgpu::TextureFormat::Rgba8Unorm).unwrap();
        let mut c = Canvas::new(960, 480);
        c.enable_sharp();
        c.fine_plane();
        let palette = pattern().1;
        for (name, text, field) in [
            ("neither", (0, 0, 0, 0), (0, 0, 0, 0)),
            ("text", (320, 180, 640, 300), (0, 0, 0, 0)),
            ("field", (0, 0, 0, 0), (0, 0, 960, 400)),
            ("text and field", (320, 180, 640, 300), (0, 0, 960, 400)),
            ("text everywhere", (0, 0, 960, 480), (0, 0, 0, 0)),
        ] {
            c.clear(0);
            c.sharp_claim(text.0, text.1, text.2, text.3);
            c.fine_claim(l2_view::canvas::Clip::new(field.0, field.1, field.2, field.3));
            let shot = Shot { canvas: &c, palette: &palette, k: 4, origin: (0, 0), shown: (0, 960) };
            let mut ms: Vec<f64> = (0..400)
                .map(|_| {
                    let t = std::time::Instant::now();
                    card.upload(&device, &queue, &shot);
                    let took = t.elapsed().as_secs_f64() * 1e3;
                    queue.submit(None);
                    device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
                    took
                })
                .collect();
            ms.sort_by(f64::total_cmp);
            println!("{name}: median {:.3} ms, mean {:.3} ms", ms[200], ms.iter().sum::<f64>() / 400.0);
        }
    }
}
