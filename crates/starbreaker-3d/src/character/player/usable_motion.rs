//! The player's fragments for the uses of a usable (a seat's Sit, a bed's Lie Down), from the same actor database and
//! ordered tag rules as the seats' of a cockpit. The query has no state tags: an entry for an AI, or for a scope of its
//! own such as the look layer, asks for one and does not match.
use super::{motion, seat_motion, xml::Result};
use crate::types::Usable;
use serde_json::{Value, json};
use starbreaker_datacore::{Database, loadout::EntityIndex};
use starbreaker_p4k::MappedP4k;
use std::collections::BTreeSet;

const USABLE: &str = "usable";
const USABLE_IDLE: &str = "usable_idle";
/// The first of the numbered idle poses that the client collects (StarCitizen.exe 4.10.201.48085 sub_14529cc40).
const IDLE_POSE: &str = "idlePose_1";

pub(crate) struct UsableMotion {
    fragments: Vec<Value>,
}

impl UsableMotion {
    pub(crate) fn new(p4k: &MappedP4k, db: &Database, index: &EntityIndex) -> Result<Self> {
        let mut fragments = Vec::new();
        motion::adb(
            p4k,
            &seat_motion::player_database(db, index)?,
            &BTreeSet::from([USABLE.into(), USABLE_IDLE.into()]),
            &[],
            &mut BTreeSet::new(),
            &mut fragments,
            &mut Default::default(),
        )?;
        Ok(Self { fragments })
    }

    /// The usable with the player's fragments. A use that the player cannot enter and leave is left out, and with its
    /// last use a slot; `None` when no slot remains.
    pub(crate) fn resolve(&self, mut usable: Usable) -> Option<Usable> {
        for slot in &mut usable.slots {
            for entry in &mut slot.uses {
                entry.actions = actions(&self.fragments, &entry.tags, entry.stance.as_deref());
            }
            slot.uses.retain(|entry| !entry.actions.is_empty());
        }
        usable.slots.retain(|slot| !slot.uses.is_empty());
        (!usable.slots.is_empty()).then_some(usable)
    }
}

/// The fragments of one use, by state; empty without one to enter and one to exit. Entering also asks for the stance
/// that it ends in (StarCitizen.exe 4.10.201.48085 sub_14626d730).
fn actions(fragments: &[Value], tags: &[String], stance: Option<&str>) -> Vec<Value> {
    let query = |more: &[String]| [tags, more].concat();
    let mut enter: Vec<String> = stance.map(|s| format!("targetstance_{}", s.to_ascii_lowercase())).into_iter().collect();
    enter.push("enter".into());
    let enter = options(fragments, "enter", USABLE, query(&enter));
    let exit = options(fragments, "exit", USABLE, query(&["exit".into()]));
    if enter.is_empty() || exit.is_empty() {
        return Vec::new();
    }
    [enter, options(fragments, "idle", USABLE_IDLE, query(&[IDLE_POSE.into()])), exit].concat()
}

/// Every option of the fragment that the query finds: the entries of its file with its tags, in the file's order.
fn options(fragments: &[Value], state: &str, name: &str, query: Vec<String>) -> Vec<Value> {
    let Some(first) = motion::resolve(fragments, name, &[], &query) else { return Vec::new() };
    let set = |tags: &Value| -> BTreeSet<String> {
        tags.as_array().into_iter().flatten().filter_map(|tag| Some(tag.as_str()?.to_ascii_lowercase())).collect()
    };
    let same = |entry: &&Value| {
        entry["fragment"] == first["fragment"]
            && entry["source"] == first["source"]
            && set(&entry["tags"]) == set(&first["tags"])
            && set(&entry["frag_tags"]) == set(&first["frag_tags"])
    };
    let written = |entry: &Value| {
        let mut entry = entry.clone();
        entry["state"] = json!(state);
        entry["look_layer"] = json!(false);
        entry["query_tags"] = json!([]);
        entry["query_frag_tags"] = json!(query);
        entry
    };
    fragments.iter().filter(same).map(written).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{UsableExit, UsableSlot, UsableUse, ViewLimits};

    fn entry(guid: &str, source: &str, fragment: &str, tags: &[&str], frag_tags: &[&str]) -> Value {
        json!({"fragment": fragment, "guid": guid, "source": source, "tags": tags, "frag_tags": frag_tags,
            "layers": [{"animation": guid, "layer": 0}], "procedurals": []})
    }
    fn motion() -> UsableMotion {
        UsableMotion {
            fragments: vec![
                entry("ai", "npc", USABLE, &["AI"], &["perch", "enter"]),
                entry("look", "a", USABLE, &["scope_LookAimPose"], &["perch", "enter"]),
                entry("in1", "a", USABLE, &[], &["perch", "plain", "enter"]),
                entry("in2", "a", USABLE, &[], &["Plain", "perch", "enter"]),
                entry("less", "a", USABLE, &[], &["perch", "enter"]),
                entry("in3", "a", USABLE, &[], &["perch", "plain", "enter"]),
                entry("other", "b", USABLE, &[], &["perch", "plain", "enter"]),
                entry("out", "a", USABLE, &[], &["perch", "exit"]),
                entry("doze", "a", USABLE, &[], &["doze", "enter"]),
                entry("idle", "a", USABLE_IDLE, &[], &["perch", "idlePose_1"]),
            ],
        }
    }
    fn place(helper: &str, uses: &[(&str, &[&str])]) -> UsableSlot {
        let uses = uses.iter().map(|(interaction, tags)| UsableUse {
            interaction: (*interaction).into(),
            stance: Some("Seated".into()),
            tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
            actions: Vec::new(),
        });
        UsableSlot {
            helper: helper.into(),
            points: vec![0, 2],
            fragment_tags: vec!["plain".into()],
            view_limits: ViewLimits { min_yaw: Some(-45.0), max_yaw: Some(45.0), ..Default::default() },
            holster_weapon: true,
            exit: UsableExit { interaction: Some("Leave".into()), on_input: true, on_movement: false },
            uses: uses.collect(),
        }
    }
    fn guids(entry: &UsableUse, state: &str) -> Vec<String> {
        let of_state = entry.actions.iter().filter(|a| a["state"] == state);
        of_state.map(|a| a["guid"].as_str().unwrap().to_owned()).collect()
    }

    #[test]
    fn a_state_has_every_option_of_the_entry_that_wins_and_none_of_an_ai() {
        let usable = Usable { archetype: None, slots: vec![place("$a", &[("Perch", &["nest", "perch", "plain"])])] };
        let usable = motion().resolve(usable).unwrap();
        let entry = &usable.slots[0].uses[0];
        assert_eq!(guids(entry, "enter"), ["in1", "in2", "in3"]);
        assert_eq!(guids(entry, "idle"), ["idle"]);
        assert_eq!(guids(entry, "exit"), ["out"]);
        assert_eq!(entry.actions[0]["query_frag_tags"], json!(["nest", "perch", "plain", "targetstance_seated", "enter"]));
        assert_eq!(entry.actions[4]["query_frag_tags"], json!(["nest", "perch", "plain", "exit"]));
    }

    #[test]
    fn a_use_without_an_entry_or_an_exit_is_left_out_and_with_its_last_use_the_slot() {
        let (perch, doze, nod): (&[&str], &[&str], &[&str]) = (&["perch"], &["doze"], &["nod"]);
        let usable = |slots: Vec<UsableSlot>| motion().resolve(Usable { archetype: None, slots });
        let found = usable(vec![place("$a", &[("Doze", doze), ("Perch", perch), ("Nod", nod)]), place("$b", &[("Doze", doze)])]).unwrap();
        assert_eq!(found.slots.len(), 1);
        assert_eq!(found.slots[0].uses.iter().map(|u| u.interaction.as_str()).collect::<Vec<_>>(), ["Perch"]);
        assert!(usable(vec![place("$b", &[("Doze", doze), ("Nod", nod)])]).is_none());
    }

    #[test]
    fn a_usable_is_written_in_the_contracts_shape() {
        let usable = Usable { archetype: Some("Nest".into()), slots: vec![place("$a", &[("Perch", &["perch"])])] };
        let action = |state: &str, entry: Value, query: &[&str]| {
            let mut entry = entry;
            entry["state"] = json!(state);
            entry["look_layer"] = json!(false);
            entry["query_tags"] = json!([]);
            entry["query_frag_tags"] = json!(query);
            entry
        };
        assert_eq!(
            serde_json::to_value(motion().resolve(usable).unwrap()).unwrap(),
            json!({
                "archetype": "Nest",
                "slots": [{
                    "helper": "$a",
                    "points": [0, 2],
                    "fragment_tags": ["plain"],
                    "view_limits": {"min_yaw": -45.0, "max_yaw": 45.0},
                    "holster_weapon": true,
                    "exit": {"interaction": "Leave", "on_input": true, "on_movement": false},
                    "uses": [{
                        "interaction": "Perch",
                        "stance": "Seated",
                        "actions": [
                            action("enter", entry("less", "a", USABLE, &[], &["perch", "enter"]), &["perch", "targetstance_seated", "enter"]),
                            action("idle", entry("idle", "a", USABLE_IDLE, &[], &["perch", "idlePose_1"]), &["perch", "idlePose_1"]),
                            action("exit", entry("out", "a", USABLE, &[], &["perch", "exit"]), &["perch", "exit"]),
                        ]
                    }]
                }]
            })
        );
    }
}
