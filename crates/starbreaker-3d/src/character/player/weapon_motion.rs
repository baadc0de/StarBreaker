//! How a held weapon moves before its holder: the clips of its procedural animation record (sway behind a turn, bob of
//! the walk, the place of the weapon at the hip and at the eye) with the states they are for, how long it takes to raise it
//! to the eye, and how far from its sight the eye is then.
use super::{ports::query, xml::{Result, error}};
use serde_json::{Map, Value, json};
use starbreaker_common::CigGuid;
use starbreaker_datacore::{Database, query::record_json::record_json, types::Record};

const FILTER: &str = "filterBy";

/// The field `motion` of a player-kit weapon entry, or null for a weapon without a record of its own. `attached`: the items
/// on the weapon.
pub(super) fn of(db: &Database, weapon: &Record, attached: &[&Record]) -> Result<Value> {
    let referenced = |reference: &Value| -> Result<Value> {
        let id = reference.as_str().and_then(|id| id.parse::<CigGuid>().ok());
        let Some(record) = id.and_then(|id| db.record_by_id(&id)) else { return Ok(Value::Null) };
        record_json(db, record).map_err(|failure| error(failure.to_string()))
    };
    let component = query(db, weapon, "Components[SCItemWeaponComponentParams]")?;
    let setups = setups(&referenced(&component["proceduralAnimationRecord"])?, referenced)?;
    if setups.is_empty() {
        return Ok(Value::Null);
    }
    let modifiers = attached
        .iter()
        .map(|item| query(db, item, "Components[SWeaponModifierComponentParams].adsCameraOffset"))
        .collect::<Result<Vec<_>>>()?;
    let eye_offset = eye_offset(&component["defaultAdsCameraOffset"], &modifiers);
    Ok(json!({"aim_seconds":component["aimAction"]["zoomTime"],"eye_offset":eye_offset,"setups":setups}))
}

/// What is added to the way of the eye towards the weapon's sight when aiming (metres, the weapon's axes): the weapon's
/// own value, unless an attached item has one.
fn eye_offset(weapon: &Value, attached: &[Value]) -> Value {
    let offset = attached.iter().rev().find(|value| value["y"].is_number()).unwrap_or(weapon);
    json!({"x":offset["x"],"y":offset["y"],"z":offset["z"]})
}

/// The record's set-ups in their order (the first one that fits a state and holds a kind of clip decides about that
/// kind). `filters` holds what a set-up asks for; a filter that is met by everything (`Any`) is left out.
fn setups(record: &Value, clip: impl Fn(&Value) -> Result<Value>) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for setup in record["weaponProceduralClipsSetUp"].as_array().into_iter().flatten() {
        let filters: Map<String, Value> = setup
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, wanted)| *wanted != "Any")
            .filter_map(|(field, wanted)| Some((field.strip_prefix(FILTER)?.to_owned(), wanted.clone())))
            .collect();
        let mut clips = Vec::new();
        for reference in setup["weaponProceduralClips"].as_array().into_iter().flatten() {
            let mut record = clip(reference)?;
            if record["weaponProceduralClipBase"].is_object() {
                clips.push(record["weaponProceduralClipBase"].take());
            }
        }
        if !clips.is_empty() {
            out.push(json!({"filters":filters,"clips":clips}));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attached_optic_has_the_say_about_the_eye() {
        let (weapon, optic) = (json!({"x":0.0,"y":-0.1,"z":0.0}), json!({"x":0.0,"y":-0.125,"z":0.0}));
        assert_eq!(eye_offset(&weapon, &[]), weapon);
        assert_eq!(eye_offset(&weapon, &[Value::Null, optic.clone(), Value::Null]), optic);
    }

    #[test]
    fn setups_keep_their_order_and_name_only_the_filters_that_ask_for_something() {
        let record = json!({"weaponProceduralClipsSetUp":[
            {"filterName":"x","filterByState":"Any","filterByAimStanceState":"ADS","weaponProceduralClips":["sway","none"]},
            {"filterByState":"Jump","weaponProceduralClips":[]},
            {"filterByState":"Any","weaponProceduralClips":["pose"]}]});
        let clip = |name: &Value| Ok(if name == "none" { Value::Null } else { json!({"weaponProceduralClipBase":{"__type":name}}) });
        assert_eq!(
            json!(setups(&record, clip).unwrap()),
            json!([{"filters":{"AimStanceState":"ADS"},"clips":[{"__type":"sway"}]},{"filters":{},"clips":[{"__type":"pose"}]}])
        );
        assert!(setups(&Value::Null, clip).unwrap().is_empty());
    }
}
