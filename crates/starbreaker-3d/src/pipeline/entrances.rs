//! The ways into a vehicle, as the game marks them for a player outside
//! (`scene.json` `root_entity.entrances[]`).
//!
//! The vehicle's `EntranceDisplayComponentParams.entrancesRecord` names an
//! `SEntrancesDef` record; each `SCEntranceItem` of its `entranceArray` has the
//! kind of entrance (a localisation key: ramp, hatch, ladder, airlock …), the
//! joint of the vehicle it is at, an offset from that joint in metres and the
//! state of the ship it is offered in (`EShipState`: on the ground, in flight
//! or both). The values are written as authored, in the authored order.
//! [`entrances_json`] is the pure part, over the already-queried component.

use std::collections::HashMap;

use starbreaker_datacore::database::Database;
use starbreaker_datacore::query::value::Value;
use starbreaker_datacore::types::Record;

use super::interior_entities::{field, vec3};
use super::item_occupancy::{query, text};

/// `entrances[]` of the vehicle class `record`; `None` for a class without the
/// component (an item, a hangar). `localization` is the parsed `global.ini`
/// (lower-case keys).
pub(crate) fn entrances(
    db: &Database,
    record: &Record,
    localization: &HashMap<String, String>,
) -> Option<serde_json::Value> {
    // The component is the query leaf: the record it refers to is then
    // materialised with it.
    let component = query(db, record, "Components[EntranceDisplayComponentParams]")?;
    Some(entrances_json(&component, localization))
}

fn entrances_json(component: &Value, localization: &HashMap<String, String>) -> serde_json::Value {
    let Some(Value::Array(items)) = field(component, "entrancesRecord").and_then(|r| field(r, "entranceArray")) else {
        return serde_json::json!([]);
    };
    items
        .iter()
        .filter(|item| matches!(item, Value::Object { .. }))
        .map(|item| {
            let key = field(item, "entranceName");
            let name = key.and_then(super::palette::localization_key_from_value).and_then(|key| localization.get(&key));
            serde_json::json!({
                "name_key": text(key),
                "name": name,
                "joint": text(field(item, "jointName")),
                "offset": field(item, "positionOffset").and_then(vec3),
                "ship_state": text(field(item, "shipState")),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(type_name: &'static str, fields: Vec<(&'static str, Value<'static>)>) -> Value<'static> {
        Value::Object { type_name, fields, record_id: None }
    }

    /// Synthetic `SCEntranceItem`: arbitrary values, not game data.
    fn item(key: &'static str, joint: &'static str, z: f32, state: &'static str) -> Value<'static> {
        object(
            "SCEntranceItem",
            vec![
                ("entranceName", Value::Locale(key)),
                ("jointName", Value::String(joint)),
                (
                    "positionOffset",
                    object("Vec3", vec![("x", Value::Float(1.0)), ("y", Value::Float(-2.0)), ("z", Value::Float(z))]),
                ),
                ("shipState", Value::Enum(state)),
            ],
        )
    }

    #[test]
    fn entrances_keep_their_order_and_authored_values() {
        let record = object(
            "SEntrancesDef",
            vec![(
                "entranceArray",
                Value::Array(vec![
                    item("@synthetic_Ramp", "joint_b", 0.5, "Both"),
                    item("@synthetic_unknown", "joint_a", 0.0, "Flying"),
                ]),
            )],
        );
        let component = object("EntranceDisplayComponentParams", vec![("entrancesRecord", record)]);
        let localization = HashMap::from([("synthetic_ramp".to_owned(), "Back Ramp".to_owned())]);
        assert_eq!(
            entrances_json(&component, &localization),
            serde_json::json!([
                {"name_key": "@synthetic_Ramp", "name": "Back Ramp", "joint": "joint_b", "offset": [1.0, -2.0, 0.5], "ship_state": "Both"},
                {"name_key": "@synthetic_unknown", "name": null, "joint": "joint_a", "offset": [1.0, -2.0, 0.0], "ship_state": "Flying"},
            ])
        );
    }

    #[test]
    fn a_vehicle_without_a_record_has_no_entrances() {
        let component = object("EntranceDisplayComponentParams", vec![("entrancesRecord", Value::Null)]);
        assert_eq!(entrances_json(&component, &HashMap::new()), serde_json::json!([]));
    }
}
