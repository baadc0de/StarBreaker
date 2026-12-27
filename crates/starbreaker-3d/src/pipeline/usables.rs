//! The places of an entity class's usable that hold a user (`SActorUsableParams`), read from its record JSON as
//! authored (the seats of a sofa, the edge and the mattress of a bed). Nothing here consults a class, an archetype or
//! an interaction by name.
//!
//! - [`read`]: every alignment slot with a link, its interaction points, limits and exit, and the uses that an
//!   interaction starts there, each with the fragment tags that it is asked with. The fragments themselves are the
//!   player's: [`crate::character::player::UsableMotion`].
//! - [`channel_tag`]: the tag of a use channel's archetype, which is a record of its own.

use serde_json::Value;
use starbreaker_datacore::database::Database;
use starbreaker_datacore::types::CigGuid;

use super::interaction_graph::{RecordGraph, flag};
use crate::types::{InteractionPoint, Usable, UsableExit, UsableSlot, UsableUse, ViewLimits};

/// The entries of a list field; a list can hold nulls.
fn list<'j>(value: &'j Value, field: &str) -> impl Iterator<Item = &'j Value> + use<'j> {
    value.get(field).and_then(Value::as_array).into_iter().flatten().filter(|entry| !entry.is_null())
}

fn text<'j>(value: &'j Value, field: &str) -> Option<&'j str> {
    value.get(field).and_then(Value::as_str).filter(|text| !text.is_empty())
}

/// The tags of a `standard+left` field.
fn tags(value: &Value, field: &str) -> Vec<String> {
    let words = text(value, field).unwrap_or_default().split(|c: char| c == '+' || c.is_whitespace());
    words.filter(|tag| !tag.is_empty()).map(str::to_string).collect()
}

/// `UseChannelArchetype.fragmentTag` of a `useChannelArchetype` reference (`sit`).
pub(super) fn channel_tag(db: &Database, archetype: &Value) -> Option<String> {
    let id = text(archetype, "_RecordId_")?.parse::<CigGuid>().ok()?;
    let tag = super::interior_interactions::query(db, db.record_by_id(&id)?, "fragmentTag")?;
    super::interior_interactions::text(&tag).filter(|tag| !tag.is_empty()).map(str::to_string)
}

/// The class's usable, without the fragments of its uses; `None` when no slot of it has a link and a use for the player.
pub(super) fn read(graph: &RecordGraph, channel_tag: &dyn Fn(&Value) -> Option<String>) -> Option<Usable> {
    let component = graph.component("SActorUsableParams")?;
    let slots: Vec<UsableSlot> = list(component, "alignmentSlots")
        .filter(|slot| text(slot, "linkMode").is_some_and(|mode| mode != "NoLink"))
        .filter(|slot| slot.get("canPlayerUse").and_then(Value::as_bool) != Some(false))
        .map(|slot| UsableSlot {
            helper: text(slot, "helperName").unwrap_or_default().to_string(),
            points: points(graph, slot),
            fragment_tags: tags(slot, "fragmentTag"),
            view_limits: view_limits(slot),
            holster_weapon: slot.get("enterParams").is_some_and(|enter| flag(enter, "holsterWeapon")),
            exit: exit(graph, slot),
            uses: uses(graph, component, slot, channel_tag),
        })
        .filter(|slot| !slot.uses.is_empty())
        .collect();
    let archetype = component.get("archetype").and_then(|archetype| text(archetype, "_RecordName_"));
    (!slots.is_empty()).then(|| Usable {
        archetype: archetype.map(|name| name.rsplit('.').next().unwrap_or(name).to_string()),
        slots,
    })
}

/// The positions, in the class's `InteractionPoints`, of the points that the slot lists.
fn points(graph: &RecordGraph, slot: &Value) -> Vec<usize> {
    let position = |id: &str| graph.interaction_points().iter().position(|point| text(point, "_Pointer_") == Some(id));
    list(slot, "interactionPoints").filter_map(|point| position(RecordGraph::pointer_id(Some(point))?)).collect()
}

/// The usable of a placement with `points`: its slots name only these. A point without an interaction is none of them, nor
/// one that the instance clears.
pub(super) fn at_points(mut usable: Usable, points: &[InteractionPoint]) -> Usable {
    for slot in &mut usable.slots {
        slot.points.retain(|index| points.iter().any(|point| point.index == *index));
    }
    usable
}

fn view_limits(slot: &Value) -> ViewLimits {
    let limit = |field: &str| slot.get("viewParams")?.get(field)?.as_f64();
    ViewLimits {
        min_yaw: limit("viewLimitYawMin"),
        max_yaw: limit("viewLimitYawMax"),
        min_pitch: limit("viewLimitPitchMin"),
        max_pitch: limit("viewLimitPitchMax"),
    }
}

fn exit(graph: &RecordGraph, slot: &Value) -> UsableExit {
    slot.get("exitParams").map_or_else(UsableExit::default, |exit| UsableExit {
        interaction: graph.interaction_name(exit.get("exitInteraction")),
        on_input: flag(exit, "inputExit"),
        on_movement: flag(exit, "exitOnMovement"),
    })
}

/// The use channels of every use slot that lead to `slot` and that an interaction starts, in authored order. The client
/// takes the first one of an interaction (StarCitizen.exe 4.10.201.48085 sub_1461af430), so there is no second.
fn uses(graph: &RecordGraph, component: &Value, slot: &Value, channel_tag: &dyn Fn(&Value) -> Option<String>) -> Vec<UsableUse> {
    let mut out: Vec<UsableUse> = Vec::new();
    let Some(id) = text(slot, "_Pointer_") else { return out };
    for use_slot in list(component, "useSlots") {
        for channel in list(use_slot, "useChannelInstances") {
            let Some(interaction) = graph.interaction_name(channel.get("interaction")) else { continue };
            let leads_here = list(channel, "alignmentSlots").any(|slot| RecordGraph::pointer_id(Some(slot)) == Some(id));
            if !leads_here || out.iter().any(|known| known.interaction == interaction) {
                continue;
            }
            let stance = [channel, use_slot, slot].into_iter().filter_map(|v| text(v, "stance")).find(|s| *s != "Unset");
            // The tags that the client asks with (sub_14624ec60).
            let mut asked: Vec<String> = Vec::new();
            for tag in [
                tags(component, "fragmentTag"),
                channel.get("useChannelArchetype").and_then(channel_tag).into_iter().collect(),
                tags(use_slot, "additionalFragmentTags"),
                tags(slot, "fragmentTag"),
                tags(channel, "fragmentTag"),
            ]
            .into_iter()
            .flatten()
            {
                if !asked.iter().any(|known| known.eq_ignore_ascii_case(&tag)) {
                    asked.push(tag);
                }
            }
            out.push(UsableUse { interaction, stance: stance.map(str::to_string), tags: asked, actions: Vec::new() });
        }
    }
    out
}

#[cfg(test)]
#[path = "usables_tests.rs"]
mod tests;
