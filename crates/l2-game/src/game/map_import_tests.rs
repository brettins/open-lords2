use super::*;
use l2_formats::l2map::BINARY_LEN;

fn l2map(name: &str, mark: u8) -> Vec<u8> {
    let mut b = vec![0u8; BINARY_LEN];
    b[0] = mark;
    for s in [name, "Outside", "North"] {
        b.extend_from_slice(s.as_bytes());
        b.push(0);
    }
    b
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("l2-import-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("picked")).unwrap();
    d
}

fn put(dir: &Path, file: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.join("picked").join(file);
    std::fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn a_picked_map_is_stored_loaded_and_selected() {
    let d = scratch("one");
    let mut assets = Assets::placeholder();
    let picked = [put(&d, "Venice.l2map", &l2map("Venice", 1)), put(&d, "austria.l2map", &l2map("Austria", 2))];
    let r = import(&mut assets, &picked, &d.join("maps"));
    assert!(r.refused.is_empty(), "{:?}", r.refused);
    assert_eq!(r.imported, vec![("Austria".into(), "austria.l2map".into()), ("Venice".into(), "Venice.l2map".into())]);
    assert_eq!(r.first_slot, Some(custom_maps::FIRST_CUSTOM_SLOT));
    let kept: Vec<String> = custom_maps::read_dir(&d.join("maps")).into_iter().map(|(f, _)| f).collect();
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert!(kept.contains(&"Venice.l2map".to_string()));
}

#[test]
fn each_refused_file_is_named_with_its_reason() {
    let d = scratch("refused");
    let mut assets = Assets::placeholder();
    import(&mut assets, &[put(&d, "Venice.l2map", &l2map("Venice", 1))], &d.join("maps"));
    let picked = [
        put(&d, "copy of Venice.l2map", &l2map("Venice", 1)),
        put(&d, "Lords2MapPackUpdated.rar", b"Rar!"),
        put(&d, "short.l2map", &[1, 2, 3]),
        put(&d, "blank.l2map", &l2map("Blank", 0)),
        put(&d, "L2_maps.dat", &[0u8; 64]),
        d.join("picked").join("gone.l2map"),
    ];
    let r = import(&mut assets, &picked, &d.join("maps"));
    assert!(r.imported.is_empty());
    assert_eq!(r.first_slot, Some(assets.custom_maps()[0].slot), "the copy already there is selected");
    let got: Vec<(&str, Reason)> = r.refused.iter().map(|(f, why)| (f.as_str(), *why)).collect();
    assert_eq!(
        got,
        vec![
            ("Lords2MapPackUpdated.rar", Reason::Archive),
            ("short.l2map", Reason::NotAMap),
            ("blank.l2map", Reason::NotAMap),
            ("L2_maps.dat", Reason::PackIncomplete),
            ("gone.l2map", Reason::Unreadable),
            ("copy of Venice.l2map", Reason::Duplicate),
        ]
    );
    assert_eq!(r.advice().len(), 2, "one line each for the archive and the pack");
    assert_eq!(assets.custom_maps().len(), 1);
}

#[test]
fn the_mailbox_is_answered_once() {
    let mut assets = Assets::placeholder();
    let mut mailbox = Mailbox::default();
    service(&mut mailbox, &mut assets);
    assert_eq!(mailbox, Mailbox::default(), "nothing picked, nothing done");
}

#[test]
fn one_map_picked_twice_is_repeated_and_past_the_limit_is_full() {
    let d = scratch("limit");
    let mut assets = Assets::placeholder();
    let many: Vec<(String, Vec<u8>)> =
        (0..custom_maps::MAX_CUSTOM - 1).map(|i| (format!("m{i}.l2map"), l2map(&format!("M{i}"), (i % 250 + 1) as u8))).collect();
    let many: Vec<_> = many.into_iter().enumerate().map(|(i, (f, mut b))| { b[1] = (i / 250) as u8; b[2] = i as u8; (f, b) }).collect();
    assert!(assets.add_custom_maps(many).is_empty());
    let picked = [
        put(&d, "a.l2map", &l2map("A", 1)),
        put(&d, "a copy.l2map", &l2map("A", 1)),
        put(&d, "b.l2map", &l2map("B", 2)),
    ];
    let r = import(&mut assets, &picked, &d.join("maps"));
    assert_eq!(r.imported, vec![("A".into(), "a.l2map".into())]);
    let got: Vec<(&str, Reason)> = r.refused.iter().map(|(f, why)| (f.as_str(), *why)).collect();
    assert_eq!(got, vec![("a copy.l2map", Reason::Repeated), ("b.l2map", Reason::Full)]);
    assert_eq!(custom_maps::read_dir(&d.join("maps")).len(), 1, "nothing refused is left on disk");
}
