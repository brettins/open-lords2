//! #298: how long the graphics card takes to receive a 4K frame's planes, as a table.
//! `cargo run --release -p l2-game --example card_upload`

#[allow(dead_code)]
#[path = "../src/card.rs"]
mod card;

use card::{Card, Shot};
use l2_view::{canvas::Clip, Canvas};
use pixels::wgpu;

fn main() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("no graphics adapter");
        std::process::exit(1);
    };
    println!("{:?}", adapter.get_info());
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("a device");
    let mut card = Card::new(&device, wgpu::TextureFormat::Rgba8Unorm).unwrap();
    let mut c = Canvas::new(960, 480);
    c.enable_sharp();
    c.fine_plane();
    let palette = card::check::pattern().1;
    for (name, text, field) in [
        ("neither", (0, 0, 0, 0), (0, 0, 0, 0)),
        ("text", (320, 180, 640, 300), (0, 0, 0, 0)),
        ("field", (0, 0, 0, 0), (0, 0, 960, 400)),
        ("text and field", (320, 180, 640, 300), (0, 0, 960, 400)),
        ("text everywhere", (0, 0, 960, 480), (0, 0, 0, 0)),
    ] {
        c.clear(0);
        c.sharp_claim(text.0, text.1, text.2, text.3);
        c.fine_claim(Clip::new(field.0, field.1, field.2, field.3));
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
