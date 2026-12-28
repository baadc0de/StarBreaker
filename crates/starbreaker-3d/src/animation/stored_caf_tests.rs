//! Where the CAF of a rig's event is read from, on the synthetic archive: the rig's own tracks
//! database, a loose file, or a database that only another rig declares.

fn rigs() -> starbreaker_p4k::MappedP4k {
    starbreaker_p4k::MappedP4k::open(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/clip_catalogue/rigs.zip"),
    )
    .unwrap()
}

/// Each clip of a rig with the last X of its one bone.
fn clips(rig: &str) -> Vec<(String, f64)> {
    let path = format!("Objects/synthetic/{rig}.chr");
    let value = super::extract_animations_for_skeleton_json(&rigs(), &path, false).unwrap();
    value.iter().flat_map(|clips| clips.as_array().unwrap()).map(|clip| {
        let channel = clip["bones"].as_object().unwrap().values().next().unwrap();
        let last = channel["position"].as_array().unwrap().last().unwrap();
        (clip["name"].as_str().unwrap().to_owned(), last[0].as_f64().unwrap())
    }).collect()
}

#[test]
fn a_part_plays_the_entry_of_a_database_that_only_the_hull_declares() {
    // `open` is in hull.dba, `absent` nowhere.
    assert!(clips("part").contains(&("open".into(), 6.0)));
    assert!(!clips("part").iter().any(|(name, _)| name == "absent"));
}

#[test]
fn a_caf_in_two_databases_is_the_one_the_index_names() {
    assert!(clips("part").contains(&("twice".into(), 3.0)));
}

#[test]
fn a_part_whose_own_database_has_the_caf_plays_that_one() {
    // The own `cycle.caf` ends where it began, the hull's at 9.
    assert_eq!(clips("good"), [("latch_cycle".to_owned(), 0.0)]);
    // A loose file is not looked up in the index.
    assert_eq!(clips("mixed"), [("a_loose".to_owned(), 8.0), ("latch_cycle".to_owned(), 0.0)]);
}

#[test]
fn a_rig_whose_declared_database_is_not_stored_still_finds_its_caf() {
    assert_eq!(clips("broken"), [("latch_cycle".to_owned(), 0.0)]);
}
