//! The wall shows what it goes through: stones break out when it gets worse, it comes down in a
//! cloud and is put up again in light. Camera and sound listen to [`GateImpact`].
use super::{
    GATE_POSITION, GameSession,
    combat::{CombatSet, SurvivalSet},
    fx::Fx,
    hit_feedback::HitFeedbackSet,
    road_collision::HALF_WIDTH,
    stage::gate_state,
};
use bevy::prelude::*;

/// Damage since the last shudder that triggers a new one, as a share of its full strength.
const IMPULSE_DAMAGE_FRACTION: f32 = 0.004;
const MIN_IMPULSE_SECONDS: f32 = 0.16;
const STONE: Vec3 = Vec3::new(0.50, 0.44, 0.37);
const DUST: Vec3 = Vec3::new(0.66, 0.57, 0.46);
const FALLEN: usize = 3;

pub(crate) struct GateFeedbackPlugin;

impl Plugin for GateFeedbackPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GateImpact>().add_systems(
            Update,
            feel_the_gate
                .after(CombatSet)
                .after(SurvivalSet)
                .before(HitFeedbackSet),
        );
    }
}

#[derive(Resource, Debug, Default)]
pub(crate) struct GateImpact {
    previous_hp: Option<f32>,
    state: usize,
    pending_damage: f32,
    since_impulse: f32,
    /// Set for one frame when it is struck; audio and camera read it.
    struck: Option<f32>,
}

impl GateImpact {
    /// Strength in `0..=1` of the blow that shook it in this frame, if any.
    pub(crate) const fn struck(&self) -> Option<f32> {
        self.struck
    }

    fn suffer(&mut self, session: &GameSession, delta: f32) {
        self.struck = None;
        let hp = session.core_hp;
        let lost = (self.previous_hp.replace(hp).unwrap_or(hp) - hp).max(0.0);
        let state = gate_state(session);
        let worse = state > self.state;
        self.state = state;
        if worse {
            self.struck = Some(1.0);
            self.pending_damage = 0.0;
            self.since_impulse = 0.0;
            return;
        }
        if state == FALLEN || session.paused {
            self.pending_damage = 0.0;
            return;
        }
        self.pending_damage += lost;
        self.since_impulse += delta;
        let full = session.core_max_hp.max(1.0);
        if self.pending_damage < full * IMPULSE_DAMAGE_FRACTION
            || self.since_impulse < MIN_IMPULSE_SECONDS
        {
            return;
        }
        self.struck = Some((0.3 + self.pending_damage / full * 18.0).min(1.0));
        self.pending_damage = 0.0;
        self.since_impulse = 0.0;
    }
}

fn feel_the_gate(
    time: Res<Time<Real>>,
    session: Res<GameSession>,
    mut impact: ResMut<GateImpact>,
    mut fx: ResMut<Fx>,
) {
    let before = impact.state;
    impact.suffer(&session, time.delta_secs());
    if before == impact.state {
        return;
    }
    match (before, impact.state) {
        (_, FALLEN) => {
            come_down(&mut fx);
            let few = session.plundered.div_ceil(12).min(24) as usize;
            fx.lost_coins(GATE_POSITION.with_y(0.6), few);
        }
        (FALLEN, 0) => stand_up(&mut fx),
        (before, now) if now > before => {
            for _ in 0..5 {
                let at = somewhere_on_the_wall(&mut fx);
                fx.rubble(at, Vec3::X, 4, 0.24, STONE);
                fx.dust(at.with_y(0.2), 0.9, 2);
            }
        }
        _ => {}
    }
}

fn somewhere_on_the_wall(fx: &mut Fx) -> Vec3 {
    let z = fx.between(-HALF_WIDTH, HALF_WIDTH);
    let y = fx.between(0.5, 3.0);
    Vec3::new(GATE_POSITION.x + 0.3, y, z)
}

fn come_down(fx: &mut Fx) {
    for i in 0..11 {
        let z = (i as f32 - 5.0) * HALF_WIDTH / 5.0;
        let at = Vec3::new(GATE_POSITION.x, 0.0, z);
        fx.rubble(at + Vec3::Y * 1.8, Vec3::new(0.8, 0.4, 0.0), 5, 0.42, STONE);
        let size = fx.between(1.3, 2.2);
        fx.smoke(at + Vec3::X * 0.8, size, 3, DUST, 0.9);
    }
    fx.ring_of_dust(GATE_POSITION.with_y(0.0) + Vec3::X * 1.5, 7.0, DUST);
}

fn stand_up(fx: &mut Fx) {
    let light = Vec3::new(1.0, 0.72, 0.30);
    for i in 0..9 {
        let z = (i as f32 - 4.0) * HALF_WIDTH / 4.0;
        let at = Vec3::new(GATE_POSITION.x + 0.6, 0.0, z);
        fx.dust(at, 0.9, 2);
        fx.sparks(at + Vec3::Y * 1.5, Vec3::Y, light, 6, 1.4);
    }
    let middle = GATE_POSITION.with_y(0.0) + Vec3::X * 1.2;
    fx.sign(middle, 3.0, light, 1.2);
    fx.flare(middle + Vec3::Y * 2.0, 11.0, light * 2.4, 1.0);
}

pub(crate) fn reset_run(world: &mut World) {
    world.insert_resource(GateImpact::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(hp: f32) -> GameSession {
        GameSession {
            core_hp: hp,
            core_max_hp: 100.0,
            ..default()
        }
    }

    #[test]
    fn small_wounds_add_up_to_a_shudder_and_shudders_keep_their_distance() {
        let mut impact = GateImpact::default();
        impact.suffer(&session(100.0), 0.2);
        assert_eq!(impact.struck(), None);
        impact.suffer(&session(99.8), 0.2);
        assert_eq!(impact.struck(), None);
        impact.suffer(&session(99.5), 0.2);
        assert!(impact.struck().is_some_and(|strength| strength < 0.5));
        impact.suffer(&session(97.0), 0.05);
        assert_eq!(impact.struck(), None, "too soon after the last one");
        impact.suffer(&session(97.0), 0.2);
        assert!(impact.struck().is_some_and(|strength| strength > 0.7));
    }

    #[test]
    fn it_shakes_at_full_strength_when_it_looks_worse() {
        let mut impact = GateImpact::default();
        impact.suffer(&session(68.0), 0.2);
        assert_eq!(impact.struck(), None);
        impact.suffer(&session(66.0), 0.01);
        assert_eq!(impact.struck(), Some(1.0));
        impact.suffer(&session(0.0), 0.01);
        assert_eq!(impact.struck(), Some(1.0));
        impact.suffer(&session(100.0), 0.2);
        assert_eq!(impact.struck(), None, "being rebuilt is no blow");
    }
}
