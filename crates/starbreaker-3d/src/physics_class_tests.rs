//! Tests for `physics_class`: the collision classes of a node's name and flags, as surveyed in ship geometry.
use super::collision_class;
use crate::nmc::NODE_GRID_VOLUME;

#[test]
fn interaction_points_are_interaction_volumes() {
    for name in ["$IP_SeatAccess_Pilot", "$IP_exit_left", "$ip_open_close", "$IP_proxy"] {
        assert_eq!(collision_class(name, 0x2c), Some("interaction"), "{name}");
    }
}

#[test]
fn surface_filters_keep_their_classes() {
    assert_eq!(collision_class("TIRES_ONLY_COLLISIONS", 0), Some("tires_only"));
    assert_eq!(collision_class("tires_only_collision", 0), Some("tires_only"));
    assert_eq!(collision_class("PLAYER_ONLY_COLLISIONS", 0), Some("player_only"));
    assert_eq!(collision_class("IGNORE_TERRAIN_COLLIDE", 0), Some("no_terrain"));
    assert_eq!(collision_class("IGNORE_TERRAIN_COLLISION", 0), Some("no_terrain"));
    assert_eq!(collision_class("NO_TERRAIN_COLLISION", 0), Some("no_terrain"));
}

#[test]
fn the_flag_marks_a_grid_volume_whatever_the_name() {
    for name in ["physicsgrid_allow_no_collide_cargobay", "localgrid", "localgrid_bay02", "SDF_allow_no_collide_LOCAL_GRID_Main_Door",
                 "Lift_Collision_HACK"] {
        assert_eq!(collision_class(name, NODE_GRID_VOLUME | 0xc), Some("grid_volume"), "{name}");
    }
}

#[test]
fn a_no_collide_name_without_the_flag_is_neither_obstacle_nor_grid() {
    for name in ["physicsgrid_allow_no_collide_stairwells_left", "PHYSICSGRID_allow_no_collide_Rear", "SDF_allow_no_collide_rear"] {
        assert_eq!(collision_class(name, 0xc), Some("no_surface"), "{name}");
    }
}

#[test]
fn ordinary_colliders_and_proxies_have_no_class() {
    for name in ["Body", "$proxy_Bed_Bunk_01", "$physics_ramp_01", "Sidedoor_Right", "Interior_Collision", "IP_Exterior",
                 "player_collision_r", "$shield_Wing_Left"] {
        assert_eq!(collision_class(name, 0xc), None, "{name}");
    }
}
