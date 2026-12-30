//! What a mastered skill throws out by itself every few seconds.
use super::super::{bonds::DamageElement, skill_evolution::SkillEvolution};
use super::*;
#[derive(Resource, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct EvolutionClock([f32; SkillId::COUNT]);
impl Default for EvolutionClock {
    fn default() -> Self {
        Self([0.0; SkillId::COUNT])
    }
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<EvolutionClock>()
        .add_systems(Update, activate.after(cast_learned_skills));
}
fn activate(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    build: Res<PlayerBuild>,
    vitals: Res<HeroVitals>,
    evolution: Res<SkillEvolution>,
    mut clock: ResMut<EvolutionClock>,
    mut runtime: ResMut<SkillRuntime>,
    mut field: Field,
    hero: Query<&Transform, With<Hero>>,
    mut enemies: Query<(Entity, &Enemy, &mut Transform), Without<Hero>>,
    bones: Query<
        (Entity, &Transform, Option<&Figure>),
        (With<BoneSentry>, Without<Enemy>, Without<Hero>),
    >,
    waters: Query<&Transform, (With<TideElemental>, Without<Enemy>, Without<Hero>)>,
) {
    if session.paused || session.finished || !vitals.can_act() {
        return;
    }
    let Ok(hero) = hero.single() else {
        return;
    };
    if evolution.tiers[4] > 0 {
        // the others have become one great guard
        for (entity, at, figure) in bones.iter().skip(1) {
            leave(&mut commands, &mut field, entity, at.translation, figure);
        }
    }
    for index in 0..SkillId::COUNT {
        let tier = evolution.tiers[index];
        if tier == 0 || build.skills[index] == 0 || index == 6 || (26..=29).contains(&index) {
            continue;
        }
        clock.0[index] -= time.delta_secs();
        if clock.0[index] > 0.0 {
            continue;
        }
        let origin = if index == 4 {
            bones.iter().next().map(|(_, t, _)| t.translation)
        } else if index == 16 {
            waters.iter().next().map(|t| t.translation)
        } else {
            Some(hero.translation)
        };
        let Some(origin) = origin else {
            continue;
        };
        let mut candidates: Vec<_> = enemies
            .iter()
            .filter(|(_, e, t)| e.hp > 0.0 && t.translation.x <= ENTRANCE)
            .map(|(entity, enemy, t)| (entity, t.translation, enemy.speed))
            .collect();
        candidates.sort_by(|a, b| {
            a.1.distance_squared(origin)
                .total_cmp(&b.1.distance_squared(origin))
        });
        let Some(primary) = candidates.first().copied() else {
            continue;
        };
        if primary.1.distance_squared(origin) > 18.0 * 18.0 {
            continue;
        }
        clock.0[index] = (4.0 - f32::from(tier) * 0.5).max(2.0);
        let profile = DamageProfile::for_skill(index);
        let damage = scaled_skill_damage(index, build.skills[index], &build, &vitals, &runtime)
            .max(vitals.attack_damage() * 0.45 + vitals.spell_power() * 0.2)
            * 0.65;
        let direction = (primary.1 - origin).with_y(0.0).normalize_or(Vec3::X);
        let mut from = origin;
        let mut hits = 0;
        for (entity, position, speed) in candidates {
            let offset = (position - origin).with_y(0.0);
            let along = offset.dot(direction);
            let sideways = (offset - direction * along).length();
            let hit = match profile.element {
                DamageElement::Flame => {
                    along >= 0.0
                        && along <= 9.0 + f32::from(tier) * 2.0
                        && sideways <= 0.55 + f32::from(tier) * 0.2
                }
                DamageElement::Tide => {
                    along >= 0.0
                        && along <= 8.0 + f32::from(tier) * 2.0
                        && sideways <= 1.0 + along * 0.22
                }
                DamageElement::Frost => {
                    position.distance_squared(primary.1) <= (2.0 + f32::from(tier) * 0.6).powi(2)
                }
                DamageElement::Physical => {
                    offset.length()
                        <= if index == 4 {
                            3.0 + f32::from(tier) * 0.4
                        } else {
                            5.0 + f32::from(tier)
                        }
                }
                _ => hits < 2 + usize::from(tier),
            };
            if !hit {
                continue;
            }
            hits += 1;
            commands.spawn(SkillStrike::on(entity, damage, profile));
            // flames run along the whole line, cold and lightning from one to the next
            if profile.element != DamageElement::Flame {
                let wide = 0.2 + f32::from(tier) * 0.05;
                show::ascend(&mut field.fx, from, position, profile.element, wide);
            }
            match profile.element {
                DamageElement::Frost | DamageElement::Storm => {
                    let control = runtime.controls.entry(entity).or_insert(ControlState {
                        base_speed: speed,
                        slow_remaining: 0.0,
                        frozen_remaining: 0.0,
                        stunned_remaining: 0.0,
                    });
                    if profile.element == DamageElement::Frost {
                        control.frozen_remaining =
                            control.frozen_remaining.max(0.6 + f32::from(tier) * 0.2);
                    } else {
                        control.stunned_remaining = control.stunned_remaining.max(0.2);
                    }
                    from = position;
                }
                DamageElement::Tide => {
                    runtime.wet.insert(entity, 2.0);
                    if let Ok((_, _, mut transform)) = enemies.get_mut(entity) {
                        transform.translation += direction * (0.3 + f32::from(tier) * 0.15);
                    }
                }
                _ => {}
            }
        }
        if profile.element == DamageElement::Flame && hits > 0 {
            let end = origin + direction * (9.0 + f32::from(tier) * 2.0);
            let wide = 0.55 + f32::from(tier) * 0.2;
            show::ascend(&mut field.fx, origin, end, DamageElement::Flame, wide);
        }
    }
}
pub(super) fn reset_run(world: &mut World) {
    world.insert_resource(EvolutionClock::default());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{fx::Fx, roster::Roster};
    use bevy::ecs::system::RunSystemOnce;
    #[test]
    fn flame_ascension_pierces_the_line_but_does_not_damage_off_axis_targets_or_run_while_paused() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .init_resource::<PlayerBuild>()
            .init_resource::<HeroVitals>()
            .init_resource::<SkillEvolution>()
            .init_resource::<EvolutionClock>()
            .init_resource::<SkillRuntime>()
            .init_resource::<Roster>()
            .init_resource::<Fx>();
        app.world_mut().spawn((Hero, Transform::default()));
        let mut ids = Vec::new();
        for point in [
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(6.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 4.0),
        ] {
            ids.push(
                app.world_mut()
                    .spawn((
                        Enemy {
                            hp: 100.0,
                            max_hp: 100.0,
                            speed: 1.0,
                            damage: 1.0,
                            xp: 0,
                            wood: 0,
                            gold: 0,
                            kill_credit: 1,
                            elite: false,
                        },
                        Transform::from_translation(point),
                    ))
                    .id(),
            );
        }
        app.world_mut().resource_mut::<PlayerBuild>().skills[1] = 5;
        app.world_mut().resource_mut::<SkillEvolution>().tiers[1] = 1;
        app.world_mut().resource_mut::<GameSession>().paused = true;
        app.world_mut().run_system_once(activate).unwrap();
        assert_eq!(
            app.world_mut()
                .query::<&SkillStrike>()
                .iter(app.world())
                .count(),
            0
        );
        app.world_mut().resource_mut::<GameSession>().paused = false;
        app.world_mut().run_system_once(activate).unwrap();
        let targets: Vec<_> = app
            .world_mut()
            .query::<&SkillStrike>()
            .iter(app.world())
            .map(|strike| strike.target)
            .collect();
        assert_eq!(targets.len(), 2);
        assert!(targets.contains(&ids[0]) && targets.contains(&ids[1]));
        assert!(!targets.contains(&ids[2]));
    }
}
