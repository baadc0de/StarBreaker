//! What the skeleton's own parameters (`.chrparams`) say about the poses of a held weapon: how an aim pose moves each
//! joint, which joints the hands are drawn to, and where the weapon's grip for the other hand goes.
use super::xml::{self, Node, Result, error};
use crate::character::{Gender, body::actor_skeleton_path, clip_catalogue::{read, sibling_chrparams}};
use serde_json::{Value, json};
use starbreaker_datacore::Database;
use starbreaker_p4k::MappedP4k;
use std::collections::BTreeSet;

/// The weapon joints whose place the client writes into the hands' targets every frame, by the hand that holds the
/// weapon (StarCitizen.exe 4.10.201.48085 sub_145b9c060): weapon bone, the weapon's joint, the name it has when the
/// weapon has only one, the targets it goes to.
type Grip = (&'static str, &'static str, Option<&'static str>, [&'static str; 2]);
const GRIPS: [Grip; 2] = [
    ("RightWeaponBone", "L_IkGripTarget", Some("IkGripTarget"), ["LHand2Aim_IKTarget", "RWeapon_IKTarget"]),
    ("LeftWeaponBone", "R_IkGripTarget", None, ["RHand2Aim_IKTarget", "LWeapon_IKTarget"]),
];

/// The joint that carries the held weapon and the hands' targets before the eye; the weapon's procedural clips move it,
/// in the axes of its parent (StarCitizen.exe 4.10.201.48085 sub_1440866d0).
pub(super) const WEAPON_JOINT: &str = "CustomAim";

/// The kind of an aim clip, from the token in its path that the parameters name: `aim`, `look`, or `None`.
pub(super) fn directional_kind(params: &Node, path: &str) -> Option<&'static str> {
    let tokens = params.child("IK_Definition")?.child("DirectionalIK_Definition")?.child("Tokens")?;
    let path = path.to_ascii_lowercase();
    [("AimposeToken", "aim"), ("LookposeToken", "look")].into_iter().find_map(|(attribute, kind)| {
        let token = tokens.attr(attribute).to_ascii_lowercase();
        (!token.is_empty() && path.contains(&token)).then_some(kind)
    })
}

/// The block `player.rig`. `labels` are the names of the wearer's skeleton that a weapon's grip joint can end with.
pub(super) fn block(params: &Node, labels: &[String]) -> Result<Value> {
    let missing = |what: &str| error(format!("the player skeleton's parameters have no {what}"));
    let ik = params.child("IK_Definition").ok_or_else(|| missing("IK_Definition"))?;
    let directional = ik.child("DirectionalIK_Definition").ok_or_else(|| missing("DirectionalIK_Definition"))?;
    let direction = directional.child("Joints").ok_or_else(|| missing("direction joint"))?.attr("ParameterJoint");
    let head = directional.child("AimAdjust").map_or(Ok(0.0), |a| a.number("ParaJointNeckLength", 0.0))?;
    let joints: Vec<Value> = children(directional, "JointList")
        .map(|j| {
            json!({"joint":j.attr("JointName"),"rotation":j.attr("Rotation").to_ascii_lowercase(),
                "position":j.attr("Position").to_ascii_lowercase(),"primary":j.attr("Primary").parse::<u32>().unwrap_or(0),
                "skip_in_look":j.attr("SkipInLookpose") == "1"})
        })
        .collect();
    let limbs: Vec<&Node> = children(ik, "LimbIK_Definition").collect();
    let limb_definitions: Vec<Value> = limbs.iter().map(|limb| {
        json!({"handle":limb.attr("Handle"),"solver":limb.attr("Solver"),"root":limb.attr("Root"),
            "end_effector":limb.attr("EndEffector")})
    }).collect();
    let targets: Vec<Value> = children(ik, "Animation_Driven_IK_Targets")
        .filter_map(|t| {
            let limb = limbs.iter().find(|l| l.attr("Handle") == t.attr("Handle"))?;
            Some(json!({"handle":t.attr("Handle"),"solver":limb.attr("Solver"),"root":limb.attr("Root"),
                "end_effector":limb.attr("EndEffector"),"target":t.attr("Target"),"weight":t.attr("Weight")}))
        })
        .collect();
    let grips: Vec<Value> = GRIPS
        .iter()
        .map(|(bone, helper, single, to)| {
            let plain = [Some(*helper), *single].into_iter().flatten().map(str::to_owned);
            let named: Vec<String> = labels.iter().map(|l| format!("{helper}_{l}")).chain(plain).collect();
            json!({"weapon_joint":bone,"helpers":named,"targets":to})
        })
        .collect();
    Ok(json!({"aim_poses":{"direction_joint":direction,"head_joints":head as u32,"joints":joints},"limbs":limb_definitions,"ik_targets":targets,"grips":grips,"weapon_motion_joint":WEAPON_JOINT}))
}

/// Handles used by the ankle and heel solvers on either playable body.
pub(crate) fn load_foot_limbs(p4k: &MappedP4k, db: &Database) -> BTreeSet<String> {
    let mut feet = BTreeSet::new();
    for gender in [Gender::Male, Gender::Female] {
        let Some(skeleton) = actor_skeleton_path(db, gender.tag()) else { continue };
        let Some(path) = sibling_chrparams(&skeleton) else { continue };
        let Some(params) = read(p4k, &path).ok().and_then(|bytes| xml::parse(&bytes).ok()) else { continue };
        let Some(bones) = read(p4k, &skeleton).ok().and_then(|bytes| crate::skeleton::parse_skeleton(&bytes)) else { continue };
        let parent = |name: &str| {
            let bone = bones.iter().find(|bone| bone.name.eq_ignore_ascii_case(name))?;
            Some(bones.get(usize::from(bone.parent_index?))?.name.as_str())
        };
        feet.extend(foot_limbs(&params, parent).into_iter().map(str::to_ascii_lowercase));
    }
    feet
}

fn foot_limbs<'a, 'b>(params: &'a Node, parent: impl Fn(&str) -> Option<&'b str>) -> BTreeSet<&'a str> {
    let mut feet = BTreeSet::new();
    let Some(ik) = params.child("IK_Definition") else { return feet };
    let limbs: Vec<_> = children(ik, "LimbIK_Definition").collect();
    for ankle in limbs.iter().filter(|limb| limb.attr("Solver") == "2BIK") {
        let end = ankle.attr("EndEffector");
        let root = ankle.attr("Root");
        if !parent(end).and_then(&parent).is_some_and(|hip| hip.eq_ignore_ascii_case(root)) {
            continue;
        }
        // The heel extends the same two-bone chain. A three-bone arm does not have this pair.
        for heel in limbs.iter().filter(|limb| limb.attr("Solver") == "3BIK" && limb.attr("Root").eq_ignore_ascii_case(root)) {
            if parent(heel.attr("EndEffector")).is_some_and(|joint| joint.eq_ignore_ascii_case(end)) {
                feet.insert(ankle.attr("Handle"));
                feet.insert(heel.attr("Handle"));
            }
        }
    }
    feet
}

fn children<'a>(node: &'a Node, list: &str) -> impl Iterator<Item = &'a Node> {
    node.child(list).into_iter().flat_map(|n| &n.children)
}

#[cfg(test)]
mod tests {
    use super::super::xml;
    use super::*;

    #[test]
    fn foot_limbs_follow_the_body_chain() {
        let params = xml::parse(br#"<Params><IK_Definition><LimbIK_Definition>
            <IK Handle="ChainA" Root="J1" EndEffector="J3" Solver="2BIK"/>
            <IK Handle="ChainB" Root="J1" EndEffector="J4" Solver="3BIK"/>
            <IK Handle="OtherChain" Root="J5" EndEffector="J8" Solver="3BIK"/>
            <IK Handle="WrongChain" Root="J1" EndEffector="J8" Solver="3BIK"/>
            </LimbIK_Definition></IK_Definition></Params>"#).unwrap();
        let parents = [("J2", "J1"), ("J3", "J2"), ("J4", "J3"), ("J6", "J5"), ("J7", "J6"), ("J8", "J7")];
        let parent = |joint: &str| parents.iter().find(|(child, _)| child == &joint).map(|(_, parent)| *parent);
        assert_eq!(foot_limbs(&params, parent), BTreeSet::from(["ChainA", "ChainB"]));
    }

    #[test]
    fn the_rig_block_joins_targets_with_their_limbs_and_keeps_their_order() {
        let params = xml::parse(
            br#"<Params><IK_Definition><LimbIK_Definition><IK Handle="Left" Root="LS" EndEffector="LH" Solver="3BAS"/>
            <IK Handle="Right" Root="RS" EndEffector="RH" Solver="3BAS"/></LimbIK_Definition>
            <Animation_Driven_IK_Targets><ADIKTarget Handle="Right" Target="RT" Weight="RW"/><ADIKTarget Handle="Left" Target="LT" Weight="LW"/>
            <ADIKTarget Handle="Nobody" Target="X" Weight="Y"/></Animation_Driven_IK_Targets>
            <DirectionalIK_Definition><Tokens AimposeToken="AimPoses" LookposeToken="LookPoses"/><Joints ParameterJoint="Eye"/><AimAdjust ParaJointNeckLength="4"/>
            <JointList><Joint JointName="Hips" Primary="2" Rotation="Additive" Position="Excluded"/>
            <Joint JointName="Hand" Primary="0" Rotation="Override" Position="Override" SkipInLookpose="1"/></JointList>
            </DirectionalIK_Definition></IK_Definition></Params>"#,
        )
        .unwrap();
        let rig = block(&params, &["HumanFemale".to_owned()]).unwrap();
        assert_eq!((&rig["aim_poses"]["direction_joint"], &rig["aim_poses"]["head_joints"]), (&json!("Eye"), &json!(4)));
        assert_eq!(
            rig["aim_poses"]["joints"],
            json!([{"joint":"Hips","rotation":"additive","position":"excluded","primary":2,"skip_in_look":false},
                   {"joint":"Hand","rotation":"override","position":"override","primary":0,"skip_in_look":true}])
        );
        assert_eq!(rig["limbs"], json!([
            {"handle":"Left","solver":"3BAS","root":"LS","end_effector":"LH"},
            {"handle":"Right","solver":"3BAS","root":"RS","end_effector":"RH"}
        ]));
        let order: Vec<&str> = rig["ik_targets"].as_array().unwrap().iter().map(|t| t["end_effector"].as_str().unwrap()).collect();
        assert_eq!(order, ["RH", "LH"], "the file's order, without a limb that is not defined");
        assert_eq!(rig["grips"][0]["helpers"], json!(["L_IkGripTarget_HumanFemale", "L_IkGripTarget", "IkGripTarget"]));
        assert_eq!(rig["grips"][1]["helpers"], json!(["R_IkGripTarget_HumanFemale", "R_IkGripTarget"]));
        assert_eq!(directional_kind(&params, "Data/x/aimposes/a.aim"), Some("aim"));
        assert_eq!(directional_kind(&params, "Data/x/a_lookposes2.aim"), Some("look"));
        assert_eq!(directional_kind(&params, "Data/x/walk.caf"), None);
        assert!(block(&xml::parse(b"<Params/>").unwrap(), &[]).is_err());
    }
}
