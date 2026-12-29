//! The last minute of a run: the echo of a fallen lord comes for the hero alone.
use super::combat::{CombatSet, clear_projectiles};
use super::figures::cast;
use super::fx::Fx;
use super::roster::{Field, Rank};
use super::{BossEnemy, Enemy, GameSession, GoldChallengeState, HeroVitals, TrialState};
use bevy::prelude::*;

pub const ARCHIVE_DURATION: f32 = 60.0;
pub const ARCHIVE_ECHO_HP: f32 = 600_000.0;
const ARCHIVE_ECHO_SPEED: f32 = 2.25;
/// Per second: a blow of 72 every 1.15 s.
const ARCHIVE_ECHO_DAMAGE: f32 = 62.6;

pub struct ArchivePlugin;

impl Plugin for ArchivePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ArchiveState>().add_systems(
            Update,
            (begin_archive, run_archive).chain().after(CombatSet),
        );
    }
}

#[derive(Component)]
pub struct ArchiveEcho;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArchiveOutcome {
    #[default]
    Pending,
    Captured,
    TimedOut,
}

#[derive(Resource, Default)]
pub struct ArchiveState {
    pub active: bool,
    pub outcome: ArchiveOutcome,
    pub echo: Option<Entity>,
}

impl ArchiveState {
    pub fn resolve(&mut self, session: &mut GameSession, outcome: ArchiveOutcome) {
        self.active = false;
        self.outcome = outcome;
        self.echo = None;
        session.save_active = false;
        session.save_remaining = 0.0;
        session.finished = true;
        session.victory = true;
        session.paused = true;
    }
}

fn begin_archive(
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    mut archive: ResMut<ArchiveState>,
    mut tower: ResMut<TrialState>,
    mut gold: ResMut<GoldChallengeState>,
    mut field: Field,
    ordinary_enemies: Query<Entity, (With<Enemy>, Without<BossEnemy>, Without<ArchiveEcho>)>,
) {
    if !session.save_active || archive.active || archive.outcome != ArchiveOutcome::Pending {
        return;
    }

    for entity in &ordinary_enemies {
        field.roster.fell(&mut commands, entity);
    }
    commands.queue(clear_projectiles);
    reset_challenge(&mut *tower);
    reset_challenge(&mut *gold);

    let body = (cast::look("green_regent"), 1.1, ARRIVAL);
    let Some(echo) = field
        .roster
        .admit(&mut commands, Rank::Special, &[body])
        .map(|echo| echo[0])
    else {
        return;
    };
    commands.entity(echo).insert((
        Enemy {
            hp: ARCHIVE_ECHO_HP,
            max_hp: ARCHIVE_ECHO_HP,
            speed: ARCHIVE_ECHO_SPEED,
            damage: ARCHIVE_ECHO_DAMAGE,
            xp: 0,
            wood: 0,
            gold: 0,
            kill_credit: 0,
            elite: true,
        },
        ArchiveEcho,
    ));
    show_arrival(&mut field.fx);

    archive.active = true;
    session.save_remaining = ARCHIVE_DURATION;

    archive.echo = Some(echo);
}

/// Where the echo steps out of its rift, in sight.
const ARRIVAL: Vec3 = Vec3::new(12.0, 0.0, 0.0);

fn show_arrival(fx: &mut Fx) {
    let light = Vec3::new(0.62, 0.30, 1.0);
    fx.sign(ARRIVAL, 3.6, light, 1.8);
    fx.shock(ARRIVAL, 6.0, light);
    fx.smoke(ARRIVAL, 1.8, 10, Vec3::new(0.10, 0.05, 0.16), 0.9);
    fx.ray(ARRIVAL, ARRIVAL + Vec3::Y * 9.0, 1.8, light, 1.2);
    fx.flare(ARRIVAL + Vec3::Y * 3.0, 13.0, light * 3.0, 1.4);
}

trait ResettableChallenge {
    fn clear_active(&mut self);
}

impl ResettableChallenge for TrialState {
    fn clear_active(&mut self) {
        self.active = false;
        self.remaining = 0.0;
        self.entity = None;
    }
}

impl ResettableChallenge for GoldChallengeState {
    fn clear_active(&mut self) {
        self.active = false;
        self.remaining = 0.0;
        self.entity = None;
        self.remaining_targets = 0;
    }
}

fn reset_challenge(state: &mut impl ResettableChallenge) {
    state.clear_active();
}

/// The clock of the last minute. The echo itself fights like everybody else.
fn run_archive(
    mut commands: Commands,
    time: Res<Time>,
    mut session: ResMut<GameSession>,
    mut archive: ResMut<ArchiveState>,
    vitals: Res<HeroVitals>,
    mut field: Field,
) {
    if !archive.active || !session.save_active || session.finished || session.paused {
        return;
    }
    session.save_remaining = (session.save_remaining - time.delta_secs()).max(0.0);
    // the survival system owns life consumption and revival in the last minute too
    if session.save_remaining > 0.0 || !vitals.alive || vitals.health <= 0.0 {
        return;
    }
    if let Some(entity) = archive.echo {
        field.roster.dismiss(&mut commands, entity);
    }
    commands.queue(clear_projectiles);
    archive.resolve(&mut session, ArchiveOutcome::TimedOut);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_rules_match_the_gameplay_spec() {
        assert_eq!(ARCHIVE_DURATION, 60.0);
        assert_eq!(ARCHIVE_ECHO_HP, 600_000.0);
    }

    #[test]
    fn every_archive_outcome_completes_the_run() {
        for outcome in [ArchiveOutcome::Captured, ArchiveOutcome::TimedOut] {
            let mut session = GameSession {
                save_active: true,
                ..default()
            };
            let mut archive = ArchiveState {
                active: true,
                ..default()
            };
            archive.resolve(&mut session, outcome);
            assert!(session.finished);
            assert!(session.victory);
            assert!(session.paused);
            assert!(!session.save_active);
            assert_eq!(archive.outcome, outcome);
        }
    }

    #[test]
    fn archive_echo_is_not_a_q_or_w_challenge() {
        let mut world = World::new();
        let echo = world.spawn(ArchiveEcho).id();
        world.spawn(super::super::TrialEnemy {
            level: 1,
            reward: 1,
            kind: super::super::ChallengeKind::Tower,
        });

        let mut trials = world.query_filtered::<Entity, With<super::super::TrialEnemy>>();
        assert!(!trials.iter(&world).any(|entity| entity == echo));
    }

    #[test]
    fn the_last_minute_runs_out_only_while_the_hero_lives() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.init_resource::<Time>();
        world.init_resource::<super::super::roster::Roster>();
        world.init_resource::<Fx>();
        world.init_resource::<HeroVitals>();
        world.insert_resource(GameSession {
            save_active: true,
            save_remaining: 0.5,
            ..default()
        });
        world.insert_resource(ArchiveState {
            active: true,
            ..default()
        });
        world
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(1));
        world.resource_mut::<HeroVitals>().alive = false;
        world.run_system_once(run_archive).unwrap();
        assert!(!world.resource::<GameSession>().finished);
        world.resource_mut::<HeroVitals>().alive = true;
        world.run_system_once(run_archive).unwrap();
        assert!(world.resource::<GameSession>().finished);
        assert_eq!(
            world.resource::<ArchiveState>().outcome,
            ArchiveOutcome::TimedOut
        );
    }
}
