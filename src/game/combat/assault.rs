//! The enemies come up the road and strike. Nobody walks through anybody, everybody stops where the
//! arm reaches, lifts it and only then does damage: who has stepped away by then is missed. What the
//! figures show is announced with every blow, so the picture cannot say anything else.
use super::super::audio::Cue;
use super::{
    super::{
        bosses::{BossAction, BossRuntime},
        encounter_bosses::{CampCombatant, EncounterBoss},
        hero_fusion::HeroFusion,
        missiles::{Kind, Missile},
        resources::Foe,
        road_collision::HALF_WIDTH,
    },
    *,
};
use bevy::ecs::query::QueryData;

/// When a blow lands, as a share of the time from one to the next.
const CONTACT: f32 = 0.42;
/// A step this long out of reach is enough to be missed.
const SLACK: f32 = 0.35;
/// So far to the side of where it was meant a blow still hits.
const SWEEP: f32 = 1.25;
/// They stop a little inside their reach.
const STAND: f32 = 0.76;
/// This much closer than a blow carries they turn on the hero, and beyond that they let go of him.
const NOTICE: f32 = 1.2;
const LET_GO: f32 = 2.7;
/// Beyond this they are still out of sight: they hurry, and nobody can aim at them.
pub(crate) const ENTRANCE: f32 = 17.5;
const HURRY: f32 = 1.8;
/// Nobody stands closer to the wall than this.
const WALL: f32 = 0.65;
const HERO_BODY: f32 = 0.45;
/// How hard bodies push each other apart, per second and metre of overlap.
const SPRING: f32 = 8.0;

const BOSS_REACH: f32 = 2.7;
const BOSS_PERIOD: f32 = 1.6;
const ELITE_REACH: f32 = 1.35;
/// Reach and period of those who come for the hero alone.
const CHALLENGER: (f32, f32) = (1.35, 1.0);
const ECHO: (f32, f32) = (2.6, 1.15);

const BURROW_REVEAL: f32 = 1.6;
/// The ground trembles this long before the stalker strikes.
const BURROW_WINDUP: f32 = 0.5;
const BURROW_SPEED: f32 = 1.55;
const BURROW_STUN: f32 = 1.0;

/// What somebody is about to do.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct Assault {
    /// The arm is up.
    raised: Option<Raised>,
    /// Seconds until the next blow may begin.
    rest: f32,
    /// It has turned on the hero.
    angry: bool,
    /// Where it looks.
    facing: Vec2,
}

#[derive(Clone, Copy, Debug)]
struct Raised {
    /// Seconds until it lands.
    left: f32,
    whole: f32,
    aim: Vec3,
    at_hero: bool,
}

impl Assault {
    /// Whether a blow that travels along `direction` meets its front.
    pub(super) fn meets_front(&self, direction: Vec3) -> bool {
        self.facing.dot(direction.xz().normalize_or_zero()) < -0.35
    }
}

const COLOSSUS: u8 = 6;
const NULL_EYE: u8 = 10;
const SIEGE_LOBBER: u8 = 11;

/// What leaves their hands, if anything does.
fn thrown(kind: Option<u8>, siege: bool) -> Option<Kind> {
    if siege {
        return Some(Kind::Boulder);
    }
    match kind? {
        3 => Some(Kind::Arrow),
        CHANTER | HEALER => Some(Kind::Orb),
        SIEGE_LOBBER => Some(Kind::Boulder),
        _ => None,
    }
}

/// Something thrown by the enemy: it hits whoever is there when it arrives.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct HostileShot {
    velocity: Vec3,
    damage: f32,
    /// Seconds until it falls down, and how many there were.
    left: f32,
    whole: f32,
    /// Where it comes down.
    aim: Vec3,
    at_gate: bool,
    who: Foe,
}

const SHOT_SPEED: f32 = 11.0;
const SHOT_HITS: f32 = 0.6;
const BOULDER_HITS: f32 = 1.2;
const GRAVITY: f32 = 9.0;

/// Everything that decides how much a blow hurts.
#[derive(SystemParam)]
pub(super) struct Harm<'w> {
    session: ResMut<'w, GameSession>,
    vitals: ResMut<'w, HeroVitals>,
    market: ResMut<'w, MarketEffects>,
    bonds: ResMut<'w, BondRuntime>,
    encounters: Res<'w, EncounterState>,
    fusion: Option<Res<'w, HeroFusion>>,
    rng: ResMut<'w, RunRng>,
}

impl Harm<'_> {
    fn gate_stands(&self) -> bool {
        self.session.core_hp > 0.0 && self.session.gate_revive_remaining <= 0.0
    }

    fn hero(&mut self, who: Foe, damage: f32, hero: Vec3, gate: Vec3) {
        if !self.vitals.can_be_targeted() || self.vitals.is_invulnerable() {
            return;
        }
        let guard = hero_guard_damage_multiplier(&self.vitals, hero, gate, self.fusion.as_deref());
        if !self.bonds.evade(self.rng.unit()) {
            let before = self.vitals.health;
            self.bonds
                .take_physical_damage(&mut self.vitals, damage * guard);
            if self.vitals.health < before {
                self.vitals.struck_by = Some(who);
            }
        }
    }

    fn gate(&mut self, damage: f32) {
        self.session.core_hp = (self.session.core_hp - damage).max(0.0);
    }
}

/// Somebody who takes up room.
#[derive(Clone, Copy, Debug)]
struct Presence {
    entity: Entity,
    from: Vec3,
    radius: f32,
    /// The heavier of two moves less; nothing at all pushes a zero.
    mass: f32,
}

/// How everybody is pushed by those who stand too close, in metres per second.
fn shoves(crowd: &[Presence], hero: Option<Vec2>, spring: f32) -> Vec<Vec2> {
    let mut shoves = vec![Vec2::ZERO; crowd.len()];
    for (i, a) in crowd.iter().enumerate() {
        for (j, b) in crowd.iter().enumerate().skip(i + 1) {
            let room = a.radius + b.radius;
            let apart = (a.from - b.from).xz();
            let distance = apart.length_squared();
            if distance >= room * room || a.mass * b.mass == 0.0 {
                continue;
            }
            let distance = distance.sqrt();
            // on the same spot: any direction will do, but always the same one
            let away = if distance > 1e-3 {
                apart / distance
            } else {
                Vec2::from_angle((i * 7 + j) as f32)
            };
            let push = away * (room - distance) * spring * 2.0 / (a.mass + b.mass);
            shoves[i] += push * b.mass;
            shoves[j] -= push * a.mass;
        }
        if let Some(hero) = hero {
            let apart = a.from.xz() - hero;
            let room = a.radius + HERO_BODY;
            if a.mass > 0.0 && apart.length_squared() < room * room {
                let away = apart.try_normalize().unwrap_or(Vec2::X);
                shoves[i] += away * (room - apart.length()) * spring * 2.0;
            }
        }
    }
    for shove in &mut shoves {
        *shove = shove.clamp_length_max(4.0);
    }
    shoves
}

#[derive(QueryData)]
#[query_data(mutable)]
pub(super) struct Attacker {
    entity: Entity,
    enemy: &'static Enemy,
    boss: Option<&'static BossEnemy>,
    kind: Option<&'static EnemyArchetype>,
    breach: Option<&'static EnemyBreachDamage>,
    burrowed: Option<&'static Burrowed>,
    affix: Option<&'static EliteAffix>,
    commander: Option<&'static CommanderAuraState>,
    haste: Option<&'static TimedSpeedEffect>,
    camp: Option<&'static CampCombatant>,
    challenger: Has<TrialEnemy>,
    echo: Has<ArchiveEcho>,
    figure: Option<&'static Figure>,
    assault: &'static mut Assault,
    transform: &'static mut Transform,
}

pub(super) fn advance(
    mut commands: Commands,
    mut cues: MessageWriter<EnemyAttackCue>,
    mut field: Field,
    time: Res<Time>,
    mut harm: Harm,
    (pressure, controls, bosses): (
        Option<Res<EnemyPressureSettings>>,
        Res<SkillRuntime>,
        Option<Res<BossRuntime>>,
    ),
    leaders: Query<(&EncounterBoss, Option<&BossAction>)>,
    gates: Query<&Transform, (With<Core>, Without<Enemy>)>,
    heroes: Query<&Transform, (With<Hero>, Without<Enemy>)>,
    mut attackers: Query<Attacker>,
) {
    if harm.session.finished || harm.session.paused {
        return;
    }
    let (Ok(gate), Ok(hero)) = (gates.single(), heroes.single()) else {
        return;
    };
    let (gate, hero) = (gate.translation, hero.translation);
    let frame = time.delta_secs().max(0.0);
    // Everybody sees the same gate in this frame, even if it falls in the middle of it.
    let gate_stands = harm.gate_stands();
    let targeted = harm.vitals.can_be_targeted();
    let bounty = harm.encounters.enemy_damage_multiplier();
    let is_boss =
        |entity: Entity, boss: Option<&BossEnemy>| boss.is_some() || leaders.contains(entity);

    let mut chanters = Vec::new();
    let mut crowd = Vec::new();
    for who in &attackers {
        let from = who.transform.translation;
        let kind = who.kind.map(|kind| kind.0);
        if kind == Some(CHANTER) && !who.affix.is_some_and(|affix| affix.is_volatile_pending()) {
            chanters.push((who.entity, from));
        }
        let mass = if who.burrowed.is_some() {
            0.0
        } else if is_boss(who.entity, who.boss) {
            12.0
        } else if who.enemy.elite || matches!(kind, Some(COLOSSUS | SIEGE_LOBBER)) {
            4.0
        } else if kind == Some(1) {
            0.6
        } else {
            1.0
        };
        let planted = if who.assault.raised.is_some() {
            3.0
        } else {
            1.0
        };
        crowd.push(Presence {
            entity: who.entity,
            from,
            radius: who
                .figure
                .map_or(0.35, |figure| figure.tall * figure.look.broad),
            mass: mass * planted,
        });
    }
    // Who comes first takes the shared charges and dice first; memory order must not decide that.
    crowd.sort_unstable_by(|a, b| {
        a.from
            .x
            .total_cmp(&b.from.x)
            .then_with(|| a.from.z.total_cmp(&b.from.z))
            .then_with(|| a.from.y.total_cmp(&b.from.y))
            .then_with(|| a.entity.to_bits().cmp(&b.entity.to_bits()))
    });
    let shoves = shoves(
        &crowd,
        targeted.then(|| hero.xz()),
        SPRING.min(0.25 / frame.max(1e-3)),
    );

    for (presence, shove) in crowd.iter().zip(shoves) {
        let entity = presence.entity;
        let Ok(mut who) = attackers.get_mut(entity) else {
            continue;
        };
        let affix = who.affix;
        if affix.is_some_and(|affix| affix.is_volatile_pending()) {
            continue;
        }
        // While a leader carries out one of its own actions it neither walks nor strikes.
        if (who.boss.is_some()
            && bosses
                .as_ref()
                .is_some_and(|runtime| runtime.action_locked(entity)))
            || leaders
                .get(entity)
                .is_ok_and(|(_, action)| action.is_some())
        {
            who.assault.raised = None;
            continue;
        }
        let delta = controls.action_delta(entity, frame);
        if controls.actions_blocked(entity) || (delta <= 0.0 && frame > 0.0) {
            who.assault.raised = None;
            continue;
        }
        let camp = who.camp;
        if camp.is_some_and(|camp| hero.xz().distance(camp.center.xz()) > 6.0) {
            continue;
        }
        let is_boss = is_boss(entity, who.boss);
        let kind = who.kind.map(|kind| kind.0);
        let foe = match (leaders.get(entity), who.boss) {
            (Ok((lord, _)), _) => Foe::Lord(lord.index),
            (_, Some(boss)) => Foe::Boss(boss.index),
            _ => Foe::Horde(kind.unwrap_or(0)),
        };
        let siege = affix.is_some_and(|affix| affix.kind == EliteAffixKind::Siege);
        let def = &ENEMIES[usize::from(if siege {
            SIEGE_LOBBER
        } else {
            kind.unwrap_or(0)
        })
        .min(ENEMIES.len() - 1)];
        let duel = who.challenger || who.echo;
        let (reach, period) = if who.echo {
            ECHO
        } else if who.challenger {
            CHALLENGER
        } else if is_boss {
            (BOSS_REACH, BOSS_PERIOD)
        } else if who.enemy.elite && def.reach < 3.0 {
            (def.reach * ELITE_REACH, def.period)
        } else {
            (def.reach, def.period)
        };
        let pressure = match pressure.as_deref() {
            Some(settings) if !is_boss && !duel && camp.is_none() => {
                settings.at_wave(harm.session.wave)
            }
            _ => EnemyPressure::BASELINE,
        };
        let here = who.transform.translation;
        let frenzy = elite_action_speed_multiplier(affix.map(|affix| affix.kind));
        let commander = commander_aura_multiplier(who.commander);
        let hastened = chanters
            .iter()
            .any(|(chanter, at)| *chanter != entity && at.distance_squared(here) <= 12.25);
        let tempo = frenzy * pressure.attack;
        let mut speed = who.enemy.speed
            * frenzy
            * pressure.movement
            * commander
            * chanter_speed_multiplier(hastened)
            * who.haste.map_or(1.0, |effect| effect.multiplier)
            * harm.market.enemy_movement_multiplier(is_boss);
        if here.x > ENTRANCE - 0.5 {
            speed *= HURRY;
        }
        let own = who.enemy.damage * commander * bounty;
        let breach = who
            .breach
            .map_or(own, |breach| breach.0 * commander * bounty);
        let missile = if is_boss || duel {
            None
        } else {
            thrown(kind, siege)
        };
        let tall = who.figure.map_or(1.8, |figure| figure.tall);

        let far = here.xz().distance(hero.xz());
        let assault = &mut *who.assault;
        assault.angry = targeted
            && !matches!(
                def.behavior,
                EnemyBehavior::RushGate | EnemyBehavior::SiegeGate
            )
            && far < reach + if assault.angry { LET_GO } else { NOTICE };
        let hunts = matches!(
            def.behavior,
            EnemyBehavior::HuntHero | EnemyBehavior::BurrowAmbush
        );
        let only_hero = camp.is_some() || duel || !gate_stands;
        let at_hero = (only_hero || hunts || assault.angry) && targeted;
        if !at_hero && only_hero {
            assault.raised = None;
            continue;
        }

        if let Some(burrowed) = who.burrowed {
            let depth = tall + 0.3;
            let driven_out = who.enemy.hp < burrowed.hp - 0.5;
            if !at_hero || driven_out {
                // nobody to ambush, or found: it comes out where it is
                commands.entity(entity).remove::<Burrowed>();
                assault.raised = None;
                assault.rest = period;
                who.transform.translation.y = 0.0;
                field.fx.rubble(here.with_y(0.0), Vec3::Y, 6, 0.24, EARTH);
                field.fx.dust(here.with_y(0.0), 0.9, 4);
                continue;
            }
            if let Some(raised) = &mut assault.raised {
                raised.left -= delta;
                let left = (raised.left / raised.whole).clamp(0.0, 1.0);
                who.transform.translation.y = -depth * left * left;
                field.fx.warn(here, BURROW_REVEAL + SLACK, 1.0 - left);
                if raised.left <= 0.0 {
                    assault.raised = None;
                    assault.rest = period;
                    who.transform.translation.y = 0.0;
                    commands.entity(entity).remove::<Burrowed>();
                    if far <= BURROW_REVEAL + SLACK && targeted {
                        harm.market
                            .try_apply_hero_stun(&mut harm.vitals, BURROW_STUN);
                        harm.hero(foe, own * period, hero, gate);
                    }
                }
                continue;
            }
            let (next, _, reached) = move_towards_radius(
                here.with_y(-depth),
                hero,
                speed * BURROW_SPEED,
                delta,
                BURROW_REVEAL * 0.8,
            );
            dig(&mut field.fx, next, delta);
            who.transform.translation = next;
            if reached {
                assault.raised = Some(Raised {
                    left: BURROW_WINDUP,
                    whole: BURROW_WINDUP,
                    aim: hero,
                    at_hero: true,
                });
                field.fx.rubble(next.with_y(0.0), Vec3::Y, 5, 0.22, EARTH);
                field.fx.dust(next.with_y(0.0), 1.0, 5);
                cues.write(EnemyAttackCue {
                    source: entity,
                    origin: next.with_y(0.0),
                    target: hero,
                    kind: EnemyAttackKind::Slam,
                    contact: BURROW_WINDUP,
                });
            }
            continue;
        }

        // the wall is as wide as the road: everybody strikes what is in front of them
        let target = if at_hero {
            hero
        } else {
            Vec3::new(gate.x, 0.0, here.z)
        };
        assault.facing = (target - here).xz().normalize_or(assault.facing);
        let hurts = |at_hero: bool| {
            let any = if own > 0.0 { own } else { breach };
            if at_hero {
                any
            } else if siege {
                any * 0.7
            } else if kind == Some(SIEGE_LOBBER) {
                any * 0.35
            } else if is_boss {
                own
            } else {
                breach
            }
        };
        let heavy = missile.is_none()
            && (is_boss || who.enemy.elite || kind == Some(COLOSSUS))
            && kind != Some(NULL_EYE);
        let mut left = delta;
        let mut lands = None;
        if let Some(raised) = &mut assault.raised {
            raised.left -= left;
            if raised.left > 0.0 {
                left = 0.0;
                if heavy && raised.at_hero {
                    let filled = 1.0 - raised.left / raised.whole;
                    let meant = raised.aim - here;
                    field
                        .fx
                        .warn_cone(here, meant, reach + SLACK, SWEEP, filled);
                }
            } else {
                left = -raised.left;
                lands = Some(*raised);
                assault.raised = None;
                assault.rest = period * (1.0 - CONTACT) / tempo;
            }
        }
        if let Some(blow) = lands {
            let damage = hurts(blow.at_hero) * period;
            let hand = here + Vec3::Y * tall * 0.6;
            if let Some(missile) = missile {
                throw(&mut commands, (missile, foe), here, tall, damage, blow);
            } else if blow.at_hero {
                let meant = (blow.aim - here).xz().normalize_or_zero();
                let now = (hero - here).xz();
                if now.length() <= reach + SLACK && meant.dot(now.normalize_or(meant)) > SWEEP.cos()
                {
                    harm.hero(foe, damage, hero, gate);
                }
                if kind == Some(NULL_EYE) {
                    let end = here + (meant * reach).extend(0.0).xzy() + Vec3::Y * 1.1;
                    field.fx.ray(hand, end, 0.16, GLARE, 0.3);
                }
            } else if here.x - gate.x <= reach + SLACK && harm.gate_stands() {
                if !is_boss && harm.market.try_intercept_ordinary_breach() {
                    field.fx.flash(here + Vec3::Y, Vec3::X, 1.4, Vec3::ONE, 0.0);
                    field.roster.fell(&mut commands, entity);
                    continue;
                }
                harm.gate(damage);
                let high = (tall * 0.55).min(2.4);
                let struck = Vec3::new(gate.x + 0.15, high, here.z);
                if kind == Some(NULL_EYE) {
                    field.fx.ray(hand, struck, 0.16, GLARE, 0.3);
                }
                chip_the_wall(&mut field.fx, struck, heavy);
            }
        }
        let (next, spare, reached) = if assault.raised.is_some() {
            (here, 0.0, false)
        } else {
            move_towards_radius(here, target, speed, left, reach * STAND)
        };
        assault.rest -= left;
        // nobody is pushed into the wall or over the parapets
        let mut next = next + Vec3::new(shove.x, 0.0, shove.y) * delta;
        next.x = next.x.max(gate.x + WALL);
        if camp.is_none() {
            next.z = next.z.clamp(0.3 - HALF_WIDTH, HALF_WIDTH - 0.3);
        }
        next.y = 0.0;
        who.transform.translation = next;
        if assault.raised.is_none()
            && (reached || next.xz().distance(target.xz()) <= reach)
            && assault.rest <= 0.0
            && hurts(at_hero) > 0.0
            && next.x < ENTRANCE
        {
            let contact = CONTACT * period / tempo;
            // what was left of this frame already belongs to the blow
            let waited = (-assault.rest).min(spare).min(left);
            let left = (contact - waited).max(1e-3);
            assault.raised = Some(Raised {
                left,
                whole: contact,
                aim: target,
                at_hero,
            });
            cues.write(EnemyAttackCue {
                source: entity,
                origin: next,
                target,
                kind: match missile {
                    Some(_) => EnemyAttackKind::Shot,
                    None if kind == Some(NULL_EYE) => EnemyAttackKind::Beam,
                    None if heavy => EnemyAttackKind::Slam,
                    None => EnemyAttackKind::Slash,
                },
                contact: left,
            });
        }
    }
}

const EARTH: Vec3 = Vec3::new(0.40, 0.30, 0.21);
const STONE: Vec3 = Vec3::new(0.50, 0.44, 0.37);
/// The light in the eye.
const GLARE: Vec3 = Vec3::new(1.0, 0.30, 0.06);

/// The ground rises where something digs its way.
fn dig(fx: &mut Fx, at: Vec3, delta: f32) {
    if fx.unit() < delta * 14.0 {
        let to = at.with_y(0.0) + fx.anywhere().with_y(0.0) * 0.3;
        fx.dust(to, 0.42, 1);
        fx.rubble(to, Vec3::Y * 0.5, 1, 0.12, EARTH);
    }
}

fn chip_the_wall(fx: &mut Fx, at: Vec3, heavy: bool) {
    let power = if heavy { 1.5 } else { 0.55 };
    fx.flash(
        at,
        Vec3::NEG_X,
        0.6 * power,
        Vec3::new(1.0, 0.72, 0.42),
        0.4,
    );
    fx.rubble(
        at,
        Vec3::X,
        if heavy { 6 } else { 2 },
        0.11 * power + 0.05,
        STONE,
    );
    fx.dust(at.with_y(at.y * 0.5), 0.5 * power, 1);
}

fn throw(
    commands: &mut Commands,
    (kind, who): (Kind, Foe),
    here: Vec3,
    tall: f32,
    damage: f32,
    blow: Raised,
) {
    let at_gate = !blow.at_hero;
    let way = (blow.aim - here).with_y(0.0);
    let (from, velocity, left) = if kind == Kind::Boulder {
        // it comes down where he stood
        let from = here + Vec3::Y * tall * 1.05;
        let time = (way.length() / 8.5).clamp(0.45, 1.1);
        let fall = if at_gate { 1.6 } else { 0.2 } - from.y;
        let rise = fall / time + 0.5 * GRAVITY * time;
        (from, way / time + Vec3::Y * rise, time)
    } else {
        let from = here + Vec3::Y * tall * 0.6;
        let along = way.normalize_or(Vec3::NEG_X);
        let far = way.length() + if at_gate { 0.0 } else { 2.5 };
        (from, along * SHOT_SPEED, far / SHOT_SPEED)
    };
    commands.spawn((
        HostileShot {
            velocity,
            damage,
            left,
            whole: left,
            aim: blow.aim,
            at_gate,
            who,
        },
        Missile::hostile(kind),
        Transform::from_translation(from),
    ));
}

/// Arrows and boulders on their way.
pub(super) fn fly(
    mut commands: Commands,
    mut fx: ResMut<Fx>,
    time: Res<Time>,
    mut harm: Harm,
    gates: Query<&Transform, (With<Core>, Without<HostileShot>)>,
    heroes: Query<&Transform, (With<Hero>, Without<HostileShot>)>,
    mut shots: Query<(Entity, &mut HostileShot, &mut Transform, &Missile)>,
) {
    if harm.session.finished {
        for (entity, ..) in &shots {
            commands.entity(entity).try_despawn();
        }
        return;
    }
    if harm.session.paused {
        return;
    }
    let (Ok(gate), Ok(hero)) = (gates.single(), heroes.single()) else {
        return;
    };
    let (gate, hero) = (gate.translation, hero.translation);
    let frame = time.delta_secs();
    for (entity, mut shot, mut transform, missile) in &mut shots {
        let step = frame.min(shot.left.max(0.0));
        let from = transform.translation;
        let boulder = missile.kind == Kind::Boulder;
        let mut velocity = shot.velocity;
        if boulder {
            velocity.y -= GRAVITY * step * 0.5;
            shot.velocity.y -= GRAVITY * step;
        }
        let to = from + velocity * step;
        transform.translation = to;
        shot.left -= frame;
        let mut spent = shot.left <= 0.0;
        if shot.at_gate {
            if spent {
                if harm.gate_stands() {
                    harm.gate(shot.damage);
                }
                fx.hit(to, Vec3::NEG_X, DamageElement::Physical, 0.9);
                fx.rubble(to, Vec3::X, if boulder { 9 } else { 2 }, 0.2, STONE);
                fx.dust(to, if boulder { 1.3 } else { 0.5 }, 3);
            }
        } else if boulder {
            if spent {
                fx.blast(shot.aim, BOULDER_HITS, DamageElement::Physical);
                if shot.aim.xz().distance(hero.xz()) <= BOULDER_HITS {
                    harm.hero(shot.who, shot.damage, hero, gate);
                }
            } else {
                fx.warn(shot.aim, BOULDER_HITS, 1.0 - shot.left / shot.whole);
            }
        } else if harm.vitals.can_be_targeted()
            // a dodge takes him through it
            && !harm.vitals.is_invulnerable()
            && passes(from.xz(), to.xz(), hero.xz()) <= SHOT_HITS
        {
            harm.hero(shot.who, shot.damage, hero, gate);
            fx.hit(
                hero.with_y(from.y),
                shot.velocity,
                DamageElement::Physical,
                0.6,
            );
            spent = true;
        }
        if spent {
            match missile.kind {
                Kind::Boulder => {}
                Kind::Arrow => fx.sound(Cue::ArrowLands, to),
                _ => fx.sound(Cue::OrbLands, to),
            }
            commands.entity(entity).try_despawn();
        }
    }
}

/// How close a way comes to a point.
fn passes(from: Vec2, to: Vec2, point: Vec2) -> f32 {
    let way = to - from;
    let t = ((point - from).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
    point.distance(from + way * t)
}

#[cfg(test)]
mod tests;
