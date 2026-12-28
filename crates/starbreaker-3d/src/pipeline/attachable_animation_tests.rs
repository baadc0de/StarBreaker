//! Synthetic DataCore states and their animation references.
use super::*;

fn object(type_name: &'static str, fields: &[(&'static str, Value<'static>)]) -> Value<'static> {
    Value::Object {
        type_name,
        fields: fields.to_vec(),
        record_id: None,
    }
}

fn state(variable: &'static str, animation: &'static str) -> Value<'static> {
    let variable = object(
        "AnimationFloatVariable",
        &[("name", Value::String(variable))],
    );
    let setter = object("AnimationSetVariable", &[("variable", variable)]);
    let task = object(
        "SSequencerSkeletonAnimationTaskParams",
        &[("animationName", Value::String(animation))],
    );
    let entry = object("SSequencerSequenceTaskEntryParams", &[("task", task)]);
    let sequence = object(
        "SReplicatedSequencerDefSequenceParams",
        &[("taskEntries", Value::Array(vec![entry]))],
    );
    object(
        "SInteractionState",
        &[
            ("EnterEventDispatchers", Value::Array(vec![setter])),
            ("EnterStatePlaySequence", sequence),
        ],
    )
}

#[test]
fn parent_and_typed_sibling_actions_resolve_only_their_own_clips() {
    let parent = object("AttachableStateModifierContext_Parent", &[]);
    let sibling = object(
        "AttachableStateModifierContext_Sibling",
        &[("itemType", Value::Enum("PowerPlant"))],
    );
    let untyped = object("AttachableStateModifierContext_Sibling", &[]);
    let local = object("AttachableStateModifierContext_Self", &[]);
    let modifiers = Value::Array(vec![
        object(
            "LandingGearStateModifier",
            &[
                ("context", parent.clone()),
                ("deployed", state("gear", "enter_gear")),
            ],
        ),
        object(
            "PowerConnectionStateModifier",
            &[("context", sibling), ("normal", state("missing", "idle"))],
        ),
        object(
            "PowerConnectionStateModifier",
            &[("context", untyped), ("normal", state("other", "untyped"))],
        ),
        object(
            "LandingGearStateModifier",
            &[("context", local), ("deployed", state("other", "local"))],
        ),
        object(
            "LandingGearStateModifier",
            &[("context", parent), ("deployed", Value::Null)],
        ),
    ]);
    let state_type = object(
        "SInteractionStateType",
        &[
            ("StateModifiers", modifiers),
            ("States", Value::Array(vec![state("other", "unreferenced")])),
        ],
    );
    let machine = object(
        "SInteractionStateMachineParams",
        &[("StateTypes", Value::Array(vec![state_type]))],
    );
    let movements = [("gear", "deploy"), ("other", "unrelated")].map(|(variable, clip)| {
        object(
            "AnimationMovement",
            &[
                (
                    "variable",
                    object(
                        "AnimationFloatVariable",
                        &[("name", Value::String(variable))],
                    ),
                ),
                ("animationName", Value::String(clip)),
            ],
        )
    });
    let joint_controls = object(
        "AnimationJointControl",
        &[("animations", Value::Array(movements.into()))],
    );
    let controller = object(
        "SAnimationControllerParams",
        &[("AnimationJointControls", joint_controls)],
    );
    assert_eq!(
        state_clips(&machine, Some(&controller)),
        HashSet::from(["deploy".into(), "enter_gear".into(), "idle".into(),])
    );
}
