//! `starbreaker planet`: what covers the ground of a planet or moon, one biome at a time.
use std::path::PathBuf;

use clap::Subcommand;
use starbreaker_3d::planet::biome::{Biome, BiomePreset, read_mesh};
use starbreaker_3d::planet::biome_export::export_biome;
use starbreaker_3d::planet::layers::PlanetLayers;
use starbreaker_3d::planet::object_preset::{ObjectPreset, PresetFiles};
use starbreaker_3d::texture_p4k_path;
use starbreaker_datacore::database::Database;
use starbreaker_dds::DdsFile;
use starbreaker_p4k::MappedP4k;

use crate::common::{ExportOpts, load_dcb_bytes, load_p4k};
use crate::entity::{prepare_decomposed_output_root, sanitize_export_name, write_decomposed_file};
use crate::error::{CliError, Result};

const MISSING: &str = "not in the archive";

#[derive(Subcommand)]
pub enum PlanetCommand {
    /// List a body's biomes, or with a name what one biome consists of
    List {
        /// The body's object container ("ObjectContainers/PU/system/stanton/stanton1.socpak")
        socpak: String,
        /// Biome to list, by the name of its brush
        biome: Option<String>,
        /// Path to Data.p4k
        #[arg(long, env = "SC_DATA_P4K")]
        p4k: Option<PathBuf>,
    },
    /// Export a biome as a decomposed package: its meshes side by side, the textures of its ground layers, and
    /// biome.json with the rules that place them (needs --kind decomposed)
    Export {
        /// The body's object container ("ObjectContainers/PU/system/stanton/stanton1.socpak")
        socpak: String,
        /// Biome to export, by the name of its brush
        biome: String,
        /// Output directory
        output: PathBuf,
        /// Path to Data.p4k
        #[arg(long, env = "SC_DATA_P4K")]
        p4k: Option<PathBuf>,
        #[command(flatten)]
        opts: ExportOpts,
    },
}

impl PlanetCommand {
    pub fn run(self) -> Result<()> {
        match self {
            Self::List { socpak, biome, p4k } => {
                let p4k = load_p4k(p4k.as_deref())?;
                let planet = PlanetLayers::read(&p4k, &socpak)?;
                match biome {
                    Some(name) => list_biome(&p4k, &Biome::read(&planet, &PresetFiles::read(&p4k)?, &name)?),
                    None => list_biomes(&planet),
                }
            }
            Self::Export { socpak, biome, output, p4k, opts } => export(&socpak, &biome, output, p4k, &opts),
        }
    }
}

fn list_biomes(planet: &PlanetLayers) -> Result<()> {
    println!("ground layers {}, climate tables {side} x {side}", planet.ground.len(), side = planet.side());
    println!("{:>6}  {:<36} ground layers", "cells", "biome");
    for (index, brush) in planet.brushes.iter().enumerate() {
        let mut layers: Vec<_> = brush.surface_brush.layers.iter().map(|layer| layer.layer.to_string()).collect();
        layers.dedup();
        println!("{:>6}  {:<36} {}", planet.cells_of(index).count(), brush.name, layers.join(" "));
    }
    Ok(())
}

fn list_biome(p4k: &MappedP4k, biome: &Biome) -> Result<()> {
    let last = biome.table_side - 1;
    println!(
        "{}: {} cells; temperature {}-{}, humidity {}-{} of 0-{last}",
        biome.name, biome.cells, biome.temperature[0], biome.temperature[1], biome.humidity[0], biome.humidity[1],
    );
    println!("ground colour {:?} to {:?}", biome.ground_color.a, biome.ground_color.b);
    println!(
        "bedrock from slope {} (1 - cos), colour {:?} to {:?}",
        biome.bedrock_slope_cutoff, biome.bedrock_color.a, biome.bedrock_color.b
    );
    println!("\nground layers");
    for layer in &biome.layers {
        let ground = &layer.ground;
        println!(
            "  {} surface type {}, surface group {}, {} cells",
            layer.index, ground.surface_type, ground.surface_group, layer.cells
        );
        let textures = &layer.textures;
        let paths = [Some(&textures.diffuse), Some(&textures.normal), Some(&textures.height), textures.medium_normal.as_ref()];
        for path in paths.into_iter().flatten() {
            println!("    {path}  {}", texture_size(p4k, path)?);
        }
    }
    println!("\nobject presets");
    for BiomePreset { path, places, cells, preset } in &biome.presets {
        println!("  {path}  {cells} cells, {places:?}");
        list_groups(preset);
    }
    for guid in &biome.missing_presets {
        println!("  {guid}  {MISSING}");
    }
    println!("\nmeshes (triangles of each level of detail)");
    for mesh in biome.meshes() {
        let Some(facts) = read_mesh(p4k, &mesh.mesh)? else {
            println!("  {}  {MISSING}", mesh.mesh);
            continue;
        };
        println!("  {}  {:?}{}", mesh.mesh, facts.triangles, if mesh.cover { "  cover" } else { "" });
        if let Some(material) = mesh.material.or(facts.own_material) {
            let known = p4k.entry_case_insensitive(&texture_p4k_path(&material)).is_some();
            println!("    {material}{}", if known { String::new() } else { format!("  {MISSING}") });
        }
    }
    Ok(())
}

fn list_groups(preset: &ObjectPreset) {
    for group in &preset.groups {
        println!(
            "    {}  {}%{}, objects {}, cover {}, decals {}, tokens {}",
            group.name,
            group.probability,
            if group.limits.bedrock_only { ", bedrock only" } else { "" },
            group.objects.len(),
            group.distribution.cover.len(),
            group.decals.len(),
            group.distribution.tokens.len(),
        );
    }
}

fn texture_size(p4k: &MappedP4k, path: &str) -> Result<String> {
    let Some(entry) = p4k.entry_case_insensitive(&texture_p4k_path(path)) else { return Ok(MISSING.into()) };
    let texture = DdsFile::headers_only(&p4k.read(entry)?)?;
    let (width, height) = (texture.header.width, texture.header.height);
    Ok(format!("{width} x {height}"))
}

fn export(socpak: &str, name: &str, output: PathBuf, p4k: Option<PathBuf>, opts: &ExportOpts) -> Result<()> {
    let (p4k, dcb) = load_dcb_bytes(p4k.as_deref(), None)?;
    let p4k = p4k.ok_or_else(|| CliError::MissingRequirement("P4k required for planet export".into()))?;
    let db = Database::from_bytes(&dcb)?;
    let biome = Biome::read(&PlanetLayers::read(&p4k, socpak)?, &PresetFiles::read(&p4k)?, name)?;

    let export_opts = starbreaker_3d::ExportOptions::from(opts);
    let export_name = sanitize_export_name(&biome.name);
    let export = export_biome(&db, &p4k, &biome, &export_name, &export_opts)?;
    prepare_decomposed_output_root(
        &output,
        &format!("{export_name}_LOD{}_TEX{}", export_opts.lod_level, export_opts.texture_mip),
    )?;
    for file in &export.files {
        let path = output.join(&file.relative_path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CliError::IoPath { source: e, path: parent.display().to_string() })?;
        }
        let streamed = export.streamed_paths.contains(&file.relative_path);
        write_decomposed_file(file, &path, opts.skip_existing_assets, &p4k, streamed)?;
    }
    eprintln!("Written {} with {} files to {}", biome.name, export.files.len(), output.display());
    Ok(())
}
