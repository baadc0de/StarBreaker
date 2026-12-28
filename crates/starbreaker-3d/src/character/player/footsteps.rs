//! Resolve a player's equipped footstep definition and enumerate its audio triggers.

use super::{loadouts::Item, ports::query, xml::{Result, error}};
use serde_json::{Value, json};
use starbreaker_common::CigGuid;
use starbreaker_datacore::{loadout::EntityIndex, query::record_json::record_json, types::Record};

// StarCitizen.exe 4.10.201.48085 sub_145afcd70 and sub_145b2a080 use this row when the material has no foley mapping.
const FALLBACK_SURFACE: &str = "metal_dense";

const ITEM_BINDINGS: &[(&str, &str)] = &[
    ("SCItemSuitArmorParams", "automaticFootstepDef"),
    ("SCItemClothingParams", "FootstepDef"),
];
const TRIGGERS: &[&str] = &["heelLandAudioTrigger", "toeLandAudioTrigger", "footLiftAudioTrigger", "turnPlayAudioTrigger", "turnStopAudioTrigger"];

pub(crate) fn triggers(definition: &Value) -> impl Iterator<Item = &str> {
    std::iter::once(definition)
        .chain(definition["surfaceMap"]["audioSurfaces"].as_array().into_iter().flatten())
        .flat_map(|row| TRIGGERS.iter().filter_map(move |field| row[*field].as_str()))
        .chain(std::iter::once(&definition["jump_takeoff"])
            .chain(definition["jump_landings"].as_array().into_iter().flatten())
            .flat_map(|row| ["first_person", "third_person"].into_iter().filter_map(move |view| row[view]["trigger"].as_str())))
        .filter(|trigger| !trigger.is_empty())
}

pub(super) fn of(index: &EntityIndex, player: &Record, kit: &Item) -> Result<Value> {
    let db = index.db;
    if db.struct_index_by_name("FoleyFootstepDefinition").is_none() {
        return Ok(Value::Null);
    }
    let read = |reference: &Value| -> Result<Value> {
        let Some(id) = reference.as_str().and_then(|id| id.parse::<CigGuid>().ok()).filter(|id| !id.is_empty()) else {
            return Ok(Value::Null);
        };
        let record = db.record_by_id(&id).ok_or_else(|| error(format!("missing footstep record {id}")))?;
        record_json(db, record).map_err(|e| error(e.to_string()))
    };
    let actor = query(db, player, "Components[SActorComponentParams]")?;
    let mut definition = read(&actor["baseFootstepDef"])?;
    let mut item = None;
    let bindings: Vec<_> = ITEM_BINDINGS.iter().filter(|(component, _)| db.struct_index_by_name(component).is_some())
        .map(|(component, field)| (format!("Components[{component}]"), *field)).collect();
    let mut pending = vec![kit];
    while let Some(node) = pending.pop() {
        pending.extend(node.children.iter().rev());
        let Some(record) = index.find_record(&node.entity) else { continue };
        for (path, field) in &bindings {
            let component = query(db, record, path)?;
            let candidate = read(&component[*field])?;
            if candidate["priority"].as_i64() > definition["priority"].as_i64() {
                definition = candidate;
                item = Some(&node.entity);
            }
        }
    }
    if definition.is_null() {
        return Ok(definition);
    }
    let bones = definition["footBones"].as_array().ok_or_else(|| error("footstep definition has no footBones"))?;
    let mut names = Vec::with_capacity(bones.len());
    for bone in bones {
        let name = read(bone)?["name"].as_str().filter(|n| !n.is_empty()).map(str::to_owned)
            .ok_or_else(|| error(format!("footstep definition has an unnamed bone {bone}")))?;
        names.push(name);
    }
    definition["footBones"] = json!(names);
    definition["definition"] = definition["__record_name"].take();
    definition["item"] = json!(item);
    definition["default_surface"] = json!(FALLBACK_SURFACE);
    Ok(definition)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_default_and_surface_triggers_and_ignores_empty_fields() {
        let definition = json!({
            "heelLandAudioTrigger": "boot",
            "footLiftAudioTrigger": "",
            "surfaceMap": { "audioSurfaces": [
                {"surfaceType": "tin", "heelLandAudioTrigger": "tin_down", "footLiftAudioTrigger": "tin_up"},
                {"surfaceType": "felt", "toeLandAudioTrigger": "felt_toe", "turnStopAudioTrigger": "felt_stop"}
            ]}
        });
        assert_eq!(triggers(&definition).collect::<Vec<_>>(), ["boot", "tin_down", "tin_up", "felt_toe", "felt_stop"]);
    }
}
