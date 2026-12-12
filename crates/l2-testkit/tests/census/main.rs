//! The install-gated tests, counted from the tree on every run (#231): no stored record.
//! CI prints what a pull request adds or removes against its base (`.github/workflows/ci.yml`).

mod scanner;
use scanner::*;
mod assertions;

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Gate {
    England,
    Fixture,
    Saves,
    Executable,
    Install,
    Other,
}

impl Gate {
    fn name(self) -> &'static str {
        match self {
            Gate::England => "england",
            Gate::Fixture => "fixture",
            Gate::Saves => "saves",
            Gate::Executable => "executable",
            Gate::Install => "install",
            Gate::Other => "other",
        }
    }

    fn satisfied(self) -> Option<bool> {
        match self {
            Gate::England => {
                Some(matches!(l2_testkit::england_turn1(), l2_testkit::FixtureState::Ready(_)))
            }
            Gate::Fixture => Some(l2_testkit::fixtures_dir().is_some()),
            Gate::Saves => Some(!l2_testkit::every_available_save().is_empty()),
            Gate::Executable => Some(l2_testkit::executable().is_some()),
            Gate::Install => Some(l2_testkit::install_dir().is_some()),
            Gate::Other => None,
        }
    }
}


const NEEDLES: &[(&str, Gate)] = &[
    ("england!(", Gate::England),
    ("england_turn1(", Gate::England),
    ("fixture!(", Gate::Fixture),
    ("fixture_save(", Gate::Fixture),
    ("fixtures_dir(", Gate::Fixture),
    ("saves!(", Gate::Saves),
    ("every_available_save(", Gate::Saves),
    ("executable!(", Gate::Executable),
    ("l2_testkit::executable(", Gate::Executable),
    ("install!(", Gate::Install),
    ("install_dir(", Gate::Install),
    ("read_install(", Gate::Install),
    ("l2_testkit::skip!(", Gate::Other),
];

type Found = BTreeMap<(String, &'static str), usize>;

fn render(found: &Found) -> String {
    found.iter().map(|((file, gate), n)| format!("{file} {gate} {n}\n")).collect()
}

/// Ablation: empty `NEEDLES` and the scan finds nothing.
#[test]
fn the_install_gated_tests_are_counted_from_the_tree() {
    let found = scan();
    let total: usize = found.values().sum();
    eprint!("{}", render(&found));
    eprintln!("gate census: {total} install-gated tests, {} entries", found.len());
    assert!(total > 0, "the scan found no gated test under {}", repo_root().display());
}
