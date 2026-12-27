//! How the player's breath moves the held weapon: the style the player breathes in (length and depth of a breath by
//! exertion) and, for each degree of exertion, the curves over a breath for the joint that carries the weapon.
use super::{ports::query, rig::WEAPON_JOINT, xml::{Result, error}};
use serde_json::{Value, json};
use starbreaker_common::CigGuid;
use starbreaker_datacore::{Database, query::record_json::record_json, types::Record};

/// The joint about which a breath turns what is `relativeToShoulder` (StarCitizen.exe 4.10.201.48085 sub_145b9c6c0).
const SHOULDER_JOINT: &str = "RightShoulder";
const CURVES: [&str; 3] = ["curveX", "curveY", "curveZ"];

/// The block `motion.breathing`, or null for a player without a breathing definition.
pub(super) fn of(db: &Database, player: &Record) -> Result<Value> {
    let named = |id: &Value| id.as_str().and_then(|id| id.parse::<CigGuid>().ok()).and_then(|id| db.record_by_id(&id));
    let whole = |id: &Value| match named(id) {
        Some(record) => record_json(db, record).map_err(|failure| error(failure.to_string())),
        None => Ok(Value::Null),
    };
    // A query that ends at a reference gives the record; what that refers to stays an id.
    let definition = query(db, player, "Components[SActorComponentParams].breathingParamsRecord")?;
    let setup = whole(&definition["defaultProcBreathingSetup"])?;
    // The suite is a graph of styles; the player starts in the first and stays there while nothing exerts or ails them.
    let Some(suite) = named(&definition["defaultBreathingStyles"]) else { return Ok(Value::Null) };
    let styles = query(db, suite, "nodes[AudioBreathStyleNode].style")?;
    let style = styles.get(0).unwrap_or(&styles);
    let exertions = exertions(&setup, |id| Ok(whole(id)?["curve"].take()))?;
    if !style["durationFromVO2"].is_object() || exertions.is_empty() {
        return Ok(Value::Null);
    }
    Ok(json!({"style":style,"exertions":exertions,"shoulder_joint":SHOULDER_JOINT}))
}

/// The degrees of exertion of a breathing set-up in their order, each with its entry for the joint that carries the weapon;
/// the entry's curves take the place of their references.
fn exertions(setup: &Value, curve: impl Fn(&Value) -> Result<Value>) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for graph in setup["exertionGraphs"].as_array().into_iter().flatten() {
        let entries = graph["entries"].as_array();
        let Some(mut weapon) = entries.into_iter().flatten().find(|e| e["joint"] == WEAPON_JOINT).cloned() else { continue };
        for part in ["translation", "rotation"] {
            for axis in CURVES {
                weapon[part][axis] = curve(&weapon[part][axis])?;
            }
        }
        out.push(json!({"name":graph["name"],"max_stamina":graph["maxStamina"],"max_fullness":graph["maxFullness"],"weapon":weapon}));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exertions_keep_their_order_and_carry_the_curves_of_the_weapon_s_joint() {
        let part = |id: &str| json!({"curveX":id,"curveY":"none","curveZ":"none","magnitude":0.5});
        let entry = |joint: &str, id: &str| json!({"joint":joint,"relativeToShoulder":true,"translation":part(id),"rotation":part("r")});
        let setup = json!({"exertionGraphs":[
            {"name":"Rest","maxStamina":1.0,"maxFullness":0.5,"entries":[entry("Spine1", "s"),entry(WEAPON_JOINT, "a")]},
            {"name":"Without","maxStamina":0.7,"maxFullness":0.5,"entries":[entry("Spine1", "s")]},
            {"name":"Heavy","maxStamina":0.4,"maxFullness":0.7,"entries":[entry(WEAPON_JOINT, "b")]}]});
        let curve = |id: &Value| Ok(if id == "none" { Value::Null } else { json!({"points":[id]}) });
        let found = exertions(&setup, curve).unwrap();
        assert_eq!(found.iter().map(|e| e["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Rest", "Heavy"]);
        assert_eq!(found[0]["weapon"]["translation"]["curveX"], json!({"points":["a"]}));
        assert_eq!(found[0]["weapon"]["translation"]["curveY"], Value::Null);
        assert_eq!(found[1]["weapon"]["rotation"]["curveX"], json!({"points":["r"]}));
        assert_eq!((&found[1]["max_stamina"], &found[1]["max_fullness"]), (&json!(0.4), &json!(0.7)));
        assert!(exertions(&Value::Null, curve).unwrap().is_empty());
    }
}
