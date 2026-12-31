//! #206: the seeds whose battle has a man walking the same two cells back and forth.
//! `cargo run -p l2-sim --example swap_loop -- [seeds]`; 200 unless given.

#[allow(dead_code)]
#[path = "../tests/swap_loop.rs"]
mod swap_loop;

fn main() {
    let seeds: u64 = std::env::args().nth(1).map_or(200, |s| s.parse().expect("a number of seeds"));
    let mut hits = 0;
    for seed in 1..=seeds {
        let run = swap_loop::longest_back_and_forth(seed, 3_000);
        if run >= 6 {
            hits += 1;
            println!("seed {seed}: one man crossed the same two cells {run} times running");
        }
    }
    println!("{hits} of {seeds} seeds");
}
