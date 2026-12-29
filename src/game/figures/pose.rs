//! Skeleton arithmetic: read clips, mix them, and turn the result into matrices for the skin.
use super::file::{Clip, FigureModel, Moves};
use bevy::{math::Affine3A, prelude::*};

/// Three texels each behind the eight of a figure's state fill one row of the texture.
pub const MAX_BONES: usize = 40;

/// Which bone of the clips moves which bone of the body, and which of them belong to the upper body.
#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    clip_bone: Vec<Option<usize>>,
    pub upper: Vec<bool>,
    pub hips: Option<usize>,
    pub waist: Option<usize>,
    pub back: Vec<usize>,
    pub head: Option<usize>,
    mover: Option<usize>,
}

impl Binding {
    pub fn new(model: &FigureModel, moves: &Moves) -> Self {
        let clip_bone = model
            .bones
            .iter()
            .map(|bone| moves.bones.iter().position(|name| *name == bone.name))
            .collect::<Vec<_>>();
        let waist = model.bone("spine_01");
        let mut upper = vec![false; model.bones.len()];
        for (i, bone) in model.bones.iter().enumerate() {
            upper[i] = Some(i) == waist || bone.parent.is_some_and(|parent| upper[parent]);
        }
        let back = ["spine_01", "spine_02", "spine_03"];
        Self {
            mover: clip_bone.iter().position(|bone| *bone == Some(moves.mover)),
            clip_bone,
            upper,
            hips: model.bone("pelvis"),
            waist,
            back: back.iter().filter_map(|name| model.bone(name)).collect(),
            head: model.bone("head"),
        }
    }
}

/// A body in the frames of its parents.
#[derive(Clone, Copy)]
pub struct Pose {
    pub turns: [Quat; MAX_BONES],
    pub shift: Vec3,
}

impl Pose {
    pub fn sample(
        model: &FigureModel,
        moves: &Moves,
        binding: &Binding,
        clip: &Clip,
        time: f32,
    ) -> Self {
        let last = clip.frames.saturating_sub(1).max(1) as f32;
        let at = time * Clip::RATE;
        let at = if clip.looped {
            at.rem_euclid(last)
        } else {
            at.clamp(0.0, last)
        };
        let (from, mix) = ((at as usize).min(clip.frames - 1), at.fract());
        let to = (from + 1).min(clip.frames - 1);
        let (from, to) = (clip.first + from, clip.first + to);
        let count = moves.bones.len();
        let mut turns = [Quat::IDENTITY; MAX_BONES];
        for (i, bone) in model.bones.iter().enumerate() {
            turns[i] = match binding.clip_bone[i] {
                Some(k) => nlerp(
                    unpack(moves.turns[from * count + k]),
                    unpack(moves.turns[to * count + k]),
                    mix,
                ),
                None => bone.turn,
            };
        }
        Self {
            turns,
            shift: moves.shifts[from].lerp(moves.shifts[to], mix),
        }
    }

    /// Moves everything towards `other`.
    pub fn mix(&mut self, other: &Self, weight: f32, bones: usize) {
        if weight <= 0.0 {
            return;
        }
        for (own, new) in self.turns[..bones].iter_mut().zip(&other.turns) {
            *own = nlerp(*own, *new, weight);
        }
        self.shift = self.shift.lerp(other.shift, weight);
    }

    /// Moves the upper body towards `other` while hips and legs go on; the chest keeps the
    /// direction it has in `other`, whatever the hips under it do.
    pub fn mix_upper(&mut self, other: &Self, weight: f32, binding: &Binding) {
        if weight <= 0.0 {
            return;
        }
        for (i, upper) in binding.upper.iter().enumerate() {
            if !upper {
                continue;
            }
            let goal = match (binding.hips, Some(i) == binding.waist) {
                (Some(hips), true) => {
                    self.turns[hips].inverse() * other.turns[hips] * other.turns[i]
                }
                _ => other.turns[i],
            };
            self.turns[i] = nlerp(self.turns[i], goal, weight);
        }
    }
}

/// World matrices of all bones. `bends` turns bones about axes of the figure, with all they carry.
pub fn world(
    model: &FigureModel,
    binding: &Binding,
    pose: &Pose,
    stand: Affine3A,
    bends: &[(usize, Quat)],
    out: &mut [Affine3A; MAX_BONES],
) {
    let above = stand * model.above;
    let axes = Quat::from_mat3a(&normalised(stand.matrix3));
    for (i, bone) in model.bones.iter().enumerate() {
        let shift = if Some(i) == binding.mover {
            pose.shift
        } else {
            bone.shift
        };
        let parent = bone.parent.map_or(above, |parent| out[parent]);
        out[i] = parent * Affine3A::from_rotation_translation(pose.turns[i], shift);
        for (_, bend) in bends.iter().filter(|(bone, _)| *bone == i) {
            let bend = Mat3A::from_quat(axes * *bend * axes.inverse());
            out[i].matrix3 = bend * out[i].matrix3;
        }
    }
}

fn normalised(m: Mat3A) -> Mat3A {
    Mat3A::from_cols(
        m.x_axis.normalize_or(Vec3A::X),
        m.y_axis.normalize_or(Vec3A::Y),
        m.z_axis.normalize_or(Vec3A::Z),
    )
}

fn unpack(turn: [i16; 4]) -> Quat {
    Quat::from_vec4(Vec4::from(turn.map(f32::from)) / 32767.0)
}

fn nlerp(from: Quat, to: Quat, mix: f32) -> Quat {
    let (a, b) = (Vec4::from(from), Vec4::from(to));
    let b = if a.dot(b) < 0.0 { -b } else { b };
    Quat::from_vec4(a.lerp(b, mix).normalize())
}

#[cfg(test)]
mod tests {
    use super::{super::file::Bone, *};

    /// Hips, chest and arm in a row, one metre each.
    fn stick() -> (FigureModel, Moves) {
        let bone = |name: &str, parent: Option<usize>, height: f32| Bone {
            name: name.into(),
            parent,
            turn: Quat::IDENTITY,
            shift: Vec3::Y,
            inverse: Affine3A::from_translation(Vec3::NEG_Y * height),
        };
        let model = FigureModel {
            mesh: Handle::default(),
            bones: vec![
                bone("pelvis", None, 1.0),
                bone("spine_01", Some(0), 2.0),
                bone("upperarm_r", Some(1), 3.0),
            ],
            above: Affine3A::IDENTITY,
            tall: 3.0,
            tips: vec![],
            moves: None,
        };
        let pack = |turn: Quat| turn.to_array().map(|v| (v * 32767.0) as i16);
        let quarter = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let clip = |name: &str, first: usize, looped: bool| Clip {
            name: name.into(),
            first,
            frames: 2,
            looped,
            pace: 1.0,
            hit: 0.0,
        };
        let still = [pack(Quat::IDENTITY); 3];
        let turned = [pack(quarter), pack(Quat::IDENTITY), pack(Quat::IDENTITY)];
        let moves = Moves {
            bones: ["pelvis", "spine_01", "upperarm_r"]
                .map(String::from)
                .to_vec(),
            mover: 0,
            clips: vec![clip("stand", 0, true), clip("turn", 2, false)],
            turns: [still, still, still, turned].concat(),
            shifts: vec![Vec3::Y, Vec3::Y, Vec3::Y, Vec3::new(0.0, 0.5, 0.0)],
        };
        (model, moves)
    }

    fn heights(pose: &Pose, model: &FigureModel, binding: &Binding) -> Vec<Vec3> {
        let mut out = [Affine3A::IDENTITY; MAX_BONES];
        world(model, binding, pose, Affine3A::IDENTITY, &[], &mut out);
        out[..3].iter().map(|m| Vec3::from(m.translation)).collect()
    }

    #[test]
    fn a_resting_figure_stands_where_the_model_does() {
        let (model, moves) = stick();
        let binding = Binding::new(&model, &moves);
        let pose = Pose::sample(&model, &moves, &binding, &moves.clips[0], 0.4);
        let mut out = [Affine3A::IDENTITY; MAX_BONES];
        world(&model, &binding, &pose, Affine3A::IDENTITY, &[], &mut out);
        for (i, bone) in model.bones.iter().enumerate() {
            let skin = out[i] * bone.inverse;
            assert!(
                skin.abs_diff_eq(Affine3A::IDENTITY, 1e-3),
                "bone {i}: {skin:?}"
            );
        }
    }

    #[test]
    fn a_finished_clip_holds_its_last_frame() {
        let (model, moves) = stick();
        let binding = Binding::new(&model, &moves);
        let pose = Pose::sample(&model, &moves, &binding, &moves.clips[1], 9.0);
        assert!((heights(&pose, &model, &binding)[0].y - 0.5).abs() < 1e-3);
    }

    #[test]
    fn the_chest_keeps_its_direction_over_other_hips() {
        let (model, moves) = stick();
        let binding = Binding::new(&model, &moves);
        let mut pose = Pose::sample(&model, &moves, &binding, &moves.clips[1], 9.0);
        let aiming = Pose::sample(&model, &moves, &binding, &moves.clips[0], 0.0);
        pose.mix_upper(&aiming, 1.0, &binding);
        let mut out = [Affine3A::IDENTITY; MAX_BONES];
        world(&model, &binding, &pose, Affine3A::IDENTITY, &[], &mut out);
        let forward = |i: usize| Vec3::from(out[i].matrix3 * Vec3A::Z);
        assert!(forward(0).dot(Vec3::X) > 0.99, "the hips stay turned");
        assert!(
            forward(1).dot(Vec3::Z) > 0.99,
            "the chest faces its own way"
        );
    }

    #[test]
    fn a_bend_carries_what_hangs_on_the_bone() {
        let (model, moves) = stick();
        let binding = Binding::new(&model, &moves);
        let pose = Pose::sample(&model, &moves, &binding, &moves.clips[0], 0.0);
        let mut out = [Affine3A::IDENTITY; MAX_BONES];
        let over = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        world(
            &model,
            &binding,
            &pose,
            Affine3A::IDENTITY,
            &[(1, over)],
            &mut out,
        );
        let hand = Vec3::from(out[2].translation);
        assert!(hand.abs_diff_eq(Vec3::new(1.0, 2.0, 0.0), 1e-3), "{hand}");
    }
}
