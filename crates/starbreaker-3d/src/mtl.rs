//! Authored CryEngine materials, shader families, texture semantics and emission factors.
use crate::error::Error;
use crate::ivo::material::MaterialName;
use starbreaker_chunks::ChunkFile;

/// Default paint palette colors for a ship entity.
/// Queried from DataCore TintPaletteTree via the entity's TintPaletteRef.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TintPaletteFinishEntry {
    pub specular: Option<[f32; 3]>,
    pub glossiness: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TintPaletteFinish {
    pub primary: TintPaletteFinishEntry,
    pub secondary: TintPaletteFinishEntry,
    pub tertiary: TintPaletteFinishEntry,
    pub glass: TintPaletteFinishEntry,
}

#[derive(Debug, Clone, Default)]
pub struct TintPalette {
    pub source_name: Option<String>,
    pub display_name: Option<String>,
    pub primary: [f32; 3],   // entryA — main hull
    pub secondary: [f32; 3], // entryB — secondary panels
    pub tertiary: [f32; 3],  // entryC — accent
    pub glass: [f32; 3],     // glass tint
    pub decal_color_r: Option<[f32; 3]>,
    pub decal_color_g: Option<[f32; 3]>,
    pub decal_color_b: Option<[f32; 3]>,
    pub decal_texture: Option<String>,
    pub finish: TintPaletteFinish,
}

impl TintPalette {
    /// Palette data that affects the rendered material, independent of its record name.
    pub(crate) fn same_appearance(&self, other: &Self) -> bool {
        self.primary == other.primary
            && self.secondary == other.secondary
            && self.tertiary == other.tertiary
            && self.glass == other.glass
            && self.finish == other.finish
            && self.decal_texture == other.decal_texture
            && (self.decal_color_r, self.decal_color_g, self.decal_color_b)
                == (other.decal_color_r, other.decal_color_g, other.decal_color_b)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaintOverrideInfo {
    pub paint_item_name: String,
    pub subgeometry_tag: String,
    pub subgeometry_index: usize,
    pub material_path: Option<String>,
}

/// One available paint variant for a ship entity.
/// Populated by enumerating SubGeometry entries on the entity at export time.
#[derive(Debug, Clone)]
pub struct PaintVariant {
    /// SubGeometry @Tag that selects this variant (e.g., "Paint_Aurora_Mk2_Pink_Green_Purple").
    pub subgeometry_tag: String,
    /// Palette ID used in paints.json, derived from the SubGeometry tag
    /// (e.g., "palette/aurora_mk2_pink_green_purple").
    pub palette_id: Option<String>,
    /// Resolved tint palette carried by the SubGeometry entry itself.
    pub palette: Option<TintPalette>,
    /// Localized display name (e.g., "Shimmerscale").
    pub display_name: Option<String>,
    /// P4K-relative material file path for this variant
    /// (e.g., "Data/Objects/Ships/RSI/aurora_mk2/rsi_aurora_mk2_i.mtl").
    pub material_path: Option<String>,
    /// Loaded material data for this variant.
    pub materials: Option<MtlFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredAttribute {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredBlock {
    pub tag: String,
    pub attributes: Vec<AuthoredAttribute>,
    pub children: Vec<AuthoredBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredTexture {
    pub slot: String,
    pub path: String,
    pub is_virtual: bool,
    pub attributes: Vec<AuthoredAttribute>,
    pub child_blocks: Vec<AuthoredBlock>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaterialSetAuthoredData {
    /// The root has a `<SubMaterials>` node: a multi-material, which the
    /// engine flags `MTL_FLAG_MULTI_SUBMTL` (`crate::material_slots`).
    pub sub_materials: bool,
    pub attributes: Vec<AuthoredAttribute>,
    pub public_params: Vec<PublicParam>,
    pub child_blocks: Vec<AuthoredBlock>,
}

#[derive(Debug, Clone)]
pub struct MtlFile {
    pub materials: Vec<SubMaterial>,
    /// P4k source path of this .mtl file (e.g. `Data\Objects\Ships\RSI\aurora_mk2\rsi_aurora_mk2_int.mtl`).
    /// Used for CGF-Converter compatible material naming.
    pub source_path: Option<String>,
    /// Resolved paint override selector metadata when this material set came from a SubGeometry match.
    pub paint_override: Option<PaintOverrideInfo>,
    /// Raw authored material-set metadata from the root `<Material>` node when this file contains submaterials.
    pub material_set: MaterialSetAuthoredData,
}

#[derive(Debug, Clone)]
pub struct SubMaterial {
    pub name: String,
    pub shader: String,
    pub diffuse: [f32; 3],
    pub opacity: f32,
    pub alpha_test: f32,
    pub string_gen_mask: String,
    pub is_nodraw: bool,
    /// CryEngine specular color (RGB). Determines reflectance/metalness in PBR:
    /// - Dielectrics: specular ≈ [0.04, 0.04, 0.04] (low reflectance)
    /// - Metals: specular = metal color (high reflectance, colored)
    /// Maps to `PM_MatSpecularColor` shader parameter.
    pub specular: [f32; 3],
    /// CryEngine shininess (0-255). Maps directly to smoothness.
    /// GBuffer stores "Gloss/smoothness", EFTT_SMOOTHNESS
    /// uses `_ddna` suffix (alpha channel of normal map for per-pixel smoothness).
    pub shininess: f32,
    /// CryEngine emissive color (RGB). Default [0,0,0] = no glow.
    /// Maps to `PM_MatEmissiveColor` shader parameter.
    pub emissive: [f32; 3],
    /// CryEngine glow factor (0-1). Multiplied with emissive for intensity.
    pub glow: f32,
    pub surface_type: String,
    /// The surface's colour map: the first texture with the role `BaseColor` (`texture_roles.rs`).
    pub diffuse_tex: Option<String>,
    /// The surface's normal map: the first texture with the role `NormalGloss`.
    /// Its alpha mips hold per-pixel smoothness (EFTT_SMOOTHNESS).
    pub normal_tex: Option<String>,
    /// Parsed MatLayers (LayerBlend/HardSurface shaders). Each layer references
    /// an external .mtl with its own textures, tint color, and palette channel.
    pub layers: Vec<MatLayer>,
    /// Palette tint channel from first layer with PaletteTint > 0: 1=entryA, 2=entryB, 3=entryC, 0=none.
    pub palette_tint: u8,
    /// All parsed texture bindings, including non-exported slots and virtual inputs.
    pub texture_slots: Vec<TextureSlotBinding>,
    /// PublicParams preserved as authored name/value pairs.
    pub public_params: Vec<PublicParam>,
    /// Raw authored submaterial attributes preserved as exact name/value pairs.
    pub authored_attributes: Vec<AuthoredAttribute>,
    /// Raw authored texture nodes, including nested `TexMod` blocks.
    pub authored_textures: Vec<AuthoredTexture>,
    /// Raw authored non-texture child blocks such as `VertexDeform`.
    pub authored_child_blocks: Vec<AuthoredBlock>,
    /// What the add-on edits after import (not in the `.mtl` file).
    pub editable: EditableInputs,
}

/// The inputs of a submaterial that the add-on edits after import: the
/// controls of the character customizer (WOR-1670). Empty for each material
/// that is not a character's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditableInputs {
    /// Public parameters that stay graph inputs also when their value is 0
    /// (`starbreaker_shadergraph::binding::MaterialValues::live_params`).
    pub params: std::collections::BTreeSet<String>,
    /// Texture slots (`TexSlotN`) that stay image reads when they are empty:
    /// the engine's default texture of the slot is bound as an image, not
    /// folded to its constant, so the add-on can put a pattern there.
    pub texture_slots: std::collections::BTreeSet<String>,
}

/// A single layer from a LayerBlend/HardSurface material's MatLayers section.
#[derive(Debug, Clone, PartialEq)]
pub struct MatLayerSnapshot {
    pub shader: String,
    pub diffuse: [f32; 3],
    pub specular: [f32; 3],
    pub shininess: f32,
    pub wear_specular_color: Option<[f32; 3]>,
    pub wear_glossiness: Option<f32>,
    pub surface_type: Option<String>,
    /// Metallic classification: 1.0 for bare conductor surfaces, 0.0 for dielectrics.
    pub metallic: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedLayerMaterial {
    pub name: String,
    pub shader: String,
    pub shader_family: String,
    pub authored_attributes: Vec<AuthoredAttribute>,
    pub public_params: Vec<PublicParam>,
    pub authored_child_blocks: Vec<AuthoredBlock>,
}

#[derive(Debug, Clone)]
pub struct MatLayer {
    /// Authored layer name such as `Primary` or `Wear`.
    pub name: String,
    /// Path to the layer's .mtl file (e.g., `libs/materials/metal/steel_bare_01.mtl`).
    pub path: String,
    /// Authored submaterial selector inside the layer file, when present.
    pub sub_material: String,
    /// TintColor applied to this layer's diffuse texture. Default [1,1,1].
    pub tint_color: [f32; 3],
    /// WearTint authored on the layer entry. Default [1,1,1].
    pub wear_tint: [f32; 3],
    /// Palette channel: 0=none, 1=primary, 2=secondary, 3=tertiary.
    pub palette_tint: u8,
    /// Gloss multiplier authored on the layer entry. Default 1.0.
    pub gloss_mult: f32,
    /// Wear gloss multiplier authored on the layer entry. Default 1.0.
    pub wear_gloss: f32,
    /// UV tiling factor for the layer's textures. Default 1.0.
    pub uv_tiling: f32,
    /// Authored height bias for layer blending. Default 0.0.
    pub height_bias: f32,
    /// Authored height scale for layer blending. Default 1.0.
    pub height_scale: f32,
    /// Raw authored layer attributes preserved exactly as they appear in the XML.
    pub authored_attributes: Vec<AuthoredAttribute>,
    /// Raw authored non-scalar child blocks preserved for future reconstruction.
    pub authored_child_blocks: Vec<AuthoredBlock>,
    /// Snapshot of the referenced layer material's scalar response data.
    pub snapshot: Option<MatLayerSnapshot>,
    /// Resolved authored metadata from the selected layer-file submaterial.
    pub resolved_material: Option<ResolvedLayerMaterial>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureSlotBinding {
    pub slot: String,
    pub path: String,
    pub is_virtual: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicParam {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderFamily {
    HardSurface,
    Layer,
    LayerBlendV2,
    Illum,
    MeshDecal,
    GlassPbr,
    DisplayScreen,
    Monitor,
    UiPlane,
    HumanSkinV2,
    Eye,
    HairPbr,
    Organic,
    Hologram,
    HologramCig,
    ShieldHolo,
    UiMesh,
    NoDraw,
    Unknown,
}

impl ShaderFamily {
    pub fn as_str(&self) -> &'static str {
        match self {
            ShaderFamily::HardSurface => "HardSurface",
            ShaderFamily::Layer => "Layer",
            ShaderFamily::LayerBlendV2 => "LayerBlend_V2",
            ShaderFamily::Illum => "Illum",
            ShaderFamily::MeshDecal => "MeshDecal",
            ShaderFamily::GlassPbr => "GlassPBR",
            ShaderFamily::DisplayScreen => "DisplayScreen",
            ShaderFamily::Monitor => "Monitor",
            ShaderFamily::UiPlane => "UIPlane",
            ShaderFamily::HumanSkinV2 => "HumanSkin_V2",
            ShaderFamily::Eye => "Eye",
            ShaderFamily::HairPbr => "HairPBR",
            ShaderFamily::Organic => "Organic",
            ShaderFamily::Hologram => "Hologram",
            ShaderFamily::HologramCig => "HologramCIG",
            ShaderFamily::ShieldHolo => "Shield_Holo",
            ShaderFamily::UiMesh => "UIMesh",
            ShaderFamily::NoDraw => "NoDraw",
            ShaderFamily::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedStringGenMask {
    pub tokens: Vec<String>,
    pub has_decal: bool,
    pub has_parallax_occlusion_mapping: bool,
    pub has_stencil_map: bool,
    pub has_iridescence: bool,
    pub has_vertex_colors: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureSemanticRole {
    BaseColor,
    /// The second blend layer's base colour.
    AlternateBaseColor,
    NormalGloss,
    SecondaryNormalGloss,
    CrackNormalGloss,
    CondensationNormal,
    SpecularSupport,
    SecondarySpecular,
    Detail,
    SecondaryDetail,
    Stencil,
    /// The breakup of a stencil.
    Breakup,
    /// Where a stencil's edges wear.
    StencilWear,
    Height,
    SecondaryHeight,
    /// Large-scale ambient occlusion.
    MacroOcclusion,
    Iridescence,
    AccumulationMask,
    ColorOverlay,
    BlendMask,
    /// Where wear and dirt (on glass also cracks) begin.
    WearMask,
    HalControl,
    ScreenPixelLayout,
    CrackMask,
    Dirt,
    WearGloss,
    TintMap,
    TintMask,
    Opacity,
    Subsurface,
    Emissive,
    HairId,
    HairDirection,
    /// A table of colours, read through `ColorIndex`; not a picture.
    ColorLookup,
    ColorIndex,
    /// The maps of a relief decal laid over a layered surface; not the surface's own.
    DecalBaseColor,
    DecalNormalGloss,
    DecalSpecular,
    DecalHeight,
    DecalSheet,
    TintPaletteDecal,
    RenderToTexture,
    Unknown,
}

impl TextureSemanticRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            TextureSemanticRole::BaseColor => "base_color",
            TextureSemanticRole::AlternateBaseColor => "alternate_base_color",
            TextureSemanticRole::NormalGloss => "normal_gloss",
            TextureSemanticRole::SecondaryNormalGloss => "secondary_normal_gloss",
            TextureSemanticRole::CrackNormalGloss => "crack_normal_gloss",
            TextureSemanticRole::CondensationNormal => "condensation_normal",
            TextureSemanticRole::SpecularSupport => "specular_support",
            TextureSemanticRole::SecondarySpecular => "secondary_specular",
            TextureSemanticRole::Detail => "detail",
            TextureSemanticRole::SecondaryDetail => "secondary_detail",
            TextureSemanticRole::Stencil => "stencil",
            TextureSemanticRole::Breakup => "breakup",
            TextureSemanticRole::StencilWear => "stencil_wear",
            TextureSemanticRole::Height => "height",
            TextureSemanticRole::SecondaryHeight => "secondary_height",
            TextureSemanticRole::MacroOcclusion => "macro_occlusion",
            TextureSemanticRole::Iridescence => "iridescence",
            TextureSemanticRole::AccumulationMask => "accumulation_mask",
            TextureSemanticRole::ColorOverlay => "color_overlay",
            TextureSemanticRole::BlendMask => "blend_mask",
            TextureSemanticRole::WearMask => "wear_mask",
            TextureSemanticRole::HalControl => "hal_control",
            TextureSemanticRole::ScreenPixelLayout => "screen_pixel_layout",
            TextureSemanticRole::CrackMask => "crack_mask",
            TextureSemanticRole::Dirt => "dirt",
            TextureSemanticRole::WearGloss => "wear_gloss",
            TextureSemanticRole::TintMap => "tint_map",
            TextureSemanticRole::TintMask => "tint_mask",
            TextureSemanticRole::Opacity => "opacity",
            TextureSemanticRole::Subsurface => "subsurface",
            TextureSemanticRole::Emissive => "emissive",
            TextureSemanticRole::HairId => "hair_id",
            TextureSemanticRole::HairDirection => "hair_direction",
            TextureSemanticRole::ColorLookup => "color_lookup",
            TextureSemanticRole::ColorIndex => "color_index",
            TextureSemanticRole::DecalBaseColor => "decal_base_color",
            TextureSemanticRole::DecalNormalGloss => "decal_normal_gloss",
            TextureSemanticRole::DecalSpecular => "decal_specular",
            TextureSemanticRole::DecalHeight => "decal_height",
            TextureSemanticRole::DecalSheet => "decal_sheet",
            TextureSemanticRole::TintPaletteDecal => "tint_palette_decal",
            TextureSemanticRole::RenderToTexture => "render_to_texture",
            TextureSemanticRole::Unknown => "unknown",
        }
    }

    /// Whether the texture is a normal map whose file may carry smoothness (the shader's `TexSlot<n>Attached`).
    pub fn is_normal_gloss(&self) -> bool {
        matches!(
            self,
            Self::NormalGloss | Self::SecondaryNormalGloss | Self::CrackNormalGloss | Self::DecalNormalGloss
        )
    }

    /// Whether the texture is a normal map.
    pub fn is_normal(&self) -> bool {
        self.is_normal_gloss() || *self == Self::CondensationNormal
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticTextureBinding {
    pub slot: String,
    pub path: String,
    pub is_virtual: bool,
    pub role: TextureSemanticRole,
    pub authored_attributes: Vec<AuthoredAttribute>,
    pub authored_child_blocks: Vec<AuthoredBlock>,
}

/// How a material's alpha should be handled in glTF.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AlphaConfig {
    Opaque,
    Mask(f32),
    Blend,
}

impl SubMaterial {
    pub fn resolved_layer_material(&self) -> ResolvedLayerMaterial {
        ResolvedLayerMaterial {
            name: self.name.clone(),
            shader: self.shader.clone(),
            shader_family: self.shader_family_name(),
            authored_attributes: self.authored_attributes.clone(),
            public_params: self.public_params.clone(),
            authored_child_blocks: self.authored_child_blocks.clone(),
        }
    }

    pub fn public_param(&self, name: &str) -> Option<&str> {
        self.public_params
            .iter()
            .find(|param| param.name.eq_ignore_ascii_case(name))
            .map(|param| param.value.as_str())
    }

    pub fn public_param_f32(&self, names: &[&str]) -> Option<f32> {
        names.iter().find_map(|name| {
            self.public_param(name)
                .and_then(|value| value.parse::<f32>().ok())
        })
    }

    pub fn public_param_rgb(&self, names: &[&str]) -> Option<[f32; 3]> {
        names
            .iter()
            .find_map(|name| self.public_param(name).map(parse_rgb))
    }

    pub fn first_texture_path_for_role(&self, role: TextureSemanticRole) -> Option<String> {
        self.semantic_texture_slots()
            .into_iter()
            .find(|binding| binding.role == role && !binding.is_virtual)
            .map(|binding| binding.path)
    }

    pub fn has_virtual_input(&self, input: &str) -> bool {
        self.texture_slots
            .iter()
            .any(|binding| binding.is_virtual && binding.path.eq_ignore_ascii_case(input))
    }

    pub fn primary_uv_tiling(&self) -> Option<f32> {
        self.layers.first().and_then(|layer| {
            if (layer.uv_tiling - 1.0).abs() > f32::EPSILON {
                Some(layer.uv_tiling)
            } else {
                None
            }
        })
    }

    pub fn resolved_palette_color(&self, palette: Option<&TintPalette>) -> Option<[f32; 3]> {
        let palette = palette?;
        match self.palette_tint {
            1 => Some(palette.primary),
            2 => Some(palette.secondary),
            3 => Some(palette.tertiary),
            _ if self.is_glass() => Some(palette.glass),
            _ => None,
        }
    }

    pub fn resolved_layer_color(
        &self,
        layer: &MatLayer,
        palette: Option<&TintPalette>,
    ) -> [f32; 3] {
        if let Some(palette) = palette {
            match layer.palette_tint {
                1 => return palette.primary,
                2 => return palette.secondary,
                3 => return palette.tertiary,
                _ => {}
            }
        }
        layer.tint_color
    }

    /// The family of the material's shader. The engine looks up a shader by
    /// name without case (a material file may name `HologramCIG` `Hologramcig`).
    pub fn shader_family(&self) -> ShaderFamily {
        match self.shader.to_ascii_lowercase().as_str() {
            "hardsurface" => ShaderFamily::HardSurface,
            "layer" => ShaderFamily::Layer,
            "layerblend_v2" => ShaderFamily::LayerBlendV2,
            "illum" => ShaderFamily::Illum,
            "meshdecal" => ShaderFamily::MeshDecal,
            "glasspbr" | "scopepbr" => ShaderFamily::GlassPbr,
            "displayscreen" => ShaderFamily::DisplayScreen,
            "monitor" => ShaderFamily::Monitor,
            "uiplane" => ShaderFamily::UiPlane,
            "humanskin_v2" => ShaderFamily::HumanSkinV2,
            "eye" => ShaderFamily::Eye,
            "hairpbr" => ShaderFamily::HairPbr,
            "organic" => ShaderFamily::Organic,
            "hologram" => ShaderFamily::Hologram,
            "hologramcig" => ShaderFamily::HologramCig,
            "shield_holo" => ShaderFamily::ShieldHolo,
            "uimesh" => ShaderFamily::UiMesh,
            "nodraw" => ShaderFamily::NoDraw,
            _ if self.is_nodraw => ShaderFamily::NoDraw,
            _ => ShaderFamily::Unknown,
        }
    }

    /// The family name the export writes: the enum's name, or for a shader
    /// with no enum entry (`Ping`, `Sky`, `Particles`) its `.mtl` shader name,
    /// so the family survives into the sidecar (WOR-1420).
    pub fn shader_family_name(&self) -> String {
        match self.shader_family() {
            ShaderFamily::Unknown => self.shader.clone(),
            family => family.as_str().to_string(),
        }
    }

    pub fn decoded_string_gen_mask(&self) -> DecodedStringGenMask {
        let tokens: Vec<String> = self
            .string_gen_mask
            .split('%')
            .filter(|token| !token.is_empty())
            .map(|token| token.to_string())
            .collect();
        let has_token = |needle: &str| {
            tokens
                .iter()
                .any(|token| token.eq_ignore_ascii_case(needle))
        };

        DecodedStringGenMask {
            has_decal: has_token("DECAL") || has_token("DECALS"),
            has_parallax_occlusion_mapping: has_token("PARALLAX_OCCLUSION_MAPPING"),
            has_stencil_map: has_token("STENCIL_MAP"),
            has_iridescence: has_token("IRIDESCENCE"),
            has_vertex_colors: has_token("VERTCOLORS"),
            tokens,
        }
    }

    pub fn semantic_texture_slots(&self) -> Vec<SemanticTextureBinding> {
        let flags = self.decoded_string_gen_mask();

        self.texture_slots
            .iter()
            .map(|binding| {
                let authored = self.authored_texture(binding);
                SemanticTextureBinding {
                    slot: binding.slot.clone(),
                    path: binding.path.clone(),
                    is_virtual: binding.is_virtual,
                    role: classify_texture_role(self, &flags, binding),
                    authored_attributes: authored
                        .map(|texture| texture.attributes.clone())
                        .unwrap_or_default(),
                    authored_child_blocks: authored
                        .map(|texture| texture.child_blocks.clone())
                        .unwrap_or_default(),
                }
            })
            .collect()
    }

    /// The path of the first texture with this role.
    pub(crate) fn texture_with_role(&self, role: TextureSemanticRole) -> Option<String> {
        self.semantic_texture_slots().into_iter().find(|binding| binding.role == role).map(|binding| binding.path)
    }

    fn authored_texture(&self, binding: &TextureSlotBinding) -> Option<&AuthoredTexture> {
        self.authored_textures.iter().find(|texture| {
            texture.slot == binding.slot
                && texture.path == binding.path
                && texture.is_virtual == binding.is_virtual
        })
    }

    /// Determine alpha config from parsed .mtl attributes.
    /// Priority: NoDraw → StringGenMask decal flags → AlphaTest → pass opacity → Opaque.
    pub fn alpha_config(&self) -> AlphaConfig {
        if self.is_nodraw {
            return AlphaConfig::Blend;
        }
        // Decals use alpha blending for layering on top of hull geometry.
        // MeshDecal shader is always a decal overlay, even without %DECAL flag.
        // Note: STENCIL_MAP on non-MeshDecal shaders (e.g. HardSurface camo paints)
        // is for the stencil pattern system, NOT alpha blending — don't treat as decal.
        if self.is_decal() {
            return AlphaConfig::Blend;
        }
        if self.alpha_test > 0.0 {
            return AlphaConfig::Mask(self.alpha_test);
        }
        // Only a pass that blends with the material opacity (the shader
        // graph's per-family pass rule) makes it transparent (WOR-2133).
        if crate::shader_graph::pass_opacity::pass_opacity(self) < 1.0 {
            return AlphaConfig::Blend;
        }
        AlphaConfig::Opaque
    }
    /// Whether this material draws nothing whatever its pass: the NoDraw
    /// shader. Opacity does not hide geometry here: whether it hides or
    /// blends depends on the shader's pass (an Illum material with opacity
    /// below 1 draws in its transparent pass with that alpha; DisplayScreen
    /// and GlassPBR ignore it), which the shader graph resolves (WOR-2125).
    pub fn should_hide(&self) -> bool {
        self.is_nodraw
    }

    /// Whether this material is a decal overlay (needs alpha texture to look
    /// correct): the `%DECAL` gen-mask token (whole token — LayerBlend_V2's
    /// `%DECALS` decal-sheet feature is not it) or the MeshDecal shader.
    /// On glass and screens (GlassShared) `%DECAL` is a sheet on the pane.
    pub fn is_decal(&self) -> bool {
        if matches!(self.shader_family(), ShaderFamily::GlassPbr | ShaderFamily::DisplayScreen) {
            return false;
        }
        // The whole `%DECAL` token: LayerBlend_V2's `%DECALS` (a decal sheet,
        // see `DecodedStringGenMask::has_decal`) is not a decal surface.
        self.string_gen_mask.split('%').any(|t| t.eq_ignore_ascii_case("DECAL")) || self.shader == "MeshDecal"
    }

    /// Whether the engine draws this material blended over what is behind
    /// it: a decal, or a pass with a blend state (the shader family's pass
    /// rule, [`crate::shader_graph::pass_opacity::pass_blends`]). Two
    /// coincident copies of an opaque surface draw the same pixels; two
    /// copies of a blended one draw it denser.
    pub fn draws_blended(&self) -> bool {
        self.is_decal() || crate::shader_graph::pass_opacity::pass_blends(self)
    }

    /// Whether this material uses a glass shader family.
    pub fn is_glass(&self) -> bool {
        self.shader_family() == ShaderFamily::GlassPbr
    }

    /// glTF roughness factor derived from CryEngine Shininess.
    ///
    /// CryEngine Shininess (0-255) = smoothness. The GBuffer stores
    /// "Gloss/smoothness" and EFTT_SMOOTHNESS maps to the `_ddna` alpha channel.
    /// Roughness = 1.0 - smoothness, where smoothness = shininess / 255.
    ///
    /// HardSurface, LayerBlend, and Illum shaders typically set Shininess=255 as a
    /// placeholder because they derive per-pixel smoothness from the `_ddna` alpha
    /// channel. Without per-pixel smoothness texture data, the literal 0.0 roughness
    /// creates an unrealistic mirror finish. Use a default of 0.5 for these shaders.
    pub fn roughness(&self) -> f32 {
        let smoothness = (self.shininess / 255.0).clamp(0.0, 1.0);
        let roughness = 1.0 - smoothness;
        // Shaders that use per-pixel smoothness set Shininess=255 as a placeholder.
        // Without the _ddna texture, this produces roughness=0 (mirror). Use a
        // reasonable default instead.
        if roughness == 0.0 && self.uses_per_pixel_smoothness() {
            0.5
        } else {
            roughness
        }
    }

    /// Whether this material's shader derives smoothness from a texture rather than
    /// the scalar Shininess value.
    fn uses_per_pixel_smoothness(&self) -> bool {
        let s = self.shader.to_lowercase();
        s.contains("hardsurface")
            || s.contains("layerblend")
            || s == "illum"
            || self.shader_family() == ShaderFamily::GlassPbr
    }

    /// glTF metallic factor derived from authored response data.
    ///
    /// This uses the same bounded authored-data classifier as layer materials, but
    /// without optional sentinel `_spec` sampling because generic submaterials do
    /// not carry the resolved layer texture context here.
    pub fn metallic(&self) -> f32 {
        layer_metallic_with_surface_type(
            self.diffuse,
            self.specular,
            None,
            Some(self.surface_type.as_str()),
        )
    }

    /// For metallic materials, the base color should come from the specular color
    /// (which IS the metal color in CryEngine's specular workflow).
    pub fn metal_base_color(&self) -> Option<[f32; 3]> {
        if self.metallic() > 0.5 {
            Some(self.specular)
        } else {
            None
        }
    }

    /// A shader permutation selects emittance independently of texture filenames.
    pub fn has_emittance_map(&self) -> bool {
        self.decoded_string_gen_mask().tokens.iter().any(|token| {
            matches!(token.as_str(), "EMITTANCE_MAP" | "MACRO_EMISSIVE_MAP")
        })
    }

    /// Black Emissive is an untinted surface, not a black emission multiplier.
    pub fn emissive_tint(&self) -> [f32; 3] {
        if self.emissive.iter().any(|component| *component != 0.0) {
            self.emissive
        } else {
            [1.0; 3]
        }
    }

    /// Authored CryEngine material flags, independent of shader/mesh names.
    pub fn material_flags(&self) -> u64 {
        let Some(attr) = self.authored_attributes.iter().find(|a| a.name == "MtlFlags") else {
            return 0; // An absent flag bitset has no enabled flags.
        };
        let value = attr.value.trim();
        let parsed = if let Some(hex) = value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")) {
            i64::from_str_radix(hex, 16)
        } else {
            value.parse::<i64>()
        };
        parsed.map(|flags| flags as u64).unwrap_or_else(|error| {
            log::warn!("Invalid authored MtlFlags {:?}: {error}", attr.value);
            0
        })
    }

    /// Authored MtlFlags 0x8000: the editor's MATERIAL_PROPERTY_LINKED_GLOW. Every
    /// `*_Linked` / `*_Unlinked` submaterial pair differs only by this bit, so it
    /// marks a glow card driven at run time, not forward rendering.
    pub fn has_linked_glow(&self) -> bool {
        self.material_flags() & 0x8000 != 0
    }

    /// Authored MTL_FLAG_ADDITIVE: the game adds the colour of a forward
    /// pass to what is behind the surface.
    pub fn is_additive(&self) -> bool {
        self.material_flags() & 0x4 != 0
    }

    /// Authored MTL_FLAG_2SIDED, separate from the legacy decal-sidedness policy.
    pub fn authored_two_sided(&self) -> bool {
        self.material_flags() & 0x2 != 0
    }

    /// Glow overrides linked-glow Illum cards, which override emittance-map strength.
    pub fn emissive_strength(&self) -> f32 {
        if self.glow > 0.0 {
            self.glow
        } else if matches!(self.shader_family(), ShaderFamily::Illum | ShaderFamily::HardSurface)
            && self.has_linked_glow()
            && self.emissive.iter().any(|component| *component != 0.0)
        {
            1.0 // Emissive is applied once, as tint, never again as strength.
        } else if self.has_emittance_map() {
            1.0
        } else {
            0.0
        }
    }

    /// Tint times authored emission strength, used by bundled glTF and screen
    /// back-colour generation too. Surface colour is applied by the texture path.
    pub fn emissive_factor(&self) -> [f32; 3] {
        self.emissive_tint().map(|component| component * self.emissive_strength())
    }

    pub fn is_double_sided(&self) -> bool {
        self.is_decal()
    }
}

/// Classify a layer material as metallic from authored response data.
///
/// The first rule uses explicit authored PBR scalars: dark diffuse + high
/// specular means conductor. A metal SurfaceType plus high specular also means
/// conductor even when diffuse is bright. For the common authored sentinel case
/// (`Diffuse=[1,1,1]`, `Specular=[1,1,1]`) the real F0 response lives in the
/// linked `_spec` texture, so an optional mean-RGB sample can be supplied.
pub fn layer_metallic(
    diffuse: [f32; 3],
    specular: [f32; 3],
    specular_texture_mean: Option<f32>,
) -> f32 {
    layer_metallic_with_surface_type(diffuse, specular, specular_texture_mean, None)
}

pub fn layer_metallic_with_surface_type(
    diffuse: [f32; 3],
    specular: [f32; 3],
    specular_texture_mean: Option<f32>,
    surface_type: Option<&str>,
) -> f32 {
    let max_diffuse = diffuse.into_iter().fold(f32::MIN, f32::max);
    let max_specular = specular.into_iter().fold(f32::MIN, f32::max);

    if max_diffuse < 0.10 && max_specular > 0.25 {
        return 1.0;
    }

    if surface_type
        .map(|surface_type| surface_type.to_ascii_lowercase().contains("metal"))
        .unwrap_or(false)
        && max_specular > 0.25
    {
        return 1.0;
    }

    let is_authored_sentinel = max_diffuse >= 0.95 && max_specular >= 0.95;
    if is_authored_sentinel
        && let Some(mean) = specular_texture_mean
        && mean > 0.25
        && mean < 0.95
    {
        return 1.0;
    }

    0.0
}

pub fn resolve_layer_submaterial<'a>(
    materials: &'a MtlFile,
    selector: &str,
) -> Option<&'a SubMaterial> {
    let selector = selector.trim();
    if selector.is_empty() {
        return materials.materials.first();
    }

    if let Some(material) = materials
        .materials
        .iter()
        .find(|material| material.name.eq_ignore_ascii_case(selector))
    {
        return Some(material);
    }

    if let Ok(index) = selector.parse::<usize>() {
        if let Some(material) = materials.materials.get(index) {
            return Some(material);
        }
    }

    materials.materials.first()
}

pub fn parse_mtl(data: &[u8]) -> Result<MtlFile, Error> {
    let xml = starbreaker_cryxml::from_bytes(data)?;
    let root = xml.root();

    let sub_materials_node = xml
        .node_children(root)
        .find(|child| xml.node_tag(child) == "SubMaterials");

    let material_set = if sub_materials_node.is_some() {
        let public_params = xml
            .node_children(root)
            .filter(|child| xml.node_tag(child) == "PublicParams")
            .flat_map(|node| parse_public_params(&xml, node))
            .collect::<Vec<_>>();
        let child_blocks = xml
            .node_children(root)
            .filter(|child| {
                let tag = xml.node_tag(child);
                tag != "SubMaterials" && tag != "PublicParams"
            })
            .map(|child| parse_authored_block(&xml, child))
            .collect::<Vec<_>>();
        MaterialSetAuthoredData {
            sub_materials: true,
            attributes: collect_authored_attributes(&xml, root),
            public_params,
            child_blocks,
        }
    } else {
        MaterialSetAuthoredData::default()
    };

    let materials = if let Some(sub_node) = sub_materials_node {
        xml.node_children(sub_node)
            .filter(|child| xml.node_tag(child) == "Material")
            .map(|mat_node| parse_sub_material(&xml, mat_node))
            .collect()
    } else {
        vec![parse_sub_material(&xml, root)]
    };

    Ok(MtlFile {
        materials,
        source_path: None,
        paint_override: None,
        material_set,
    })
}

fn collect_authored_attributes(
    xml: &starbreaker_cryxml::CryXml,
    node: &starbreaker_cryxml::CryXmlNode,
) -> Vec<AuthoredAttribute> {
    xml.node_attributes(node)
        .map(|(name, value)| AuthoredAttribute {
            name: name.to_string(),
            value: value.to_string(),
        })
        .collect()
}

fn parse_public_params(
    xml: &starbreaker_cryxml::CryXml,
    node: &starbreaker_cryxml::CryXmlNode,
) -> Vec<PublicParam> {
    xml.node_attributes(node)
        .map(|(name, value)| PublicParam {
            name: name.to_string(),
            value: value.to_string(),
        })
        .collect()
}

fn parse_authored_block(
    xml: &starbreaker_cryxml::CryXml,
    node: &starbreaker_cryxml::CryXmlNode,
) -> AuthoredBlock {
    AuthoredBlock {
        tag: xml.node_tag(node).to_string(),
        attributes: collect_authored_attributes(xml, node),
        children: xml
            .node_children(node)
            .map(|child| parse_authored_block(xml, child))
            .collect(),
    }
}

fn parse_sub_material(
    xml: &starbreaker_cryxml::CryXml,
    node: &starbreaker_cryxml::CryXmlNode,
) -> SubMaterial {
    let authored_attributes = collect_authored_attributes(xml, node);
    let mut name = String::new();
    let mut shader = String::new();
    let mut diffuse = [1.0f32; 3];
    // The game's material starts both at 0, and its writer leaves them out when
    // they are 0 (`StarCitizen.exe 4.10.201.48085 sub_1405f8d60`, `sub_146e535c0`).
    let mut specular = [0.0f32; 3];
    let mut shininess = 0.0f32;
    let mut surface_type = String::new();
    // The engine's opacity starts at 0 (CryEngine `CInputLightMaterial::
    // m_Opacity`) and the material editor leaves `Opacity` out when it is 0
    // (0 of ~70k ship submaterials write `Opacity="0"`). So a material with no
    // `Opacity` has opacity 0: an Illum one draws in its transparent pass with
    // alpha 0, which is how the game hides `fx_transparent_material.mtl`
    // (WOR-2125). The shader graph binding tables assume the same value.
    let mut opacity = 0.0f32;
    let mut alpha_test = 0.0f32;
    let mut emissive = [0.0f32; 3];
    let mut glow = 0.0f32;
    let mut string_gen_mask = String::new();
    let mut is_nodraw = false;

    for (key, val) in xml.node_attributes(node) {
        match key {
            "Name" => name = val.to_string(),
            "Shader" => {
                shader = val.to_string();
                if val == "NoDraw" {
                    is_nodraw = true;
                }
            }
            "Diffuse" => diffuse = parse_rgb(val),
            "Specular" => specular = parse_rgb(val),
            "Shininess" => shininess = val.parse().unwrap_or(0.0),
            "Emissive" => emissive = parse_rgb(val),
            "Glow" | "GlowAmount" => glow = val.parse().unwrap_or(0.0),
            "SurfaceType" => surface_type = val.to_string(),
            "Opacity" => opacity = val.parse().unwrap_or(1.0),
            "AlphaTest" => alpha_test = val.parse().unwrap_or(0.0),
            "StringGenMask" => string_gen_mask = val.to_string(),
            _ => {}
        }
    }

    let mut layers = Vec::new();
    let mut palette_tint: u8 = 0;
    let mut texture_slots = Vec::new();
    let mut public_params = Vec::new();
    let mut authored_textures = Vec::new();
    let mut authored_child_blocks = Vec::new();

    for child in xml.node_children(node) {
        match xml.node_tag(child) {
            "Textures" => {
                for tex in xml.node_children(child) {
                    if xml.node_tag(tex) != "Texture" {
                        continue;
                    }
                    let attributes = collect_authored_attributes(xml, tex);
                    let child_blocks = xml
                        .node_children(tex)
                        .map(|child| parse_authored_block(xml, child))
                        .collect::<Vec<_>>();
                    let mut slot = String::new();
                    let mut file_path = String::new();
                    for attr in &attributes {
                        match attr.name.as_str() {
                            "Map" => slot = attr.value.clone(),
                            "File" => file_path = attr.value.clone(),
                            _ => {}
                        }
                    }
                    let is_virtual = file_path.starts_with('$');
                    if !slot.is_empty() || !file_path.is_empty() {
                        authored_textures.push(AuthoredTexture {
                            slot: slot.clone(),
                            path: file_path.clone(),
                            is_virtual,
                            attributes,
                            child_blocks,
                        });
                    }
                    if !file_path.is_empty() {
                        texture_slots.push(TextureSlotBinding {
                            slot: slot.clone(),
                            path: file_path,
                            is_virtual,
                        });
                    }
                }
            }
            "MatLayers" => {
                for layer in xml.node_children(child) {
                    let authored_attributes = collect_authored_attributes(xml, layer);
                    let authored_child_blocks = xml
                        .node_children(layer)
                        .map(|child| parse_authored_block(xml, child))
                        .collect::<Vec<_>>();
                    let mut lname = String::new();
                    let mut lpath = String::new();
                    let mut lsub_material = String::new();
                    let mut ltint = [1.0f32; 3];
                    let mut lwear_tint = [1.0f32; 3];
                    let mut lpalette: u8 = 0;
                    let mut lgloss_mult: f32 = 1.0;
                    let mut lwear_gloss: f32 = 1.0;
                    let mut luv_tiling: f32 = 1.0;
                    let mut lheight_bias: f32 = 0.0;
                    let mut lheight_scale: f32 = 1.0;
                    for (key, val) in xml.node_attributes(layer) {
                        match key {
                            "Name" => lname = val.to_string(),
                            "Path" if !val.is_empty() => lpath = val.to_string(),
                            "Submtl" => lsub_material = val.to_string(),
                            "TintColor" => ltint = parse_rgb(val),
                            "WearTint" => lwear_tint = parse_rgb(val),
                            "PaletteTint" => lpalette = val.parse().unwrap_or(0),
                            "GlossMult" => lgloss_mult = val.parse().unwrap_or(1.0),
                            "WearGloss" => lwear_gloss = val.parse().unwrap_or(1.0),
                            "UVTiling" => luv_tiling = val.parse().unwrap_or(1.0),
                            "HeightBias" => lheight_bias = val.parse().unwrap_or(0.0),
                            "HeightScale" => lheight_scale = val.parse().unwrap_or(1.0),
                            _ => {}
                        }
                    }
                    if !lpath.is_empty() {
                        layers.push(MatLayer {
                            name: lname,
                            path: lpath,
                            sub_material: lsub_material,
                            tint_color: ltint,
                            wear_tint: lwear_tint,
                            palette_tint: lpalette,
                            gloss_mult: lgloss_mult,
                            wear_gloss: lwear_gloss,
                            uv_tiling: luv_tiling,
                            height_bias: lheight_bias,
                            height_scale: lheight_scale,
                            authored_attributes,
                            authored_child_blocks,
                            snapshot: None,
                            resolved_material: None,
                        });
                    }
                    // First layer with PaletteTint > 0 determines the palette channel
                    if lpalette > 0 && palette_tint == 0 {
                        palette_tint = lpalette;
                    }
                }
            }
            "PublicParams" => {
                public_params.extend(parse_public_params(xml, child));
            }
            _ => authored_child_blocks.push(parse_authored_block(xml, child)),
        }
    }

    let mut material = SubMaterial {
        editable: Default::default(),
        name,
        shader,
        diffuse,
        specular,
        shininess,
        emissive,
        glow,
        surface_type,
        opacity,
        alpha_test,
        string_gen_mask,
        is_nodraw,
        diffuse_tex: None,
        normal_tex: None,
        layers,
        palette_tint,
        texture_slots,
        public_params,
        authored_attributes,
        authored_textures,
        authored_child_blocks,
    };
    material.diffuse_tex = material.texture_with_role(TextureSemanticRole::BaseColor);
    material.normal_tex = material.texture_with_role(TextureSemanticRole::NormalGloss);
    material
}

fn classify_texture_role(
    material: &SubMaterial,
    flags: &DecodedStringGenMask,
    binding: &TextureSlotBinding,
) -> TextureSemanticRole {
    if !binding.is_virtual {
        crate::texture_roles::texture_role(&material.shader, &flags.tokens, &binding.slot)
    } else if binding.path.eq_ignore_ascii_case("$TintPaletteDecal") {
        TextureSemanticRole::TintPaletteDecal
    } else if binding.path.eq_ignore_ascii_case("$RenderToTexture") {
        TextureSemanticRole::RenderToTexture
    } else {
        TextureSemanticRole::Unknown
    }
}

fn parse_rgb(s: &str) -> [f32; 3] {
    let parts: Vec<f32> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    if parts.len() >= 3 {
        [parts[0], parts[1], parts[2]]
    } else {
        [1.0, 1.0, 1.0]
    }
}

/// Extract the MtlName string from a .cgf/.skin metadata IVO file.
pub fn extract_mtl_name(data: &[u8]) -> Option<String> {
    let chunk_file = ChunkFile::from_bytes(data).ok()?;
    let ivo = match &chunk_file {
        ChunkFile::Ivo(ivo) => ivo,
        ChunkFile::CrCh(_) => return None,
    };

    ivo.chunks()
        .iter()
        .find(|c| c.chunk_type == starbreaker_chunks::known_types::ivo::MTL_NAME_IVO320)
        .and_then(|entry| MaterialName::read(ivo.chunk_data(entry)).ok())
        .map(|m| m.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emissive_requires_authored_glow() {
        // Synthetic authored-attribute fixture: neutral Emissive is not energy.
        for shader in ["Illum", "LayerBlend_V2", "MeshDecal"] {
            for (glow, expected) in [("", [0.0; 3]), (" Glow=\"0\"", [0.0; 3]),
                (" Glow=\"0.25\"", [0.125, 0.25, 0.0625])] {
                let xml = format!("<Material Shader=\"{shader}\" Emissive=\"0.5,1,0.25\"{glow}/> ");
                let parsed = parse_mtl(&crate::test_xml::encode(&xml)).unwrap();
                assert_eq!(parsed.materials[0].emissive_factor(), expected, "{xml}");
            }
        }
    }

    /// WOR-2125: the engine's opacity starts at 0 and the material editor
    /// leaves `Opacity` out when it is 0, so a material with no `Opacity` has
    /// opacity 0 (`fx_transparent_material.mtl`). Opacity alone never drops
    /// geometry: the shader's pass decides (only NoDraw is hidden here).
    #[test]
    fn missing_opacity_is_zero_and_only_nodraw_hides() {
        let parse = |xml: &str| parse_mtl(&crate::test_xml::encode(xml)).unwrap().materials.remove(0);
        let missing = parse(r#"<Material Shader="Illum" Diffuse="0,0,0"/>"#);
        assert_eq!(missing.opacity, 0.0);
        assert!(!missing.should_hide());
        let screen = parse(r#"<Material Shader="DisplayScreen"/>"#);
        assert!(!screen.should_hide());
        assert_eq!(parse(r#"<Material Shader="Illum" Opacity="1"/>"#).opacity, 1.0);
        assert!(parse(r#"<Material Shader="NoDraw"/>"#).should_hide());
    }

    fn dummy_submaterial(shader: &str, string_gen_mask: &str) -> SubMaterial {
        SubMaterial {
            editable: Default::default(),
            name: String::new(),
            shader: shader.to_string(),
            diffuse: [1.0, 1.0, 1.0],
            opacity: 1.0,
            alpha_test: 0.0,
            string_gen_mask: string_gen_mask.to_string(),
            is_nodraw: shader == "NoDraw",
            specular: [0.04, 0.04, 0.04],
            shininess: 128.0,
            emissive: [0.0, 0.0, 0.0],
            glow: 0.0,
            surface_type: String::new(),
            diffuse_tex: None,
            normal_tex: None,
            layers: Vec::new(),
            palette_tint: 0,
            texture_slots: Vec::new(),
            public_params: Vec::new(),
            authored_attributes: Vec::new(),
            authored_textures: Vec::new(),
            authored_child_blocks: Vec::new(),
        }
    }

    #[test]
    fn parse_rgb_valid_floats() {
        let result = parse_rgb("0.5,0.25,0.75");
        assert_eq!(result, [0.5, 0.25, 0.75]);
    }

    #[test]
    fn parse_rgb_integers() {
        let result = parse_rgb("1,0,1");
        assert_eq!(result, [1.0, 0.0, 1.0]);
    }

    #[test]
    fn parse_rgb_invalid_fallback() {
        let result = parse_rgb("not,valid,data");
        assert_eq!(result, [1.0, 1.0, 1.0]);
    }

    #[test]
    fn parse_rgb_too_few_components() {
        let result = parse_rgb("0.5,0.25");
        assert_eq!(result, [1.0, 1.0, 1.0]);
    }

    #[test]
    fn parse_rgb_extra_components_ignored() {
        let result = parse_rgb("0.1,0.2,0.3,0.4");
        assert_eq!(result, [0.1, 0.2, 0.3]);
    }

    #[test]
    fn parse_rgb_with_spaces() {
        let result = parse_rgb("0.1, 0.2, 0.3");
        assert_eq!(result, [0.1, 0.2, 0.3]);
    }

    #[test]
    fn shader_family_classifies_known_families() {
        assert_eq!(
            dummy_submaterial("HardSurface", "").shader_family(),
            ShaderFamily::HardSurface
        );
        assert_eq!(
            dummy_submaterial("HologramCIG", "").shader_family(),
            ShaderFamily::HologramCig
        );
        assert_eq!(
            dummy_submaterial("Monitor", "").shader_family(),
            ShaderFamily::Monitor
        );
        assert_eq!(
            dummy_submaterial("ScopePBR", "").shader_family(),
            ShaderFamily::GlassPbr
        );
        assert_eq!(
            dummy_submaterial("NoDraw", "").shader_family(),
            ShaderFamily::NoDraw
        );
        assert_eq!(
            dummy_submaterial("SomethingElse", "").shader_family(),
            ShaderFamily::Unknown
        );
    }

    #[test]
    fn shader_family_name_keeps_the_mtl_name_of_a_shader_outside_the_enum() {
        // WOR-1420: the sidecar's `shader_family` must name a shader with no
        // enum entry (`Ping`) as its .mtl does, not `Unknown`, so the add-on
        // can tell an excluded family from a refused one.
        assert_eq!(dummy_submaterial("Ping", "").shader_family_name(), "Ping");
        assert_eq!(dummy_submaterial("Particleimposter", "").shader_family_name(), "Particleimposter");
        assert_eq!(dummy_submaterial("hologramcig", "").shader_family_name(), "HologramCIG");
        assert_eq!(dummy_submaterial("ScopePBR", "").shader_family_name(), "GlassPBR");
        assert_eq!(dummy_submaterial("Ping", "").resolved_layer_material().shader_family, "Ping");
    }

    #[test]
    fn shader_family_ignores_the_case_of_the_shader_name() {
        // The engine looks up a material's shader by name without case: a
        // material file may name `HologramCIG` as `Hologramcig` (WOR-1124).
        assert_eq!(dummy_submaterial("Hologramcig", "").shader_family(), ShaderFamily::HologramCig);
        assert_eq!(dummy_submaterial("hardsurface", "").shader_family(), ShaderFamily::HardSurface);
    }

    #[test]
    fn resolve_layer_submaterial_prefers_named_selector() {
        let first = dummy_submaterial("Layer", "");
        let mut second = dummy_submaterial("Layer", "");
        second.name = "paint".into();

        let materials = MtlFile {
            materials: vec![first, second],
            source_path: None,
            paint_override: None,
            material_set: Default::default(),
        };

        let resolved = resolve_layer_submaterial(&materials, "paint").expect("layer material");
        assert_eq!(resolved.name, "paint");
    }

    #[test]
    fn resolve_layer_submaterial_falls_back_to_first_material() {
        let mut first = dummy_submaterial("Layer", "");
        first.name = "primary".into();
        let mut second = dummy_submaterial("Layer", "");
        second.name = "wear".into();

        let materials = MtlFile {
            materials: vec![first, second],
            source_path: None,
            paint_override: None,
            material_set: Default::default(),
        };

        let resolved = resolve_layer_submaterial(&materials, "missing").expect("fallback material");
        assert_eq!(resolved.name, "primary");
    }

    #[test]
    fn resolve_layer_submaterial_accepts_numeric_selector() {
        let mut first = dummy_submaterial("Layer", "");
        first.name = "primary".into();
        let mut second = dummy_submaterial("Layer", "");
        second.name = "paint".into();

        let materials = MtlFile {
            materials: vec![first, second],
            source_path: None,
            paint_override: None,
            material_set: Default::default(),
        };

        let resolved = resolve_layer_submaterial(&materials, "1").expect("numeric layer material");
        assert_eq!(resolved.name, "paint");
    }

    #[test]
    fn recursive_authored_blocks_preserve_nested_children() {
        let material_set_block = AuthoredBlock {
            tag: "VertexDeform".into(),
            attributes: vec![AuthoredAttribute {
                name: "DividerY".into(),
                value: "0.25".into(),
            }],
            children: vec![AuthoredBlock {
                tag: "WaveY".into(),
                attributes: vec![AuthoredAttribute {
                    name: "Amp".into(),
                    value: "0.5".into(),
                }],
                children: Vec::new(),
            }],
        };
        let texture_block = AuthoredBlock {
            tag: "TexMod".into(),
            attributes: vec![AuthoredAttribute {
                name: "TileU".into(),
                value: "2".into(),
            }],
            children: vec![AuthoredBlock {
                tag: "Oscillator".into(),
                attributes: vec![AuthoredAttribute {
                    name: "Rate".into(),
                    value: "0.1".into(),
                }],
                children: Vec::new(),
            }],
        };
        let submaterial_block = AuthoredBlock {
            tag: "VertexDeform".into(),
            attributes: vec![AuthoredAttribute {
                name: "DividerX".into(),
                value: "0.5".into(),
            }],
            children: vec![AuthoredBlock {
                tag: "WaveX".into(),
                attributes: vec![AuthoredAttribute {
                    name: "Amp".into(),
                    value: "0.25".into(),
                }],
                children: Vec::new(),
            }],
        };

        assert_eq!(material_set_block.children[0].tag, "WaveY");
        assert_eq!(submaterial_block.children[0].tag, "WaveX");
        assert_eq!(texture_block.children[0].tag, "Oscillator");
        assert_eq!(texture_block.children[0].attributes[0].name, "Rate");
    }

    #[test]
    fn resolved_layer_material_summary_preserves_authored_fields() {
        let mut material = dummy_submaterial("Layer", "");
        material.name = "paint".into();
        material.authored_attributes = vec![AuthoredAttribute {
            name: "MatTemplate".into(),
            value: "layer_shell".into(),
        }];
        material.public_params = vec![PublicParam {
            name: "WearGlossiness".into(),
            value: "0.91".into(),
        }];
        material.authored_child_blocks = vec![AuthoredBlock {
            tag: "VertexDeform".into(),
            attributes: vec![AuthoredAttribute {
                name: "DividerX".into(),
                value: "0.5".into(),
            }],
            children: Vec::new(),
        }];

        let resolved = material.resolved_layer_material();
        assert_eq!(resolved.name, "paint");
        assert_eq!(resolved.shader_family, "Layer");
        assert_eq!(resolved.authored_attributes[0].name, "MatTemplate");
        assert_eq!(resolved.public_params[0].name, "WearGlossiness");
        assert_eq!(resolved.authored_child_blocks[0].tag, "VertexDeform");
    }

    #[test]
    fn layer_metallic_marks_dark_diffuse_colored_spec_as_metal() {
        assert_eq!(
            layer_metallic([0.004, 0.004, 0.004], [0.53, 0.49, 0.44], None),
            1.0
        );
    }

    #[test]
    fn layer_metallic_marks_dark_diffuse_grey_spec_as_metal() {
        assert_eq!(
            layer_metallic([0.0, 0.0, 0.0], [0.35, 0.35, 0.35], None),
            1.0
        );
    }

    #[test]
    fn layer_metallic_marks_sentinel_spec_mean_panel_metal_as_metal() {
        assert_eq!(
            layer_metallic([1.0, 1.0, 1.0], [1.0, 1.0, 1.0], Some(0.67)),
            1.0
        );
    }

    #[test]
    fn layer_metallic_marks_sentinel_full_white_spec_as_dielectric() {
        assert_eq!(
            layer_metallic([1.0, 1.0, 1.0], [1.0, 1.0, 1.0], Some(1.0)),
            0.0
        );
    }

    #[test]
    fn layer_metallic_marks_sentinel_low_spec_mean_as_dielectric() {
        assert_eq!(
            layer_metallic([1.0, 1.0, 1.0], [1.0, 1.0, 1.0], Some(0.24)),
            0.0
        );
    }

    #[test]
    fn layer_metallic_marks_metal_surface_high_specular_bright_diffuse_as_metal() {
        assert_eq!(
            layer_metallic_with_surface_type(
                [1.0, 1.0, 1.0],
                [0.61, 0.61, 0.61],
                None,
                Some("metal_dense"),
            ),
            1.0
        );
    }

    #[test]
    fn layer_metallic_keeps_metal_surface_low_specular_as_dielectric() {
        assert_eq!(
            layer_metallic_with_surface_type(
                [1.0, 1.0, 1.0],
                [0.04, 0.04, 0.04],
                None,
                Some("metal_dense"),
            ),
            0.0
        );
    }

    #[test]
    fn submaterial_metallic_uses_authored_data_not_name() {
        let material = SubMaterial {
            editable: Default::default(),
            name: "chrome".to_string(),
            shader: String::new(),
            diffuse: [1.0, 1.0, 1.0],
            opacity: 1.0,
            alpha_test: 0.0,
            string_gen_mask: String::new(),
            is_nodraw: false,
            specular: [1.0, 1.0, 1.0],
            shininess: 0.0,
            emissive: [0.0, 0.0, 0.0],
            glow: 0.0,
            surface_type: String::new(),
            diffuse_tex: None,
            normal_tex: None,
            layers: Vec::new(),
            palette_tint: 0,
            texture_slots: Vec::new(),
            public_params: Vec::new(),
            authored_attributes: Vec::new(),
            authored_textures: Vec::new(),
            authored_child_blocks: Vec::new(),
        };

        assert_eq!(material.metallic(), 0.0);
    }

    /// A decal surface is the `%DECAL` token; `%DECALS` (LayerBlend_V2's
    /// decal-sheet feature, on whole garments such as undersuits) only gives
    /// the material a decal sheet (texture role), never makes it a decal.
    #[test]
    fn decal_surface_is_the_whole_decal_token() {
        let decal_sheet = dummy_submaterial("LayerBlend_V2", "%NORMAL_MAP%BLEND_MAP%DECALS");
        assert!(decal_sheet.decoded_string_gen_mask().has_decal, "it has a decal sheet");
        assert!(!decal_sheet.is_decal());
        assert!(!decal_sheet.is_double_sided());
        assert!(matches!(decal_sheet.alpha_config(), AlphaConfig::Opaque));
        let decal = dummy_submaterial("Illum", "%DECAL%NORMAL_MAP");
        assert!(decal.is_decal());
        assert!(decal.is_double_sided());
        assert!(matches!(decal.alpha_config(), AlphaConfig::Blend));
    }

    #[test]
    fn decoded_string_gen_mask_splits_tokens() {
        let decoded = dummy_submaterial(
            "HardSurface",
            "%VERTCOLORS%PARALLAX_OCCLUSION_MAPPING%IRIDESCENCE%STENCIL_MAP",
        )
        .decoded_string_gen_mask();

        assert_eq!(decoded.tokens.len(), 4);
        assert!(decoded.has_vertex_colors);
        assert!(decoded.has_parallax_occlusion_mapping);
        assert!(decoded.has_iridescence);
        assert!(decoded.has_stencil_map);
        assert!(!decoded.has_decal);
    }

    #[test]
    fn a_texture_role_does_not_depend_on_the_file_name() {
        let mut material = dummy_submaterial("MeshDecal", "%STENCIL_MAP%DIFFUSE_MAP");
        let bind = |slot: &str, path: &str| TextureSlotBinding {
            slot: slot.into(),
            path: path.into(),
            is_virtual: path.starts_with('$'),
        };
        material.texture_slots = vec![
            bind("TexSlot1", "textures/surface_ddna.tif"),
            bind("TexSlot5", "textures/anything.tif"),
            bind("TexSlot7", "$TintPaletteDecal"),
            bind("TexSlot8", "textures/decal_height.tif"),
        ];
        let roles: Vec<_> = material.semantic_texture_slots().into_iter().map(|binding| binding.role).collect();
        assert_eq!(
            roles,
            [
                TextureSemanticRole::BaseColor,
                TextureSemanticRole::WearMask,
                TextureSemanticRole::TintPaletteDecal,
                TextureSemanticRole::Breakup,
            ]
        );
    }

    /// The material's colour and normal map are the ones its shader reads as such, in whatever slot.
    #[test]
    fn the_colour_and_the_normal_map_follow_from_the_roles() {
        for (shader, tokens, diffuse, normal) in [
            ("Illum", "", Some("one.tif"), Some("two.tif")),
            ("Layer", "", Some("one.tif"), Some("two.tif")),
            ("MeshDecal", "%DIFFUSE_MAP", Some("one.tif"), Some("three.tif")),
            ("HardSurface", "%MACRO_AO_MAP%MACRO_NORMAL_MAP", None, Some("three.tif")),
            ("HardSurface", "", None, None),
            ("LayerBlend_V2", "%DECALS%NORMAL_MAP", None, Some("three.tif")),
            ("Organic", "%LAYERS_AS_DETAIL", Some("three.tif"), Some("two.tif")),
        ] {
            let xml = format!(
                r#"<Material Shader="{shader}" StringGenMask="{tokens}"><Textures><Texture Map="TexSlot1" File="one.tif"/><Texture Map="TexSlot2" File="two.tif"/><Texture Map="TexSlot3" File="three.tif"/></Textures></Material>"#
            );
            let material = parse_mtl(&crate::test_xml::encode(&xml)).unwrap().materials.remove(0);
            assert_eq!(material.diffuse_tex.as_deref(), diffuse, "{shader} {tokens}");
            assert_eq!(material.normal_tex.as_deref(), normal, "{shader} {tokens}");
        }
    }

    /// `%DECAL` on glass is a sheet on the pane: the pane is drawn, with or without one.
    #[test]
    fn a_decal_sheet_does_not_make_glass_a_decal() {
        for shader in ["GlassPBR", "DisplayScreen"] {
            assert!(!dummy_submaterial(shader, "%DECAL%NORMAL_MAP").is_decal());
        }
    }

    #[test]
    fn scope_pbr_materials_are_glass_with_rtt_lens_inputs() {
        let mut material = dummy_submaterial("ScopePBR", "");
        material.surface_type = "glass_thin".into();
        material.texture_slots = vec![
            TextureSlotBinding {
                slot: "TexSlot1".into(),
                path: "$RenderToTexture".into(),
                is_virtual: true,
            },
            TextureSlotBinding {
                slot: "TexSlot2".into(),
                path: "objects/fps_weapons/attachments/sights_scopes/textures/lens_01_ddn.tif"
                    .into(),
                is_virtual: false,
            },
        ];

        let roles: Vec<TextureSemanticRole> = material
            .semantic_texture_slots()
            .into_iter()
            .map(|binding| binding.role)
            .collect();

        assert_eq!(material.shader_family(), ShaderFamily::GlassPbr);
        assert!(material.is_glass());
        assert_eq!(
            roles,
            vec![
                TextureSemanticRole::RenderToTexture,
                TextureSemanticRole::NormalGloss,
            ]
        );
    }

    #[test]
    fn scope_pbr_uses_per_pixel_smoothness_for_roughness() {
        // ScopePBR is glass-family; with the per-pixel smoothness placeholder
        // (Shininess = 255 -> roughness 0) it must fall back to the glass default
        // rather than rendering an unrealistic mirror finish.
        let mut material = dummy_submaterial("ScopePBR", "");
        material.shininess = 255.0;
        assert_eq!(material.roughness(), 0.5);
    }

    #[test]
    fn semantic_preservation_fields_are_available() {
        let mut material = dummy_submaterial("DisplayScreen", "%IRIDESCENCE%VERTCOLORS");
        material.diffuse_tex = Some("textures/base.tif".into());
        material.texture_slots = vec![
            TextureSlotBinding {
                slot: "TexSlot1".into(),
                path: "textures/base.tif".into(),
                is_virtual: false,
            },
            TextureSlotBinding {
                slot: "TexSlot10".into(),
                path: "textures/iridescence_ramp.tif".into(),
                is_virtual: false,
            },
            TextureSlotBinding {
                slot: "TexSlot9".into(),
                path: "$RenderToTexture".into(),
                is_virtual: true,
            },
        ];
        material.public_params = vec![
            PublicParam {
                name: "DisplayScale".into(),
                value: "2.5".into(),
            },
            PublicParam {
                name: "ScreenOn".into(),
                value: "1".into(),
            },
        ];

        assert_eq!(material.texture_slots.len(), 3);
        assert_eq!(material.public_params.len(), 2);
        assert_eq!(material.diffuse_tex.as_deref(), Some("textures/base.tif"));
        assert!(
            material
                .texture_slots
                .iter()
                .any(|slot| slot.is_virtual && slot.path == "$RenderToTexture")
        );
    }

    #[test]
    fn semantic_texture_slots_preserve_authored_texture_metadata() {
        let mut material = dummy_submaterial("Illum", "");
        material.texture_slots = vec![TextureSlotBinding {
            slot: "TexSlot1".into(),
            path: "textures/base.tif".into(),
            is_virtual: false,
        }];
        material.authored_textures = vec![AuthoredTexture {
            slot: "TexSlot1".into(),
            path: "textures/base.tif".into(),
            is_virtual: false,
            attributes: vec![
                AuthoredAttribute {
                    name: "Map".into(),
                    value: "TexSlot1".into(),
                },
                AuthoredAttribute {
                    name: "Used".into(),
                    value: "1".into(),
                },
            ],
            child_blocks: vec![AuthoredBlock {
                tag: "TexMod".into(),
                attributes: vec![AuthoredAttribute {
                    name: "TileU".into(),
                    value: "2".into(),
                }],
                children: Vec::new(),
            }],
        }];

        let slots = material.semantic_texture_slots();

        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].authored_attributes[1].name, "Used");
        assert_eq!(slots[0].authored_attributes[1].value, "1");
        assert_eq!(slots[0].authored_child_blocks[0].tag, "TexMod");
        assert_eq!(
            slots[0].authored_child_blocks[0].attributes[0].name,
            "TileU"
        );
        assert_eq!(slots[0].authored_child_blocks[0].attributes[0].value, "2");
    }
}
