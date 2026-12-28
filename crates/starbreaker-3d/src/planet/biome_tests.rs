//! Tests of the planet ground readers and of the biome join, on a small invented planet; one test reads a biome of
//! the installed archive.
use serde_json::{Value, json};

use super::biome::{Biome, BiomeMesh, PresetPlace, layer_textures, read_mesh};
use super::layers::{ClimateCell, PlanetLayers};
use super::object_preset::PresetFiles;
use crate::pipeline::datacore_path_to_p4k;

const NONE: &str = "00000000-0000-0000-0000-000000000000";
const GRASS: &str = "00000000-0000-0000-0000-00000000000A";
const TREES: &str = "00000000-0000-0000-0000-00000000000b";
const REEDS: &str = "00000000-0000-0000-0000-00000000000c";

fn brush(name: &str, layers: Value, sets: Value, river: &str) -> Value {
    let gradient = json!({ "gradientColorA": [1, 2, 3, 255], "gradientColorB": [4, 5, 6, 255] });
    json!({
        "name": name,
        "bedrockBrush": { "colorGradient": gradient },
        "surfaceBrush": { "colorGradient": gradient, "weightedLayerTextures": layers, "blendedObjectPresets": sets },
        "riverDressing": { "guid": river },
        "coastDressing": { "guid": NONE },
        "cliffDressing": { "guid": NONE },
        "rockyBankDressing": { "guid": NONE },
    })
}

/// Two temperatures by two humidities. The cold row is the meadow, the warm one the desert.
fn planet() -> Value {
    let layer = |name: &str, group: &str| {
        json!({ "textureName": format!("{name}/{name}_diff.dds"), "surfaceTypeName": "soil", "surfaceGroupName": group,
            "gloss": 7, "bIsBedrock": false })
    };
    let meadow = brush(
        "Meadow",
        json!([
            { "probability": 100, "glossiness": 5, "layerIndex": 2, "objectPresetGUID": NONE },
            { "probability": 100, "glossiness": 9, "layerIndex": 1, "objectPresetGUID": TREES },
            { "probability": 50, "glossiness": 9, "layerIndex": 2, "objectPresetGUID": TREES },
        ]),
        json!([
            { "probability": 15, "weightedObjectPresets": [{ "probability": 100, "guid": GRASS }] },
            { "probability": 100, "weightedObjectPresets": [{ "probability": 100, "guid": TREES }] },
        ]),
        REEDS,
    );
    let desert = brush("desert", json!([]), json!([]), NONE);
    let unused = brush("unused", json!([]), json!([]), NONE);
    json!({ "version": 1, "data": {
        "General": {
            "brushes": [desert, meadow, unused],
            "tSphere": { "fBedrockSlopeCutoff": 0.1 },
            "textureLayers": {
                "groundLayers": [layer("sand", "dust"), layer("moss", "mud"), layer("clay", "dust")],
                "mediumLayers": [{ "textureName": "dunes_ddn.dds" }, { "textureName": "cracks_ddn.dds" }],
            },
            "uniqueObjectPresetsGUIDs": [GRASS, TREES, NONE],
        },
        "biomeAccumulationParams": { "surfaceParams": [{ "name": "dust" }, { "name": "mud" }] },
        "brushIDLUT": [[1, 1], [0, 0]],
        "groundTexIDLUT": [[2, 1 | (1 << 5)], [0, 0]],
        "objectPresetLUT": [[0, 1], [2, 2]],
        "nearColorGlossLUT": { "mip0": [[[1, 1, 1, 5], [2, 2, 2, 9]], [[3, 3, 3, 0], [4, 4, 4, 0]]], "mip1": [[[0, 0, 0, 0]]] },
        "bedrockColorGlossLUT": { "mip0": [[[5, 5, 5, 1], [6, 6, 6, 1]], [[7, 7, 7, 1], [8, 8, 8, 1]]] },
        "splatMap": [1, 2, 3, 4],
    } })
}

fn read(planet: &Value) -> Result<PlanetLayers, crate::Error> {
    PlanetLayers::from_json(planet.to_string().as_bytes())
}

fn object(mesh: &str, material: &str) -> Value {
    json!({ "sPath": mesh, "sMaterialOverride": material, "nNumInstances": 3, "fMinScale": 0.5, "fMaxScale": 1.5,
        "fHumidScaleBias": 0.0, "fMinSlope": 0.0, "fMaxSlope": 0.25, "fMinSpawnMask": 0.0, "fMaxSpawnMask": 1.0,
        "fRandomOffsetMin": 1.0, "fRandomOffsetMax": 8.0, "fRandomZOffsetMin": 0.0, "fRandomZOffsetMax": 0.0,
        "fAlignToNormalCoefficient": 0.5, "fAlignToSlopeCoefficient": 0.0, "bRandomRotationOnAllAxis": false,
        "nMipLevel": 2, "bPhysicalize": true })
}

fn cover(mesh: &str, material: &str) -> Value {
    json!({ "sPath": mesh, "sMaterialOverride": material, "nInstances": 4, "fMinScale": 0.5, "fMaxScale": 1.5,
        "nViewDistanceRatio": 20, "fPlaneMaxDistError": 0.2, "fXYOffset": 2.0, "fZOffset": 0.0, "bAlignToSurface": true })
}

fn preset(guid: &str, name: &str, objects: Value, cover: Value) -> Value {
    json!({ "GUID": guid, "name": name, "ObjectPresetGroups": [{
        "name": "all", "category": "", "probability": 60.0,
        "Advanced Properties": { "fMinElevation": 2.0, "fMaxElevation": 900.0, "fGroundCoverMinSlope": 0.0,
            "fGroundCoverMaxSlope": 0.175, "fMinSpawnMask": 0.1, "fMaxSpawnMask": 1.0, "iOffsetArray": -1,
            "bSpawnOceanLevel": false, "fBedrockOffset": 0.0, "bBedrockOnly": false },
        "BrushProperties": objects, "DecalProperties": [],
        "Procedural Distribution": { "GroundCoverProperties": cover, "TokenSpawningProperties": [] },
    }] })
}

fn presets() -> Vec<(String, Vec<u8>)> {
    [
        preset(GRASS, "grass", json!([]), json!([cover("a/Tuft.cgf", ""), cover("a/tuft.cgf", "a/dry")])),
        // The GUID in another case than the planet writes it.
        preset(&TREES.to_uppercase(), "trees", json!([object("a/tree.cgf", ""), object("A//TUFT.cgf", "a\\dry.mtl")]), json!([])),
        preset(REEDS, "reeds", json!([object("a/tree.cgf", "")]), json!([])),
    ]
    .into_iter()
    .map(|preset| (format!("{}.opr", preset["name"].as_str().unwrap()), preset.to_string().into_bytes()))
    .collect()
}

#[test]
fn a_climate_selects_brush_layer_preset_and_colour() {
    let planet = read(&planet()).unwrap();
    assert_eq!(planet.side(), 2);
    // Cold and humid: the first row, the second column.
    let cell = ClimateCell {
        brush: Some(1),
        layer: 1,
        surface_group: 1,
        preset: TREES.into(),
        ground: [2, 2, 2, 9],
        bedrock: [6, 6, 6, 1],
    };
    assert_eq!(planet.at(127, 128), cell);
    assert_eq!(planet.cell(0, 1), cell);
    // A climate without a biome keeps its ground.
    let mut unpainted = self::planet();
    unpainted["data"]["brushIDLUT"][0][1] = json!(255);
    assert_eq!(read(&unpainted).unwrap().cell(0, 1), ClimateCell { brush: None, ..cell });
    // Warm and dry.
    assert_eq!(planet.at(255, 0).ground, [3, 3, 3, 0]);
    assert_eq!(planet.cells_of(0).map(|(row, column, _)| (row, column)).collect::<Vec<_>>(), [(1, 0), (1, 1)]);
    assert_eq!((planet.medium_of(1), planet.medium_of(2)), (Some("dunes_ddn.dds"), Some("cracks_ddn.dds")));
    assert_eq!(planet.medium_of(9), None);
}

#[test]
fn the_planet_is_the_json_chunk_of_its_file() {
    let json = planet().to_string().into_bytes();
    // CrCh with one chunk of another type before it.
    let mut file = b"CrCh".to_vec();
    file.extend([0x746u32, 2, 16].iter().flat_map(|word| word.to_le_bytes()));
    for (kind, size, offset) in [(0x12u32, 4u32, 48u32), (0x11, json.len() as u32, 52)] {
        file.extend([kind, 1, size, offset].iter().flat_map(|word| word.to_le_bytes()));
    }
    file.extend(b"skip");
    file.extend(&json);
    assert_eq!(PlanetLayers::from_ale(&file).unwrap().brushes.len(), 3);
    file[32] = 0x13;
    assert!(PlanetLayers::from_ale(&file).is_err(), "no JSON chunk");
}

#[test]
fn tables_that_do_not_fit_the_planet_are_refused() {
    for (table, value) in [
        ("brushIDLUT", json!([[3, 1], [0, 0]])),
        ("objectPresetLUT", json!([[0, 1], [2, 3]])),
        ("groundTexIDLUT", json!([[3, 0], [0, 0]])),
        ("groundTexIDLUT", json!([[2 << 5, 0], [0, 0]])),
        ("groundTexIDLUT", json!([[0, 0], [0]])),
        ("brushIDLUT", json!([])),
        ("bedrockColorGlossLUT", json!({ "mip0": [[[5, 5, 5, 1]]] })),
    ] {
        let mut planet = planet();
        planet["data"][table] = value.clone();
        assert!(read(&planet).is_err(), "{table} {value}");
    }
}

#[test]
fn a_biome_joins_its_layers_and_presets() {
    let planet = read(&planet()).unwrap();
    let biome = Biome::read(&planet, &PresetFiles::from_files(presets()).unwrap(), "meadow").unwrap();
    assert_eq!((biome.temperature, biome.humidity, biome.cells), ([0, 0], [0, 1], 2));

    // A layer that the brush names twice is one layer.
    let layers: Vec<_> = biome.layers.iter().map(|layer| (layer.index, layer.cells)).collect();
    assert_eq!(layers, [(2, 1), (1, 1)]);
    assert_eq!(biome.layers[1].ground.surface_group, "mud");
    assert_eq!(biome.layers[1].textures, layer_textures("moss/moss_diff.dds", Some("dunes_ddn.dds")).unwrap());

    let presets: Vec<_> =
        biome.presets.iter().map(|p| (p.preset.name.as_str(), p.cells, p.places.as_slice())).collect();
    assert_eq!(
        presets,
        [
            ("trees", 1, [PresetPlace::Layer(1), PresetPlace::Layer(2), PresetPlace::Set(1)].as_slice()),
            ("grass", 1, &[PresetPlace::Set(0)]),
            ("reeds", 0, &[PresetPlace::River]),
        ]
    );
    let limits = &biome.presets[0].preset.groups[0].limits;
    assert_eq!((limits.min_elevation, limits.cover_max_slope, limits.min_spawn_mask), (2., 0.175, 0.1));

    // One entry for each mesh with each material, however the presets write the paths.
    let mesh = |mesh: &str, material: Option<&str>, object, cover| BiomeMesh {
        mesh: mesh.into(),
        material: material.map(Into::into),
        object,
        cover,
    };
    assert_eq!(
        biome.meshes(),
        [
            mesh("a/tree.cgf", None, true, false),
            mesh("a/Tuft.cgf", None, false, true),
            mesh("A/TUFT.cgf", Some("a/dry.mtl"), true, true),
        ]
    );
}

#[test]
fn a_biome_that_cannot_be_joined_is_refused() {
    let planet = read(&planet()).unwrap();
    let all = PresetFiles::from_files(presets()).unwrap();
    assert!(Biome::read(&planet, &all, "swamp").is_err(), "no such brush");
    assert!(Biome::read(&planet, &all, "unused").is_err(), "no climate");
}

#[test]
fn a_biome_says_which_presets_the_archive_lacks() {
    let planet = read(&planet()).unwrap();
    let only_grass = PresetFiles::from_files(presets().into_iter().take(1)).unwrap();
    let meadow = Biome::read(&planet, &only_grass, "meadow").unwrap();
    assert_eq!(meadow.presets.iter().map(|p| p.preset.name.as_str()).collect::<Vec<_>>(), ["grass"]);
    assert_eq!(meadow.missing_presets, [TREES, REEDS]);
    let desert = Biome::read(&planet, &only_grass, "desert").unwrap();
    assert!(desert.presets.is_empty() && desert.missing_presets.is_empty() && desert.meshes().is_empty());
}

#[test]
fn preset_files_are_complete_and_have_guids_of_their_own() {
    let mut twice = presets();
    twice.push(("copy.opr".into(), twice[1].1.clone()));
    assert!(PresetFiles::from_files(twice).is_err());
    let mut incomplete: Value = serde_json::from_slice(&presets()[0].1).unwrap();
    incomplete["ObjectPresetGroups"][0]["Advanced Properties"].as_object_mut().unwrap().remove("fMaxElevation");
    assert!(PresetFiles::from_files([("x.opr".into(), incomplete.to_string().into_bytes())]).is_err());
}

#[test]
fn a_ground_layer_names_its_diffuse_texture() {
    let textures = layer_textures("moss/moss_diff.dds", Some("")).unwrap();
    assert_eq!(textures.normal, "textures/planets/surface/ground/moss/moss_ddna.dds");
    assert_eq!(textures.height, "textures/planets/surface/ground/moss/moss_displ.dds");
    assert_eq!(textures.medium_normal, None);
    assert_eq!(layer_textures("moss/moss_diff.tif", Some("")).unwrap(), textures);
    assert!(layer_textures("moss/moss.dds", None).is_err());
}

/// Hurston's `savanna_dry_trees_01`: cell counts as counted from the file by a separate script.
#[test]
#[ignore = "reads the installed LIVE archive"]
fn hurston_savanna_is_complete_in_the_archive() {
    let p4k = starbreaker_p4k::open_p4k().expect("installed LIVE archive");
    let planet = PlanetLayers::read(&p4k, "ObjectContainers/PU/system/stanton/stanton1.socpak").unwrap();
    let presets = PresetFiles::read(&p4k).unwrap();
    let biome = Biome::read(&planet, &presets, "savanna_dry_trees_01").unwrap();
    assert_eq!((biome.temperature, biome.humidity, biome.cells), ([8, 13], [0, 127], 549));
    let layers: Vec<_> = biome.layers.iter().map(|layer| (layer.index, layer.cells)).collect();
    assert_eq!(layers, [(8, 126), (9, 298), (13, 125)]);
    let cells = |name: &str| biome.presets.iter().find(|p| p.preset.name == name).unwrap().cells;
    assert_eq!(cells("savanna_shrubland_04"), 279);
    assert_eq!(cells("savanna_woodland_01"), 128);
    assert_eq!(cells("savanna_woodland_02"), 125);
    assert_eq!(cells("hurston_savanna_grassland_dry_01"), 17);

    let exists = |path: &str| p4k.entry_case_insensitive(&datacore_path_to_p4k(path)).is_some();
    for textures in biome.layers.iter().map(|layer| &layer.textures) {
        assert!(exists(&textures.diffuse) && exists(&textures.normal) && exists(&textures.height), "{textures:?}");
        assert!(textures.medium_normal.as_deref().is_some_and(exists), "{textures:?}");
    }
    assert!(biome.missing_presets.is_empty(), "{:?}", biome.missing_presets);
    let meshes = biome.meshes();
    assert!(meshes.iter().any(|mesh| mesh.cover) && meshes.iter().any(|mesh| mesh.object));
    for mesh in &meshes {
        let facts = read_mesh(&p4k, &mesh.mesh).unwrap().unwrap_or_else(|| panic!("{mesh:?} is not in the archive"));
        let material = mesh.material.as_deref().or(facts.own_material.as_deref());
        assert!(material.is_some_and(exists), "{mesh:?} {material:?}");
        // The last level may be a few crossed cards and so have more triangles than the one before.
        let (finest, others) = facts.triangles.split_first().unwrap();
        assert!(others.len() > 1 && others.iter().all(|level| level < finest), "{mesh:?} {facts:?}");
    }
    assert!(read_mesh(&p4k, "objects/planets/none.cgf").unwrap().is_none());
    // Every biome of the planet that a climate has can be joined.
    for (index, brush) in planet.brushes.iter().enumerate() {
        if planet.cells_of(index).next().is_some() {
            Biome::read(&planet, &presets, &brush.name).unwrap();
        }
    }
}
