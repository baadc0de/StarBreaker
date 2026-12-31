# Decomposed Export Contract

The decomposed export (`--kind decomposed`) writes a reusable shared-root
package at a caller-selected export directory. The writer is
`crates/starbreaker-3d/src/decomposed.rs`; the Blender addon reads it through
`blender_addon/starbreaker_addon/manifest.py`.

Within that export root:

- `Packages/<package name>/scene.json` describes the root entity, child attachments, interior placements, light definitions, and shared asset references. The package name is the cleaned entity label plus `_LOD<n>_TEX<m>` (e.g. `RSI Aurora Mk2_LOD0_TEX0`).
- `Packages/<package name>/palettes.json` contains shared palette identities that scene instances reference by `palette_id`. It also includes every palette that a material sidecar names in a `DefaultPalette` (role `material_default`) and the game's no-palette record `palette/default` (role `no_palette_default`). A name that has no DataCore record is in the file too, with the contents of the game's no-palette record and its role, which is what the game draws for it. The id is the record name without a trailing `.xml`, with a child or swizzle suffix as in the source name. The sidecar's `default_palette_id` holds it ready.
- `Packages/<package name>/liveries.json` groups scene and material usage by shared palette identity.
- `Packages/<package name>/paints.json` (only when the entity has paint variants) lists each variant's `subgeometry_tag`, `palette_id`, `palette_source`, `display_name`, and `exterior_material_sidecar`. The addon treats it as optional. Each paint keeps its own non-empty `palette_id`. The record under that id contains the paint node's palette (`paint`), its material's default (`material_default`), or the game's no-palette record (`no_palette_default`), in that order. Paint tags come from `SubGeometry` and `Material.materialVariants`. A hull with a paint port lists the tags selected by items that fit the port, including its equipped paint. See [Attached part looks](#attached-part-looks) for how a paint affects the children in `scene.json`.
- `Packages/<package name>/animations/<clip>.json` holds per-clip animation bodies (see [Animation Records](#animation-records)).
- `Packages/<package name>/audio.json` holds the package's audio: triggers resolved to Wwise playable trees, attenuations, buses, rooms and their reverb environments (see [Audio](#audio-wp-a1)); the media are `Audio/<id>.ogg` and `Audio/ir/<id>.f32`.
- `Packages/<package name>/weapon_assembly_diagnostics.json` is written only for FPS weapon assemblies that produced diagnostics.
- `Packages/<package name>/shader_graphs.json` and `Data/ShaderGraphs/...` are written only with the shader graph option (see [Shader Graphs](#shader-graphs)).
- `Data/...` contains reusable mesh assets, material sidecars, and exported textures using canonical P4k-style paths rooted at `Data/`. An engine asset that a material names (`engineassets/...`) is in the game data at `Engine/EngineAssets/...`; it is exported, and named in `source_path`, at `Data/Engine/EngineAssets/...`. Mesh assets are `.glb` with the Glb format and `.blend` with the Blend format (`mesh_asset_extension`); the Blend format also writes `Packages/<package name>/scene.blend`, which links the mesh `.blend` files.
- exporting another ship to the same root reuses matching `Data/...` assets instead of duplicating category-specific copies.

## Scene Manifest

### Glb format

Callers requesting `ExportKind::Decomposed` with `ExportFormat::Glb` now receive
a GLB package with `scene.json`, rather than passing through native Blend
assembly and receiving `scene.blend`. The `__child` mesh rewrite step belongs
to Blend assembly and is Blend-only. The decomposed mesh writer explicitly
sets `GlbOptions.preserve_material_slots`; the behavior does not depend on the
free-form export-kind metadata label. Bundled callers leave that option false.

### GLB mesh assets

The entity CLI accepts `--kind decomposed --format glb|blend`. Socpak packages (`socpak export --kind decomposed`) accept the same formats (GLB through the shared decomposed
exporter, as for entities); `--dds` writes the game's DDS blocks (`TextureContainer::Dds`) instead of PNG. Decomposed
exports default to `blend`; bundled exports continue to use GLB. GLB packages
contain actual per-mesh GLBs and a JSON scene manifest, without `scene.blend`.
The validator accepts both formats and parses GLB mesh payloads structurally.

Decomposed GLB materials are named `<mtl stem>_<submaterial name>_<NN>`, with
`NN` a minimum two-digit decimal index. A primitive's material index `i` is the
array position `submaterials[i]` in its material sidecar, not that entry's
`index` field (which retains the original source slot before hide filtering).
Each mesh retains all sidecar slots through its highest referenced slot;
unused slots within that range are material entries without primitives.
Trailing unused slots are omitted. Meshes sharing a sidecar therefore use the
same material index space. Bundled GLB material naming/deduplication is unchanged.

For the LIVE 4.10.2 Gladius fixture at LOD 1 / mip 2, the root has 274 nodes,
89 meshes and 27 GLB materials: its shared sidecar has 28 slots, and the highest
referenced slot is 26. The package has 45 non-empty mesh GLBs, 23 material
sidecars, 366 PNGs and 63 animation sidecars.

### Biome of a planet

`planet export <socpak> <biome> <output> --kind decomposed` writes a package
of the usual form for one biome of a planet or moon: the biome's plants and
rocks as the placements of one interior, side by side (their positions mean
nothing), and the textures of its ground layers under `Data/`. No other export
writes them.

`biome.json` stands beside `scene.json`:

| Key | Value |
| --- | --- |
| `biome` | The biome as the planet's `.ale` and the object presets (`.opr`) describe it: its cells in the climate tables, colours, `layers` with their archive textures, and `presets` with groups, limits and placement rules. |
| `layer_files` | For each of `biome.layers`, in their order: the package paths of `diffuse`, `normal`, `height` and `medium_normal`; `null` where the archive has no such texture. The alpha part of the normal map is the same file that a material's sidecar gets, under the name of what it holds: `smoothness` (a DDS, the game's value in R) or `roughness` (a grey PNG, √(1 − smoothness): without `--dds`, or where the texture cannot be written as DDS). A layer has one of the two keys, or neither where the texture has no such part. |
| `meshes` | Each mesh with each of its materials: `mesh`, `material` (`null`: the mesh's own), whether it is placed as `object` or `cover`, and `facts` (`own_material`, triangles of every level of detail, vertices, bounds); `facts` is `null` for a mesh that the archive lacks, and the scene leaves it out. |

The format is a prototype and has no version; nothing imports it yet.

### Skybox world

Packages can carry a `world` object in `scene.json`. A decomposed
`socpak export` of a Skybox OC produces a package with this world and no
geometry. A decomposed `entity export --world <skybox socpak>` attaches the
world to an entity package. Both commands use the selected Skybox OC's
placement in its system container. `scripts/export_ship.sh` accepts the same
`--world` argument.

| Key | Value |
| --- | --- |
| `kind` | `"skybox"` |
| `environment` | Export-root-relative path under `Data/`, with the source container's path and the suffix `.world.exr` in place of `.socpak`. |
| `projection` | `"equirectangular"` |
| `strength` | Multiplier that converts the stored linear RGB values back to scene radiance. The RGB float32 writer uses `1.0`. |
| `source` | Object with `container`, `meshes` (array of the brush geometry paths, one per distinct mesh), and `material` paths from the game archive. |
| `excludes` | Array of omitted effects. The defined value is `"starfield"`, for procedural stars. |

The ZIP-compressed RGB EXR has 4096 columns and 2048 rows. Pixel centres are
`u = (column + 0.5) / width` and `v = (row + 0.5) / height`, with the
first EXR row at the +Z pole. In the scene's Z-up frame, the azimuth is
`a = (0.5 - u) * 2π`, the elevation is `e = (0.5 - v) * π`, and the
direction is `(cos(e)*cos(a), cos(e)*sin(a), sin(e))`. The direction matches
Blender's Environment Texture and the add-on's
`env_probe_utils.equirect_directions` after reversing its bottom-to-top row order.

The bake samples the placed mesh's triangle UVs. It stores the game's
DistanceNebula terms `400 * Glow² * Opacity * MatDifColor * texel_linear * texel.a`
in scene radiance. The add-on applies `strength` to an Environment Texture in
the world background at import and refresh. A shot can rotate that world from
system space into its own scene frame. A missing world, or an unsupported kind
or projection, leaves the importer's existing world behavior in effect.

The bake composites every brush of the container the way the DistanceNebula
shader draws them: alpha blending (`SrcAlpha`, `InvSrcAlpha`) over black,
with colour `texture.rgb * gain` and alpha `texture.a * Opacity`. Only front
faces (counter-clockwise as the camera sees them) draw. Brushes draw back to
front by the distance from the camera to their world bounds. A closed box
(Nyx, Pyro) gives one layer; Stanton's layered nebula cards give many.
Records with no geometry (`cgf_index` 0xFFFF) are skipped; a mirrored
placement is an error. Face textures are DDS decoded by StarBreaker (8-bit
block formats, and half-float RGBA, which is always linear).

#### System skybox index (`Data/skyboxes.json`)

`starbreaker skybox export <export root>` bakes the sky of every star system
in the P4k into the shared `Data/` tree and writes `Data/skyboxes.json`. The
system list comes from the archive, not from a name list. A system sky is a
Skybox OC that places at least one brush and that a container in the same
P4k directory places (the system container). Star containers place no brush.
Local backdrops (for example a ring or belt `_bg` container) are in a
sub-directory, so they are not system skies.

```json
{ "skyboxes": [
  { "system": "nyx", "world": { "kind": "skybox", "environment": "Data/…/nyxskybox.world.exr", … } },
  { "system": "stanton", "world": { "kind": "skybox", "environment": "Data/…/stanton_skybox.world.exr", … } },
  { "system": "example", "container": "Data/…/example_skybox.socpak", "error": "…" }
] }
```

- `system` is the name of the directory of the sky container. Entries are
  sorted by it.
- `world` has the same keys as a package `world` above.
- A sky that does not bake has `container` and `error` and no `world`.
  The command fails only when no sky bakes. When the add-on reads the index,
  it reports the system name and error in Blender's console. The System Sky
  list contains only baked skies.
- Every entry has `star`, the light of the system star. The star is the one
  entity with a `SunLightComponentParams` component in the ALE of a container
  in the sky's directory. The rule is the component, not the container name
  or type (Pyro's star container has an empty type, not "Skybox OC").
  The command fails when a system has no star or more than one.

```json
"star": {
  "entity": "pyroStar", "class": "EntityClassDefinition.SunLight",
  "container": "Data/…/pyrostar.socpak",
  "position": [0.0, 0.0, 0.0],
  "color": [1.0, 0.708, 0.546],
  "params": { "radius": 5.7072e8, "surfaceIntensity": 30.0,
              "dist1": 1.06e10, "intensity1": 2.0, …, "distCull": 3.23e11, … }
}
```

- `position` is the star entity position in system space, in metres: the
  system container's placement of the star container times the entity `Pos`.
  This is the same frame as the sky `world`.
- The star is a point light. The direction toward the star from a viewer at
  `p` (system space) is `normalize(position - p)`. The star of each current
  system is at the system origin, so a fixed "star to origin" direction does
  not exist; the consumer computes the direction from the viewer position.
- `color` is the linear RGB of `lightColor` (sRGB8 / 255, then sRGB to linear).
- `params` is the full `SunLightComponentParams`: the entity's delta on top of
  the DataCore class record, so fields the entity omits keep the record value.
  `radius` is the bulb radius. `dist1`…`dist4` and `intensity1`…`intensity4`
  are the authored intensity curve over the viewer distance, `distCull` the
  cull distance, `surfaceIntensity` and `surfaceColor` the star surface.
- Capture check (`reference/in-game/*/space/star_light.txt`, Pyro, viewer at
  (-2e10, -2.5e10, -1.2e10) m): `SunDir` equals `normalize(position - p)` to
  1e-6, `SunBulbSize` equals `radius`, and the `SunColor` channel ratios equal
  `color` to 1e-4. The captured intensity (1.1853 at 3.419e10 m) lies between
  a linear (1.174) and a Catmull-Rom (1.1925) reading of the authored curve,
  so the engine's curve shape is not fixed by this one point. The index gives
  the authored curve, not an evaluated intensity.
- Progress (WOR-2494): the command writes `skybox: finding the system skies`,
  then `skybox: <done>/<count> baking the <system> sky` before each sky, to
  stderr. The index goes to stdout. The Blender add-on's Export System Skies
  button reads these lines for its progress bar.

### Game physics (`include_physics`)

`ExportOptions.include_physics` (default `false`; upstream output unchanged) adds the source's CryPhysics
collision geometry (`.cga` / `.cgf` IVO chunk `0x58DE1772`, decoded by `ivo/physics.rs`) to decomposed GLB mesh
assets (`decomposed_physics.rs`):

- A glTF node of an NMC node carries `extras.sc_physics`: an array of records in that node's own frame (the frame
  of its render vertices). Every record has `part` (the source key's high half: a per-node index, **not** a
  collision filter) and `kind`: `box` (`center`, `half_size`, `axes` = 3 row vectors), `sphere` (`center`,
  `radius`), `cylinder` / `capsule` (`center`, `axis`, `radius`, `half_height`), `trimesh` (`mesh` = index of an
  unreferenced one-primitive glTF mesh, `vertices`, `triangles` counts), or `damage_mesh` / `sdf` (`bytes` only:
  Star Engine damage physics, not collision).
- `material_slot` is the collider's authored submaterial index when present. A trimesh primitive's optional
  `extras.sc_material_slots` points to an unsigned-byte scalar accessor, in triangle order. Index 255 takes the
  collider's own slot. A material sidecar's `collision_surfaces` is the original submaterial array, including
  hidden slots, or a string for a single material used by every index. An attachment's own table can appear as
  `attachment_surfaces` on its record. Render slots carry `surface_type` from the submaterial.
- `class` is present when the node gives one (`physics_class.rs`; the physics chunk itself carries no filter). By the
  node's compiled flags (u32 at +184 of its NMC entry, bit `0x40`): `grid_volume`, a volume of the vehicle's local
  physics grid, no obstacle: the grid reaches as far as the volume does, in the pose of the part that carries it. By
  the node's name (the engine's naming convention): `interaction` (`$IP_*` interaction volumes), `tires_only`
  (`TIRES_ONLY_COLLISION(S)`), `player_only` (`PLAYER_ONLY_COLLISIONS`), `no_terrain` (`IGNORE_TERRAIN_COLLIDE` /
  `_COLLISION`, `NO_TERRAIN_COLLISION`), `no_surface` (a name with `allow_no_collide` on a node without the flag).
  Absent: an ordinary collider.
- One class comes from the geometry: in a trimesh that has triangles with a surface and triangles without one
  (per-triangle sub-material index 255), the latter are split off into a second `trimesh` record on the same
  node, same `part`, `class: "no_surface"`, after the record of the triangles with a surface. On vehicle hulls
  they are the faces that close the collider over an opening another part fills (ramp, door, canopy, gear bay,
  engine nozzle): no obstacle to what passes the opening. A node that gives a class keeps one record; so
  does a trimesh without a surface on any triangle (an ordinary collider).
- Nodes the export drops (`filter_nmc_hierarchy`, e.g. `$proxy_*`) that carry colliders are recreated as
  transform-only nodes. Whole-object physics (`0xFFFF`) sits on the object's single geometry node, else on a
  `$physics_object` node whose frame is the object's.
- A character definition (`.cdf`, CryXmlB) carries no physics chunk: its mesh asset gets the physics of each
  attachment's `Binding` file (in 4.10.2 all 148 distinct `CA_BONE` `.cgf` / `.cga` parts of the 1 703 `.cdf`
  carry `StatObjPhysics`). A `CA_BONE` part's records sit under the glTF node of its `BoneName` (the frame its
  rigid render part moves with; per-node records on transform-only recreations of the part's NMC nodes,
  whole-object records on a matrix-less `$physics_object` child); a part on no bone, or on a bone the GLB lacks,
  sits in the object's frame as above. Each such record carries `source`, the attachment's `Binding` path.
- `root_entity.physics_grid` (vehicles; `physics_grid.rs`): the vehicle's physics-grid volume from DataCore
  `VehicleComponentParams.physicsGrid.physicsProxy` — `{ "source_path", "shapes": [...] }`, shapes as above but in
  the root entity's frame (CryEngine Z-up metres) with trimesh `vertices` / `triangles` inline: each node's NMC
  matrix composed down its parent hierarchy, as the GLB writer places render vertices (`nmc_world_matrices`; an
  identity-or-zero matrix is identity). Each shape is its own closed volume. Inside it an actor belongs to the
  vehicle's grid, where the root entity's own colliders (its exterior hull) do not block it. Absent when the record
  names none, or a file that the archive does not hold (logged as a warning).
- Asset reuse (`existing_asset_paths`, the CLI's `--skip-existing-assets`) matches paths only: an existing GLB is
  reused whether or not it was written with `include_physics`. Do not mix exports with and without physics in one
  output root (the CLI and app always export without; the asset path carries no physics flag).

### Manifest fields

`scene.json` (`build_scene_manifest_value`) carries these top-level keys:

- `version` (`2`) and `export_kind` (`"Decomposed"`)
- Optional `world`, described in [Skybox world](#skybox-world).
- `package_rule`: `root`, `package_dir` (`Packages/<package name>`),
  `paths_are_relative_to_export_root` (always `true`), `shared_asset_root`
  (`Data`), `normalized_p4k_relative_paths`. All asset paths in the package are
  relative to the selected export root.
- `root_entity`: `entity_name`, `geometry_path`, `material_path`,
  `mesh_asset`, `material_sidecar`, `palette_id`, and optionally `animations`
  (only the root entity carries animations) and, in character packages,
  `character` (the resolved CHF material customization and HumanSkin_V2
  wrinkle-slot layout; written by `character/package.rs`; a package made by
  `character build` adds `character.build`, see Character build; a Blender
  character package adds `character.outfit`, see Character pieces), and with
  `include_physics` `physics_grid` (vehicles; see Game physics), and `landing`
  (vehicles; see below). `mesh_asset` is
  `null` when the root has no geometry (no vertices, no NMC nodes — e.g. a
  socpak scene root, or a character GLB whose head a full helmet hides); the
  `.blend` then has no root mesh object and the root entity's armature sits
  at its anchor (see [scene.blend armatures](#sceneblend-armatures)).
  In a character package the head material is the `.mtl` that the CHF
  selects with the CHF overrides merged in (textures, parameters, colours
  and the customizer's generation flags), as the game draws it. It is this
  character's own material, so its sidecar and `material_path` are at
  `Characters/<name>/<file>.mtl`, not at the game path. The head's entry in
  `character.customization[]` names the same path in `mtl_path`. A consumer
  finds the CHF overrides of a material by this path, so the two are
  always equal. Each other part is the same: a part is bound to the CHF
  port whose item record lists the part's geometry, and gets the overrides
  of that port's CHF slot (body skin tone, hair, brow and beard dye, the
  universal scalp's tint, the iris colour) and the customizer's flags, at
  `Characters/<name>/<file>.mtl`. Parts that share a `.mtl` (a hair and the
  universal scalp) share one merged copy. The entry's
  `applies_to.mtl_path` names this path and `applies_to.submaterials` the
  submaterial indices that got the entry's overrides, in the order of its
  `submaterials` (the customizer's `submaterialsToEdit`); an entry that
  selects the `.mtl` (the head, the body) names it in `mtl_path` too. A CHF
  value whose shader parameter no serialization preset of the slot (or of
  the slot that links it) exports is not applied.
- `root_entity.character.controls` (`character/face_controls.rs`, WOR-1670):
  the face colours and amounts that a consumer edits after import with no
  rebuild. Each parameter that a serialization preset exports for a CHF slot
  stays an input of the graph of each merged submaterial, also when its value
  is 0, and each exported texture slot keeps its image read (see Shader
  Graphs, `slot_defaults`). One entry for each control that reaches a
  material of the package, in the customizer's order:
  ```json
  {"id": "Complexion/FrecklesAmount", "group": "Complexion",
   "group_name": "Complexion", "input": "FrecklesAmount", "type": "float",
   "value": 0.51, "range": [0.0, 1.0],
   "targets": [{"material": "Characters/<name>/<file>.mtl", "submaterials": [0]}]}
  ```
  - A `float` or `colour` control is one `SCharacterCustomizerShaderParam*`
    of the character customizer (`EntityComponentCharacterCustomizerParams`,
    `flowSteps[].features[]` and their `subFeatures`; a `devModeOnly`
    feature gives none). `id` is `<feature idString>/<parameter>`; `group`
    is the feature's `idString`, `group_name` its localized name (its own
    key, else its parent's unless the parent is a DNA feature, else its
    `debugName`). `input` is the graph input (the shader parameter) in each
    target. `value` is the merged value of the first target: a number, or a
    linear RGB colour (the material value; the CHF stores sRGB). `range` is
    the `min`, `max` of a float. A control with
    `applyToCurrentFeatureMaterial` is one control for each sub-feature's
    item, with `item` (the sub-feature's `debugName`).
  - `targets`: the materials (`applies_to.mtl_path` of
    `character.customization`) and submaterial indices that the control
    edits: the submaterials of the control's slot, of each slot that the
    slot's item links (`linkedMaterials`: the hair dye reaches the scalp),
    and of a slot that stores the same CHF colour key and has no control of
    its own for the parameter (the body follows the head's skin tone,
    `BodyColor`).
  - A `pattern` control is an exported texture slot that the CHF fills
    (`input` `TexSlotN`; `label` the preset's `debugName`, `Tattoo`;
    `group_name` the CHF slot's name, `Head Material`):
    `value` `true` shows the CHF image, `false` the engine default of the
    slot (`slot_defaults`). `id` is `<CHF slot name>/<input>`
    (`Head Material/TexSlot9`); `group` is `pattern/<CHF slot name>`.
  - `order` (WOR-1703): the place of the `group` feature in the customizer
    (`flowSteps[].features[]` and their `subFeatures`, depth first, no
    `devModeOnly`). A panel shows its fold-outs by the lowest `order` of their
    controls and choice slots. A `pattern` control's group is no feature: it
    has no `order` (after the others). An older export has none.
  A package from an older export has no `controls`.
- `root_entity.character.choices` (`character/choices.rs`,
  `character/choices_package.rs`, WOR-1671): the face choices of the
  character customizer, one option at a time after import. `set` (and
  `styles`) is the choice set of the export (see Character build,
  `--choices`): which options besides the file's the package holds. A GLB
  holds the file's only. `slots`, in the customizer's order:
  ```json
  {"id": "HairSelect", "kind": "item", "label": "Hair", "group": "HairSelect", "port": "hair_itemport", "current": "hair_18",
   "options": [{"id": "hair_10", "label": "hair_10", "exported": true,
                "objects": ["m_hair_10", "m_rsi_snoopy_cap_01", "m_hair_10_casual", "m_hair_10_mask"],
                "linked": [{"port": "Universal_Scalp_ItemPort", "objects": ["m_universal_scalp"], "material_from": "m_hair_10"}]},
               {"id": "hair_44", "label": "hair_44", "exported": false}]}
  {"id": "MakeupSelect_Cheeks", "kind": "pattern", "label": "Makeup - Cheeks", "group": "Makeup_Cheeks_shaderEdit", "input": "TexSlot14",
   "targets": [{"material": "Characters/<name>/<file>.mtl", "submaterials": [0]}], "current": "",
   "options": [{"id": "", "label": "", "exported": true, "image": null, "values": {"Makeup2NumTilesV": 8}},
               {"id": "makeup_blush_4x8_02", "label": "makeup_blush_4x8_02", "exported": true,
                "image": "Data/Objects/.../makeup_blush_4x8_02_TEX0.png", "values": {"Makeup2NumTilesV": 4}}]}
  ```
  - `id` is the feature's `idString`; `label` its localized name, else its
    `debugName`. `current` is the file's option (`""`: none). `exported`
    false: an option of DataCore that the package does not hold (a consumer
    lists it and needs another export for it). An option's `id` is the item's
    class name, or the image's file stem in lower case (`""`: none).
    `group` is the panel group of the slot: the first `character.controls`
    `group` that is the feature or one of its sub-features (a makeup
    select's colour controls are on its `..._shaderEdit` sub-feature), else
    the slot's own `id` (a group of its own).
    `order` is the customizer place of `group`, as in `character.controls`.
  - `item`: an `itemType` feature with a `materialParams` (hair, beard,
    stubble, brows). Its options are the records whose `AttachDef.Type` is
    the `itemType`, whose `AttachDef.Tags` hold its `requiredTags` and the
    customizer's `featureItemTags`, and that the sex wears wrap-deformed; the
    file's item is one also when it does not qualify. `addEmptyEntry` adds
    the option `""`. `port` is the attachment of `materialParams` less
    `_SkinItemPort`. Each held option is fitted to the file's face as the
    file's items are, with the tag context of the file with this option in
    place of the file's item. `objects` are package entity names (`children`):
    the option's mesh and its head wear meshes (shared meshes, the cap, are in
    each option that has them). An object of an option is shown when it is in
    the chosen option of its slot and not in `outfit.covered_objects` (the
    head wear rule covers each option's meshes as it covers the file's). The
    file's hair dye reaches each held style (its material gets the slot's
    overrides; `character.controls` targets it). `linked`: for each port of
    `linkedItemPortNames` whose material follows the option (the scalp takes
    the style's `.mtl` through its `materialVariants`), the objects on that
    port and the object whose material sidecar they take.
  - `pattern`: a feature with a `textures` list (the 3 makeup layers, the
    tattoo, the blemishes). `input` is its texture slot: `textureSlot`
    (`SLOTn` = `TexSlotn`), else the serialization presets' texture of the
    material slot whose `debugName`, with no `_`, is the `slot` enum less
    `Slot` (`MakeupSlot2` = `Makeup_2`, `TattooSlot1` = `Tattoo`). `targets`
    are the merged submaterials (of `subMaterialsToEdit`) whose exported
    texture slot that is. A choice swaps the image of `input`; `image` `null`
    is the slot's engine default (`slot_defaults`). `values` are the image
    record's integer fields as the shader parameters `<layer><Field>` that the
    presets export (`<layer>` the texture's `debugName` with no `_`). They are
    integers that the graph folds, so a choice cannot change them: a slot with
    no image in the file takes the values its images share (it draws nothing
    with any), and an image whose values are not the material's is not held
    (`exported` false, `reason`).
  A package from an older export has no `choices`.
- `root_entity.character.face_shape` (`character/face_shape.rs`,
  `character/face_regions.rs`, WOR-1672): the data of the live face shape
  (the add-on's "Shape" sliders). Package exports only (a GLB has none). The
  neutral face is linear in the DNA matrix (one weight for each (head, face
  part), the engine's weight rule: clamp 0..1, divide each part by its sum,
  keep the 4 largest heads, divide again); a control is
  `head × len(regions) + region`, head 0 the base head (no moves). The
  arrays are in one binary file beside `scene.json` (`data`, normally
  `face_shape.bin`, a `PackageManifest` file), little endian, each starting
  on a 4-byte boundary. `arrays` names each: `{"offset", "dtype", "shape"}`,
  `dtype` `<f4`, `<u4`, `<u2`, or `<u2/65535` (a `<u2` fraction: divide by
  65535). A table by control is `{"ptr", "index", "delta"}`: entries
  `ptr[c]..ptr[c+1]` of control `c`, each an index (a vertex, a joint) and an
  xyz delta. Positions are package metres (CryEngine, Z up), LOD 0.
  ```json
  {"version": 1, "data": "face_shape.bin", "arrays": {"mesh0_base": {"offset": 0, "dtype": "<f4", "shape": [5584, 3]}},
   "heads": ["protos_human_male_face_t1_pu", "male_archetype_v001_t1"],
   "regions": [{"name": "LeftBrow", "label": "BROWS", "visible": true, "symmetry": 1}],
   "selectable": [1, 2, 5], "file": [[[17, 34078], [25, 12000]]],
   "meshes": [{"entity": "me", "kind": "shaped", "vertices": 5584, "base": "mesh0_base", "normals": "mesh0_normals",
               "weld": "mesh0_weld", "moves": {"ptr": "mesh0_moves_ptr", "index": "mesh0_moves_index", "delta": "mesh0_moves_delta"}},
              {"entity": "m_hair_18", "kind": "fitted", "vertices": 63846, "base": "mesh3_base",
               "fit": {"ptr": "mesh3_fit_ptr", "index": "mesh3_fit_index", "weight": "mesh3_fit_weight"},
               "skin": {"ptr": "mesh3_skin_ptr", "index": "mesh3_skin_index", "weight": "mesh3_skin_weight"}}],
   "joints": {"names": ["Head", "FACIAL_jaw"], "moves": {"ptr": "joints_ptr", "index": "joints_index", "delta": "joints_delta"}},
   "region_weights": "head_region_weights", "not_live": []}
  ```
  - `heads`: the head file's head names (`.dna` slot 2), by head index.
    `regions`: the head file's face parts in order, with the customizer's
    `customizerDNARegions` entry of the same index: `name` (the
    `ECharacterCustomizerDNARegion` value), `label` (localized), `visible`
    (the game shows its row), `symmetry` (the index of its mirror part, or
    `null`). `selectable`: the heads of the customizer's blending pools for
    the character's sex. `file`: per face part, the character file's
    `[head, value]` pairs (value: a u16 fraction of 65535, zero values left out).
  - `meshes[0]` is the head (`entity` the package's root entity), then the
    other `shaped` meshes (eyes, teeth: their own `.dna` moves, same matrix),
    then the `fitted` ones (hair, brows, lashes, beard, scalp, eye details,
    head wear variants, the face choices of `character.choices`). `entity` is
    the package object's `starbreaker_entity_name`; its vertex order is the
    exported mesh's. `shaped`: `base` positions and authored `normals` (`null`
    if none) of the base head, `weld` (a group id per vertex: vertices on one
    position) and `moves` by control. Positions = `base + Σ coef · delta`;
    the normals are the authored ones turned by the shortest arc between the
    welded, area-weighted geometric normal of `base` and of the new
    positions (as the export does). `fitted`: `base` positions and, for each
    vertex, head vertex weights (`fit`: `ptr` per vertex, `index` head
    vertices, `weight` `<u2/65535`) and its skin weights to the moving
    joints (`skin`: `ptr` per vertex, `index` into `joints.names`, `weight`
    `<u2/65535`; `null` for a part with no skin, absent in an export before
    WOR-2671). Positions = `base + Σ weight · (head move of index) + Σ skin
    weight · (joint move of index)`: a fitted part is skinned against its own
    bind, so the joints' offsets carry it (the head is re-bound and does not
    take them). The fit weights are a modified Shepard interpolation over
    the 16 nearest head vertices (`character/wrap.rs`).
  - `joints`: the world offset of each moving bone's rest position from the
    base head's, by control (translations only: the face shape does not turn
    a bone). `region_weights`: the head's face part weight per vertex
    (`[vertices, regions]`): the anchor of a part is the weighted centre of
    the head vertices. `not_live`: package objects skinned to the face's
    joints that only follow a rig update (none today).
  A package from an older export has no `face_shape`.
- `root_entity.character.body` (`character/body_mapping.rs`, Blender packages
  only): the player actor's body mapping, for the add-on's body sliders
  (WOR-1673; the game has no body shape data, so the sliders are the
  add-on's own). Read from DataCore: the player actor's
  `Components[BodyHealthComponentParams].bodyHealthParamsRecord` →
  `bodyMapping` → `joints[]`. One mapping serves both sexes.
  ```json
  {"mapping_record": "<BodyMapping record id>",
   "joints": [{"name": "<bone>", "body_part": "<partHealthStat>", "region": "<hitReactionRegion>", "part": "<hitReactionPart>"}]}
  ```
  `name` is the rig's spelling of the joint; the export fails when a mapped
  joint is not a bone of the rig. The add-on's rule for the slider groups
  (`character/body_shape.py`) reads the body parts, the regions `Head`,
  `UpperBody`, `LowerBody` and the skeleton tree; it names no bone. A
  package from an older export has no `body` (the panel says so).
- `root_entity.landing` (`landing.rs`): written whenever the root record has
  `VehicleComponentParams`, so it is absent for non-vehicles. The values are
  copied from DataCore without conversion:
  - `rotation_offset_deg`: `[x, y, z]` from `landingRotationOffset`, a
    CryEngine Ang3 in degrees (x = pitch, y = roll, z = yaw). This is the
    ship's attitude when it stands on its gear. It is 0 for most ships;
    the GAMA Hyun's is `[73.2, 0, 0]`.
  - `offset`: `[x, y, z]` from `landingOffset`, in metres in the entity
    frame. It is the ground contact below the origin (Hyun z -18.37,
    Aurora Mk2 z -2.82). Not every ship authors it: the Clipper's is
    `[0, 0, 0]`.
  - `gears[]`: one entry per `landingSystem.gears[]`, in DataCore order.
    `bone` is the gear's hardpoint. `spring` is `null` when the gear has
    none, otherwise `{ bone, follow_bone_animation, length_target,
    length_min, length_max, offset, rotational_offset_deg }`.
    `spring.bone` is `springBone` (`null` when unset). `length_*` are in
    metres along the spring. `rotational_offset_deg` is a Vec3 in degrees
    and usually cancels `rotation_offset_deg` (Hyun -73.2), so the spring
    points straight down when the ship has its landing rotation.
    `gears` is `[]` when the vehicle has no landing system.
  - `state_sequences[]` (`landing_states.rs`): the interaction states that
    follow the landing gear, and the sequencer clips they play. In DataCore
    a `LandingGearStateModifier` maps the gear phases onto the states of one
    `SInteractionStateType`; an `AggregateStateModifier` of a state type
    sends that machine to `state` when every state of `aggregateStates`
    holds. One entry per `AggregateStateParams` whose `aggregateStates`
    name at least one landing-gear state, in DataCore order (state type,
    modifier, entry); `[]` when there is none:
    - `state_type`, `state`: the state type that owns the modifier and the
      state it goes to.
    - `when[]`: the `aggregateStates`, in DataCore order, each
      `{ state_type, state }`; a landing-gear state adds `landing_gear`, one
      of `deploying`, `deployed`, `retracting`, `retracted`.
    - `sequence`: the name of `state`'s `EnterStatePlaySequence`
      (`SEntityComponentSequencerParams`), `null` when it plays none.
    - `animations[]`: the sequence's `SSequencerSkeletonAnimationTaskParams`
      tasks in task order: `{ task, clip, layer, normalized_start_time,
      looping, playback_speed, blend_in }` (`taskName`, `animationName`,
      `layerId`, `normalizedStartTime`, `looping`, `playbackSpeed`,
      `blendIn`). `clip` names a clip of the entity's own skeleton and joins
      `root_entity.animations[].name` when that clip was exported. `layer` is
      the skeleton animation layer; a higher layer wins the bones it shares
      with a lower one (the Mannequin scope layers of `fragments`). Other task
      kinds (interaction tasks) are not carried, so `animations` can be `[]`.
    Example, GAMA Hyun: with the gear `deployed` and `Cargobay_Closed` the
    bay goes to `Cargobay_LandingOverride_Opening`, which plays
    `SEQ_CargoDeploy`: `cargo_deploy` on layer 17 from
    `normalized_start_time` 0; with `Cargobay_Open` it goes to
    `Cargobay_LandingOverride_Open`, `SEQ_CargoDeploy_Snap`, the same clip
    from 1.0. Either way a landed Hyun holds the end of `cargo_deploy`, which
    wins the 8 bones it shares with `landing_deploy`. `retracting` sends the
    bay to `Cargobay_Closing` (`cargo_retract`). Other ships carry rules
    with no clips (Fury and Stingray wing locks, Polaris landing lights,
    L-21 Wolf fins). Not carried: `elseState` (null in every vehicle record of the 4.x build checked), the
    states' `ExitStatePlaySequence`, and the task entries' `postDelay` /
    `dependentTasks`. Only the root entity's own states are read.
  `null` stands for an absent struct or field.
- `export_options`: `kind`, `format`, `material_mode`, `lod_level`,
  `texture_mip`, `include_attachments`, `include_interior`, `include_lights`
- `children[]`: one scene instance per attached child entity (below)
- `interiors[]`: interior containers (below)
- `inventory_containers[]`: the root entity's loadout items that are inventory
  containers, geometry-less items included (see
  [Inventory containers](#inventory-containers)); always present, empty for
  socpak and character packages
- `assembly_kind` and `weapon_assembly`, only for FPS weapon packages
  (`assembly_kind = "fps_weapon"`)
- `controls.engine_glow`, only when at least one engine-glow target exists
  (below)

### Child scene instances

Each `children[]` entry (`scene_instance_json`) carries:

- `entity_name`, `geometry_path`, `material_path`, `mesh_asset`,
  `material_sidecar`, `palette_id`
- `item_type`: authored `SAttachableComponentParams.AttachDef.Type`, or null when absent. Consumers of older manifests must also accept an absent field; do not infer categories from entity names.
- the attachment relationship: `parent_node_name`, `parent_entity_name`,
  `offset_position`, `offset_rotation`, `no_rotation`, `detach_direction`
  (the port's detach direction in port-local source axes), and `port_flags`.
  A child below a chain of loadout ancestors that create no scene nodes (no
  geometry, no NMC) hangs on the nearest node-creating ancestor, at the
  attachment the outermost of the chain resolved to there (`no_rotation`
  accumulating along the chain)
- `scope_context`: the Mannequin scope context in which the root's controller
  animates this child as a character of its own (a landing gear leg:
  `VehicleLandingGear.scopeContext`), else null; the clips' fragment options
  name it in `contexts`
- `port_path`: the item-port names (`LoadoutNode.item_port_name`, as authored)
  from the root entity down to this item, e.g. `["hardpoint_cargoplate_bot_left"]`
  or, nested, `["hardpoint_x", "port_y"]`. It identifies an item among siblings
  that share an `entity_name` (several identical plates). `null` for children
  that are not loadout items (landing gear, vehicle XML parts, animated socpak
  entities); consumers of older manifests must accept an absent field
- the exporter-resolved transform: `source_transform_basis`,
  `local_transform_sc`, `resolved_no_rotation` (see
  [Transform Fields](#transform-fields))
- `door` (cache format 39): `null`, or the item class's `SCItemDoorParams`
  with the same shape as a placement's `door` (see
  [Interaction wiring](#interaction-wiring-entities-and-lifts-wp-p5-cache-format-31)).
  A loadout child has no instance overrides: the values are the class's. The
  C2's rear ramp (`Door_RN_RoomConnector_Breachable_OpenReverse_crus_Starlifter_Rear_Ramp`)
  is `{"is_opened": false, "is_locked": false, "animation_params":
  "SCItemDoorSingleProceduralParams", "transition_tag": "Open", "open_tag": null,
  "close_tag": null, …}`; its front doors are `SCItemDoorSimpleOpenCloseParams`
  with `open_tag` `"Open"` / `close_tag` `"Close"`. `null` for vehicle XML parts
  (they carry their vehicle's record, not their own).
- `item_port_links[]` (cache format 39): the item class's
  `SInteractionLinkParams.vehicleItemPortInteractionLinks` in authored order,
  `{source_slot, target_port, target_slot}`: when the item's shared interaction
  `source_slot` (the `sourceInteraction`'s `Name`) fires, the vehicle delivers
  `target_slot` (`targetInteraction`) to the item on its port `target_port`
  (`itemPort`, a vehicle port: match it against the siblings' `port_path`). An
  entry missing a part is skipped (logged). Empty when none. The C2's
  `Door_Ship_Exterior_CRUS_Starlifter_Door_Bottom` forwards its `Open` / `Close`
  to `hardpoint_front_door_right`, `hardpoint_front_door_left` and
  `hardpoint_front_ramp`.
  Cache format 58: a class with `SCItemDoorParams` adds the links that its
  `SEntityTraversingTreeParams` builds at run time from the vehicle
  (`ZoneHostVehicle`, `RootEntity`) to one of its item ports, unless the same
  link is authored already. `source_slot` can then be the interaction that opens
  the door itself (`OpenTrigger`, `CloseTrigger`).
- `ui_bindings[]` (see [UI Bindings](#ui-bindings))
- `placement` (cache format 45; socpak exports only): present on a child that is
  an animated interior placement promoted to a child so its clips are extracted
  (a `.cga` with a sibling `.chrparams`: hangar doors, elevator gates, shaft
  doors; `pipeline/interior_animation.rs`). It keeps the placement's identity in
  its container: the keys of an `interiors[].placements[]` entry that carry
  identity (`entity_id`, `entity_class_guid`, `links`, `entity_name` (the `.soc`
  name), `interaction_links`, `parent_attachment`, `door`, `ladder`,
  `interaction_points`, `item_port_links`, `sendable_interactions`,
  `usable_interactions`, `usable` (only when there is one),
  `loadout_owner_entity_id`, `item_port_name`), its
  `transform` in the container, and `interior` (the `interiors` index its ids
  belong to). It has no geometry or UI keys: the child carries them (the child's
  own `door`, `item_port_links` and `ui_bindings` are the placement's). The
  placement itself is not in `interiors[].placements[]`. Its clips (owner
  `entity_name`, the `.cga` stem) carry the `fragments` of its class's
  `SAnimationControllerParams` Mannequin database (`SCItemDoor` `Open` / `Close`
  for a door), as a root entity's clips do: the controller its placements'
  classes agree on (classes without one ignored; a class-less placement takes its
  geometry's; classes with different controllers give its shared clips none,
  logged).

Loadout children include the items of an entity class whose default loadout is
an XML file (`SItemPortLoadoutXMLParams.loadoutPath`, e.g.
`Scripts/Loadouts/Objects/Doors/DoorExteriorLoadoutCRUSStarlifterDoorBottom.xml`):
the exporter reads the file from the P4k (`<Loadout><Items><Item portName
itemName>`, nested `<Items>` as the item's own loadout) and attaches its items
at the class's item ports exactly as a manual loadout
(`pipeline/xml_loadouts.rs`). A loadout entry naming its class by
`entityClassName` with no nested `loadout` takes the class's own default
loadout (as an `entityClassReference` entry always did). An entry that nests a
loadout overrides its item's class default port by port, for both kinds of
entry: the nested entries fill their ports (an authored empty port stays
empty) and the class default fills only the ports they leave free, so no port
gets two occupants (the Aquila GS's upper turret base listed `Screen_Radar`
and `hardpoint_addon_mesh` twice before). A nested loadout given by an XML file
is read instead of the class default. An entity exported alone whose own
default loadout is an XML file gets its items as root children. The C2's front bottom hatch thus carries
`ControlPanel_Screen_DoorControl_Starlifter_Interior_Button` on `IP_Interior`
and `ControlPanel_Screen_DoorControl_Starlifter_Exterior_Button` on
`IP_Exterior`, as children with `parent_entity_name` the hatch, like the rear
ramp's two panels. Interior (`.soc`) entities' class loadouts given by an XML
file are not expanded yet.

`port_flags` is the raw source `SItemPortDef.Flags` string for the item port that attached a child. Importers can use this to preserve source visibility semantics; for example, Blender hides attachments by default when the source port includes `invisible` while keeping the objects present for inspection.

### The vehicle file

Several ships share one vehicle XML (`VehicleComponentParams.vehicleDefinition`), and each
picks its own version of it among the file's `<Modifications>`
(`VehicleComponentParams.modification`). Everything this export takes from the file (ports,
their flags and tags, lights, seat controls, wheels and treads) is of that version, read as
the game does: the modification's `parent`, then its `patchFile`, whose elements stand in
whole for the elements of the same `id`, then the attribute lines of its `<Elems>`. A part
with `skipPart` set does not exist, nor do the parts below it. The default loadout can still
name a port of such a part: the child is listed without geometry (`mesh_asset` `null`) and
without children, as on a port with the flag `invisible`.

### scene.blend armatures

`scene.blend` gives each entity (the root and each child scene instance) that
has a skeleton its own armature object: the `.cga` NMC rig (one bone per node)
or the `.chr` / `.skin` skeleton of its mesh asset. Bone rests are the bind
frames in entity space, so the armature is a child of the entity's anchor
(`<object>_anchor`) with an identity local transform. The root entity's
armature is `<root entity>_armature` and carries the root's clips; a child's is
`<entity_name>_armature` (numbered when an entity repeats). An entity gets an
armature only when something below binds or links to it:

- A skinned mesh object gets an Armature modifier (`StarBreaker Armature`,
  first in the stack) to the armature, of the root entity or of its own entity,
  that holds the most of its joint names; the root wins a tie. A character's
  clothing binds to the body; a ship's skinned thruster or landing gear binds
  to its own skeleton.
- Every other NMC node object (mesh object or node empty) whose node has a
  bone of the same name (any case) in its own entity's armature has one Copy
  Transforms constraint: target the armature, subtarget the bone, owner and
  target space `LOCAL`, mix `AFTER_FULL`. The bone's pose is a delta in the
  node's own frame; with every bone at rest the constraint is the identity,
  so object animation (the add-on's clip playback on node objects) is
  unchanged, and posing a bone moves the part and its children (WOR-1612).
  Links never cross entities. A node named like its mesh asset (the asset's
  wrapper empty, the asset's outermost object, keeps that name) is written as
  `<name>_mesh` below the wrapper (directly, or under `<name>_scene_axes` in an
  interior rig); that object links to the bone `<name>` and the wrapper does
  not. Any other object named `<X>_mesh` is an ordinary node and links by its
  own name (WOR-1625).

### Interior containers

Each `interiors[]` entry (`interior_container_json`) carries `name`, optional
child-attachment parents (`parent_entity_name`, `parent_node_name`),
`palette_id`, `container_transform`, `placements[]`, `lights[]` (see
[Light Records](#light-records)), `environment_probes[]` (see
[Environment probes](#environment-probes-wor-1823)) and `fog_volumes[]` (see
[Fog volumes](#fog-volumes-wor-1965)). Each placement carries `cgf_path`,
`material_path`, `mesh_asset`, `material_sidecar`, `entity_class_guid`,
`transform`, `palette_id` (a per-placement palette that overrides the
container's: the socpak object's own per-object tint palette, or a
loadout-attached child's palette), and `ui_bindings[]`.

Placements also carry the container entity they are
(`pipeline/interior_entities.rs`, `socpak/entity_links.rs`):

- `entity_class_guid` — the entity class record the placement was spawned
  from: the `.soc` `EntityClassGUID` (also when the entity authors inline
  geometry, which overrides only the class geometry), or the record of a
  loadout-attached item; `null` for `IncludedObjects` geometry.
- `entity_id` — the `.soc` `EntityCryGUID`; `null` for `IncludedObjects`
  geometry and loadout-attached items. Ids are unique within one `interiors[]`
  entry only: a container instanced several times repeats its ids, so joins
  stay inside one entry.
- `links[]` — the ids the entity's `EntityLinks` target, in authored order
  (e.g. a door control panel links the door it operates). Targets that are not
  exported (cameras) remain in the list; light groups and light-control
  chipsets are `entities[]` records (cache format 39).
- `loadout_owner_entity_id`, `item_port_name` — for a loadout-attached item:
  the `entity_id` of the container entity whose loadout (directly or through
  nested items) attached it, and the port it occupies on its parent. An
  entity's inline `EntityComponentDefaultLoadout` replaces its class loadout
  (e.g. a door's control panels at `control_panel_a` / `control_panel_b`).
- `brush_key` — for `IncludedObjects` geometry: `<soc entry>#<index>`, the
  brush's index in its `.soc`'s object list. That index is the id a light's
  `GeomLink BrushID` names (see `geom_link_brush_key` in
  [Light Records](#light-records)). `null` for entities and loadout-attached
  items. Unique within one `interiors[]` entry only (WOR-1372).
  The index counts type-1 (brush) records only. This is verified only on an
  all-type-1 list (the Clipper's `base_int_body_main.soc`). Whether the
  engine's `BrushID` also counts type-7 / type-16 records placed between
  brushes is not yet known.

Animated placements (an `.cga` whose class has `SAnimationControllerParams`)
take their clips and Mannequin fragments from that class (see
[Animation Records](#animation-records)).

The `mesh_asset` of an interior `.cga` placement keeps the asset's NMC node
hierarchy, in GLB and in native `.blend`: each node with geometry is its own
object, named as the node (e.g. a door's `Door_Bulkhead`), because a clip's
bones are those node names (CRC32). In `scene.blend` each node object of the
placement gets its own anchor, as a loadout child does. An interior `.cgf`
stays one flat mesh object. In a native `.blend` asset an interior `.cga`
turns to scene axes at an empty `<asset>_scene_axes`, a child of the
asset's wrapper object and the parent of every source node; the wrapper stays
identity, so an importer that resets an interior template's root (the add-on's
`import_package`) keeps the turn, and the source node transforms (what clips
animate) stay in the source frame. A source root node named as the asset is
then written as `<asset>_mesh`. An interior `.cgf` turns its vertices
(WOR-1540, WOR-1569).

`proximity_sensors[]` lists the container's walk-up triggers: entities whose
class has `SCItemProximitySensorParams` (recognised by that component, not by
class name). Each carries `entity_id`, `entity_class`, `entity_class_guid`,
`transform` (4×4 column-major, container-local: the frame of `placements[]`),
`volume`, `exit_delay` (seconds, the class's `exitDelay`) and `links[]` (the
ids the sensor drives, e.g. a door). `volume` is `{"kind": "box", "extent",
"offset"}` from `SCItemProximitySensorBoxParams`, as authored, in the sensor
frame. The `.soc` `Radius` of these entities equals `|extent|`, consistent
with a box spanning `offset ± extent`; the half-size reading is inferred from
that, not documented by the data. Other shape types are not exported (logged).

`inventory_containers[]` lists the container's `.soc` entities whose class has
`SCItemInventoryContainerComponentParams` (recognised by that component, with
or without geometry; e.g. a hangar freight-elevator cargo grid, an item bank):
`entity_id`, `entity_class` (short record name), `entity_class_guid`,
`transform` (4×4 column-major, container-local: the frame of `placements[]`;
compose with the entry's `container_transform`), `links[]` (the entity's own
`EntityLinks` targets) and `container` (see
[Inventory containers](#inventory-containers)). Ids are unique within one
`interiors[]` entry only (a module instanced twice repeats them).

A door's interactions therefore join as: its placement `entity_id` ←
a panel placement's `links[]`, ← a panel placement's
`loadout_owner_entity_id`, ← a sensor's `links[]`.

#### Interaction wiring, entities and lifts (WP-P5, cache format 31)

Placements also carry how the entity is operated
(`socpak/entity_interactions.rs`, `pipeline/interior_interactions.rs`):

- `entity_name` — the `.soc` entity's `Name` (labels and logs only).
- `interaction_links[]` — `InteractionLinkController/Link` in authored order:
  `{source_slot, target_entity_id, target_slot}`. When the entity's
  interaction `source_slot` fires (a button's `Descend`, a carriage's
  `Arrived at 1`), `target_slot` is delivered to `target_entity_id` (same
  `interiors[]` entry). Links with a null target are dropped.
- `parent_attachment` — `null`, or `{parent_entity_id, attachment_type,
  attachment_target, offset_position, offset_rotation (w, x, y, z),
  offset_scale}` from `ParentEntityCryGUID` / `AttachmentType` /
  `AttachmentTarget` / `ParentOffset*`: the entity rides that entity, on the
  node `attachment_target`. The placement's own `transform` stays as authored
  (container frame at authoring time).
- `door` — `null`, or `{animation_speed, use_auto_close_delay,
  auto_close_delay, is_opened, is_locked, animation_params, transition_tag,
  open_tag, close_tag}` for a class with `SCItemDoorParams`
  (`DoorAnimationSpeed`, `UseAutoCloseDelay`, `AutoCloseDelay`; cache format
  39: `IsOpened` / `IsLocked`, the authored rest state; `animation_params`, the
  type of the polymorphic `AnimationParams` struct, e.g.
  `SCItemDoorSimpleOpenCloseParams` (separate `OpenTag` / `CloseTag`
  fragments) or `SCItemDoorSingleProceduralParams` (one `TransitionTag`
  fragment); its `TransitionTag` / `OpenTag` / `CloseTag`), with the
  instance's `PropertiesDataCore` overrides applied (an instance
  `AnimationParams` of another `__type` replaces the class's struct and its
  tags). A value the data does not supply (or an empty tag) is `null`, never a
  default.
- `item_port_links[]` (cache format 39) contains vehicle item-port interaction
  links as on [children](#child-scene-instances). From cache format 61 this
  includes placed traversal links. The instance can replace a port name by
  node index in the class tree. An empty replacement clears the port. An
  instance that supplies the whole tree replaces the class tree. A placed
  traversal's local slot uses the instance's `SharedInteractions`, with class
  names filling unmodified entries of a sparse array. A tree can also link
  sendable and linkable interactions with the same tag. Instances can
  supply `SInteractionLinkParams.vehicleItemPortInteractionLinks[i].itemPort`
  by array index. The class entry still supplies the source and target slots.
  Ports are resolved in the vehicle's loadout hierarchy. Empty ports and
  ambiguous or absent items are reported with the placement name and the link
  is omitted.
- `usable_interactions[]` (cache format 43) — the class's shared interactions
  that start a use of its usable: each `SActorUsableParams.useSlots[]`
  `useChannelInstances[].interaction`, by `Name`, distinct, in authored order
  (empty without a usable). A bed lists `Sit`, `LieDown`, `Sleep`, `SitUp`; the
  other interactions at its points (`Exit`, `SaveGameLogOut`) act on a use in
  progress, so a player standing at the bed is offered only these.
- `usable` (cache format 56) — where the class's usable holds a player, and the
  player's fragments there ([Usables](#usables)). The key is absent when there is
  none.
- `sendable_interactions[]` (cache format 39) — the class's
  `SEntityInteractableParams` shared interactions with `Sendable`, in authored
  order: `{name, linking_tag}` (`linking_tag`: the `LinkingTag`'s full tag name,
  e.g. `/Interaction/LightGroup/SetEmergency`, or `null`). A linked entity
  receives the interaction whose own `linking_tag` is the same. The C2 light
  panels (`ControlPanel_Screen_LightControl`) send `LightsOn` →
  `/Interaction/LightGroup/SetDefault`, `LightsOff` → `…/SetOff`, `LightsLow` →
  `…/SetAuxiliary`, `LightsAlarm` → `…/SetEmergency`.
- `interaction_points[]` — the class's `SEntityInteractableParams`
  interaction points that offer at least one interaction: `{index,
  helper_name, radius, helper_transform, interactions[]}` (`index`: the
  point's position in the class's `InteractionPoints`). An instance that
  authors a point's `Interactions` as an empty array (`__arraySize="0"`, the
  C2 belly hatch's point 0) removes that point; an instance that replaces a
  point's interactions with entries is logged and the class's are exported; each interaction is `{name,
  display_name_key, display_name, primary}`, in authored order (`name`: the
  shared interaction, the slot an `interaction_links[]` entry names;
  `display_name`: `display_name_key` resolved through English `global.ini`).
  `helper_transform` is `null` on placements (the helper is a node of the
  placement's mesh).

`entities[]` lists the container's geometry-less interactive entities, which
have no placement: lift path nodes (`SCItemElevatorPathNodeParams`, `kind:
"path_node"`), transit gateways and limbo nodes (`TransitGatewayParams` /
`TransitLimboNodeParams`, `"transit_gateway"` / `"transit_limbo"`), and
entities whose geometry is helpers only but that offer interactions and send
interaction links or, from cache format 61, vehicle item-port links
(`"interaction"`, e.g. a call button outside the hull). A door is never listed
for its port links alone. Recognised by component, never by class name. Each carries `entity_id`,
`entity_name`, `entity_class_guid`, `entity_class`, `kind`, `transform`
(container-local), `links[]`, `interaction_links[]`, `parent_attachment`,
`interaction_points[]` (with `helper_transform`: the helper's frame in the
entity's geometry, 4×4 column-major metres, from its NMC; `null` when the
geometry lacks it) and `traversal_links[]`: the interaction links the game
builds at run time from the entity's `SEntityTraversingTreeParams`,
`{via[], item_port_name, linked_interaction_name, local_interaction_path,
local_interaction}` (`via`: the traversal node types without the
`SEntityTraversingNodeType` prefix; `local_interaction`: the class's shared
interaction the path indexes, e.g. `GatewayOpen`). Resolved outbound
links are in `item_port_links[]`, using the item-port path with segments
separated by `/`. The raw tree links also preserve unsupported traversal
paths.

Cache format 39 adds two kinds, also by component:

- `"light_group"`: an entity whose class has `SLightGroupComponentParams` (the
  group whose baked lights are `lights[]` entries with
  `attachment.group_entity_id` = its `entity_id`). It carries `light_group:
  {interactions: [{name, linking_tag, light_state}]}`: the class's `Linkable`
  shared interactions in authored order, `linking_tag` the full tag name (or
  `null`), and `light_state` the `SLightGroupComponentParams.lightStateOverrides`
  `lightState` of the state the interaction leads to when fired with the group at
  rest: in each state type the interaction drives, its transition from the
  type's default state (`DefaultState`, else the first state; the default itself
  when no transition leaves it — transitions from other, mutually exclusive
  states do not apply), then every
  `AggregateStateModifier` whose `aggregateStates` are all reached, to a
  fixpoint (`null` when no overridden state is reached; several distinct ones
  are logged, the first is exported). A linked panel's sendable interaction
  with the same `linking_tag` sets that light state. `LG_Hold`
  (`4a043d0e-eb7f-5b77-06a6-8be5e93ea681`): `Default Override` /
  `/Interaction/LightGroup/SetDefault` → `Default`, `Auxiliary Override` /
  `…/SetAuxiliary` → `Auxiliary`, `Emergency Override` / `…/SetEmergency` →
  `Emergency`, `Off Override` / `…/SetOff` → `Off`, `Override Disabled` (no tag)
  → `DisableOverride`, `Cinematic Override` → `Cinematic`.
- `"logic"`: a geometry-less entity whose class has an interaction state
  machine (`SInteractionStateMachineParams`) and that links another entity or
  is linked by one: a light-control or DEFCON chipset relaying a panel's
  interaction to a light group (the C2 top deck's panel and light group both
  link `ChipSet_LightControl-014`). Light-control chipsets were skipped by a
  class-name rule before; they are now kept like any geometry-less entity.
  From cache format 61, vehicle item-port links also qualify an entity without
  a door or interaction points. Proximity sensors (`SCItemProximitySensorParams`) stay in
  `proximity_sensors[]` only.

Entities of these kinds (and any other entity with sendable interactions)
also carry `sendable_interactions[]` as on placements; both fields are omitted
when empty / absent.

Cache format 58 adds `"door"`: an entity whose class has `SCItemDoorParams`,
which has no mesh (collision proxies only) and which an `interaction_links[]`
entry of the container reaches. A lift shaft has such a door where it leaves the
hull: the call button and the floor buttons send `Open` to it, the carriage
`Close` when it arrives inside, and its `item_port_links[]` pass both on to the
door of the hull (the Corsair's
`Door_Ship_Exterior_DRAK_Corsair_Elevator_Shaft_Int` → port
`hardpoint_elevator_door_ext_lower`). Any entity whose class is a door, of
whatever kind, carries `door` as on placements. An entity of any kind
with outbound vehicle item-port links carries `item_port_links[]`.

`lifts[]` lists one entry per entity whose class has `SCItemElevatorParams` (a
lift carriage):

- `entity_id`, `entity_name`, `entity_class_guid`, `entity_class`;
- `params`: `max_speed` (m/s), `easing_distance` (m), `slow_down_at_bends`,
  `open_wait_time`, `queue_wait_time`, `idling_period` (s), and the names of
  `open_inner_door_interaction`, `open_inner_door_finished_interaction`,
  `close_all_doors_interaction`, `close_inner_door_finished_interaction`. The
  speed profile between them is engine code, not data;
- `grid_geometry`: the carriage's own physics grid geometry path, or `null`;
- `rest_node_id`: the first path node the carriage's `EntityLinks` target;
- `stops[]` in chain order: `{index, node_entity_id, node_entity_name, kind
  (stop | waypoint | teleport, the node's Type), position (container-local
  metres), landing_door_ids[] (the node's EntityLinks targets whose class has
  SCItemDoorParams), teleport_time_scale, gateway_timing_in_transit,
  gateway_interaction, accessibility ({kind, accessible_timing_in_transit} or
  null)}`. `index` is the carriage's slot number (`From Elevator call
  <index>`, `Arrived at <index>`). Path nodes link the next node by
  `EntityLinks`; the chain starts at the node of the rest node's linked
  component that no node links to. A branched, cyclic or disconnected graph
  is logged and that lift is not exported;
- `riders[]`: the entity ids whose `parent_attachment` chain reaches the
  carriage (sorted);
- `panel_style` (cache format 35; omitted when the export has no door pad, or
  neither a palette nor a label style resolves): what a consumer drawing its
  own floor-select list takes from data, in the look of the vehicle's door
  pads. The game draws no UI on such a panel (the C2's inner floor panel has a
  screen face and no canvas); the layout is the consumer's. Each part stands
  alone.
  - `source`: `{entity_id, canvas, style_record}`: the door pad the style was
    read from (the `ui_bindings[]` entries whose `state_types` include
    `DoorOpenState`, the lift's own container first, compiled in order until
    one's canvas has a large-button label), its canvas, and the
    `BuildingBlocks_Style` record that canvas rendered with (its IR's
    `selected_style_source` `manufacturer:<id>`; another source gives no
    palette);
  - `palette[]`: `{role, srgba}`, that style's `colorStyles` by
    `BB_ColorStyle` role (unauthored slots left out; empty without one);
  - `label`: the pad canvas's large-button label (its compiled IR): `{font_style,
    font_symbol, font_size, letter_spacing, upper_case, colour_token}` (size and
    spacing in the canvas's target pixels; `upper_case`: the label renders in
    capitals), or `null`;
  - `labels[]`: `{stop, text, image, width, height, em_px}`: one per (stop,
    name) a placed panel offers, `text` the display name of the panel
    interaction whose link asks the carriage for that stop (`From Elevator
    call <stop>`; two panels may name one stop differently), cased as the pad's
    label; `image` a white glyph mask (alpha = coverage) of the text in the
    label's font at `em_px` (the pad's letter spacing scaled to that em),
    centred with a quarter-em margin. A name the font has no glyph for gets no
    entry (logged); empty without a label style or the shared font library.

`loading_platforms[]` (cache format 75) lists one entry per entity whose class
has `SCLoadingPlatformManagerParams` (the manager of a hangar's ship elevator or
freight pad), in the container the manager stands in, the instance's values over
the class's:

- `entity_id`, `entity_name`, `entity_class_guid`, `entity_class`: the manager's;
- `platform`, `loading_gate` (closes the shaft above the lowered platform),
  `front_gate` (closes the way onto it): `{interior, entity_id}` or `null`.
  `interior` is the index in `interiors[]` of the container that has the door:
  a reference goes down through placed child containers, and a container may be
  placed more than once. A gate the manager does not have (`hasLoadingGate`,
  `hasFrontGate`) is `null`;
- `light_group`: the same, a `light_group` entity; `null` when none is authored;
- `light_states`: `{idle_closed, in_transit, idle_open, obstructed}`, the light
  state (`light_group.interactions[].light_state`) the group gets while the
  platform is lowered, moving, raised or blocked;
- `unresolved[]`: `{reference, value, reason}`: references that name no exported
  entity of the kind they need. They are logged and `null` above, never guessed.

A root container `ItemPort` that a `.soc` entity names in its
`TileAttachmentParams@ItemPortName` is that entity: once the entity is
placed, the port is not placed a second time (cache format 31; earlier
packages place the C2 lift carriage twice, the second one static at the
port's `interactionOffset`). A port whose occupant was not placed keeps its
own placement.

A light whose `.soc` entity is attached to another entity carries
`parent_entity_id` (its `ParentEntityCryGUID`; omitted for a free light): a
consumer moves it with that entity, e.g. a lift carriage.

`room_volumes[]` lists the extents of the rooms the container registers in
`<name>/metadata/entitycomponentroom.xml`, one entry per `AreaComponent`
segment that links a registered room GUID: `room` (GUID), `room_name` and
`source` (labels only), `transform` (4×4 column-major, segment space →
container-local space, the frame of `lights[]`), and `kind`: `box` (`box_min`,
`box_max`), `prism` (`points` in the segment XY plane, extruded along +Z by
`height` from the lowest point) or `trimesh` (`vertices`, three per
triangle). A light flagged `affects_this_area_only` is confined by the engine
to the area it sits in; the volumes let a consumer make that decision. The
array is empty when the container registers no rooms. A point on a shared
edge or vertex of a `trimesh` must be counted once: `RoomVolume::contains`
(`socpak/room_containment.rs`) casts +Z and breaks edge ties symbolically.

#### Environment probes (WOR-1823)

`environment_probes[]` lists the container's baked environment probes: the
`EnvironmentProbe` nodes in a light group's `BakedInLights`, each with an
`EntityComponentEnvironmentLight` (`socpak/environment_probe.rs`,
`decomposed_env_probes.rs`). The array is empty when the container has none,
and when the export skips lights. Additive: older consumers ignore it.

With GI off, the engine's only indoor fill is the probe:
`ambientAcc += DiffuseCube(projectorMatrix · n) · light.color · probeWeight`
(`TiledLight_SampleDiffuseProbe_Default`, `MergedTiledShadingUtility`), where
`light.color` is the active state's intensity (× colour). The specular term samples
the specular cube at mip `MAXMIP · (1 − gloss)` along the box-parallax-corrected
reflection vector, × intensity × `specular_multiplier`
(`TiledLight_SampleSpecularProbe_Default`). Evidence and the measured fill on the
Clipper: `docs/engine-light-ambient-exposure-rule.md`, section 1 "The deep-space
interior, closed doors".

Each entry:

- `name`, `entity_id` (the node's `EntityCryGUID`), `group` (the light group's
  entity `Name`).
- `position`, `rotation` (`[w, x, y, z]`), `transform_basis`
  (`"cryengine_z_up"`): container-local, the frame of `lights[]`, composed
  from the group transform and the node's `RelativeXForm` exactly as a baked-in
  lamp.
- `active` (component `active`), `runtime` (`runtimeParams.enable`: the engine
  captures this probe at run time and the exported cubes, if any, are not what it
  shows), `affects_this_area_only`, `sort_priority`.
- `box_size_m` — `sizeParams` `sizeX/Y/Z` in metres, as authored, in the
  probe frame; `global` (`sizeParams.global`). CryEngine's box probe reads these
  as full edge lengths centred on the probe (Lumberyard `EnvironmentProbe`:
  extents = size / 2); not confirmed from Star Engine code.
- `attenuation_falloff_max` (`miscParams.attenuationFalloffMax`, the fade band
  at the box edge; the engine's exact falloff curve is not yet read).
- `specular_multiplier` (`miscParams.specularMultiplier`).
- `box_projection` (`projectionParams.boxProject`), `box_projection_size_m`
  (`boxSizeX/Y/Z`, metres): the parallax box of the specular lookup.
- `active_state` (`"defaultState"` when authored, else empty), `intensity`,
  `color` (the active state's), and `states`: every authored state
  (`defaultState`, `auxiliaryState`, `emergencyState`, `cinematicState`; missing
  ones absent) with `intensity`, `color` (linear RGB) and `cubemap_override`
  (`cubemapTextureOverride`, `null` when empty; the override cube is not
  exported).
- `cubemap_source` — `miscParams.cubemapTexture` as authored; `null` when empty
  (a run-time probe, e.g. the hangar's; it has no baked cube to export).
- `specular_cube` — export-root-relative `.exr` of `cubemap_source`
  (`*_cm.dds`); `diffuse_cube` — the `.exr` of the diffuse irradiance cube baked
  beside it (`<x>_cm.dds` → `<x>_cm_diff.dds`). Each is `null` when there is no
  source or it could not be read or decoded (logged). The cubes ship inside the
  container's socpak (which mounts at its own directory: `…/<name>.socpak`
  serves `…/<name>/…`); a cube the socpak does not hold is read from the P4k.
- `cube_layout` — `"dds_faces_stacked_y"`: the `.exr` is half-float RGB, mip 0
  only, width = face size, height = 6 × face size, faces top to bottom in DDS
  order `+X, −X, +Y, −Y, +Z, −Z`, each face in its stored row order (the D3D
  cube face orientation). Decoded byte-exact against OpenImageIO on the
  Clipper's habitation cubes. The specular cube's lower mips are not exported; a
  consumer that wants `MAXMIP · (1 − gloss)` filters mip 0.

The engine samples the cube with `projectorMatrix · n`; `projectorMatrix` is a
CPU constant, not in the shader cache. The cube's +X/+Y/+Z faces look down the
probe's own +X/+Y/+Z axes (`probe_axes`), confirmed by structure on the
Clipper (WOR-1903): six 90° Cycles views from each probe centre, compared per
pixel with the cube read through each of the 48 signed axis maps, match
`probe_axes` best (habitation corr 0.44, medbay 0.48; next best 0.25 / 0.26).
The D3D Y-up reading (cube +Y = probe +Z, `y_up`) scores 0.06 / −0.09: the
Blender add-on read it that way from WOR-1825 until WOR-1907, which put the
wrong part of the room on each surface. Brightness tests (WOR-1818, WOR-1825)
could not tell the two apart, because a rotation keeps the cube's total energy.
The add-on's reading is `runtime/env_probe_utils.py` `CUBE_FROM_PROBE`, chosen
by `ENV_PROBE_CUBE_CONVENTION`. The exporter writes the cube as stored.

#### Fog volumes (WOR-1965)

`fog_volumes[]` lists the container's authored fog volumes: the top-level `.soc`
entities with a `FogVolume` render-proxy child (`socpak/fog_volume.rs`). The
engine adds their in-scatter and transmittance to the scene through its froxel
volumetric fog (`VolFog_Texture`, applied by `GlassPBR` and the
`CombineVolumetrics` pass). The array is empty when the container has none, and
when the export skips lights (fog is only visible when lit). Additive: older
consumers ignore it.

Each entry:

- `name`, `entity_id` (`EntityCryGUID`), `entity_class_guid`
  (`EntityClassGUID`, the record that gives the defaults).
- `position`, `rotation` (`[w, x, y, z]`), `scale` (entity `Scale`, as
  authored), `transform_basis` (`"cryengine_z_up"`): container-local, the frame
  of `lights[]`.
- `defaults_record` — the name of the class record whose
  `FogVolumeComponentParams` gave the defaults (e.g.
  `EntityClassDefinition.FogVolume`); `null` when it was not found (logged), and
  then `params` holds only the authored fields.
- `params` — every `FogVolumeComponentParams` field, resolved: DataCore field
  names and nesting, without `_Type_` tags. Today that is `active`,
  `volumeType`, `size` (`{x, y, z}`), `color` (`{r, g, b}`), `hdrDynamic`,
  `useGlobalFogColor`, `globalDensity`, `densityOffset`, `fallOffDirLong`,
  `fallOffDirLati`, `fallOffShift`, `fallOffScale`, `softEdges`, `rampStart`,
  `rampEnd`, `rampInfluence`, `densityNoiseScale`, `densityNoiseOffset`,
  `densityNoiseTimeFrequency`, `densityNoiseSize` (`{x, y, z}`),
  `densityNoiseWindInfluence`, `affectsThisAreaOnly`, `maxDistance`. The list
  follows the record: a field added in DataCore appears without an exporter
  change.

Resolution: the `.soc` `PropertiesDataCore` component is a delta
(`__fullyInstanced="0"`). It holds only the attributes that differ from the
class record, also inside nested values: the Clipper's coloured volume writes
`<color g="0.402" b="0.250"/>`, so `r` is the record's (1.0), not 0. An entity
with no `PropertiesDataCore` (the Clipper's `FogVolume-008` / `-009`) is the
record component unchanged. Each authored value takes the JSON type of the
record value it replaces (bool, integer or float).

`size` is read as full edge lengths centred on the entity (the volume spans
`±size/2` in the entity frame). Evidence: the `.soc` `Radius` of each volume
equals `|size / 2|` (Clipper `FogVolume-001`, size 4 × 5 × 3: radius 3.5355;
`-008` at the record size 1 × 1 × 1: radius 0.866). In CryEngine `volumeType` 0
is an ellipsoid and 1 a box. That is from CryEngine, not yet confirmed from Star
Engine code. The density, falloff and noise formulas are not yet read from the
shader source.
### Inventory containers

Additive: the scene version stays `2` (readers reject unknown versions), so a
consumer detects support by the presence of the top-level
`inventory_containers` key (always written by exporters that support it, empty
when there are none); a v2 package without it predates this contract and must
be re-exported for container data (`pipeline/inventory_containers.rs`,
`pipeline/item_occupancy.rs`, `pipeline/loadout_attachments.rs`). An entity is
an inventory container when its class has
`Components[SCItemInventoryContainerComponentParams]`; nothing is decided by
class, port or record name.

**Vehicle** `inventory_containers[]` (top level): one entry per node of the
root entity's loadout whose class has the component, in loadout order,
including items without geometry (which have no `children[]` entry):

- `entity_name`, `entity_class_guid` (the item's `EntityClassDefinition`)
- `port_path`: as `children[].port_path`
- `parent_port_path`: the `port_path` of the scene entity whose geometry holds
  `parent_node_name` — `[]` for the root entity, else the `children[]` entry
  with that `port_path`. It always names an entry that was emitted: the
  nearest loadout ancestor that is a scene instance. An ancestor that is not
  (no geometry and no NMC, or a payload that failed to load) passes on the
  attachment it resolved to, through any chain of such ancestors, with
  `no_rotation` accumulating (the `children[]` reparenting rule).
- `parent_entity_name`, `parent_node_name`: the attachment, resolved exactly as
  for `children[]` (`SItemPortDef` helper/bone of the parent's port, else the
  port name). Joining by name alone is ambiguous when siblings share an
  `entity_name`; join by `parent_port_path` and find `parent_node_name` inside
  that instance. The exporter resolves helpers the same way: a `no_rotation`
  item's matrix (children and containers alike) uses the world matrix of the
  helper in its own parent instance, found by `port_path`.
- `source_transform_basis` (`"gltf_y_up"`), `local_transform_sc`,
  `resolved_no_rotation`: the local transform relative to that helper, by the
  `children[]` rule ([Transform Fields](#transform-fields)); raw
  `offset_position`, `offset_rotation`, `no_rotation`, `port_flags` as authored
- `container` (below)

A container that follows an animated helper (a deploying cargo plate's
`hardpoint_cargo_grid` bone) moves with that helper: the transform is local to
it, not a baked world pose.

**Interior** `interiors[].inventory_containers[]`: see
[Interior containers](#interior-containers).

**`container`** — the `InventoryContainer` that `containerParams` names:

- `record`, `record_guid`: the short record name and GUID (`null` when the
  container is authored inline, not as a record reference)
- `interior_dimensions` `[x, y, z]` (metres, `interiorDimensions`)
- `inventory_type`: the concrete `inventoryType` struct type, e.g.
  `InventoryOpenContainerType` (a grid) or `InventoryClosedContainerType`
  (a capacity)
- `grid_cell_size`: metres, converted only from a unit field whose name is its
  unit (`centimeters` / `meters`), else `null`; `grid_cell_size_authored` keeps
  the authored object (`{"__type": "InventoryContainerGridCellSizeCentimeters",
  "centimeters": 1}`)
- `grid_pos_offset`, `min_permitted_item_size`, `max_permitted_item_size`
  (`[x, y, z]`), `is_external_container`, `override_storable_item_types`,
  `capacity` (verbatim, e.g. `{"__type": "SStandardCargoUnit",
  "standardCargoUnits": 8}`): from `inventoryType`, `null` when that type does
  not author them
- `excluded_item_sub_types`: verbatim
- `authored`: the whole record verbatim (every field, including ones without a
  normalised name)

Values are as authored: zeros stay zeros (e.g. a zero `maxPermittedItemSize`
is reported, not interpreted). Verbatim objects carry their struct type in
`__type` (and a materialised reference its `__record_id`), the `dcb query`
convention. The grid's origin and axes relative to its transform (corner or
centre; the role of `grid_pos_offset`) are not established by the data alone;
they are recorded here once verified visually.

**Root item footprint** (`root_entity`, when the root's
`SAttachableComponentParams.AttachDef` authors inventory occupancy — every
`SItemDefinition` does, a vehicle included, so a non-cargo root reports its
authored default):

- `inventory_occupancy`: `dimensions` (`inventoryOccupancyDimensions`, metres),
  `volume` and `volume_unit` (the single amount field of
  `inventoryOccupancyVolume` and its struct type, e.g. `16` /
  `"SStandardCargoUnit"`), `local_bounds_min` / `local_bounds_max`
  (`inventoryOccupancyLocalBounds*`, the item's frame)
- `standard_cargo_units`: `inventoryOccupancyVolume.standardCargoUnits`
  when the volume is authored in that unit, else `null` (no unit conversion)
- `mass`: `SEntityPhysicsControllerParams.PhysType.Mass`, raw
- `item_type`, `item_sub_type`, `item_size`: `AttachDef.Type` / `SubType` / `Size`
- `display_name_key` (`AttachDef.Localization.Name`) and `display_name` (its
  `global.ini` English text, `null` when unresolved)
- `cargo_grid_occupant`: `StaticEntityClassData[CargoGridOccupantProperties]`
  verbatim (per-face `faceUpwardAllowed` / `stackingSupport`), `null` when absent
- `surface`: what the item's colliders are made of, for contact effects:
  `{"type": "metal_dense", "fx_group": "metal"}`, a surface type and its
  `fxGroup` in `Libs/MaterialEffects/SurfaceTypes.xml`. Only on a root with
  `standard_cargo_units` > 0, in every material mode; the key is absent when
  the surface is unknown. The rule: each ordinary collider (part >= 1, no damage
  physics) votes for the `SurfaceType` of the submaterial it names, which may be
  a `NoDraw` one that no sidecar lists; a trimesh has one vote, for the surface
  of most of its triangles. Most votes win, the lowest submaterial index a tie.
  A material without submaterials serves every index; an empty, unknown or
  out-of-range surface type is `mat_default`. An item without such a collider,
  or whose geometry is a `.cdf`, has none
- `inventory_container`: the root's own `container` when the root itself is an
  inventory container (e.g. an inventory box)

### Engine-glow controls

`controls.engine_glow` is additive metadata for engine-emission tuning in
importers:

- `label` (`"Engine Glow"`) and `units` (`"material_property_glow"`): the value
  written to the material's **Glow** property, not lumens, normalized thrust,
  or the multiplier's input parameter
- range metadata (`min_strength`, `max_strength`, `default_strength`) derived
  from the authored modifier chains as described below
- `targets[]` keyed by `mesh_asset` + `material_sidecar` + `source_material_index`
  (deduplicated on those plus `geometry_path`)
- each target also carries `entity_name` and `geometry_path` (source evidence
  for the target entity) and the informative labels `submaterial_name` and
  `blender_material_name`
- target records come only from child entities whose DataCore
  `Category` is `Thruster` **and** whose `SAttachableComponentParams.AttachDef.Type`
  is `MainThruster` (`should_export_engine_glow_targets`), and only from
  an enabled DataCore `SEntityComponentEffects.entityEffects.materialEffects`
  link writing `materialProperty = Glow`. Static emission alone never qualifies.
  A named `subMeshName` joins exactly (case-insensitive) to the owning entity's
  NMC node, then to source material IDs. Empty and `"*"` selectors apply to the
  owning entity's entire mesh; they do not require an NMC node name.
  Both enabled `tagEffects` and `triggerEffects` are supported. A node-level
  write qualifies only glow-capable slots: forward-rendered Illum/HardSurface
  (`MtlFlags & 0x8000`), or a material with an `EMITTANCE_MAP` /
  `MACRO_EMISSIVE_MAP` feature token. Deferred materials without those sources
  do not become targets merely by sharing the node. Neither material names nor
  texture names are emission evidence. Dynamic bindings do not change static
  sidecar emission strength
- each target has `property_links[]`, preserving `effect_kind` (`tagEffects` or
  `triggerEffects`), `effect_index`, `property_link_index`, `submesh_name`,
  `parameter_record_id`, `tag_record_id`, and the ordered `modifiers[]` chain.
  A modifier is `{kind:"multiplier", multiplier:...}`,
  `{kind:"min_max", minimum:..., maximum:...}` or
  `{kind:"override_value", override_value:...}`
  (`SEntityEffectSystem_OverrideValueModifier`: the value becomes
  `overrideValue` whatever the input, so both bounds become it and later
  modifiers apply to it). Unknown or malformed modifier types fail export
  instead of silently producing a fabricated range
- per-target `multiplier[]`, `minimum[]`, and `maximum[]` are parallel arrays
  aligned with `property_links[]`, so several tag effects retain separate values
  on one material target. The same summary fields occur on each link.
  `multiplier` is the product of its authored multipliers (null if none; an
  override in the chain makes the output independent of the input, which the
  bounds show and the multiplier does not);
  `minimum` / `maximum` are output bounds after applying the ordered chain,
  with null for an unbounded/unauthored bound. The full chain remains authoritative
  when a clamp precedes a multiplier. Multipliers are dimensionless;
  output bounds and `static_glow` use Glow property units

Control bounds are the union of the individual link output ranges: the lowest
minimum and highest maximum, or null when any contributing bound is unknown.
The manual control's initial `default_strength` is the derived lower bound (also
null if unknown), not a prediction of the active game tag or idle thrust.

`default_state` (WOR-1958) is the engine state of the exported ship: always
`"idle"`. Every link is a `tagEffects` / `triggerEffects` entry
(`EntityEffectSystem_MaterialTagEffect`), which the engine applies only while
its tag (e.g. `Thrust`, `AfterBurn`) is set on the entity. An idle ship has no
tag set, so no link writes Glow and each target renders its `static_glow`
(the material's own Glow, usually 0: a dark nozzle). Importers must start in
that state and must not write `default_strength` into the targets until the
user turns the control on; `default_strength` is then the slider's first
value. Packages without `default_state` predate this field and have the same
meaning.
Every target has at least one authored property link; `static_glow` only records
the material's original value and does not supply control bounds.
There is no invented input-parameter domain or display cap; very
large authored clamp maxima are preserved verbatim. Importers must handle null
bounds and must not sum mutually exclusive effects just because both are listed.
Evaluating game tags and their input parameters remains runtime behaviour.

### Importer-only decal-host fields

`decal_host_channel` (a palette channel hint such as `primary`, `secondary`,
`tertiary`, or `glass`) and `decal_host_rgb` (a fixed linear RGB host colour)
are read from scene instances by `manifest.py` (`SceneInstanceRecord`), but the
exporter **never emits them**. They are reserved: the addon resolves MeshDecal
`Host Tint` routing itself (and, for FPS weapons, by local spatial
host-material matching) when they are absent, which is always today.

### Decal host split (WOR-2500)

A relief-only POM decal face shades as the host surface under it. The mesh
`.blend` asset carries that binding, so the add-on does not copy the linked
mesh to make it (`pipeline/blend_assembly/decal_host.rs`).

- **Roles.** A POM decal slot is a MeshDecal with
  `PARALLAX_OCCLUSION_MAPPING`, or an Illum with `DECAL` and
  `PARALLAX_OCCLUSION_MAPPING`. A host slot is any other family except
  MeshDecal, Illum, GlassPBR, Hologram, HologramCIG, Shield_Holo and UIMesh
  (NoDraw and unknown families are hosts).
- **Border cut** (WOR-2527, the add-on's rule from WOR-2488). Before the
  binding, a POM decal face that lies across a host border is cut along it
  (`decal_host_split.rs`). A host border is a host edge with one host face,
  or with host faces of different materials; border edges join into chains.
  Edges are matched by position, not vertex index, so a UV or normal seam
  (vertex copies at one position) inside one host material is no border. A face is cut along each chain run that crosses it, and a cut
  corner blends the face's own corner values (UVs, normals, colour, skin), so
  the decal keeps its UVs and authored normals. The parts are triangulated in
  the place of their face; the submesh ranges grow with them. The GLB keeps
  these triangles. The `.blend` writer joins the triangles of each part back
  into one polygon (`polygons.rs`, WOR-2582), so no needle triangle at a cut
  corner can flip under the decal offset; a part whose outline is not one
  closed loop stays triangles.
- **Binding.** Per mesh object (per NMC node mesh in a hierarchy asset), each
  POM decal part takes the host triangle straight under it, as the add-on
  does. A part is the triangles the cut wrote for one polygon (a cut part, or
  an uncut triangle); the cut records the part of each triangle and the writer
  carries it through the node subsets (WOR-2531). The lookup starts at the
  centre of the part's largest triangle: the first hit of a ray down that
  triangle's normal, up only when the ray down meets nothing, no further than
  the part's size (the largest distance of a corner from its first corner).
  A host triangle that faces away from the decal (the back of a surface) is
  not a hit: the ray goes on through it (WOR-2659, as the add-on's foreign
  pass, WOR-2657). A part that no ray meets takes the host triangle whose surface is closest to
  that centre. All triangles of a part take the same host, so a small or
  sliver triangle of a cut part does not bind alone to a nearer host beside it.
  A degenerate host triangle binds nothing; the part keeps its slot.
- **Slots.** Each (decal slot, host slot) pair that binds gets one extra
  material slot, appended after the mesh's own slots in sorted pair order. The
  extra slot repeats the decal slot's material; the bound faces move to it.
- **`starbreaker_decal_host_slots`** (mesh ID property, int array): one entry
  per mesh slot, the host slot of an extra slot, else -1. It is written on
  every mesh with a POM decal face, all -1 when nothing binds.
- **Corner layers**, written only when a face binds: `starbreaker_decal_host_uv`
  and `starbreaker_decal_host_uv2` (FLOAT2, Blender UV space) and
  `starbreaker_decal_host_color` (BYTE_COLOR), each present when the mesh has
  the matching `UVMap` / `UVMap.001` / `Color` layer. A bound decal corner holds
  the host face's value at the corner's plane-barycentric weights in the host
  triangle (extrapolated past its edges); colour RGB is interpolated in linear
  space and clamped, alpha as stored. Every other corner repeats its own plain
  value. The decal's own `UVMap`, `UVMap.001` and `Color` are unchanged: host
  nodes read the `starbreaker_decal_host_*` layers, decal nodes the plain ones.
- The exporter sees one mesh at a time. On import, the add-on binds a relief
  POM face whose first host is another object to that object's host
  (`blender_addon/.../relief_pom_host_foreign.py`, WOR-2528): it adds a slot
  (listed in the add-on's mesh prop `starbreaker_decal_foreign_host_slots`) and
  writes the host corner layers of that face by the same rule. Before that, a
  face that lies across another object's host border is cut along it, by the
  border-cut rule above (`relief_pom_host_foreign_cut.py`, WOR-2594), so each
  part binds to the host under it.
- **`starbreaker_decal_tangent`** (corner layer, FLOAT_COLOR, WOR-2618):
  written on every mesh with a POM decal face whose geometry has game vertex
  tangents, whether or not a face binds. Each corner holds its vertex's game
  tangent: the axis in object space (xyz, unit length) and the bitangent sign
  (w, +1 or -1; bitangent = w * cross(normal, tangent), along rising game V,
  which is falling Blender V). A vertex the border cut adds holds the
  normalised weighted blend of the edge's tangents and the sign of the heavier
  end. The add-on builds the decal tangent frame (decal normal map, POM UV
  frame) from it, not from MikkTSpace on `UVMap`: a decal face's half-float
  UVs can have zero area, where MikkTSpace is undefined.
- **`starbreaker_decal_host_cut`** (mesh ID property, int 2): written on every
  mesh with a POM decal face; it marks the border cut, the ray binding and
  each cut part written as one polygon (WOR-2582). Value 1 marked cut parts
  written as triangles.
- A mesh asset on disk with a POM decal face but no
  `starbreaker_decal_host_slots`, or a `starbreaker_decal_host_cut` that is
  not 2, or (with game tangents) no `starbreaker_decal_tangent`, is written again.

## Light Records

Schema v2 exports attached vehicle light groups in `root_entity.lights` and
`children[].lights`. Lights without a resolved group helper remain in
`interiors[].lights`; a source light occurs **once**, never in both arrays.
All entity arrays are emitted (empty when none). Standalone SOC packages retain
the container representation. Schema-v1 consumers must add entity light-array
support before consuming v2 scenes.

Vehicle discovery follows DataCore `VehicleComponentParams.objectContainers`
and loadout children. In current game builds, the MultiLight XML port can be
unequipped: actual groups are authored as SOC `SLightGroupComponentParams`
with baked `LightComponentParams`, not as a ship-specific equipped light item.
`root_entity.vehicle_light_ports` and `children[].vehicle_light_ports` preserve each owner's XML ports and their
`attachment_points` map (point name -> bone), of the ship's own version of the file
([The vehicle file](#the-vehicle-file)).
Explicit SOC group helpers take precedence over XML attachment-point mappings.
Do not infer a missing item, light, helper or colour from an asset name.

Entity light records add `owner_entity`, `source_container`,
`source_container_index`, `source_light_index`, `source_parent_node_name`,
`parent_node_name` (actual resolved NMC node), `parent_local_position` and
`parent_local_rotation`. Their flat position/rotation are **owner-entity local**;
parent-local values are an equivalent transform for attaching the light to an
animated helper. Apply either the entity-local transform or the parent-local
transform under that helper, never both. Interior light records retain their
container-local transforms and add the same source indices. Those indices join
the metadata-only `entity_light_catalogue` with an export using the same options;
they are not persistent IDs across source builds or export-option changes.

`attachment` is null for single lights, or contains the source `group`, optional
`helper`, and optional `attachment_point` parsed from SOC `TileAttachmentParams`,
plus (cache format 39) `group_entity_id` — the light group entity's
`EntityCryGUID`, the `entity_id` of its `interiors[].entities[]` record (`kind:
"light_group"`) and the id other entities' `links[]` name (`null` when the group
authors none) — and `group_links[]`, the group entity's `EntityLinks` targets in
authored order (e.g. `LG_Hold` links its light-control chipset). A light's
`name` (`{group}-{idx}`) is not an id; join lights to their group by
`group_entity_id`.
A group that names an item port (`TileAttachmentParams@ItemPortName`) of the
container descriptor (`<name>.xml`, `TileItemPortEntries/ItemPort`) is placed
with its origin on that port's `interactionOffset`, which is authored in the
frame of the entity that owns the container; the group's lights keep their
offsets from the group origin and their orientation (the descriptor ports
carry no usable rotation). The `.soc` position of such a group is in the same
frame for some containers and container-local for others, so it is not used
for placement. This applies to the containers listed directly on an entity's
`VehicleComponentParams.objectContainers`; groups in nested child containers
and in containers of loadout children keep their `.soc` placement.
A group attached to another `.soc` entity (`ParentEntityCryGUID` with
`ParentOffsetPos` / `ParentOffsetRot` / `ParentOffsetScale`, e.g. to a
freight-elevator platform's bone, `AttachmentType="CharacterBone"`) is a pivot
on that target: its lights' baked `RelativeXForm` are relative to the target
frame, recovered as the group's `.soc` transform composed with the inverse
offset, not to the group itself (`socpak.rs` `attachment_target_frame`). The
exported transforms are the target's rest pose; a consumer that animates the
target (the helper in `attachment.helper`) moves the lights with it.
A helper-parented container's `container_transform` is relative to that
helper (`parent_node_name` of `parent_entity_name`); the bundled GLB hangs
the container node under the helper node, or under the owner entity node
when the container names no helper, and falls back to the scene root with a
warning only when neither node exists.
A missing or ambiguous helper leaves the light in its original container and
emits a diagnostic; the exporter does not substitute the origin. Empty groups
produce no fallback lights. The catalogue keeps all lights and their resolved
entity positions, including lights retained in interior arrays by the exporter.
Catalogue projector references are source paths; exported references are images.

Each light record (built in `decomposed.rs` from the `LightInfo` parsed in
`socpak.rs`) carries:

- `name`, `light_type` (the raw source type: `Omni`, `SoftOmni`, `Projector`,
  `Ambient`, …), and `semantic_light_kind` (a normalized reusable kind:
  `point`, `spot`, `area`, `sun`, or `ambient_proxy`)
- `position`, `rotation` (quaternion `[w, x, y, z]`), and `direction_sc` (the
  normalized SC-space forward direction, so consumers need not derive a
  spotlight axis from the quaternion), all in the basis named by
  `transform_basis` (`"cryengine_z_up"`). The Blender addon applies the axis
  conversion and the spot-axis basis correction.
- `color` (linear RGB of the active state; of its temperature when the
  component sets `useTemperature`)
- `affects_objects`, `affects_fog` (`affectsObjects`, `affectsFog`): a light
  with `affects_objects = false` lights no surface in the game (it is seen in
  fog only, or is the source of a glow or a lens flare); `null` when neither the
  entity nor its class says
- `fog_multiplier` scales the light's contribution to volumetric fog. The
  DataCore `Light` record defaults to 1.0. The export omits the field if both
  the component and its class lack the property.
- `intensity_raw` (the authored CryEngine intensity of the active state),
  `intensity_unit` (`"cryengine_authored_intensity"`), and
  `intensity_candela_proxy` (the exporter's candela-style scaled value);
  `intensity` is a legacy alias of `intensity_candela_proxy`.
  `intensity_candela_proxy_model = "raw_x1500"` labels the retained compatibility
  recipe, **not physical candelas**. Ambient proxies still apply the existing
  `glow_multiplier × 0.25` gain after ×1500; this change does not recalibrate it.
- `radius` and its explicit metric duplicate `radius_m` (attenuation radius in
  metres)
- `inner_angle` / `outer_angle` for projectors: **half-angles** in degrees
  (`outer = FOV / 2`, `inner = 0.8 × outer`). A Planar light with a
  `projectorParams.FOV` has `outer_angle = FOV / 2` and `inner_angle = null`
  (WOR-2108): the engine gives it a spot cone whose falloff comes from `outer`
  alone (`docs/engine-light-ambient-exposure-rule.md`, "Planar lights").
  `null` for other types
- `projector_texture` for projector gobos: the export-root-relative path of
  the exported texture, `.exr` when the source is HDR (BC6H), otherwise `.png`
  (a white PNG fallback if both fail); `null` for non-projector lights
- `light_style`, the active state's authored style (also retained per state)
- `animation_speed`, `animation_phase` and `random_animation_phase` retain the
  light component's shared style timing when authored.
- `active_state` and a `states` map capturing every authored CryEngine state
  (`offState`, `defaultState`, `auxiliaryState`, `emergencyState`,
  `cinematicState`; missing states are absent). An authored `defaultState` is
  always active, including intensity **0**; its colour, style and intensity
  populate the flat fields. Only when defaultState is absent, select the first
  positive-intensity state in `auxiliary → emergency → cinematic` order.
  If none qualifies, `active_state` is empty and the flat intensity is zero. The full map lets the Blender addon switch between
  states at runtime without re-exporting.

The top-level [light style table](#light_styles-wor-2150-additive) holds the
waveforms of the styles the scene references.

Each `states` entry carries `intensity_raw`, `intensity_unit`, `intensity_cd`,
`intensity_candela_proxy`, `intensity_candela_proxy_model` (`"raw_x1500"`),
`temperature` (Kelvin), `use_temperature`, `color` (linear RGB; of the
temperature when `use_temperature` is true, by the game's conversion for
1000–15000 K), `authored_color` (the `<color>` child, which the game does not
read for such a light),
`light_style` (the authored CryEngine light-style id, e.g. strobe patterns),
and `preset_tag` (an optional authored preset tag such as `fast` / `slow`).
`temperature` and `use_temperature` exist only per state, not on the flat
record. Background on the light data: `docs/star-citizen-lighting-research.md`.

The following component fields appear in all three scene light arrays,
the metadata-only light catalogue, and each
bundled GLB `KHR_lights_punctual.lights[].extras` record:

Sparse entity components are overrides of their `EntityClassDefinition` record.
At export time, the `LightComponentParams` record is read from DataCore and
merged attribute by attribute, including nested state, size, shadow, fade and
miscellaneous parameters. Explicit zeroes, false flags and empty strings override
class values. Missing state intensity inherits the matching class state; it is
never interpreted as an authored zero. Class states also participate in default
state selection. Low-level SOC parsing without DataCore retains the unresolved
source for the export pass.

The final column below applies only when both the component and class lack the
attribute.

| JSON field | Authored source | Missing attribute |
| --- | --- | --- |
| `bulb_radius_m` | `sizeParams.bulbRadius` | 0.05 m (CryEngine Light.lua default) |
| `plane_width_m`, `plane_height_m` | `sizeParams.planeWidth`, `planeHeight` | null |
| `shadow_casting` | `shadowParams.shadowCasting` | null |
| `max_shadow_cast_distance_m` | `shadowParams.maxShadowCastDist` | null |
| `affects_this_area_only`, `affect_gi` | component `affectsThisAreaOnly`, resolved `affectGI` | null |
| `affects_objects`, `affects_fog` | component `affectsObjects`, `affectsFog` | null |
| `fog_multiplier` | `miscParams.fogMultiplier` | omitted |
| `attenuation_tweak` | `miscParams.attenuationTweak` | 1.0 |
| `specular_multiplier` | `miscParams.specularMultiplier` (scales the light's specular; 0 = diffuse only) | 1.0 |
| `plane_softness` | `miscParams.planeSoftness` | null |
| `fade_min_distance_m`, `fade_max_distance_m` | `fadeParams.minDistance`, `maxDistance` | null |
| `fade_min_fade_m`, `fade_max_fade_m` | `fadeParams.minFade`, `maxFade` (WOR-2014, additive) | null |
| `importance` | component `importance` (integer or DataCore enum option index) | null |
| `glow_multiplier` | `miscParams.glowMultiplier` | null |
| `link_ignores_color` | `miscParams.linkIgnoresColor` (WOR-1524, additive) | null |
| `specular_multiplier` | `miscParams.specularMultiplier` (WOR-1576, additive) | null |
| `style_animation_speed` | `styleParams.animationSpeed` (WOR-2150, additive) | null |
| `style_animation_phase` | `styleParams.animationPhase` (WOR-2150, additive) | null |
| `style_random_animation_phase` | `styleParams.randomAnimationPhase` (WOR-2150, additive) | null |
| `geom_link_brush_key` | baked light's `<GeomLink BrushID="N"/>` | null |
| `clip_box` | `clipBoxParams.useClipBox` with the baked light's `RelativeClipBounds` + `ClipFadeAABB` | null |

The four `fade_*` fields (WOR-2014, the fade widths additive) are the raw
`LightFadeParams` of the light: the engine dims a lamp by its distance `d` to
the camera. Measured on Clipper captures (WOR-1966, 58 lamps), the factor is a
near fade-in over `[fade_min_distance_m, fade_min_distance_m + fade_min_fade_m]`
times a far fade-out over `[fade_max_distance_m - fade_max_fade_m,
fade_max_distance_m]`, each smoothstep-shaped. They inherit like the other
fields (class component, then the soc override, attribute by attribute). A null
field means not authored: apply no fade on that side. The exporter writes no
default and bakes no fade into the light power; this is an engine distance rule,
so the add-on applies it in `GAME_MATCH` only.

### `light_styles` (WOR-2150, additive)

scene.json has a top-level `light_styles` object: the engine curve of every
style id that a `light_style` field of the scene names (flat or per state, in
any light array), keyed by the id as a string. A light state's `lightStyle`
selects a `Style` of `technique LightStyles` in the game's `Light` effect
(`Light.cfxb` in the shader cache); the export reads that table from
`Data.p4k`, so it carries no copy of it. Each entry:

- `speed`: the style's `Speed`, or null when the style sets none (styles 0
  and 6 today, both a single keyframe).
- `keyframes`: the `KeyFrameParams`, one array per `|`-separated keyframe,
  holding the numbers written in it. Almost every keyframe is one intensity
  multiplier (`[[1], [0], ...]`); a few styles (25, 26, 27, 40 today) write
  three numbers in their single keyframe. Values above 1 occur.

A curve that reaches 0 in any keyframe blinks or flickers: the lamp is off
for part of the cycle (e.g. style 5 is `1` then 16 × `0`). A curve that
never reaches 0 only dims (style 28 runs 0.2 → 1 → 0.2). The export refuses
a scene whose lights use an id the table lacks; the object is empty when no
light names a style. The light records also carry the component's
`styleParams` (`style_animation_speed`, `style_animation_phase`,
`style_random_animation_phase`, table above), with which the engine scales
and offsets the curve. The export applies neither the curve nor these: the
light power stays the authored state value.

`light_styles_skipped` (WOR-2568, additive, optional): a string, present only
when the export could not read the table because the shader cache has a
version this build has no keyword grammar for (a newer game patch). It names
that version. `light_styles` is then empty although lights name style ids;
the export never decodes the table with a near version's grammar. A consumer
treats every style id as steady when this field is present. Without it, a
style id missing from `light_styles` means an export older than WOR-2150.
Every other shader cache error still fails the export.

`specular_multiplier` (WOR-1576, additive) scales the light's specular term and
not its diffuse term: `TiledShadingFragLib` `frag_default_light_callback` does
`specularScalar *= attenuation * light.color.a`, and `light.color.a` is this value.
Null means not authored: render the light unchanged. Cycles has no per-light
specular gain, so `scene.blend` (and the add-on's `create_light`) write a light with
`k != 1` as its lamp with glossy rays hidden (`Object.visibility_flag`
`OB_HIDE_GLOSSY`) plus, for `k > 0`, a glossy-only copy of the lamp at `k` times
the energy whose light data carries `starbreaker_light_specular_multiplier = k`
(the light state switcher multiplies the state energy by it).

`geom_link_brush_key` (WOR-1372, additive) is the `brush_key` of the placement
the light drives: the placement in `interiors[source_container_index]` whose
`brush_key` is equal. The engine sets that brush's instance glow from the
light: `Emissive = glowColour * (materialGlow + instanceGlow * GlowFactor)`
(`ShadeLib.CalculateEmissive`). That is the only glow of a material with
MtlFlags bit `0x8000` and no `Glow` (for example `Glow_Linked` and
`Decal_Glow_Linked`). The CPU sets the value, and the shader cache does not
show it; it was read from the LIVE executable
(`docs/engine-light-ambient-exposure-rule.md` section 4). The value is the
light's state colour × intensity × `glow_multiplier` × a geometry term
(WOR-1524), in the light's own units. The geometry term is `4π (1 + r)²` for
`Omni` / `SoftOmni` (`r` = `bulb_radius_m`, at least 0.002);
`Ω (1 + r)²` for `Projector`, with `Ω = 4 asin(sin² a)` and `a` =
`outer_angle` (at most 87.5°), halved when `projector_texture` is set; and
`w h (1 + 1/r)²` for `Planar` (`w`, `h` = `plane_width_m`, `plane_height_m`,
each at least 0.004; `r = (w + h) / 4`). A light of another type, or one
without the size its type needs, gives no glow (warning). With
`link_ignores_color` true, the colour is replaced by its Rec. 709 luminance
in all three channels. `GlowFactor` is per material
and lives in the shader graph, not here: 0 without MtlFlags `0x8000`, 1 with
it, 2 with it and a `TexSlot1` texture (WOR-1463). A link
that names no brush of the light's `.soc` is dropped with a warning. A `.soc`
with a second IncludedObjects list gives the brushes of that list no key.

`scene.blend` writes that reading onto the object of each linked placement
(WOR-1381, additive): the custom property `starbreaker_instance_glow`, JSON
text `{"active": [r, g, b], "states": {"<state>": [r, g, b], ...}}`. Each
value is the sum over the lights in any light list whose
`geom_link_brush_key` and `source_container_index` name the placement, of
the state colour × `intensity_raw` × `glow_multiplier` × the geometry
term above (before WOR-1524: without it). `active` sums each
light's `active_state`; `states` sums by state name, so a state switcher can
set the value for the state it applies. A state with `use_temperature` has
the colour of its `temperature`, as the light does. A light without
`glow_multiplier` adds nothing (warning), and a state without colour or
intensity is left out. A placement that no light names has no property. The
add-on feeds the value into the shader graph input `Instance Glow`
(`docs/shader-graph-contract.md`).

LIVE authors `importance` as a named enum. `importance_name` preserves that name,
while `importance` is the zero-based option index read from DataCore's
`LightComponentParams.importance` property enum at run time; no ordinal table is
copied into the exporter. Numeric XML importance is kept directly. Low-level SOC
parsing without a database (or an unknown enum name) preserves the name and
leaves the index null; the shared interior-building path resolves it for scene,
catalogue and bundled exports.

`clip_box` (WOR-1517, additive) is the engine's light clip box: the light is 0
outside it and fades in at its faces (`TiledShading.LightBoxFade`). It is an
object `{"origin": [x, y, z], "axes": [[...], [...], [...]], "fade_min": [x, y, z],
"fade_max": [x, y, z]}` in the light's own frame: source metres and axes,
relative to `position` and rotated by `rotation`, so it moves with the light. A
point `origin + u.x axes[0] + u.y axes[1] + u.z axes[2]` is inside for `u` in
`[0, 1]^3`, and the light there is multiplied by
`(prod_k saturate(u_k / fade_min_k) * saturate((1 - u_k) / (1 - fade_max_k)))^2`.
It is null when `useClipBox` (after class inheritance) is not true, or when the
light has no `RelativeClipBounds` or `ClipFadeAABB`. Only baked-in LightGroup
lights carry the bounds. `scene.blend` multiplies the factor into the lamp's
Cycles light node tree (`docs/engine-light-ambient-exposure-rule.md`, "Light clip
box"); EEVEE ignores light node trees.

`affect_gi_mode` preserves the original `affectGI` spelling. `affect_gi` resolves
`On` / `Off` or boolean spellings directly, and `InheritAffectsObjects` from the
merged component's `affectsObjects` flag. `affect_gi` is nullable: unknown modes
or a missing inherited objects flag remain null, preserving the raw mode.
`affects_objects = false` means the engine does not apply the light to
surfaces (it only drives a flare and/or fog); a renderer should leave such a
light out of surface lighting. `affects_fog` is kept for volumetric consumers.
A light with `light_type = Ambient` (`semantic_light_kind = ambient_proxy`)
adds no light in the engine: it scales the ambient (probe) term inside its
radius. `scene.blend` has no lamp for it, and a renderer without a per-volume
indirect gain should leave it out too (WOR-1448).
Both flags are additive, nullable fields (WOR-1327); see
`docs/engine-light-ambient-exposure-rule.md` for the light rule they feed.
Unresolved GI warns once per export. Missing importance enum metadata also
warns once per export; ordinals remain null and source names are preserved.

All dimensions/distances are source metres; explicit zeroes remain zero.
No bulb-size or attenuation hypothesis is baked into the proxy. Optional numeric
fields serialize as null rather than invented dimensions or distances.
GLB extras preserve the entire LightInfo, including all states and source fields;
the standard glTF intensity/range remain compatibility values.

The Blender addon honours `shadow_casting` for `use_shadow` in its Game match
lighting mode (scene setting `starbreaker_lighting_mode`, WOR-1897). In the
Realistic mode, the default, every lamp casts shadows. For a lamp with
`shadow_casting: false`, Cycles shadow linking excludes that lamp's GeomLink
brush and mesh blockers found by rays less than 2 cm from its origin
(WOR-2642). The receiver set stays unrestricted and Realistic mode omits the
baked probe fill. The light power, window and
`specular_multiplier` are the same in both. In Game match, on import and
material refresh it links lamps with `affects_this_area_only` to receivers in
their room with Cycles light linking. Each placed interior has its own receiver
set per room GUID, shared by all segments of that room.
It classifies a lamp by its world position and a receiver by its world bounding-box
centre against `room_volumes[]`; this is an object-level approximation of the
engine's stencil test. A mesh spanning rooms belongs only to the room of its
centre. Portals are not modelled. Lamps outside all rooms link to package meshes
outside all rooms. When missing or unplaced room data prevents classification,
area-limited lamps keep shadows enabled and link to package meshes outside the
known rooms.
A receiver set with no meshes uses a geometry-free Empty so Cycles excludes
every surface. Package replacement removes the receiver collections and their
Empties. The package root's `starbreaker_area_light_report` records shadow
counts and receiver sets keyed by placed interior index and room GUID.
Cycles allows 64 light linking sets per scene, across all packages. When the
scene has no room for a room's set, its lamps stay unlinked with shadows on;
the report lists them (`lamps_over_link_limit`, `rooms_over_link_limit`).

The addon maps `bulb_radius_m` to
`shadow_soft_size`, and plane width/height to rectangular AREA `size`/`size_y`.
Missing/null dimensions preserve the older package's import behavior. Zeroes and
false flags are applied, not mistaken for missing data. The active state is used
as exported; an off default is not replaced with a lit auxiliary state.

Scene and material schema versions remain **2**. Consumers must accept null
for unresolved flags, radius, glow multiplier, light type, colour, style, state
intensity, temperature, temperature-use flag and preset tag.
The intensity aliases/proxies are null if their source inputs are unknown.
The documented engine defaults apply only to bulb radius (0.05 m) and attenuation
tweak (1.0), after class inheritance. Bundled glTF leaves unresolved intensity
dark because its standard light object requires a number; its extras retain
null, an unknown/nonpositive range is omitted, and an unknown colour uses neutral
white only in the renderer (with a diagnostic). Native Blender lamp assembly
skips lights whose intensity, radius, colour or type cannot be resolved, with a diagnostic;
scene metadata retains them. Its Omni / SoftOmni / Projector lamps carry the
engine's distance window (bulb falloff and the `lightRadius` cut-off) in their
light node tree, for Cycles, and its Planar (AREA) lamps the `lightRadius`
cut-off alone (WOR-1517); EEVEE uses the lamp's cut-off distance
(`docs/engine-light-ambient-exposure-rule.md` section 2). A missing temperature does not enable blackbody
colour conversion. The addon preserves null state values during manifest parsing
and state serialization; switching to a state without a temperature keeps authored
RGB and clears any stale temperature property. Package caches must include the exporter revision/format
identity so changes to inheritance or field semantics invalidate older exports.

### Cross-DCC Semantic Fields

The semantic fields above (`semantic_light_kind`, `transform_basis`,
`direction_sc`, `intensity_raw`, `intensity_unit`, `intensity_candela_proxy`,
`radius_m`) were added beside the raw fields rather than replacing them. They
are intentionally DCC-agnostic and must not encode Blender-only decisions such
as final Watt conversion, Blender spotlight-axis corrections, or Blender gobo
node-graph details.

Proposed but **not emitted**: `outer_angle_full_deg` / `inner_angle_full_deg`
(explicit full-angle names) and `projector_texture_format_hint`. Consumers
must treat `inner_angle` / `outer_angle` as half-angles.

### Transform Fields

Every child scene instance carries an exporter-resolved local transform
(`resolve_child_instance_transforms`):

- `source_transform_basis` — basis label for `local_transform_sc`. Child
  instances emit `"gltf_y_up"`: the matrix is the child's glTF node matrix from
  the exporter's scene-graph builder. The addon also accepts
  `"cryengine_z_up"` (and then applies its scene axis conversion); it applies a
  `"gltf_y_up"` matrix directly as the Blender basis.
- `local_transform_sc` — the 4×4 local matrix relative to the exported parent,
  as four column arrays (column-major, as glTF stores it).
- `resolved_no_rotation` — `true` when the child uses `no_rotation`, meaning
  the exporter has already baked the helper-suppression rule (and
  duplicate-offset suppression) into `local_transform_sc`; importers should
  consume that matrix directly rather than re-implementing the rule.
  An entity attachment that names no helper
  (`SItemPortDefAttachmentImplementationEntity`, empty `Helper.Helper.Name`)
  authors its offset in the parent entity's frame, not the frame of the node
  that shares the port's name. The exporter expresses that placement relative
  to the parent node, so the raw `offset_position` can equal the parent
  helper's own position while `local_transform_sc` is close to identity
  (WOR-1640: ship coolers, shield generators, power plants and similar
  component ports).

A world-space `world_transform_sc` was proposed but is **not emitted**.
Interior containers and placements carry plain `container_transform` /
`transform` matrices and no basis label. They are in the CryEngine Z-up
basis, relative to the parent helper (`parent_node_name`) or the package
root. An importer that converts the placements to a Y-up frame must undo
that conversion on the container (the Blender add-on and the `.blend`
writer both do; WOR-847).

The exporter owns Star Citizen-specific transform composition, helper
resolution, and duplicate-offset suppression. Importers own only the final
mapping into their host DCC's coordinate system.

### Compatibility Rules

- Older sidecars that lack the semantic fields remain valid; the addon falls
  back to the raw `light_type`, `position`, `rotation`, `intensity`, `radius`,
  and per-state payloads (`manifest.py` reads `intensity_candela_proxy`
  falling back to `intensity`, and `radius_m` falling back to `radius`).
- The raw fields continue to be emitted alongside the semantic fields.
- Blender-specific behavior such as final Watt conversion, gobo UV wiring,
  per-image gobo compensation, and shadow soft-size heuristics stays in the
  importer.

Current retained compatibility aliases and fallbacks:

- `intensity` remains on the flattened light record as the legacy exporter
  candela proxy field; importers should prefer `intensity_candela_proxy` when
  present.
- `intensity_cd` remains on state snapshots as a compatibility alias for older
  runtime JSON payloads; importers should prefer `intensity_candela_proxy` and
  fall back to `intensity_cd` only when needed.
- raw `offset_position`, `offset_rotation`, and `no_rotation` remain part of
  the public sidecar for debugging and older importer compatibility even though
  migrated consumers should prefer `local_transform_sc` and
  `resolved_no_rotation`.

### Attached part looks

An equipped paint's `@Tag` reaches its controller and the parts on that
controller's direct ports. The tag selects a matching
`Material.materialVariants` or `Geometry.SubGeometry` node. The
corresponding base node is used when there is no match or no tag. A tagged
look can change the material and palette of a part's base mesh.

A part follows an ancestor when its `SGeometryResourceParams` sets
`rootOverridePaint` or `inheritMaterialFromSpawnHost` and it has
`SItemPortContainerComponentParams` with an empty `masterController`.
The nearest ancestor with a `masterController` in the item-port hierarchy
supplies the look. A docked ship or any other item with a controller
supplies the look for its own followers.

The game uses the first of these nodes for a follower.

1. The controller's selected Material node, if it names a material or palette.
2. The part's selected Material node, if it names a material or palette.
3. The controller's selected Geometry or SubGeometry node, even if it is empty.

Other parts and parts without a controller ancestor use their own selected
Material node if it names a material or palette. Otherwise they use their
own selected Geometry or SubGeometry node. Material and palette come from
a single node. If it has no material, the part draws the material named in its
mesh. If it has no palette, the drawn material supplies its `DefaultPalette`
(`default_palette_id` of the sidecar). If that names none either, the part has
the game's palette `default`: the entity it is attached to does not lend its own
(`StarCitizen.exe 4.10.201.48085 sub_146874a30`, `sub_146e6ffc0`). Only the
material set's attribute counts, or that of a file that is a single material.
A `DefaultPalette` on a submaterial of a set does not.
Parts defined in vehicle XML use the root's palette and keep their own material
for the default look. On paint selection they follow the general rule below,
with no `paint_looks` entries.

`scene.json` children have a `follows_root_look` boolean. Only followers
of the package root set it. A follower of another controller has its
resolved look in `palette_id` and `material_sidecar`. On paint selection,
apply the paint's palette to the root and to followers with that flag.
A follower using the same controller palette references that entity's
`palette_id` so edits to the palette affect both. A paint look supplied by
the package root uses the paint's `palette_id`. It only needs an entry when
its material file differs from the general rule.
A follower whose default `material_sidecar` is the root's also takes the paint's
`exterior_material_sidecar` when present. Other children and interior
placements keep their look. A child's optional `paint_looks` entry with
the matching `subgeometry_tag` takes precedence. It supplies both
`material_sidecar` and `palette_id`. A null `palette_id` selects the
default palette of that sidecar. Omitted `paint_looks` means there are no
exceptions for that child. A part's default mesh and its sidecars preserve
slots drawn by any material in its paint family.

## Material Sidecars

A palette-only `SubGeometry` paint uses the material named in its geometry
file. A palette-only `materialVariants` entry keeps the hull's material.

For standalone entities and rigid worn items, `SGeometryResourceParams.Material`
can override the geometry's material. The Material node supplies the palette
when it names either a material or a palette. Otherwise the geometry supplies
the palette. A palette-only Material node keeps the geometry's material.
Vehicle attachments use the [attached part look rule](#attached-part-looks).

Interior entries distinguish placements that share a geometry but use
different materials. An existing material file named by the placed instance
takes precedence over the class's material.

Interior placements can share a mesh asset when its triangles and material
slots match both sidecars. A different layout has its own mesh asset path.
Blend assets also distinguish layouts that use different slot names, which
the add-on uses to match a placement's material sidecar.

A sidecar is shared by every mesh of its source `.mtl`. Submesh slots
follow the engine (`crates/starbreaker-3d/src/material_slots.rs`, CryEngine
`GetSafeSubMtl`): a `.mtl` without `<SubMaterials>` serves every slot, and a
slot past a multi-material's submaterials (a mesh compiled against an older
`.mtl`) draws with the engine default `Materials/material_default.mtl`. A
DataCore material override (`SGeometryDataParams.Material`) without
`<SubMaterials>` therefore serves every slot of the mesh it is set on; only a
multi-material override too short for the slots used by the mesh falls back
to the mesh's own `.mtl` when it covers those slots (WOR-2125). Attached parts
apply that same test under a paint. When a slot draws with the engine default,
the sidecar appends that material at the slot's `index` and uses a hashed
variant of the shared path.

A submaterial that its `.mtl` hides (the NoDraw shader; opacity never drops
geometry, the shader's pass blends with it, WOR-2125) is left out of
the mesh and the sidecar, unless another `.mtl` of the same paint family draws
it. The paint family of an entity is its root `.mtl` and the `.mtl` of each of
its paint variants (`paints.json`); it covers every mesh bound to one of those
files (root, and children that share the root `.mtl`). The engine keeps every
face with its submaterial ID and the `.mtl` bound at run time decides what is
drawn, so the faces of an ID any family member draws stay in the mesh with a
slot. Each family sidecar (the root's, each `exterior_material_sidecar`) then
lists that ID; a member that hides it lists it with activation state
`inactive` / `nodraw`, so the addon builds it as NoDraw until a paint that
draws it is applied (WOR-1332).

Each `*.materials.json` sidecar preserves:

- source material path and geometry path
- per-submaterial name, raw shader string (`shader`), shader family
  (`shader_family`), and activation state. `shader_family` is the exporter's
  canonical name for a family it classifies (`HologramCIG` for a `.mtl`
  `Hologramcig`, `GlassPBR` for `ScopePBR`, `NoDraw`); for any other shader it
  is the `.mtl` shader name as written (`Ping`, `Particleimposter`, `Sky`), and
  `""` when the `.mtl` names no shader. It is never the placeholder `Unknown`
  (WOR-1420): the add-on reads it to tell an excluded family from a refused one.
  The same rule applies to `shader_family` in resolved layer records and in the
  GLB `extras`.
- decoded feature flags from `StringGenMask`
- direct texture-slot inventory with semantic roles (see [Texture roles](#texture-roles)), virtual-input flags, source paths, and exported texture paths
- screen-family `screen_effects` metadata; `apply_crt = true` is emitted when
  authored DisplayScreen/UIPlane data exposes a `screen_pixel_layout` slot, with
  the source slot/path and authored `PixelGridTilingX/Y` values when present
- DisplayScreen/UIPlane render-to-texture slots carry no image of their own;
  generated screen images are attached per scene instance through
  `ui_bindings` (see [UI Bindings](#ui-bindings))
- DDNA identity markers on exported normal-gloss source PNGs plus `alpha_semantic` / `alpha_channel` markers such as `smoothness` in alpha when the source texture carries shader-relevant data
- derived DDNA roughness references that describe their source texture identity, source channel, value transform, packed output channel, and constant packed channels
- structured `texture_transform` objects derived from authored `TexMod` blocks when texture UV animation or tiling metadata is present
- public params as structured JSON values where simple coercion is safe
- layer manifests including source material paths, authored layer attrs, `Submtl`-selected resolved layer-material metadata, palette routing, UV tiling, resolved layer snapshots, per-layer semantic `texture_slots`, and exported layer texture references
- authored material-set metadata such as root attributes and root-level `PublicParams`
- authored submaterial attributes exactly as read from the `.mtl`
- authored per-texture metadata, including nested child blocks such as `TexMod`
- authored non-texture child blocks such as `VertexDeform`
- material-set identity and palette-routing metadata
- resolved paint-override selectors when equipped paints choose a palette or material through `SubGeometry` tag matching
- variant-membership hints for palette-routed and layered materials
- `declared_param_defaults` (optional, per submaterial): an object
  `{ "<ParamName>": [lane, ...] }` (one to four floats) holding the defaults
  that the game shader declares for this submaterial's shader family and
  `StringGenMask` flags. The game uses these for a parameter the `.mtl` leaves
  out. The exporter reads it from the shader cache even when graph translation is disabled.
  It is written only on the dedicated material sidecars of authored projectors
  (`interiors[].projectors[].material_sidecar`, see
  [Projector composition fields](#projector-composition-fields-wor-1065)), and
  only when the family source decodes and declares at least one default.
  Consumers read an authored `public_params` value first and this field
  second. When the field is absent, the default is unknown: a consumer must
  refuse or name the gap, not invent a value. The Blender add-on reads it for
  the projected Decal blend modes (`AlbedoBlendMode` and the others).

### Texture roles

A slot's `role` says what the shader reads the texture for. It follows from the
shader, the `TexSlotN` and the `StringGenMask` tokens, never from the file's name.
The table, with the shader source of each block, is
`crates/starbreaker-3d/src/texture_roles.rs`.

- A slot that the shader does not read with the material's tokens, or reads for
  something that no importer draws, has the role `unknown`.
- A shader outside the table has `base_color`, `normal_gloss` and
  `specular_support` in slots 1, 2 and 4, the client's own names for them.
- Maps of a second blend layer, of cracks and of a decal laid over the surface
  have roles of their own (`secondary_normal_gloss`, `crack_normal_gloss`,
  `decal_normal_gloss`, `alternate_base_color`, `decal_base_color` …), so
  `normal_gloss` and `base_color` are always the surface's own.
- `decal_sheet` on `GlassPBR` or `DisplayScreen` is a sheet of stickers on the
  pane. The material stays glass; `%DECAL` does not make it a decal there.
- `color_lookup` is a table of colours read through `color_index` (Vegetation
  with seasons), not a picture of the surface.
- Virtual inputs keep `tint_palette_decal`, `render_to_texture`.

### Curated emission and decal semantics (material schema v2)

Every submaterial has `emissive`. The validator checks explicit integer schema
versions on root/package `scene.json` and material sidecars: `1` and `2` are
accepted; missing, non-integer and unsupported versions are errors.

- `color`: tint-only linear RGB factor. Nonzero `Emissive` is the tint; an all-zero
  triplet means no tint and exports `[1,1,1]`.
- `strength`, in priority order: positive `Glow`; otherwise `1`
  for Illum/HardSurface with `MtlFlags & 0x8000` and non-black Emissive;
  otherwise `1` for an enabled `%EMITTANCE_MAP` or `%MACRO_EMISSIVE_MAP` token;
  otherwise `0`. Both tokens count as emittance maps.
  Bit 0x8000 is the game editor's `MATERIAL_PROPERTY_LINKED_GLOW` (every
  `*_Linked` / `*_Unlinked` submaterial pair differs only by it; WOR-1466). It
  is not a forward-rendering flag. This rule identifies glow cards without using
  material or texture names. LayerBlend_V2 and materials without the flag never
  emit from Emissive alone.
- `linked_glow` (WOR-1471; replaces `forward_rendering`, which named the same
  bit wrongly; `alpha_config` no longer carries it): the authored
  `MtlFlags & 0x8000` decision. The flag alone does not imply emission (runtime-driven
  thruster surfaces and glass can also have it). `MtlFlags` is parsed as signed
  64-bit and reinterpreted as bits, preserving negative authored values.
- `glow`: parsed raw scalar (`Glow`/`GlowAmount`); absent is zero.
- `uses_base_texture`: false for `%EMITTANCE_MAP` or `%MACRO_EMISSIVE_MAP`, true
  otherwise. These are exact decoded permutation tokens, not slot/asset names.
- `emittance_texture`: original slot reference or null. With the corresponding
  token enabled, explicit `Emittance`/`Emissive` bindings or HardSurface's
  documented `TexSlot14` locate the map. A token without a resolvable binding
  still enables strength but leaves this reference null; no texture is invented.
- `alpha_glow_cutoff`: authored scalar from PublicParams/attributes, or null.

Final emission is `surface × color × strength`, where surface is
`Diffuse × base-colour texture` when `uses_base_texture` is true, or the emittance
map otherwise. Black Emissive with positive Glow therefore emits its surface
colour. Neutral white Emissive with no Glow/map stays off unless it is an
authored linked-glow Illum/HardSurface card. Colour remains tint only; importers must
not apply strength or Diffuse twice.

`SubMaterial::emissive_factor()` returns `color × strength`. This shared fix also
changes bundled GLB emissive factors and the emissive-texture/screen-back-colour
paths in `pipeline/textures.rs`; it is not confined to sidecars. Bundled texture
baking remains an approximation of the source shader.

Scene and material sidecars remain schema **v2** after these corrections. The
validator continues to accept both v1 and v2; raw authored fields are preserved.
The viewer cache format is independently bumped to v6 to invalidate earlier
v2 packages with the superseded emission semantics.

Every submaterial also carries `alpha_config`:

- `two_sided`: authored `MTL_FLAG_2SIDED` (0x2), independent of shader inference.
- `cull_back` (optional, WOR-1387): `true` when the engine culls this
  submaterial's back faces in the main view. That means every pass of the
  effect's `General` technique, and of the technique its script names
  `TechniqueZ` (the G-buffer pass), draws with `CullMode = Back`, with the
  `#if` branches resolved on the submaterial's generation flags. It also needs
  `two_sided` false, unless the pass sets `IgnoreMaterialState = true` (then
  the pass's own cull mode wins). So it can be `false` with `two_sided: false`:
  HairPBR cards without `%HAIR_CAP`, legacy Hair, and Illum with
  `%TRANSMITTANCE_LIGHTING` all draw both sides. Anything the exporter cannot
  resolve (no shader cache, an undecodable family, a pass with no `CullMode`)
  gives `false`. The field is written only with shader graphs on, because it
  needs the shader cache. When it is absent, consumers keep both sides. The
  Blender add-on reads it for its backface-cull group (WOR-1379).
- `alpha_test` and `opacity`: parsed authored `AlphaTest` and `Opacity`, both 0
  when absent. The engine's opacity starts at 0 and the material editor leaves
  `Opacity` out when it is 0, so a missing `Opacity` is opacity 0; the shader
  graph binding tables use the same value. Whether it hides or blends depends
  on the shader's pass (WOR-2125). Raw attribute presence remains available in
  `authored_attributes`.
- `pass_opacity`: the opacity that the material's pass blends with. It is
  `opacity` where the pass blends by it, else 1: a `DisplayScreen`,
  `HardSurface` or `MeshDecal` with no `Opacity` draws in the G-buffer and is
  1, an `Illum` with none draws in its transparent pass and is 0 (hidden).

Every submaterial carries `specular_gloss`, the specular colour and the gloss
that the game lights it with:

- `specular` (linear RGB) and `shininess` (0 to 255; smoothness is a 255th).
- `specular_source`: `authored` (the file's value, also when it is white),
  `map` (white over a `specular_support` map: the map holds the reflectance) or
  `absent` (the file has no `Specular`: 0).
- `shininess_source`: `authored` or `absent` (no `Shininess`: 0).

The game's material starts both at 0 and its writer leaves them out at 0
(`StarCitizen.exe 4.10.201.48085 sub_1405f8d60`, `sub_146e535c0`). It has no
placeholder: the shaders multiply the maps with these values, and a slot without
a map counts as white. So an absent `Shininess` is smoothness 0 whatever the
map holds, and a white `Specular` without a map is a white reflectance. The
`layer_snapshot` values and the shader graph binding tables follow the same rule.

Forward emissive cards need soft coverage: reconstruct them as additive or
translucent unlit surfaces, without imposing a host's default mask threshold.
The flags and authored thresholds are provided independently so a forward flag
on a non-emissive material is not mistaken for a glow-card blend decision.
This metadata does not change the legacy bundled glTF `alpha_config()` or
`is_double_sided()` approximation (the latter treats decals as double-sided).
That glTF path applies `opacity` only where the family's binding-table pass
(`Table::pass`) blends by a scalar alpha (alpha, additive, premultiplied,
source-1 alpha, one-src-alpha) and the table binds the material `Opacity`
attribute: an Illum transparent pass, UIMesh, Hologram, HologramCIG. The
G-buffer, an `opaque` pass, and a `dual_source` pass (GlassPBR, whose opacity
scales a per-colour transmittance that one glTF alpha cannot carry) stay
opaque with alpha 1 (WOR-2133).

`decal` is null outside MeshDecal. MeshDecal entries carry:

- `kind`: `relief_only`, `color_sheet`, `stencil_palette`, or `unknown`.
  Stencil-map plus the `$TintPaletteDecal` virtual binding selects the palette
  path. POM without structural colour/stencil/tint controls selects relief.
  Otherwise DIFFUSE_MAP with TexSlot1 selects the colour-sheet path; ambiguous
  combinations remain unknown. Classification follows the Blender control-only
  POM exclusions, including DECAL_OPACITY_MAP and slots 5–8.
- `slots`: only present inputs, referenced by their original `TexSlotN` names:
  `coverage`, `base_color` (colour sheets), `normal_gloss`, `height`, `breakup`,
  `tint_mask`, `stencil`, and `grime`. Resolve them through `texture_slots` to
  obtain paths, virtual-input metadata and UV transforms. (`breakup` is TexSlot5, whose role is
  `wear_mask`; `grime` is TexSlot8, the stencil's `breakup`.) Relief-only TexSlot1
  supplies coverage alpha, not owned base colour.
- `public_params`: authored `DecalAlphaMultiplier`, `DecalDiffuseOpacity`,
  `DecalFalloff`, `PomDisplacement`, `PomHeightBias` and every `Stencil*` parameter.
  Scalars/bools are JSON numbers/bools; RGB triplets are numeric arrays. Missing
  parameters remain absent; the exporter does not invent shader defaults.

The original `authored_attributes`, `authored_public_params`, `public_params`,
feature flags and texture inventory are preserved. Consumers of v1 sidecars can
continue their existing reconstruction; v2 consumers should prefer these curated
objects. Geometry/material slot indices and exported asset names are unchanged.

Blender importer note:

- Control-only `MeshDecal` POM materials are not treated as visible colour
  decals. When they have POM enabled but no structural decal/stencil/tint-mask
  signals, `TexSlot1` is used as a coverage alpha mask, `TexSlot3` as
  normal-gloss input, and `TexSlot4` as height.
- For FPS weapon packages (`assembly_kind = "fps_weapon"`), Blender represents
  the game-style GBuffer overlay by cloning the matched host material and
  injecting only the POM alpha/normal/height into that clone, so the host
  material remains the owner of base colour, roughness, metallic, and specular
  response.
- For non-FPS packages, the importer keeps the authored `SB_MeshDecal_v1`
  material and applies the `Host Tint` channel/RGB rebind for each connected
  POM decal island, from the host face nearest it (the engine blends a
  MeshDecal over the surface under each pixel). The object-wide
  `decal_host_channel` / `decal_host_rgb` route covers only islands without
  such a host.

The current sidecar contract is now substantially closer to the raw `.mtl` XML surface, but it is still intentionally split into two layers:

- curated semantic fields meant for Blender reconstruction and stable downstream use
- authored XML-derived fields kept for inspection, debugging, and future reconstruction upgrades

### Texture Export Rules

- Decomposed exports now write source textures as `.png` using the original `Data/...` filename with only the extension changed.
### Optional compressed texture container

`ExportOptions::texture_container` is `TextureContainer::Png` by default. This
preserves the existing PNG bytes and paths (and omits the default option from
serialized export options). `TextureContainer::Dds` applies to decomposed Generic
and Normal texture assets, palette decal textures, and DDNA alpha derivations.
Bundled exports, player-package `texture_png`, generated UI PNGs, and gobo PNG/EXR
exports retain their existing paths. `ui_only_files` projected paths remain PNG-only.

Supported sources are written as `Data/.../<stem>_TEX<mip>.dds`; sidecar
`export_path` always names the emitted container. Unsupported sources use the
existing PNG conversion. Block-compressed sources also fall back to PNG when the
selected top mip width or height is not a multiple of 4 (including 1×1, 2×2 and
odd sizes). Smaller tail mips are allowed. Empty chains and chains exceeding
`floor(log2(max(width, height))) + 1` mips cannot pass through. DDS normal maps
pass through their BC5 colour mips; their smoothness siblings are separate, and a normal map in another format goes out as
a PNG. In either container a texture in a normal map's slot is exported only when it is a normal map, which is told as the
game's client tells it: it has two channels (BC5), or `_ddn` in its name. A texture has one PNG, written as what the
texture is, whatever slots read it: the PNG of a normal map has its smoothness in alpha also where a slot reads it as
something else.
Decomposed DDS assembly defers bundled texture loading for root entities and
children, including standalone FPS weapons. DDS files are reusable texture assets.
DDS normal source refs retain DDNA identity but omit PNG-only alpha-channel claims.
DDNA alpha uses `<stem>_smoothness_TEX<mip>.dds` and its derived ref and derivation
status describe `packed_texture_format = "smoothness"`,
`packed_channel_semantics = { "r": "smoothness" }`, `value_channel = "r"`,
`value_transform = "identity"`, with no constant channels. Provenance still names
the source DDNA alpha, and the semantic role remains `roughness`. PNG fallback
keeps `roughness_grayscale` and `sqrt_one_minus` below.

Package DDS consists of `DDS `, a 124-byte header, an always-present DX10 header,
and the selected mip through the last available mip, verbatim. Selection clamps
to the available colour or alpha chain independently. Width/height describe the
selected mip; mip count describes the written chain; header flags are
`DDSD_MIPMAPCOUNT|DDSD_LINEARSIZE|CAPS|HEIGHT|WIDTH|PIXELFORMAT`, and linear size is
the first written mip's byte count. The pixel FourCC is `DX10`; resource dimension
is 3 (2D), misc flags are zero, and array size is 1.

Pass-through formats are DXGI 61, 71/72, 74/75, 77/78, 80/81, 83/84, 98/99,
87/91, and 28/29. Legacy DXT1, DXT3, DXT5, ATI1/BC4U, BC4S, ATI2/BC5U, BC5S
map respectively to 71, **74 (BC2)**, 77, 80, 81, 83, 84. Legacy R8/L8 mask
0xff maps to 61; RGBA8 and BGRA8 masks map to 28 and 87. Source sRGB encoding
promotes 71→72, 74→75, 77→78, 98→99, 87→91, 28→29, so consumers need only DXGI.
BC6H, unsupported formats, cubemaps, arrays, volumes, sRGB sources without an
sRGB variant, and incorrectly sized mip payloads fall back to PNG. Alpha DDS
chains must have one uniform BC4 UNORM, BC4 SNORM, or R8 format across every
written mip, each with its exact expected byte size; smoothness is linear.

DDS export and both prewarm passes perform no pixel decode or PNG encode for
pass-through assets. DDS derivation diagnostics retain dimensions, mip selection,
and alpha format/layout; decoded smoothness and roughness statistics are omitted.
PNG paths retain their existing statistics. Existing-file reuse distinguishes
DDS and PNG, including PNG fallback when the preferred container is DDS.

The following alpha-in-PNG and grayscale-roughness rules describe PNG export:

- DDNA normal-gloss exports preserve smoothness in the source PNG alpha channel and mark that slot with `texture_identity = ddna_normal`, `alpha_semantic = smoothness`, and `alpha_channel = a` only when the same source has an exported `ddna_derivations[]` smoothness payload. DDNA sources with `status = missing` keep `texture_identity = ddna_normal` but must not claim `alpha_semantic = smoothness`. A texture is a DDNA normal when a slot with a `*normal_gloss` role reads it and the archive has its alpha mips (`<stem>.dds.a`); its name is not asked, because many of the game's normal maps with smoothness are called `_ddn`.
- Rust also emits derived DDNA roughness PNGs when alpha mips are available. Any texture slot whose role ends in `normal_gloss` with `texture_identity = ddna_normal` is eligible, even when the authored DDNA sampler is not the conventional TexSlot2 field. Derived roughness refs are written to `derived_textures[]` for direct material normal-gloss slots and to per-layer `roughness_texture` for layer-material normal-gloss slots.
- Newer sidecars also emit `ddna_derivations[]` beside direct submaterial textures and inside each layer manifest. These records are diagnostic coverage entries for every eligible DDNA normal-gloss source. Each record carries the DDNA transform contract (`derived_from_texture_identity = ddna_normal`, `derived_from_semantic = smoothness`, `derived_from_channel = a`, `value_transform = sqrt_one_minus`, `value_channel = r`, `packed_texture_format = roughness_grayscale`, packed channel semantics, and alpha channel constants) so even `status = missing` entries describe how the source would have been converted. `status = exported` also includes the derived `export_path` plus mip selection and parse metadata (`requested_mip`, `selected_mip`, `mip_selection`, `alpha_mip_format`, `alpha_mip_layout`, `width`, `height`, `alpha_mip_count`), decoded source smoothness statistics (`smoothness_min`, `smoothness_max`, `smoothness_mean`, byte range 0-255), and derived roughness statistics (`roughness_min`, `roughness_max`, `roughness_mean`, byte range 0-255). `mip_selection = requested` means the requested texture mip had a matching alpha mip; `mip_selection = clamped_to_available_alpha_mip` means the requested mip exceeded available DDNA alpha mips and the exporter used the last available alpha mip. `alpha_mip_format` is one of `bc4_unorm`, `bc4_snorm`, or `r8_unorm`. `alpha_mip_layout` is one of `numbered_sibling`, `headered_tail`, `raw_tail_split`, or `raw_single_payload` and describes how the selected alpha mip was sourced from split CryEngine DDS siblings. `status = missing` includes a structural `reason` when the alpha mips cannot be read. A normal map without alpha mips is no DDNA source and has no record.
- Split DDNA alpha/smoothness mips are decoded according to their alpha tail DDS header when present. Raw `.a` tail payloads without headers are split across the remaining mip levels when their total byte size exactly matches raw `R8_UNORM` or BC4 mip sizes; otherwise they keep the legacy single-payload fallback. Raw alpha sibling payloads are inferred from the current mip dimensions when the byte size unambiguously identifies raw `R8_UNORM`; otherwise BC4 remains the default. DX10 `R8_UNORM` alpha tails and inferred raw R8 siblings are treated as one-byte-per-pixel smoothness.
- Every texture ref whose role ends in `normal_gloss` with `texture_identity = ddna_normal` must have a matching `ddna_derivations[]` record by normalized `source_path`, including identity-only refs whose smoothness payload is missing.
- Derived DDNA roughness references use `export_kind = derived_ddna_alpha`, `derived_from_texture_identity = ddna_normal`, `derived_from_semantic = smoothness`, `derived_from_channel = a`, `value_transform = sqrt_one_minus`, `value_channel = r`, and `packed_texture_format = roughness_grayscale`.
- A derived DDNA roughness reference must match an exported `ddna_derivations[]` record with the same normalized `source_path`; its `export_path` is the derivation `export_path`. Direct submaterial refs live in `derived_textures[]`; layer refs live in the layer's `roughness_texture` object.
- Derived DDNA roughness PNGs are decomposed-friendly grayscale roughness images: RGB all store perceptual roughness (`sqrt(1 - smoothness)`) and alpha is unused (`1.0`). The same data is described by `packed_channel_semantics` and `constant_channel_values` on the texture reference. GLB export may still use glTF metallic-roughness packing internally, but decomposed `*_roughness_TEX*.png` assets are grayscale parameter maps.
- Validation checks exported DDNA source alpha and derived roughness PNGs both by metadata statistics and by per-pixel transform: each roughness RGB value must match `round(sqrt(1 - source_alpha / 255) * 255)`.
- Contract groups may expose paired `*_alpha` inputs next to diffuse-style color sockets. The Blender importer resolves those inputs from the alpha channel of the same source-slot texture automatically.

### Remaining XML-first Expansion Priorities

The exporter-side contract gaps are now mostly closed. The remaining work is primarily broader sampling and evidence collection:

- any additional raw submaterial attrs not yet surfaced in the curated semantic contract, especially rare family-specific fields that matter to reconstruction
- broader sampling of non-texture child blocks beyond the currently preserved payload shapes, including any deeper waveform trees that appear in future fixtures
- broader sampling of referenced layer materials to confirm rarer `Submtl` selector patterns and any layer-only child blocks that do not appear in the current fixtures

## Palette And Livery Rules

- Shared palettes are emitted once in `Packages/<package name>/palettes.json` and referenced everywhere else by `palette_id`.
- A palette's `finish.<channel>` has `specular` (linear RGB) and `glossiness` (the `TintEntry.glossiness` byte as a 0 to 1 fraction; 1 changes nothing). `null` means that the game data has no value: `glass` has no finish. An older exporter wrote `null` or the 0 to 255 byte for `glossiness`; the add-on reads neither as a value and reports each material that reads it (`starbreaker_palette_finish_report` on the package root).
- Material sidecars describe palette routing, but scene instances choose the concrete shared palette.
- `Packages/<package name>/liveries.json` groups entity and material usage by shared palette identity so Blender-side tooling can switch palettes centrally.

## Shader Graphs

With `ExportOptions::shader_graphs` the exporter translates the compiled G-buffer pixel shader of each material to a
shader graph. The add-on makes shared node groups from the graphs. The graph
file format is `docs/shader-graph-contract.md`. The code is
`crates/starbreaker-3d/src/shader_graph/` and the crate
`starbreaker-shadergraph`.

The CLI and the app always set it (WOR-2508; the `--shader-graphs` option is
gone). A material sidecar is shared in `Data/` and always written again
(WOR-2489), and the add-on refuses a material with no `shader_graph` record,
so an export without graphs would strip the records that another package
needs. `false` is for library tests only.

The compiled shaders come from the user's own game data at export time. The
repository has no shader and no game value.

The old `Hair` family gets `hair_lobes` graphs (WOR-1137; the WOR-1068
prototype is now the shipped table `Hair.json`). A `%HAIR_CAP` material uses
the cap pass (`HairPS`), every other material the transparent strand pass
(`HairTransparentPS`); both blend SRC1_ALPHA. The sorted technique's opaque
alpha-tested pass draws the same colour where the alpha reaches the alpha
reference, which the transparent pass's alpha (`saturate(a / alphaRef)`) also
gives 1, so the transparent pass stands for the three passes. Fog, scattering
and instance opacity take the values of every other forward table (no fog,
opacity 1). A material with `SoftIntersection` above 0 reads the frame's depth
and gets the shared missing-data group (`runtime_value`).

### Files

| File | Content |
|---|---|
| `Data/ShaderGraphs/<variant_key>.json` | One graph. All materials with this variant key use it, in all packages of the export root. |
| `Data/ShaderGraphs/index.json` | The exporter's own record of earlier results. Consumers do not read it. |
| `Data/Engine/...png` | An engine texture that a graph reads. It is at the texture's path in the game data, below `Data/`. A 3-D texture is `..._atlas.png`: its slices side by side along U. |
| `Packages/<package name>/shader_graphs.json` | The report of this export. |

### The material record

A submaterial record of a `*.materials.json` sidecar that has a graph gets
the field `shader_graph`. This is the same for the sidecar of a paint's own
material file.

```json
"shader_graph": {
  "variant_key": "<key>",
  "values": {"WearBlendBase": 0.5, "Primary Diff": [1.0, 0.5, 0.0]},
  "textures": {"Primary_Diffuse": "Data/Textures/.../paint_diff_TEX0.png"}
}
```

- `variant_key`: the graph is `Data/ShaderGraphs/<variant_key>.json`.
- `values`: one entry for each `parameter` and `packed_field` input of the
  graph, by the name of the input. A float input has a number. A vector
  input has three numbers; a component that the graph does not read is 0.
- `textures`: one entry for each `texture` and `engine_texture` input of the
  graph, by the name of the input: the path of the image from the export
  root. The value `$RenderToTexture` is not a path: the material's slot is
  the render target of a screen, which the game draws at run time. The
  consumer uses the UI image of each object (its UI binding,
  `generated_image_path`), sRGB with straight alpha. An object with no UI
  image keeps the graph: its render target is the image with all four
  channels 0 (no image; WOR-1416). The game links a UI to a render target
  only through an entity with a UI component (`CRenderToTextureLinks`); an
  object with none gets no image drawn, and the screen shows its glass,
  back colour and reflections with no emission. Evidence: the Clipper's
  `drak_mod_com_wall_component_150_*` "SYSTEM ACCESS" screens, which have no
  UI entity, are dark in `reference/in-game/Clipper/clipper_apis_7.png`.
  The UI that the game shows on a plain mesh's screen (the Clipper's
  `drak_clipper_upper_eng_console`) comes from a separate UI entity mounted
  on it, which has its own binding and image.
- A `palette_entry` input has no value in the record. Entry `1`, `2`, `3` is
  the primary, secondary and tertiary entry of the palette of the scene
  instance (`palette_id`). The shader reads the palette buffer at the layer's
  palette index minus 1, so entry 1 is the first buffer entry. The part
  `decal` (contract version 3) is a decal colour of that palette: entry `1`,
  `2`, `3` is the colour for the red, green and blue channel of a stencil
  texture (`decal.red`, `decal.green`, `decal.blue` of the palette record in
  `palettes.json`).
- A `mesh_attribute` input has no value in the record: it comes from the mesh.
- A record with no `shader_graph` field has no graph. The consumer uses its
  other fields, as before.
- `without_parallax`: only for a material with parallax. It is a second
  record with the same three fields (`variant_key`, `values`, `textures`):
  the graph of the same material with a parallax depth of 0. That graph has
  no parallax search, so it is much smaller. A consumer selects one of the
  two graphs.

```json
"shader_graph": {
  "variant_key": "<key>", "values": {}, "textures": {},
  "without_parallax": {"variant_key": "<other key>", "values": {}, "textures": {}}
}
```

- `slot_defaults` (only for a submaterial that a character's face controls
  edit, `character.controls`): an object keyed by the `texture` input name.
  Each input read from a texture slot that a serialization preset exports,
  and whose engine default is an image, has `{"slot": "TexSlot9", "image":
  "<path from the export root>"}`: the engine default image of the slot. A
  slot whose engine default is not an image is not listed. An
  exported slot with no CHF image reads that image (it is not folded to a
  constant), so a pattern can replace it later; a consumer that takes a
  pattern away puts this image on the slot.

Values of the instance: the record has the values of an object in its first
state. Wear (`Instance Wear`) is 0 and is always an input, so a consumer can
change it. Dirt and damage are 0 and are constants of the graph. The object
tint and the glow of the instance are 0, and the object is not in a fade.

Glow: a material with an emissive colour that is not 0 has the input
`Emission Strength`. Its value is the linear glow of the shader, `400 *
Glow * Glow` for the material attribute `Glow`. It is always an input (also
with the value 0), so a consumer can change it. The `emission` output of the
graph is the colour times this strength.

A packed field value is the number that the shader gets after its unpack: a
byte field as `byte / 255`, a half float as its value. A colour field that
the game stores as a square root has the square root as its value.

### The variant key

Materials with the same key have the same graph. The key is a hash of: the
compiled shader, the values that are constants in the graph (integers that
the shader uses in integer logic, and inputs that are 0 in the material), the
textures that are constants, how each texture image is read, what each pixel
input is, and the versions of the translator.

### Textures

- A texture input names its `encoding`. It comes from the format of the
  source texture file, not from the slot name: `srgb` for an sRGB format,
  `signed` for a signed two-channel normal map, else `linear`.
- A normal map image has the two channels of the game's texture in red and
  green, each as `value * 0.5 + 0.5`. In the game's normal maps the first
  channel is the slope along V and the second is the slope along U. The
  shader's own code exchanges them. The graph has that code, so the consumer
  does not exchange the channels.
- The gloss of a normal map is in the alpha of the normal map image. The
  graph has a second input for it (for example `Primary_Gloss`) with the path
  of the same image.

### When a material has no graph

The export does not stop. The record has no `shader_graph` field, and the
report gives the reason. Reasons are, for example: no binding table for the
shader family, an instruction that the translator does not have, an input
with no value in the material, a texture with no file and no value in the
binding table, a pixel input with no binding.

### Missing data (`missing_data`)

When the reason is data that the game does not have, the record has the field
`missing_data` in place of `shader_graph`, and the consumer gives the material
one shared group (`SB_MissingData`, fixed and visibly synthetic values, not a
family shader). The `cause` is one of:

| `cause` | Meaning |
| --- | --- |
| `texture_file` | A texture file that the material, or the engine default of its slot, names is not in the game data. |
| `layer_file` | A layer file that the material names is not in the game data. |
| `layer` | The shader reads a layer that the material does not have, a layer entry with no file, or a layer whose file has a shader with none of the layer parameters that the shader reads. |
| `per_vertex_value` | The vertex stage computes a value of the material for each vertex and the graph has no per-vertex input for it (also wind bending, which reads the time and the world's wind). |
| `random_value` | The engine gives the value a random number at run time (a TexMod jitter: a new random UV offset each period). |
| `runtime_value` | The engine sets the value at run time from the state of the entity: a screen (DisplayScreen) whose emission is 0 with the material's values, lit by the glow of the instance; or a texture that the engine binds from the scene (the planet's environment probe; a slot whose source is a virtual input such as `$OceanNormalMap`). |
| `engine_slot` | An empty texture slot names an engine slot that only Star Engine has, and no source gives its default texture. |
| `shader_variant` | The shader cache has no compiled pixel shader of the pass for the material's flags. |
| `undefined_value` | With the material's values the shader's math is undefined (it divides by 0, for example Illum `AnimGlowNumFrames = 0`). |

```json
"missing_data": {"cause": "texture_file", "reason": "<the refusal reason>"}
```

The causes, their row counts and owners are in
`docs/retirement/missing-data-register.md`. The report counts these materials
apart (`missing_data`), not as `not_translated`.

### Stencil only (`stencil_only`)

A material whose pass only marks the stencil buffer draws nothing that is
seen (the owner's rule, WOR-1268; WOR-1272). Its record has the field
`stencil_only` in place of `shader_graph`, and the consumer makes it fully
transparent, the same as a `NoDraw` material. The literal graph would be an
opaque black surface.

```json
"stencil_only": {"reason": "<the refusal reason>"}
```

The rule is generic (not one family or material). Both must be true:

- The global script of the shader family (`float Script: STANDARDSGLOBAL
  <string Script = "...">` in the decoded effect source), with the
  material's flags, has the tag `WriteStencilMask`.
- The selected pass is unlit, writes 0 to each value of its render targets,
  and never discards (each root of the translated pass is a constant).

The first case is `ScopePBR` with the flag `%MASK` (`ScopePBRMaskPS`; 42
submaterials in the LIVE data of Dec 2026, census WOR-1132, shader evidence
WOR-1264).

Caveat: the colour write mask of a pass is pipeline state, and the shader
cache does not contain it. That the game writes no colour is the reading of
the `WriteStencilMask` tag and of the zero output, not a proof from the
shader cache.

The report lists these materials apart (`stencil_only`), not as
`not_translated` or `missing_data`.

### Mesh steps (shader-graph contract version 10)

A graph can read the mesh attributes `position_step_x`, `position_step_y`,
`uv_step_x`, `uv_step_y`, `uv2_step_x` and `uv2_step_y` (the screen
derivatives of a frame, `docs/shader-graph-contract.md`, "Mesh steps"). A
`.blend` mesh asset carries them as six point-domain `FLOAT_VECTOR`
attributes (agreed with the add-on in WOR-1221):

| Attribute | Value |
| --- | --- |
| `starbreaker_step_x` | `a`: a unit vector on the tangent plane of the vertex, in the mesh's own axes (object space). |
| `starbreaker_step_y` | `b = a x N` (so `N . (a x b) = -1`, `N` the vertex normal). |
| `starbreaker_uv_step_x`, `starbreaker_uv_step_y` | The change of the first UV set along `a` and along `b`: `(du, dv, 0)`, the game's UV convention (V down, as the graph's `uv`). |
| `starbreaker_uv2_step_x`, `starbreaker_uv2_step_y` | The same for the second UV set. |

- **Which meshes.** Each mesh asset with both UV sets that has a submesh
  whose submaterial a binding table's `mesh_steps` rule names (today:
  `HardSurface` with `%PARALLAX_OCCLUSION_MAPPING`, `%USE_UV2_FOR_MACRO_MAPS`
  and `%MACRO_HEIGHT_MAP`). The writer computes the set from the material
  file of the mesh; a graph that reads a step for a material that the rule
  does not name is refused, so a graph never reads steps that were not
  written. A mesh asset that is reused from an earlier export to the same
  root and lacks the steps is written again.
- **Values.** Each UV set is affine on a triangle, so its gradient there is
  exact; a vertex takes the area-weighted mean of the gradients of its
  triangles, on the plane of its normal (the authored normal, else the
  area-weighted face normal). `a` is the direction of the gradient of the
  first UV set's `u` (any direction on the plane gives the same frame).
- **Handedness is the add-on's job.** The add-on transforms the steps object
  to world (vector), and where `dot(a' x b', Incoming) > 0` negates the three
  `*_step_y` inputs together (mirrored objects, back faces). The exporter
  writes the fixed pair above and does no orientation of its own.
- **No weld.** The values are per vertex (point domain). They are right
  because a game vertex buffer is already split at each UV seam and the
  writer keeps one Blender vertex per game vertex. A tool that welds these
  meshes (merge by distance) averages the gradients across a seam and makes
  them wrong there.
- **A mesh with no second UV set** gets no steps (no value is made up). Its
  graph also reads `uv2`, which such a mesh does not have either, so the
  add-on reads zeros for both, as for any graph that reads `uv2` there. A
  material is shared by all its meshes, so this cannot be a per-material
  `missing_data` cause. Whether a game mesh has such a material and no
  second UV set has not been checked. The `.glb` format does not carry the
  steps.

### UV metric (shader-graph contract version 12)

A graph can read the mesh attributes `uv_pixel_x` and `uv_pixel_y` (the
exact screen derivatives of the first UV set, `docs/shader-graph-contract.md`,
"Pixel derivatives"). The add-on makes them from one point-domain
`FLOAT_VECTOR` attribute:

| Attribute | Value |
| --- | --- |
| `starbreaker_uv_metric` | `(Pu . Pu, Pu . Pv, Pv . Pv)`: `Pu`, `Pv` are the changes of the position for a unit change of `u` and of `v` of the first UV set (the game's convention, V down), in the mesh's own units. |

- **Which meshes.** Each mesh asset with a first UV set and a submesh whose
  submaterial's family table has a `pixel_derivatives` rule (today:
  `HairPBR`, all variants). A graph that reads `uv_pixel_*` for another
  family is refused. A reused mesh asset that lacks the attribute is written
  again. A mesh can have both the mesh steps and the metric.
- **Values.** The UV set is affine on a triangle, so `Pu` and `Pv` are exact
  there (`crates/starbreaker-3d/src/pipeline/blend_assembly/mesh_steps.rs`,
  `vertex_uv_metric`); a vertex takes the area-weighted mean of its
  triangles' metrics. A triangle with no UV area is skipped; a vertex with no
  such triangle gets 0, and the add-on's UV change is 0 there (the hand-made
  level 0).
- **No weld**, as for the mesh steps.

### A layer texture with no file (assumed values)

A layer of a material can have no file in a texture slot that the shader
reads. The game then binds a default texture, and the game data does not say
which one. The binding table can give the four channels for such a slot
(`absent`: `channels`, and the note `assumed`). The graph of the material then
has that value as a constant, and the texture is not an input of the graph.

These values are **assumed**. They are not read from the game. Each note
names the place in the add-on's hand-made shader that does the same thing.
The report counts each material that uses one (`assumed_values`). With no
`absent` value for a slot, a material that reads the slot with no file has no
graph.

### The report

`Packages/<package name>/shader_graphs.json`:

```json
{
  "version": 9,
  "graphs_translated": 21,
  "families": {
    "HardSurface": {
      "materials": 47,
      "translated": 45,
      "variants": 21,
      "from_cache": 0,
      "assumed_values": {"materials": 12, "textures": {"Wear_Detail": 12}},
      "not_translated": {"<reason>": ["<material file>: <submaterial>"]},
      "missing_data": {"<cause>": ["<material file>: <submaterial>"]},
      "stencil_only": ["<material file>: <submaterial>"],
      "without_parallax": {"materials": 30, "variants": 12, "not_translated": {}},
      "runtime_flags_missing": {"<runtime flag>": ["<material file>: <submaterial>"]},
      "graphs": {
        "<variant_key>": {
          "class": "compiled_translation",
          "scalar_nodes": 390, "tidy_nodes": 264, "regions": 9,
          "texture_reads": 7, "volume_textures": 1, "inputs": 26,
          "before_encode": [true, true, true],
          "compared": 40, "set_aside": 0, "worst_error": 0.0002
        }
      }
    }
  }
}
```

- `graphs_translated`: the graph files that this export translated and
  wrote. It is 0 when all results came from the index.
- For each shader family: the number of material records, how many have a
  graph, the number of different variant keys, how many results came from
  the index, and each reason with the materials that have it.
- `assumed_values`: how many of the materials with a graph have an assumed
  value for a layer texture with no file, and for each such texture
  (`<layer>_<texture>`) how many materials. Version 2 of the report added
  this field.
- `graphs` (version 3): each graph file that this export translated and
  wrote. A file from an earlier export is not here. `scalar_nodes` is the
  size of the shader's scalar graph for the variant, `tidy_nodes` the number
  of nodes that the renderer gets from the file. `volume_textures`: 3-D
  textures that the graph reads from an atlas. `before_encode`: for albedo,
  normal and reflectance, true if the graph has the value before the G-buffer
  encode; `null` for a forward pass (version 6), which has no encode.
  `compared`: the pseudo-random inputs on which the file gives the
  numbers of the scalar graph, `worst_error` the largest relative error on
  them. `set_aside`: inputs that do not count, because the shader itself
  gives a value that is not finite there. A file that differs on one input
  is not written: its materials are in `not_translated` with the reason "the
  tidy graph is not equal to the scalar graph".
  `class` (version 7): `compiled_translation`, or `compatibility_prototype`
  for a `hair_lobes` graph of the opt-in old `Hair` prototype. Such a graph's
  proof covers its cut values only: Blender lights them with its own lobes,
  so it is not a translation of the game's picture. The log names how many
  new graphs of a family are compatibility prototypes.

- `without_parallax` (version 4): how many materials with a graph also have
  a graph without parallax, the number of different variant keys of those
  graphs, and each reason with the materials that have parallax and no such
  graph. `variants` of the family does not count these graphs. `graphs` has
  them.
- `runtime_flags_missing` (version 5): for each runtime flag, the materials
  with a graph whose compiled shader does not have the flag, although the
  material wants it (see "Which compiled shader"). Such a graph lacks what
  the flag gives: no `emission` output, or no `discard` output. The table is
  empty when each material got a shader with all its flags.
- `stencil_only` (version 9): the materials whose pass only marks the
  stencil buffer (see "Stencil only"). They count in `materials`, not in
  `translated`.

The same lines go to the log at the information level.

### The index

`Data/ShaderGraphs/index.json` has the result for each material by a hash of
what the result depends on: the material record (texture paths), the
material as its material file gives it (family, flags, values, layers), the
binding table, the versions, and the identity of the shader cache files in
`Data.p4k` (`Engine\ShaderCache_Vulkan.pak` and `Engine\ShaderCache_EXT.pak`:
offset, sizes, CRC and time of each entry). The compiled shader and the pixel
input binding come from those files, so the hash needs no read of the shader
cache. A later export to the same root takes the result from the index if
the graph file and the texture files are still there. It then translates
nothing, and it does not open the shader cache. The exporter opens the
shader cache at the first material that is not in the index. A change to one
of these things gives a new hash, and only that material is translated
again. A new game build with other shader cache files gives each material a
new hash. The hash does not see the code that selects the compiled shader
of a material or binds its pixel inputs. A change to that code gets a new
`SELECT_VERSION` (`crates/starbreaker-3d/src/shader_graph/select.rs`), which
is one of the versions in the hash.

A refusal has no file that a later export can check, and a fix can give a
refused material a graph with no version change. The index thus records the
exporter build that wrote it (`exporter`: the exporter source digest, as in
the build stamp). An index of another build keeps its graphs, but each
refusal in it (of the material, or of its graph without parallax) is
dropped, and the material is translated again (WOR-2429).

Index format 4 invalidates older stored results once. Engine texture paths
now keep one `Data/` root, including source paths that already start there,
and image-size refusals distinguish an existing input from a missing slot.

The exporter makes the graphs of the materials of one sidecar that are not
in the index on all cores (the `--threads` setting). The files and the
records are the same as on one thread.

An export always writes its material sidecars, also with
`--skip-existing-assets` (CLI) and without "Overwrite existing assets" (app).
A sidecar holds the export's shader graph records, so an existing sidecar of
an older export or of one without the shader graph option has the same time
as its `.mtl` but no records, and its materials import as missing data
(WOR-2489). Only meshes, textures and shader graph files
(`ExportedFileKind::may_keep_existing_copy`) keep an existing copy that has
the time of its source.

### Pixel input bindings

A pixel shader does not say what its inputs are (texture coordinate, tangent,
vertex colour). A name such as `TEXCOORD2` is only the label of a link
location. The vertex shader decides it. So the exporter reads the vertex
shaders (`crates/starbreaker-shadergraph/src/vertex.rs`):

1. The candidates are all vertex shaders of the family that give each input
   of the pixel shader (same location and type), with the same value of each
   runtime flag that the two entry points both have. The pair is not unique.
   The generation flags of a candidate are a part of the material's flags
   (the cache keeps for a vertex shader only the flags that it uses), and of
   those candidates only the ones with the most flags count: with the flag
   for vertex colours, the shader that passes the colour counts, and the one
   that writes white does not.
2. Only the vertex shaders of a static mesh are used: the streams
   `POSITION`, `TANGENT`, `BINORMAL`, `TEXCOORD0`, `SECOND_UV` and `COLOR`
   with a position, no texture (also no array of textures or samplers) and
   no storage buffer. A vertex shader with
   no position (the triangle of a full-screen pass) draws no mesh.
3. The exporter runs each one on four probe vertices with known streams (the
   tangent frame packed as the mesh stores it). The object matrix and the
   texture matrix of the material are the identity. Each output scalar that
   is equal to a probe value on all probes gets its name: a component of
   `uv`, `uv2`, `tangent`, `bitangent`, `normal`, `position`, `color` or
   `color_alpha`. A scalar that is the same on all probes is a constant,
   except a mesh value times a product of uniforms: the probe gives each
   uniform 0, which is not the material's value, so that scalar is the mesh
   value times the product for the material. A
   scalar that is the length of the position is the distance from the
   camera: the `view` input `view_distance` of the graph. A scalar that is
   `0.5 * x + 0.5 * w` or `-0.5 * y + 0.5 * w` of the clip-space position
   that the shader writes is an axis of the position on the screen: the
   `view` input `screen_position`. A scalar that is the clip-space `w` that
   the shader writes (the same value, not a constant) is the depth: the
   `view` input `view_depth`. A scalar that is the dot product of the
   tangent, the bitangent or the normal with the vector from the point to
   the camera is the `view` input `view_tangent`. A scalar that only
   multiplies constants and uniforms is one number for each material, from
   the values that the binding table gives the uniforms.
4. All candidates must agree. If they do not, or if there is none, the
   material has no graph, and the report gives the reason. Two derived
   values agree if they are the same instance value (`vertex_instance`,
   below) or both no instance value. A derived value that is an instance
   value in one candidate and not in another does not agree, also if more
   candidates have one of the two (WOR-961). An integer output is named by
   its signed value.

An input with no name has no binding: the handedness sign of the tangent
frame, and a value that the vertex shader derives (for example the position
on the screen). A material whose graph reads such an input has no graph. One
exception is in the binding table: `vertex_instance` names a member of the
instance data in the vertex shader. A derived value that is made from that
member is the instance value of that name (`instance_floats`).
`uniform_sources` gives a uniform of the pixel shader a source of this list
(for example a mesh attribute), with a note that starts with "assumed".

The binding is part of the variant key. The index hash has the shader cache
files that give it.

Limit: the probe does not move the UV. A material with a texture matrix that
is not the identity gets the UV of the mesh in the graph.

### Which compiled shader

The game has many compiled shaders for one entry point. The exporter selects
one with the flags of the material:

- The generation flags (`StringGenMask` of the material) must be equal, for
  the flags that are in the cache key of a pixel shader. The engine keeps in
  a key only the flags that the code of the shader uses: a flag that selects
  only the passes of the technique (UIMesh `%DEPTHPASS`, in no cache entry),
  or that only the vertex shader uses (HologramCIG `%EQUALIZER`), is not in
  the key of the pixel shader. The exporter leaves out the flags that no
  cached pixel shader of the family has. A flag of another pixel entry point
  stays, so the material is refused (see the forward pass below). The vertex
  shader is selected with all the flags of the material.
- The runtime flags are the flags of an object in the surface pass. The
  binding table names them (`runtime_flags`). A material with an alpha test
  also has the flag `alpha_test_flag`: that shader discards the pixels below
  the limit, and the graph has a `discard` output. The exporter takes the
  shader with the nearest runtime flags. The shader cache has only the
  combinations that the game used, so the nearest shader can lack a wanted
  flag. The report names each such material (`runtime_flags_missing`).
- Some generation flags take the surface pass out of the technique of the
  shader. Examples: `HairPBR` with `%HAIR_CAP` (the scalp) and `Eye` with
  `%EYE_SPECULAR_OVERLAY` or `%EYE_AO_OVERLAY` (the wet and shadow layers
  of the eye). The game draws such a material only in its forward pass,
  blended over the surface behind it. The binding table names that pass for
  the flag (`forward` with a `flag` in a G-buffer family), and the graph is
  the one of the forward pass (see the shader graph contract, "Flag-selected
  forward passes"). A flag with no such pass in the table has no graph: the
  reason in the report names the pixel shaders that the cache has with its
  flags (for example `HairPS`, `EyePS`).

### The binding table

The compiled shader gives the bit layout of its packed parameter words. It
does not say which material attribute the game puts into each field. That
rule is a data file for each shader family:
`crates/starbreaker-shadergraph/data/<family>.json`. It has format rules
only (which attribute, which bits, which encoding, which texture slot). It
has no value of a material. A field that the shader reads and the table does
not have is refused by name, so a table that does not fit a new game build
gives a reason in the report and not a wrong value.

Other fields of the table:

- `runtime_flags`, `alpha_test_flag`: see "Which compiled shader".
- `material_attributes`: a leaf of the shader that is an attribute of the
  material itself (for example the emissive colour, the glow, the alpha test
  limit), with its encoding and, for a value that a consumer controls, the
  name of the graph input.
- `parallax_scale`: the public parameter that is the depth of the parallax.
  See `without_parallax` in "The material record".
- `material_textures` and `layer_textures`: the texture slot of each texture,
  and the assumed value for a slot with no file (`absent`).
- `layer_array` and `layer_names`: a material block that holds its layers as
  an array (`LayerBlend_V2`: `layerDefinition[8]`). Element `k` is the layer
  `layer_names[k]` of the material file.
- `material_words`: the fields of a word of the material itself (not of a
  layer), with the same field rules as `layer_words`. The sources are
  `param.<public parameter>`, `material.<attribute>` (0 if the material file
  does not have it) and `virtual.<virtual input>` (1 if a texture slot of
  the material names it). A field can have a `constant` in place of its
  sources, or a value for a source that the material does not have
  (`if_missing`); each has a note that starts with "assumed".
- `parameter_names`: a member of the material block that a public parameter
  with another name fills.
- `texture_ids` and `texture_arrays`: a shader that reads its layer images
  from image arrays that the game makes at run time. `texture_ids` names
  the layer of each word of array indices; `texture_arrays` names the layer
  texture of each array. See "Image arrays" in
  `docs/shader-graph-contract.md`.
- `divide` on a `material_attributes` rule or a word field: the value is
  divided by this number after the encode (the `.mtl` stores `Shininess`
  from 0 to 255, the shader reads 0 to 1).
- A leaf `size(<image>).x` or `.y`: the width or height of level 0 of the
  exported file of that texture. It has a value only when the material has
  the file.
- `screen_derivative`: one assumed value for each screen derivative of the
  shader (Blender has none), with a note that starts with "assumed". With no
  rule, a derivative that is not for a texture read is refused.
- `pixel_derivatives`: the screen derivatives of the first UV set are exact,
  per pixel (`uv_pixel_x`, `uv_pixel_y`), with why. The writer adds the UV
  metric to the family's meshes (see "UV metric").
- `needs_emission`: a G-buffer family whose surface must emit (a screen),
  with why. A material whose emission is 0 with its own values has no
  graph, and the add-on keeps its hand-made shader. See `DisplayScreen` in
  `docs/shader-graph-contract.md`.
- `dither_textures`: a texture that the shader reads with a texel fetch for
  each pixel as a noise value. The read is the `view` input `view_dither`.
  Each has a note that starts with "assumed".

## Path Rules

- Source game paths are normalized to forward slashes and kept beneath canonical `Data/...` paths rooted at the export directory.
- Case is canonicalized from the actual P4k entry when possible so `Objects` and `objects` do not create duplicate export trees.
- Canonical textures preserve the original game-relative location whenever a direct source texture exists.
- Generated mesh and sidecar paths remain stable for the same source geometry or material path.

## Animation Records

Default-pose GLB exports bake only the selected clip's keyed components at
their final sample. An unkeyed rotation or position keeps its bind value;
entirely unkeyed bones remain at bind locally. Cached world transforms are
recomputed through the hierarchy, while inverse-bind transforms remain intact.
The bake uses the skeleton's native CryEngine Y-up basis (quaternions reordered
from `xyzw` to `wxyz`, positions unchanged), before normal glTF emission and its
`CryEngine_Z_up` wrapper. The per-sample Blender Z-up conversion below belongs
only to animation sidecars and is unchanged by default-pose baking. Decomposed
viewer exports default to bind pose with sidecars rather than a baked pose.

Only the root entity carries animations: `root_entity.animations` is an
optional array holding every discoverable clip for the root skeleton and the
attached children's skeletons and controller-bearing interior rigs (`decomposed.rs`). Shared rigs merge by clip name.
Child controllers and independent vehicle loadout rigs use their own clip IDs.
Animations are discovered by:

1. Locating the skeleton's `.chrparams` CryXmlB file (derived by swapping extension from `.chr`)
2. Parsing the animation map and `$TracksDatabase` reference (usually a `.dba` file).
   `#filepath` is a running directive: each event resolves under the `#filepath`
   in effect where it is declared (a file may declare several), directive names
   are case-insensitive, and the prefix is always joined to the event's path by
   exactly one separator (an empty `#filepath` leaves the path as given).
3. Pairing every event with the CAF its resolved path names
   (`animation/matching.rs`): the entry of that name in the tracks database that
   the rig's file declares — entry `i` of the database's metadata owns key block
   `i` — or else the loose `.caf` file at that path, or else the entry in the
   tracks database that the game's own index names for the CAF
   (`Animations/Animations.img`, `animation/caf_index.rs`). That is how a part's
   event finds a CAF that only the ship's rig file declares the database of. The
   index names one database for a CAF, and the client plays it from that one,
   whichever rig file declared it (StarCitizen.exe 4.10.201.48085 sub_146a420b0,
   sub_1469fa090 and sub_1469d7840). Nothing else decides the pairing: not the
   bones a block animates, not the words in a name. An event whose CAF is stored
   in none of these places gets no clip. For the root rig, database entries that
   no event names follow under their database path as the clip name, but not one
   that is a part's clip already, unless the vehicle's own controller plays it. A
   key block that cannot be decoded yields no clip and leaves a gap: the blocks
   after it keep their index and so their own metadata entry. A CAF or database
   that is stored but cannot be read or decoded is logged as a warning and costs
   only its own events.

The default-pose bake resolves its event by the same rule (`clips_for_caf_path`),
loose CAFs included.

A clip merged by name across rigs carries every contributor's bones, each tagged
with its `source_skeleton_path`. In the game each rig plays its own animation of
that name, so the clip keeps every contributing animation apart
(`animation/rig_sources.rs`):

- `sources` — the timing and anchor of every contributing animation, in merge
  order: `{skeleton_path, fps, frame_count, start_rotation?, start_position?}`,
  the values of that animation's own clip (keys absent there are absent here).
  Records equal in every field are one record, so an animation reached through
  several entities is listed once. A record identifies a rig's rate, length and
  start pose, not a key block: two animations of one rig that agree on all of
  them share a record. A rig that contributes no channel has none, and every
  record is named by at least one channel.
  `skeleton_path` is the rig the animation was read for; a channel re-stamped to
  the geometry that owns its node keeps its `source`.
- Every channel (each variant of a variant array included) carries `source`, the
  index of its animation in `sources`. Its key times are frames at that
  animation's `fps`, within `0..=frame_count` of that record.
- A bone's entry is one channel or a flat array of variants. A contributor that
  brings an array joins it variant by variant; an array never holds an array.
- The clip-level `fps` / `start_rotation` / `start_position` stay the first
  contributor's. `fragments` retains every distinct authored option. The clip-level `frame_count` is the longest
  contributor's duration in frames at the clip-level `fps` (rounded up). A
  contributor whose rate cannot be related to the clip's (one of the two is
  missing) is logged and does not extend the clip.

A consumer times and anchors a channel by its `sources` record: played forward
every animation starts with the clip and a shorter one holds its last key;
played backward (a fragment with `speed: -1`) every animation starts at its own
end. The Blender addon does not read `sources` yet and still uses the clip-level
values. Clips that were not built by this merge (the player's) have no
`sources`; their clip-level values apply to every
channel.

In an export with a Mannequin controller, a DBA-backed wildcard rule can
supply an animation the ADB requests by filename stem. The rig's rule must
cover that CAF path, and the name must identify a single CAF. Explicit event
names keep their declared paths, including explicit aliases of the same CAF.

Known gaps of the pairing (flagged, not worked around):

- Twelve tracks databases of 4.10.2 are declared by no rig file, so the client
  never loads them. An event whose CAF the index places in one (some 40, of
  weapons, power plants and fridges) still gets its clip.
- Only the last `$TracksDatabase` of a chrparams is read. The events stored in
  the others are found by the index, their entries that no event names are not.
- A wildcard rule finds only CAFs of the rig's own database. Three rigs of
  4.10.2 have such rules for CAFs of another database and no events.
- The Blender addon ignores `sources`: it times every channel by the clip-level
  `fps` / `frame_count` and anchors it on the clip-level start pose.
- The Blender addon ignores `receiver_entities` and `receiver_port_paths`: a clip can move parts that it is not for,
  so mounts with the same mesh can animate together.
- A loose CAF holding several key blocks yields one clip per block, all under
  the event's name, so they merge into one clip. Which block the engine plays
  is not known.
- Event names are compared case-sensitively and the first declaration of a name
  wins. Seven chrparams in 4.10.2 declare names differing only in case (a
  consumer with case-insensitive names collapses them), and 45 declare the same
  name more than once (`animation_paths` keeps every path, the export uses the
  first).

When there is no root skeleton (socpak interior exports), child clips are
keyed per entity type so identically-named clips on different entities (every
door's `door_open`) stay separate, and each such clip gains a human-readable
`display_name`.

Child `SAnimationControllerParams` are resolved before merging. Their IDs use
`item_<first 16 SHA-256 bytes in hex>__<clip>` from lowercase owner plus normalized
rig path, preserving sidecar names within ustar limits. Fragment animation IDs use
the same namespace, and the sidecar carries `owner_entity`; `display_name` remains
human-readable. This prevents a child's `door_open` from selecting an unrelated
root animation. A clip with an `owner_entity` is one for that owner's rigs (for
those at its `receiver_port_paths` when it has them), not for another item's
whose nodes have the same names. A clip without one is ordered by the vehicle
and is for every part whose nodes it keys, unless it has `receiver_entities`:
then no rig of the vehicle's hull or landing gear has an animation of that
name, and it is for the parts listed there, which have one (a dashboard's
clip). Interior controllers come from entity-class identity where
available (a `.soc` entity's `EntityClassGUID`, kept when the entity authors
inline geometry; the first class-spawned placement of a geometry supplies it
when the geometry also appears as raw `IncludedObjects`), otherwise an exact
DataCore geometry-path relationship; conflicting controller definitions are
left unresolved. Interior clips are keyed per geometry, so every placement of
that geometry (each a rig of its own) shares them; their owner is the geometry's
path, as in the placements' `cgf_path`.

A controller-less vehicle loadout rig's independent clips use its full
`children[].port_path` in the namespace hash, so two mounts of the same item
receive distinct clips. The optional `receiver_port_paths` in the index and
sidecar lists the receiving instances. For items attached directly to the
vehicle, states driven by a Parent modifier or a Sibling modifier by item type
keep the shared ID for the clips their entry actions play. These are the clips
named by a sequencer skeleton task or by an animation joint control whose
variable the state sets. The item's other clips keep their port namespace.
Rigs registered in an `ItemPort` scope share clip names within their attach host.
Two hosts on different ports use distinct namespaces, even when they share a class.
The label identifies the rig, action and port. Hull geometry, the gear in the
vehicle's `landingSystem` and dashboards assigned a controller scope by their seat
retain shared clip IDs. The client
installs gear scopes on the vehicle controller and listens for item-port scope changes
(StarCitizen.exe 4.10.201.48085 sub_145603fd0 and sub_142945aa0). A dashboard's seat
supplies its ADB and scope, and the vehicle's item-port controls identify the dashboard it drives.
Both catalogue and export use the same discovery and naming rule.

Decomposed GLB interiors preserve the NMC hierarchy
for the animated CGA category, leaving those vertices unbaked so transforms
apply once; static CGF interiors retain the flat-mesh path.

**Animation Clip Structure:**

Each animation clip object (`animation/serialise.rs`, `clip_to_json`) contains:

- `name` — animation identifier (e.g., `lg_deploy_l`, `lg_retract`, derived from .chrparams event name)
- `fps` — playback frame rate (integer, typically 30)
- `frame_count` — the last keyframe time across all channels, rounded up (not a count of samples)
- `bones` — map of bone keys to channel objects (see Bone Identification)
- `owner_entity`, `receiver_entities`, `receiver_port_paths` — optional: what the clip is for (see above).
  `owner_entity` (a string) is the item whose controller plays it; `receiver_entities` (strings of the same kind)
  the parts that a clip without an owner is for, when it is not for every part; `receiver_port_paths` (each a
  `port_path`) the mounts that it is for. The scene's `animations` entry has the same fields.
- `start_rotation` / `start_position` — optional DBA-metadata clip start pose
  (`[w, x, y, z]` and `[x, y, z]`, in the same Blender convention as the
  samples). The addon uses it as the anchor for
  `result = bind ⋅ (start⁻¹ ⋅ sample)`; CAF clips omit both and the addon
  anchors on the first sample.
- `fragments` — optional Mannequin ADB fragment metadata for clips reached from the owning entity's `SAnimationControllerParams` (`animation/mannequin.rs`): `fragment`, `guid`, `tags`, `frag_tags`, `blend_out_duration`, `option_weight`, `scopes`, `when_tags`, `animations` (each with `name`, `blend` timings, and optional `flags` / `speed`), and optional `procedurals`.
  - `scopes` — the controller scopes in which this option plays. A fragment is installed on every scope its controller names for it, and each chooses its own option among those with the same `frag_tags`: the one whose `tags` are all among the scope's (`ScopeDefs`) and the entity's (`SAnimationControllerParams.Tags`), the most specific first. Options with disjoint scopes play **together** (a ship's gear legs and its hull doors); options that share a scope are alternatives (by `option_weight`). Where no option matches, those that want a tag that no scope has are all listed (the running game sets it). An empty list: no scope chooses the option, it never plays on this entity. Names are compared without regard to case and written as the controller's fragment list has them. The field is absent when the controller does not name the fragment.
  - `when_tags` — present on an option for a state of the running game (a weapon's fire mode, a damaged part): the tags it wants that neither its scopes nor the entity have. By default its `scopes` choose another option; once the game sets all of these tags they choose this one instead.
  - `contexts` — the characters those scopes animate, present when the entity has children that its controller animates as characters of their own (landing gear legs, `children[].scope_context`): their contexts, and `Self` for the entity itself and every other child. The option's clips move only those: a hull and a leg may each have another clip under one name, or play the same one in opposite directions. Absent: every rig that binds the clip.
  - `procedurals[]` — `type`, `time` (seconds from the start of the fragment: the sum of the `ExitTime`s before it in its layer), `end` (when the next one of its layer starts, which ends it, a sound too; an entry without a `type` does nothing else; absent for the last of a layer) and `params` (the authored strings). The `StartTrigger`s of the types `Audio` and `PlaySound` are sounds the fragment plays at that time at the joint `AttachmentJoint` (the entity itself when that is empty); they are listed in `audio.json` like any other trigger of the package, except those of an option with an empty `scopes`.

The optional `root_entity.fragments` array holds options with an `Audio` or `PlaySound` procedural and an explicitly
empty `animations` array. Empty animation names are omitted from this array. Entries use the same fragment fields. An item controller's option also has
`owner_entity`, with the same identity as the item's scene instance. An option with a named animation stays tied to
that animation even when its clip is unavailable. The audio pass reads triggers from these options and from the clip
sidecars.

**Bone Channel Structure:**

Each bone channel contains:

- `rotation` — array of `[w, x, y, z]` quaternions (Blender wxyz convention after axis conversion) per keyframe
- `rotation_time` — array of source frame times parallel to `rotation`; if omitted, consumers should fall back to array indices
- `position` — array of `[x, y, z]` position vectors (Blender Z-up convention) per keyframe
- `position_time` — array of source frame times parallel to `position`; if omitted, consumers should fall back to array indices
- `has_rotation` / `has_position` — boolean flags indicating which channels are actually animated
- `source_skeleton_path` and, when the hash resolves to a skeleton node,
  `source_node_name` — the rig the channel was extracted from
- `blend_mode` — optional `"additive"` or `"override"`, from
  `classify_bone_blend_modes` (override when the bone's bind position lies
  outside the bounding box of its position samples). Bones without it default
  to additive.

**Bone Identification:**

Bone keys are always the bone's CRC32 hash as an uppercase hex string with a
`0x` prefix and no zero padding (`format!("0x{:X}")`, e.g. `"0xC1571A1A"`).
Names are never used as keys; `source_node_name` carries the resolved name.
When two channels in one clip share a hash, the key's value is an **array** of
channel objects instead of a single object; consumers must accept both shapes.

**Serialization Format:**

The inline `root_entity.animations` array in `scene.json` carries
lightweight **index records**: each clip with its `bones` map removed and a
`sidecar` field added (`split_clip_for_sidecar`). `sidecar` is a path
relative to the package directory (e.g. `animations/lg_deploy_l.json`). The
full clip, including `bones`, lives in that companion file at
`Packages/<package name>/animations/<sanitized-clip-name>.json`.

This split keeps `scene.json` small and lets the Blender addon load animation
keyframe data lazily — only when the user actually applies a clip. The sidecar
filename is derived from the clip name with characters outside
`[A-Za-z0-9_.-]` replaced by `_`; collisions are disambiguated with a numeric
suffix (`_2`, `_3`, …).

For shared skeletons or components, all clips are listed and the
Blender addon filters by context.

**Example:**

`scene.json` (index record only):

```json
{
  "name": "lg_deploy_l",
  "fps": 30,
  "frame_count": 120,
  "sidecar": "animations/lg_deploy_l.json",
  "fragments": [
    {
      "fragment": "Landing_Gear",
      "frag_tags": ["Deploy"],
      "tags": ["Landing_Gear"],
      "scopes": ["LandingGearFront", "LandingGearLeft", "LandingGearRight"],
      "animations": [{"name": "landing_gear_extend", "flags": "ForceSkelUpdate"}]
    }
  ]
}
```

`Packages/<package name>/animations/lg_deploy_l.json` (sidecar body):

```json
{
  "name": "lg_deploy_l",
  "fps": 30,
  "frame_count": 120,
  "bones": {
    "0xC1571A1A": {
      "has_rotation": true,
      "has_position": true,
      "rotation": [
        [0.707, 0.0, 0.0, 0.707],
        [0.708, 0.0, 0.0, 0.705]
      ],
      "rotation_time": [0.0, 5.0],
      "position": [
        [0.0, 0.0, 0.0],
        [0.1, 0.0, -0.05]
      ],
      "position_time": [0.0, 5.0]
    }
  },
  "fragments": [
    {
      "fragment": "Landing_Gear",
      "frag_tags": ["Deploy"],
      "tags": ["Landing_Gear"],
      "scopes": ["LandingGearFront", "LandingGearLeft", "LandingGearRight"],
      "animations": [{"name": "landing_gear_extend", "flags": "ForceSkelUpdate"}]
    }
  ]
}
```

**Import Modes (Blender Addon):**

The Blender addon provides four playback modes per animation:

- **None** — leave skeleton bones in bind pose, do not apply animation
- **Snap to First Frame** — apply rotation and position from keyframe 0 only
- **Snap to Last Frame** — apply rotation and position from the literal final keyframe, except source-tagged cyclic transition clips (for example Mannequin Open/Close clips whose first/final samples return to the same state) use the timed transition pose selected from the exported source samples
- **Insert as Action** — create a Blender Action with per-bone f-curve channels for full timeline playback

**Compatibility:**

- Sidecars generated without animations (older exports) simply omit the `animations` array; the Blender addon gracefully skips animation UI if absent.
- Future exports may extend this format with additional fields such as per-bone rotation/position masks, compression metadata, or event markers. Importers should safely ignore unknown fields.

## UI Bindings

Ship screen textures are rendered at export time by the `starbreaker-ui`
crate and written into the shared `Data/UI/Generated/` tree. Each
`children[]` entry and each interior placement (`interiors[].placements[]`)
carries a `ui_bindings` array that records the provenance and output location
of every resolved screen for that entity. The root entity carries none.

### `UiBinding` shape

The struct is `UiBinding` in `crates/starbreaker-3d/src/types.rs`; the JSON is
written by `ui_binding_json` in `decomposed.rs`. Every field below is always
present (optional values serialize as `null`). The struct's
`canvas_widget_canvas_path`, `canvas_widget_url_postfix`,
`canvas_widget_url_optional`, and `canvas_variable_binding` are internal and
not serialized.

| Field | Type | Description |
|---|---|---|
| `binding_kind` | string | Screen category: `"mfd"`, `"radar"`, or `"physical"` (annunciators, doors, gauges, …). |
| `source_entity_name` | string | Entity that contributed the binding. |
| `helper_name` | string or null | Named helper on the seat/dashboard that places this screen (e.g. `Screen_Annunciator_L`). The same name appears as the Blender mesh name. |
| `default_view` | string or null | The resolved default view name. |
| `default_state_is_off` | bool | `true` when the authored default view had no concrete content (null/zero or shell canvas). The exporter still renders an "on" image from the first concrete view; consumers can use the flag to start the screen off (the addon stores it on the object). |
| `default_state_name` | string or null | Authored default state name. |
| `default_light_color` | `[u8; 4]` or null | Authored default light colour (RGBA). |
| `default_light_intensity_milli` | u16 or null | Authored default light intensity × 1000. |
| `canvas_guid` | string or null | DataCore GUID of the BuildingBlocks canvas record (for MFDs, the frame canvas). |
| `canvas_record_name` / `canvas_record_path` | string or null | DataCore name / path of that canvas record. |
| `content_canvas_guid` | string or null | GUID of the per-helper content canvas resolved from the parent vehicle's `SCItemUIView_DashboardCanvasDef`. Rendering prefers it over `canvas_guid`, except for MFDs with a distinct frame canvas, which render the frame. |
| `content_canvas_record_name` | string or null | DataCore name of the content canvas record. |
| `dashboard_view_index` / `dashboard_screen_slot` | u32 or null | `View[]` index and `screens[]` slot in the dashboard canvas def that supplied `content_canvas_guid`. |
| `screen_name_loc_key` | string or null | Localization key for the MFD screen name from the resolved `SMFDView.name` (e.g. `@ui_MFD_View_TargetStatus`), injected into the frame canvas's `text_ScreenName` footer. `null` for non-MFD bindings. |
| `transit_location_loc_key` | string or null | Localization key of the transit location a lift-call console serves (nearest `SCTransitDestination`). It sets the console's floor-name heading and is part of the render identity. |
| `mfd_background_enabled` | bool or null | For `mfd` bindings: the seat dashboard's `SMFD.backgroundEnabled` for this screen (`SCItemSeatDashboardParams.MFDParams.MFDs[]`, matched by `helper_name`). The engine pushes it as the MFD namespace boolean that gates the content view's body background; `false` (the 400i holographic pilot MFDs) renders the UI without that backplate. Part of the render identity. `null` when no dashboard entry names the screen (WOR-2158). |
| `mfd_holographic` | bool or null | For `mfd` bindings: the screen item's `ItemDashboardScreenMFDParams.isHolographic`. The engine pushes it as the MFD boolean `holographicMFD`, which gates the content view's full-frame grounding fill (`Background` colour at 0.1 alpha): `true` (the 400i holographic MFDs) keeps it, `false` (physical `Vehicle_Screen_MFD` screens) hides it. Part of the render identity. `null` when the item has no MFD params (WOR-2169). |
| `owner_source_file` | string or null | Host SWF path of the owning UI component. |
| `owner_visibility_tags` | array of strings | `Tag.tagName`s of the owning entity's `UIOwnerEntityComponentParams.visibiltyTags` (DataCore spelling), in authored order; `[]` when it has none. Checked in the game (WOR-2191): the UI of a `Vehicle`-tagged owner (the Gladius flight HUD on `hud_plane`) shows only in the seated pilot view and is hidden in free cam, while untagged owners (radar hologram, MFDs) stay. A consumer that matches a free-cam capture hides `Vehicle`-tagged UI; a seated-pilot render keeps it. Not part of the render identity. Older exports lack the key: read it as `[]`. |
| `owner_brand_style` | string or null | `BuildingBlocks_Style` record name (lowercased, e.g. `s_rsi_hud_2025`) of the seat dashboard that names this screen's canvas (`PhysicalScreenParams`, MFD views): its manufacturer's `SCItemManufacturer.BuildingBlocksStyle`. It can differ from the ship's (the RSI Apollo is `RSI`, its dashboard `RSI_2025`). The canvas and every canvas nested in it pick their brand entry by it. Part of the render identity; `starbreaker ui render` reads it back. `null` when the screen's own data names the canvas. Older exports lack the key: read it as `null` (WOR-2228). |
| `runtime_image_source` | string or null | Runtime image source, when authored. |
| `generated_image_path` | string or null | Export-root-relative path of the generated PNG (see below). `null` when rendering failed. |
| `generated_context_manifest_path` | string or null | Path of the `scene.json` that owns the binding. |
| `generated_resolved_source_path` | string or null | Source the render resolved: `runtime_image_source`, else the widget canvas path, else `canvas_record_path`, else `"unknown"`. |
| `generated_backend` | string or null | Rendering backend; always `"starbreaker-ui"` when an image was produced. |
| `generated_provenance` | string or null | A JSON object **encoded as a string**: `resolved_canvas_ids`, `resolved_canvas_names`, `selected_style_source`, `selected_swf_source`, `render_backend`, `fallback_counters`, `unresolved_references`, `confidence`. |
| `generated_confidence` | u8 or null | 0–100 score of how completely the binding resolved (content canvas, image source, record name, helper name). |
| `ui_screen_aspect_w_over_h` | f32 or null | Physical aspect (width / height) of the screen mesh's render-target faces (`ui_pipeline/screen_aspect.rs`). It drives the render proportions of physical and radar screens; `null` when the mesh can't be measured. |
| `source_item_type` | string or null | Item type (`SAttachableComponentParams.AttachDef.Type`) of the entity whose UI component this is: `Display` for display items (vehicle MFDs and physical screens, HUD projectors, radar displays, signage screens such as `SCItemDisplayScreen`), `ControlPanel` for door and light panels, `Usable`, and so on. On an interior placement with an inline `.soc` canvas it is the placement's entity class's type (the inline canvas replaces the content, not the entity). `null` when that entity is not an attachable item (transit panels) or its record is unresolved. It tells an operating panel from a display without names; `binding_kind` alone cannot (a `physical` binding may be a door pad or a cockpit gauge), and neither can the carrying entity (a geometry-less child's binding is carried by its parent). Not part of the render identity. |
| `source_owner_resolved` | bool | Whether that entity was resolved to its DataCore record. `false` (an inline-canvas placement with no entity class) means `source_item_type` is unknown, as opposed to `null` for a resolved owner that is not an attachable item. |
| `source_kiosk_interaction` | bool | Whether that entity has a `KioskInteractionEntityComponentParams` component: the player operates its UI (door and light panels, transit panels, ship-selector and freight kiosks), unlike a display that is only shown (vehicle MFDs and physical screens, HUD projectors, signage screens). It separates an operated `Display` item (a kiosk) from a shown one. |
| `interaction_distance` | number or null | How far the player may stand from the UI owner's screen and still operate it, in metres: `UIRenderToTextureEntityComponentParams.interactionDistance` of that entity (most door pads 2; the Starlifter's ramp and front-hatch pads, which sit on the outside of the closed door several metres above the ground, 15). `null` when the owner has no render-to-texture UI or is unresolved. Not part of the render identity. |
| `ui_texture_aspect_w_over_h` | f32 or null | Aspect (width / height) at which the render target lands undistorted on the entity's display faces, measured in TEXTURE space on its `$RenderToTexture` faces: the length of ∂P/∂u over that of ∂P/∂v, area-weighted (`screen_aspect::render_target_texture_aspect`). Measured for interior placements of operating panels (door, light and transit panels, kiosks). When set, the render takes this aspect with the authored canvas's pixel area (`aspectOverrides*` canvases reflow; a 16:9 door canvas on a 9:16 pad renders 1080 × 1920) and it takes precedence over `ui_screen_aspect_w_over_h`. Part of the render identity. |
| `user_variables` | array | The UI owner's user variables (`UserVariablesComponentParams`: `bools`, `ints`, `floats`, `strings`, `locStrings`, in that order), with the placement's `.soc` instance values (`EntityComponentUserVariables`, by array and `__index`) applied: `{"name", "value": {"type": "bool"\|"int"\|"float"\|"string"\|"loc", "value"}}`. Written for an operating panel (a `physical` binding of a resolved owner that is not a `Display` item, or is one with `source_kiosk_interaction`); the render pins each by name (a `loc` value localized). A C2 door pad hides its lock, sensor and light controls this way. Part of the render identity. |
| `state_types` | array | The UI owner's interaction state machine (`SInteractionStateMachineParams` state types bound by state): `{"name", "states", "default_state", "transitions", "linked"}` (`default_state`: the type's `DefaultState`, else its first state). Cache format 39: `transitions` — the owner's own interactions that set a state of this type, `[{"from", "interaction", "state"}]` (`States[].Interactions[]`: the shared interaction's `Name` → its `NextState`, authored from the state `from`; a transition authored from every state of the type other than its target is listed once with `from: null` — from its target it changes nothing — and any other once per source state; order of first appearance); `linked` — a linked entity's state tags that set a state of this type, `[{"tag", "state"}]` (`SLinkedInteractionStateChangedStateModifier.onChangeStateTagStates[]`, one entry per tag; `tag` the full tag name, or the tag's id when the tag database does not name it). The C2 light panel's `LightSwitchState`: transitions (each `from: null`) `LightsOn` → `LightSwitchOn`, `LightsOff` → `LightSwitchOff`, `LightsLow` → `LightSwitchLow`, `LightsAlarm` → `LightSwitchAlarm`, linked `/State/LightSwitch/Default` → `LightSwitchOn` … `/State/LightSwitch/Emergency` → `LightSwitchAlarm`; its `LightState`: no transitions, linked `/State/LightGroup/Default` → `LightsOn`, `/State/LightGroup/Off` → `LightsOff`, `/State/LightGroup/Auxiliary` → `LightsLow`, `/State/LightGroup/Emergency` → `LightsAlarm`. Every render pins `state.<name>.<state>` for every type (each in its default state, those a state render names in that state). Operating panels only. |
| `state_images` | array | Renders of the owner's other states the canvas binds (a `state.<type>.` path in the canvas or a canvas it embeds), one state type away from the default: `{"state_type", "state", "states", "generated_image_path"}`. A render identical to the default is not written. A door pad carries `DoorOpenState` `DoorOpened` / `DoorOpening` / `DoorClosing`, `DoorLockState` `DoorLocked`, `PowerState` `PowerLow` / `PowerLost`, `OverrideableState` `CanOverride` when they differ. Cache format 39: `states` lists every pinned state, `[{"state_type", "state"}]` (one entry for these single-state renders); after the singles come the **combined** renders, `{"states": [two pins], "generated_image_path"}` without `state_type` / `state`: every pair of one non-default state of each of two different state types the canvas binds, written only when the image differs from the default and from every single-state image (file stem: the single stem with a second `__<type>_<state>`, types in state-machine order). Pairs the canvas cannot tell apart — the same states except for states of a type whose own `state.<type>.<state>` path the canvas does not read (each only turns its type's default false) — are rendered once and share one image file (`generated_image_path`), each listed with its own `states`. The C2 light panel adds `LightState` `LightsAlarm` + `LightSwitchState` `LightSwitchAlarm` (only the Emergency row selected), `LightsAlarm` + `LightSwitchLow` and `LightsAlarm` + `LightSwitchOff`; `LightsLow` + `LightSwitchLow` shows nothing a single-state image does not and is not written. On the C2: 1059 pair renders (none shared), 60 pair entries written, `prerender_ui` 167 s against 90 s for defaults and singles only. Door pads add, among others, `PowerState` `PowerLost` + `OverrideableState` `CanOverride` (the caption of the override control, which a pad without power has either way, is `EMERGENCY OVERRIDE` then and `NO POWER` otherwise). A consumer matches `states` as a set against the owner's non-default states, else falls back to a single-state entry. Cache format 70: an entry has a `buttons` array of its own (as the binding's `buttons`, in the same `image_size_px`) when that render's clickable regions are others than the default's, an empty one when it has none; without the key the default's hold. A state (or a pair) that differs by its buttons alone is listed too: its `generated_image_path` is then the file of the render that looks the same (the default's or a single state's), which is not written twice. A door pad's light shelf shows `LightButton_Low` (`LightsLow`), and while the lights are low `LightButton_Normal` (`LightsOn`) in its place; a locked pad's lock has `UnlockButton` (`UnlockDoor`) where the default has `LockButton`. |
| `hover_images` | array | Cache format 43: the renders with the cursor on a button, `[{"node", "states", "generated_image_path"}]`: for the default render and each written `state_images` entry (`states` as there; empty for the default), one render per button node of that render (`buttons[].node`, distinct), with the engine's hover style tag (`UI.Style.__Internal.hover`, by name from the tag database) on that node, so the widget standards' hover entries apply; operated panels only (the consumer's rule: `physical`, owner resolved, not a `Display` item unless a kiosk), and not for a node name two regions share (the tag would light both) (a modular-kit large button's `RootBackgroundElementInstanceHover`: `Base` at 0.6 over 0.3). Written only when it differs from the same render without the cursor (a hidden button, a node with no hover style). File stem: that render's stem with `__hover_<node>`. What the player sees when aiming at that button. |
| `image_size_px` | `[u32, u32]` or null | Cache format 39: `[width, height]` in pixels of the generated images (default and `state_images`): the space of `buttons[].rect_px`. `null` when no image was generated. |
| `buttons` | array | Cache format 39: the default render's clickable regions, `[{"node", "interaction", "rect_px": [x, y, w, h], "label"}]` (cache format 43: `label`, the button's caption — the first resolved, non-empty text of its active subtree, "Auxiliary" on a light panel row — absent without one) in node order: every canvas node whose `interactions` allow a click (`canInteract`, not `disabled`), that is active with all its ancestors, and whose `onLeftClick` holds `BuildingBlocks_TriggerURL` actions — one entry per action, `interaction` its `name` (the owner's shared interaction the click fires), `node` the node's `name`, `rect_px` its laid-out rectangle in `image_size_px` pixels (origin top left). The C2 light panel (`720 × 1280`): `OnLightsButton` → `LightsOn`, `AuxLightsButton` → `LightsLow`, `EmergencyLightsButton` → `LightsAlarm`. Empty when none or no image was generated. A state render whose regions differ lists its own (`state_images[].buttons`). Not part of the render identity. |
| `ui_screen_corners` | 4 × [x, y, z] or null | The same render-target faces' vertices at the four UV corners, `[TL, TR, BR, BL]` (smallest u+v, largest u−v, largest u+v, smallest u−v), in the host mesh's model space (metres). The ship UI scoreboard pairs an in-game capture with the screen by this quad's shape (WOR-2009). Not part of the render identity. `null` when the faces can't be located or the mesh has no UVs; screens drawn on engine-built UI planes (helper-only nodes) have none. |
| `ui_map_frame_type` | string or null | The entity's `UIMapEntityComponentParams.frameType` (radar and map displays only). `Sphere3D`: the game draws the radar as a 3D holographic volume (a `HolographicProjection` sphere scaled to `displayParams.radius`), with no flat plane and so no `ui_screen_corners`; `Ellipse2DRTT`: the radar renders into a target shown on a screen mesh. The ship UI scoreboard keeps holo radars out of the flat-screen compare (WOR-2020). Not part of the render identity. `null` for every other binding. |
| `ui_rtt_stage` | object or null | `{field_of_view_deg, card_stage_radius_m}`: the source entity's RTT camera (`UIRenderToTextureEntityComponentParams.fieldOfView`, vertical, and `UISimpleRenderNodeEntityComponentParams.cardStageRadius`), set only when its `defaultPreviewScene` puts the cards on the stage radius (`cardsUseStageRadius`, the HUD projectors' `BuildingBlocks_PreviewSceneEnhancedRealityRtt`). A `useRaw` canvas on that stage is authored in metres (the HUD projectors; the holographic MFDs share the stage but their `auto` canvases stay pixel-space); the UI layout maps it to pixels at `(canvas_h / 2) / (card_stage_radius_m · tan(fov / 2))` per metre, origin at the target centre (WOR-2179). Part of the render identity. `null` for pixel-space screens. |
| `holo_volume` | object or null | Raw `UIMapEntityComponentParams` values of a map/radar display (`pipeline/holo_volume.rs`, WOR-2200): `frame_type` (`"Sphere3D"`: the engine builds the hologram at `helper_name` and there is no screen mesh; `"Ellipse2DRTT"`: drawn on a screen mesh), `radius` (metres), `orientation_deg` ([x, y, z] degrees) and `position` ([x, y, z] metres) in the helper's frame, `display_material_path` (the volume's container `.mtl`), `card_material_path` (the `.mtl` the canvas is drawn with), `card_material_sidecar` (the exported `.materials.json` of `card_material_path`, with its shader graph, written for `Sphere3D` volumes only because no mesh names that material, so a consumer builds the card with it and the canvas as its render target like any screen; `null` otherwise, and absent in exports before WOR-2220) and `powered_view` (the state the radar enters when it powers up; the item's `default_view` is `Off` until then). Additive; not part of the render identity. `null` for items without that component. |

The `generated_*` fields are filled only when the render succeeds; a failed
render logs a warning and leaves them `null`.

### Generated PNG layout

Generated PNGs are stored at (`generated_ui_binding_path`):

```
Data/UI/Generated/{ui_type}/{manufacturer}/{ship}/{asset}.png
```

- `ui_type` is `vehicle` when the root geometry path contains `/vehicles/`,
  otherwise `ship`.
- `manufacturer` is the root entity's manufacturer code (lowercase, e.g.
  `drak`), or `unknown`.
- `ship` is the cleaned root entity label with a leading manufacturer token
  removed (`DRAK_Clipper` → `Clipper`).
- `asset` is the first non-empty of `content_canvas_record_name`,
  `canvas_record_name`, `helper_name`, `default_view`, the widget URL postfix,
  `source_entity_name`, and `binding_kind`, lowercased with characters outside
  `[a-z0-9_-]` replaced by `_`. Transit screens append their floor
  (`transit_location_loc_key` without `@`) so per-floor renders don't collide.
  An MFD with `mfd_background_enabled: false` appends `_no_background` before
  that (WOR-2158), then `_holographic` when `mfd_holographic: true` (WOR-2169).

Example: `Data/UI/Generated/ship/drak/Clipper/mesh_end_screen_plane.png`.

Pixel values (WOR-2147): straight (unassociated) alpha, sRGB. The alpha is
the UI's own coverage, as in the engine's render target, which is cleared to
transparent: 0 where no UI element is drawn, the drawn elements' alpha
elsewhere. Both engine consumers multiply the UI colour by it (UIPlane
`fOpacity = fObjectOpacity * fTextureAlpha`; DisplayScreen through glassLib
`emissiveBack *= emissiveTex.a`), so a holographic UIPlane shows the scene
through the empty canvas. Where alpha is 0 the RGB is 0 too (0,0,0,0), what
the cleared render target holds (WOR-2173): UIPlane `%EMISSIVE_DROP_SHADOW`
reads the RGB regardless of alpha, so any colour left there would glow as a
slab. Where alpha is above 0 the RGB is the canvas composited over the style
`Background` colour (slot 9), straight alpha. A consumer that ignores alpha
therefore sees black, not the background, on empty pixels. Before WOR-2147
every pixel had alpha 255.
Open point: low-coverage pixels (alpha 1-15) still carry the background blend
in their RGB; see WOR-2170.

Paths are names, not content hashes. Each distinct render identity
(`UiRenderKey`, `decomposed_ui_renders.rs`: canvas GUIDs, kind, helper,
dashboard view/slot, loc keys, host SWF, screen and texture aspects, the
owner's user variables, the pinned state) is rendered once and reused across
placements. The first identity with a given asset name (children first, then
interior placements, in order) keeps `{asset}.png`; another identity with that
name is written as `{asset}_{hash8}.png` (a hash of its key), so two door pads
with different aspects or hidden controls no longer share one file. A state
render is `{stem}__{state_type}_{state}.png` (lowercased).

Every export that produced generated UI files also writes
`Packages/<package>/.export_stamp.json` (see *Deterministic generated-UI
provenance* below), which the starbreaker-ui visual guard uses to reject stale
PNGs.

### Render pipeline

`crates/starbreaker-3d/src/ui_pipeline.rs` (`render_ui_binding_png`) bridges
the exporter to `starbreaker_ui::pipeline`:

1. **Inputs** — a `UiBindingView` built from the binding, DataCore fetchers
   for canvases and styles (`ui_pipeline/canvas_fetcher.rs`,
   `style_fetcher.rs`), P4K fetchers for SWFs, atlas assets and holograms, and
   per-export shared data (the localization map, plus a default-value registry
   built once per export from it and the ship-derived values in
   `ship_values.rs`).
2. **Target size** — `mfd` renders at 1600×900, `radar` at 1024×1024, and
   other kinds at the canvas's authored size (2048×1024 if none).
3. **Compile** — `compile_ir_for_binding_with` picks the canvas, resolves the
   BuildingBlocks widget tree (`CanvasWidgetTreeResolver`), and builds the
   canonical UI IR document (`ui_ir`): layout rects, resolved text and
   colours, asset references, and the selected style and SWF sources.
4. **Style** — `load_style_for_ir` resolves the manufacturer
   `BuildingBlocks_Style` record from DataCore (`ManufacturerStyleFetcher`);
   if none matches it falls back to the Drake amber defaults with a warning.
5. **Render** — `render_ui_ir_document` (`ir_compose`) rasterises the IR with
   `tiny-skia`; screens whose IR selects a SWF host render through
   `render_ui_ir_with_swf_overlay` (`hybrid_compose.rs`), which composites the
   SWF's static stage where a Flash host node has no BuildingBlocks content.
6. **Encode** — the image is PNG-encoded and written at the path above.

No CRT/tint post-process is applied to exported PNGs, and no AVM1/ActionScript
is executed at any stage; SWFs are read for static atoms only.

### Consumer

The Blender addon reads `scene.json` and, for each scene instance or interior
placement with a `ui_bindings` array, picks the binding whose `helper_name`
matches one of the object's source node names (falling back to the first
binding with an image). When `generated_image_path` is non-null, the addon
loads the PNG as the screen emission texture on the object's UI material
slot, and marks the object when `default_state_is_off` is set.

Bindings with a null `generated_image_path` are imported without a texture;
the mesh retains its base material colour (typically near-black for a dark
powered-off screen).

The SC_UE_ModelViewer Unreal importer (scviewer WP-I1) binds an image only to an
operating panel's screen: a `physical` binding whose owner is resolved
(`source_owner_resolved`) and either is not a `Display` item or is operated
(`source_kiosk_interaction`), not `default_state_is_off`. It assigns per face: a binding whose
`helper_name` names a node of the mesh owns that node's subtree, the entity's own
other bindings own the faces no helper claims (a binding propagated from another
entity whose helper is not on the mesh claims none), and a material slot whose
faces resolve to different outcomes stays dark. A binding without these keys (an
older export) or with an unresolved owner is left dark.

It swaps a face between the binding's default image and its `state_images[]`
(one material instance per sidecar, submaterial and image): a door pad follows
its door, `DoorOpening` / `DoorClosing` while the door's fragment plays and
`DoorOpened` at rest when open; states the viewer does not model (lock, power,
override) are shown on request (`sc.Screens.States`).

## Metadata-only animation catalogue

`entity_clip_catalogue(db, p4k, record, loadout_tree)` returns the serializable
`animation::catalogue::Catalogue` for the default entity export. It discovers
root, landing-gear and resolved loadout rigs without loading mesh/texture payloads.
It shares the exporter name matcher, merge helper and interior key/label helpers;
DBA/CAF inspection decodes first/final values only, retaining the motion score
used by matching. Time tables are read for the exported final-key frame count.

The catalogue's clip `id` joins `root_entity.animations[].name`. Named clips
shared by several rigs retain the first owner in export order; merged channel
counts and endpoint boomerang flags cover all contributing rigs. Optional
Mannequin fragment annotations use the same DataCore controller source. The
catalogue exposes scoped IDs and labels as it does shared clips. The scene index
and sidecar provide the receiver path for importers.

Catalogue review follow-up: the exporter and catalogue now consume the same
ordered rig-source list (including DataCore geometry fallback and exact gear
owner filenames) and clip merger. Rig-local failures warn and skip that source.
Chrparams event names containing `*` or `?` are mapping rules and are no longer
emitted as literal animation names; concrete DBA metadata entries remain in the
union. This can replace an old wildcard index record with a concrete source name.
The catalogue's additive `contributors: Vec<String>` lists contributing owners
and resolved rig node names. Existing `id`/`owner_entity` semantics remain intact;
this does not yet make merged ship door clips independently addressable.

### Blender entity-light consumption

The addon consumes `root_entity.lights`, every `children[].lights`, and
`interiors[].lights`. Older scenes with absent entity arrays default to empty
lists. Resolved entity lights attach to the exact helper in their own instance
using `parent_local_position`/`parent_local_rotation`; if the helper is missing,
they use the exported entity-local frame under that instance anchor. Interior
lights retain their container-local frame. The entity-local `direction_sc` is
not reused after switching to a helper-local rotation. Source IDs occur once
across the three locations, preventing duplicate light creation.

## Deterministic generated-UI provenance

When an export contains generated UI files, it writes
`Packages/<package>/.export_stamp.json` (schema version 2) in its own package:
ships exported to one root share `Data/`, so a stamp there would describe only
the last export. Exports written before this kept it at
`Data/UI/Generated/.export_stamp.json`; the visual guard still reads that as a
fallback. The stamp records `archive_build_id` from the adjacent install
`build_manifest.id` (`Data.BuildId`), or a SHA-256 of sorted archive-directory
entries when the manifest is absent; `exporter` (crate name/version and a
compile-time source SHA-256); `entity`; every serialized export `options` field;
and `generated_files` mapping generated paths to SHA-256 payload digests. Set-valued
options are sorted before serialization. Malformed build manifests are errors.

The source digest includes the workspace manifest and lockfile and the source
and build inputs (`Cargo.toml`, `build.rs`, `src/`, `build_support/`) of
`starbreaker-3d` and the workspace crates it depends on, transitively (normal
and build dependencies), with workspace-relative names. Other crates, and every
crate's tests and fixtures, are not exporter inputs: changing them changes
neither the digest nor triggers a rebuild of the exporter. It contains no checkout path, hostname,
Git working-directory state, wall clock or executable timestamp. Identical inputs
produce identical stamp bytes across independent exports and executable consumers.

The Blender `PackageBundle` reader loads scene/palette/livery/paint manifests and
does not consume this auxiliary file. UI visual regression accepts v2 by checking
exporter source identity and compared PNG content hashes; it retains the legacy
timestamp guard for v1 exports. No timestamp exceptions are needed in package
byte comparisons. This provenance file is not a signature for untrusted input.

## Character build

`starbreaker character build <export root> --package <name> [--chf <file> | --gender male|female] [--wear <class>...] [--outfit] [--attach <port>=<class>...] [--choices file|selected|all] [--style <id>...] [--texture-mip N] [--p4k <path>] [--json]`
makes a character package, dressed in armour pieces and carrying items on
its carry ports, in an export root that other programs share
(`character/build.rs`, `character/catalogue.rs`, `character/carry.rs`,
`character/carry_build.rs`, `character/item_catalogue.rs`, `cli/src/character.rs`).

**Export.** Always a Blender package at LOD0 with shader graphs
(`character::build::build_options`); there are no options to turn these
off, so later steps (face and body controls) find each material translated
and the head at the level its shape data has. The source is the `.chf`, or
with `--gender` the game's default file of that gender
(`Data\Libs\CharacterCustomizer\masculinedefault.chf` / `femininedefault.chf`).
The package is `Packages/<name>_LOD0_TEX<mip>/`, with each `_` of `<name>`
as a space (the rule of every decomposed package: `--package=default_female`
gives `Packages/default female_LOD0_TEX0/`); its own meshes and materials
are in `Data/Characters/<id>/`, where `<id>` is the name in lower case with
each character outside `[a-z0-9_-]` as `_`. A package name may use ASCII
letters, digits, `_` and `-` only.

**Files.**
- One lock for each export root: the file `.starbreaker-export.lock` at the
  root, held with an OS file lock while a call reads the build records and
  writes files. A second call waits for it. A call that makes a package holds
  it for the whole call. A call for a package that exists (an outfit swap,
  `--wear` / `--attach` / `--outfit`) releases it while it exports, and takes it
  again to check the records once more and write its missing files: outfit
  swaps of one export root export in parallel (WOR-1918), and give the files
  that the same swaps one after the other give.
- A file that exists is never written again, except a material sidecar
  (`*.materials.json`) whose JSON differs from the one this export makes: it
  names the graph files of the exporter that wrote it, and the add-on refuses
  a graph of another contract (WOR-2100). The sidecar also names its
  package's `palettes.json` (`palette_contract.shared_manifest`), so an
  export of another package to the same root rewrites each shared sidecar it
  touches and the last writer's package wins; the add-on does not read that
  field. A missing file is written to a
  temporary name (`.<name>.<pid>.<n>.tmp`) in its folder and then renamed.
- The character folder's `character_build.json` is written first: it claims
  the folder before its meshes. Then the assets, then the package manifests,
  `scene.json` last. A package with a `scene.json` is complete; a call for a
  package without one writes the files that are missing.

**Build record.** `root_entity.character.build` in `scene.json`, and the
same object in `Data/Characters/<id>/character_build.json`:

| Field | Meaning |
|---|---|
| `version` | Record version (1). A step that changes what a build exports raises it. |
| `source.kind` | `chf` (a user's file, or a file the app changed) or `default` (the game's default file of a gender, unchanged) |
| `source.file` | The file as given: a path on disk, or the path inside `Data.p4k`. The app's "Export to Blender" of an edited face writes the edited bytes as `Data/Characters/<id>/source.chf` (absolute path, kind `chf`), so `character build --chf <source.file>` builds the same character (WOR-1717). |
| `source.sha256` | SHA-256 of the file bytes. This, not `file`, identifies the character. |
| `gender` | `Male` or `Female`, from the file |
| `shader_graphs`, `lod_level`, `texture_mip` | The export options |
| `archive_build_id` | The game build of `Data.p4k` (`build_manifest.id`, or a hash of the archive directory) |
| `choices` | The choice set: `{"set": "file"}` (the default), `{"set": "selected", "styles": [...]}` or `{"set": "all"}`. A record with no `choices` (made before WOR-1671) reads as the default. |
| `shader_graph_build` | The graph versions of the exporter (contract, variant, translator, select; one opaque string). A record with none (made before WOR-2117) reads as empty. |
| `exporter_source` | The exporter's source digest, the same value as the export stamp's `exporter.source_sha256`. It changes with every exporter source change, so a fix that changes a mesh or a material without a graph version raise still makes old packages stale. A record with none (made before WOR-2412) reads as empty. |

A call for a package whose `scene.json` exists compares the records. Equal
(the source path may differ), no `--wear` and no `--attach`: the call exports nothing and
writes nothing.
Different only in `shader_graph_build`, `exporter_source` and/or
`archive_build_id` (an exporter of another shader graph contract or of other
source made it, so its materials may name graph files the add-on refuses, or
its meshes and sidecars may be out of date; or it was made from another game
build, WOR-2625): the package is stale. The call exports it again as a new build does (`created`
is true; `character serve` answers `needs_export`), writes the missing
assets and sidecars that differ, and writes the package manifests and both
records over the old ones (WOR-2117, WOR-2412). The outfit fast path
(`--wear` on a package that exists) applies to a current package only; a
stale package gets this full export instead.
The `Data/` sidecars are shared by every package and swap of an export root,
and a full export rewrites only the sidecars of the items in its request. So
`character build` writes each material sidecar with a top-level
`exporter_source` (the same value as the record's). The outfit fast path
counts a sidecar with no `exporter_source`, or another one, as missing and
takes the full export, which writes the sidecar again (WOR-2417). The same
rule makes a package whose `scene.json` names such a sidecar stale. Other
readers ignore the field.
Equal, but a file that `scene.json` names is not on disk (a `mesh_asset` or
`material_sidecar` at any depth, or a shader graph or texture a sidecar names;
a graph of another `contract_version` counts as missing): the package is stale
too and is exported again the same way. A graph file that exists is kept only
if it is of the exporter's contract (WOR-2117).
Not equal otherwise, or a `scene.json` with no record: the error `package_conflict`.
Packages whose names give one `<id>` (another texture mip, other letter
case) share the character folder, so the folder's record must be equal
too, `texture_mip`, `shader_graph_build`, `exporter_source` and `archive_build_id` aside (mesh files carry no mip; texture files do).
A character folder that exists with no `character_build.json` (an older
`chf` export made it) is a `package_conflict` too; a folder that a stopped
build left has its record, so the next call finishes it. The record covers the
package and the character folder only: shared `Data/` files that an export
from an older game build wrote are kept as they are.

**Face choices (`--choices`, `--style`).** The options of the face choices
(see `character.choices`) that the package holds besides the file's: `file`
(none, the default), `selected` (the option ids of `--style`, any case;
`hair_33`, `makeup_lips_02`) or `all` (each option of the character's sex).
The set is part of the build record: another set for an existing package is
a `package_conflict` (use another `--package`). An outfit swap of a package
exports its set again.

`starbreaker character choices [--chf <file> | --gender male|female] [--choices ...] [--style <id>...] [--p4k <path>]`
exports nothing: it prints the count and an estimate of the size of a set,
for a consumer to show before the export:
```json
{"schema": "starbreaker.character_choices", "version": 1, "ok": true,
 "estimate": {"set": {"set": "all"}, "written": 167, "bytes": 2435500000,
              "slots": [{"id": "HairSelect", "label": "Hair", "kind": "item", "options": 74, "written": 73, "bytes": 1273600000}]},
 "errors": []}
```
`written` counts the options besides the file's; `bytes` is their source size
in `Data.p4k` (item meshes with their head wear cuts, the images of their
`.mtl`, pattern images, DDS at full size), an estimate of the order of size:
the package writes PNG at the export's mip. On an error `ok` is false and
`errors` has `{code, message}` (exit 1).

**Armour (`--wear`).** Each class must be a piece of the catalogue (below);
another name is not worn (`not_worn`). The pieces go on the ports that accept
them, as `armour export --wear` places them (`character::wear`): an arms piece
needs an undersuit with an arms port, in the same request. The outfit is the
request's, not stored: the record does not name it.
- The package does not exist: it is made wearing the outfit.
- The package exists: the character is exported again in the outfit, and only
  its missing reusable assets (meshes, material sidecars, textures and shader
  graph files `Data/ShaderGraphs/<variant_key>.json` under `Data/`) are written.
  The package's own files (`scene.json`, `scene.blend`, ...) are not written
  again, so `scene.json` keeps the outfit it was made with. One exception: the
  tint palettes of new pieces are added to the package's `palettes.json`
  (records already there stay as they are), as the pieces' `palette_id` names
  them (WOR-1915).
  The add-on applies the `outfit` of the result (`character/armour_scene.py`:
  items by `mesh_asset`, new bones, zones, covered objects). A swap to a piece that is not
  in the export root adds files only; no file that exists changes but
  `palettes.json`.
  When every asset of the new outfit is in the export root already (each
  mesh, material sidecar and the shader graphs and textures each sidecar
  names), the swap skips the export pass and computes only the `outfit` block,
  from the rig's skeleton and the existing files (`character::outfit_change`,
  WOR-1984): the same result, in about 3 s against 10-11 s for a swap that
  exports (dev-profile CLI, `--texture-mip 4`, LIVE data). The block then names each file by
  its path on disk.
- `--outfit`: the `--wear` list is the whole outfit. An existing package is
  exported again in it (missing assets only, as above) also when there is no
  `--wear` (all armour taken off), so the result has its `outfit` block. Without
  it, a call with no `--wear` for an existing package exports nothing.

**Carry ports and items (`--attach`).** Every result lists the carry ports of
the dressed character (`ports[]`, below): the rows of the builder's section 5
(weapons and gear). All rules come from the port definitions in DataCore
(`character::carry`); no port name is in the code (C0 spike, WOR-1436, section 2):
- A port is a carry port when it hangs its item on a bone
  (`SItemPortDefAttachmentImplementationBone`) and either is a hand (flag
  `usegripdata`) or has no flag `invisible` / `uneditable` and accepts no
  armour or clothing type of the catalogue (a port that takes one, the backpack
  port, the helmet hook or a clothes port, is a slot of `slots[]`).
- A port with the flag `transferable` gives way to the port of the same name on
  an item worn below its owner, at any depth: with a backpack, the backpack's
  back ports and gadget port replace the core's; the core's and the legs'
  ports replace the undersuit's.
- The ports of a carried item (a rifle's sight) are not carry ports.
- A port whose bone the outfit does not have has a `reason`. The armature is
  the actor skeleton (the hands' weapon bones) with the bones of each skin; the
  port bones of a rigid owner (a backpack) are nodes of its own mesh.

`--attach <port>=<class>` puts an item on a carry port: `<port>` is the port's
`key` in `ports[]` (its `port_path` joined with `/`) or its port name when
one carry port has it; `<class>` is an entity class name (the item catalogue
lists them). The item goes on the port when the port has no `reason` and no
item, and the item fits: its `AttachDef.Type` with a sub-type the port lists
(an empty list takes any), its `AttachDef.Size` in `min_size`..`max_size`,
each `RequiredPortTags` tag on the item (`$tag` matches `tag`), and a
geometry. On a hand port (`hand`) the item also needs a grip for that hand, and
its mesh needs the grip's helper (see `rigid[]`: `hand`). Else the request is in `not_attached[]` with the cause. A carried
item is a rigid item of the outfit (`outfit.rigid[]`, see "Character
pieces"): one shared mesh, placed on the port bone. A request for an existing
package exports again, as `--wear` does. The item's own default loadout (a
rifle's magazine and sight) comes with it (`rigid[]`: `loadout`).

**Item catalogue.** Each call also makes sure that the export root has
`character_items.json` (same rules as the armour and clothes catalogue):

| Field | Meaning |
|---|---|
| `schema`, `version` | `starbreaker.character_items`, 3 (2: the carry ports of the clothes too; 3: `grips`) |
| `archive_build_id` | The game build |
| `types[]` | `{type, sub_types}`: each item type that a carry port of a catalogue piece (armour or clothes) accepts (hands left out: they accept almost any type), with the sub-types the ports list (empty: any) |
| `items[]` | `{class, record, display_name, type, sub_type, size, tags, grips}`: each main `EntityClassDefinition` of one of the `types`, with an English display name and a geometry; sorted by type and class. `grips`: the hands (`EHandMode`: `RightHand`, `LeftHand`) the item has a grip for (`SEntityComponentCarryableParams.gripData`); a hand port (`ports[]`: `hand_mode`) takes only an item with its hand here |

**Character catalogue.** Each call makes sure that the export root has
`character_catalogue.json` (under the lock, atomic write): kept when it has
the game build and version of the call, else made again from the game data.

| Field | Meaning |
|---|---|
| `schema`, `version` | `starbreaker.character_catalogue`, 4 (2: `mesh_assets`; 3: clothes, `category`; 4: shared display names take the class; a set needs two types) |
| `archive_build_id` | The game build (as in the build record) |
| `slot_words` | Type to its slot word (`Char_Armor_Arms`: `arms`) |
| `pieces[]` | `{class, record, display_name, type, category, sub_type, sexes, mesh_assets, rigid, set}`, sorted by type and class |

- A piece is a main `EntityClassDefinition` whose `AttachDef.Type` starts with
  `Char_Armor_` (the armour types of the game's item type enum; `category`
  `armour`) or `Char_Clothing_` (the clothing types; `category` `clothes`), with an
  English display name (`AttachDef.Localization.Name` in `global.ini`; the
  engine's reserved `@LOC_*` keys, such as `@LOC_PLACEHOLDER`, are no name, nor
  is a text with the item's own class name in it, such as
  "PLACEHOLDER - dmc_frontier_gloves_01_02_11") and a mesh for one sex or more.
- `sexes`: `Male`, `Female`, the sexes with a `.skin` for the piece. A piece
  with no `.skin` at all (most backpacks) is `rigid` and has the sexes for which
  it has a geometry (its gender node's or its root's: both, in practice).
- `slot_words`: for each type, of the words in more than half of the type's
  display names, the one whose share of the type's names less its share of the
  names of the other types of its category is largest. A type with no such word
  (the hats) has its type name less the category prefix (`hat`), for the slot
  label only. No word list is in the code.
- `set`: the display name less its first slot word ("FBL-8a Arms Righteous" is
  in set "FBL-8a Righteous"), when pieces of two types or more have that key
  (pieces of one type only, such as same-name undersuit copies, are no set,
  version 4); else
  `null`. Mostly helmets and undersuits have none: they have names of their
  own. Clothes have no set. Rule from the C0 spike (WOR-1436, section 3).
- `display_name`: when two pieces or more have one English name, each has its
  class name after it in brackets ("Beacon Undersuit (mannequin_undersuit)",
  "Beacon Undersuit (rsi_deckcrew_undersuit_01_01_01)"), so a menu tells them
  apart. A shop display's copy of an item, a no-draw or an AI-only variant has
  the item's own name. No DataCore field was found that marks such a copy
  (WOR-2372); whether to drop it is an open product decision (WOR-2369).
- `mesh_assets`: each sex of `sexes` to the export-root path of the mesh asset
  a `character build` writes for the piece (the `mesh_asset` of its `outfit`
  object), named by the same steps as the build: a garment at its shared piece
  path, a rigid item at its geometry file, the Blender LOD0 name. The case of a
  folder can differ from the file on disk: the writer gives a new file the case
  of the first file it stored in that folder. Compare paths in any case.
- The catalogue does not say which pieces are in the export root: a piece
  whose `mesh_assets` file for the character's sex is missing is not exported
  yet (the add-on marks it; wearing it writes the file).

**Result (`--json`).** One object on stdout, also for an error. The exit
code is 0 when `ok` is true, else 1. Logs go to stderr. Errors of the
argument parser itself (an unknown option, no `--package`) are not JSON:
they are usage errors with exit code 2.

| Field | Meaning |
|---|---|
| `schema` | `starbreaker.character_build` |
| `version` | Result form version (2: `outfit`, `worn` and `not_worn` filled; 3: `slots`; 4: `ports`, `attached`, `not_attached`; 5: `slots[].hidden_by`, clothes in the catalogue; `ports[].hand_mode` came later in 5 with no new version, WOR-1658: a result with no `hand_mode` is from an older program) |
| `ok` | No error |
| `export_root`, `package` | As given |
| `scene` | Export-root-relative path of `scene.json` (`null` on error) |
| `created` | This call made the package (false: it existed) |
| `build` | The build record (`null` on error) |
| `files.written`, `files.kept` | Export-root-relative paths written by this call, and those that existed (the catalogue included) |
| `outfit` | The `root_entity.character.outfit` block of this call's export (see Character pieces): each worn piece with its class, record, port, material and `covered_zones` (the zones that other pieces hide), the body's covered zones, the covered CHF ports, `head_covered` and `covered_objects` (the head items that are hidden). `null` when the call exported nothing. |
| `worn` | The classes of `outfit.pieces` and `outfit.rigid` |
| `attached[]` | `{port_path, class, name}`: each `--attach` item on its port (`name`: its display name) |
| `not_attached[]` | `{port, class, cause}`: each `--attach` request that is not met: no such carry port, a port with a reason or an item, an item that does not fit, or an item that did not load |
| `not_worn[]` | `{class, cause}` for each `--wear` piece that is not worn: not in the catalogue, no mesh for the sex, no free port that accepts it, or the piece did not load |
| `slots[]` | Each wear port of the dressed character, filled or empty, in tree order (the body's first): `{port_path, owner, types, display_name, hidden_by}`. `port_path` is as an outfit piece's (from the body down); `owner` the class of the item that has the port (empty: an item the `.chf` keeps, the body); `types` the item types it accepts (`AttachDef.Type`); `display_name` the English text of the port's `DisplayName` (`null`: none, or a reserved `@LOC_*` key such as the helmet hook's `@LOC_EMPTY`); `hidden_by` the class of a worn item whose `SCItemClothingParams.HiddenParts` names the port or a port above it (`null`: none). Nothing is worn on a hidden port: a `--wear` piece placed there is in `not_worn` ("its port is hidden by <class>"). An undersuit hides the body's clothes ports but the hat port (on the head); a helmet hides the hat port; some jackets hide the shirt port or the hat port. Also with no export (`outfit` `null`). The add-on's slot rows are the slots that accept a type of the catalogue; the piece whose `port_path` equals a slot's is on it. Empty on error. |
| `ports[]` | Each carry port of the dressed character (with the `--attach` items), in tree order: `{port, port_path, label, owner, owner_name, bone, owner_rigid, hand, hand_mode, types, min_size, max_size, required_tags, item, reason, pendulum}`. `label`: the port's `DisplayName` in `global.ini`, else the port name. `owner` / `owner_name`: the class and display name of the item with the port (empty: the body). `bone`: the port's bone (the hotspot anchor), a node of the owner's mesh when `owner_rigid`. `hand`: flag `usegripdata`. `hand_mode`: the hand of a hand port with no `reason` (`RightHand` / `LeftHand`, by its bone's side in the actor skeleton), else empty. `types`: `{type, sub_types}`. `item`: `{class, name}` or `null`. `reason`: why the port cannot be used, empty when it can. `pendulum`: the port helper's `SimulationParams` (a slung item's swing: mass, damping, cone angle, ...) or `null`. Also with no export. Empty on error. |
| `ports_given_back[]` | `{port_path, ports[]}` for each worn rigid item (not a carried one) that gives rows back when it comes off, in tree order: `port_path` the item's (as in `outfit.rigid[]`), `ports[]` the rows (in the form of `ports[]`, plus `index`) that the port list of the outfit without the item has and `ports[]` has not: the ports of the same name that its ports took over (`transferable`; a backpack's back ports give the core's back). Its own rows go. `index` is the row's place in the port list without the item: `ports[]` less the item's rows, with each given-back row inserted at its `index` in order, is that list. A rigid item is not in the armature, so no other row changes. The add-on takes such an item off with no call (WOR-1983). Added in version 5 with no new version: a result with no `ports_given_back` is from an older program, and the add-on then takes a row-owning item off with a call. Empty on error. |
| `errors[]` | `{code, message}`. Codes: `invalid_input`, `game_data`, `package_conflict`, `export_failed`, `io` |

The add-on accepts only the result version it was made for
(`character/cli_result.py`, `RESULT_VERSION`). A result of another version
is an error: use an add-on and a program of the same release.

### Character serve

`starbreaker character serve [--p4k <Data.p4k>]` (WOR-2002) keeps
`Data.p4k` and DataCore loaded (about 2 s of each `character build` call)
and answers `build` requests until its stdin ends. It runs them one at a
time (`cli/src/character_serve.rs`).

- **Request:** one JSON object per stdin line, `{"id": <any>, "args": [...]}`.
  `args` is a `character build` argument list from `build` on (no program
  name, no `character`), parsed by the same rules. A `--p4k` in it must name
  the file the process loaded.
- **Answer:** one JSON line per request on stdout: the `character build
  --json` result above (same `schema` and `version`), with the request's `id`.
  A line that is not a request is answered `invalid_input` (`id` null when it
  has none). The log goes to stderr.
- **Fast outfit changes only:** the answer is computed with no export
  (`CharacterRequest::fast_only`): an existing package with the same
  options, or an outfit change whose assets are all in the export root (the
  fast path above). Any other request (a new package, a piece whose files
  are not there yet) fails with the code `needs_export` and writes no package
  file; the caller runs `character build` with the same arguments. An export
  in the `serve` process could not be cancelled, and a `character build`
  process can be.

The add-on sends each `character build` call (an outfit change, and since
WOR-2045 a new character: "New male", "New female", "Load .chf") to one kept
`serve` process and runs
`character build` on `needs_export`, or when the process does not start or
ends (`character/cli_server.py`). The process ends when Blender closes its
stdin. Time of one outfit change whose assets exist (dev-profile CLI,
`--texture-mip 4`, LIVE data, the take-off above): 0.97 s from `serve`
against 3.18 s from `character build`, the same result; the process starts
once in about 2 s. A `needs_export` answer takes about 0.1 s. A new
character whose package the root already holds (release CLI, LIVE data,
`default_male`, WOR-2045): 0.23 s from `serve` against 2.95 s from
`character build`; neither exports (`created: false`).

**App link (`app_link.json`, WOR-1674).** Not an export file. When the app
installs the add-on, it writes `app_link.json` into the add-on folder
(`app/src-tauri/src/addon_link.rs`): one JSON object with
`starbreaker_program` (the `starbreaker` CLI that the installer ships
beside the app as the Tauri sidecar `starbreaker-cli`, WOR-1748; from an
AppImage, a copy in the app's local data folder, because the AppImage's
own mount goes away when the app closes) and
`data_p4k` (the `Data.p4k` the app has open). A path
the app does not know is left out. The add-on copies each path into its
preference of the same name when that preference is empty and the path
names a file (`character/app_link.py`). A path the user set is never
replaced. A missing or unreadable file is ignored.

## Character clips

`starbreaker character clips --root <export root> --gender male|female [--clip <id>...] [--p4k <path>] [--json]`
(WOR-2076) writes the list of the player skeleton's body clips (poses and
animations) of a sex into an export root, and the clip asset of each `--clip`
(`character/clip_catalogue.rs`, `character/clip_asset.rs`,
`cli/src/character_clips.rs`). It exports no package: the add-on plays an asset on
the armature of a character package.

**Files.** Under the export root lock of `character build`, with the same
rules: a missing file is written to a temporary name and renamed.
- `character_clips_<gender>.json`, the catalogue (below): kept when it has the
  game build and version of the call, else made again from the game data (it
  is an index of the game data, as the armour catalogue).
- `Data/<id without extension>.clip.json` for each `--clip` (the `id` of a
  catalogue clip, any case; the path has the catalogue's lower-case id): a
  shared asset, written when missing and never again. An id the catalogue
  lacks is the error `invalid_input` naming it, and no asset is written.
  The asset does not record the game build: after a game patch an asset
  already on disk is used as it is, like the rest of `Data/`. Delete it (or
  use a new export root) to take the patched clip.

**Catalogue.** The list is the engine's own: the skeleton is the one the
player actor (`Player`) spawns on for the sex (its geometry's gender node,
`bhm_skeleton_v7.chr` / `bhf_skeleton_v2.chr`), and its `.chrparams` is the
file beside it with the same stem (an error when missing). Its
`<AnimationList>` names the clips:
- each `$TracksDatabase` path, wildcards expanded over the archive, is a
  `.dba` whose metadata lists clips (read without decoding a keyframe);
- each wildcard entry (`<Animation name="*" path="*/*.caf"/>`, under the
  `#filepath` in effect) whose expansion names `.caf` files gives those
  loose clips (their `IvoAnimInfo` header is read). Rules for other kinds
  (`.aim`, `.bspace`, `.comb`) give nothing.
- Wildcards as the engine reads them: a path component that is `*` matches
  any number of folders, none included (`dir/*/*.dba` is each `.dba` under
  `dir` at any depth); elsewhere `*` is any run of characters and `?` one,
  within a component. Any case.

| Field | Meaning |
|---|---|
| `version` | Catalogue form version (1) |
| `gender` | `male` or `female` |
| `archive_build_id` | The game build (as in the build record); with `version`, what makes the file current |
| `skeleton`, `chrparams` | Engine paths of the skeleton `.chr` and its `.chrparams` |
| `clips[]` | `{id, name, group, source, fps, frames, additive}`, sorted by `group`, then `name` |

- `id`: the clip path as the `.dba` metadata names it, in lower case
  (`animations/characters/human/male_v7/emotes/emote_wave_x.caf`); for a loose
  `.caf`, its archive path in lower case, without `Data/`. Unique: a clip in two
  `.dba` files is the first (in path order), and a loose `.caf` whose id is a
  `.dba` clip is that clip.
- `name`: the file stem of `id`. `group`: the stem of the source `.dba`, or the
  folder of a loose `.caf`. `source`: the engine path of the `.dba` or `.caf`.
- `fps`, `frames`: from the clip header (`frames` = its end frame + 1).
- `additive`: bit 0 of the clip header's flags: the clip is a difference to
  layer on a pose, not a pose. Read from the data, never from the name (the
  animators' `_add` suffix mostly agrees; the evidence is in
  `animation/anim_info.rs`).

LIVE 4.x: 38 558 clips for male (106 `.dba` files, 33 221 loose `.caf`),
20 943 for female; about 10-15 s per catalogue with the dev-profile CLI
(the loose `.caf` headers are most of it); a call that keeps it and writes a
pose and an emote asset takes about 2.5 s.

**Clip asset** (`Data/<id without extension>.clip.json`):
```json
{"version": 1, "id": "...", "name": "...", "fps": 30, "frames": 61, "duration": 2.0,
 "additive": false,
 "bones": [{"bone": "Hips",
            "rotation": {"times": [0.0, 0.033], "values": [[1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]]},
            "translation": {"times": [0.0], "values": [[0.0, 0.0, 1.0]]}}]}
```
- `duration`: (`frames` - 1) / `fps`, seconds; `times` are seconds too.
- `bones[]`: one track per bone of the player skeleton that the clip
  animates, by the skeleton's bone name (`animation::shared_clip`). Values are
  bone-local (parent-relative) in the skeleton's frame, as the shared clip
  model holds them: `rotation` quaternions `[w, x, y, z]`, `translation`
  `[x, y, z]` metres. `rotation` or `translation` may be absent.
- The add-on converts a track to pose space with the armature's own rest:
  for a bone with rest local `R = parent.matrix_local^-1 @ bone.matrix_local`
  (identity parent for a root), `pose_rot = R_rot^-1 * L_rot`,
  `pose_loc = R_rot^-1 * (L_t - R_t)` (the math of
  `pipeline/blend_assembly/rig.rs::bone_curves`). The Blender frame of time
  `t` is `scene.frame_start + t * scene_fps`.

**Result (`--json`).** One object on stdout, also for an error (exit 1),
in the envelope of the other `character` commands:

| Field | Meaning |
|---|---|
| `schema`, `version` | `starbreaker.character_clips`, 1 |
| `ok` | No error |
| `catalogue` | Export-root-relative path of the catalogue (`null` on error) |
| `clips` | Catalogue `id` to the export-root-relative path of its asset (forward slashes), for each `--clip` |
| `files.written`, `files.kept` | Export-root-relative paths written by this call, and those that existed (the catalogue included) |
| `errors[]` | `{code, message}`. Codes: `invalid_input`, `game_data`, `export_failed`, `io` |

## Character pieces

A character package (`character/package.rs`; `armour export --kind package`,
`chf to-package` and `character build`) has `assembly_kind: "character"` (both
the `.blend` and the GLB form). Its Blender form is made so that the add-on can
change the outfit in an open scene without a new export (plan C.2, step C1):

- **The body and each garment are shared pieces.** Their mesh keeps the shape
  of its file for every character, so it is written once, at
  `Data/Characters/Pieces/<folder>/<file>_LOD0.blend` (`<folder>` is the last
  folder of the source `.skin`; folder and file name are unique over the
  character `.skin` files of the game). A later export to the same root reuses
  it. The material stays per record (the `.mtl` the item names; the body's is
  the character's own, as above). The head, the eyes, the teeth and the CHF
  head items (hair, brows, ...) are this character's own and stay at
  `Data/Characters/<name>/`.
- **All zones are written.** A piece keeps the submeshes that other worn
  items cover. Each face of a piece has the face-domain `INT` attribute
  `starbreaker_zone`: the clothing zone hash of its submesh (FNV-1a-32 of the
  upper-case `EMeshChunks` name with its NUL, `character::clothing::zone_hash`;
  the `u32` stored as the same bits), or 0 when the file names no zone. A mesh
  with no zone has no attribute.
- **The head is always written.** Also below a helmet that hides
  `Head_ItemPort`: the head mesh, its blendshapes, the eyes, the teeth and the
  head items. `character.outfit` says what is covered.

`root_entity.character.outfit`:

| Field | Meaning |
|---|---|
| `body` | `{object, record, port, material, source_geometry, geometry, covered_zones}` or `null` |
| `pieces[]` | One worn garment: `{object, class, record, port, port_path, type, material, source_geometry, geometry, covered_zones, head_tags, hidden_ports}` |
| `rigid[]` | One rigid item on a bone port (a backpack, a carried item): `{object, class, record, port, port_path, type, owner, owner_rigid, bone, item_helper, source_geometry, bone_to_item, pendulum, hand, carry_style, loadout, head_tags, hidden_ports}`, and its package child's placement `{parent_entity_name, parent_node_name, local_transform_sc, source_transform_basis}` (below) |
| `covered_ports` | CHF ports (lower case) that a garment hides (`HiddenParts`), with each port below them |
| `head_covered` | The head's port is covered |
| `covered_objects` | Object names (the root, its parts) that the covered ports hide, and the head item meshes that the worn head wear does not draw (below) |
| `bones[]` | Each bone the worn parts add to the character's skeleton (cloth, strap and port bones), parents first: `{name, parent, head, rotation, length}`, the rest that `scene.blend`'s armature has for it (bind pose, armature space, metres; `rotation` is three columns in Blender's layout, the bone points along the second; `parent` a bone name or `null`). When several worn parts have a bone of one name at different places (a port helper of the undersuit and of the core over it), the part deepest in the item tree gives it, as the engine finds a port's helper on the item that owns the port (WOR-2119). A swap writes no `scene.blend`, so the add-on adds the bones its armature lacks, and puts a bone it has at another rest at this one. |

- `object` is the name of the part's object in the package (`children[].entity_name`).
  A rigid item that is not armour (a carried item) is `<class>@<port>`: the same
  rifle can be on two ports.
  `body`, `pieces[]` and `rigid[]` also carry that child's `mesh_asset`,
  `material_sidecar` and `palette_id`, so the add-on can put a piece of a swap
  into the scene. A worn piece's palette is the one of the sub-geometry node it
  wears (`SubGeometry[Tags = gender].Geometry.Palette`), else the item's own,
  as `armour export` takes it; `null` when the data has none.
- `class` and `record`: the entity class name and record GUID. `port`: the port it
  is worn on; `port_path`: the ports from the body down to it (the loadout tree,
  `["body_itemport", "Armor_Undersuit", "Armor_Torso"]`). `type`: `AttachDef.Type`.
- `material`: the `.mtl` the record names. `source_geometry`: the `.skin`
  (DataCore path); `geometry`: the package geometry path.
- `covered_zones`: the zone hashes of this piece that other worn items cover
  (`character::clothing::hidden_zones`, the engine's layer rule), sorted. The
  add-on hides the faces whose `starbreaker_zone` is in the list.
- `head_tags` (`pieces[]` and `rigid[]`): the tags the item publishes to the head items
  (`character::clothing::Clothing::head_tags`): for head wear
  (`SCItemClothingParams.Type` = `ClothingTypeHeadWear`) its `HairTag`
  (`snoopy_cap`, `hatHair`, `any`) and `maskFacialHair` when that is set; for
  any item its `AttachDef.Tags` `$tag+` tokens (a mask's `hatHair_mask`).
  Information only: `covered_objects` already applies them.
- `hidden_ports` (`pieces[]` and `rigid[]`): the item ports the item hides
  (`SCItemClothingParams.HiddenParts`; an undersuit the body's clothes ports, a
  full helmet `Head_ItemPort`), as in the data. `covered_ports`, `covered_objects` and
  `slots[].hidden_by` already apply them. The add-on reads them to take an item
  off with no call (WOR-1917): a rigid item that hides no port, publishes no
  `head_tags` and owns no port changes nothing else in the outfit (rigid items
  are not in the zone rule), so the outfit without it is the outfit less its
  entry. A block with no `hidden_ports` (an older program) takes the call.
  A rigid item that owns ports (a backpack) is also taken off with no call
  when its rows are empty: the result's `ports_given_back[]` (Character build)
  names the rows that come back (WOR-1983).

**Head wear swaps head items (WOR-1601).** A head item's gender sub-geometry
(`Female`) has tagged children: the hair's `snoopy_cap` (the cap under a
helmet), `hatHair` (a short cut under a hat), `hatHair_mask`, the beard's
`maskFacialHair`. The engine draws the first child, in data order, whose tags
are all among the `head_tags` of the worn items; a child with an empty path
keeps the parent's mesh; with none, the parent's mesh
(`character::items::HeadItem::selected`). A child that is not wrap-deformed
(LIVE: one `Standard` `_prop.skin`) is not exported and also keeps the parent's mesh. The package has a head item object
for each child mesh too (`character::items::head_item_variants`: same port
and record; own `.skin`, wrapped like the base), so a swap of head
wear needs no new `scene.blend`. Each head item mesh that is not the one drawn
is in `covered_objects`; the add-on hides it and shows it again when a later
outfit draws it. Brows and lashes have no tagged children and never change. A
package made before this rule has no variant objects: under a hat its hair is
hidden, not swapped. The GLB form writes only the drawn mesh.
A child's material is the item's `materialVariants` tree resolved with the
child's tags added (a `hatHair` cut under `hairVar_Red` takes the red hair
`.mtl`; the tree's `snoopy_cap` branch names none), else the child's own
`Material.path`, empty meaning the `.skin`'s own `.mtl`. It is never the
parent's: female hair names its `.mtl` on the gender node, and the RSI cap is
not hair. A child whose material is not its base item's (the cap) is not part
of the item's CHF slot, so the hair dye does not apply to it.

A rigid item (`character::rigid`, plan section 3.3 point 7: the backpack now,
the items on ports later) is not skinned to the character. It
has no `.skin` for any sex, so its geometry (`source_geometry`: its gender node's
if it has one, else its root's, a `.cdf` or a `.cga`) fits both sexes. It goes
only on a bone port: a port of `SItemPortDefAttachmentImplementationBone` with the
flag `body_attach` (the hands have no such flag and are not worn on). A required
port tag `$tag` matches the item tag `tag`. Piercings are not rigid items: each
piercing with a mesh has a wrap-deformed `.skin` for each sex and exports as a
head item (census test `crates/starbreaker-3d/tests/head_piercings.rs`).

- `owner`: the class of the piece that owns the port (empty: the body). `bone`:
  the port's bone (`Helper.Name`); it is a bone of the owner piece's skin, or
  with `owner_rigid` a node of the owner's mesh (a rifle on a backpack). The
  helper is the port's own, or its first sub-helper whose `Tags` are all on the
  wearer (`Female`) or the item (`AttachDef.Tags`: `shouldered`); a sub-helper
  with no tags is never chosen.
- `pendulum`: that helper's `SimulationParams`, or `null`. Recorded only: the
  item stays fixed to its bone.
- `item_helper`: the item's own helper that the engine puts on the port place
  (`ItemOffsetHelperName`: a bone of the `.cdf`'s `.chr`, or a node of the
  `.cga`); empty when the item root goes there. On a hand port it is the
  helper of the item's grip instead (below).
- `hand` / `carry_style`: on a hand port (flag `usegripdata`, e.g.
  `RightWeaponBone`), the hand (`RightHand` / `LeftHand`, the game's
  `EHandMode`) and the grip's `carryStyleID`; `null` on any other port. The
  port does not name its hand: its bone does, by its side in the actor
  skeleton's rest pose (the engine's character axes: +X right, +Y forward,
  +Z up). The item's first grip for that hand
  (`SEntityComponentCarryableParams.gripData.grips[]`, `handMode`) places it:
  the grip's `optionalHelper` (empty: the item root) lands on the bone, moved
  by the grip's `offset` from that helper. The character stays in its rest
  pose: no hold pose, no left-hand IK target.
- `bone_to_item`: the item root in the bone's space, 16 floats column-major, in
  the game's joint space (metres, Z up): the port `Offset` times the inverse of
  the item helper (on a hand port: of the grip helper times the grip offset). The
  package child's `offset_position` / `offset_rotation` and `local_transform_sc`
  carry it; the add-on places the item from `local_transform_sc` (below).
- `loadout`: a carried item's default loadout
  (`SEntityComponentDefaultLoadoutParams`, every level, depth first), as
  `entity export <item>` gives it: a rifle's magazine and sight. Each entry is
  `{object, class, record, port, parent}`: `object` is `<class>@<carry port>`
  (`<class>@<carry port>/<port>` for a class twice in one item), `port` the
  port on the parent, `parent` the item it hangs on in the loadout (the carried
  item, or another entry). A port that the worn loadout already fills keeps that item.
  Empty for an armour piece (a backpack). An entry with geometry is a package
  child (`entity_name` = `object`) with its mesh at its shared path in `Data/`,
  on its port helper of the parent (`parent_node_name`, with the port's
  offset); on an FPS weapon the helper takes the weapon's anchor rule, as in
  the weapon export (`crates/starbreaker-3d/tests/character_carry.rs`,
  `a_carried_weapon_keeps_its_magazine_and_sight`). Its scene parent
  (`parent_entity_name`) is not always `parent`: the child loader moves the
  parts of a node with no geometry and no NMC onto that node's parent and its
  attachment helper. A node that the loader skips (a shield) and a node with no
  geometry have no package child: their entry has only the fields above.
  An entry with a child also has the child's `mesh_asset`, `material_sidecar`
  and placement (`parent_entity_name`, `parent_node_name`, `local_transform_sc`,
  `source_transform_basis`), as a rigid item has.
- Placement of a rigid item and a loadout part: a swap writes no `scene.json`,
  so these copy the package child's fields of the same name, and the add-on
  places them as the `scene.blend` writer does (`character/gear_scene.py`): the
  anchor on the node object `parent_node_name` of the object
  `parent_entity_name` (a backpack's port node, a rifle's magazine helper),
  else on the bone of that name of the package armature from its head, else on
  the entity root; its local matrix is `local_transform_sc` (four columns;
  `source_transform_basis` `gltf_y_up`, Blender's axes). A rigid item on a body
  or garment bone has the root entity as `parent_entity_name`. In `scene.blend`
  each object of a package child has the child's `entity_name` as
  `starbreaker_entity_name` (as the add-on's own import stamps it), so the
  add-on finds a carried item by its `object` name: the same rifle can be on
  two ports, so its mesh asset does not name it.

The rigid item is a package child (`children[]`, `entity_name` = `object`):
its own mesh (and the skeleton of a `.cdf`) at its source path, shared like any
item mesh. Its `parent_node_name` is the port bone (with `owner_rigid`, its
`parent_entity_name` is the owner's object), and its `offset_position` /
`offset_rotation` are `bone_to_item` (translation, then an XYZ Euler rotation in
degrees, as for a ship port offset). In `scene.blend` the writer parents the
child's anchor to that bone of the package armature (`PARBONE`, with
`parentinv` taking it from the bone's tail back to its head), when no node of
that name exists. So the item follows the pose with no add-on step.

Hiding the zones in Blender: one Geometry Nodes modifier on each piece deletes
the faces of a boolean face attribute that the add-on sets from
`covered_zones` (`blender_addon/scripts/character_zone_modifier_probe.py`, measured in step C1 on the male body, 30 zones, and the CDS
undersuit, 3 zones: the visible face count equals the count from the
attribute; a swap takes about 4 ms. One object for each zone was correct too,
but its split costs 0.2 to 0.5 s for each piece at import and makes 30 objects
of the body).

The GLB form (`armour export --kind glb`) and `chf to-glb` leave out what is
covered, as before: no zone attribute and no `outfit` block.

## Player kits (WP-P2a)

`export_player` enables material shader graphs. Library consumers can select
the same decomposer option explicitly through `export_player_with_shader_graphs`.

`character::player::export_player` writes the GLB flavour of contract v2 with
`assembly_kind: "character"`. The default CHF of the requested gender supplies
identity and the body; the loadout XML supplies equipment. Visible skinned parts
carry the complete bind rig, including socket-only joints, and follow the root
rig by joint name. A visible skinned part becomes the root mesh when clothing
hides the head. No animation is baked into the bind pose. The CHF supplies head identity; the
loadout head subtree is excluded from the clothing pass to avoid duplicate heads.

`children[].port` (and the root part's `port`) describes its authored item port:
`{name, owner_entity, flags: string[], types: [{Type, SubTypes}], attachment:
"bone"|"skin", attach_bone, offset: {position: [x,y,z], rotation_degrees:
[x,y,z]}, item_offset_helper, select_tag}`. Offsets use native SC axes, metres and
Euler degrees. Skin attachments follow the leader pose, not the helper transform.
For bone attachments, align the item's named offset helper with the body joint
plus the port offset. Port flags, including `invis_p1` and `HeadWear`, are retained.
Logical items without geometry remain metadata-only children.

A personal weapon child nests its existing `fps_weapon` assembly: root asset
fields, `weapon_assembly`, `children`, and `animations`. Its `package_dir` resolves
its own animation sidecars; those are NOT body clips. Nested assets use `Data/PlayerItems/<child_id>/...` and nested manifests use
`Packages/PlayerItems/<child_id>/...`, all export-root-relative. This preserves
independent material/livery views of repeated items. References in their JSON
sidecars are rebased; original `geometry_path` and clip source paths stay intact.
Each nested provenance stamp lives under its own `package_dir`. `id` is instance-specific, even for duplicate items.

The additive top-level `player` object is:

```text
{
  gender, loadout, skeleton, camera_bone, root_motion_bone,
  hand_ports: [port],
  weapon_selection: [string]|null, spare_attachments: bool,
  weapons: [{entity, child_id, stow_port: port, mannequin_tags: [string], class_tags: [string],
             grip_data: SGripContainer, size, subtype,
             fire_actions: [{kind, fire_rate, fire_rate_rtpc: string|null, fire_fragment, stop_fragment, one_shot_fragment,
                             fire_helper, muzzle_helper, effect_helpers: [string]}],
             fire_fragments: [{fragment, guid, source, tags, frag_tags,
                               layers: [{animation, layer, loop, speed, blend_in, blend_out,
                                         exit_time, start_time, weight, joint_mask}]}],
             sounds: [{fragment: "select" | "deselect", trigger}],
             motion: {aim_seconds: number|null, eye_offset: {x, y, z},
                      setups: [{filters: {<kind of state>: value}, clips: [WeaponProceduralClipBase]}]}|null}],
  flashlights: [{entity, port, params: SCItemFlashlightParams,
                 projector_textures: {<lightCookie.path>: <package path>}}],
  motion: {unavailable_tag_definitions: [string],
    states: [{weapon_child_id: string|null, stance, move_speed_tag: string|null, first_person, tags,
    fragments: [{fragment, guid, source, tags, frag_tags, query_frag_tags, scopes: [string], first_layer,
      layers: [{clip OR blend_space, layer, additive: bool|null, missing?: true, loop, speed,
                blend_in, blend_out, exit_time, start_time, weight, joint_mask}]}],
    overlays: [index into motion.overlays], overlays_aimed: [index into motion.overlays]}],
    overlays: [{fragment, scope, first_layer, guid, source, tags, frag_tags, layers, procedurals}],
    rig: {aim_poses: {direction_joint, head_joints, layer,
                      joints: [{joint, rotation, position, primary, skip_in_look}]},
          limbs: [{handle, solver, root, end_effector}],
          ik_targets: [{handle, solver, root, end_effector, target, weight}],
          grips: [{weapon_joint, helpers: [string], targets: [string]}], weapon_motion_joint},
    breathing: {style: AudioBreathStyle, shoulder_joint,
                exertions: [{name, max_stamina, max_fullness, weapon: ProcBreathingGraphEntry}]}|null},
  blend_spaces: [{id, source, dimensions: [{name, min, max, authored_min,
    authored_max, cells}], examples: [{clip, alias, params, authored_params,
    playback_scale, direct_delta_motion, component?, missing?: true}], faces: [[example_index, ...]],
    components?: [id], selectors?: [{name, choose_blend_space, locked}]}],
  diagnostics: [{kind: "missing_clip", clip, fragment, tags, frag_tags, gender}]
}
```

The request may narrow the loadout: `PlayerRequest.weapons` keeps only the named
`WeaponPersonal` items (grenades and melee items are `WeaponPersonal` too; recorded as
`weapon_selection`, null = every weapon), and `spare_attachments` puts each kept
weapon's own default-loadout attachments (e.g. its magazine) into the wearer's empty
storage ports that accept them: ports flagged `inventory` and not `select`, whose
`types` list the item's `AttachDef` type and subtype (or no subtypes). Spares are
ordinary rigid children with their `port`.

`fire_actions` are the weapon's authored `SCItemWeaponComponentParams.fireActions`
(`kind` is the action's DataCore type; helpers name the weapon's own helpers).
`fire_fragments` are every option of the fragments those actions request, read from
the weapon's `SEntityComponentCarryableParams.enslavementAnimationDatabase` (the ADB
the game runs on the held item's own rig) with the weapon's `mannequin_tags` plus
`ADS`; options keep their authored `tags` / `frag_tags` for the consumer's state.
Layer `animation` names are the weapon's own clips (its `animations`).
`class_tags` are the weapon's own Mannequin tags (`AttachDef.mannequinTags`: class, type
and base) that `mannequin_tags` (`AttachDef.Tags`) does not name; `motion` is asked with
both. `sounds` are the ATL triggers of drawing the weapon (`select`) and of putting
it away (`deselect`), from the player's `SAnimatedCharacterComponentParams.soundDatabase`
with the weapon's `mannequin_tags` and `class_tags` and the tags of the audio scopes that the action
controller gives the fragment; a fragment without a sound for the weapon is left out.
`weapons[].motion` is how the weapon moves before its holder, from the record that
`SCItemWeaponComponentParams.proceduralAnimationRecord` names (null: the weapon has none).
`setups` are its set-ups in their order, each with the clips verbatim (`__type`:
`WeaponProceduralClipPose`, `…Sway`, `…HandsOverlay`, `…Lean`, `…Raise`); for each type the first
set-up counts whose `filters` the holder's state meets, `filterByMotionSpeed` being
`MotionSpeed` and `Any` left out. The clips' axes are the game's (X right, Y forward, Z up),
their angles degrees; a pose's `position` is in metres, the offsets of the others in centimetres.
`aim_seconds` is `aimAction.zoomTime` (null: the weapon's aiming action has none), `eye_offset`
(metres, the weapon's axes) what is added to the way of the eye when aiming, which goes ahead by the place of the
sight's helper on the weapon: `adsCameraOffset` of an attached item, else the weapon's `defaultAdsCameraOffset`.

`flashlights` lists every loadout item that carries the game's personal light, the
`SCItemFlashlightParams` item component (in LIVE 4.10.2 the worn helmet): `entity` is
the item record, `port` its loadout port name, and `params` the component verbatim
(`localPlayerParams` / `otherParams` / `legacyParams` light parameters, `helperName`,
`helperOffset`, `helperDirection`, `activationTag`, ...). Every `lightCookie.path` the
params name is packaged like a scene projector gobo (BC6H as `.exr`, anything else as
package `.dds`, at the export's texture mip) and mapped in `projector_textures`; a
cookie the archive cannot supply is absent from the map. Interpreting the parameters
(units, which split applies to which viewer) is the consumer's job.

The camera binding is the `HeadCam` literal in StarCitizen.exe; the Player entity's
DataCore audio-listener bones corroborate the joint but do not define a camera
binding. The exporter keeps this in one named constant and validates the joint.
Root motion uses the skeleton's parentless joint, not a copied bone name.

`motion.overlays` are what the other scopes of a fragment play at the same time as its
base: the aim poses, the hands' and the arms' poses of a held weapon, each from its own
animation database entry. A scope takes part when the action controller gives it tags of
its own (`scope_LookAimPose`), the fragment's definition lists it, and the entry chosen
for the state's tags and the scope's tags names a tag of the scope; without such an entry the scope
plays nothing. `first_layer` is the scope's first animation layer in the actor's stack:
an entry's `layers[].layer` counts from it, for overlays and for `fragments[]` alike, and
layers are applied in that order, the body's own (0) first. Entries of equal content are one
overlay; one may hold `procedurals` alone. `overlays_aimed` is the same list asked with the tag of
the raised weapon (`ADS`), while its holder aims. These are kept verbatim; the one that decides a pose is `IKLayerWeight`:
the weight of the scope's layer `ScopeLayer` is read each frame from the joint
`ControlJoint` (`Invert`: one minus it).

`motion.rig` is what the wearer's skeleton parameters (`.chrparams`) and the player's
DataCore actor component say about these poses. `aim_poses.joints` lists how a directional
clip moves each joint: `rotation` and `position` are `additive` (the clip's pose relative
to its middle one, on top of the pose below), `override` or `excluded`; `skip_in_look`
joints are left alone by a look pose. `direction_joint` is the joint whose forward axis is
the direction a pose of the clip stands for; the last `head_joints` joints up to it share what is still
missing to the wanted direction. `aim_poses.layer` is the component's `aimIKLayer`.
`limbs` is the body's `LimbIK_Definition` from its skeleton parameters.
`ik_targets` are the animation-driven limb solutions in their order of evaluation: the
limb from `root` to `end_effector` goes to the joint `target` by the weight that the joint
`weight` carries (its position's native X). `grips` name the targets that a held weapon
moves: the first of `helpers` that the weapon on `weapon_joint` has, in the
space of the actor, replaces the place of each joint of `targets`. That binding and its
names are in StarCitizen.exe, not in the data; `rig.rs` keeps them in one constant.
`weapon_motion_joint`, also from there, is the joint that `weapons[].motion` moves, in its
parent's axes: it carries the weapon and the hands' targets.

`motion.breathing` is how the player's breath moves that joint, the same for every weapon (null: the player has no
breathing). `style` is the first style of the player's breathing suite, the one a healthy player breathes in, as authored:
its curves give the oxygen use for a stamina, and for that the seconds of half a breath and the depth. `exertions` are the
set-up's in their order, by falling `max_stamina`, each with its entry for the joint; the entry's curves (over a breath,
0 to 1, in and then out; X, Y, Z in the weapon's axes; metres and radians once multiplied by `magnitude` or, aiming,
`magnitudeADS`) stand in the place of their references. An entry that is `relativeToShoulder` turns the weapon about
`shoulder_joint`, whose name is in StarCitizen.exe. Curves are Bezier: `points` hold handle, key, handle for every key.

A directional clip (`.aim`) is exported as a loose clip whose frames are poses, not
moments: its sidecar has `directional: "aim"` or `"look"` (from the path tokens of the
skeleton parameters). The poses are frames 0 to `frames`, in three rows (up, level, down)
of equally many, 15 or 21 in LIVE 4.10.2; the middle one looks straight ahead. The
direction of each pose is that of the direction joint in it, because not every set has
regular angles.

Body animation sidecars retain the existing `bones`, CRC keys, time arrays and
Blender-axis sample convention. New fields are `additive`, `cyclic`, `asset_flags`,
`duration` (seconds), `source_skeleton_path`, and `root_motion: {bone, space:
"sc_local", start, end}`, where each endpoint is `{position: [x,y,z], rotation:
[w,x,y,z]}` in native SC local axes/metres. Asset flags come from IvoAnimInfo (CAF)
or the embedded AnimInfo in DBA metadata: bit 0 additive, bit 1 cyclic. Controller
compression flags and clip filename suffixes are not additive signals.

The Mannequin resolver selects the first ordered fragment whose global and
fragment tags are subsets of the query, following ADB sub-database routing.
Fragment names come from imported FragmentDefs; locomotion/selection categories
come from their fragment-tag group schemas. Each resolved layer retains its source
layer index and sequencing times. Empty animation entries are omitted. A zero
speed or weight remains zero. `loop` is the Mannequin request; `cyclic` is the asset
flag, and the two are distinct.

Blend-space examples keep authored SetPara values; absent parameters come from
root displacement/duration and direction in the initial root frame, including
PlaybackScale for speed. Dimensions expose both authored grid bounds and bounds
expanded to include the actual samples. LIVE data has samples outside its grid
(e.g. ±pi samples with ±3.141 bounds); clamping them would corrupt interpolation.

Default selection is alphabetical among DefaultLoadouts that contain a personal
weapon on a bone stow port. In LIVE 4.10.2 this selects `Brightsky.xml`, not the P4-AR
PVE loadout named in the brief. Request the PVE loadout explicitly to verify that
weapon; no entity/loadout-name special case selects it.

All actor queries, unarmed and per weapon, include the untagged speed state and
every authored `moveSpeed` tag variant. Body locomotion
fragments must have their own motion schema and animate the actor root scope;
fragments requiring an external item's animation scope are excluded. Stow queries
use the port selection tag independently of the carry locomotion base. `scopes`
retains the controller's resolved scope binding, including first-person overrides.
Missing imports for unrelated tag definitions are reported in
`motion.unavailable_tag_definitions`; missing registered body clips are diagnosed as described below. Malformed assets
and decode errors remain fatal.
Combined `.comb` spaces retain component topology, component IDs and selector
dimensions; consumers must evaluate selectors before interpolating each component.

Missing clips do not alter fragment resolution. A selected layer retains its
authored `clip` and gets `missing: true`, `additive: null`; it has no sidecar or
root animation index entry. Each affected fragment contributes a deduplicated
`player.diagnostics` entry with its authored tags, fragment tags and gender.
For blend spaces, a missing example is marked `missing: true`; its unavailable
root-derived parameters remain null, and layers referencing that space are marked
missing. Authored sample parameters, faces and all fragment timing are retained.
Consumers must not attempt to play missing layers.

Source resolution follows recursive chrparams `$Include`, `#filepath` wildcard
chains and every registered `$TracksDatabase`, without filtering DBA clip names
by gender directory. A `$TracksDatabase` rule with a wildcard (`body/*/*.dba`)
finds the databases that its path matches and, as the client does, those directly
in the folder before the first `*` (`body/use.dba`). The latter come last: a clip
name that is in several databases is the first one's, in path order.
This allows authored cross-rig source sharing. Inspection of
LIVE 4.10.2 female chrparams found no includes or male search roots; its registered
female DBAs contain no male_v7 entries. The shared selection ADB references
`pistol_alerted_stand_select_01_fp_add`, but only the male loose CAF exists and the
female remap list supplies no mapping. It is therefore reported as missing,
without borrowing a male clip or substituting another fragment. The verifier
prints this sidearm diagnostic; missing clips in required stand FP/3P unarmed or
stocked-rifle idle, movement, select or deselect states fail verification.

The motion base is shared actor state, inferred once across matching weapon-tagged
options in all participating fragment schemas with a `MotionBase` group. That
same base is included in every participating fragment query; a movement fragment
need not repeat a weapon tag to inherit the association authored by idle. Stow
selection remains independent. If the current stance has no weapon/base
association, the association lookup considers other authored stance tags while
retaining the weapon, speed, first-person and skeleton context. Actual fragment
resolution continues to use only the requested stance. This is needed because
LIVE rifle/base associations are authored for stand but reused by crouch.

No locomotion base name is hard-coded. The inspected weapon DataCore grip motion
bases describe carry poses, and its enslavement ADB has no motion-base mapping;
the shared player motion ADB supplies the locomotion association. The schema is
unchanged. Consumers should select `move_speed_tag` alongside stance and view mode.
The verifier requires every armed standing state to have looping movement queried
with the same base as its idle and validates all clip/blend-space references.

## Audio (WP-A1)

`player.footsteps` in a player-kit scene carries its equipped `FoleyFootstepDefinition` with the source
field names, `definition` (record name), `item` (entity or null), resolved `footBones` names and
`default_surface`: the client's foley fallback (`metal_dense`), a row of the definition's own surface map, for an
untyped hit or a type without a row. Its `jump_landings` rows carry the default jump's
`min_speed` in metres per second and the primary `{trigger,bone}` of each view's landing fragment;
`jump_takeoff` (or null) has the same `first_person` and `third_person` entries for the takeoff.
The trigger dictionary and Ogg payloads include the footwear, surface, takeoff and landing triggers.

A decomposed package carries the game's audio for what it contains: `Packages/<package name>/audio.json` and the
media it references under the shared `Audio/` root (`Audio/<media id>.ogg`, `Audio/ir/<media id>.f32`), reused
between packages like `Data/` (file kind `AudioAsset`). Writer: `crates/starbreaker-3d/src/decomposed_audio.rs`
(post-pass of `write_decomposed_export`) over `crates/starbreaker-wwise` (`library`, `playable`, `mix`, `manifest`,
`convolution`, `datacore_effects`). Game audio is game data: it is decoded only into packages, caches and `out/`,
never into git.

### Where the triggers come from

The writer collects every ATL trigger the package references:

- `interiors[].audio_spots[]` and `interiors[].audio_areas[]` (placed audio, below);
- clip sources' `audio_events[]` (`Packages/<name>/animations/*.json`, see [Animation Records](#animation-records));
- the sound effects of every entity class the scene places (`placements[]`, `entities[]`, `lifts[]`, the root entity,
  `children[]` whose `entity_name` names a class record);
- the audio-trigger fields of the item components the viewer plays on the item's own actions (`SCItemFlashlightParams`,
  `SCItemWeaponComponentParams`), of the classes above and of the items in `player.flashlights[]`;
  - the `sounds` of a player's weapons (`player.weapons[]`);
  - the engine events of the ship root, installed thruster items and placed points (`engine_audio.emitters[]`).

Every trigger is resolved, playable or not; an unresolvable one keeps a `status` and `reason`.

### Engine audio

`audio.json.engine_audio.emitters[]` gives each audio object's `events` by role. `start`, `play`, `stop`
and `shutdown` follow power. The boost and spool roles have their own events. Optional events are absent
when the record leaves them empty. `group` is the DataCore thruster type. Legacy group declarations carry
`inactive: true` on ships using the newer model. Their trigger lookup results remain available.

A thruster uses its `port_path`, optional `bone` and offsets in the item frame. A placed point uses
`point: { interior, entity_id, position, room }` with a container-local position in metres. The scene
holds the point overrides as `interiors[].vehicle_audio_points[]`. An emitter without a port or point uses
the ship frame. `switches` maps Wwise group names to authored values. `parameters[]` names each RTPC
and its input, with defaults, player-only flags and smoothing settings when authored. The manifest's normal
trigger and media dictionaries supply playback. A payload referenced by several emitters uses one media ID.
`engine_audio_report` records the number of triggers, playable triggers and additional media files and bytes.
An exported vehicle without engine events records `status: "no authored engine audio"`.

### Placed audio (`interiors[].audio_spots[]`, `interiors[].audio_areas[]`)

Recognised by DataCore component type (`AudioTriggerSpotParams`, `AudioAreaAmbienceComponentParams` under the entity's
`PropertiesDataCore`), never by class or name. Positions are container-local, like `lights[]`.

| Field | Spot | Area | Meaning |
|---|---|---|---|
| `entity_id`, `name`, `class_guid`, `parent_entity_id` | yes | yes | the `.soc` entity |
| `position` | yes | yes | container-local metres |
| `extra_positions` | yes | | positions of linked entities without a trigger: the other points of a multi-position spot |
| `play_trigger`, `stop_trigger` | yes | yes | ATL trigger names |
| `room` | yes | | `AudioPropagationComponent staticApcRoom` |
| `links` | yes | yes | `EntityLinks` targets; an area's links are the spots it governs |
| `params` | yes | yes | the class component's fields with the instance's overrides on top; nested values flattened with dots (`audioRTPCAreaFadeRtpc.rtpc`) |
| `shapes` | | yes | the area's extent: the `AreaShape` segments that list it, in the `room_volumes[]` form |

`room_volumes[]` records gain `room_class` (the room entity's `EntityClassGUID`). Clip sources gain `audio_events[]`:
`{ time (normalised), dir: forward | reverse | both, trigger, bone, offset }` from the rig's `$AnimEventDatabase`
(`audio_trigger` plays forward over `time`, `audio_trigger_reverse` backward, `audio_trigger_bothdir` either way).

### `audio.json`

```jsonc
{
  "version": 1,
  "emitters": { "spots": 610, "areas": 8 },
  "triggers": { "<ATL trigger>": {
      "event", "bank", "duration_type", "duration_s": [min, max], "radius_max",
      "status": "playable | no_media | event_missing | bank_missing | not_in_atl", "reason",
      "play": [ { "root": <node>, "delay_s", "fade_in_s", "context": <props> } ],
      "other": [ { "action_type", "target", "delay_s", "fade_s" } ],      // 0x01xx stop, 0x02xx pause, 0x12xx set state, 0x19xx set
                                                                          // switch, 0x1Axx break (no further item or pass) ...
      "rtpc_dependees": [ "<ATL RTPC>" ] } },
  "nodes": [ {
      "id": <HIRC id>, "kind": "sound | random | sequence | blend | switch | mixer", "children": [<node>],
      // own properties (Wwise adds them down the tree): volume_db, pitch_cents, lpf, hpf (0..100), make_up_gain_db,
      // game_aux_send_db, output_bus_volume_db, initial_delay_s, random: [[prop, min, max]], rtpc: [<curve>]
      // inherited by override (nearest node up the chain): bus, use_game_aux, user_aux; spatial (panned: listener-
      // relative routing and a spatialisation mode other than none) and attenuation (that same positioning override's
      // AttenuationID when its attenuation switch is on) come from one positioning override
      // sound:    media, source_plugin, loop_count (0 = forever), language_specific
      // random:   weights, avoid_repeat, shuffle, continuous, loop_count, reset_each_play, transition, transition_s,
      //           transition_random_s, global (one history for all game objects; else one per object)
      // sequence: restart_backward, continuous, loop_count, transition ...
      // blend:    layers: [ { rtpc, children: [[child index, curve points]] } ] (x the RTPC value, y linear gain 0..1)
        // switch:   group_type, group_id, default_switch (children = the default branch)
        //           switch_branches: { "<authored switch value id>": [<node>] }
  } ],
  "attenuations": { "<id>": { "max_distance", "cone", "volume_dry", "volume_aux_game", "volume_aux_user", "lpf",
                              "hpf", "spread", "focus" } },          // each { scaling, points: [[x, y, interp]] }
  "buses": { "<id>": { "name", "parent", "aux", "voice_volume_db", "bus_volume_db", "make_up_gain_db", "rtpc",
                       "rtpc_default_db", "rtpc_without_default", "state_groups",
                       "effects": [ { "slot", "id", "plugin", "kind", "bypass", "convolution", "ir_media", "gain_db", "eq",
                                      "limiter", "meter", "rtpc", "state_bypass" } ] } },
  // eq:    { bands: [ { filter: lowpass | highpass | bandpass | notch | lowshelf | highshelf | peaking, gain_db,
  //          frequency_hz, q, on } x3 ], output_level_db, process_lfe }
  // meter: { attack_s, release_s, min_db, max_db, hold_s, infinite_hold, mode: peak | rms, scope: global | game_object,
  //          apply_downstream_volume, game_parameter (ATL name), game_parameter_id }
  // rtpc:  curves on the effect's own parameters: param "fx_param_<plugin parameter id>", accum (1 exclusive,
  //        2 additive, 3 multiply), scaling (2 dB, 3 log10)
  // state_bypass: [ { group, states: [state ids in which the bus's state group bypasses this slot] } ]
  "media": { "<id>": { "file": "Audio/<id>.ogg", "codec", "channels", "rate", "seconds", "source", "error" } },
  "rtpcs": { "<ATL RTPC, or the id in hex>": { "wwise_name", "min", "max", "default", "wwise_default" } },   // ATL / Init.bnk STMG defaults
  "environments": { "<ATL environment>": { "aux_bus", "record", "size": [min, max], "interiority": [min, max],
      "impulse_response": { "media", "file": "Audio/ir/<id>.f32", "channels", "layout": "speakers | ambisonic",
                            "rate", "frames", "peak_db", "header_peak_db", "t20_s", "t30_s", "onset_s" } } },
  "environment_records": [ { "environment", "record", "size", "interiority" } ],
  "rooms": { "<room GUID>": { "name", "class", "volume_m3", "size_m", "interiority", "environment",
      "selection": "explicit | inferred_in_range | inferred_nearest_range | none", "candidates": [<environment>], "rule" } },
  "entity_classes": { "<class GUID>": { "name",
      "effects": [ { "on": "trigger | tag", "tag", "tag_path", "label", "trigger", "bone", "offset", "multi_position" } ],
      "actions": [ { "path", "trigger" } ],
      // path: the DataCore field that names the trigger, each component and list entry by its type
      //       ("Components[SCItemWeaponComponentParams].fireActions[SWeaponActionFireRapidParams].startFireAudioTrigger"),
      //       or "soundDatabase.<fragment>" for a sound of player.weapons[].sounds
      "door": { "events": { "<open | close | opened | closed | opening | closing | override_* | locked | unlocked>":
                              { "group", "tag", "tag_path" } },
                "sounds": [ { "group", "trigger", "helper", "offset", "looped" } ] } } },
  "root_entity_class": "<class GUID>"
}
```

Rules a player follows (all values are the game's; nothing is chosen per asset):

- **Trees.** A Play action plays its `root` after `delay_s`. Random containers pick by `weights`, avoiding the last
  `avoid_repeat` picks; sequences play in order. `continuous` containers chain their items (`transition`,
  `transition_s`) and loop `loop_count` times (0 forever); step containers play one item per play. Blends play every
  child at the gain its layers' curves give at the RTPC values (several layers multiply); switches their default
  branch. A sound plays `loop_count` times (0 forever). A `global` container keeps one sequence / avoid-repeat history;
  otherwise each emitter keeps its own. A continuous container's `transition_s` follows its `transition_time` curves: a
  weapon's container has 0 there and takes the seconds between two shots (60 / `fire_rate`) from the parameter its fire
  action names, `fire_rate_rtpc` (`player.weapons`). `initial_delay_s` delays the node's start. Curve interpolation
  between two points follows the left point's shape (`mix::evaluate`: Wwise's `AkInterpolation` forms) in the stored
  units.
- **Gains.** A voice's volume is the action `context` plus every node's own `volume_db` / `make_up_gain_db` /
  `output_bus_volume_db` from the root to the leaf, plus each node's `random` draw, plus its `rtpc` curves at the voice's
  RTPC values (ATL `default` unless the player drives the RTPC: a spot's `Volume` and `Pitch`, an area's and its spots'
  `area_fade_distance`, the listener-relative `Azimuth` and `Listener_Cone`), plus the bus chain (`voice_volume_db` +
  `bus_volume_db` + `rtpc_default_db` + `gain_db` of Gain effects), plus the attenuation's `volume_dry` curve at the
  emitter distance (a spot's distances scaled by its `attenuationScalingFactor`). Curves with `scaling` 2 (dB) store
  `10^(dB/20) − 1` (0 is unity, −1 silence; the banks' values hit round dB exactly). Pitch adds in cents the same way.
- **Reverb.** A voice whose node has `use_game_aux` sends to the environment of the room it is in (`rooms[].environment`
  → `environments[].aux_bus`), at its summed `game_aux_send_db` plus the attenuation's `volume_aux_game` curve. An
  environment's aux bus runs a Wwise Convolution Reverb (`buses[].effects[].convolution`: wet, dry, pre-delay) over
  `impulse_response` (interleaved little-endian `f32`, time domain, rebuilt from the plugin's partitioned bfloat16
  spectra; `starbreaker_wwise::convolution` documents the layout). With `layout` `ambisonic` the channels are sound-field
  components (the omnidirectional one first), which a player decodes to its speakers; a package without the field has
  speaker channels.
- **Limiter.** A bus's Wwise Peak Limiter (`buses[].effects[].limiter`: `threshold_db`, `ratio`, `look_ahead_s`,
  `release_s`, `output_level_db`, `process_lfe`, `channel_link`; the master bus carries one) limits that bus's mix.
  Its parameter block has no attack: the look-ahead is the time it has to reach a peak's gain, so its output stays
  within `threshold * (peak / threshold)^(1 / ratio)`. An effect with `bypass` is not applied; an effect with
  `state_bypass` is on or off by the game's state.
- **Effects in slot order.** A bus runs its effects by `slot`. A Parametric EQ's bands take their parameters from
  `eq`, changed by the slot's `rtpc` curves at the RTPC values (Wwise Parametric EQ parameter ids, as the banks'
  curves show them: band b's gain `5b+1` (dB), frequency `5b+2` (log10 Hz), Q `5b+3`, on `5b+4`; the output level
  15). A Meter measures the bus's signal at its slot (peak or RMS), follows it with its attack, hold and release
  within `min_db`..`max_db`, and writes the value to `game_parameter`.
- **Side-chains.** A game parameter a meter writes moves every curve on it: bus `rtpc` gain curves (`volume` on the
  bus's input; `bus_volume`, `output_bus_volume`, `make_up_gain` on its output) and effect parameters. Its `rtpcs[]`
  default is its value while no meter writes it (the curves' values there are in `rtpc_default_db`).
- **Doors.** A class with `SCItemDoorParams` carries `door`: each event names the effect group it plays
  (`<Event>EffectGroup`) and the entity-effect tag it fires (`open`, `close`, `opened`, `closed`, `locked`, `unlocked`,
  the `override_*` forms) or holds while it lasts (`opening`, `closing`: `SCItemDoorEffectParams`; the tag plays the
  class's `effects`). `sounds` are the class's effect-core sound nodes (`SEntityEffectCoreParams` →
  `SEffectParamsNodeSound.SoundParams`) with a trigger, by `group` (`SoundParams.tag`): an event plays the sounds of its
  group at `helper` + `offset` — once, or while the state lasts when `looped` (`opening` / `closing`). A node's
  `Enabled` is its state at spawn, not a filter (the door records author nearly every node disabled). Events with
  neither a group nor a tag are left out.
- **Rooms.** `rooms[].environment` is the room class's `AudioPropagationParams.audioEnvironment` when set; else the
  `AudioEnvironment` record whose `interiority` range holds the class's `physicalEncapsulationValue` and whose `size`
  range holds `size_m` = cube root of the room's volume (the nearest range when between ranges). The size metric is
  the exporter's reading of the records' ranges (metres); the engine's own metric is not in the data, so `selection`
  says which rooms are inferred (and `candidates` lists the records their encapsulation allows).

Open items (not derivable from the data; not applied): the engine's room-size metric (above), the mapping of Wwise LPF/HPF amounts (0..100) to cut-off frequencies,
spread and focus (bus `lpf` / `hpf` / `output_bus_lpf` / `output_bus_hpf` curves are exported but have no cut-off
mapping), compressor and RoomVerb / delay effects, bus-to-bus ducks (`ducks`; none target the C2 / hangar chains),
state groups (the game sets states at run time; `state_bypass` names those that switch an effect), LFO modulators, switch values other than the default, and the two zero words at offset 40 of an
impulse-response header.
## Cockpit seats and access points (WP-P6)

Loadout children may carry `interaction_points`, `seat`, and `seat_access`.
Interaction points use the same shape as interior points. A child helper's
matrix is published in the child's CryEngine geometry frame (column-major,
metres). Authored angular limits are degrees. The point overrides its shared
interaction's display name when the point authors a nonempty localization key.

`seat` describes an `SCItemSeatParams` child. It includes its class,
transition, and control templates, attachment, look limits, dashboard controller,
camera, usable exit-validation rule, IK targets and ordered player fragments.
`seat.actor_iks` and the non-seat child's `actor_iks` carry the animation controller's
`{limb, bone, blend_time, align_end_effector, is_foot}` entries. The bone belongs to the
child that declares the binding. The limb handle resolves against `player.motion.rig.limbs`.
`is_foot` identifies the paired ankle and heel IK chains in the player skeletons and their
`.chrparams`. An older seat entry carries the limb and bone alone.

`seat_joint_controls` carries linear player-input curves on a child with actor
IK targets. Each curve names its joint, variable and native axis (0 to 2 for X to Z),
plus whether it drives rotation or translation. It carries the input endpoints
(`from_start`, `from_end`), output endpoints (`to_start`, `to_end`, in degrees
or metres), input bounds (`minimum`, `maximum`), `default`, and the authored
`interpolation` type and `time` in seconds.

`attachment.type` selects the named helper on the seat item (`Seat`) or its
host (`Host`). The immediate port owner supplies `can_drive` through the
user FlightController priority group, including on an attached vehicle.
The exporter uses the owner's vehicle XML or, for a port without an XML
role, its DataCore item-port controls. Observe-only is a crew role. A usable
controller without a user definition supplies no flight grant. A seat port
without either definition leaves `can_drive` null. The dashboard's port is
resolved through the same owner's usable group tags and used to annotate that
dashboard's animation clips from its authored ADB.

`seat_access.entrances` carries authored conditions, linked gateways, enter and
exit transitions, and the resolved `seat_port_path` under the same loadout
owner. A missing target remains null. `seat.user_fragments` identifies the
resolved player ADB fragment and requested tags for each state and look layer.
SubADB tags constrain resolution and are retained on their fragments.
An animation-driven seat without templates uses its own class-tagged options
from the player ADB. A body transition must match its state tag along with any
entrance tags it requires. An untagged body Idle can hold the occupied pose
while the seat rig runs Deploy and Retract.
`layers[].animation` names a logical player clip, and `procedurals` retains the
authored type, blend and parameter tree.

The separate player-clip archive has `Packages/player_clips/scene.json` first,
with the skeleton identity, unsupported or missing requests and the usual
`root_entity.animations` index and sidecars. It contains no mesh or texture
dependencies. Clip names are requested as a deduplicated, case-insensitive set.

### Interior ladder placements

An interior placement whose entity class has `LadderComponentParams` can carry a `ladder` object.
`definition` holds the class component with scalar settings, mount radii and middle access points overridden by the .soc placement.
One of those settings, `autoDismountOnHighestMidPointWhenNoTopAvailable`, says that a climb up ends at the highest middle
access point of a ladder without a top exit.
`motion.config` holds the player actor's LadderConfig V2. `motion.actions` holds the unarmed end and
middle mounts, climb, look, slide and dismount fragments selected from the player's third-person
Mannequin database. The `slide_enter_left` and `slide_enter_right` rows retain the authored entry,
loop and `SlideEnterFinished` event. The `dismount_mid_left_*` and `dismount_mid_right_*` rows step off
at a middle access point, with the foot that the last word names on the higher rung;
`dismount_left_*` and `dismount_right_*` do that at the top. The game has no such clip to the front. The separate `slide_loop` row references the subsequent cyclic
clip so clients can request it through the same clip list as the other actions. The look rows are
manually sampled, like the climb loop. `jump_launch` selects the back-hop sample of the unarmed
`MotionJumpV2` blend space. `jump_fall` carries the cyclic `MotionFallV2` post-jump pose.
Action layers use the same animation, timing and procedural
metadata as the seat records. Clients request the body clips using the separate player-clip archive.

### Preserved authored projectors (WOR-1064)

Scene version 2 has an additive `interiors[].projectors[]` field. This is source
metadata. Existing consumers can ignore it. It creates no mesh. The shader graph
contract is unchanged.

Each entry contains `source_soc`, `source_chunk_id`,
`source_to_container_transform`, `authored`, and `refusals`. The source SOC and
chunk ID plus `authored.record_offset` identify a record within one container
instance. Array order retains source record order, **not a proven render order**.
Repeated container instances retain their own projector arrays and transforms.

`authored` decodes the 136-byte IncludedObjects type-16 layout:

| Byte range | Field | Representation |
| --- | --- | --- |
| 0..4 | record tag | little-endian u32, 16 |
| 4..52 | `authoring_bounds` | min/max, each XYZ f64 |
| 52..64 | `unknown_header` | 12 unchanged bytes |
| 64..96 | `rotation_xyzw` | four f64 values, no normalization |
| 96..120 | `position` | three f64 values |
| 120..128 | `source_size` | positive f64; the projection cube half extent where `projection_box` is set |
| 128..130 | `material_index` | u16 index into this chunk's material table |
| 130..136 | `unknown_tail` | six unchanged bytes |

`material_path` retains the exact referenced table string, including the absence
of an extension. It is a source reference, not a shared exported material asset.
An out-of-range or empty reference is an error, not a default material.

The position and quaternion use the SOC's local CryEngine basis. The container's
`container_transform` positions that frame in the assembly. The separately
retained `source_to_container_transform` carries the existing non-item-port
delta: apply it after the authored local placement and before the container
transform. The original f64 fields remain unchanged. The AABB is in the original
authoring frame and can have a different origin; do not use its centre as the
local projector position. No Blender axis conversion is baked into these fields.

`unknown_header` and `unknown_tail` are deliberately uninterpreted.

### Projector composition fields (WOR-1065)

Additive fields on each `interiors[].projectors[]` entry (scene version unchanged;
older readers ignore them):

- `projection_box`: `{ "half_extent": f64, "evidence": "direct" | "authoring_frame" }`
  or `null`. The game's Decal pass projects inside the local cube
  `[-half_extent, +half_extent]^3` placed by `position` and `rotation_xyzw`.
  It is set only when the record's stored AABB is exactly that rotated cube of
  `source_size`, in the record frame (`direct`) or in the chunk's fitted authoring
  frame (`authoring_frame`); 409,902 of 409,940 LIVE records. Projection rules
  (UV axes, depth falloff, angle fade, blend targets):
  `docs/retirement/projector-composition.md`.
- `material_sidecar`: export-root-relative path of the material sidecar written
  for `authored.material_path` (the same sidecar format as mesh materials), or
  `null`. With shader graphs on its submaterials also carry
  `declared_param_defaults` (see [Material Sidecars](#material-sidecars)); the
  add-on refuses a decal parameter that is neither authored nor declared
  (`projector_param_missing:<name>`).
- `refusals`: the inputs this record cannot supply. Always
  `projector_unknown_fields`, `projector_instance_opacity_unavailable` (the pass
  multiplies by a per-instance opacity no field carries) and
  `projector_draw_order_unproved` (overlaps blend in submission order; the array
  keeps source order, not a proved render order). Also `projector_box_unproved`
  when `projection_box` is `null`, and `projector_material_unavailable` when
  `material_sidecar` is `null`. The former `projector_receiver_composition_unavailable`
  code is no longer written.

Receivers are not listed: the pass affects any opaque surface inside the box,
so a consumer evaluates the box per surface point. The Blender add-on draws each
projector on decal meshes when the scene setting `starbreaker_projected_decals`
is on (the default): the receiver faces inside the box, with a copy of the
receiver material that composes the decal before lighting (WOR-1630; it no
longer chains every projector into the shared receiver material). It supplies
the two runtime inputs above by the owner's compatibility rule (WOR-1078:
instance opacity 1, source order for overlaps), names them on each composed decal and
counts those decals apart from proved routes
(`docs/retirement/projector-composition.md`). The scene.json fields and their
refusals do not change. Bundled GLB does not render these records.

`interiors[].projector_refusals[]` records rejected source records or chunks.
Each entry has `source_soc`, `source_chunk_id`, and `refusal` with
`record_offset` (chunk-relative, or `null` for an unsupported whole chunk) and
`reason`. A `projector_record_invalid` reason rejects only that fixed-size
record. `projector_section_boundary_unknown` refuses all projectors from that
section. `projector_serialization_version_unsupported` and
`projector_chunk_layout_unsupported` refuse the corresponding source layout.
Geometry recovery and unrelated SOC chunks continue. Consumers must not
interpret a refusal offset as a decoded projector or draw-order value.

See `docs/retirement/projector-record-layout.md` for the scoped LIVE validation.

### Usables

A placement in an interior (placed there, attached by a loadout, or promoted to a child) carries `usable` when its
entity class has `SActorUsableParams` with a slot that the player can use: a sofa, a bed, a chair at a desk. All of it
follows from the class, except that `points` leaves out what the placement's own `interaction_points[]` lack. No class,
archetype or interaction is treated by name.

- `archetype` is the name of the `UsableArchetype` record (`Seat`, `Bed`). Absent when the class names none.
- `slots[]` are the `alignmentSlots[]` that have a link (`linkMode` other than `NoLink`), are not closed to players
  (`canPlayerUse` false) and have a use, in authored order.
  - `helper` is the node of the class's geometry that is the place (`helperName`).
  - `points` are the interaction points of the slot, as values of `interaction_points[].index`. They are where the
    slot is chosen from; that a point offers the interaction of a use is not implied. A slot can have none.
  - `fragment_tags` is the slot's own `fragmentTag`, split.
  - `view_limits` holds `min_yaw`, `max_yaw`, `min_pitch` and `max_pitch` in degrees (`viewParams`). A limit that is not
    authored is absent.
  - `holster_weapon` is `enterParams.holsterWeapon`.
  - `exit` is what ends a use (`exitParams`): `interaction` (`exitInteraction` by `Name`, absent when none), `on_input`
    (`inputExit`) and `on_movement` (`exitOnMovement`).
  - `uses[]` are the use channels that lead to the slot and that an interaction starts, in authored order; of several
    channels of one interaction, the first. `interaction` is that interaction's `Name`. `stance` is the channel's, else
    the use slot's, else the alignment slot's; `Unset` counts as none, and without any the key is absent.
    `actions[]` are the player's fragments.

An action has the shape of an entry of a seat's `user_fragments`, resolved from the same third-person database of the
player's actor. `state` is `enter`, `idle` or `exit`. `query_frag_tags` are the tags it was asked with: the usable's, the
channel archetype's, the use slot's, the slot's and the channel's own, then `targetstance_<stance>` and `enter`, or
`exit`, or for the idle (fragment `usable_idle`) `idlePose_1`, the first of the poses. `query_tags` is always empty, so
entries for an AI, and those of a scope such as the look layer, are not found; `look_layer` is always false.

Several actions of one state are the options of one fragment, in the database's order: all entries with the file, the
tags and the fragment tags of the entry that is found (a sofa has five ways to sit down). A client takes one of them.

A use without an entry for the player to enter or to exit is left out (the C2's beds: `Sleep` and `SitUp`), then a slot
without a use, then a usable without a slot. A use can lack an idle. Without an archive or a player record no placement
has a `usable`, and that is no error.

The clips are named as authored, and both bodies have clips of these names: a client requests them for its player's body
with the separate player-clip archive, whose animation index has each clip's `root_motion`. How far from the place a clip
begins differs between the bodies, so it is not written here.
