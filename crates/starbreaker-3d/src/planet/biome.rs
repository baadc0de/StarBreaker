//! One biome of a planet: its ground layers with their textures and its object presets, joined from the planet's
//! `.ale` ([`super::layers`]) and the preset files ([`super::object_preset`]). [`Biome::meshes`] lists what to export,
//! [`read_mesh`] reads what one costs.
use std::collections::BTreeMap;

use serde::Serialize;
use starbreaker_p4k::MappedP4k;

use super::layers::{ColorGradient, GroundLayer, PlanetLayers, is_set};
use super::object_preset::{ObjectPreset, PresetFiles};
use crate::Error;
use crate::pipeline::palette::resolve_mtl_p4k_path;
use crate::pipeline::{datacore_path_to_p4k, resolve_companion_path};

/// Folders below which a planet names its textures (`StarCitizen.exe 4.10.201.48085 sub_142745740`).
const GROUND_FOLDER: &str = "textures/planets/surface/ground/";
const MEDIUM_FOLDER: &str = "textures/planets/surface/medium/";

#[derive(Debug, Clone, Serialize)]
pub struct Biome {
    pub name: String,
    /// First and last row (temperature) and column (humidity) of the climate tables that the biome has.
    pub temperature: [usize; 2],
    pub humidity: [usize; 2],
    /// Rows and columns of the climate tables, and how many of the cells the biome has.
    pub table_side: usize,
    pub cells: usize,
    pub ground_color: ColorGradient,
    pub bedrock_color: ColorGradient,
    pub bedrock_slope_cutoff: f32,
    pub layers: Vec<BiomeLayer>,
    pub presets: Vec<BiomePreset>,
    /// GUIDs of presets that the planet names and the archive lacks: nothing stands there.
    pub missing_presets: Vec<String>,
}

/// A ground layer of the biome.
#[derive(Debug, Clone, Serialize)]
pub struct BiomeLayer {
    /// Index into the planet's ground layers.
    pub index: usize,
    #[serde(flatten)]
    pub ground: GroundLayer,
    /// Climate cells of the biome that have the layer.
    pub cells: usize,
    pub textures: LayerTextures,
}

/// Archive paths, as a material would name them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerTextures {
    pub diffuse: String,
    /// Normal, with the smoothness in its alpha channel.
    pub normal: String,
    pub height: String,
    /// Normal of the medium scale; the planet has fewer of them than ground layers.
    pub medium_normal: Option<String>,
}

/// An object preset of the biome.
#[derive(Debug, Clone, Serialize)]
pub struct BiomePreset {
    pub path: String,
    pub places: Vec<PresetPlace>,
    /// Climate cells of the biome that name the preset.
    pub cells: usize,
    #[serde(flatten)]
    pub preset: ObjectPreset,
}

/// What brings a preset into a biome.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetPlace {
    /// One of the brush's preset sets.
    Set(usize),
    /// A ground layer (index into the planet's layers) that has a preset of its own.
    Layer(usize),
    River,
    Coast,
    Cliff,
    RockyBank,
}

/// A mesh of the biome with the material it is drawn with.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct BiomeMesh {
    pub mesh: String,
    /// `None`: the mesh's own ([`MeshFacts::own_material`]).
    pub material: Option<String>,
    /// Placed around spawn points, spread as ground cover, or both.
    pub object: bool,
    pub cover: bool,
}

impl Biome {
    /// Join the biome of a name (the name of a brush, in any case).
    pub fn read(planet: &PlanetLayers, presets: &PresetFiles, name: &str) -> Result<Self, Error> {
        let (index, brush) = planet
            .brushes
            .iter()
            .enumerate()
            .find(|(_, brush)| brush.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| Error::Other(format!("the planet has no biome {name}")))?;

        let cells: Vec<_> = planet.cells_of(index).collect();
        let (Some(temperature), Some(humidity)) =
            (span(cells.iter().map(|(row, _, _)| *row)), span(cells.iter().map(|(_, column, _)| *column)))
        else {
            return Err(Error::Other(format!("no climate of the planet has the biome {name}")));
        };

        let mut layers: Vec<BiomeLayer> = Vec::new();
        let mut places: Vec<(String, PresetPlace)> = Vec::new();
        for entry in &brush.surface_brush.layers {
            let ground = planet
                .ground
                .get(entry.layer)
                .ok_or_else(|| Error::Other(format!("{name} names ground layer {} of {}", entry.layer, planet.ground.len())))?;
            if !layers.iter().any(|layer| layer.index == entry.layer) {
                layers.push(BiomeLayer {
                    index: entry.layer,
                    ground: ground.clone(),
                    cells: cells.iter().filter(|(_, _, cell)| cell.layer == entry.layer).count(),
                    textures: layer_textures(&ground.texture, planet.medium_of(entry.layer))?,
                });
            }
            places.push((entry.preset.clone(), PresetPlace::Layer(entry.layer)));
        }
        for (set, entry) in brush.surface_brush.preset_sets.iter().enumerate() {
            places.extend(entry.presets.iter().map(|preset| (preset.guid.clone(), PresetPlace::Set(set))));
        }
        for (dressing, place) in [
            (&brush.river_dressing, PresetPlace::River),
            (&brush.coast_dressing, PresetPlace::Coast),
            (&brush.cliff_dressing, PresetPlace::Cliff),
            (&brush.rocky_bank_dressing, PresetPlace::RockyBank),
        ] {
            places.push((dressing.guid.clone(), place));
        }

        let mut biome_presets: Vec<BiomePreset> = Vec::new();
        let mut missing_presets: Vec<String> = Vec::new();
        for (guid, place) in places.into_iter().filter(|(guid, _)| is_set(guid)) {
            if let Some(known) = biome_presets.iter_mut().find(|known| known.preset.guid.eq_ignore_ascii_case(&guid)) {
                if !known.places.contains(&place) {
                    known.places.push(place);
                }
                continue;
            }
            let Some((path, preset)) = presets.get(&guid) else {
                if !missing_presets.iter().any(|known| known.eq_ignore_ascii_case(&guid)) {
                    missing_presets.push(guid);
                }
                continue;
            };
            biome_presets.push(BiomePreset {
                path: path.to_owned(),
                places: vec![place],
                cells: cells.iter().filter(|(_, _, cell)| cell.preset.eq_ignore_ascii_case(&guid)).count(),
                preset: preset.clone(),
            });
        }

        Ok(Self {
            name: brush.name.clone(),
            temperature,
            humidity,
            table_side: planet.side(),
            cells: cells.len(),
            ground_color: brush.surface_brush.color_gradient.clone(),
            bedrock_color: brush.bedrock_brush.color_gradient.clone(),
            bedrock_slope_cutoff: planet.bedrock_slope_cutoff,
            layers,
            presets: biome_presets,
            missing_presets,
        })
    }

    /// The meshes of the biome's presets, each with each of its materials once, by path.
    pub fn meshes(&self) -> Vec<BiomeMesh> {
        let mut meshes: BTreeMap<(String, Option<String>), BiomeMesh> = BTreeMap::new();
        let mut add = |mesh: &str, material: &str, cover: bool| {
            let (mesh, material) = (archive_name(mesh), material_file(material));
            let key = (mesh.to_ascii_lowercase(), material.as_deref().map(str::to_ascii_lowercase));
            let entry = meshes.entry(key).or_insert_with(|| BiomeMesh {
                mesh,
                material,
                object: false,
                cover: false,
            });
            entry.cover |= cover;
            entry.object |= !cover;
        };
        for group in self.presets.iter().flat_map(|preset| &preset.preset.groups) {
            group.objects.iter().for_each(|object| add(&object.mesh, &object.material, false));
            group.distribution.cover.iter().for_each(|cover| add(&cover.mesh, &cover.material, true));
        }
        meshes.into_values().collect()
    }
}

/// The first and the last of the values.
fn span(values: impl Iterator<Item = usize>) -> Option<[usize; 2]> {
    values.fold(None, |span, value| {
        let [first, last] = span.unwrap_or([value; 2]);
        Some([first.min(value), last.max(value)])
    })
}

/// The textures of a ground layer. The planet names the diffuse one, as the archive's `.dds` or as its `.tif` source;
/// the others stand beside it.
pub fn layer_textures(diffuse: &str, medium_normal: Option<&str>) -> Result<LayerTextures, Error> {
    layer_textures_in(GROUND_FOLDER, diffuse, medium_normal)
}

/// Projection layer maps are stored below the bedrock folder in the archive.
pub fn projection_layer_textures(diffuse: &str) -> Result<LayerTextures, Error> {
    layer_textures_in("textures/planets/surface/bedrock/", diffuse, None)
}

fn layer_textures_in(folder: &str, diffuse: &str, medium_normal: Option<&str>) -> Result<LayerTextures, Error> {
    let stem = diffuse
        .strip_suffix("_diff.dds")
        .or_else(|| diffuse.strip_suffix("_diff.tif"))
        .ok_or_else(|| Error::Other(format!("a ground layer names a _diff texture, not {diffuse}")))?;
    Ok(LayerTextures {
        diffuse: format!("{folder}{stem}_diff.dds"),
        normal: format!("{folder}{stem}_ddna.dds"),
        height: format!("{folder}{stem}_displ.dds"),
        medium_normal: medium_normal.filter(|name| !name.is_empty()).map(medium_normal_path),
    })
}

/// A body's medium-scale normal source, relative to the archive's Data directory.
pub fn medium_normal_path(name: &str) -> String {
    format!("{MEDIUM_FOLDER}{name}")
}

/// A path of a preset as the archive has it: some presets write two separators for one.
fn archive_name(path: &str) -> String {
    path.split(['/', '\\']).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("/")
}

/// A preset names a material with or without the extension; empty: the mesh's own.
fn material_file(name: &str) -> Option<String> {
    match archive_name(name) {
        name if name.is_empty() => None,
        name if name.to_ascii_lowercase().ends_with(".mtl") => Some(name),
        name => Some(format!("{name}.mtl")),
    }
}

/// What a mesh file says about itself.
#[derive(Debug, Clone, Serialize)]
pub struct MeshFacts {
    /// The material that the mesh names, for presets that name none.
    pub own_material: Option<String>,
    /// Triangles of each level of detail, the finest first.
    pub triangles: Vec<usize>,
    pub vertices: usize,
    /// Bounds in metres, Z up.
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// Read a mesh and its levels of detail. `None`: the archive has no such mesh (some presets name one).
pub fn read_mesh(p4k: &MappedP4k, mesh: &str) -> Result<Option<MeshFacts>, Error> {
    let path = datacore_path_to_p4k(mesh);
    let Some(entry) = p4k.entry_case_insensitive(&path) else { return Ok(None) };
    let own_material = own_material(&p4k.read(entry).map_err(Error::P4k)?, &path);
    let read = |path: &str| -> Result<crate::Mesh, Error> {
        let entry = p4k.entry_case_insensitive(path).ok_or_else(|| Error::FileNotFoundInP4k { path: path.to_owned() })?;
        crate::parse_skin_pair(&p4k.read(entry).map_err(Error::P4k)?, None)
    };
    let finest_path = resolve_companion_path(p4k, &path, 0);
    let finest = read(&finest_path)?;
    let mut triangles = vec![finest.indices.len() / 3];
    // Without a file for a level the finest one stands for it.
    for level in 1.. {
        let level_path = resolve_companion_path(p4k, &path, level);
        if level_path == finest_path {
            break;
        }
        triangles.push(read(&level_path)?.indices.len() / 3);
    }
    let (min, max) = bounds(&finest.positions).ok_or_else(|| Error::Other(format!("{mesh} has no vertices")))?;
    Ok(Some(MeshFacts { own_material, triangles, vertices: finest.positions.len(), min, max }))
}

/// The material that a mesh file names. Many rocks write it with a separator in front (`/Objects/…`), which
/// [`resolve_mtl_p4k_path`] does not expect.
fn own_material(mesh: &[u8], path: &str) -> Option<String> {
    let name = crate::mtl::extract_mtl_name(mesh)?;
    Some(archive_name(&resolve_mtl_p4k_path(&archive_name(&name), path)))
}

fn bounds(positions: &[[f32; 3]]) -> Option<([f32; 3], [f32; 3])> {
    let (first, rest) = positions.split_first()?;
    Some(rest.iter().fold((*first, *first), |(min, max), p| {
        (std::array::from_fn(|i| min[i].min(p[i])), std::array::from_fn(|i| max[i].max(p[i])))
    }))
}
