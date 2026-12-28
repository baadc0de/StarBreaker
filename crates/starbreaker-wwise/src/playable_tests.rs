//! Trigger resolution on synthetic banks: honest trees (random containers stay containers), loops, own volumes,
//! inherited attenuation / bus / aux routing, the context of the target's ancestors, cross-bank media and the reasons
//! of unresolvable triggers.

use super::*;
use crate::hirc::props::prop_id;
use crate::hirc_fixture::*;

const BANK: &str = "Test_Bank.bnk";
const OTHER: &str = "Other_Bank.bnk";

#[test]
fn two_events_share_media_and_an_assigned_switch_branch_keeps_its_media() {
    let group = crate::fnv1_hash("Test_Size");
    let small = crate::fnv1_hash("Small");
    let large = crate::fnv1_hash("Large");
    let mut switch = crate::hirc_fixture::node_base(&Base::default());
    switch.push(1);
    for word in [group, small] { switch.extend(word.to_le_bytes()); }
    switch.push(0);
    for word in [2u32, 31, 32, 2, small, 1, 31, large, 1, 32, 0] { switch.extend(word.to_le_bytes()); }
    let objects = vec![
        crate::hirc::HircEntry { type_id: 6, object_id: 30, data: switch },
        sound(31, 100, 0x0001_0001, &Base::default()),
        sound(32, 101, 0x0001_0001, &Base::default()),
        event("Play_Group_One", &[1000]),
        event("Play_Group_Two", &[1001]),
        action(1000, 0x0403, 30, None),
        action(1001, 0x0403, 32, None),
    ];
    let lib = library(
        atl(&[("Play_Group_One", BANK, "Infinite"), ("Play_Group_Two", BANK, "Infinite")], &[]),
        vec![(BANK, objects, vec![(100, vec![1]), (101, vec![2])])],
    );
    let mut builder = crate::manifest::ManifestBuilder::new(&lib, "Audio");
    builder.switch_value("Test_Size", "Large");
    assert_eq!(builder.trigger("Play_Group_One"), "playable");
    assert_eq!(builder.trigger("Play_Group_Two"), "playable");
    let out = &builder.resolver().out;
    let root = &out.nodes[out.triggers["Play_Group_One"].play[0].root];
    let NodeKind::Switch { switch_branches, .. } = &root.kind else { panic!("{root:?}") };
    assert_eq!(root.children.len(), 1);
    assert_eq!(switch_branches[&large], [out.triggers["Play_Group_Two"].play[0].root]);
    assert_eq!(out.media_homes.len(), 2, "one media entry per id across both groups");
    let (manifest, _) = builder.finish();
    assert_eq!(manifest.media.len(), 2, "shared media is decoded and reported once");
}

#[test]
fn a_blend_only_parameter_has_its_authored_default() {
    let mut blend = crate::hirc_fixture::node_base(&Base::default());
    for word in [1u32, 31, 1, 909] { blend.extend(word.to_le_bytes()); }
    blend.extend(0u16.to_le_bytes()); // no property RTPC curves on the layer
    blend.extend(crate::fnv1_hash("Test_Thrust").to_le_bytes());
    blend.push(0); // game parameter
    for word in [1u32, 31, 1, 0f32.to_bits(), 1f32.to_bits(), 4] { blend.extend(word.to_le_bytes()); }
    blend.push(0);
    let lib = library(
        atl(&[("Play_Bed", BANK, "Infinite")], &[("Test_Thrust", 0.25)]),
        vec![(BANK, vec![
            crate::hirc::HircEntry { type_id: 9, object_id: 30, data: blend },
            sound(31, 100, 0x0001_0001, &Base::default()),
            event("Play_Bed", &[1000]), action(1000, 0x0403, 30, None),
        ], vec![(100, vec![1])])],
    );
    let mut builder = crate::manifest::ManifestBuilder::new(&lib, "Audio");
    assert_eq!(builder.trigger("Play_Bed"), "playable");
    let (manifest, _) = builder.finish();
    assert_eq!(manifest.rtpcs["Test_Thrust"].default, Some(0.25));
}

/// Mixer 10 (bus 99, 3D, attenuation 77, game aux used, -3 dB) → random 20 (avoid 2, weights 50/25, +2 dB,
/// pitch ±100) → sounds 30 (media 300, loops forever) and 31 (media 301, embedded in another bank).
fn library_with_ambience() -> crate::library::AudioLibrary<'static> {
    let mix = Base {
        bus: 99,
        props: vec![(prop_id::VOLUME, f(-3.0)), (prop_id::ATTENUATION_ID, 77), (prop_id::GAME_AUX_SEND_VOLUME, f(-6.0))],
        positioning: Some(true),
        aux_flags: 0x01 | 0x02,
        ..Base::default()
    };
    let random = Base {
        parent: 10,
        props: vec![(prop_id::VOLUME, f(2.0))],
        random: vec![(prop_id::PITCH, -100.0, 100.0)],
        rtpc: vec![(crate::fnv1_hash("area_fade"), 0, vec![(0.0, 0.0, 4), (1.0, -96.0, 4)])],
        ..Base::default()
    };
    let looped = Base { parent: 20, props: vec![(prop_id::LOOP, 0)], ..Base::default() };
    let once = Base { parent: 20, ..Base::default() };
    let objects = vec![
        mixer(10, &mix, &[20, 32]),
        ranseq(20, &random, 0, 0x08, 0, 2, &[(30, 50_000), (31, 25_000)]),
        sound(30, 300, 0x0001_0001, &looped),
        sound(31, 301, 0x0001_0001, &once),
        sound(32, 0, 0x0064_0002, &Base { parent: 10, ..Base::default() }),
        event("Play_Amb", &[1000, 1001]),
        action(1000, 0x0403, 20, Some(250)),
        action(1001, 0x0102, 20, None),
        event("Play_Silent", &[1002]),
        action(1002, 0x0403, 32, None),
        event("Play_Lost", &[1003]),
        action(1003, 0x0403, 12345, None),
    ];
    let atl = atl(
        &[("Play_Amb", BANK, "Infinite"), ("Play_Silent", BANK, "OneShot"), ("Play_Lost", BANK, "OneShot"), ("Play_NoBank", "Missing.bnk", "OneShot")],
        &[("area_fade", 0.0)],
    );
    library(atl, vec![(BANK, objects, vec![(300, b"RIFF300".to_vec())]), (OTHER, Vec::new(), vec![(301, b"RIFF301".to_vec())])])
}

#[test]
fn a_random_container_stays_a_container_with_its_rules() {
    let lib = library_with_ambience();
    let mut r = Resolver::new(&lib);
    let t = r.trigger("Play_Amb").clone();
    assert_eq!(t.status, "playable");
    assert_eq!(t.play.len(), 1);
    let root = &r.out.nodes[t.play[0].root];
    let NodeKind::Random { weights, avoid_repeat, play, .. } = &root.kind else { panic!("{root:?}") };
    assert_eq!((weights.as_slice(), *avoid_repeat), (&[50.0, 25.0][..], 2));
    assert!(play.continuous);
    assert!(!play.global, "flags 0x08: continuous, per game object");
    assert_eq!((play.loop_count, play.transition, play.transition_s), (0, "crossfade_amp", 1.0));
    assert_eq!(root.children.len(), 2, "both variations, not a union of leaves");
    let leaf = &r.out.nodes[root.children[0]];
    assert!(matches!(leaf.kind, NodeKind::Sound { media: Some(300), loop_count: 0, .. }), "{leaf:?}");
    let other = &r.out.nodes[root.children[1]];
    assert!(matches!(other.kind, NodeKind::Sound { media: Some(301), loop_count: 1, .. }), "cross-bank media resolves");
    assert_eq!(t.play[0].delay_s, 0.25);
    assert_eq!(t.other.len(), 1, "the stop action is kept");
}

#[test]
fn own_props_stay_on_their_node_and_override_settings_are_inherited() {
    let lib = library_with_ambience();
    let mut r = Resolver::new(&lib);
    let t = r.trigger("Play_Amb").clone();
    let root = &r.out.nodes[t.play[0].root];
    assert_eq!(root.props.volume_db, 2.0);
    assert_eq!(root.props.random, vec![("pitch".to_owned(), -100.0, 100.0)]);
    assert_eq!(root.props.rtpc[0].rtpc, "area_fade");
    assert_eq!(root.props.rtpc[0].param, "volume");
    // The mixer above the target is the context: its volume and aux-send gain add.
    assert_eq!((t.play[0].context.volume_db, t.play[0].context.game_aux_send_db), (-3.0, -6.0));
    let leaf = &r.out.nodes[root.children[0]];
    assert_eq!(leaf.effective.bus, Some(99));
    assert!(leaf.effective.spatial);
    assert_eq!(leaf.effective.attenuation, Some(77));
    assert!(leaf.effective.use_game_aux);
    assert_eq!(r.out.media_homes[&301].0, BANK, "the referencing bank is the home; the media is found elsewhere");
}

#[test]
fn unresolvable_triggers_say_why() {
    let lib = library_with_ambience();
    let mut r = Resolver::new(&lib);
    assert_eq!(r.trigger("Play_Silent").status, "no_media");
    assert!(matches!(r.out.nodes[r.out.triggers["Play_Silent"].play[0].root].kind, NodeKind::Sound { source_plugin: Some(ref p), .. } if p == "silence"));
    assert_eq!(r.trigger("Play_Lost").status, "no_media");
    assert_eq!(r.trigger("Play_NoBank").status, "bank_missing");
    assert_eq!(r.trigger("Play_Unknown").status, "not_in_atl");
    let media = lib.media(301, lib.bank(BANK).as_deref(), false).expect("found in the other bank");
    assert_eq!(media.1, crate::library::MediaSource::Bank { bank: OTHER.to_owned() });
}

#[test]
fn a_blend_container_keeps_every_child_and_a_sequence_its_order() {
    let objects = vec![
        blend(40, &Base { positioning: Some(false), ..Base::default() }, &[41, 42]),
        sound(41, 410, 0x0001_0001, &Base { parent: 40, ..Base::default() }),
        ranseq(42, &Base { parent: 40, ..Base::default() }, 1, 0, 1, 0, &[(43, 50_000), (44, 50_000)]),
        sound(43, 430, 0x0001_0001, &Base { parent: 42, ..Base::default() }),
        sound(44, 440, 0x0001_0001, &Base { parent: 42, ..Base::default() }),
        event("Play_Bed", &[1100]),
        action(1100, 0x0403, 40, None),
    ];
    let media = vec![(410, b"a".to_vec()), (430, b"b".to_vec()), (440, b"c".to_vec())];
    let lib = library(atl(&[("Play_Bed", BANK, "Infinite")], &[]), vec![(BANK, objects, media)]);
    let mut r = Resolver::new(&lib);
    let t = r.trigger("Play_Bed").clone();
    let root = &r.out.nodes[t.play[0].root];
    assert!(matches!(root.kind, NodeKind::Blend { .. }));
    assert!(!root.effective.spatial, "2D positioning override");
    assert_eq!(root.children.len(), 2);
    let seq = &r.out.nodes[root.children[1]];
    assert!(matches!(seq.kind, NodeKind::Sequence { .. }));
    let order: Vec<u32> = seq.children.iter().map(|&c| r.out.nodes[c].id).collect();
    assert_eq!(order, vec![43, 44]);
}

#[test]
fn attenuation_and_panning_come_from_the_positioning_override() {
    // Mixer 50 overrides positioning (3D, attenuation 77); sound 51 under it stores attenuation 88 without overriding
    // positioning (inactive); mixer 52 overrides positioning with spatialisation "none" but attenuation on (55).
    let objects = vec![
        mixer(50, &Base { props: vec![(prop_id::ATTENUATION_ID, 77)], positioning: Some(true), ..Base::default() }, &[51]),
        sound(51, 510, 0x0001_0001, &Base { parent: 50, props: vec![(prop_id::ATTENUATION_ID, 88)], ..Base::default() }),
        mixer(52, &Base { props: vec![(prop_id::ATTENUATION_ID, 55)], positioning: Some(true), bits3d: Some(0x08), ..Base::default() }, &[53]),
        sound(53, 530, 0x0001_0001, &Base { parent: 52, ..Base::default() }),
        mixer(54, &Base { positioning: Some(true), ..Base::default() }, &[55]),
        sound(55, 550, 0x0001_0001, &Base { parent: 54, props: vec![(prop_id::ATTENUATION_ID, 66)], ..Base::default() }),
        event("Play_A", &[1200]),
        action(1200, 0x0403, 51, None),
        event("Play_B", &[1201]),
        action(1201, 0x0403, 53, None),
        event("Play_C", &[1202]),
        action(1202, 0x0403, 55, None),
    ];
    let media = vec![(510, b"a".to_vec()), (530, b"b".to_vec()), (550, b"c".to_vec())];
    let lib = library(atl(&[("Play_A", BANK, "OneShot"), ("Play_B", BANK, "OneShot"), ("Play_C", BANK, "OneShot")], &[]), vec![(BANK, objects, media)]);
    let mut r = Resolver::new(&lib);
    let a = r.trigger("Play_A").play[0].root;
    assert_eq!(r.out.nodes[a].effective.attenuation, Some(77), "the override's attenuation, not an inactive one below it");
    assert!(r.out.nodes[a].effective.spatial);
    let b = r.trigger("Play_B").play[0].root;
    assert!(!r.out.nodes[b].effective.spatial, "spatialisation none: not panned");
    assert_eq!(r.out.nodes[b].effective.attenuation, Some(55), "attenuation still on");
    let c = r.trigger("Play_C").play[0].root;
    assert_eq!(r.out.nodes[c].effective.attenuation, None, "an override without an attenuation has none");
}

#[test]
fn an_unresolvable_child_takes_its_weight_with_it() {
    let objects = vec![
        ranseq(60, &Base::default(), 0, 0, 1, 0, &[(61, 10_000), (99_999, 20_000), (62, 30_000)]),
        sound(61, 610, 0x0001_0001, &Base { parent: 60, ..Base::default() }),
        sound(62, 620, 0x0001_0001, &Base { parent: 60, ..Base::default() }),
        event("Play_W", &[1300]),
        action(1300, 0x0403, 60, None),
    ];
    let media = vec![(610, b"a".to_vec()), (620, b"b".to_vec())];
    let lib = library(atl(&[("Play_W", BANK, "OneShot")], &[]), vec![(BANK, objects, media)]);
    let mut r = Resolver::new(&lib);
    let w = r.trigger("Play_W").play[0].root;
    let root = &r.out.nodes[w];
    let NodeKind::Random { weights, .. } = &root.kind else { panic!() };
    assert_eq!(root.children.len(), 2);
    assert_eq!(weights.as_slice(), &[10.0, 30.0][..]);
}
