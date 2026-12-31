//! `[I]` a model: the session's speed against one-way latency, before and after #26, as a table.
//! `cargo run -p l2-net --example latency`. The network is `tests/latency.rs`'s, which asserts on it.

#[allow(dead_code)]
#[path = "../tests/latency.rs"]
mod model;

use model::run;

fn main() {
    println!("seats  one-way  jitter   before    after  delay  idle  uneven");
    for seats in [2, 5] {
        for one_way in [0, 8, 16, 24, 32, 50, 75, 100, 150] {
            for jitter in [0, 10] {
                let b = run(seats, one_way, jitter, 60, false);
                let a = run(seats, one_way, jitter, 60, true);
                println!(
                    "{seats:>5}  {one_way:>4} ms  {jitter:>3} ms  {:>6.0}%  {:>6.0}%  {:>5}  {:>3.0}%  {:>5.0}%",
                    b.speed * 100.0,
                    a.speed * 100.0,
                    a.delay,
                    a.idle * 100.0,
                    a.uneven * 100.0
                );
            }
        }
    }
}
