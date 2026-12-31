//! Our side of the trace differ for `tools/oracle/trace-diff.js`: plays each scenario of
//! `tools/oracle/scenarios/` and writes `<name>.ours.jsonl`. C246. Minutes of frames.
//! `L2_TRACE_OUT=<dir> cargo run --release -p l2-game --example trace -- [scenario ...]`

#[allow(dead_code)]
#[path = "../tests/trace/main.rs"]
mod trace;

const SCENARIOS: [&str; 7] =
    ["launch", "newgame-original", "newgame-new", "zoom-map", "endturn-england", "endturn-year", "raise-army"];

fn main() {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let names = if asked.is_empty() { SCENARIOS.map(String::from).to_vec() } else { asked };
    for name in names {
        let Some((records, out)) = trace::trace_scenario(&name) else {
            eprintln!("no game install");
            std::process::exit(1);
        };
        let failed = records.iter().find(|r| r.kind == "failed").map(|r| r.to_json());
        eprintln!("{name}: {} records -> {} {failed:?}", records.len(), out.display());
    }
}
