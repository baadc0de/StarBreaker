//! Synthetic ship and item records for the engine audio package binding.

use super::*;

fn object<'a>(fields: Vec<(&'a str, Value<'a>)>) -> Value<'a> {
    Value::Object {
        type_name: "Synthetic",
        fields,
        record_id: None,
    }
}

fn resource(name: &str) -> Value<'_> {
    object(vec![("audioTrigger", Value::String(name))])
}

#[test]
fn groups_keep_their_own_events_and_share_one_trigger_reference() {
    let ship = object(vec![(
        "playerParams",
        object(vec![
            ("useDeprecatedAudioModel", Value::Bool(true)),
            (
                "thrusterParams",
                Value::Array(vec![
                    object(vec![
                        ("thrusterType", Value::Enum("Main")),
                        ("startLoop", resource("Test_Loop")),
                        ("stopLoop", resource("Test_Stop")),
                    ]),
                    object(vec![
                        ("thrusterType", Value::Enum("Retro")),
                        ("startLoop", resource("Test_Loop")),
                        ("stopLoop", resource("")),
                    ]),
                ]),
            ),
        ]),
    )]);
    let audio = collect_bindings(Some(&ship), [], []);
    assert_eq!(audio.emitters.len(), 2);
    assert_eq!(audio.emitters[0].group.as_deref(), Some("Main"));
    assert_eq!(audio.emitters[1].group.as_deref(), Some("Retro"));
    assert_eq!(audio.emitters[0].events["stop"], "Test_Stop");
    assert!(!audio.emitters[1].events.contains_key("stop"));
    assert_eq!(audio.triggers(), BTreeSet::from(["Test_Loop", "Test_Stop"]));
}

#[test]
fn an_item_port_keeps_its_group_offset_switch_and_authored_slew() {
    let ship = object(vec![
        (
            "shipSizeSwitch",
            object(vec![("switch", Value::String("TestSize:Large"))]),
        ),
        (
            "ifcsOutputsToRtpcs",
            Value::Array(vec![object(vec![
                ("ifcsOutput", Value::Enum("Ship_AfterburnerEnabled")),
                ("sendToChildEmitters", Value::Bool(false)),
                (
                    "RTPCs",
                    Value::Array(vec![object(vec![(
                        "rtpc",
                        object(vec![("rtpc", Value::String("Test_Boost"))]),
                    )])]),
                ),
            ])]),
        ),
    ]);
    let item = object(vec![
        ("thrusterLoopStart", resource("Test_Loop")),
        ("spoolUpStarted", resource("Test_Start")),
        (
            "thrustersOutputsToRtpcs",
            Value::Array(vec![object(vec![
                ("thrusterOutput", Value::Enum("FireStrength")),
                (
                    "RTPCs",
                    Value::Array(vec![object(vec![
                        ("rtpc", object(vec![("rtpc", Value::String("Test_Thrust"))])),
                        (
                            "behavior",
                            Value::Object {
                                type_name: "SSmoothingTimeBased",
                                fields: vec![
                                    ("attackSlew", Value::Float(1.0)),
                                    ("releaseSlew", Value::Float(2.0)),
                                ],
                                record_id: None,
                            },
                        ),
                    ])]),
                ),
            ])]),
        ),
        (
            "offsetTranslation",
            object(vec![
                ("x", Value::Float(1.0)),
                ("y", Value::Float(2.0)),
                ("z", Value::Float(3.0)),
            ]),
        ),
    ]);
    let port = vec!["body".to_owned(), "engine".to_owned()];
    let audio = collect_bindings(Some(&ship), [(port.clone(), "Main", &item)], []);
    let emitter = &audio.emitters[0];
    assert_eq!(emitter.port_path, port);
    assert_eq!(emitter.offset, Some([1.0, 2.0, 3.0]));
    assert_eq!(emitter.events["start"], "Test_Start");
    let thrust = emitter
        .parameters
        .iter()
        .find(|p| p.name == "Test_Thrust")
        .unwrap();
    assert_eq!(thrust.attack_slew, Some(1.0));
    assert_eq!(thrust.release_slew, Some(2.0));
    assert_eq!(thrust.source, "FireStrength");
    let boost = emitter
        .parameters
        .iter()
        .find(|p| p.name == "Test_Boost")
        .unwrap();
    assert_eq!(boost.source, "Ship_AfterburnerEnabled");
    assert_eq!(emitter.switches["TestSize"], "Large");
}

#[test]
fn a_vehicle_without_either_audio_component_has_no_engine_emitters() {
    let audio = collect_bindings(None, [], []);
    assert!(audio.emitters.is_empty());
    assert!(audio.triggers().is_empty());
}
