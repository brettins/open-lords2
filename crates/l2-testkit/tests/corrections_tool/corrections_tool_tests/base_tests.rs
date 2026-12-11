use super::*;

const OTHER: &str = "// Per docs/decisions.md C1 the first one holds.\n";

/// A committed tree, then C2 renumbered to C3 with a new C2 written in its place.
fn renumbered(name: &str) -> Option<Tree> {
    let tree = Tree::new(name)?;
    if !tree.git(&["init", "-q"]).status.success() {
        return None;
    }
    tree.write("crates/x/src/other.rs", OTHER);
    tree.commit_all("base");
    let log = tree.text("docs/decisions.md").replace(
        "**C2 — The second correction, which cites C1.**",
        "**C2 — A new correction.**\n\n**C3 — The second correction, which cites C1.**",
    );
    tree.write("docs/decisions.md", log);
    Some(tree)
}

/// #93, rule 5. Ablation: `findBehind` returning [] passes lib.rs still citing C2.
#[test]
fn a_citation_left_on_a_renumbered_entry_fails_against_the_base() {
    let Some(tree) = renumbered("behind") else { l2_testkit::skip!("no node or no git") };
    let out = tree.run(&["--check", "--base", "HEAD"]);
    assert!(!out.status.success(), "--check passed lib.rs citing C2 after the entry moved to C3");
    assert!(err(&out).contains("crates/x/src/lib.rs:1  cites C2") && err(&out).contains("now C3"), "{}", err(&out));
    assert!(tree.run(&["--check"]).status.success(), "without --base the rule does not run");
}

/// #93, rule 3. Ablation: `findDragged` returning [] passes other.rs dragged to C3.
#[test]
fn a_citation_dragged_by_a_renumber_fails_and_one_that_followed_passes() {
    let Some(tree) = renumbered("dragged") else { l2_testkit::skip!("no node or no git") };
    tree.write("crates/x/src/lib.rs", SOURCE.replace("C2", "C3"));
    let out = tree.run(&["--check", "--base", "HEAD"]);
    assert!(out.status.success(), "lib.rs followed its entry to C3:\n{}", err(&out));
    tree.write("crates/x/src/other.rs", OTHER.replace("C1", "C3"));
    let out = tree.run(&["--check", "--base", "HEAD"]);
    assert!(!out.status.success(), "--check passed other.rs dragged from C1 to C3");
    let e = err(&out);
    assert!(e.contains("other.rs:1  cites C3") && e.contains("cited C1") && !e.contains("lib.rs"), "{e}");
}

/// #93: a reworded citing line, or a citation fixed outside a renumber, needs no
/// regenerated file. Ablation: dropping the `renumbered` gate in `findDragged`.
#[test]
fn rewording_or_retargeting_without_a_renumber_passes() {
    let Some(tree) = Tree::new("reword") else { l2_testkit::skip!("no node") };
    if !tree.git(&["init", "-q"]).status.success() {
        l2_testkit::skip!("git init failed");
    }
    tree.commit_all("base");
    tree.write("crates/x/src/lib.rs", "// The rule in docs/decisions.md C2 says otherwise.\npub fn f() {}\n");
    let out = tree.run(&["--check", "--base", "HEAD"]);
    assert!(out.status.success(), "a reworded line:\n{}", err(&out));
    tree.write("crates/x/src/lib.rs", SOURCE.replace("C2", "C1"));
    let out = tree.run(&["--check", "--base", "HEAD"]);
    assert!(out.status.success(), "a citation fixed from C2 to C1:\n{}", err(&out));
}
