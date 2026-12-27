//! Tests of the usable: synthetic records (made-up names), and the C2's sofa and bed from the game's data.
use super::*;
use serde_json::json;

fn slot(pointer: &str, fields: Value) -> Value {
    let mut slot = json!({"_Pointer_": pointer, "linkMode": "FeetLink", "stance": "Unset", "helperName": "$place"});
    slot.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    slot
}

fn channel(interaction: Value, slots: Value, fields: Value) -> Value {
    let mut channel = json!({"interaction": interaction, "alignmentSlots": slots, "stance": "Unset",
        "useChannelArchetype": {"_RecordId_": "none"}});
    channel.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    channel
}

fn record(use_slots: Value, slots: Value) -> Value {
    json!({"_RecordValue_": {"Components": [
        {"_Type_": "SEntityInteractableParams", "Interactable": {
            "SharedInteractions": [
                {"_Pointer_": "ptr:1", "Name": "Rest"}, {"_Pointer_": "ptr:2", "Name": "Perch"}, {"_Pointer_": "ptr:3", "Name": "Leave"}
            ],
            "InteractionPoints": [{"_Pointer_": "ptr:10"}, null, {"HelperName": "unlisted"}, {"_Pointer_": "ptr:13"}, {"_Pointer_": "ptr:14"}]
        }},
        {"_Type_": "SActorUsableParams", "archetype": {"_RecordName_": "UsableArchetype.Nest"}, "fragmentTag": "nest",
         "useSlots": use_slots, "alignmentSlots": slots}
    ]}})
}

fn archetype_tag(archetype: &Value) -> Option<String> {
    (archetype["_RecordId_"] == "a1").then(|| "doze".to_string())
}

/// Two slots with rules of their own; the lists hold nulls, and the points and slots are named by pointer.
#[test]
fn a_usables_linked_slots_are_read_as_authored() {
    let json = record(
        json!([null, {"additionalFragmentTags": "plain", "useChannelInstances": [
            null,
            channel(json!("_PointsTo_:ptr:1"), json!([null, "_PointsTo_:ptr:20"]), json!({"useChannelArchetype": {"_RecordId_": "a1"}, "fragmentTag": "own"})),
            channel(json!("_PointsTo_:ptr:2"), json!(["_PointsTo_:ptr:22"]), json!({})),
            channel(Value::Null, json!(["_PointsTo_:ptr:20"]), json!({}))
        ]}]),
        json!([null,
            slot("ptr:20", json!({"helperName": "$left", "fragmentTag": "plain+left", "interactionPoints": ["_PointsTo_:ptr:13", null, "_PointsTo_:ptr:10"],
                "viewParams": {"viewLimitYawMin": -30.0, "viewLimitYawMax": 20.0, "viewLimitPitchMin": -10.0, "viewLimitPitchMax": 5.0},
                "enterParams": {"holsterWeapon": false},
                "exitParams": {"inputExit": true, "exitOnMovement": true, "exitInteraction": "_PointsTo_:ptr:3"}})),
            slot("ptr:21", json!({"linkMode": "NoLink", "helperName": "$talk"})),
            slot("ptr:22", json!({"helperName": "$right", "fragmentTag": "right", "interactionPoints": ["_PointsTo_:ptr:14"],
                "viewParams": {"viewLimitYawMax": 90.0},
                "enterParams": {"holsterWeapon": true},
                "exitParams": {"inputExit": false, "exitOnMovement": false, "exitInteraction": null}}))
        ]),
    );
    let usable = read(&RecordGraph::new(&json), &archetype_tag).unwrap();
    assert_eq!(usable.archetype.as_deref(), Some("Nest"));
    let [left, right] = usable.slots.as_slice() else { panic!("{:?}", usable.slots) };
    assert_eq!((left.helper.as_str(), left.points.as_slice()), ("$left", &[3, 0][..]), "an index counts the null points");
    assert_eq!(left.fragment_tags, ["plain", "left"]);
    assert_eq!(
        left.view_limits,
        ViewLimits { min_yaw: Some(-30.0), max_yaw: Some(20.0), min_pitch: Some(-10.0), max_pitch: Some(5.0) }
    );
    assert!(!left.holster_weapon);
    assert_eq!(left.exit, UsableExit { interaction: Some("Leave".into()), on_input: true, on_movement: true });
    assert_eq!(left.uses.len(), 1, "a channel without an interaction is no use");
    assert_eq!(left.uses[0].interaction, "Rest");
    assert_eq!(left.uses[0].tags, ["nest", "doze", "plain", "left", "own"], "each tag once");

    assert_eq!((right.helper.as_str(), right.points.as_slice()), ("$right", &[4][..]));
    assert_eq!(right.view_limits, ViewLimits { max_yaw: Some(90.0), ..Default::default() });
    assert!(right.holster_weapon);
    assert_eq!(right.exit, UsableExit::default());
    assert_eq!(right.uses[0].tags, ["nest", "plain", "right"]);

    let point = |index: usize| InteractionPoint {
        index,
        helper_name: String::new(),
        radius: None,
        angle_range: None,
        view_angle_limit: None,
        helper_transform: None,
        interactions: Vec::new(),
    };
    let placed = at_points(usable, &[point(0), point(4)]);
    assert_eq!(placed.slots.iter().map(|slot| slot.points.clone()).collect::<Vec<_>>(), [vec![0], vec![4]]);
}

#[test]
fn a_uses_stance_is_the_channels_then_the_use_slots_then_the_alignment_slots() {
    let stance = |channel_stance: &str, use_slot: &str, alignment: &str| {
        let json = record(
            json!([{"stance": use_slot, "useChannelInstances": [
                channel(json!("_PointsTo_:ptr:1"), json!(["_PointsTo_:ptr:20"]), json!({"stance": channel_stance}))]}]),
            json!([slot("ptr:20", json!({"stance": alignment}))]),
        );
        read(&RecordGraph::new(&json), &|_| None).unwrap().slots[0].uses[0].stance.clone()
    };
    assert_eq!(stance("Prone", "Crouch", "Seated").as_deref(), Some("Prone"));
    assert_eq!(stance("Unset", "Crouch", "Seated").as_deref(), Some("Crouch"));
    assert_eq!(stance("Unset", "Unset", "Seated").as_deref(), Some("Seated"));
    assert_eq!(stance("Unset", "Unset", "Unset"), None);
}

#[test]
fn a_usable_without_a_linked_slot_in_use_is_none() {
    let use_slots = |slot: &str| json!([{"useChannelInstances": [channel(json!("_PointsTo_:ptr:1"), json!([slot]), json!({}))]}]);
    let none = |json: Value| read(&RecordGraph::new(&json), &|_| None).is_none();
    assert!(none(record(use_slots("_PointsTo_:ptr:20"), json!([slot("ptr:20", json!({"linkMode": "NoLink"}))]))));
    assert!(none(record(use_slots("_PointsTo_:ptr:20"), json!([slot("ptr:21", json!({}))]))), "no channel leads to it");
    assert!(none(record(use_slots("_PointsTo_:ptr:20"), json!([slot("ptr:20", json!({"canPlayerUse": false}))]))), "an NPC's");
    assert!(none(json!({"_RecordValue_": {"Components": []}})), "no usable");
}

/// Game data (skips without a Data.p4k): the C2's sofa and bed, whose record is too large for a materialized query, and
/// without an archive no usable and no failure.
#[test]
fn c2_sofa_and_bed_from_game_data() {
    use super::super::interior_interactions::InteractionResolver;
    let Some(p4k) = crate::test_p4k::p4k() else { return };
    let dcb = p4k.read_file("Data\\Game2.dcb").or_else(|_| p4k.read_file("Data\\Game.dcb")).unwrap();
    let db = Database::from_bytes(&dcb).unwrap();
    let index = starbreaker_datacore::loadout::EntityIndex::new(&db);
    let guid = |name: &str| index.find_record(name).unwrap_or_else(|| panic!("{name}")).id.to_string();
    let (sofa, bed) = (guid("Seat_Chair_Bench_2_CRUS_Starlifter_Sofa"), guid("Bed_CRUS_Starlifter_Single_Left"));

    let mut resolver = InteractionResolver::new(&db, Some(p4k));
    let clips = |slot: &UsableSlot, interaction: &str, state: &str| -> Vec<String> {
        let found = slot.uses.iter().find(|u| u.interaction == interaction).unwrap_or_else(|| panic!("{interaction}"));
        let of_state = found.actions.iter().filter(|action| action["state"] == state);
        of_state.map(|action| action["layers"][0]["animation"].as_str().unwrap().to_string()).collect()
    };
    let enter = ["r1", "b1", "f2", "l1", "b3"].map(|from| format!("use_sit050_ntrl_a_enter_{from}_01"));

    let usable = resolver.class(Some(&sofa)).unwrap().usable.clone().unwrap();
    assert_eq!(usable.archetype.as_deref(), Some("Seat"));
    let [right, left] = usable.slots.as_slice() else { panic!("{} slots", usable.slots.len()) };
    assert_eq!((right.helper.as_str(), right.points.as_slice()), ("$anchor_seat", &[0, 1, 2][..]));
    assert_eq!((left.helper.as_str(), left.points.as_slice()), ("$anchor_seat_2", &[3, 4, 5][..]));
    assert_eq!(right.fragment_tags, ["standard", "backrest", "right"]);
    assert_eq!((right.holster_weapon, right.exit.on_movement), (false, true));
    assert_eq!((left.holster_weapon, left.exit.on_movement), (true, false));
    for slot in &usable.slots {
        assert_eq!(slot.exit.interaction.as_deref(), Some("Exit"));
        assert_eq!(slot.uses.len(), 1);
        assert_eq!(slot.uses[0].stance.as_deref(), Some("Seated"));
        assert_eq!(clips(slot, "Sit", "enter"), enter);
        assert_eq!(clips(slot, "Sit", "idle"), ["use_sit050_ntrl_a_idle_01"]);
        assert_eq!(clips(slot, "Sit", "exit"), ["use_sit050_ntrl_a_exit_f2_01"]);
    }

    let usable = resolver.class(Some(&bed)).unwrap().usable.clone().unwrap();
    assert_eq!(usable.archetype.as_deref(), Some("Bed"));
    let [lying, edge] = usable.slots.as_slice() else { panic!("{} slots", usable.slots.len()) };
    assert_eq!((lying.helper.as_str(), lying.points.as_slice()), ("$anchor_bed", &[0, 1][..]));
    assert_eq!((edge.helper.as_str(), edge.points.as_slice()), ("$anchor_sit_left", &[0, 2][..]));
    let interactions = |slot: &UsableSlot| slot.uses.iter().map(|u| u.interaction.clone()).collect::<Vec<_>>();
    assert_eq!(interactions(lying), ["LieDown"], "the player has no fragments to sleep or to sit up");
    assert_eq!(interactions(edge), ["Sit"]);
    assert_eq!(lying.uses[0].stance.as_deref(), Some("ProneBack"));
    assert_eq!((lying.view_limits.min_pitch, lying.view_limits.max_pitch), (Some(-10.0), Some(85.0)));
    assert_eq!(clips(lying, "LieDown", "enter"), ["use_lie050_ntrl_enter_l2_01"]);
    assert_eq!(clips(lying, "LieDown", "idle"), ["use_lie_00_ntrl_a_idle_01"]);
    assert_eq!(clips(lying, "LieDown", "exit"), ["use_lie050_ntrl_exit_l2_01"]);
    assert_eq!(clips(edge, "Sit", "exit"), ["use_sit050_ntrl_a_exit_f2_01"]);

    assert!(InteractionResolver::new(&db, None).class(Some(&sofa)).unwrap().usable.is_none(), "no archive, no usable");
}
