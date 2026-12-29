//! What the enemies do to the hero and to the wall, in metres and seconds.
use super::{
    super::super::{ChallengeKind, resources::GATE_POSITION, roster::Roster, skills},
    *,
};
use bevy::ecs::system::SystemId;
use std::time::Duration;

const SAPPER: u8 = 0;
const ARCHER: u8 = 3;
const RUSHER: u8 = 4;
const STALKER: u8 = 7;
/// Damage per second of everybody here, against the hero and against the wall.
const HURTS: f32 = 10.0;
const BREACH: f32 = 20.0;

/// The hero at the origin, the wall behind him, nobody else yet.
struct Battle {
    world: World,
    march: [SystemId; 2],
    frame: f32,
}

impl Battle {
    fn new() -> Self {
        let mut world = World::new();
        world.init_resource::<Time>();
        world.init_resource::<Messages<EnemyAttackCue>>();
        world.init_resource::<GameSession>();
        world.init_resource::<MarketEffects>();
        world.init_resource::<BondRuntime>();
        world.init_resource::<EncounterState>();
        world.init_resource::<RunRng>();
        world.init_resource::<SkillRuntime>();
        world.init_resource::<Roster>();
        world.init_resource::<Fx>();
        world.insert_resource(HeroVitals {
            kind: HeroKind::EmberRanger,
            armor: 0.0,
            ..default()
        });
        world.spawn((Core, Transform::from_translation(GATE_POSITION)));
        world.spawn((Hero, Transform::default()));
        let march = [world.register_system(advance), world.register_system(fly)];
        Self {
            world,
            march,
            frame: 1.0 / 60.0,
        }
    }

    fn foe(&mut self, kind: u8, x: f32, z: f32) -> Entity {
        let enemy = Enemy {
            hp: 100.0,
            max_hp: 100.0,
            speed: ENEMIES[usize::from(kind)].speed,
            damage: HURTS,
            xp: 0,
            wood: 0,
            gold: 0,
            kill_credit: 0,
            elite: false,
        };
        self.world
            .spawn((
                enemy,
                EnemyArchetype(kind),
                EnemyBreachDamage(BREACH),
                Transform::from_xyz(x, 0.0, z),
            ))
            .id()
    }

    fn pass(&mut self, seconds: f32) {
        for _ in 0..(seconds / self.frame).round() as usize {
            self.world
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs_f32(self.frame));
            for system in self.march {
                self.world.run_system(system).unwrap();
            }
        }
    }

    fn hero_to(&mut self, x: f32, z: f32) {
        let mut heroes = self.world.query_filtered::<&mut Transform, With<Hero>>();
        heroes.single_mut(&mut self.world).unwrap().translation = Vec3::new(x, 0.0, z);
    }

    fn place(&self, entity: Entity) -> Vec3 {
        self.world.get::<Transform>(entity).unwrap().translation
    }

    fn lost(&self) -> f32 {
        let vitals = self.world.resource::<HeroVitals>();
        vitals.max_health - vitals.health
    }

    fn wall_lost(&self) -> f32 {
        let session = self.world.resource::<GameSession>();
        session.core_max_hp - session.core_hp
    }

    fn break_the_wall(&mut self) {
        let mut session = self.world.resource_mut::<GameSession>();
        session.core_hp = 0.0;
        session.gate_revive_remaining = 4.0;
    }

    fn cues(&mut self) -> Vec<EnemyAttackCue> {
        self.world
            .resource_mut::<Messages<EnemyAttackCue>>()
            .drain()
            .collect()
    }

    fn shots(&mut self) -> usize {
        self.world.query::<&HostileShot>().iter(&self.world).count()
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-2
}

#[test]
fn a_blow_is_announced_and_lands_when_the_arm_comes_down() {
    let mut battle = Battle::new();
    let sapper = battle.foe(SAPPER, 1.0, 0.0);
    let period = ENEMIES[0].period;
    battle.pass(CONTACT * period - 0.05);
    assert_eq!(battle.lost(), 0.0, "the arm is still up");
    let cues = battle.cues();
    assert_eq!(cues.len(), 1);
    assert_eq!(
        (cues[0].source, cues[0].kind),
        (sapper, EnemyAttackKind::Slash)
    );
    assert!((cues[0].contact - CONTACT * period).abs() < 0.02);
    battle.pass(0.1);
    assert!(
        near(battle.lost(), HURTS * period),
        "all of the period at once"
    );
    battle.pass(period);
    assert!(near(battle.lost(), 2.0 * HURTS * period));
}

#[test]
fn who_steps_back_or_past_him_in_time_is_missed() {
    for (x, z) in [(-1.2, 0.0), (1.9, 0.0)] {
        let mut battle = Battle::new();
        battle.foe(SAPPER, 1.0, 0.0);
        battle.pass(0.3);
        battle.hero_to(x, z);
        battle.pass(0.25);
        assert_eq!(battle.cues().len(), 1, "the blow was meant for him");
        assert_eq!(battle.lost(), 0.0, "hero at {x}, {z}");
    }
}

#[test]
fn over_time_everybody_does_his_damage_at_any_frame_rate() {
    for frame in [1.0 / 144.0, 1.0 / 60.0, 1.0 / 20.0, 32.0 / 60.0] {
        let mut battle = Battle::new();
        battle.frame = frame;
        battle.hero_to(10.0, 4.0);
        battle.foe(SAPPER, GATE_POSITION.x + 0.9, 0.0);
        battle.pass(22.0);
        let blow = BREACH * ENEMIES[0].period;
        let lost = battle.wall_lost();
        assert!(
            (lost - BREACH * 22.0).abs() <= blow * 1.01,
            "frame {frame}: {lost}"
        );
    }
}

#[test]
fn pause_stops_arms_and_arrows() {
    let mut battle = Battle::new();
    battle.foe(SAPPER, 1.0, 0.0);
    let archer = battle.foe(ARCHER, 4.0, 0.0);
    battle.pass(0.43);
    let (lost, shots, place) = (battle.lost(), battle.shots(), battle.place(archer));
    assert_eq!((lost, shots), (0.0, 1));
    battle.world.resource_mut::<GameSession>().paused = true;
    battle.pass(3.0);
    assert_eq!((battle.lost(), battle.shots()), (lost, shots));
    assert_eq!(battle.place(archer), place);
    battle.world.resource_mut::<GameSession>().paused = false;
    battle.pass(0.6);
    assert!(battle.lost() > HURTS, "both of them hit after all");
}

#[test]
fn whoever_is_held_drops_his_blow_and_begins_again() {
    let mut battle = Battle::new();
    let sapper = battle.foe(SAPPER, 1.0, 0.0);
    battle.pass(0.3);
    battle
        .world
        .resource_mut::<SkillRuntime>()
        .freeze_relic(sapper, 2.1, false, false, 10.0);
    battle.pass(3.0);
    assert_eq!(battle.lost(), 0.0);
    assert_eq!(battle.place(sapper), Vec3::X);
    battle.cues();
    battle.world.insert_resource(SkillRuntime::default());
    battle.pass(0.4);
    assert_eq!((battle.cues().len(), battle.lost()), (1, 0.0), "a new blow");
    battle.pass(0.1);
    assert!(battle.lost() > 0.0);
}

#[test]
fn a_frame_in_which_the_ice_melts_counts_only_from_then_on() {
    let mut battle = Battle::new();
    battle.world.init_resource::<PlayerBuild>();
    battle.frame = 32.0 / 60.0;
    let archer = battle.foe(ARCHER, 12.0, 0.0);
    battle.world.resource_mut::<SkillRuntime>().freeze_relic(
        archer,
        ENEMIES[usize::from(ARCHER)].speed,
        false,
        false,
        0.1,
    );
    let tick = battle.world.register_system(skills::tick_skill_runtime);
    battle
        .world
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(battle.frame));
    battle.world.run_system(tick).unwrap();
    battle.world.run_system(battle.march[0]).unwrap();
    let way = ENEMIES[usize::from(ARCHER)].speed * (battle.frame - 0.1);
    assert!((battle.place(archer).x - (12.0 - way)).abs() < 1e-4);
}

#[test]
fn everybody_strikes_the_wall_where_he_meets_it_and_nobody_passes() {
    for (kind, lane) in [(SAPPER, -4.3), (1, -2.0), (RUSHER, 0.5), (COLOSSUS, 2.0)] {
        let mut battle = Battle::new();
        battle.hero_to(10.5, 4.3);
        let foe = battle.foe(kind, 4.0, lane);
        battle.world.get_mut::<Enemy>(foe).unwrap().speed = 100.0;
        battle.pass(1.0);
        let place = battle.place(foe);
        assert!(place.x >= GATE_POSITION.x + WALL, "{kind} at {place}");
        assert_eq!(place.z, lane, "everybody keeps his lane");
        assert!(near(
            battle.wall_lost(),
            BREACH * ENEMIES[usize::from(kind)].period
        ));
        assert_eq!(battle.lost(), 0.0);
    }
}

#[test]
fn ruins_let_nobody_through_but_turn_everybody_on_the_hero() {
    for (kind, damage) in [(SAPPER, HURTS), (RUSHER, 0.0)] {
        let mut battle = Battle::new();
        battle.hero_to(-3.4, 0.0);
        let foe = battle.foe(kind, -2.4, 0.0);
        battle.world.get_mut::<Enemy>(foe).unwrap().damage = damage;
        battle.break_the_wall();
        battle.pass(0.6);
        let own = if damage > 0.0 { damage } else { BREACH };
        let period = ENEMIES[usize::from(kind)].period;
        assert!(near(battle.lost(), own * period), "{kind}");
        battle.hero_to(-5.0, 0.0);
        battle.pass(1.0);
        assert!(battle.place(foe).x >= GATE_POSITION.x + WALL);
    }
}

#[test]
fn a_rusher_goes_back_to_the_wall_as_soon_as_it_stands_again() {
    let mut battle = Battle::new();
    battle.foe(RUSHER, -3.9, 0.0);
    battle.hero_to(-3.4, 1.0);
    battle.break_the_wall();
    battle.pass(0.6);
    let lost = battle.lost();
    assert!(lost > 0.0);
    {
        let mut session = battle.world.resource_mut::<GameSession>();
        session.core_hp = session.core_max_hp;
        session.gate_revive_remaining = 0.0;
    }
    battle.pass(2.0);
    assert_eq!(battle.lost(), lost);
    assert!(battle.wall_lost() > 0.0);
}

#[test]
fn only_who_is_close_turns_on_the_hero_and_only_until_he_is_gone() {
    let mut battle = Battle::new();
    let (reach, lane) = (ENEMIES[0].reach, 3.0);
    let far = battle.foe(SAPPER, 0.0, lane);
    battle.hero_to(0.0, lane - reach - NOTICE - 0.3);
    battle.pass(0.5);
    assert_eq!(battle.place(far).z, lane, "he goes on to the wall");
    battle.hero_to(battle.place(far).x, lane - reach - NOTICE + 0.2);
    battle.pass(0.3);
    assert!(battle.place(far).z < lane - 0.3, "he comes for the hero");
    battle.hero_to(9.0, -4.0);
    battle.pass(8.0);
    assert!(battle.wall_lost() > 0.0 && battle.lost() == 0.0);
}

#[test]
fn an_arrow_takes_its_time_and_can_be_dodged() {
    let shoot = |dodge: fn(&mut Battle)| {
        let mut battle = Battle::new();
        battle.foe(ARCHER, 5.0, 0.0);
        battle.pass(CONTACT + 0.05);
        assert_eq!((battle.shots(), battle.lost()), (1, 0.0), "in the air");
        dodge(&mut battle);
        battle.pass(0.45);
        battle.lost()
    };
    assert!(near(shoot(|_| {}), HURTS * ENEMIES[3].period));
    assert_eq!(shoot(|battle| battle.hero_to(0.0, 1.2)), 0.0);
    assert_eq!(
        shoot(|battle| {
            battle
                .world
                .resource_mut::<HeroVitals>()
                .invulnerable_remaining = 5.0;
        }),
        0.0
    );
}

#[test]
fn boulders_are_for_the_wall_even_with_the_hero_in_front_of_them() {
    let blow = |siege: bool| {
        let mut battle = Battle::new();
        let kind = if siege { ARCHER } else { SIEGE_LOBBER };
        let foe = battle.foe(kind, 1.0, 0.0);
        if siege {
            battle
                .world
                .entity_mut(foe)
                .insert(EliteAffix::new(EliteAffixKind::Siege));
        }
        let period = ENEMIES[usize::from(SIEGE_LOBBER)].period;
        battle.pass(CONTACT * period + 0.05);
        assert_eq!(battle.wall_lost(), 0.0, "it is still in the air");
        battle.pass(1.1);
        assert_eq!(battle.lost(), 0.0);
        battle.wall_lost() / period
    };
    assert!(near(blow(false), HURTS * 0.35));
    assert!(
        near(blow(true), HURTS * 0.7),
        "the affix hurts twice as much"
    );
}

fn stalker(battle: &mut Battle) -> Entity {
    let foe = battle.foe(STALKER, 4.0, 0.0);
    battle.world.entity_mut(foe).insert(Burrowed { hp: 100.0 });
    // under way until the ground begins to tremble
    for _ in 0..240 {
        battle.pass(battle.frame);
        if !battle
            .world
            .resource::<Messages<EnemyAttackCue>>()
            .is_empty()
        {
            break;
        }
    }
    foe
}

#[test]
fn the_ground_trembles_before_the_stalker_strikes_and_stuns() {
    let mut battle = Battle::new();
    let foe = stalker(&mut battle);
    let cue = battle.cues()[0];
    assert_eq!((cue.source, cue.contact), (foe, BURROW_WINDUP));
    assert!(battle.place(foe).y < -1.0, "still under the ground");
    battle.pass(BURROW_WINDUP - 0.05);
    assert_eq!(battle.lost(), 0.0);
    battle.pass(0.1);
    assert_eq!(battle.place(foe).y, 0.0);
    assert!(battle.world.get::<Burrowed>(foe).is_none());
    assert!(near(battle.lost(), HURTS * ENEMIES[7].period));
    assert_eq!(
        battle.world.resource::<HeroVitals>().stunned_remaining,
        BURROW_STUN
    );
}

#[test]
fn off_the_trembling_ground_nobody_is_hurt() {
    let mut battle = Battle::new();
    let foe = stalker(&mut battle);
    battle.hero_to(-2.5, 0.0);
    battle.pass(BURROW_WINDUP + 0.05);
    assert!(battle.world.get::<Burrowed>(foe).is_none());
    assert_eq!(battle.lost(), 0.0);
    assert_eq!(battle.world.resource::<HeroVitals>().stunned_remaining, 0.0);
}

#[test]
fn a_blow_drives_the_stalker_out_without_an_ambush() {
    let mut battle = Battle::new();
    let foe = stalker(&mut battle);
    battle.world.get_mut::<Enemy>(foe).unwrap().hp = 90.0;
    battle.pass(battle.frame);
    assert!(battle.world.get::<Burrowed>(foe).is_none());
    assert_eq!(battle.place(foe).y, 0.0);
    battle.pass(0.6);
    assert_eq!(battle.lost(), 0.0);
}

#[test]
fn those_in_a_lair_fight_only_who_comes_to_them() {
    let mut battle = Battle::new();
    let foe = battle.foe(SAPPER, 2.0, -4.0);
    let center = Vec3::new(2.0, 0.0, -5.0);
    battle
        .world
        .entity_mut(foe)
        .insert(CampCombatant { center });
    battle.hero_to(2.0, 2.0);
    battle.pass(1.0);
    assert_eq!(battle.place(foe), Vec3::new(2.0, 0.0, -4.0));
    battle.hero_to(2.0, 0.0);
    battle.pass(2.5);
    assert!(battle.lost() > 0.0);
    assert_eq!(battle.wall_lost(), 0.0);
}

#[test]
fn pressure_quickens_the_road_but_not_the_lairs() {
    let blows = |lair: bool| {
        let mut battle = Battle::new();
        battle.world.init_resource::<EnemyPressureSettings>();
        battle.world.resource_mut::<GameSession>().wave = 25;
        let foe = battle.foe(SAPPER, 1.0, 0.0);
        if lair {
            let center = Vec3::X;
            battle
                .world
                .entity_mut(foe)
                .insert(CampCombatant { center });
        }
        battle.pass(11.0);
        battle.cues().len() as f32
    };
    let more = EnemyPressureSettings::default().at_wave(25).attack;
    assert!(more > 1.3);
    assert!((blows(false) / blows(true) - more).abs() < 0.2);
}

#[test]
fn challengers_and_the_echo_come_for_the_hero_alone() {
    for echo in [false, true] {
        let mut battle = Battle::new();
        let foe = battle.foe(SAPPER, 3.0, 0.0);
        if echo {
            battle.world.entity_mut(foe).insert(ArchiveEcho);
        } else {
            battle.world.entity_mut(foe).insert(TrialEnemy {
                level: 1,
                reward: 0,
                kind: ChallengeKind::Tower,
            });
        }
        battle.hero_to(9.0, 0.0);
        battle.pass(1.0);
        assert!(battle.place(foe).x > 3.5, "he turns round");
        battle.pass(5.0);
        assert!(battle.lost() > 0.0);
        assert_eq!(battle.wall_lost(), 0.0);
        // ice holds him like everybody else
        battle
            .world
            .resource_mut::<SkillRuntime>()
            .freeze_relic(foe, 2.0, false, false, 10.0);
        let lost = battle.lost();
        battle.pass(3.0);
        assert_eq!(battle.lost(), lost);
    }
}

fn who(world: &mut World, at: Vec2, mass: f32) -> Presence {
    Presence {
        entity: world.spawn_empty().id(),
        from: Vec3::new(at.x, 0.0, at.y),
        radius: 0.4,
        mass,
    }
}

#[test]
fn neighbours_push_each_other_apart_and_the_heavier_one_yields_less() {
    let mut world = World::new();
    let crowd = [
        who(&mut world, Vec2::ZERO, 1.0),
        who(&mut world, Vec2::new(0.5, 0.0), 4.0),
        who(&mut world, Vec2::new(5.0, 0.0), 1.0),
    ];
    let pushed = shoves(&crowd, None, SPRING);
    assert!(pushed[0].x < 0.0 && pushed[1].x > 0.0);
    assert!((pushed[0].x + pushed[1].x * 4.0).abs() < 1e-4);
    assert_eq!(pushed[2], Vec2::ZERO);
}

#[test]
fn two_on_one_spot_find_a_way_out() {
    let mut world = World::new();
    let crowd = [
        who(&mut world, Vec2::ONE, 1.0),
        who(&mut world, Vec2::ONE, 1.0),
    ];
    let pushed = shoves(&crowd, None, SPRING);
    assert!(pushed[0].length() > 1.0);
    assert!((pushed[0] + pushed[1]).length() < 1e-5);
}

#[test]
fn nobody_stands_inside_the_hero() {
    let mut world = World::new();
    let crowd = [who(&mut world, Vec2::new(0.3, 0.0), 1.0)];
    assert!(shoves(&crowd, Some(Vec2::ZERO), SPRING)[0].x > 0.0);
    assert_eq!(shoves(&crowd, None, SPRING)[0], Vec2::ZERO);
}

#[test]
fn a_shot_hits_only_what_is_on_its_way() {
    let (from, to) = (Vec2::new(5.0, 0.0), Vec2::new(-1.0, 0.0));
    assert!(passes(from, to, Vec2::new(0.0, 0.2)) < SHOT_HITS);
    assert!(passes(from, to, Vec2::new(0.0, 0.9)) > SHOT_HITS);
    assert!(passes(from, to, Vec2::new(-3.0, 0.0)) > SHOT_HITS);
}
