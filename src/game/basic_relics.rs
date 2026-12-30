//! Unique adventure prizes trigger real spells from completed basic attacks.
use super::bonds::{DamageClass, DamageElement, DamageProfile};
use super::combat::CombatSet;
use super::skills::{Seen, SkillRuntime, SkillStrike, infection::Infection};
use super::{BossEnemy, Enemy, GameLanguage, GameSession, fx::Fx};
use bevy::prelude::*;

pub struct BasicRelicsPlugin;
impl Plugin for BasicRelicsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BasicRelics>()
            .add_systems(Update, resolve.before(CombatSet));
    }
}
#[derive(Resource, Default, Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BasicRelics {
    owned: [bool; 3],
    counts: [u8; 3],
    pub casts_emitted: [u64; 3],
}
impl BasicRelics {
    pub fn grant(&mut self, index: u8) -> bool {
        let Some(owned) = self.owned.get_mut(usize::from(index)) else {
            return false;
        };
        if *owned {
            return false;
        }
        *owned = true;
        true
    }
    pub fn owns(&self, index: u8) -> bool {
        self.owned.get(usize::from(index)).copied().unwrap_or(false)
    }
    fn attack(&mut self) -> Vec<usize> {
        let mut casts = Vec::new();
        for (index, threshold) in [5, 4, 6].into_iter().enumerate() {
            if !self.owned[index] {
                continue;
            }
            self.counts[index] += 1;
            if self.counts[index] == threshold {
                self.counts[index] = 0;
                self.casts_emitted[index] = self.casts_emitted[index].saturating_add(1);
                casts.push(index);
            }
        }
        casts
    }
}
pub fn relic_name(index: u8, language: GameLanguage) -> &'static str {
    match index {
        0 => language.pick("Cataclysm volley", "星陨箭簇"),
        1 => language.pick("Glacial shatter", "极寒碎星"),
        _ => language.pick("Plague cascade", "瘟疫连锁"),
    }
}
pub fn relic_description(index: u8, language: GameLanguage) -> &'static str {
    match index {
        0 => language.pick(
            "Every 5th attack calls 3 meteors. Each deals 150% attack and 60% spell power within 3.5 m and sets everybody on fire.",
            "每 5 次攻击召来 3 颗陨星，各在 3.5 米内造成 150% 攻击力加 60% 法术强度的伤害，并点燃敌人。",
        ),
        1 => language.pick(
            "Every 4th attack bursts into ice: 180% attack and 120% spell power within 5 m, and everybody freezes for 2 s.",
            "每 4 次攻击引发冰爆，在 5 米内造成 180% 攻击力加 120% 法术强度的伤害，并冻结敌人 2 秒。",
        ),
        _ => language.pick(
            "Every 6th attack infects everybody within 4 m for 6 s: 30% attack and 20% spell power each second. After 2 s it spreads.",
            "每 6 次攻击感染 4 米内的敌人 6 秒，每秒造成 30% 攻击力加 20% 法术强度的伤害；2 秒后向周围传播。",
        ),
    }
}
/// The same in a few words, for the moment it is won.
pub(crate) fn relic_word(index: u8, language: GameLanguage) -> &'static str {
    match index {
        0 => language.pick("Every 5th attack calls meteors", "每 5 次攻击召来陨星"),
        1 => language.pick("Every 4th attack bursts into ice", "每 4 次攻击引发冰爆"),
        _ => language.pick("Every 6th attack spreads the plague", "每 6 次攻击散布瘟疫"),
    }
}
pub(crate) fn relic_picture(index: u8) -> &'static str {
    ["relic_cinder", "relic_tide", "relic_plague"][usize::from(index.min(2))]
}
/// What a relic does to everybody it reaches, besides the damage of its strike.
#[derive(Component)]
struct RelicCast {
    index: u8,
    target: Vec3,
    remaining: f32,
    damage: f32,
}

/// How far each of the three reaches.
const REACH: [f32; 3] = [3.5, 5.0, 4.0];
const PLAGUE: Vec3 = Vec3::new(0.34, 0.95, 0.12);
pub(crate) fn on_attack(commands: &mut Commands, target: Vec3, attack: f32, spell: f32) {
    commands.queue(move |world: &mut World| {
        let Some(mut relics) = world.get_resource_mut::<BasicRelics>() else {
            return;
        };
        for index in relics.attack() {
            let reach = REACH[index];
            let mut cast = |target: Vec3, remaining: f32, damage: f32| {
                world.spawn(RelicCast {
                    index: index as u8,
                    target,
                    remaining,
                    damage,
                });
                let (element, seen) = match index {
                    0 => (DamageElement::Flame, Seen::Meteor),
                    1 => (DamageElement::Frost, Seen::Ice),
                    // the plague comes without a blow
                    _ => return,
                };
                let profile = DamageProfile::new(element, DamageClass::Spell);
                world.spawn(
                    SkillStrike::at(target, reach, damage, profile)
                        .after(remaining)
                        .seen(seen),
                );
            };
            match index {
                0 => {
                    for n in 0..3 {
                        let aside = Vec3::new((n as f32 - 1.0) * 2.0, 0.0, (n % 2) as f32 * 1.2);
                        cast(
                            target + aside,
                            0.45 + n as f32 * 0.2,
                            attack * 1.5 + spell * 0.6,
                        );
                    }
                }
                1 => cast(target, 0.4, attack * 1.8 + spell * 1.2),
                _ => cast(target, 0.4, attack * 0.3 + spell * 0.2),
            }
        }
    });
}
fn resolve(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    mut fx: ResMut<Fx>,
    mut runtime: ResMut<SkillRuntime>,
    enemies: Query<(Entity, &Enemy, &Transform, Option<&BossEnemy>)>,
    infected: Query<Entity, With<Infection>>,
    mut casts: Query<(Entity, &mut RelicCast)>,
) {
    if session.finished {
        for (entity, _) in &casts {
            commands.entity(entity).despawn();
        }
        return;
    }
    if session.paused {
        return;
    }
    let mut occupied: std::collections::HashSet<Entity> = infected.iter().collect();
    for (entity, mut cast) in &mut casts {
        cast.remaining -= time.delta_secs();
        if cast.remaining > 0.0 {
            continue;
        }
        let reach = REACH[usize::from(cast.index)];
        for (target, enemy, transform, boss) in &enemies {
            if enemy.hp <= 0.0 || transform.translation.xz().distance(cast.target.xz()) > reach {
                continue;
            }
            match cast.index {
                0 => runtime.ignite_relic(target, cast.damage * 0.4),
                1 => runtime.freeze_relic(target, enemy.speed, enemy.elite, boss.is_some(), 2.0),
                _ => {
                    if occupied.len() < 32 && occupied.insert(target) {
                        commands
                            .entity(target)
                            .insert(Infection::new(5, 0, cast.damage));
                    }
                }
            }
        }
        if cast.index == 2 {
            fx.sign(cast.target, reach, PLAGUE, 0.8);
            fx.smoke(cast.target, 1.6, 12, PLAGUE * 0.4, 0.6);
        }
        commands.entity(entity).despawn();
    }
}
pub(crate) fn reset_run(world: &mut World) {
    world.insert_resource(BasicRelics::default());
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unique_rewards_only_trigger_their_owned_attack_cycles() {
        let mut relics = BasicRelics::default();
        for _ in 0..20 {
            assert!(relics.attack().is_empty());
        }
        assert!(relics.grant(0));
        assert!(!relics.grant(0));
        assert!(!relics.grant(3));
        assert!(relics.grant(1));
        assert!(relics.grant(2));
        for _ in 0..20 {
            relics.attack();
        }
        assert_eq!(relics.casts_emitted, [4, 5, 3]);
    }
    #[test]
    fn real_attack_commands_schedule_three_delayed_meteors_and_reset_clears_ownership() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.init_resource::<BasicRelics>();
        world.resource_mut::<BasicRelics>().grant(0);
        for _ in 0..5 {
            world
                .run_system_once(|mut commands: Commands| {
                    on_attack(&mut commands, Vec3::X, 100.0, 50.0)
                })
                .unwrap();
        }
        let casts: Vec<_> = world.query::<&RelicCast>().iter(&world).collect();
        assert_eq!(casts.len(), 3);
        assert!(casts.iter().all(|cast| (cast.damage - 180.0).abs() < 0.001));
        assert_eq!(world.query::<&SkillStrike>().iter(&world).count(), 3);
        reset_run(&mut world);
        assert!(!world.resource::<BasicRelics>().owns(0));
    }
}
