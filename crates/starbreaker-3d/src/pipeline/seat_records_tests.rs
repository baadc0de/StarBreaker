//! Synthetic DataCore seat component records and interaction links.
use super::*;

fn object(type_name: &'static str, fields: Vec<(&'static str, Value<'static>)>) -> Value<'static> {
    Value::Object {
        type_name,
        fields,
        record_id: None,
    }
}

#[test]
fn entrance_preserves_authored_conditions_and_follows_shared_interaction() {
    let entrance = object(
        "SCSeatAccessEntranceInteractionParams",
        vec![
            ("name", Value::String("board")),
            (
                "seatConnection",
                object(
                    "SCSeatConnectionParams",
                    vec![(
                        "seatItemPort",
                        object(
                            "SCSeatItemPort",
                            vec![("itemPortName", Value::String("seat_here"))],
                        ),
                    )],
                ),
            ),
            (
                "conditions",
                object(
                    "SCSeatAccessInteractionConditionParams",
                    vec![
                        ("idle", Value::Enum("True")),
                        ("zeroG", Value::Enum("False")),
                    ],
                ),
            ),
            (
                "enterState",
                object(
                    "SCSeatAccessEntranceInteractionStateParams",
                    vec![
                        (
                            "interaction",
                            object(
                                "SSharedInteractionParams",
                                vec![("Name", Value::String("on_enter"))],
                            ),
                        ),
                        ("fragmentTags", Value::String("Right")),
                        ("skipState", Value::Enum("SkipDeploy")),
                        ("interiorEntrance", Value::Bool(true)),
                        (
                            "attachment",
                            object(
                                "SCSeatActorAttachmentParams",
                                vec![("boneName", Value::String("sit_helper"))],
                            ),
                        ),
                    ],
                ),
            ),
        ],
    );
    let port = BTreeMap::from([(
        vec!["owner".to_string(), "seat_here".to_string()],
        "FixtureSeat",
    )]);
    let decoded = entrance_json(&entrance, &["owner".into(), "access".into()], &port);
    assert_eq!(decoded["name"], "board");
    assert_eq!(decoded["conditions"]["idle"], "True");
    assert_eq!(decoded["conditions"]["zero_g"], "False");
    assert!(decoded["conditions"]["landed"].is_null());
    assert_eq!(decoded["seat_child"], "FixtureSeat");
    assert_eq!(decoded["seat_port_path"], json!(["owner", "seat_here"]));
    assert_eq!(decoded["enter"]["interaction"], "on_enter");
    assert_eq!(decoded["enter"]["skip_state"], "SkipDeploy");
    assert_eq!(decoded["enter"]["attachment"]["bone"], "sit_helper");
    assert!(decoded["exit"].is_null());
}

#[test]
fn joint_curves_on_a_single_controller_keep_their_axis_and_input() {
    let curve = object("AnimationJointLinearRotation", vec![
        ("fromStartValus", Value::Float(-1.0)),
        ("fromEndValus", Value::Float(0.0)),
        ("toStartAngle", Value::Float(17.0)),
        ("toEndAngle", Value::Float(3.0)),
        ("variable", object("AnimationPlayerInputVariable", vec![
            ("name", Value::String("ExampleInput")),
            ("defaultValue", Value::Float(0.0)),
            ("range", object("Range", vec![("minimum", Value::Float(-1.0)), ("maximum", Value::Float(1.0))])),
        ])),
    ]);
    let movement = object("AnimationJointMovement", vec![
        ("joint", Value::String("FixtureHinge")),
        ("rotations", Value::Array(vec![Value::Null, curve, Value::Null])),
    ]);
    let controller = object("SAnimationControllerParams", vec![
        ("AnimationJointControls", object("AnimationJointControl", vec![("movements", Value::Array(vec![movement]))])),
    ]);
    let curves = joint_controls(&controller);
    assert_eq!(curves.len(), 1);
    assert_eq!(curves[0]["joint"], "FixtureHinge");
    assert_eq!(curves[0]["axis"], 1);
    assert_eq!(curves[0]["variable"], "ExampleInput");
    assert_eq!(curves[0]["to_start"], 17.0);
}

#[test]
fn actor_ik_preserves_blend_and_alignment() {
    let source = Value::Object {
        type_name: "AnimationControlActorIK",
        record_id: None,
        fields: vec![
            ("limb", Value::String("TestLeg")),
            ("bone", Value::String("contact")),
            ("blendTime", Value::Float(0.25)),
            ("alignEndEffector", Value::Bool(false)),
        ],
    };
    let feet = BTreeSet::from(["testleg".to_owned()]);
    assert_eq!(
        actor_ik(&source, &feet),
        Some(json!({
            "limb": "TestLeg", "bone": "contact", "blend_time": 0.25, "align_end_effector": false, "is_foot": true
        }))
    );
    assert_eq!(actor_ik(&source, &BTreeSet::new()).unwrap()["is_foot"], false);
}
