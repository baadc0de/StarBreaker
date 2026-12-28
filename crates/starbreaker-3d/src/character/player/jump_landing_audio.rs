//! Resolve the primary sound of the default jump's landing fragment for each view.

use super::{
    handling::audio_scope_tags, loadouts::read, motion, ports::{query, text}, xml::{self, Result},
};
use serde_json::{Value, json};
use starbreaker_datacore::{Database, types::Record};
use starbreaker_p4k::MappedP4k;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn of(p4k: &MappedP4k, db: &Database, player: &Record, character: &Value) -> Result<Value> {
    let database = text(&character["soundDatabase"]);
    if database.is_empty() || db.struct_index_by_name("JumpFallLandConfig").is_none() {
        return Ok(json!([]));
    }
    let config = query(db, player, "Components[SActorComponentParams].jumpFallLandConfig")?;
    let Some(default) = config["variantConfigNodes"].as_array().into_iter().flatten().find(|row| row["variant"] == "Default") else {
        return Ok(json!([]));
    };
    let controller = xml::parse(&read(p4k, text(&character["actionController"]))?)?;
    let mut docs = BTreeMap::new();
    let mut out = Vec::new();
    for row in default["jump"]["landing"]["landingAnimations"].as_array().into_iter().flatten() {
        if row["condition"] != "None" { continue; }
        let fragment = &row["fragment"];
        let name = text(&fragment["fragment"]);
        let Some(mut tags) = audio_scope_tags(&controller, name) else { continue };
        let Some(min_speed) = row["minVelocity"].as_f64() else { continue };
        let extra: Vec<_> = fragment["additionalTags"].as_array().into_iter().flatten()
            .filter_map(|s| s.as_str().map(str::to_owned)).collect();
        let mut for_view = |tags: &[String]| -> Result<Value> {
            let mut options = Vec::new();
            motion::adb(p4k, database, &BTreeSet::from([name.to_owned()]), tags, &mut BTreeSet::new(), &mut options, &mut docs)?;
            let Some(chosen) = motion::resolve(&options, name, tags, &extra) else { return Ok(Value::Null) };
            Ok(primary(&chosen["procedurals"]))
        };
        let third_person = for_view(&tags)?;
        tags.push("FP".into());
        let first_person = for_view(&tags)?;
        if !first_person.is_null() || !third_person.is_null() {
            out.push(json!({"min_speed": min_speed, "first_person": first_person, "third_person": third_person}));
        }
    }
    Ok(json!(out))
}

fn primary(procedurals: &Value) -> Value {
    for entry in procedurals.as_array().into_iter().flatten().filter(|p| p["type"] == "Audio") {
        let params = &entry["params"]["children"];
        let param = |name: &str| params.as_array().into_iter().flatten().find(|p| p["name"] == name)
            .map_or("", |p| text(&p["attributes"]["value"]));
        let trigger = param("StartTrigger");
        if !trigger.is_empty() {
            return json!({"trigger": trigger, "bone": param("AttachmentJoint")});
        }
    }
    Value::Null
}
