//! What covers the ground of a planet, as its `.ale` file describes it: ground texture layers, brushes (biomes) and
//! the climate tables that select them. [`PlanetLayers::read`] reads a planet, [`PlanetLayers::at`] answers what one
//! climate gets.
use serde::{Deserialize, Serialize};
use starbreaker_chunks::ChunkFile;
use starbreaker_p4k::{MappedP4k, P4kArchive};

use crate::Error;
use crate::pipeline::datacore_path_to_p4k;

/// Type of the `.ale` chunk that holds the planet's description as JSON.
const PLANET_JSON_CHUNK: u16 = 0x11;
/// An entry of the ground texture table: the layer in the low five bits, the surface group above them
/// (`PLANET_GROUNDLAYERID_BITMASK` and `PLANET_SURFACEGROUP_SHIFT` of the game's `PlanetTerrainShading` shader).
const LAYER_MASK: u8 = 0x1f;
const SURFACE_GROUP_SHIFT: u32 = 5;
/// A cell of the brush table that no brush was painted into.
const NO_BRUSH: u8 = 255;
/// The last medium normal map that a ground layer selects (`ApplyMediumNormals` in the game's
/// `PlanetTerrainSurfaceShading` shader; bedrock always has the first).
const LAST_MEDIUM_LAYER: usize = 14;

/// One of the planet's ground texture layers.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GroundLayer {
    /// The diffuse texture, below the ground texture folder (see [`super::biome::layer_textures`]).
    #[serde(rename(deserialize = "textureName"))]
    pub texture: String,
    #[serde(rename(deserialize = "surfaceTypeName"))]
    pub surface_type: String,
    #[serde(rename(deserialize = "surfaceGroupName"))]
    pub surface_group: String,
    #[serde(rename(deserialize = "bIsBedrock"))]
    pub bedrock: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct MediumLayer {
    #[serde(rename = "textureName")]
    texture: String,
}

/// The two colours a brush varies between (RGBA, 0–255).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ColorGradient {
    #[serde(rename(deserialize = "gradientColorA"))]
    pub a: [u8; 4],
    #[serde(rename(deserialize = "gradientColorB"))]
    pub b: [u8; 4],
}

/// An object preset by its GUID, with its weight within its set.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WeightedPreset {
    pub probability: f32,
    pub guid: String,
}

/// Object presets that are placed together; a brush gives each of its climate cells one such set.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PresetSet {
    pub probability: f32,
    #[serde(rename(deserialize = "weightedObjectPresets"))]
    pub presets: Vec<WeightedPreset>,
}

/// A ground layer of a brush; a brush gives each of its climate cells one.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WeightedLayer {
    pub probability: f32,
    /// Smoothness of the ground where the layer lies, 0–255.
    #[serde(rename(deserialize = "glossiness"))]
    pub gloss: u8,
    /// Index into [`PlanetLayers::ground`].
    #[serde(rename(deserialize = "layerIndex"))]
    pub layer: usize,
    /// The object preset that replaces the brush's sets where the layer lies; all zeros: none.
    #[serde(rename(deserialize = "objectPresetGUID"))]
    pub preset: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct SurfaceBrush {
    pub color_gradient: ColorGradient,
    #[serde(rename(deserialize = "blendedObjectPresets"))]
    pub preset_sets: Vec<PresetSet>,
    #[serde(rename(deserialize = "weightedLayerTextures"))]
    pub layers: Vec<WeightedLayer>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct BedrockBrush {
    pub color_gradient: ColorGradient,
}

/// Object preset for a special place (river, coast, …); all zeros: none.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Dressing {
    pub guid: String,
}

/// A biome: a painted region of the climate tables with its colours, ground layers and object presets.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct Brush {
    pub name: String,
    pub surface_brush: SurfaceBrush,
    pub bedrock_brush: BedrockBrush,
    pub river_dressing: Dressing,
    pub coast_dressing: Dressing,
    pub cliff_dressing: Dressing,
    pub rocky_bank_dressing: Dressing,
}

/// What the climate tables hold for one temperature and humidity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClimateCell {
    /// Index into [`PlanetLayers::brushes`]; `None` where the planet has no biome for the climate.
    pub brush: Option<usize>,
    /// Index into [`PlanetLayers::ground`].
    pub layer: usize,
    /// Index into [`PlanetLayers::surface_groups`].
    pub surface_group: usize,
    /// The object preset's GUID.
    pub preset: String,
    /// Colour of the ground (RGB) and its smoothness (A), 0–255.
    pub ground: [u8; 4],
    /// The same for bedrock.
    pub bedrock: [u8; 4],
}

/// The ground description of one planet.
#[derive(Debug)]
pub struct PlanetLayers {
    pub ground: Vec<GroundLayer>,
    /// Normal maps of the medium scale, below the medium texture folder.
    pub medium: Vec<String>,
    pub brushes: Vec<Brush>,
    pub surface_groups: Vec<String>,
    /// Slope (1 − cosine of the angle to the vertical) from which on the ground is bedrock.
    pub bedrock_slope_cutoff: f32,
    presets: Vec<String>,
    tables: Tables,
}

#[derive(Deserialize)]
struct File {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    #[serde(rename = "General")]
    general: General,
    #[serde(rename = "biomeAccumulationParams")]
    accumulation: Accumulation,
    #[serde(rename = "brushIDLUT")]
    brush: Table<u8>,
    #[serde(rename = "groundTexIDLUT")]
    layer: Table<u8>,
    #[serde(rename = "objectPresetLUT")]
    preset: Table<u8>,
    #[serde(rename = "nearColorGlossLUT")]
    ground: ColorTable,
    #[serde(rename = "bedrockColorGlossLUT")]
    bedrock: ColorTable,
}

type Table<T> = Vec<Vec<T>>;

/// The colour tables come with their mip levels.
#[derive(Deserialize)]
struct ColorTable {
    mip0: Table<[u8; 4]>,
}

/// Tables of one square size; the row is the temperature, the column the humidity.
#[derive(Debug)]
struct Tables {
    brush: Table<u8>,
    layer: Table<u8>,
    preset: Table<u8>,
    ground: Table<[u8; 4]>,
    bedrock: Table<[u8; 4]>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct General {
    brushes: Vec<Brush>,
    texture_layers: TextureLayers,
    #[serde(rename = "uniqueObjectPresetsGUIDs")]
    presets: Vec<String>,
    #[serde(rename = "tSphere")]
    sphere: Sphere,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TextureLayers {
    ground_layers: Vec<GroundLayer>,
    medium_layers: Vec<MediumLayer>,
}

#[derive(Deserialize)]
struct Sphere {
    #[serde(rename = "fBedrockSlopeCutoff")]
    bedrock_slope_cutoff: f32,
}

#[derive(Deserialize)]
struct Accumulation {
    #[serde(rename = "surfaceParams")]
    groups: Vec<SurfaceGroup>,
}

#[derive(Deserialize)]
struct SurfaceGroup {
    name: String,
}

impl PlanetLayers {
    /// Read the planet of an object container (`Data/ObjectContainers/…/<body>.socpak`).
    pub fn read(p4k: &MappedP4k, socpak: &str) -> Result<Self, Error> {
        let container = p4k.read_file(&datacore_path_to_p4k(socpak)).map_err(Error::P4k)?;
        let container = P4kArchive::from_bytes(&container).map_err(Error::P4k)?;
        let ale = container
            .entries()
            .iter()
            .find(|entry| entry.name.to_ascii_lowercase().ends_with(".ale"))
            .ok_or_else(|| Error::Other(format!("{socpak} holds no .ale file: not a planet or moon")))?;
        Self::from_ale(&container.read(ale).map_err(Error::P4k)?)
    }

    /// Read a planet's `.ale` file.
    pub fn from_ale(bytes: &[u8]) -> Result<Self, Error> {
        let ChunkFile::CrCh(file) = ChunkFile::from_bytes(bytes)? else {
            return Err(Error::Other("a planet's .ale is a CrCh file".into()));
        };
        let chunk = file
            .chunks()
            .iter()
            .find(|chunk| chunk.chunk_type == PLANET_JSON_CHUNK)
            .ok_or(Error::MissingChunk { chunk_type: PLANET_JSON_CHUNK.into() })?;
        Self::from_json(file.chunk_data(chunk))
    }

    /// Read the JSON of a planet's `.ale` file. Every table entry is checked, so that [`Self::cell`] cannot fail.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        let Data { general, accumulation, brush, layer, preset, ground, bedrock } = serde_json::from_slice::<File>(json)?.data;
        let layers = Self {
            ground: general.texture_layers.ground_layers,
            medium: general.texture_layers.medium_layers.into_iter().map(|layer| layer.texture).collect(),
            brushes: general.brushes,
            surface_groups: accumulation.groups.into_iter().map(|group| group.name).collect(),
            bedrock_slope_cutoff: general.sphere.bedrock_slope_cutoff,
            presets: general.presets,
            tables: Tables { brush, layer, preset, ground: ground.mip0, bedrock: bedrock.mip0 },
        };
        layers.check_tables()?;
        Ok(layers)
    }

    fn check_tables(&self) -> Result<(), Error> {
        let tables = &self.tables;
        let side = self.side();
        let square = (1..=256).contains(&side)
            && [&tables.brush, &tables.layer, &tables.preset].into_iter().all(|table| is_square(table, side))
            && [&tables.ground, &tables.bedrock].into_iter().all(|table| is_square(table, side));
        if !square {
            return Err(Error::Other("a planet's climate tables are squares of one size".into()));
        }
        let check = |table: &Table<u8>, count: usize, none: Option<u8>, what: &str| {
            match table.iter().flatten().find(|id| Some(**id) != none && usize::from(**id) >= count) {
                Some(id) => Err(Error::Other(format!("the climate tables name {what} {id} of {count}"))),
                None => Ok(()),
            }
        };
        check(&tables.brush, self.brushes.len(), Some(NO_BRUSH), "brush")?;
        check(&tables.preset, self.presets.len(), None, "object preset")?;
        for entry in tables.layer.iter().flatten() {
            let (layer, group) = split_layer_entry(*entry);
            if layer >= self.ground.len() || group >= self.surface_groups.len() {
                return Err(Error::Other(format!("the climate tables name ground layer {layer} of surface group {group}")));
            }
        }
        Ok(())
    }

    /// Rows and columns of the climate tables.
    pub fn side(&self) -> usize {
        self.tables.brush.len()
    }

    /// The table cell of a climate: temperature and humidity of the planet's splat map (with the ecosystem's
    /// influence added), 0–255 each.
    pub fn at(&self, temperature: u8, humidity: u8) -> ClimateCell {
        let index = |value: u8| usize::from(value) * self.side() / 256;
        self.cell(index(temperature), index(humidity))
    }

    /// The table cell in a row (temperature) and a column (humidity), both below [`Self::side`].
    pub fn cell(&self, row: usize, column: usize) -> ClimateCell {
        let (layer, surface_group) = split_layer_entry(self.tables.layer[row][column]);
        ClimateCell {
            brush: self.brush_at(row, column),
            layer,
            surface_group,
            preset: self.presets[usize::from(self.tables.preset[row][column])].clone(),
            ground: self.tables.ground[row][column],
            bedrock: self.tables.bedrock[row][column],
        }
    }

    fn brush_at(&self, row: usize, column: usize) -> Option<usize> {
        let id = self.tables.brush[row][column];
        (id != NO_BRUSH).then(|| id.into())
    }

    /// The table cells of a brush: row, column and content.
    pub fn cells_of(&self, brush: usize) -> impl Iterator<Item = (usize, usize, ClimateCell)> + '_ {
        let cells = (0..self.side()).flat_map(move |row| (0..self.side()).map(move |column| (row, column)));
        cells
            .filter(move |(row, column)| self.brush_at(*row, *column) == Some(brush))
            .map(|(row, column)| (row, column, self.cell(row, column)))
    }

    /// The medium normal map that a ground layer gets: two neighbouring layers share one.
    pub fn medium_of(&self, layer: usize) -> Option<&str> {
        self.medium.get((layer / 2).min(LAST_MEDIUM_LAYER)).map(String::as_str)
    }
}

fn is_square<T>(table: &Table<T>, side: usize) -> bool {
    table.len() == side && table.iter().all(|row| row.len() == side)
}

fn split_layer_entry(entry: u8) -> (usize, usize) {
    ((entry & LAYER_MASK).into(), (entry >> SURFACE_GROUP_SHIFT).into())
}

/// Whether a GUID names something: the files write "none" as all zeros.
pub(crate) fn is_set(guid: &str) -> bool {
    guid.chars().any(|c| c.is_ascii_hexdigit() && c != '0')
}
