use super::*;

/// How big somebody is who was called at this rank; 1 at rank one, which is the size of his look.
/// Nobody towers over the commander because of it: the rank is seen in the light he gives off.
pub(crate) fn summon_size(skill: usize, rank: u8) -> f32 {
    let growth = match skill {
        5 | 29 => 0.05,
        4 | 16 | 17 | 21 | 26 | 27 => 0.03,
        _ => return 1.0,
    };
    1.0 + f32::from(rank.clamp(1, 5) - 1) * growth
}

// Fixed defense formation keeps the growing skeletons clear of the starting hero.
pub(super) fn bone_anchor(slot: usize) -> Vec3 {
    [
        Vec3::new(super::super::resources::GATE_POSITION.x + 1.8, 0.0, 2.2),
        Vec3::new(super::super::resources::GATE_POSITION.x + 1.8, 0.0, -2.2),
        Vec3::new(super::super::resources::GATE_POSITION.x + 2.8, 0.0, 0.0),
    ][slot.min(2)]
}

pub(super) fn update_summon_growth(
    time: Res<Time>,
    session: Res<GameSession>,
    build: Res<PlayerBuild>,
    vitals: Res<HeroVitals>,
    runtime: Res<SkillRuntime>,
    mut summons: Query<
        (
            &mut Figure,
            Option<&mut BoneSentry>,
            Option<&SpiritHound>,
            Option<&TideElemental>,
            Option<&BoltTurret>,
            Option<&OathBanner>,
            Option<&FrostWyrm>,
            Option<&AncestorColossus>,
        ),
        With<SkillSummon>,
    >,
    evolution: Option<Res<super::super::skill_evolution::SkillEvolution>>,
) {
    if session.paused || session.finished {
        return;
    }
    let blend = 1.0 - (-8.0 * time.delta_secs()).exp();
    for (mut figure, bone, hound, tide, turret, banner, wyrm, colossus) in &mut summons {
        let skill = if let Some(mut bone) = bone {
            let rank = build.skills[4];
            if rank > 0 {
                // Permanent guards must match the damage shown for current training
                // and inherited hero attributes, not remain at their birth snapshot.
                bone.damage = scaled_skill_damage(4, rank, &build, &vitals, &runtime);
            }
            4
        } else if let Some(hound) = hound {
            hound.source_skill
        } else if tide.is_some() {
            16
        } else if turret.is_some() {
            17
        } else if banner.is_some() {
            21
        } else if wyrm.is_some() {
            26
        } else if colossus.is_some() {
            27
        } else {
            continue;
        };
        let tier = evolution.as_ref().map_or(0, |e| e.tiers[skill]);
        let rank = build.skills[skill];
        let evolved = 1.0 + f32::from(tier.min(3)) * 0.02;
        let tall = figure.look.tall * summon_size(skill, rank) * evolved;
        figure.tall += (tall - figure.tall) * blend;
        let glow = f32::from(rank.saturating_sub(1)) * 0.05 + f32::from(tier.min(3)) * 0.12;
        figure.glow += (glow - figure.glow) * blend;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn advance(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
    }

    fn figure(name: &str, size: f32) -> Figure {
        let mut figure = Figure::new(cast::look(name));
        figure.tall *= size;
        figure
    }

    #[test]
    fn existing_guard_damage_tracks_training_and_attributes_without_respawning_or_compounding() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .init_resource::<PlayerBuild>()
            .init_resource::<SkillRuntime>()
            .insert_resource(HeroVitals {
                strength: 0.0,
                agility: 0.0,
                intelligence: 0.0,
                ..HeroVitals::default()
            })
            .add_systems(Update, update_summon_growth);
        app.world_mut().resource_mut::<PlayerBuild>().skills[4] = 1;
        let guard = app
            .world_mut()
            .spawn((
                SkillSummon,
                BoneSentry {
                    attack_remaining: 0.73,
                    damage: 24.0,
                },
                figure("bone_sentry", 1.0),
            ))
            .id();
        // (18 + 25% of the summon power), and half of it again for every further rank.
        // With zero attributes: spell power 20, attack 20, summon power 24.
        advance(&mut app);
        assert_eq!(app.world().get::<BoneSentry>(guard).unwrap().damage, 24.0);
        app.world_mut().resource_mut::<PlayerBuild>().skills[4] = 2;
        advance(&mut app);
        assert_eq!(app.world().get::<BoneSentry>(guard).unwrap().damage, 36.0);
        app.world_mut().resource_mut::<HeroVitals>().intelligence = 10.0;
        // Summon power is now 0.7 * 40 + 0.5 * 30 = 43.
        for _ in 0..10 {
            advance(&mut app);
        }
        let bone = app.world().get::<BoneSentry>(guard).unwrap();
        assert_eq!(bone.damage, 43.125);
        assert_eq!(bone.attack_remaining, 0.73);
        assert_eq!(
            app.world_mut()
                .query::<&BoneSentry>()
                .iter(app.world())
                .count(),
            1
        );
        app.world_mut().resource_mut::<GameSession>().paused = true;
        app.world_mut().resource_mut::<PlayerBuild>().skills[4] = 3;
        advance(&mut app);
        assert_eq!(app.world().get::<BoneSentry>(guard).unwrap().damage, 43.125);
    }

    #[test]
    fn live_skeleton_upgrade_grows_smoothly_without_compounding_or_moving() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .init_resource::<PlayerBuild>()
            .init_resource::<HeroVitals>()
            .init_resource::<SkillRuntime>()
            .add_systems(Update, update_summon_growth);
        let location = Vec3::new(-8.6, 0.0, 1.65);
        let entity = app
            .world_mut()
            .spawn((
                SkillSummon,
                BoneSentry {
                    attack_remaining: 0.0,
                    damage: 1.0,
                },
                Transform::from_translation(location),
                figure("bone_sentry", 1.0),
            ))
            .id();
        let size = |app: &App| {
            let figure = app.world().get::<Figure>(entity).unwrap();
            figure.tall / figure.look.tall
        };
        app.world_mut().resource_mut::<PlayerBuild>().skills[4] = 5;
        advance(&mut app);
        assert!(size(&app) > 1.0 && size(&app) < 1.12);
        for _ in 0..30 {
            advance(&mut app);
        }
        assert!((size(&app) - 1.12).abs() < 0.0001);
        assert_eq!(
            app.world().get::<Transform>(entity).unwrap().translation,
            location
        );
        app.world_mut().resource_mut::<GameSession>().paused = true;
        app.world_mut().resource_mut::<PlayerBuild>().skills[4] = 1;
        advance(&mut app);
        assert!((size(&app) - 1.12).abs() < 0.0001);
    }

    #[test]
    fn each_summon_grows_at_every_rank_and_fate_uses_its_own_skill() {
        for skill in [4, 5, 16, 17, 21, 26, 27, 29] {
            for rank in 2..=5 {
                assert!(summon_size(skill, rank) > summon_size(skill, rank - 1));
            }
            assert_eq!(summon_size(skill, 0), 1.0);
            assert_eq!(summon_size(skill, 255), summon_size(skill, 5));
        }
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .init_resource::<PlayerBuild>()
            .init_resource::<HeroVitals>()
            .init_resource::<SkillRuntime>()
            .add_systems(Update, update_summon_growth);
        app.world_mut().resource_mut::<PlayerBuild>().skills[5] = 1;
        app.world_mut().resource_mut::<PlayerBuild>().skills[29] = 5;
        let entity = app
            .world_mut()
            .spawn((
                SkillSummon,
                SpiritHound {
                    source_skill: 29,
                    remaining: 8.0,
                    attack_remaining: 0.0,
                    damage: 1.0,
                },
                figure("spirit_hound", summon_size(29, 5)),
            ))
            .id();
        let grown = app.world().get::<Figure>(entity).unwrap().tall;
        for _ in 0..10 {
            advance(&mut app);
        }
        assert_eq!(app.world().get::<Figure>(entity).unwrap().tall, grown);
    }
}
