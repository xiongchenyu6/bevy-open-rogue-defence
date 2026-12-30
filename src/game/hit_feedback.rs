//! How a blow feels: which hits landed in this frame, how much the picture shakes and closes in,
//! when time holds its breath, and the red at the rim of the picture when the hero is in danger.
//!
//! `projectile_hits` is the single entry point of damage, so it records one [`HitEvent`] per hit.
//! Everybody reads the events of the same frame; they are forgotten in `Last`.
use super::{
    Enemy, GameSession, Hero, HeroVitals,
    arena::BattleCamera,
    bonds::DamageElement,
    combat::{CombatSet, SurvivalSet},
    gate_feedback::GateImpact,
};
use bevy::prelude::*;

const MAX_EVENTS_PER_FRAME: usize = 256;
/// Metres on the painting.
const MAX_SHAKE: f32 = 0.30;
const SHAKE_DECAY_PER_SECOND: f32 = 2.4;
/// Share of the view that a great blow takes away for a moment.
const MAX_PUNCH: f32 = 0.055;
/// Time stops only at the speeds at which blows can be felt.
const HIT_STOP_MAX_BATTLE_SPEED: f32 = 2.0;
const HIT_STOP_TIME_SCALE: f32 = 0.06;
const HIT_STOP_COOLDOWN_SECONDS: f32 = 0.5;
const HURT_THRESHOLD_FRACTION: f32 = 0.01;
/// The rim of the picture gets red when this share of his life went at once or nearly so...
const PAIN: f32 = 0.06;
/// ...which is forgotten at this rate, in shares per second.
const RELIEF: f32 = 0.22;
/// Below this share of life the rim beats like a heart until he is better.
const FAINT: f32 = 0.3;
/// Enemies this close are candidates for "who hit the hero".
const ATTACKER_SEARCH_RADIUS: f32 = 9.0;

pub(crate) struct HitFeedbackPlugin;

/// Runs after combat resolves; audio reads the same frame's events after it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct HitFeedbackSet;

impl Plugin for HitFeedbackPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HitFeedback>()
            .init_resource::<Jolt>()
            .init_resource::<HitStop>()
            .configure_sets(Update, HitFeedbackSet.after(CombatSet).after(SurvivalSet))
            .add_systems(Startup, spawn_red_rim)
            .add_systems(
                Update,
                (
                    detect_hero_hurt,
                    react_to_hits,
                    apply_hit_stop,
                    apply_jolt,
                    redden,
                )
                    .chain()
                    .in_set(HitFeedbackSet),
            )
            .add_systems(Last, clear_frame_events.after(super::audio::Listen));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HitWeight {
    Normal,
    Elite,
    Boss,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HitEvent {
    pub(crate) target: Entity,
    pub(crate) position: Vec3,
    /// Horizontal travel direction of the blow; zero when unknown.
    pub(crate) direction: Vec3,
    pub(crate) element: DamageElement,
    pub(crate) weight: HitWeight,
    /// Health it took.
    pub(crate) amount: f32,
    pub(crate) critical: bool,
    pub(crate) killed: bool,
}

/// Landed hits and hero damage observed this frame.
#[derive(Resource, Default, Debug)]
pub(crate) struct HitFeedback {
    events: Vec<HitEvent>,
    hero_hurt: bool,
    /// Share of his life that the hero lost in this frame.
    hero_lost: f32,
    /// Horizontal direction the hero is knocked towards (away from the attacker).
    hero_push: Vec3,
    previous_missing_health: Option<f32>,
}

impl HitFeedback {
    pub(crate) fn push(&mut self, event: HitEvent) {
        if self.events.len() < MAX_EVENTS_PER_FRAME {
            self.events.push(event);
        }
    }

    pub(crate) fn events(&self) -> &[HitEvent] {
        &self.events
    }

    pub(crate) const fn hero_hurt(&self) -> bool {
        self.hero_hurt
    }

    pub(crate) const fn hero_push(&self) -> Vec3 {
        self.hero_push
    }
}

/// What the camera feels.
#[derive(Resource, Default, Debug)]
struct Jolt {
    trauma: f32,
    punch: f32,
    closing: f32,
}

impl Jolt {
    fn shake(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).min(1.0);
    }

    fn punch(&mut self, amount: f32) {
        let amount = amount.clamp(0.0, MAX_PUNCH);
        self.punch = (self.punch + amount).min(MAX_PUNCH);
        self.closing = self.closing.max(amount * 7.5);
    }

    /// Where the picture is now; then it calms down.
    fn feel(&mut self, now: f32, dt: f32) -> (Vec2, f32) {
        let amount = self.trauma * self.trauma * MAX_SHAKE;
        let wave = |a: f32, b: f32, c: f32, turn: f32| {
            (now * a + turn).sin() * 0.52
                + (now * b + turn * 2.3 + 1.3).sin() * 0.30
                + (now * c + turn * 0.6 + 2.7).sin() * 0.18
        };
        let felt = (
            Vec2::new(wave(61.0, 37.0, 19.0, 0.0), wave(53.0, 29.0, 17.0, 0.7)) * amount,
            self.punch,
        );
        // the blow is shown before it wears off, or at 30 frames a small one is never seen
        self.trauma = (self.trauma - SHAKE_DECAY_PER_SECOND * dt).max(0.0);
        let dt = dt.min(0.05);
        let pull = 18.0_f32;
        self.closing += (-pull * pull * self.punch - 2.0 * pull * self.closing) * dt;
        self.punch = (self.punch + self.closing * dt).clamp(0.0, MAX_PUNCH);
        if self.punch < 1e-4 && self.closing.abs() < 1e-3 {
            (self.punch, self.closing) = (0.0, 0.0);
        }
        felt
    }
}

#[derive(Resource, Default, Debug)]
pub(crate) struct HitStop {
    remaining: f32,
    cooldown: f32,
    restore_speed: f32,
    /// Asked for a scene: seconds, and how fast time runs meanwhile.
    scene: Option<(f32, f32)>,
    applied_speed: f32,
    requested: f32,
}

impl HitStop {
    /// For `seconds` of the clock on the wall the battle goes on at `speed`.
    pub(crate) fn slow(&mut self, seconds: f32, speed: f32) {
        self.scene = Some((seconds, speed));
    }
}

/// Red that creeps in from the corners, under the interface.
#[derive(Component, Default)]
struct RedRim {
    pain: f32,
    shown: f32,
}

fn spawn_red_rim(mut commands: Commands) {
    commands.spawn((
        Name::new("Red rim of the picture"),
        RedRim::default(),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundGradient::default(),
        GlobalZIndex(-1),
        Pickable::IGNORE,
    ));
}

fn rim(strength: f32) -> BackgroundGradient {
    let red = |alpha: f32| Color::srgba(0.72, 0.02, 0.03, alpha * strength);
    RadialGradient::new(
        UiPosition::CENTER,
        // through the four corners: the middle of every side stays nearly clear
        RadialGradientShape::Ellipse(percent(71), percent(71)),
        vec![
            ColorStop::new(red(0.0), percent(62)),
            ColorStop::new(red(0.3), percent(84)),
            ColorStop::new(red(1.0), percent(100)),
        ],
    )
    .into()
}

fn detect_hero_hurt(
    vitals: Option<Res<HeroVitals>>,
    heroes: Query<&GlobalTransform, With<Hero>>,
    enemies: Query<&GlobalTransform, With<Enemy>>,
    mut feedback: ResMut<HitFeedback>,
) {
    let Some(vitals) = vitals else {
        return;
    };
    // Hero selection, equipment and level changes preserve the missing-health
    // amount while changing both health and its maximum. Observe actual new
    // wounds, including damage taken in the same frame as a maximum change.
    let missing_health = (vitals.max_health - vitals.health).max(0.0);
    if let Some(previous) = feedback.previous_missing_health {
        let lost = (missing_health - previous) / vitals.max_health.max(1.0);
        feedback.hero_lost = if vitals.alive { lost.max(0.0) } else { 0.0 };
        if vitals.alive && lost > HURT_THRESHOLD_FRACTION {
            feedback.hero_hurt = true;
            if let Some(hero) = heroes.iter().next() {
                let attackers = enemies.iter().map(GlobalTransform::translation);
                feedback.hero_push = knockback_direction(hero.translation(), attackers);
            }
        }
    }
    feedback.previous_missing_health = Some(missing_health);
}

/// Away from the nearest enemy; invaders come from +X, so default to -X.
fn knockback_direction(hero: Vec3, attackers: impl Iterator<Item = Vec3>) -> Vec3 {
    attackers
        .map(|enemy| Vec3::new(hero.x - enemy.x, 0.0, hero.z - enemy.z))
        .filter(|away| away.length_squared() <= ATTACKER_SEARCH_RADIUS * ATTACKER_SEARCH_RADIUS)
        .min_by(|left, right| left.length_squared().total_cmp(&right.length_squared()))
        .and_then(Vec3::try_normalize)
        .unwrap_or(Vec3::NEG_X)
}

/// A volley is one impact, not one jolt per arrow: only the strongest of the frame counts.
fn react_to_hits(
    feedback: Res<HitFeedback>,
    deeds: Option<Res<super::deeds::Deeds>>,
    session: Res<GameSession>,
    gate: Option<Res<GateImpact>>,
    mut jolt: ResMut<Jolt>,
    mut hit_stop: ResMut<HitStop>,
) {
    if session.finished {
        return;
    }
    let (mut trauma, mut punch) = (0.0_f32, 0.0_f32);
    for event in feedback.events() {
        trauma = trauma.max(shake_trauma(*event));
        punch = punch.max(punch_share(*event));
        hit_stop.requested = hit_stop.requested.max(hit_stop_seconds(*event));
    }
    if feedback.hero_hurt() {
        trauma = trauma.max(0.32);
        punch = punch.max(0.024);
    }
    if deeds.is_some_and(|deeds| deeds.ultimate.is_some()) {
        trauma = trauma.max(0.28);
        punch = punch.max(0.028);
    }
    if let Some(strength) = gate.as_deref().and_then(GateImpact::struck) {
        trauma = trauma.max(0.16 * strength * strength);
    }
    jolt.shake(trauma);
    if punch > 0.0 {
        jolt.punch(punch);
    }
}

fn punch_share(event: HitEvent) -> f32 {
    match (event.killed, event.weight, event.critical) {
        (true, HitWeight::Boss, _) => 0.055,
        (true, HitWeight::Elite, _) => 0.032,
        (false, HitWeight::Boss, true) => 0.012,
        _ => 0.0,
    }
}

fn shake_trauma(event: HitEvent) -> f32 {
    match (event.killed, event.weight, event.critical) {
        (true, HitWeight::Boss, _) => 1.0,
        (true, HitWeight::Elite, _) => 0.45,
        (false, HitWeight::Boss, true) => 0.16,
        (_, _, true) => 0.07,
        _ => 0.0,
    }
}

/// Lesser blows only stop their victim (`Figure::stop_short`): a horde is hit all the time.
fn hit_stop_seconds(event: HitEvent) -> f32 {
    match (event.killed, event.weight) {
        (true, HitWeight::Boss) => 0.16,
        (true, HitWeight::Elite) => 0.055,
        _ => 0.0,
    }
}

fn apply_hit_stop(
    time: Res<Time<Real>>,
    session: Res<GameSession>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut hit_stop: ResMut<HitStop>,
) {
    let delta = time.delta_secs();
    if let Some((seconds, slow)) = hit_stop.scene.take()
        && !session.paused
        && !session.finished
    {
        let speed = virtual_time.relative_speed();
        if hit_stop.remaining <= 0.0 || speed != hit_stop.applied_speed {
            hit_stop.restore_speed = speed;
        }
        hit_stop.remaining = seconds;
        hit_stop.applied_speed = slow;
        virtual_time.set_relative_speed(slow);
        return;
    }
    hit_stop.cooldown = (hit_stop.cooldown - delta).max(0.0);
    let requested = std::mem::take(&mut hit_stop.requested);
    if hit_stop.remaining > 0.0 {
        hit_stop.remaining -= delta;
        if hit_stop.remaining <= 0.0 {
            // Battle-speed changes during the freeze win over the saved speed.
            if virtual_time.relative_speed() == hit_stop.applied_speed {
                virtual_time.set_relative_speed(hit_stop.restore_speed);
            }
            hit_stop.cooldown = HIT_STOP_COOLDOWN_SECONDS;
        }
        return;
    }
    let speed = virtual_time.relative_speed();
    if requested <= 0.0
        || hit_stop.cooldown > 0.0
        || session.paused
        || session.finished
        || speed > HIT_STOP_MAX_BATTLE_SPEED
    {
        return;
    }
    hit_stop.remaining = requested;
    hit_stop.restore_speed = speed;
    hit_stop.applied_speed = speed * HIT_STOP_TIME_SCALE;
    virtual_time.set_relative_speed(hit_stop.applied_speed);
}

fn apply_jolt(
    time: Res<Time<Real>>,
    session: Res<GameSession>,
    mut jolt: ResMut<Jolt>,
    mut cameras: Query<&mut BattleCamera>,
) {
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };
    let (shake, punch) = if session.still() {
        (Vec2::ZERO, 0.0)
    } else {
        jolt.feel(time.elapsed_secs(), time.delta_secs())
    };
    camera.shake = shake;
    camera.punch = punch;
}

fn redden(
    time: Res<Time<Real>>,
    session: Option<Res<GameSession>>,
    vitals: Option<Res<HeroVitals>>,
    feedback: Res<HitFeedback>,
    mut rims: Query<(&mut RedRim, &mut BackgroundGradient)>,
) {
    let still = session.is_some_and(|session| session.still() || session.finished);
    let life = vitals
        .filter(|vitals| vitals.alive)
        .map_or(1.0, |vitals| vitals.health / vitals.max_health.max(1.0));
    let faint = ((FAINT - life) / FAINT).clamp(0.0, 1.0);
    let heart = (time.elapsed_secs() * (6.0 + 3.0 * faint)).sin() * 0.5 + 0.5;
    for (mut red, mut gradient) in &mut rims {
        red.pain = (red.pain + feedback.hero_lost - RELIEF * time.delta_secs()).clamp(0.0, 0.25);
        let beats = if faint > 0.0 {
            0.2 + 0.2 * faint + 0.15 * heart
        } else {
            0.0
        };
        let strength = if still {
            0.0
        } else {
            ((red.pain - PAIN) * 5.0).clamp(0.0, 0.7).max(beats)
        };
        if (strength - red.shown).abs() > 0.004 {
            red.shown = strength;
            *gradient = rim(strength);
        }
    }
}

fn clear_frame_events(mut feedback: ResMut<HitFeedback>) {
    feedback.events.clear();
    feedback.hero_hurt = false;
    feedback.hero_lost = 0.0;
}

pub(crate) fn reset_run(world: &mut World) {
    world.insert_resource(HitFeedback::default());
    world.insert_resource(Jolt::default());
    world.insert_resource(HitStop::default());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn event(weight: HitWeight, critical: bool, killed: bool) -> HitEvent {
        HitEvent {
            direction: Vec3::X,
            target: Entity::from_bits(1),
            position: Vec3::ZERO,
            element: DamageElement::Physical,
            weight,
            amount: 10.0,
            critical,
            killed,
        }
    }

    const ELITE_FALLS: HitEvent = HitEvent {
        target: Entity::PLACEHOLDER,
        position: Vec3::ZERO,
        direction: Vec3::X,
        element: DamageElement::Physical,
        weight: HitWeight::Elite,
        amount: 10.0,
        critical: false,
        killed: true,
    };

    #[test]
    fn heavier_kills_shake_and_freeze_harder() {
        let normal = event(HitWeight::Normal, false, true);
        let elite = event(HitWeight::Elite, false, true);
        let boss = event(HitWeight::Boss, false, true);
        assert_eq!(shake_trauma(event(HitWeight::Normal, false, false)), 0.0);
        assert!(shake_trauma(normal) < shake_trauma(elite));
        assert!(shake_trauma(elite) < shake_trauma(boss));
        assert_eq!(hit_stop_seconds(normal), 0.0);
        assert!(hit_stop_seconds(elite) < hit_stop_seconds(boss));
    }

    fn stop_app(speed: f32) -> App {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<Time<Virtual>>()
            .init_resource::<GameSession>()
            .init_resource::<HitFeedback>()
            .init_resource::<HitStop>()
            .init_resource::<Jolt>()
            .add_systems(Update, (react_to_hits, apply_hit_stop).chain());
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_relative_speed(speed);
        app
    }

    fn frame(app: &mut App, hits: usize, hit: HitEvent, millis: u64) {
        let mut feedback = app.world_mut().resource_mut::<HitFeedback>();
        feedback.events.clear();
        for _ in 0..hits {
            feedback.push(hit);
        }
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_millis(millis));
        app.update();
    }

    fn speed(app: &App) -> f32 {
        app.world().resource::<Time<Virtual>>().relative_speed()
    }

    #[test]
    fn time_stops_once_for_a_heavy_kill_however_many_fall_together() {
        for count in [1, 100] {
            let mut app = stop_app(1.0);
            frame(&mut app, count, ELITE_FALLS, 16);
            assert_eq!(speed(&app), HIT_STOP_TIME_SCALE);
            for _ in 0..4 {
                frame(&mut app, 0, ELITE_FALLS, 16);
            }
            assert_eq!(speed(&app), 1.0);
        }
    }

    #[test]
    fn a_horde_being_hit_does_not_stop_time() {
        for (critical, killed) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut app = stop_app(1.0);
            frame(
                &mut app,
                100,
                event(HitWeight::Normal, critical, killed),
                16,
            );
            assert_eq!(speed(&app), 1.0);
        }
    }

    #[test]
    fn heavy_kills_in_a_row_leave_time_to_breathe() {
        let mut app = stop_app(1.0);
        let mut still = 0;
        for _ in 0..72 {
            frame(&mut app, 10, ELITE_FALLS, 16);
            still += usize::from(speed(&app) < 1.0);
        }
        assert!(
            (4..=16).contains(&still),
            "{still} of 72 frames stood still"
        );
    }

    #[test]
    fn time_does_not_stop_when_paused_finished_or_fast_forwarded() {
        for (paused, finished, before) in
            [(true, false, 1.0), (false, true, 1.0), (false, false, 8.0)]
        {
            let mut app = stop_app(before);
            let mut session = app.world_mut().resource_mut::<GameSession>();
            session.paused = paused;
            session.finished = finished;
            frame(&mut app, 100, ELITE_FALLS, 16);
            assert_eq!(speed(&app), before);
        }
    }

    #[test]
    fn a_speed_chosen_while_time_stands_still_is_kept() {
        let mut app = stop_app(1.0);
        frame(&mut app, 1, ELITE_FALLS, 16);
        assert!(speed(&app) < 1.0);
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_relative_speed(4.0);
        frame(&mut app, 0, ELITE_FALLS, 80);
        assert_eq!(speed(&app), 4.0);
    }

    #[test]
    fn the_picture_moves_at_once_stays_in_bounds_and_comes_to_rest() {
        let mut jolt = Jolt::default();
        jolt.shake(0.45);
        jolt.punch(0.032);
        let (shake, punch) = jolt.feel(0.4, 0.1);
        assert!(
            shake.length() > 0.0 && punch > 0.0,
            "even on a slow machine"
        );
        for i in 0..300 {
            if i < 100 {
                jolt.shake(1.0);
                jolt.punch(1.0);
            }
            let (shake, punch) = jolt.feel(i as f32 / 60.0, 1.0 / 60.0);
            assert!(shake.abs().max_element() <= MAX_SHAKE && punch <= MAX_PUNCH);
        }
        assert_eq!(jolt.feel(6.0, 1.0 / 60.0), (Vec2::ZERO, 0.0));
    }

    #[test]
    fn hero_is_knocked_away_from_the_nearest_attacker() {
        let hero = Vec3::new(-8.0, 0.0, 0.0);
        let push = knockback_direction(
            hero,
            [Vec3::new(-6.0, 0.0, 0.0), Vec3::new(-8.0, 0.0, 5.0)].into_iter(),
        );
        assert!((push - Vec3::NEG_X).length() < 1e-5);
        assert_eq!(knockback_direction(hero, std::iter::empty()), Vec3::NEG_X);
    }

    #[test]
    fn hero_hurt_observes_wounds_not_hero_or_maximum_changes() {
        let mut world = World::new();
        world.init_resource::<HitFeedback>();
        world.init_resource::<Time<Real>>();
        world.insert_resource(HeroVitals::for_hero(super::super::HeroKind::StormSavant, 1));
        world.run_system_cached(spawn_red_rim).unwrap();
        world.run_system_cached(detect_hero_hurt).unwrap();

        // Exercise the real 800 -> 752 initial selection that formerly hurt
        // the full-health archer and flashed the entire screen red.
        world.insert_resource(HeroVitals::for_hero(super::super::HeroKind::EmberRanger, 1));
        world.run_system_cached(detect_hero_hurt).unwrap();
        world.run_system_cached(redden).unwrap();
        assert!(!world.resource::<HitFeedback>().hero_hurt());
        assert_eq!(world.query::<&RedRim>().single(&world).unwrap().shown, 0.0);

        for (maximum, health, expected) in [
            (752.0, 652.0, true),  // An ordinary real wound.
            (800.0, 700.0, false), // Max increases, same 100 missing.
            (600.0, 500.0, false), // Max decreases, same 100 missing.
            (900.0, 760.0, true),  // Max increases AND 40 damage is taken.
            (700.0, 520.0, true),  // Max decreases AND 40 damage is taken.
            (700.0, 620.0, false), // Healing does not flash.
        ] {
            world.run_system_cached(clear_frame_events).unwrap();
            {
                let mut vitals = world.resource_mut::<HeroVitals>();
                vitals.max_health = maximum;
                vitals.health = health;
            }
            world.run_system_cached(detect_hero_hurt).unwrap();
            assert_eq!(
                world.resource::<HitFeedback>().hero_hurt(),
                expected,
                "health={health}, maximum={maximum}"
            );
        }
    }

    #[test]
    fn the_rim_gets_red_for_a_heavy_blow_and_when_life_runs_out() {
        let red = |life: f32, lost: f32| {
            let mut world = World::new();
            world.init_resource::<Time<Real>>();
            world.insert_resource(HitFeedback {
                hero_lost: lost,
                ..default()
            });
            world.insert_resource(HeroVitals {
                health: life * 100.0,
                max_health: 100.0,
                alive: true,
                ..HeroVitals::default()
            });
            world.run_system_cached(spawn_red_rim).unwrap();
            world.run_system_cached(redden).unwrap();
            world.query::<&RedRim>().single(&world).unwrap().shown
        };
        assert_eq!(red(0.98, 0.02), 0.0, "a scratch is no alarm");
        assert!(red(0.8, 0.15) > 0.3);
        assert!(red(0.2, 0.0) > 0.25 && red(0.03, 0.0) > red(0.25, 0.0));
    }

    #[test]
    fn hero_hurt_ignores_healing_and_chip_damage() {
        let mut feedback = HitFeedback {
            previous_missing_health: Some(0.0),
            ..default()
        };
        let mut world = World::new();
        world.insert_resource(HeroVitals {
            health: 99.5,
            max_health: 100.0,
            alive: true,
            ..HeroVitals::default()
        });
        std::mem::swap(
            &mut *world.get_resource_or_insert_with(HitFeedback::default),
            &mut feedback,
        );
        world.run_system_cached(detect_hero_hurt).unwrap();
        assert!(!world.resource::<HitFeedback>().hero_hurt());
        world.resource_mut::<HeroVitals>().health = 80.0;
        world.run_system_cached(detect_hero_hurt).unwrap();
        assert!(world.resource::<HitFeedback>().hero_hurt());
    }
}
