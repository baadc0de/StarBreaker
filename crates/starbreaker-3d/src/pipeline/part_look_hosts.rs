//! Resolve controller boundaries in the item-port hierarchy. [`ShipLooks::plan_parts`]
//! selects default and painted looks before child meshes are loaded in parallel.

use std::collections::{HashMap, HashSet};

use starbreaker_datacore::{material_variants::item_tags, types::CigGuid};

use super::super::{child_payload::ChildPayloadSpec, paint_port::paint_selector};
use super::{
    Database, Nodes, PartKind, PartLookCacheKey, PartLooks, PartPlan, Record, Selection, ShipLooks,
    Value, components, get_value_field, paint_for_part, same_path, select, selected_nodes,
};
use crate::types::ResolvedNode;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PortContainer {
    Absent,
    Item,
    Controller,
}

impl PortContainer {
    pub(super) fn query(db: &Database, record: &Record) -> Self {
        let containers = db
            .compile_path::<Value>(
                record.struct_id(),
                "Components[SItemPortContainerComponentParams]",
            )
            .ok()
            .and_then(|path| db.query_no_references(&path, record).ok())
            .unwrap_or_default();
        let mut kind = Self::Absent;
        for container in &containers {
            if matches!(container, Value::Object { .. }) {
                if get_value_field(container, "masterController")
                    .is_some_and(|controller| !matches!(controller, Value::Null))
                {
                    return Self::Controller;
                }
                kind = Self::Item;
            }
        }
        kind
    }
}

struct ControllerLooks {
    equipped_tag: Option<String>,
    default: Nodes,
    /// Looks under outer paints whose tags reach this controller.
    paints: Vec<Option<Nodes>>,
}

impl ShipLooks {
    pub(crate) fn plan_parts(
        &self,
        db: &Database,
        specs: &[ChildPayloadSpec<'_>],
    ) -> Vec<PartPlan> {
        let mut plans = Vec::with_capacity(specs.len());
        let mut controllers: HashMap<usize, ControllerLooks> = HashMap::new();
        let mut host_for_children = Vec::with_capacity(specs.len());
        let mut ports_by_record = HashMap::new();
        let mut warned_geometry = HashSet::new();

        for (index, spec) in specs.iter().enumerate() {
            let child = spec.child;
            let local_host = spec
                .loadout_parent
                .and_then(|parent| host_for_children[parent]);
            if child.item_port_name.is_none() && child.record.id == self.id {
                host_for_children.push(local_host);
                plans.push(self.xml_plan());
                continue;
            }
            let ports = *ports_by_record
                .entry(child.record.id)
                .or_insert_with(|| PortContainer::query(db, &child.record));
            let is_controller = ports == PortContainer::Controller;
            host_for_children.push(if is_controller {
                Some(index)
            } else {
                local_host
            });

            let local = local_host.map(|host| &controllers[&host]);
            let direct_port = child.item_port_name.is_some();
            let package_port = direct_port && spec.loadout_parent.is_none();
            let local_tag = local
                .filter(|_| direct_port && spec.loadout_parent == local_host)
                .and_then(|host| host.equipped_tag.as_deref());
            let equipped_tag = is_controller
                .then(|| equipped_paint(db, &child.children))
                .flatten();
            let tag = equipped_tag.as_deref().or(if package_port {
                self.equipped_tag.as_deref()
            } else {
                local_tag
            });

            let components = components(db, &child.record);
            let flagged = |name| {
                components.iter().any(|component| {
                    matches!(get_value_field(component, name), Some(Value::Bool(true)))
                })
            };
            let kind = PartKind::from_record_flags(
                flagged("rootOverridePaint"),
                flagged("inheritMaterialFromSpawnHost"),
                ports,
                self.has_controller || local.is_some(),
            );
            let follows_root = kind == PartKind::Follower && local.is_none();
            let mut own = |tag| part_nodes(db, child, &components, tag, &mut warned_geometry);
            let base = own(tag);
            let host = local.map_or(&self.default, |host| &host.default);
            let mut default = select(kind, host, &base.nodes);
            if follows_root
                && default.from_host
                && let (Some(palette), Some(root_palette)) =
                    (default.palette.as_ref(), self.root_palette.as_ref())
                && palette.same_appearance(root_palette)
            {
                default.palette = Some(root_palette.clone());
            }
            // A controller's fitted paint stays equipped when its carrier changes paint.
            let receives_package_tag = package_port && equipped_tag.is_none();
            let mut paints = Vec::new();
            let mut controller_paints = Vec::new();
            for (tag_index, (paint_tag, root)) in self.paints.iter().enumerate() {
                let part = receives_package_tag.then(|| own(Some(paint_tag)));
                if child.has_geometry {
                    let host = match kind {
                        PartKind::Follower if follows_root => Some(root),
                        PartKind::Follower => {
                            local.and_then(|host| host.paints[tag_index].as_ref())
                        }
                        _ => None,
                    };
                    if let Some(paint) =
                        part.as_ref()
                            .or_else(|| host.map(|_| &base))
                            .and_then(|part| {
                                paint_for_part(tag_index, kind, host.unwrap_or(root), part)
                            })
                    {
                        paints.push(paint);
                    }
                }
                if is_controller {
                    controller_paints.push(part.map(|part| part.nodes));
                }
            }

            plans.push(PartPlan {
                default,
                manifest: PartLooks {
                    follows_root,
                    keep_material: false,
                    paints,
                },
                cache_key: PartLookCacheKey {
                    host: local_host,
                    tag: tag.map(str::to_owned),
                    xml_part: false,
                },
            });
            if is_controller {
                controllers.insert(
                    index,
                    ControllerLooks {
                        equipped_tag,
                        default: base.nodes,
                        paints: controller_paints,
                    },
                );
            }
        }
        plans
    }
}

fn equipped_paint(db: &Database, children: &[ResolvedNode]) -> Option<String> {
    let paint = children.iter().find(|child| {
        child
            .item_port_name
            .as_ref()
            .is_some_and(|port| port.to_ascii_lowercase().contains("paint"))
    })?;
    let tags = item_tags(db, &paint.record);
    paint_selector(&tags).map(str::to_owned)
}

fn part_nodes<'a>(
    db: &Database,
    child: &ResolvedNode,
    components: &[Value<'a>],
    tag: Option<&str>,
    warned: &mut HashSet<CigGuid>,
) -> Selection<'a> {
    let selection = selected_nodes(db, components, tag);
    if let Some(geometry) = selection.tagged_geometry
        && child
            .geometry_path
            .as_deref()
            .is_some_and(|base| !same_path(geometry, base))
        && warned.insert(child.record.id)
    {
        log::warn!(
            "{} has a paint that names another geometry ({geometry}); keeping its base mesh",
            child.entity_name,
        );
    }
    selection
}
