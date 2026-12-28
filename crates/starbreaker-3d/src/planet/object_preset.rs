//! What stands on the ground of a planet: object presets (`Data/Libs/ObjectPresets/**.opr`, JSON). A preset holds
//! groups of meshes, decals and ground cover with their placement limits. A planet's `.ale` names presets by GUID;
//! [`PresetFiles`] finds the file of one.
use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use starbreaker_p4k::MappedP4k;

use crate::Error;

const PRESET_FOLDER: &str = "data\\libs\\objectpresets\\";

/// One object preset. A spawn point takes one group of it.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ObjectPreset {
    #[serde(rename(deserialize = "GUID"))]
    pub guid: String,
    pub name: String,
    #[serde(rename(deserialize = "ObjectPresetGroups"))]
    pub groups: Vec<PresetGroup>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PresetGroup {
    pub name: String,
    pub category: String,
    /// Per cent.
    pub probability: f32,
    #[serde(rename(deserialize = "Advanced Properties"))]
    pub limits: GroupLimits,
    /// Meshes that stand around a spawn point.
    #[serde(rename(deserialize = "BrushProperties"))]
    pub objects: Vec<PlacedObject>,
    #[serde(rename(deserialize = "DecalProperties"))]
    pub decals: Vec<PlacedDecal>,
    #[serde(rename(deserialize = "Procedural Distribution"))]
    pub distribution: Distribution,
}

/// Where a group may be taken.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GroupLimits {
    /// Metres above the water height.
    #[serde(rename(deserialize = "fMinElevation"))]
    pub min_elevation: f32,
    #[serde(rename(deserialize = "fMaxElevation"))]
    pub max_elevation: f32,
    /// Slopes are 1 − cosine of the angle to the vertical; these two count for the group's ground cover.
    #[serde(rename(deserialize = "fGroundCoverMinSlope"))]
    pub cover_min_slope: f32,
    #[serde(rename(deserialize = "fGroundCoverMaxSlope"))]
    pub cover_max_slope: f32,
    /// Range of the ecosystem's spawn mask, 0–1.
    #[serde(rename(deserialize = "fMinSpawnMask"))]
    pub min_spawn_mask: f32,
    #[serde(rename(deserialize = "fMaxSpawnMask"))]
    pub max_spawn_mask: f32,
    /// A fixed arrangement of the group's objects: number of the mesh `objects/planets/helper_01/opr_offset_<NN>.cgf`
    /// whose nodes are the places (`StarCitizen.exe 4.10.201.48085 sub_142649350`). −1: none.
    #[serde(rename(deserialize = "iOffsetArray"))]
    pub offset_array: i32,
    #[serde(rename(deserialize = "bSpawnOceanLevel"))]
    pub on_ocean: bool,
    /// Moves the slope at which bedrock begins, for this group.
    #[serde(rename(deserialize = "fBedrockOffset"))]
    pub bedrock_offset: f32,
    /// `true`: only on bedrock; `false`: only where there is none.
    #[serde(rename(deserialize = "bBedrockOnly"))]
    pub bedrock_only: bool,
}

/// A mesh that is placed around a spawn point.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlacedObject {
    #[serde(rename(deserialize = "sPath"))]
    pub mesh: String,
    /// Empty: the mesh's own material.
    #[serde(rename(deserialize = "sMaterialOverride"))]
    pub material: String,
    #[serde(rename(deserialize = "nNumInstances"))]
    pub count: u32,
    #[serde(rename(deserialize = "fMinScale"))]
    pub min_scale: f32,
    #[serde(rename(deserialize = "fMaxScale"))]
    pub max_scale: f32,
    /// How far the local climate moves the upper scale.
    #[serde(rename(deserialize = "fHumidScaleBias"))]
    pub climate_scale_bias: f32,
    #[serde(rename(deserialize = "fMinSlope"))]
    pub min_slope: f32,
    #[serde(rename(deserialize = "fMaxSlope"))]
    pub max_slope: f32,
    #[serde(rename(deserialize = "fMinSpawnMask"))]
    pub min_spawn_mask: f32,
    #[serde(rename(deserialize = "fMaxSpawnMask"))]
    pub max_spawn_mask: f32,
    /// Distance from the spawn point in metres.
    #[serde(rename(deserialize = "fRandomOffsetMin"))]
    pub min_offset: f32,
    #[serde(rename(deserialize = "fRandomOffsetMax"))]
    pub max_offset: f32,
    #[serde(rename(deserialize = "fRandomZOffsetMin"))]
    pub min_z_offset: f32,
    #[serde(rename(deserialize = "fRandomZOffsetMax"))]
    pub max_z_offset: f32,
    /// 0: upright, 1: along the ground's normal.
    #[serde(rename(deserialize = "fAlignToNormalCoefficient"))]
    pub align_to_normal: f32,
    /// 1: turned down the slope.
    #[serde(rename(deserialize = "fAlignToSlopeCoefficient"))]
    pub align_to_slope: f32,
    #[serde(rename(deserialize = "bRandomRotationOnAllAxis"))]
    pub rotate_all_axes: bool,
    /// Spawn level: a level reaches one step further than the one before.
    #[serde(rename(deserialize = "nMipLevel"))]
    pub level: u32,
    #[serde(rename(deserialize = "bPhysicalize"))]
    pub physical: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlacedDecal {
    #[serde(rename(deserialize = "decalMaterial"))]
    pub material: String,
    #[serde(rename(deserialize = "nMipLevel"))]
    pub level: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Distribution {
    /// Small meshes on a dense grid, not around spawn points.
    #[serde(rename(deserialize = "GroundCoverProperties"))]
    pub cover: Vec<GroundCover>,
    /// Creatures and other things that are not meshes.
    #[serde(rename(deserialize = "TokenSpawningProperties"))]
    pub tokens: Vec<Token>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GroundCover {
    #[serde(rename(deserialize = "sPath"))]
    pub mesh: String,
    /// Empty: the mesh's own material.
    #[serde(rename(deserialize = "sMaterialOverride"))]
    pub material: String,
    /// Per grid cell.
    #[serde(rename(deserialize = "nInstances"))]
    pub count: u32,
    #[serde(rename(deserialize = "fMinScale"))]
    pub min_scale: f32,
    #[serde(rename(deserialize = "fMaxScale"))]
    pub max_scale: f32,
    #[serde(rename(deserialize = "nViewDistanceRatio"))]
    pub view_distance_ratio: u32,
    /// Largest distance of the ground from its plane around the mesh, metres.
    #[serde(rename(deserialize = "fPlaneMaxDistError"))]
    pub max_unevenness: f32,
    #[serde(rename(deserialize = "fXYOffset"))]
    pub xy_offset: f32,
    #[serde(rename(deserialize = "fZOffset"))]
    pub z_offset: f32,
    #[serde(rename(deserialize = "bAlignToSurface"))]
    pub align_to_surface: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct Token {
    pub name: String,
    pub token_name: String,
    pub quantity_per_km: f32,
}

impl ObjectPreset {
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        Ok(serde_json::from_slice(json)?)
    }
}

/// The object presets of the archive by GUID.
pub struct PresetFiles {
    by_guid: HashMap<String, (String, ObjectPreset)>,
}

impl PresetFiles {
    /// Read every object preset of the archive: a preset's GUID stands only in the file.
    pub fn read(p4k: &MappedP4k) -> Result<Self, Error> {
        let mut files = Vec::new();
        for entry in p4k.entries() {
            let name = entry.name.to_ascii_lowercase();
            if name.starts_with(PRESET_FOLDER) && name.ends_with(".opr") {
                files.push((entry.name.replace('\\', "/"), p4k.read(entry).map_err(Error::P4k)?));
            }
        }
        Self::from_files(files)
    }

    /// Index files given as path and content.
    pub(super) fn from_files(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Result<Self, Error> {
        let mut by_guid = HashMap::new();
        for (path, bytes) in files {
            let preset = ObjectPreset::from_json(&bytes).map_err(|e| Error::Other(format!("{path}: {e}")))?;
            if let Some((other, _)) = by_guid.insert(preset.guid.to_ascii_lowercase(), (path.clone(), preset)) {
                return Err(Error::Other(format!("{path} and {other} have one GUID")));
            }
        }
        Ok(Self { by_guid })
    }

    /// The path and the content of the preset with a GUID.
    pub fn get(&self, guid: &str) -> Option<(&str, &ObjectPreset)> {
        self.by_guid.get(&guid.to_ascii_lowercase()).map(|(path, preset)| (path.as_str(), preset))
    }
}
