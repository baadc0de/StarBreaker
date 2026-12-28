//! Shared metadata-only rig discovery for entity export and catalogue, including geometry fallback.
use super::*;
use crate::animation::rig_sources::{RigSource, rig_namespace, rig_sources};
use starbreaker_datacore::{Database, query::value::Value, types::Record};
use starbreaker_p4k::MappedP4k;

pub(crate) fn discover_animation_sources(
    db: &Database,
    p4k: &MappedP4k,
    record: &Record,
    root_geometry: Option<&str>,
    children: &[crate::types::ResolvedNode],
    opts: &ExportOptions,
) -> Vec<RigSource> {
    let entity = db
        .resolve_string2(record.name_offset)
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_owned();
    let root = resolve_rig(p4k, &entity, root_geometry, || {
        entity_geometry_paths(db, record, opts).map(|(path, _)| path)
    })
    .map(|path| (entity.clone(), path));
    let rootless = root.is_none();
    let gear = if opts.include_attachments { query_landing_gear(db, record) } else { Vec::new() };
    let mut sources = rig_sources(root, gear.into_iter().filter_map(|gear| {
        let path = gear.geometry;
        let owner = path.rsplit('/').next().unwrap_or(&path).to_owned();
        resolve_rig(p4k, &owner, Some(&path), || Ok(path.clone())).map(|rig| (owner, rig))
    }));
    if opts.include_attachments {
        let vehicle = super::interior_interactions::query(db, record, "Components[VehicleComponentParams].vehicleDefinition").is_some();
        let mut placements = Vec::new();
        super::child_payload::collect_child_payload_specs(children, &entity, None, &mut placements);
        let dashboards = if vehicle { dashboard_controllers(db, p4k, record, &placements) } else { Default::default() };
        for placement in &placements {
            let node = placement.child;
            if !node.has_geometry { continue; }
            let Some(path) = resolve_rig(p4k, &node.entity_name, node.geometry_path.as_deref(), || {
                entity_geometry_paths(db, &node.record, opts).map(|(path, _)| path)
            }) else { continue };
            let port_path = placement.port_path.as_ref();
            let dashboard = port_path.and_then(|path| path.first())
                .and_then(|port| dashboards.get(&port.to_ascii_lowercase()));
            let controller = node.item_port_name.as_ref().and_then(|_| query_animation_controller_source(db, &node.record))
                .filter(|controller| !controller.animation_database.is_empty());
            let item_port_scope = vehicle && controller.is_none() && dashboard.is_none() && has_item_port_scope(db, &node.record);
            let scope_host = placement.loadout_parent.filter(|_| item_port_scope).and_then(|index| {
                let host = &placements[index];
                Some((host.child, host.port_path.as_deref()?))
            });
            let receiver_port_path = port_path.filter(|_| vehicle && controller.is_none() && dashboard.is_none()
                && (!item_port_scope || scope_host.is_some())).cloned();
            let namespace = if controller.is_some() {
                Some(rig_namespace(&node.entity_name, &path, None))
            } else if let Some((host, host_port)) = scope_host {
                Some(rig_namespace(&host.entity_name, host.geometry_path.as_deref().unwrap_or(""), Some(host_port)))
            } else {
                (rootless && receiver_port_path.is_none()).then(|| node.entity_name.clone())
            };
            // Gear and hull geometry have no item port. A seat can supply the controller for its dashboard.
            // An ItemPort scope registers this rig with the attach host's controller.
            let controller = dashboard.filter(|_| port_path.is_some_and(|path| path.len() == 1)).cloned().or(controller);
            let shared_state_clips = if receiver_port_path.is_some() && placement.loadout_parent.is_none() {
                super::attachable_animation::query_state_clips(db, &node.record)
            } else {
                Default::default()
            };
            sources.push(RigSource {
                owner_entity: node.entity_name.clone(),
                skeleton_path: path,
                is_root: false,
                of_vehicle: false,
                namespace,
                controller,
                receiver_port_path,
                shared_state_clips,
            });
        }
    }
    if opts.include_interior {
        let mut lights = crate::socpak::light_component::LightResolver::new(db);
        let interiors = load_interiors(db, p4k, record, opts, &mut lights, None);
        let by_geometry = interior_controllers_by_geometry(db, record, &interiors);
        for entry in interiors.unique_cgfs {
            let controller = entry.animation_controller.or_else(|| {
                by_geometry
                    .get(&geometry_key(&entry.cgf_path))
                    .cloned()
                    .flatten()
            });
            if let Some(controller) = controller {
                if let Some(path) = resolve_rig(p4k, &entry.name, Some(&entry.cgf_path), || {
                    Ok(entry.cgf_path.clone())
                }) {
                    sources.push(interior_source(&entry.cgf_path, path, controller));
                }
            }
        }
    }
    sources
}

/// The rig of an interior's geometry. Its placements are known by the geometry's path, and so is the owner of its clips.
fn interior_source(geometry: &str, skeleton_path: String, controller: crate::animation::AnimationControllerSource) -> RigSource {
    RigSource {
        owner_entity: geometry.to_owned(),
        namespace: Some(rig_namespace(geometry, &skeleton_path, None)),
        skeleton_path,
        is_root: false,
        of_vehicle: false,
        controller: Some(controller),
        receiver_port_path: None,
        shared_state_clips: Default::default(),
    }
}

fn has_item_port_scope(db: &Database, record: &Record) -> bool {
    use super::{interior_entities::field, interior_interactions::{query, text}};
    let Some(component) = query(db, record, "Components[SAnimationControllerParams]") else {
        return false;
    };
    let Some(scopes) = super::palette::get_value_array(&component, "ScopeContexts") else { return false };
    scopes.iter().any(|scope| {
        matches!(field(scope, "type"), Some(Value::Enum("ItemPort")))
            && field(scope, "scopeContext").and_then(text).is_some_and(|name| !name.is_empty())
    })
}

fn dashboard_controllers(
    db: &Database,
    p4k: &MappedP4k,
    root: &Record,
    placements: &[super::child_payload::ChildPayloadSpec<'_>],
) -> std::collections::HashMap<String, crate::animation::AnimationControllerSource> {
    use super::interior_interactions::{query, text};
    let routes = super::seat_controls::load(db, p4k, root);
    placements.iter().filter_map(|placement| {
        let [seat_port] = placement.port_path.as_deref()? else { return None };
        let port = routes.get(&seat_port.to_ascii_lowercase())?.dashboard_port.as_ref()?;
        let record = &placement.child.record;
        let seat = query(db, record, "Components[SCItemSeatParams]")?;
        let scope = super::interior_entities::field(&seat, "dashboardScopeContext").and_then(text)?;
        let database = super::interior_entities::field(&seat, "dashboardAnimationDatabase").and_then(text)?;
        if scope.is_empty() || database.is_empty() { return None; }
        let mut controller = query_animation_controller_source(db, record)?;
        controller.animation_database = database.to_owned();
        controller.own_contexts = vec![scope.to_owned()];
        Some((port.to_ascii_lowercase(), controller))
    }).collect()
}

/// The same primary-path then DataCore-record fallback as child payload loading.
fn resolve_rig(
    p4k: &MappedP4k,
    owner: &str,
    primary: Option<&str>,
    fallback: impl FnOnce() -> Result<String, Error>,
) -> Option<String> {
    let resolve = |path: &str| -> Result<String, Error> {
        let geometry = resolve_geometry_files(p4k, path)?;
        let primary = geometry
            .parts
            .first()
            .ok_or_else(|| Error::Other(format!("No geometry parts in {path}")))?;
        let rig = skeleton_source_paths(geometry.skeleton_path.as_deref(), &primary.path)
            .first()
            .map(|p| (*p).to_owned())
            .ok_or_else(|| Error::Other(format!("No rig source in {path}")))?;
        if p4k
            .entry_case_insensitive(&datacore_path_to_p4k(&rig))
            .is_none()
        {
            return Err(Error::Other(format!("Missing rig geometry: {rig}")));
        }
        Ok(rig)
    };
    if let Some(path) = primary {
        match resolve(path) {
            Ok(path) => return Some(path),
            Err(error) => log::warn!(
                "[anim] cannot resolve primary geometry for '{owner}': {error}; trying DataCore"
            ),
        }
    }
    match fallback().and_then(|path| resolve(&path)) {
        Ok(path) => Some(path),
        Err(Error::NoGeometryComponent { .. }) => None,
        Err(error) => {
            log::warn!("[anim] skipping unresolved rig '{owner}': {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_clips_of_an_interior_s_geometry_name_it_as_its_placements_do() {
        // A loadout's geometry has its file's stem for a name; its placements have the path (`cgf_path`).
        let geometry = "objects/gadgets/extinguisher.cdf";
        let source = interior_source(geometry, "objects/gadgets/extinguisher.chr".into(), Default::default());
        let mut collection = crate::animation::rig_sources::ClipCollection::default();
        collection.append(&source, serde_json::json!({ "name": "open", "bones": { "0x1": {} } }));
        let clip = &collection.clips[0].value;
        assert_eq!(clip["owner_entity"], geometry);
        assert_eq!(clip["display_name"], "Extinguisher — Open");
    }
    #[test]
    fn unresolved_child_geometry_uses_fallback_or_skips() {
        let archive = MappedP4k::open(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/clip_catalogue/rigs.zip"),
        )
        .unwrap();
        assert_eq!(
            resolve_rig(&archive, "child", Some("missing.cdf"), || Ok(
                "Objects/synthetic/good.chr".into()
            )),
            Some("Objects/synthetic/good.chr".into())
        );
        assert!(
            resolve_rig(&archive, "child", Some("missing.cdf"), || Ok(
                "also_missing.cdf".into()
            ))
            .is_none()
        );
        assert_eq!(
            resolve_rig(&archive, "child", None, || Ok(
                "Objects/synthetic/good.chr".into()
            )),
            Some("Objects/synthetic/good.chr".into())
        );
    }
}

// IncludedObjects can carry raw geometry only. Resolve its controller by an exact
// DataCore geometry relationship; conflicting authored controllers remain unresolved.
fn geometry_key(path: &str) -> String {
    path.replace('\\', "/")
        .to_ascii_lowercase()
        .trim_start_matches("data/")
        .to_owned()
}
fn interior_controllers_by_geometry(
    db: &Database,
    root: &Record,
    interiors: &LoadedInteriors,
) -> std::collections::HashMap<String, Option<crate::animation::AnimationControllerSource>> {
    let wanted: std::collections::HashSet<_> = interiors
        .unique_cgfs
        .iter()
        .filter(|e| {
            e.animation_controller.is_none() && e.cgf_path.to_ascii_lowercase().ends_with(".cga")
        })
        .map(|e| geometry_key(&e.cgf_path))
        .collect();
    let mut found: std::collections::HashMap<
        String,
        Option<crate::animation::AnimationControllerSource>,
    > = std::collections::HashMap::new();
    if wanted.is_empty() {
        return found;
    }
    let Ok(path) = db.compile_path::<String>(
        root.struct_id(),
        "Components[SGeometryResourceParams].Geometry.Geometry.Geometry.path",
    ) else {
        return found;
    };
    for record in db
        .records()
        .iter()
        .filter(|r| r.struct_id() == root.struct_id())
    {
        let Ok(Some(geometry)) = db.query_single::<String>(&path, record) else {
            continue;
        };
        let key = geometry_key(&geometry);
        if !wanted.contains(&key) {
            continue;
        }
        let Some(controller) = query_animation_controller_source(db, record)
            .filter(|c| !c.animation_database.is_empty())
        else {
            continue;
        };
        found
            .entry(key)
            .and_modify(|existing| {
                match existing {
                    Some(shared) if shared.same_files(&controller) => shared.keep_shared_tags(&controller),
                    _ => *existing = None,
                }
            })
            .or_insert(Some(controller));
    }
    found
}
