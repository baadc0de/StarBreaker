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
    Inverse(Vec<String>),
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
                    // The inverse operation syncs the placed entity when the linked item acts.
                    // StarCitizen.exe 4.10.201.48085 sub_1428aa510.
                    Some("SInverseInteractionLinkExecuteCreateInteractionLinkNode") => {
                        Operation::Inverse(
                            list(exec, "inverseInteractionEntries")
                                .iter()
                                .filter_map(|e| {
                                    text(e.get("interactionEntry")?, "Name").map(str::to_owned)
                                })
                                .collect(),
                        )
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

pub(super) fn placed_port_links(
    resolver: &mut InteractionResolver,
    vehicle: Option<&[ResolvedNode]>,
    facts: &ClassFacts,
    overrides: &EntityOverrides,
    traversal_links: &[crate::types::TraversalLink],
    label: &str,
) -> Vec<ItemPortLink> {
    let mut links = facts.item_port_links.clone();
    let Some(vehicle) = vehicle else { return links };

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
    let class_traversals = if overrides.replaces_traversal_tree {
        &[][..]
    } else {
        &facts.port_traversals
    };
    for traversal in class_traversals {
        let authored = traversal
            .ports
            .iter()
            .map(|(_, p)| p.as_str())
            .collect::<Vec<_>>()
            .join("/");
        let effective = traversal
            .ports
            .iter()
            .map(|(index, port)| {
                overrides
                    .traversal_ports
                    .iter()
                    .find(|(i, _)| i == index)
                    .map_or(port.as_str(), |(_, p)| p)
            })
            .collect::<Vec<_>>()
            .join("/");
        let target = occupant(vehicle, &effective);

        match &traversal.operation {
            Operation::Inverse(names) => {
                if effective == authored {
                    continue;
                }
                // The switch's explicit outbound slots follow the same item as its inverse sync.
                links.retain_mut(|link| {
                    if !link.target_port.eq_ignore_ascii_case(&authored)
                        || !names.contains(&link.source_slot)
                    {
                        return true;
                    }
                    if target.is_none() {
                        warn(
                            &effective,
                            "no unique loadout item for the overridden command",
                        );
                        return false;
                    }
                    link.target_port.clone_from(&effective);
                    true
                });
            }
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
                let mut matched = false;
                for send in &facts.sendable_interactions {
                    if send.linking_tag.is_none() {
                        continue;
                    }
                    for receive in &receiver.linkable_interactions {
                        if send.linking_tag == receive.linking_tag {
                            matched = true;
                            append(
                                &mut links,
                                ItemPortLink {
                                    source_slot: send.name.clone(),
                                    target_port: effective.clone(),
                                    target_slot: receive.name.clone(),
                                },
                            );
                        }
                    }
                }
                if !matched
                    && facts
                        .sendable_interactions
                        .iter()
                        .any(|send| send.linking_tag.is_some())
                {
                    warn(&effective, "no linkable interaction with a matching tag");
                }
            }
        }
    }
    for link in vehicle_port_links(traversal_links) {
        if occupant(vehicle, &link.target_port).is_some() {
            append(&mut links, link);
        } else {
            warn(&link.target_port, "no unique loadout item");
        }
    }
    links
}
