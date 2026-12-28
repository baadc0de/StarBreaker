//! Interior mesh layout compatibility and deterministic variant names.
//! [`InteriorMeshLayout::from_view`] describes the triangles and sidecar slots
//! written by the mesh view. [`InteriorMeshLayout::can_serve`] checks whether
//! a placement can use those slots with its own sidecar.

use super::{DecomposedMaterialView, ExportFormat, insert_stem_suffix};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Hash)]
pub(super) struct InteriorMeshLayout {
    triangles: u64,
    slots: Vec<Option<usize>>,
    sidecar_names: Vec<String>,
    blend_names: Vec<Option<String>>,
}

impl InteriorMeshLayout {
    pub(super) fn from_view(view: &DecomposedMaterialView, format: ExportFormat) -> Self {
        let mut triangles = DefaultHasher::new();
        view.mesh.indices.hash(&mut triangles);
        let mut slots = Vec::new();
        let mut blend_names = Vec::new();
        for submesh in &view.mesh.submeshes {
            (
                submesh.node_parent_index,
                submesh.first_index,
                submesh.num_indices,
                submesh.first_vertex,
                submesh.num_vertices,
            )
                .hash(&mut triangles);
            let source = submesh.source_material_id.unwrap_or(submesh.material_id);
            let ordinal = view.sidecar_original_indices.binary_search(&source).ok();
            slots.push(ordinal);
            if format == ExportFormat::Blend {
                let name = submesh.material_name.as_ref().or_else(|| {
                    let materials = view
                        .glb_materials
                        .as_ref()
                        .or(view.sidecar_materials.as_ref())?;
                    materials
                        .materials
                        .get(submesh.material_id as usize)
                        .map(|material| &material.name)
                });
                blend_names.push(name.cloned());
            }
        }
        let sidecar_names = view
            .sidecar_materials
            .iter()
            .flat_map(|mtl| &mtl.materials)
            .map(|material| material.name.clone())
            .collect();
        Self {
            triangles: triangles.finish(),
            slots,
            sidecar_names,
            blend_names,
        }
    }

    pub(super) fn can_serve(&self, other: &Self, format: ExportFormat) -> bool {
        if self.triangles != other.triangles || self.slots != other.slots {
            return false;
        }
        if format == ExportFormat::Blend {
            return self.blend_names == other.blend_names;
        }
        // GLBs carry sidecar ordinals. A consumer that also looks up source
        // names can keep using an ordinal when the old name is absent from
        // the new sidecar. A name reused at another ordinal would bind wrong.
        self.slots.iter().flatten().all(|&ordinal| {
            let name = &self.sidecar_names[ordinal];
            name.is_empty()
                || other.sidecar_names[ordinal] == *name
                || !other
                    .sidecar_names
                    .iter()
                    .any(|other| other.eq_ignore_ascii_case(name))
        })
    }

    pub(super) fn variant_path(&self, base: &str) -> String {
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        insert_stem_suffix(base, &format!("_layout_{:016x}", hasher.finish()))
    }
}
