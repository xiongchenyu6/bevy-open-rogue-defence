//! What lives in the picture of a place: its fires, and what drifts through its air. The great
//! bowl over the door burns as high as the gate is sound.
use super::{
    fx::{self, Fx, Mote, Shape},
    resources::GameSession,
    stage::{Air, Drift, LOOK, Stage},
};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// The bowl over the door (`tools/world/fort.py`).
const BEACON: Vec3 = Vec3::new(-6.2, 5.45, 0.0);
const FIRE: Vec3 = Vec3::new(1.0, 0.55, 0.18);
/// The flame of the beacon, deep enough to stand out against a bright sky.
const SIGNAL: Vec3 = Vec3::new(1.0, 0.38, 0.07);
/// Tongues of flame per second in one fire.
const TONGUES: f32 = 4.0;

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, (burn, drift).in_set(fx::Show));
}

/// Time stands still with the battle.
fn step(time: &Time, session: &GameSession) -> f32 {
    if session.still() {
        0.0
    } else {
        time.delta_secs()
    }
}

fn burn(time: Res<Time>, session: Res<GameSession>, mut stage: ResMut<Stage>, mut fx: ResMut<Fx>) {
    let dt = step(&time, &session);
    for lamp in stage.place.lamps.iter().filter(|lamp| lamp.kind == "fire") {
        if fx.unit() < dt * TONGUES {
            // the light of a fire is painted a little above its middle
            let at = lamp.at - Vec3::Y * 0.32;
            let size = fx.between(0.42, 0.58);
            let life = fx.between(0.45, 0.7);
            fx.flame(at, size, FIRE, life);
        }
        if fx.unit() < dt * 0.5 {
            fx.sparks(lamp.at, Vec3::Y, FIRE, 1, 0.35);
        }
    }
    let sound = if session.gate_revive_remaining > 0.0 {
        0.0
    } else {
        (session.core_hp / session.core_max_hp.max(1.0)).clamp(0.0, 1.0)
    };
    if sound <= 0.0 {
        return;
    }
    let high = 1.0 + 1.6 * sound;
    if fx.unit() < dt * 6.0 {
        let aside = Vec3::new(fx.between(-0.32, 0.32), 0.0, fx.between(-0.32, 0.32));
        let size = high * fx.between(0.6, 0.85);
        let life = fx.between(0.5, 0.8);
        fx.flame(BEACON + aside, size, SIGNAL, life);
    }
    if fx.unit() < dt * (1.0 + 2.0 * sound) {
        fx.sparks(BEACON + Vec3::Y * high * 0.6, Vec3::Y, FIRE, 1, 0.8);
    }
    let beat = 1.0 + 0.10 * (time.elapsed_secs() * 9.0).sin() * (time.elapsed_secs() * 5.3).cos();
    stage.lamp(
        BEACON + Vec3::Y * 0.8,
        3.0 + 3.5 * sound,
        SIGNAL * (0.35 + 0.75 * sound) * beat,
    );
}

/// Snow, petals or embers all over the picture.
fn drift(
    time: Res<Time>,
    session: Res<GameSession>,
    stage: Res<Stage>,
    mut fx: ResMut<Fx>,
    mut owed: Local<f32>,
) {
    let place = &stage.place;
    let Air {
        drift,
        colour,
        rate,
    } = place.light.air;
    *owed += step(&time, &session) * rate;
    while *owed >= 1.0 {
        *owed -= 1.0;
        // anywhere in the picture, between the eye and the ground
        let across = place.right * place.size.x * fx.between(-0.5, 0.5);
        let up = place.up * place.size.y * fx.between(-0.5, 0.5);
        let ground = place.centre + across + up;
        let mote = one(&mut fx, drift, ground, colour);
        fx.add(mote);
    }
}

/// `ground`: the point of the picture's plane that it passes on its way.
fn one(fx: &mut Fx, drift: Drift, ground: Vec3, colour: Vec3) -> Mote {
    let near = ground - LOOK * fx.between(3.0, 9.0);
    match drift {
        Drift::Leaves => {
            let turn = fx.unit() * TAU;
            let spin = fx.between(-2.2, 2.2);
            let (fold, tone) = (fx.between(-1.0, 1.0), fx.unit());
            let size = fx.between(0.07, 0.13);
            let going = Vec3::new(
                fx.between(0.5, 1.3),
                fx.between(-1.0, -0.55),
                fx.between(0.1, 0.7),
            );
            Mote::new(Shape::Leaf, near, size)
                .turned(turn)
                .colour(colour)
                .cover(1.0)
                .how([fold, tone, 0.0, 0.0])
                .change([-fold * 4.0, 0.0, 0.0, 0.0])
                .going(going, 0.0)
                .life(fx.between(4.0, 6.5))
                .spin(spin)
                .fade(0.12, 0.2)
        }
        Drift::Snow => {
            let size = fx.between(0.025, 0.06);
            let going = Vec3::new(
                fx.between(0.2, 0.9),
                fx.between(-1.7, -1.0),
                fx.between(0.0, 0.5),
            );
            Mote::new(Shape::Glow, near, size)
                .colour(colour)
                .cover(0.8)
                .alpha(fx.between(0.45, 0.9))
                .how([0.35, 0.0, 0.0, 0.0])
                .going(going, 0.0)
                .life(fx.between(3.0, 5.0))
                .fade(0.15, 0.25)
        }
        Drift::Embers => {
            let size = fx.between(0.02, 0.045);
            let going = Vec3::new(
                fx.between(-0.2, 0.7),
                fx.between(0.7, 1.6),
                fx.between(-0.3, 0.3),
            );
            Mote::new(Shape::Glow, near, size)
                .colour(colour * fx.between(1.0, 2.2))
                .how([0.6, 0.0, 0.0, 0.0])
                .going(going, 0.0)
                .life(fx.between(1.8, 3.4))
                .fade(0.2, 0.5)
                .grow(0.4)
        }
        Drift::Dust => {
            let size = fx.between(0.02, 0.05);
            let going = fx.anywhere() * 0.18 + Vec3::Y * 0.12;
            Mote::new(Shape::Glow, near, size)
                .colour(colour)
                .alpha(fx.between(0.25, 0.7))
                .how([0.15, 0.0, 0.0, 0.0])
                .going(going, 0.0)
                .life(fx.between(3.0, 6.0))
                .fade(0.35, 0.35)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bowl_burns_as_high_as_the_gate_is_sound_and_not_at_all_when_it_is_down() {
        let burning = |hp: f32, reviving: f32| {
            let mut app = App::new();
            app.insert_resource(GameSession {
                core_hp: hp,
                core_max_hp: 100.0,
                gate_revive_remaining: reviving,
                ..default()
            })
            .insert_resource(Time::<()>::default())
            .init_resource::<Stage>()
            .init_resource::<Fx>()
            .add_systems(Update, burn);
            for _ in 0..240 {
                app.world_mut()
                    .resource_mut::<Time>()
                    .advance_by(std::time::Duration::from_millis(16));
                app.update();
            }
            app.world()
                .resource::<Fx>()
                .motes()
                .filter(|mote| mote.shape == Shape::Film)
                .filter(|mote| mote.at.x < -5.5 && mote.at.y > 5.0)
                .map(|mote| mote.high.length())
                .fold(0.0, f32::max)
        };
        let (sound, worn, down) = (burning(100.0, 0.0), burning(10.0, 0.0), burning(0.0, 3.0));
        assert!(sound > worn * 1.4, "{sound} {worn}");
        assert!(worn > 0.0);
        assert_eq!(down, 0.0);
    }
}
