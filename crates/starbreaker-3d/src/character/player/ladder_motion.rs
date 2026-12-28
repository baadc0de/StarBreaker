//! Resolves the player's authored ladder contact configuration and unarmed
//! mount, climb, slide, look and dismount fragments through the regular Mannequin resolver.
use super::{
    blend_space, loadouts::read, motion, ports, sources::Sources,
    xml::{self, Result, error},
};
use serde_json::{Value, json};
use starbreaker_datacore::{
    Database,
    loadout::EntityIndex,
    types::{CigGuid, Record},
};
use starbreaker_p4k::MappedP4k;
use std::collections::BTreeSet;

const JUMP: &str = "MotionJumpV2";

fn jump_launch(p4k: &MappedP4k, db: &Database, fragments: &[Value]) -> Result<Option<Value>> {
    let Some(launch) = motion::resolve(fragments, JUMP, &[], &ports::words("backward_hip+JumpStageArc")) else {
        return Ok(None);
    };
    let Some(space) = launch["layers"][0]["animation"].as_str() else { return Ok(None) };
    let skeleton = super::super::body::actor_skeleton_path(db, "male").ok_or_else(|| error("no player skeleton"))?;
    let sources = Sources::new(p4k, &skeleton)?;
    let Some(path) = sources.files.get(space) else { return Ok(None) };
    let blend = blend_space::parse(&xml::parse(&read(p4k, path)?)?)?;
    let axis = |key| blend["dimensions"].as_array()?.iter().position(|dim| dim["name"] == key);
    let (Some(angle), Some(speed)) = (axis("TravelAngle"), axis("MoveSpeed")) else { return Ok(None) };
    // At the edge of the blend space, the moving example facing away from travel is the back hop.
    let example = blend["examples"].as_array().into_iter().flatten().filter_map(|row| {
        let speed = row["params"][speed].as_f64()?;
        (speed > 0.0).then_some((row, row["params"][angle].as_f64()?.abs(), speed))
    }).max_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)));
    let Some((example, _, _)) = example else { return Ok(None) };
    let mut launch = launch.clone();
    launch["state"] = json!("jump_launch");
    launch["layers"][0]["blend_space_source"] = json!(path);
    launch["layers"][0]["animation"] = example["clip"].clone();
    let authored_rate = launch["layers"][0]["speed"].as_f64().ok_or_else(|| error("missing jump animation rate"))?;
    let sample_rate = example["playback_scale"].as_f64().ok_or_else(|| error("missing jump sample rate"))?;
    launch["layers"][0]["speed"] = json!(authored_rate * sample_rate);
    Ok(Some(launch))
}

pub(crate) fn definition(db: &Database, record: &Record) -> Option<Value> {
    let class = ports::query(db, record, "Components[LadderComponentParams]").ok()?;
    class.is_object().then_some(class)
}

pub(crate) fn apply_overrides(
    definition: &mut Value,
    overrides: &std::collections::BTreeMap<String, String>,
) {
    for (key, raw) in overrides {
        let field = key.split('.').try_fold(&mut *definition, |object, member| object.get_mut(member));
        if let Some(field) = field {
            match field {
                Value::Bool(_) => {
                    let value = match raw.as_str() {
                        "1" => Some(true),
                        "0" => Some(false),
                        text => text.parse().ok(),
                    };
                    if let Some(value) = value {
                        *field = json!(value);
                    }
                }
                Value::Number(_) => {
                    if let Ok(value) = raw.parse::<f64>()
                        && let Some(number) = serde_json::Number::from_f64(value)
                    {
                        *field = Value::Number(number);
                    }
                }
                _ => {}
            }
        }
    }
}

pub(crate) fn resolve(p4k: &MappedP4k, db: &Database, index: &EntityIndex) -> Result<Value> {
    let actor = index
        .find_record(super::super::body::PLAYER_ACTOR)
        .ok_or_else(|| error("Player record missing for ladder fragments"))?;
    let reference = ports::query(
        db,
        actor,
        "Components[SActorComponentParams].ladderConfigV2",
    )?;
    let config = if reference.is_object() {
        reference
    } else {
        let record = reference
            .as_str()
            .and_then(|value| value.parse::<CigGuid>().ok())
            .and_then(|id| db.record_by_id(&id))
            .ok_or_else(|| error("Missing Player actor ladderConfigV2 record"))?;
        starbreaker_datacore::query::record_json::record_json(db, record)
            .map_err(|failure| error(failure.to_string()))?
    };
    let controller = ports::query(db, actor, "Components[SAnimatedCharacterComponentParams]")?;
    let database = controller["animDatabase3P"]
        .as_str()
        .filter(|path| !path.is_empty())
        .ok_or_else(|| error("Player actor has no third-person animation database"))?;
    const MOUNT: &str = "LadderGetOnV2";
    const CLIMB: &str = "LadderClimbV2";
    const DISMOUNT: &str = "LadderGetOffV2";
    const SLIDE: &str = "LadderSlideV2";
    const LOOK: &str = "LadderLookAroundV2";
    const FALL: &str = "MotionFallV2";
    let requests = [
        ("mount_bottom", MOUNT, "up+walk"),
        ("mount_top", MOUNT, "lfoot+down+walk"),
        ("climb", CLIMB, "loop+up+walk"),
        ("dismount_bottom", DISMOUNT, "down+walk"),
        ("dismount_back_left", DISMOUNT, "lfoot+up+walk"),
        ("dismount_back_right", DISMOUNT, "rfoot+up+walk"),
        ("dismount_left_left", DISMOUNT, "lfoot+upleft+walk"),
        ("dismount_left_right", DISMOUNT, "rfoot+upleft+walk"),
        ("dismount_right_left", DISMOUNT, "lfoot+upright+walk"),
        ("dismount_right_right", DISMOUNT, "rfoot+upright+walk"),
        ("mount_front_left", MOUNT, "lfoot+midfront+run"),
        ("mount_front_right", MOUNT, "rfoot+midfront+run"),
        ("mount_left_left", MOUNT, "lfoot+midleft+run"),
        ("mount_left_right", MOUNT, "rfoot+midleft+run"),
        ("mount_right_left", MOUNT, "lfoot+midright+run"),
        ("mount_right_right", MOUNT, "rfoot+midright+run"),
        ("dismount_mid_left_left", DISMOUNT, "lfoot+midleft+run"),
        ("dismount_mid_left_right", DISMOUNT, "rfoot+midleft+run"),
        ("dismount_mid_right_left", DISMOUNT, "lfoot+midright+run"),
        ("dismount_mid_right_right", DISMOUNT, "rfoot+midright+run"),
        ("mount_jump_left", MOUNT, "lfoot+jumpon+run"),
        ("mount_jump_right", MOUNT, "rfoot+jumpon+run"),
        ("mount_fall_left", MOUNT, "lfoot+fallon+run"),
        ("mount_fall_right", MOUNT, "rfoot+fallon+run"),
        ("slide_enter_left", SLIDE, "lfoot+slideLoop"),
        ("slide_enter_right", SLIDE, "rfoot+slideLoop"),
        ("slide_stop_left", SLIDE, "lfoot+slideExit"),
        ("slide_stop_right", SLIDE, "rfoot+slideExit"),
        ("slide_dismount", SLIDE, "slideDismount"),
        ("look_left", LOOK, "lfoot"),
        ("look_right", LOOK, "rfoot"),
        ("jump_fall", FALL, "FromJump+FallStageLoop"),
    ];
    let mut fragments = Vec::new();
    motion::adb(
        p4k,
        database,
        &BTreeSet::from([MOUNT.into(), CLIMB.into(), DISMOUNT.into(), SLIDE.into(), LOOK.into(), JUMP.into(), FALL.into()]),
        &[],
        &mut BTreeSet::new(),
        &mut fragments,
        &mut Default::default(),
    )?;
    let mut actions = requests
        .into_iter()
        .filter_map(|(state, fragment, tags)| {
            let mut chosen =
                motion::resolve(&fragments, fragment, &[], &ports::words(tags))?.clone();
            chosen["state"] = json!(state);
            Some(chosen)
        })
        .collect::<Vec<_>>();
    match jump_launch(p4k, db, &fragments) {
        Ok(Some(launch)) => actions.push(launch),
        Ok(None) => {}
        Err(failure) => log::warn!("[ladder] jump launch: {failure}"),
    }
    // Both feet enter the same cyclic clip after their own entry animation.
    // Expose it as an action so every traversal-clip reader can load it.
    if let Some(entry) = actions.iter().find(|row| row["state"] == "slide_enter_left")
        && let Some(layer) = entry["layers"].as_array().and_then(|layers| layers.get(1))
        && layer["loop"] == true
    {
        let mut cycle = entry.clone();
        cycle["state"] = json!("slide_loop");
        cycle["layers"] = json!([layer]);
        cycle["procedurals"] = json!([]);
        actions.push(cycle);
    }
    Ok(json!({"config": config, "actions": actions}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "opens the installed archive"]
    fn live_ladder_move_fragments() {
        let found = starbreaker_common::discover::find_p4k().expect("installed archive");
        let p4k = MappedP4k::open(found.path).unwrap();
        let bytes = p4k.read_file(r"Data\Game2.dcb").unwrap();
        let db = Database::from_bytes(&bytes).unwrap();
        let data = resolve(&p4k, &db, &EntityIndex::new(&db)).unwrap();
        let actions = data["actions"].as_array().unwrap();
        let action = |state: &str| {
            actions.iter().find(|row| row["state"] == state).unwrap_or_else(|| panic!("missing {state}"))
        };
        for side in ["left", "right"] {
            for entry in ["front", "left", "right", "jump", "fall"] {
                assert_eq!(action(&format!("mount_{entry}_{side}"))["fragment"], "LadderGetOnV2");
            }
            // A get-off tag that the database lacks resolves to another direction's fragment, so the clips must differ.
            let clip = |state: &str| action(&format!("{state}_{side}"))["layers"][0]["animation"].clone();
            let exits = ["dismount_mid_left", "dismount_mid_right", "dismount_left", "dismount_right"].map(clip);
            for (index, exit) in exits.iter().enumerate() {
                assert!(exit.is_string() && !exits[..index].contains(exit), "{exits:?}");
            }
            for exit in ["mid_left", "mid_right"] {
                let row = action(&format!("dismount_{exit}_{side}"));
                assert_eq!(row["fragment"], "LadderGetOffV2");
                assert!(row["procedurals"].as_array().unwrap().iter().any(|entry| entry["type"] == "PositionAdjust"));
            }
            assert_eq!(action(&format!("look_{side}"))["fragment"], "LadderLookAroundV2");
            let slide = action(&format!("slide_enter_{side}"));
            assert_eq!(slide["layers"].as_array().unwrap().len(), 2);
            assert_eq!(slide["layers"][1]["loop"], true);
            assert_eq!(slide["layers"][1]["animation"], action("slide_loop")["layers"][0]["animation"]);
            assert_eq!(action(&format!("slide_stop_{side}"))["fragment"], "LadderSlideV2");
        }
        assert_eq!(action("slide_dismount")["fragment"], "LadderSlideV2");
        assert_eq!(action("jump_launch")["fragment"], JUMP);
        assert!(action("jump_launch")["layers"][0]["blend_space_source"].is_string());
        assert_eq!(action("jump_fall")["layers"][0]["loop"], true);
        // The class carries the switch that a placement sets for its highest middle deck.
        let class = EntityIndex::new(&db).find_record("Ladder").and_then(|record| definition(&db, record)).unwrap();
        assert!(class["autoDismountOnHighestMidPointWhenNoTopAvailable"].is_boolean());
    }

    #[test]
    fn ladder_instance_fields_override_only_their_class_values() {
        let mut definition = json!({"height": 5.0, "side": false, "untouched": 2.0, "nested": {"walking": 1.0, "running": 1.5}});
        apply_overrides(
            &mut definition,
            &[
                ("height".to_owned(), "3.25".to_owned()),
                ("side".to_owned(), "1".to_owned()),
                ("untouched".to_owned(), "NaN".to_owned()),
                ("missing".to_owned(), "1".to_owned()),
                ("nested".to_owned(), "1".to_owned()),
                ("nested.walking".to_owned(), "0.5".to_owned()),
            ]
            .into(),
        );
        assert_eq!(
            definition,
            json!({"height": 3.25, "side": true, "untouched": 2.0, "nested": {"walking": 0.5, "running": 1.5}})
        );
    }
}
