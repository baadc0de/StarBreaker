//! Collision classes of CryPhysics colliders, from the engine's node-naming convention and the node's compiled
//! flags. The `StatObjPhysics` chunk carries no collision filter (its `part` is a per-node index; the blob headers
//! of filtered and ordinary colliders are identical). [`collision_class`] is the single table; `None` is an ordinary
//! collider. Surveyed on ship geometry (WP-P3): `$IP_*` interaction volumes (724 of 4 158 sampled colliders),
//! `TIRES_ONLY_COLLISION(S)`, `PLAYER_ONLY_COLLISIONS`, `IGNORE_TERRAIN_COLLIDE` / `_COLLISION`,
//! `NO_TERRAIN_COLLISION`. Contract: docs/decomposed-export-contract.md.
//!
//! Extensions of the local physics grid (on lifts, ramps, cargo bays, docking collars) are marked by a node flag,
//! [`NODE_GRID_VOLUME`]; their names follow no one convention (`physicsgrid_allow_no_collide_*`, `localgrid`,
//! `SDF_allow_no_collide_LOCAL_GRID_*`, …). Surveyed on all ship and vehicle geometry of 4.10.2: 165 colliders carry
//! the flag, 82 of them boxes or capsules and 83 trimeshes; 79 of the 83 have no surface on any triangle, 4 have
//! one on some, none on all.
//!
//! One class comes from the geometry itself: a trimesh carries a sub-material index per triangle, and
//! [`NO_SURFACE`] marks triangles that have none. In a collider that also has triangles with a surface (vehicle
//! hulls) these are the faces that close it over an opening another part fills (a ramp, a door, a canopy, a gear
//! bay, an engine nozzle): [`NO_SURFACE_CLASS`]. Surveyed on 21 700 ship geometry files (WP-P4): 32 278 of
//! 2 355 546 trimesh triangles; 697 colliders in 275 files (nearly all of them a ship's exterior `.cga`) mix
//! both. In a collider without a surface on any triangle nothing marks a cap: it stays an ordinary collider unless
//! its node gives it a class.
use crate::nmc::NODE_GRID_VOLUME;

/// Per-triangle sub-material index of a trimesh triangle without a surface (CryPhysics `char` −1).
pub(crate) const NO_SURFACE: u8 = 255;
/// Class of the triangles without a surface in a collider that has triangles with one: the cap the collider
/// closes an opening with, no obstacle to what passes the opening (the part that fills it carries its own
/// colliders, in its own pose).
pub(crate) const NO_SURFACE_CLASS: &str = "no_surface";

/// The collision class a node gives its colliders. By its flags: `grid_volume`, a volume of the local physics grid.
/// Else by its name, case-insensitively:
/// - `interaction`: `$IP_*` — interaction-point volumes (use prompts), not physical obstacles;
/// - `tires_only`: `TIRES_ONLY_COLLISION(S)` — collides with vehicle wheels only;
/// - `player_only`: `PLAYER_ONLY_COLLISIONS` — collides with actors only;
/// - `no_terrain`: `IGNORE_TERRAIN_COLLIDE` / `IGNORE_TERRAIN_COLLISION` / `NO_TERRAIN_COLLISION` — not with terrain;
/// - `no_surface`: a name with `allow_no_collide` and no flag (volumes in four ships' own files, every triangle without a
///   surface): no obstacle, and no part of the grid either.
pub(crate) fn collision_class(node_name: &str, node_flags: u32) -> Option<&'static str> {
    let name = node_name.to_ascii_lowercase();
    if node_flags & NODE_GRID_VOLUME != 0 {
        Some("grid_volume")
    } else if name.starts_with("$ip_") {
        Some("interaction")
    } else if name.starts_with("tires_only_collision") {
        Some("tires_only")
    } else if name.starts_with("player_only_collision") {
        Some("player_only")
    } else if ["ignore_terrain_collide", "ignore_terrain_collision", "no_terrain_collision"].iter().any(|p| name.starts_with(p)) {
        Some("no_terrain")
    } else if name.contains("allow_no_collide") {
        Some(NO_SURFACE_CLASS)
    } else {
        None
    }
}

#[cfg(test)]
#[path = "physics_class_tests.rs"]
mod tests;
