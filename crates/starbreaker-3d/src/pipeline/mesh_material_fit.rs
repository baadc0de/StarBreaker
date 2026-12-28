//! Choose the authored material that covers a mesh's drawn slots.
//! [`choose_material`] applies the same fallback to default and painted looks.

use std::borrow::Borrow;

use starbreaker_chunks::{ChunkFile, known_types::ivo::IVO_SKIN2};
use starbreaker_p4k::MappedP4k;

use crate::{Mesh, ivo::skin::SkinMesh, mtl::MtlFile};

pub(super) fn slots_used(slots: impl Iterator<Item = (u32, u32)>) -> u32 {
    slots
        .filter_map(|(slot, indices)| (indices >= 3).then_some(slot + 1))
        .max()
        .unwrap_or(0)
}

pub(super) fn mesh_slots(mesh: &Mesh) -> u32 {
    slots_used(
        mesh.submeshes
            .iter()
            .map(|submesh| (submesh.material_id, submesh.num_indices)),
    )
}

/// Read the authored slots of the same stream the mesh loader uses at this LOD.
pub(super) fn geometry_slots(p4k: &MappedP4k, geometry: &str, lod: u32) -> Option<u32> {
    let path = super::datacore_path_to_p4k(geometry);
    let stream = super::entity_export::resolve_companion_path(p4k, &path, lod);
    let bytes = crate::socpak::read_geometry_file(p4k, &stream)?;
    let ChunkFile::Ivo(ivo) = ChunkFile::from_bytes(&bytes).ok()? else {
        return None;
    };
    let chunk = ivo
        .chunks()
        .iter()
        .find(|chunk| chunk.chunk_type == IVO_SKIN2)?;
    let submeshes = SkinMesh::read_submesh_descriptors(ivo.chunk_data(chunk)).ok()?;
    Some(slots_used(submeshes.iter().map(|submesh| {
        (u32::from(submesh.mat_id), submesh.num_indices)
    })))
}

pub(super) fn covers_slots(material: &MtlFile, required: u32) -> bool {
    !material.material_set.sub_materials || material.materials.len() >= required as usize
}

pub(super) fn choose_material<T: Borrow<MtlFile>>(
    requested: T,
    required: u32,
    own: impl FnOnce() -> Option<T>,
) -> T {
    if covers_slots(requested.borrow(), required) {
        return requested;
    }
    own()
        .filter(|material| covers_slots(material.borrow(), required))
        .unwrap_or(requested)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_paint_materials_use_the_geometry_file_when_too_short() {
        let slots = slots_used([(0, 3), (2, 6), (19, 0)].into_iter());
        assert_eq!(slots, 3);
        let make = |name: &str, count: usize, sub_materials: bool| {
            let mut material =
                crate::mtl::parse_mtl(&crate::test_xml::encode(r#"<Material Shader="Illum"/>"#))
                    .unwrap();
            material
                .materials
                .resize(count, material.materials[0].clone());
            material.material_set.sub_materials = sub_materials;
            material.source_path = Some(name.to_owned());
            material
        };
        let own = || Some(make("mesh.mtl", 3, true));
        for requested in ["default.mtl", "paint.mtl"] {
            assert_eq!(
                choose_material(make(requested, 2, true), slots, own)
                    .source_path
                    .as_deref(),
                Some("mesh.mtl")
            );
            for (count, multi) in [(3, true), (1, false)] {
                assert_eq!(
                    choose_material(make(requested, count, multi), slots, || panic!(
                        "already fits"
                    ))
                    .source_path
                    .as_deref(),
                    Some(requested),
                );
            }
        }
    }
}
