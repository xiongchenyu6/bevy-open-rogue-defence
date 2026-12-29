//! Who is on the battlefield. Everybody comes and goes through here, so that the limits hold and
//! nobody disappears in the middle of a frame that still talks to them.
use super::{
    BossEnemy, Burrowed, Enemy, EnemyArchetype, PlayerSummon, TrialEnemy,
    archive::ArchiveEcho,
    bonds::DamageProfile,
    bosses::BossSummon,
    combat::{Assault, CommanderAuraState, EliteAffix, EnemyArmor, EnemyBreachDamage},
    encounter_bosses::{
        AdventureSkillClock, CampArrival, CampCombatant, EncounterBoss, EncounterGuard,
    },
    figures::{Corpse, Figure, cast::Look},
    fx::Fx,
    hero_abilities::{TimedSpeedEffect, VoidPull, WetMark},
    skills::infection::Infection,
    summon_movement::FormationSlot,
};
use bevy::{
    ecs::system::SystemParam,
    platform::collections::{HashMap, HashSet},
    prelude::*,
};
use std::collections::VecDeque;

/// Everybody who may stand against the wall at once.
const MOST_FOES: usize = 160;
pub(crate) const MOST_SUMMONS: usize = 20;
/// The colour of everybody who was called to the wall.
pub(crate) const CALLED: Vec3 = Vec3::new(0.14, 0.78, 1.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rank {
    /// Comes with the waves.
    Horde,
    /// Bosses, their guards, camps, trials: there is always room kept for them.
    Special,
}

/// Somebody about to enter: look, size as a multiple of the usual one, place.
pub(crate) type Body = (&'static Look, f32, Vec3);

#[derive(Resource, Default, Debug)]
pub struct Roster {
    foes: HashMap<Entity, Rank>,
    summons: HashSet<Entity>,
    leaving: Vec<Entity>,
    /// Broods that found no room yet: where, how many.
    broods: VecDeque<(Vec3, usize)>,
    next_place: u64,
    arrivals: u32,
}

impl Roster {
    pub fn horde(&self) -> usize {
        self.foes
            .values()
            .filter(|rank| **rank == Rank::Horde)
            .count()
    }

    pub fn foes(&self) -> usize {
        self.foes.len()
    }

    pub fn summons(&self) -> usize {
        self.summons.len()
    }

    pub(crate) fn room(&self) -> usize {
        MOST_FOES.saturating_sub(self.foes.len())
    }

    /// All of them or nobody.
    pub(crate) fn admit(
        &mut self,
        commands: &mut Commands,
        rank: Rank,
        bodies: &[Body],
    ) -> Option<Vec<Entity>> {
        if bodies.len() > self.room() {
            return None;
        }
        Some(
            bodies
                .iter()
                .map(|(look, size, at)| {
                    let mut figure = Figure::new(look).seeded(self.seed()).facing(Vec2::NEG_X);
                    figure.tall *= size;
                    let entity = commands
                        .spawn((figure, Transform::from_translation(*at)))
                        .id();
                    self.foes.insert(entity, rank);
                    entity
                })
                .collect(),
        )
    }

    /// Somebody answers the call of the player; `size` as for the others.
    pub(crate) fn summon(
        &mut self,
        commands: &mut Commands,
        (look, size, at): Body,
    ) -> Option<Entity> {
        let entity = self.call(commands, at)?;
        let mut figure = Figure::new(look).seeded(self.seed()).facing(Vec2::X);
        figure.tall *= size;
        figure.edge = CALLED.extend(0.55);
        figure.play("rise");
        commands.entity(entity).insert(figure);
        Some(entity)
    }

    /// The same without a body: whoever moves it draws it.
    pub(crate) fn call(&mut self, commands: &mut Commands, at: Vec3) -> Option<Entity> {
        if self.summons.len() >= MOST_SUMMONS {
            return None;
        }
        let entity = commands
            .spawn((
                PlayerSummon,
                FormationSlot(self.next_place),
                Transform::from_translation(at),
                Visibility::default(),
            ))
            .id();
        self.next_place += 1;
        self.summons.insert(entity);
        Some(entity)
    }

    fn seed(&mut self) -> f32 {
        self.arrivals = self.arrivals.wrapping_add(1);
        (self.arrivals as f32 * 0.618_034).fract()
    }

    /// Killed: what is left is a body that falls and burns up.
    pub(crate) fn fell(&mut self, commands: &mut Commands, entity: Entity) -> bool {
        if self.foes.remove(&entity).is_none() {
            return false;
        }
        strip(&mut commands.entity(entity));
        commands.entity(entity).insert(Corpse);
        true
    }

    pub(crate) fn fell_all(&mut self, commands: &mut Commands) {
        for entity in self.foes.keys().copied().collect::<Vec<_>>() {
            self.fell(commands, entity);
        }
    }

    /// Leaves without a fight.
    pub(crate) fn dismiss(&mut self, commands: &mut Commands, entity: Entity) -> bool {
        if self.foes.remove(&entity).is_none() && !self.summons.remove(&entity) {
            return false;
        }
        strip(&mut commands.entity(entity));
        commands.entity(entity).insert(Visibility::Hidden);
        self.leaving.push(entity);
        true
    }

    pub(crate) fn brood(&mut self, at: Vec3, count: usize) {
        if count > 0 {
            self.broods.push_back((at, count));
        }
    }

    pub(crate) fn next_brood(&mut self) -> Option<(Vec3, usize)> {
        self.broods.pop_front()
    }

    pub(crate) fn brood_waits(&mut self, at: Vec3, count: usize) {
        self.broods.push_front((at, count));
    }
}

/// The battlefield: who is on it and what is in the air.
#[derive(SystemParam)]
pub(crate) struct Field<'w> {
    pub(crate) roster: ResMut<'w, Roster>,
    pub(crate) fx: ResMut<'w, Fx>,
}

/// Takes the rules off somebody at once; the body itself stays for this frame.
fn strip(entity: &mut EntityCommands) {
    entity
        .remove::<(
            Enemy,
            EnemyArchetype,
            Burrowed,
            Assault,
            EnemyArmor,
            EnemyBreachDamage,
            EliteAffix,
            CommanderAuraState,
            BossEnemy,
            BossSummon,
            TrialEnemy,
            ArchiveEcho,
        )>()
        .remove::<(
            EncounterBoss,
            EncounterGuard,
            CampCombatant,
            CampArrival,
            AdventureSkillClock,
        )>()
        .remove::<(
            TimedSpeedEffect,
            WetMark,
            VoidPull,
            Infection,
            DamageProfile,
            PlayerSummon,
            FormationSlot,
        )>();
}

fn close_the_door(mut commands: Commands, mut roster: ResMut<Roster>) {
    for entity in std::mem::take(&mut roster.leaving) {
        commands.entity(entity).try_despawn();
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Roster>()
        .add_systems(Last, close_the_door);
}

#[cfg(test)]
mod tests {
    use super::{super::figures::cast, *};

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(plugin);
        app
    }

    fn with<T>(app: &mut App, act: impl FnOnce(&mut Roster, &mut Commands) -> T) -> T {
        let world = app.world_mut();
        let result = world.resource_scope(|world, mut roster: Mut<Roster>| {
            let mut queue = bevy::ecs::world::CommandQueue::default();
            let result = act(&mut roster, &mut Commands::new(&mut queue, world));
            queue.apply(world);
            result
        });
        app.world_mut().flush();
        result
    }

    fn bodies(count: usize) -> Vec<Body> {
        vec![(cast::look("rift_sapper"), 1.0, Vec3::ZERO); count]
    }

    #[test]
    fn a_group_enters_whole_or_not_at_all() {
        let mut app = app();
        with(&mut app, |roster, commands| {
            assert!(
                roster
                    .admit(commands, Rank::Horde, &bodies(MOST_FOES - 2))
                    .is_some()
            );
            assert!(roster.admit(commands, Rank::Special, &bodies(3)).is_none());
            assert_eq!(
                roster
                    .admit(commands, Rank::Special, &bodies(2))
                    .unwrap()
                    .len(),
                2
            );
            assert_eq!((roster.horde(), roster.room()), (MOST_FOES - 2, 0));
        });
    }

    #[test]
    fn the_fallen_stay_as_bodies_and_the_dismissed_are_gone_after_the_frame() {
        let mut app = app();
        let [killed, sent] = with(&mut app, |roster, commands| {
            let who = roster.admit(commands, Rank::Horde, &bodies(2)).unwrap();
            for entity in &who {
                commands.entity(*entity).insert(EnemyArchetype(0));
            }
            [who[0], who[1]]
        });
        with(&mut app, |roster, commands| {
            assert!(roster.fell(commands, killed) && roster.dismiss(commands, sent));
            assert!(!roster.fell(commands, killed), "nobody dies twice");
            assert_eq!(roster.foes(), 0);
        });
        assert!(app.world().get::<EnemyArchetype>(killed).is_none());
        assert!(
            app.world().get_entity(sent).is_ok(),
            "still there for this frame"
        );
        app.update();
        assert!(app.world().get::<Corpse>(killed).is_some());
        assert!(app.world().get_entity(sent).is_err());
    }

    #[test]
    fn summons_have_their_own_limit() {
        let mut app = app();
        with(&mut app, |roster, commands| {
            let body = (cast::look("spirit_hound"), 1.0, Vec3::ZERO);
            let all: Vec<_> = (0..=MOST_SUMMONS)
                .map(|_| roster.summon(commands, body))
                .collect();
            assert_eq!(all.iter().flatten().count(), MOST_SUMMONS);
            assert!(roster.dismiss(commands, all[0].unwrap()));
            assert!(roster.summon(commands, body).is_some());
        });
    }
}
