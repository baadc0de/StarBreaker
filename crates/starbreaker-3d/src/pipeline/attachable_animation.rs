//! Clips played when a vehicle or sibling item drives an attached item's state.
use super::{
    interior_entities::field,
    interior_interactions::{query, text},
    palette::get_value_array,
};
use starbreaker_datacore::{Database, query::value::Value, types::Record};
use std::collections::HashSet;

pub(super) fn query_state_clips(db: &Database, record: &Record) -> HashSet<String> {
    let Some(machine) = query(db, record, "Components[SInteractionStateMachineParams]") else {
        return HashSet::new();
    };
    let controller = query(db, record, "Components[SAnimationControllerParams]");
    state_clips(&machine, controller.as_ref())
}

fn type_name<'a>(value: &Value<'a>) -> Option<&'a str> {
    match value {
        Value::Object { type_name, .. } => Some(type_name),
        _ => None,
    }
}

fn follows_vehicle(modifier: &Value) -> bool {
    let Some(context) = field(modifier, "context") else {
        return false;
    };
    match type_name(context) {
        Some("AttachableStateModifierContext_Parent") => true,
        Some("AttachableStateModifierContext_Sibling") => field(context, "itemType")
            .and_then(text)
            .is_some_and(|kind| !kind.is_empty()),
        _ => false,
    }
}

fn variable_name<'a>(value: &Value<'a>) -> Option<&'a str> {
    field(value, "variable")
        .and_then(|variable| field(variable, "name"))
        .and_then(text)
        .filter(|name| !name.is_empty())
}

fn state_clips(machine: &Value, controller: Option<&Value>) -> HashSet<String> {
    let mut variables = HashSet::new();
    let mut clips = HashSet::new();
    let modifiers = get_value_array(machine, "StateTypes")
        .into_iter()
        .flatten()
        .flat_map(|state_type| {
            get_value_array(state_type, "StateModifiers")
                .into_iter()
                .flatten()
        });
    for modifier in modifiers.filter(|modifier| follows_vehicle(modifier)) {
        // The query follows weak pointers. Only states selected by this modifier drive the shared action.
        let Value::Object { fields, .. } = modifier else {
            continue;
        };
        for (_, state) in fields
            .iter()
            .filter(|(_, value)| type_name(value) == Some("SInteractionState"))
        {
            variables.extend(
                get_value_array(state, "EnterEventDispatchers")
                    .into_iter()
                    .flatten()
                    .filter(|event| type_name(event) == Some("AnimationSetVariable"))
                    .filter_map(variable_name),
            );
            let tasks = field(state, "EnterStatePlaySequence")
                .and_then(|sequence| get_value_array(sequence, "taskEntries"));
            clips.extend(
                tasks
                    .into_iter()
                    .flatten()
                    .filter_map(|entry| field(entry, "task"))
                    .filter(|task| type_name(task) == Some("SSequencerSkeletonAnimationTaskParams"))
                    .filter_map(animation_name),
            );
        }
    }
    let moves = controller
        .and_then(|c| field(c, "AnimationJointControls"))
        .and_then(|control| get_value_array(control, "animations"));
    clips.extend(
        moves
            .into_iter()
            .flatten()
            .filter(|movement| variable_name(movement).is_some_and(|name| variables.contains(name)))
            .filter_map(animation_name),
    );
    clips
}

fn animation_name(value: &Value) -> Option<String> {
    field(value, "animationName")
        .and_then(text)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
#[path = "attachable_animation_tests.rs"]
mod tests;
