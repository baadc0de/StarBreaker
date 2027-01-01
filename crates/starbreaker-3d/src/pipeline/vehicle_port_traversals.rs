//! Placed interaction links through a vehicle's loadout ports, with sparse .soc port overrides.
use serde_json::Value;

use super::interaction_graph::{RecordGraph, flag};
use super::interior_interactions::{ClassFacts, InteractionResolver, vehicle_port_links};
use crate::types::{EntityOverrides, ItemPortLink, ResolvedNode, SendableInteraction};

#[derive(Debug, Clone)]
enum Operation {
    Forward {
        source: Option<String>,
        target: String,
    },
    Tagged,
}

/// An operation at an ItemPort node, with the path to each port in the class tree.
#[derive(Debug, Clone)]
pub(super) struct PortTraversal {
    ports: Vec<(Vec<usize>, String)>,
    operation: Operation,
}

/// Forward links match a sendable interaction's tag against the receiver's Linkable entries.
/// StarCitizen.exe 4.10.201.48085 sub_1428fc3d0.
pub(super) fn linkable_interactions(
    graph: &RecordGraph,
    tag: &dyn Fn(&Value) -> Option<String>,
) -> Vec<SendableInteraction> {
    graph
        .shared_interactions()
        .iter()
        .filter_map(|interaction| {
            if !flag(interaction, "Linkable") {
                return None;
            }
            Some(SendableInteraction {
                name: text(interaction, "Name")?.to_owned(),
                linking_tag: Some(tag(interaction.get("LinkingTag")?)?),
            })
        })
        .collect()
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str().filter(|s| !s.is_empty())
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

pub(super) fn port_traversals(graph: &RecordGraph) -> Vec<PortTraversal> {
    fn walk(
        graph: &RecordGraph,
        nodes: &[Value],
        path: &mut Vec<usize>,
        ports: &mut Vec<(Vec<usize>, String)>,
        result: &mut Vec<PortTraversal>,
    ) {
        for (index, node) in nodes.iter().enumerate() {
            let Some(kind) = node.get("entityTraversingType") else {
                continue;
            };
            if text(kind, "_Type_") != Some("SEntityTraversingNodeTypeItemPort") {
                continue;
            }
            path.push(index);
            ports.push((
                path.clone(),
                text(kind, "itemPortName").unwrap_or_default().into(),
            ));
            for exec in list(node, "executeNodes") {
                let operation = match text(exec, "_Type_") {
                    Some("SInteractionLinkExecuteCreateInteractionLinkNode") => {
                        Operation::Forward {
                            source: graph.interaction_name(exec.get("localInteraction")),
                            target: text(exec, "linkedInteractionName")
                                .unwrap_or_default()
                                .into(),
                        }
                    }
                    Some("SEntityTraversingNodeExecuteLinkAllTaggedInteractions") => {
                        Operation::Tagged
                    }
                    _ => continue,
                };
                result.push(PortTraversal {
                    ports: ports.clone(),
                    operation,
                });
            }
            walk(graph, list(node, "nextNodes"), path, ports, result);
            ports.pop();
            path.pop();
        }
    }

    let mut result = Vec::new();
    if let Some(tree) = graph.component("SEntityTraversingTreeParams") {
        for (i, root) in list(tree, "TraversingNodes").iter().enumerate() {
            let kind = root
                .get("entityTraversingType")
                .and_then(|v| text(v, "_Type_"));
            if matches!(
                kind,
                Some(
                    "SEntityTraversingNodeTypeZoneHostVehicle"
                        | "SEntityTraversingNodeTypeZoneHostEntity"
                        | "SEntityTraversingNodeTypeRootEntity"
                )
            ) {
                walk(
                    graph,
                    list(root, "nextNodes"),
                    &mut vec![i],
                    &mut Vec::new(),
                    &mut result,
                );
            }
        }
    }
    result
}

fn occupant<'a>(mut children: &'a [ResolvedNode], path: &str) -> Option<&'a ResolvedNode> {
    let mut item = None;
    for port in path.split('/') {
        if port.is_empty() {
            return None;
        }
        let mut matches = children.iter().filter(|child| {
            child
                .item_port_name
                .as_deref()
                .is_some_and(|p| p.eq_ignore_ascii_case(port))
        });
        let child = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        children = &child.children;
        item = Some(child);
    }
    item
}

fn class_traversals<'a>(facts: &'a ClassFacts, overrides: &EntityOverrides) -> &'a [PortTraversal] {
    if overrides.replaces_traversal_tree {
        &[]
    } else {
        &facts.port_traversals
    }
}

fn effective_port_path(ports: &[(Vec<usize>, String)], overrides: &[(Vec<usize>, String)]) -> Option<String> {
    let segments: Option<Vec<_>> = ports
        .iter()
        .map(|(index, port)| match overrides.iter().find(|(i, _)| i == index) {
            Some((_, replacement)) => (!replacement.is_empty()).then_some(replacement.as_str()),
            None => Some(port.as_str()),
        })
        .collect();
    Some(segments?.join("/"))
}

fn tagged_links(
    port: &str,
    sendable: &[SendableInteraction],
    linkable: &[SendableInteraction],
) -> Vec<ItemPortLink> {
    let mut links = Vec::new();
    for send in sendable {
        let Some(tag) = send.linking_tag.as_deref() else { continue };
        for receive in linkable {
            if receive.linking_tag.as_deref() == Some(tag) {
                links.push(ItemPortLink {
                    source_slot: send.name.clone(),
                    target_port: port.to_owned(),
                    target_slot: receive.name.clone(),
                });
            }
        }
    }
    links
}

pub(super) fn placed_port_links(
    resolver: &mut InteractionResolver,
    vehicle: Option<&[ResolvedNode]>,
    facts: &ClassFacts,
    overrides: &EntityOverrides,
    traversal_links: &[crate::types::TraversalLink],
    label: &str,
) -> Vec<ItemPortLink> {
    let warn = |port: &str, reason: &str| {
        log::warn!(
            "[interior] {label} ({}): traversal to port {port:?}: {reason}",
            facts.record_name
        );
    };
    let append = |links: &mut Vec<ItemPortLink>, link: ItemPortLink| {
        if !links.contains(&link) {
            links.push(link);
        }
    };
    let mut links = Vec::new();
    for (index, entry) in facts.item_port_entries.iter().enumerate() {
        let port = match overrides.item_port_overrides.iter().find(|(i, _)| *i == index) {
            Some((_, port)) if port.is_empty() => continue,
            Some((_, port)) => port,
            None => &entry.target_port,
        };
        let Some(link) = entry.with_port(port) else {
            log::warn!(
                "[interior] {label} ({}): unresolved item-port link at index {index} to port {port:?}",
                facts.record_name,
            );
            continue;
        };
        if vehicle.is_some_and(|children| occupant(children, port).is_none()) {
            warn(port, "no unique loadout item for the item-port link");
        } else {
            links.push(link);
        }
    }
    for (index, port) in &overrides.item_port_overrides {
        if *index >= facts.item_port_entries.len() {
            log::warn!(
                "[interior] {label} ({}): item-port override to port {port:?} has no class entry at index {index}",
                facts.record_name,
            );
        }
    }
    let Some(vehicle) = vehicle else {
        if !overrides.replaces_traversal_tree {
            for link in &facts.door_port_links {
                append(&mut links, link.clone());
            }
        }
        return links;
    };

    for traversal in class_traversals(facts, overrides) {
        let Some(effective) = effective_port_path(&traversal.ports, &overrides.traversal_ports) else { continue };
        let target = occupant(vehicle, &effective);

        match &traversal.operation {
            Operation::Forward {
                source: Some(source),
                target: slot,
            } if !slot.is_empty() => {
                if target.is_some() {
                    append(
                        &mut links,
                        ItemPortLink {
                            source_slot: source.clone(),
                            target_port: effective,
                            target_slot: slot.clone(),
                        },
                    );
                } else {
                    warn(&effective, "no unique loadout item");
                }
            }
            Operation::Forward { .. } => warn(&effective, "unresolved interaction name"),
            Operation::Tagged => {
                let Some(target) = target else {
                    warn(&effective, "no unique loadout item");
                    continue;
                };
                let Some(receiver) = resolver.class(Some(&target.record.id.to_string())) else {
                    warn(&effective, "no class for loadout item");
                    continue;
                };
                let tagged = tagged_links(
                    &effective, &facts.sendable_interactions, &receiver.linkable_interactions,
                );
                if tagged.is_empty()
                    && facts
                        .sendable_interactions
                        .iter()
                        .any(|send| send.linking_tag.is_some())
                {
                    warn(&effective, "no linkable interaction with a matching tag");
                }
                for link in tagged {
                    append(&mut links, link);
                }
            }
        }
    }
    for link in vehicle_port_links(traversal_links, label) {
        if occupant(vehicle, &link.target_port).is_some() {
            append(&mut links, link);
        } else {
            warn(&link.target_port, "no unique loadout item");
        }
    }
    links
}

#[cfg(test)]
#[path = "vehicle_port_traversals_tests.rs"]
mod tests;
