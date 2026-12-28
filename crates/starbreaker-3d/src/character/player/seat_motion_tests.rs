//! Synthetic authored seat fragment queries. Visual clip names are test data.
use super::*;

#[test]
fn seat_action_can_resolve_main_and_look_layers_independently() {
    let fragments = vec![
        json!({"fragment": "SeatState", "tags": ["AI"], "frag_tags": ["trans_fixture","Enter","Right"], "guid": "ai"}),
        json!({"fragment": "SeatState", "tags": ["OtherSeat"], "frag_tags": ["trans_fixture","Enter","Right"], "guid": "other"}),
        json!({"fragment": "SeatState", "tags": [], "frag_tags": ["trans_fixture","Enter","Left"], "guid": "left"}),
        json!({"fragment": "SeatState", "tags": [], "frag_tags": ["trans_fixture","Enter","Right"], "guid": "right"}),
        json!({"fragment": "SeatState", "tags": [LOOK_SCOPE], "frag_tags": ["trans_fixture","Enter","Right"], "guid": "look"}),
    ];
    let tags = vec!["FixtureSeat".into()];
    let wanted = vec!["trans_fixture".into(), "Enter".into(), "Right".into()];
    assert_eq!(
        select_action(&fragments, &tags, &wanted, false, None).unwrap()["guid"],
        "right"
    );
    let look_tags = vec!["FixtureSeat".into(), LOOK_SCOPE.into()];
    assert_eq!(
        select_action(&fragments, &look_tags, &wanted, true, None).unwrap()["guid"],
        "look"
    );
}

#[test]
fn template_free_seat_does_not_play_its_untagged_idle_as_a_transition() {
    let idle = json!({"fragment": "SeatState", "tags": ["Station"], "frag_tags": [], "guid": "idle"});
    let enter = json!({"fragment": "SeatState", "tags": ["Station"], "frag_tags": ["Enter"], "guid": "enter"});
    let fragments = [idle, enter];
    let tags = vec!["Station".into()];
    assert_eq!(select_action(&fragments, &tags, &["Enter".into()], false, Some("Enter")).unwrap()["guid"], "enter");
    assert_eq!(select_action(&fragments, &tags, &[], false, None).unwrap()["guid"], "idle");
    assert!(select_action(&fragments, &tags, &["Select".into()], false, Some("Select")).is_none());
    assert!(select_action(&fragments, &["Other".into()], &["Enter".into()], false, Some("Enter")).is_none());
}

#[test]
fn seat_transition_without_a_path_queries_the_template_and_state() {
    let entrances = json!([
        {"enter": {"interaction": "Board", "fragment_tags": null}},
        {"exit": {"interaction": "Leave", "fragment_tags": "Right"}},
        {"enter": {"interaction": null, "fragment_tags": null}}
    ]);
    let entrances: Vec<_> = entrances.as_array().unwrap().iter().collect();
    assert_eq!(
        transition_queries(Some("trans_fixture"), &entrances),
        BTreeSet::from([
            ("Enter", vec!["trans_fixture".into(), "Enter".into()]),
            (
                "Exit",
                vec!["trans_fixture".into(), "Exit".into(), "Right".into()]
            ),
        ])
    );
}
