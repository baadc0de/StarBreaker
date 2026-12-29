//! Export of a biome as a decomposed package: its meshes with their materials as one scene, side by side, the
//! textures of its ground layers, and `biome.json` beside `scene.json` with the rules that place them. Meshes,
//! materials and textures go the way of every other package.
use serde::Serialize;
use starbreaker_datacore::database::Database;
use starbreaker_p4k::MappedP4k;

use super::biome::{Biome, BiomeLayer, BiomeMesh, MeshFacts, read_mesh};
use crate::Error;
use crate::decomposed::{GlossFile, LooseTextures, package_scene_path};
use crate::pipeline::{DecomposedExport, ExportOptions, ExportedFile, ExportedFileKind, PlacedMesh, placed_meshes_to_decomposed};

/// Space between two meshes of the scene, metres.
const GAP: f32 = 1.0;

/// `biome.json`.
#[derive(Serialize)]
struct Manifest<'a> {
    biome: &'a Biome,
    /// The package's files for the biome's layers, in their order.
    layer_files: Vec<LayerFiles>,
    meshes: Vec<MeshEntry>,
}

/// `null`: the archive has no such texture.
#[derive(Serialize)]
struct LayerFiles {
    index: usize,
    diffuse: Option<String>,
    normal: Option<String>,
    /// `smoothness` or `roughness`, whichever the file holds; neither key without one.
    #[serde(flatten)]
    gloss: Option<GlossFile>,
    height: Option<String>,
    medium_normal: Option<String>,
}

#[derive(Serialize)]
struct MeshEntry {
    #[serde(flatten)]
    mesh: BiomeMesh,
    /// `null`: the archive has no such mesh; the scene leaves it out.
    facts: Option<MeshFacts>,
}

/// Export a biome under a package name.
pub fn export_biome(
    db: &Database,
    p4k: &MappedP4k,
    biome: &Biome,
    package: &str,
    opts: &ExportOptions,
) -> Result<DecomposedExport, Error> {
    let meshes = biome
        .meshes()
        .into_iter()
        .map(|mesh| Ok(MeshEntry { facts: read_mesh(p4k, &mesh.mesh)?, mesh }))
        .collect::<Result<Vec<_>, Error>>()?;
    let present: Vec<_> =
        meshes.iter().filter_map(|entry| entry.facts.as_ref().map(|facts| (&entry.mesh, facts))).collect();
    let bounds: Vec<_> = present.iter().map(|(_, facts)| (facts.min, facts.max)).collect();
    let placed: Vec<_> = present
        .into_iter()
        .zip(side_by_side(&bounds))
        .map(|((mesh, facts), position)| PlacedMesh {
            mesh: mesh.mesh.clone(),
            material: mesh.material.clone().or_else(|| facts.own_material.clone()),
            position,
        })
        .collect();
    let mut export = placed_meshes_to_decomposed(db, p4k, &placed, package, opts, false)?;

    let mut textures = LooseTextures::new(p4k, opts);
    let layer_files = biome.layers.iter().map(|layer| layer_files(layer, &mut textures)).collect();
    for file in textures.into_files() {
        // A material of the biome may name a layer's texture too.
        if !export.files.iter().any(|known| known.relative_path.eq_ignore_ascii_case(&file.relative_path)) {
            export.files.push(file);
        }
    }

    let scene = package_scene_path(package, opts);
    let folder = scene.strip_suffix("scene.json").ok_or_else(|| Error::Other(format!("no package folder in {scene}")))?;
    export.files.push(ExportedFile {
        relative_path: format!("{folder}biome.json"),
        bytes: serde_json::to_vec_pretty(&Manifest { biome, layer_files, meshes })?,
        kind: ExportedFileKind::PackageManifest,
    });
    Ok(export)
}

fn layer_files(layer: &BiomeLayer, textures: &mut LooseTextures) -> LayerFiles {
    let sources = &layer.textures;
    LayerFiles {
        index: layer.index,
        diffuse: textures.picture(&sources.diffuse),
        normal: textures.normal(&sources.normal),
        gloss: textures.gloss(&sources.normal),
        height: textures.picture(&sources.height),
        medium_normal: sources.medium_normal.as_deref().and_then(|source| textures.normal(source)),
    }
}

/// Origins for meshes of the given bounds: rows along X of about the same length as all rows are deep, every mesh
/// standing on the ground, none touching another.
fn side_by_side(bounds: &[([f32; 3], [f32; 3])]) -> Vec<[f32; 3]> {
    let extent = |axis: usize| bounds.iter().map(move |(min, max)| max[axis] - min[axis] + GAP);
    let row_length = extent(0).zip(extent(1)).map(|(x, y)| x * y).sum::<f32>().sqrt().max(extent(0).fold(0., f32::max));
    let (mut x, mut y, mut depth) = (0f32, 0f32, 0f32);
    bounds
        .iter()
        .map(|(min, max)| {
            let size = [max[0] - min[0], max[1] - min[1]];
            if x > 0. && x + size[0] > row_length {
                (x, y, depth) = (0., y + depth + GAP, 0.);
            }
            let origin = [x - min[0], y - min[1], -min[2]];
            x += size[0] + GAP;
            depth = depth.max(size[1]);
            origin
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{GlossFile, LayerFiles, side_by_side};

    #[test]
    fn a_layer_names_its_gloss_by_what_the_file_holds() {
        let layer = |gloss| {
            let none = LayerFiles { index: 3, diffuse: None, normal: None, gloss, height: None, medium_normal: None };
            let mut json = serde_json::to_value(none).unwrap();
            json.as_object_mut().unwrap().retain(|_, value| value.is_string());
            json
        };
        assert_eq!(layer(Some(GlossFile::Smoothness("a.dds".into()))), serde_json::json!({ "smoothness": "a.dds" }));
        assert_eq!(layer(Some(GlossFile::Roughness("a.png".into()))), serde_json::json!({ "roughness": "a.png" }));
        assert_eq!(layer(None), serde_json::json!({}));
    }

    #[test]
    fn meshes_stand_on_the_ground_and_apart() {
        let bounds = [
            ([-1., -1., -0.5], [1., 1., 3.]),
            ([0., 0., 0.], [4., 2., 1.]),
            ([-2., 1., 1.], [-1., 5., 2.]),
            ([-0.5, -0.5, 0.], [0.5, 0.5, 9.]),
        ];
        let origins = side_by_side(&bounds);
        let placed: Vec<_> = bounds
            .iter()
            .zip(&origins)
            .map(|((min, max), o)| ([0, 1, 2].map(|i| min[i] + o[i]), [0, 1, 2].map(|i| max[i] + o[i])))
            .collect();
        for (i, (min, max)) in placed.iter().enumerate() {
            assert_eq!(min[2], 0.);
            for (other_min, other_max) in &placed[..i] {
                assert!((0..2).any(|axis| min[axis] > other_max[axis] || other_min[axis] > max[axis]), "{placed:?}");
            }
        }
        assert!(placed.iter().any(|(min, _)| min[1] > 0.), "one row only: {placed:?}");
        assert!(side_by_side(&[]).is_empty());
    }
}
