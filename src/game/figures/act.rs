//! What a figure is doing: walking as fast as it moves, striking so that the blow lands when the
//! game says it does, reeling from hits, falling. The game sets wishes, `step` carries them out and
//! `pose` turns the result into bone matrices.
use super::{
    cast::Look,
    file::{Clip, FigureModel, Moves},
    pose::{Binding, MAX_BONES, Pose, world},
};
use crate::game::stage::LOOK;
use bevy::{
    math::{Affine3A, Vec3Swizzles},
    prelude::*,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const CROSSFADE: f32 = 0.14;
/// A blow may be sped up or slowed down this much to land in time.
const HASTE: (f32, f32) = (0.45, 2.4);
/// Seconds the body keeps facing its last target.
const AIM_HOLD: f32 = 0.7;
/// Slower than this it stands, in body heights per second.
const STANDING: f32 = 0.12;
const DISSOLVE: f32 = 0.7;
/// How much of a body lights up when it is hit, and how long it is spared after that: under a rain
/// of blows it would be a white shape without a face.
const DAZZLE: (f32, f32) = (0.45, 0.35);
/// The picture is taken from high above, where a head that looks at its foe shows only its skull.
/// So heads turn towards the viewer: this share of the way, and at most so far, in radians.
const FACE: (f32, f32) = (0.55, 0.80);
/// Marks on a body come and go within this many seconds.
const MARKING: f32 = 0.18;

/// What the rules did to a body, as it shows on the skin: 0 nothing of it, 1 all of it.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Marks {
    /// Rime; it climbs from the feet, and at 1 it has reached the crown.
    pub frost: f32,
    /// Embers that eat upwards.
    pub heat: f32,
    /// Poison that glows in the veins.
    pub blight: f32,
    /// Water that runs down.
    pub wet: f32,
}

impl Marks {
    fn vector(self) -> Vec4 {
        Vec4::new(self.frost, self.heat, self.blight, self.wet)
    }
}

#[derive(Component, Clone)]
#[require(Transform, Visibility)]
pub struct Figure {
    pub look: &'static Look,
    /// Metres from the ground to the crown.
    pub tall: f32,
    /// How fast its own time runs: 0 frozen, 1 normal.
    pub tempo: f32,
    pub marks: Marks,
    /// How much of the marks is to be seen by now.
    pub(super) marked: Vec4,
    /// Strength of its glowing parts.
    pub glow: f32,
    /// Colour of the line around it; w is how much of it replaces the ink.
    pub edge: Vec4,
    /// 0 solid, 1 gone; between them a ghost.
    pub ghost: f32,
    /// What it does instead of its usual idle.
    pub calm: Option<&'static str>,
    pub(super) flash: Vec4,
    dazzled: f32,
    pub(super) dissolve: f32,
    pub(super) seed: f32,
    /// Grip and tip of its weapon in the world, for trails and muzzle flashes.
    pub grip: Vec3,
    pub tip: Vec3,
    yaw: f32,
    aim: Option<f32>,
    aim_left: f32,
    last: Option<Vec3>,
    velocity: Vec2,
    gait: Track,
    before: Option<(Track, f32)>,
    act: Option<Act>,
    ended: Option<Act>,
    wish: Option<Wish>,
    hold: f32,
    tilt: Vec2,
    tilting: Vec2,
    squash: f32,
    squashing: f32,
    fallen: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Track {
    clip: &'static str,
    time: f32,
}

#[derive(Clone, Copy, Debug)]
struct Act {
    clip: &'static str,
    time: f32,
    contact: f32,
    lead: f32,
    length: f32,
    weight: f32,
    whole: bool,
    stays: bool,
}

#[derive(Clone, Copy, Debug)]
struct Wish {
    clip: &'static str,
    contact: Option<f32>,
    whole: bool,
    stays: bool,
}

pub fn yaw_of(direction: Vec2) -> f32 {
    direction.x.atan2(direction.y)
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

impl Figure {
    pub fn new(look: &'static Look) -> Self {
        Self {
            look,
            tall: look.tall,
            tempo: 1.0,
            marks: Marks::default(),
            marked: Vec4::ZERO,
            glow: 1.0,
            edge: Vec4::ZERO,
            ghost: 0.0,
            calm: None,
            flash: Vec4::ZERO,
            dazzled: 0.0,
            dissolve: 0.0,
            seed: 0.0,
            grip: Vec3::ZERO,
            tip: Vec3::ZERO,
            yaw: -FRAC_PI_2,
            aim: None,
            aim_left: 0.0,
            last: None,
            velocity: Vec2::ZERO,
            gait: Track {
                clip: look.idle,
                time: 0.0,
            },
            before: None,
            act: None,
            ended: None,
            wish: None,
            hold: 0.0,
            tilt: Vec2::ZERO,
            tilting: Vec2::ZERO,
            squash: 0.0,
            squashing: 0.0,
            fallen: None,
        }
    }

    /// A different start of the idle for everyone, or a crowd breathes in step.
    pub fn seeded(mut self, seed: f32) -> Self {
        self.seed = seed;
        self.gait.time = seed * 7.0;
        self
    }

    pub fn facing(mut self, direction: Vec2) -> Self {
        self.yaw = yaw_of(direction);
        self
    }

    /// Turns the chest towards something for a moment; the legs go where they go.
    pub fn aim(&mut self, direction: Vec2) {
        if direction.length_squared() > 1e-6 {
            self.aim = Some(yaw_of(direction));
            self.aim_left = AIM_HOLD;
        }
    }

    /// The `which`-th blow of its look, landing in `contact` seconds.
    pub fn strike(&mut self, which: usize, contact: f32, direction: Vec2) {
        let strikes = self.look.strikes;
        self.aim(direction);
        self.wish = Some(Wish {
            clip: strikes[which % strikes.len()],
            contact: Some(contact),
            whole: false,
            stays: false,
        });
    }

    /// Magic that breaks loose in `contact` seconds.
    pub fn conjure(&mut self, contact: f32, direction: Vec2) {
        self.aim(direction);
        self.wish = Some(Wish {
            clip: self.look.cast,
            contact: Some(contact),
            whole: true,
            stays: false,
        });
    }

    /// Any other move, once, at its own speed.
    pub fn play(&mut self, clip: &'static str) {
        self.wish = Some(Wish {
            clip,
            contact: None,
            whole: true,
            stays: false,
        });
    }

    /// The same with the arms alone while the legs walk on.
    pub fn gesture(&mut self, clip: &'static str) {
        self.wish = Some(Wish {
            clip,
            contact: None,
            whole: false,
            stays: false,
        });
    }

    /// Somebody else steps into its place.
    pub fn change(&mut self, look: &'static Look) {
        *self = Self {
            seed: self.seed,
            yaw: self.yaw,
            last: self.last,
            ..Self::new(look)
        };
    }

    /// Back from the dead.
    pub fn rise(&mut self) {
        self.change(self.look);
        self.last = None;
        self.play("rise");
    }

    pub fn fallen(&self) -> bool {
        self.fallen.is_some()
    }

    /// Hit from `push`: bends away, squashes and lights up.
    pub fn struck(&mut self, push: Vec2, power: f32, colour: Vec3) {
        let push = push.normalize_or_zero();
        self.tilting = (self.tilting + push * 9.0 * power).clamp_length_max(11.0);
        self.squashing = (self.squashing - 2.2 * power).max(-3.0);
        if self.dazzled <= 0.0 {
            self.light_up(colour, DAZZLE.0);
            self.dazzled = DAZZLE.1;
        }
    }

    pub fn light_up(&mut self, colour: Vec3, amount: f32) {
        if amount >= self.flash.w {
            self.flash = colour.extend(amount);
        }
    }

    /// Everything about it stops for a moment, so that a heavy blow is felt.
    pub fn stop_short(&mut self, seconds: f32) {
        self.hold = self.hold.max(seconds);
    }

    /// It dies here, thrown towards `push`; the body dissolves after a while.
    pub fn fall(&mut self, push: Vec2) {
        let falls = self.look.falls;
        let which = (self.seed.abs() * 97.0) as usize % falls.len();
        if push.length_squared() > 1e-6 {
            // no two of them fall alike
            self.yaw = yaw_of(-push) + (self.seed - 0.5) * 1.5;
        }
        self.aim = None;
        self.tempo = 1.0;
        // what held it lets go: a dead body has its own colours
        self.marks = Marks::default();
        self.fallen = Some(0.0);
        self.wish = Some(Wish {
            clip: falls[which],
            contact: None,
            whole: true,
            stays: true,
        });
    }

    pub fn gone(&self) -> bool {
        self.dissolve >= 1.0
    }

    /// How much of it is there: less of somebody who fades or dissolves.
    pub fn solid(&self) -> f32 {
        (1.0 - self.ghost) * (1.0 - self.dissolve).max(0.0)
    }

    pub fn acting(&self) -> bool {
        self.wish.is_some() || self.act.is_some()
    }

    /// Drops a blow that has not landed yet.
    pub fn give_up(&mut self) {
        if self.striking() {
            self.wish = None;
            self.ended = self.act.take().or(self.ended);
        }
    }

    /// A blow is on its way and has not landed yet.
    pub fn striking(&self) -> bool {
        self.wish.is_some() || self.act.is_some_and(|act| act.time < act.contact)
    }

    /// The weapon is on its way through the air, a moment before and after the blow lands.
    pub fn cuts(&self) -> bool {
        self.act.is_some_and(|act| {
            act.contact > 0.0 && (-0.16..0.12).contains(&(act.time - act.contact))
        })
    }

    pub fn direction(&self) -> Vec2 {
        Vec2::from_angle(FRAC_PI_2 - self.yaw)
    }

    /// Carries the wishes on by `dt` seconds.
    pub fn step(&mut self, here: Vec3, dt: f32, moves: &Moves) {
        self.flash.w = (self.flash.w - dt * 6.5).max(0.0);
        self.dazzled -= dt;
        let marking = (dt / MARKING).min(1.0);
        self.marked = self.marked.lerp(self.marks.vector(), marking);
        self.reel(dt);
        let moved = (here - self.last.unwrap_or(here)).xz() / dt.max(1e-4);
        self.last = Some(here);
        // a jump across the field is not a stride
        let moved = if moved.length() > 25.0 {
            Vec2::ZERO
        } else {
            moved
        };
        self.velocity = self.velocity.lerp(moved, 1.0 - (-dt * 14.0).exp());
        self.hold = (self.hold - dt).max(0.0);
        let dt = if self.hold > 0.0 {
            0.0
        } else {
            dt * self.tempo
        };
        if let Some(time) = &mut self.fallen {
            *time += dt;
        }
        self.begin(moves);
        self.carry_on(dt);
        self.turn(dt);
        self.walk(dt, moves);
        if let Some(time) = self.fallen {
            let lying = self.act.map_or(0.0, |act| act.length) + 0.5;
            self.dissolve = ((time - lying) / DISSOLVE).clamp(0.0, 1.0);
        }
    }

    fn begin(&mut self, moves: &Moves) {
        let Some(wish) = self.wish.take() else {
            return;
        };
        let Some(clip) = moves.find(wish.clip).map(|i| &moves.clips[i]) else {
            return;
        };
        let (mut time, mut lead) = (0.0, 1.0);
        if let Some(contact) = wish.contact {
            lead = (clip.hit / contact.max(0.02)).clamp(HASTE.0, HASTE.1);
            // too little time for the whole wind-up: start later in it
            time = (clip.hit - contact * lead).max(0.0);
        }
        self.ended = self.act.take();
        self.act = Some(Act {
            clip: wish.clip,
            time,
            contact: clip.hit,
            lead,
            length: clip.seconds(),
            weight: if self.ended.is_some() { 1.0 } else { 0.0 },
            whole: wish.whole,
            stays: wish.stays,
        });
    }

    fn carry_on(&mut self, dt: f32) {
        if let Some(act) = &mut self.act {
            let rate = if act.time < act.contact {
                act.lead
            } else {
                1.15
            };
            act.time += dt * rate;
            let ends = act.length - act.time;
            act.weight = if act.stays || ends > CROSSFADE {
                (act.weight + dt / 0.07).min(1.0)
            } else {
                (ends / CROSSFADE).clamp(0.0, 1.0)
            };
            if !act.stays && ends <= 0.0 {
                self.act = None;
            }
        }
        if let Some(act) = &mut self.ended {
            act.time += dt;
            act.weight -= dt / 0.08;
            if act.weight <= 0.0 {
                self.ended = None;
            }
        }
    }

    fn turn(&mut self, dt: f32) {
        self.aim_left -= dt;
        if self.aim_left <= 0.0 && self.act.is_none() {
            self.aim = None;
        }
        let speed = self.velocity.length() / self.tall;
        let goal = if self.fallen.is_some() {
            None
        } else if speed > STANDING * 2.0 {
            let course = yaw_of(self.velocity);
            // it backs away rather than twisting its spine
            let away = self.aim.map_or(0.0, |aim| wrap(aim - course));
            Some(if away.abs() > 1.85 {
                course + PI
            } else {
                course
            })
        } else {
            self.aim
        };
        if let Some(goal) = goal {
            let left = wrap(goal - self.yaw);
            self.yaw = wrap(self.yaw + left * (1.0 - (-dt * self.look.agile).exp()));
        }
    }

    fn walk(&mut self, dt: f32, moves: &Moves) {
        let speed = self.velocity.length() / self.tall;
        let running = self.gait.clip == self.look.run;
        let idle = self.calm.unwrap_or(self.look.idle);
        let pace = |name: &str| {
            moves
                .find(name)
                .map_or(1.0, |i| moves.clips[i].pace.max(0.1))
        };
        // clips were made for a body of this height
        let (walk, run) = (pace(self.look.walk), pace(self.look.run));
        let speed = speed * REFERENCE;
        let edge = (walk * run).sqrt() * if running { 0.85 } else { 1.0 };
        let clip = if speed < STANDING * REFERENCE {
            idle
        } else if speed < edge {
            self.look.walk
        } else {
            self.look.run
        };
        if clip != self.gait.clip {
            let stride = |name: &str| moves.find(name).map_or(1.0, |i| moves.clips[i].seconds());
            let strides = [self.look.walk, self.look.run];
            let time = if [self.gait.clip, clip]
                .iter()
                .any(|clip| !strides.contains(clip))
            {
                0.0
            } else {
                self.gait.time / stride(self.gait.clip) * stride(clip)
            };
            self.before = Some((self.gait, 1.0));
            self.gait = Track { clip, time };
        }
        let backwards = Vec2::from_angle(FRAC_PI_2 - self.yaw).dot(self.velocity) < 0.0;
        let rate = if clip == idle {
            1.0
        } else {
            (speed / pace(clip)).clamp(0.4, 2.2) * if backwards { -1.0 } else { 1.0 }
        };
        self.gait.time += dt * rate;
        if let Some((track, weight)) = &mut self.before {
            track.time += dt;
            *weight -= dt / CROSSFADE;
            if *weight <= 0.0 {
                self.before = None;
            }
        }
    }

    /// Two damped springs: how far the body leans, and how flat it is.
    fn reel(&mut self, dt: f32) {
        let dt = dt.min(0.034);
        self.tilting += (-self.tilt * 210.0 - self.tilting * 17.0) * dt;
        self.tilt += self.tilting * dt;
        self.squashing += (-self.squash * 420.0 - self.squashing * 20.0) * dt;
        self.squash += self.squashing * dt;
    }

    /// Bone matrices in the world, from the model at rest.
    pub fn pose(
        &mut self,
        here: Vec3,
        model: &FigureModel,
        moves: &Moves,
        binding: &Binding,
        skin: &mut [Affine3A; MAX_BONES],
    ) {
        let bones = model.bones.len();
        let read = |name: &str, time: f32| -> Option<Pose> {
            let clip: &Clip = &moves.clips[moves.find(name)?];
            Some(Pose::sample(model, moves, binding, clip, time))
        };
        let mut pose = read(self.gait.clip, self.gait.time)
            .or_else(|| read(self.look.idle, 0.0))
            .unwrap_or(Pose {
                turns: [Quat::IDENTITY; MAX_BONES],
                shift: Vec3::ZERO,
            });
        if let Some((track, weight)) = self.before
            && let Some(old) = read(track.clip, track.time)
        {
            pose.mix(&old, smooth(weight), bones);
        }
        let moving = (self.velocity.length() / self.tall / 0.8).clamp(0.0, 1.0);
        let mut acting = 0.0f32;
        for act in [self.ended, self.act].into_iter().flatten() {
            let Some(own) = read(act.clip, act.time) else {
                continue;
            };
            let weight = smooth(act.weight);
            acting = acting.max(weight);
            let legs = if act.whole || binding.waist.is_none() {
                1.0
            } else {
                1.0 - moving
            };
            pose.mix(&own, weight * legs, bones);
            pose.mix_upper(&own, weight * (1.0 - legs), binding);
        }
        let mut bends = Vec::with_capacity(8);
        if let Some(aim) = self.aim
            && !binding.back.is_empty()
        {
            let twist = wrap(aim - self.yaw).clamp(-1.9, 1.9) / binding.back.len() as f32;
            bends.extend(
                binding
                    .back
                    .iter()
                    .map(|bone| (*bone, Quat::from_rotation_y(twist))),
            );
        }
        let lean = Vec2::from_angle(self.yaw).rotate(self.tilt);
        if lean.length_squared() > 1e-6 {
            let axis = Vec3::new(lean.y, 0.0, -lean.x).normalize();
            let angle = lean.length().min(0.9);
            let parts: &[usize] = if binding.back.is_empty() {
                &[0]
            } else {
                &binding.back
            };
            let share = angle / parts.len() as f32;
            bends.extend(
                parts
                    .iter()
                    .map(|bone| (*bone, Quat::from_axis_angle(axis, share))),
            );
        }
        let size = self.tall / model.tall;
        let flat = self.squash.clamp(-0.22, 0.22);
        let stand = Affine3A::from_scale_rotation_translation(
            size * Vec3::new(1.0 - flat * 0.5, 1.0 + flat, 1.0 - flat * 0.5),
            Quat::from_rotation_y(self.yaw),
            here,
        );
        world(model, binding, &pose, stand, &bends, skin);
        self.tip = here + Vec3::Y * self.tall * 0.55 + self.direction().extend(0.0).xzy() * 0.4;
        self.grip = self.tip;
        let ahead = self.direction();
        let hands = model.tips.iter().map(|(bone, at)| {
            let grip = Vec3::from(skin[*bone].translation);
            (grip, skin[*bone].transform_point3(*at))
        });
        if let Some((grip, tip)) = hands.max_by(|(_, a), (_, b)| {
            let far = |at: &Vec3| at.xz().dot(ahead);
            far(a).total_cmp(&far(b))
        }) {
            (self.grip, self.tip) = (grip, tip);
        }
        let neck = binding
            .head
            .map_or(Vec3A::ZERO, |head| skin[head].translation);
        for (matrix, bone) in skin.iter_mut().zip(&model.bones) {
            *matrix *= bone.inverse;
        }
        if let (Some(head), Some(&chest)) = (binding.head, binding.back.last()) {
            let upright = (skin[chest].matrix3 * Vec3A::Y).normalize_or_zero().y;
            let down = self.fallen.map_or(0.0, |time| time * 4.0);
            let much = smooth((upright + 0.1) / 0.45) - down;
            let ahead = (skin[head].matrix3 * Vec3A::Z).normalize_or(Vec3A::Z);
            skin[head] = Affine3A::from_translation(neck.into())
                * Affine3A::from_scale(Vec3::splat(self.look.head))
                * Affine3A::from_quat(to_viewer(ahead.into(), much.max(0.0)))
                * Affine3A::from_translation((-neck).into())
                * skin[head];
        }
    }
}

/// Turns a head that looks `ahead` towards the viewer, `much` of what is allowed.
fn to_viewer(ahead: Vec3, much: f32) -> Quat {
    let axis = ahead.cross(-LOOK).normalize_or(Vec3::Y);
    let away = ahead.angle_between(-LOOK);
    Quat::from_axis_angle(axis, (away * FACE.0).min(FACE.1) * much)
}

/// The library's clips were recorded on a body of this height.
pub const REFERENCE: f32 = 1.75;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::figures::cast;

    fn clip(name: &str, frames: usize, looped: bool, pace: f32, hit: f32) -> Clip {
        Clip {
            name: name.into(),
            first: 0,
            frames,
            looped,
            pace,
            hit,
        }
    }

    fn moves(look: &Look) -> Moves {
        let mut clips = vec![
            clip(look.idle, 61, true, 0.0, 0.0),
            clip(look.walk, 31, true, 1.0, 0.0),
            clip(look.run, 19, true, 4.0, 0.0),
        ];
        clips.extend(
            look.strikes
                .iter()
                .map(|name| clip(name, 31, false, 0.0, 0.4)),
        );
        clips.extend(
            look.falls
                .iter()
                .map(|name| clip(name, 31, false, 0.0, 0.0)),
        );
        Moves { clips, ..default() }
    }

    fn run(figure: &mut Figure, moves: &Moves, seconds: f32, velocity: Vec3, at: &mut Vec3) {
        let dt = 1.0 / 60.0;
        for _ in 0..(seconds / dt).round() as usize {
            *at += velocity * dt;
            figure.step(*at, dt, moves);
        }
    }

    #[test]
    fn a_blow_lands_when_the_game_says_so() {
        let look = cast::look("storm_savant");
        let moves = moves(look);
        for contact in [0.12, 0.3, 0.6] {
            let mut figure = Figure::new(look);
            let mut at = Vec3::ZERO;
            figure.strike(0, contact, Vec2::X);
            run(&mut figure, &moves, contact, Vec3::ZERO, &mut at);
            let act = figure.act.expect("still striking");
            assert!((act.time - act.contact).abs() < 0.06, "{contact}: {act:?}");
        }
    }

    #[test]
    fn it_walks_as_fast_as_it_moves() {
        let look = cast::look("storm_savant");
        let moves = moves(look);
        let mut figure = Figure::new(look);
        let mut at = Vec3::ZERO;
        run(&mut figure, &moves, 1.0, Vec3::X * 0.9, &mut at);
        assert_eq!(figure.gait.clip, look.walk);
        let before = figure.gait.time;
        run(&mut figure, &moves, 1.0, Vec3::X * 0.9, &mut at);
        let covered = (figure.gait.time - before) * 1.0 * figure.tall / REFERENCE;
        assert!((covered - 0.9).abs() < 0.05, "feet cover {covered} m");
        run(&mut figure, &moves, 1.0, Vec3::X * 6.0, &mut at);
        assert_eq!(figure.gait.clip, look.run);
        assert!(figure.direction().dot(Vec2::X) > 0.99);
        run(&mut figure, &moves, 1.0, Vec3::ZERO, &mut at);
        assert_eq!(figure.gait.clip, look.idle);
    }

    #[test]
    fn it_backs_away_with_its_eyes_on_the_target() {
        let look = cast::look("storm_savant");
        let moves = moves(look);
        let mut figure = Figure::new(look);
        let mut at = Vec3::ZERO;
        for _ in 0..60 {
            figure.aim(Vec2::X);
            at -= Vec3::X * 0.05;
            figure.step(at, 1.0 / 60.0, &moves);
        }
        assert!(figure.direction().dot(Vec2::X) > 0.95);
        let before = figure.gait.time;
        figure.step(at - Vec3::X * 0.05, 1.0 / 60.0, &moves);
        assert!(figure.gait.time < before, "the stride runs backwards");
    }

    #[test]
    fn a_dead_body_lies_still_and_then_dissolves() {
        let look = cast::look("rift_sapper");
        let moves = moves(look);
        let mut figure = Figure::new(look);
        let mut at = Vec3::ZERO;
        figure.marks.frost = 1.0;
        run(&mut figure, &moves, 1.0, Vec3::ZERO, &mut at);
        assert!(figure.marked.x > 0.9);
        figure.fall(Vec2::X);
        run(&mut figure, &moves, 1.2, Vec3::ZERO, &mut at);
        assert!(!figure.gone() && figure.dissolve == 0.0);
        assert!(figure.marked.x < 0.05, "ice on a dead body");
        run(&mut figure, &moves, 2.0, Vec3::ZERO, &mut at);
        assert!(figure.gone());
    }

    #[test]
    fn a_hit_bends_it_and_wears_off() {
        let look = cast::look("rift_sapper");
        let moves = moves(look);
        let mut figure = Figure::new(look);
        let mut at = Vec3::ZERO;
        figure.struck(Vec2::X, 1.0, Vec3::ONE);
        run(&mut figure, &moves, 0.08, Vec3::ZERO, &mut at);
        assert!(figure.tilt.x > 0.1, "{}", figure.tilt);
        run(&mut figure, &moves, 1.0, Vec3::ZERO, &mut at);
        assert!(figure.tilt.length() < 0.01 && figure.flash.w == 0.0);
    }
}
