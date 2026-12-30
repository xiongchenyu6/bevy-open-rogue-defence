use super::*;

fn full_bar(seed: u64, capped: bool) -> App {
    let mut app = tests::test_app();
    app.insert_resource(RunRng::from_seed(seed));
    {
        let mut build = app.world_mut().resource_mut::<PlayerBuild>();
        build.skills.fill(0);
        for index in 0..SKILL_SLOT_LIMIT {
            build.skills[index] = if capped {
                SkillId(index as u8).definition().max_rank
            } else {
                1
            };
        }
    }
    {
        let mut session = app.world_mut().resource_mut::<GameSession>();
        session.level = 8;
        session.elapsed = 100.0;
        session.gold = 80;
        session.skill_points = 0;
    }
    {
        let mut economy = app.world_mut().resource_mut::<SkillEconomy>();
        economy.first_free_granted = true;
        economy.level_grants = 1;
    }
    app
}

/// The skills of a hand that are not in the bar.
fn new_ones(choices: &[DraftChoice], build: &PlayerBuild) -> Vec<SkillId> {
    choices
        .iter()
        .filter_map(|choice| match choice {
            DraftChoice::Skill(skill) if build.skill_rank(*skill) == 0 => Some(*skill),
            _ => None,
        })
        .collect()
}

#[test]
fn full_slot_normal_g_can_offer_unlearned_unlocked_skill() {
    let mut replacements = 0;
    for seed in 0..128 {
        let mut app = full_bar(seed, false);
        tests::tap_g(&mut app);
        let draft = app.world().resource::<DraftState>();
        assert_eq!(draft.kind, Some(DraftKind::Skill));
        let new_ids = new_ones(&draft.choices, app.world().resource::<PlayerBuild>());
        assert_eq!(
            new_ids
                .iter()
                .map(|id| id.0)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            new_ids.len()
        );
        assert!(
            new_ids
                .iter()
                .all(|new| matches!(new.definition().rarity, Rarity::Sr | Rarity::Ssr))
        );
        replacements += new_ids.len();
    }
    println!("FULL_SLOT_NORMAL_G seeds=128 replacements={replacements}");
    assert!(
        replacements > 0,
        "full slots must retain an optional new-skill path before UR unlock"
    );
}

#[test]
fn full_slot_normal_g_with_capped_owned_skills_still_opens_distinct_swaps() {
    let mut app = full_bar(0xA11CE, true);
    tests::tap_g(&mut app);
    let draft = app.world().resource::<DraftState>();
    println!("FULL_SLOT_CAPPED choices={:?}", draft.choices);
    assert_eq!(draft.kind, Some(DraftKind::Skill));
    assert_eq!(draft.choices.len(), 3);
    let build = app.world().resource::<PlayerBuild>();
    assert_eq!(new_ones(&draft.choices, build).len(), 3);
}

/// A hand with a new skill in it for which there is no room, and its place.
fn swap_hand() -> (App, usize, SkillId) {
    for seed in 0..128 {
        let mut app = full_bar(seed, false);
        tests::tap_g(&mut app);
        let choices = &app.world().resource::<DraftState>().choices;
        let new = new_ones(choices, app.world().resource::<PlayerBuild>());
        if let Some(new) = new.first() {
            let place = choices.iter().position(|c| *c == DraftChoice::Skill(*new));
            return (app, place.unwrap(), *new);
        }
    }
    panic!("no normal-G replacement across128seeds");
}

/// The page that asks which skill goes, after the new one was taken.
fn asked() -> (App, SkillId) {
    let (mut app, i, new) = swap_hand();
    // the third skill has grown least, the first one most
    let mut build = app.world_mut().resource_mut::<PlayerBuild>();
    build.skills[..6].copy_from_slice(&[5, 3, 1, 2, 4, 4]);
    tests::press_choice(&mut app, i);
    (app, new)
}
fn stats(app: &App) -> (f32, f32, f32, u8, u8, f32) {
    let b = app.world().resource::<PlayerBuild>();
    (
        b.attack_damage,
        b.attacks_per_second,
        b.projectile_speed,
        b.multishot,
        b.pierce,
        app.world().resource::<GameSession>().core_max_hp,
    )
}
#[test]
fn a_full_bar_asks_which_skill_goes_and_the_weakest_come_first() {
    let (mut app, new) = asked();
    let draft = app.world().resource::<DraftState>();
    assert!(draft.root.is_some());
    assert_eq!(draft.kind, Some(DraftKind::Skill));
    let build = app.world().resource::<PlayerBuild>();
    let ranks: Vec<_> = draft
        .choices
        .iter()
        .map(|choice| match choice {
            DraftChoice::ReplaceSkill { old, new: wanted } if *wanted == new => {
                build.skill_rank(*old)
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(ranks, [1, 2, 3, 4, 4, 5]);
    // nothing has gone yet, and he can think better of it
    let hand = draft.before.clone();
    let back = app
        .world_mut()
        .query::<(Entity, &DraftActionButton)>()
        .iter(app.world())
        .find(|(_, action)| action.0 == DraftAction::Back)
        .unwrap()
        .0;
    tests::tap(&mut app, back);
    let draft = app.world().resource::<DraftState>();
    assert_eq!(draft.choices, hand);
    assert!(draft.before.is_empty() && draft.root.is_some());
    assert_eq!(active_skill_slots(app.world().resource::<PlayerBuild>()), 6);
}
#[test]
fn full_slot_paid_ui_swap_resets_the_rank_and_leaves_the_rest_alone() {
    let (mut app, new) = asked();
    let old = SkillId(2);
    assert_eq!(app.world().resource::<GameSession>().gold, 0);
    assert_eq!(app.world().resource::<GameSession>().skill_points, 0);
    assert_eq!(app.world().resource::<SkillEconomy>().paid_draws, 1);
    assert_eq!(
        app.world().resource::<SkillEconomy>().pending_payment,
        Some(SkillDrawPayment::Gold(80))
    );
    let before = stats(&app);
    app.world_mut().resource_mut::<SkillEvolution>().tiers[usize::from(old.0)] = 2;
    tests::press_choice(&mut app, 0);
    assert_eq!(app.world().resource::<PlayerBuild>().skill_rank(old), 0);
    assert_eq!(app.world().resource::<PlayerBuild>().skill_rank(new), 1);
    assert_eq!(active_skill_slots(app.world().resource::<PlayerBuild>()), 6);
    assert_eq!(stats(&app), before);
    let evolution = app.world().resource::<SkillEvolution>();
    assert_eq!(evolution.tiers[usize::from(old.0)], 0);
    assert!(evolution.paths[usize::from(old.0)].is_none());
    assert!(
        app.world()
            .resource::<SkillEconomy>()
            .pending_payment
            .is_none()
    );
    assert!(app.world().resource::<DraftState>().root.is_none());
}
#[test]
fn full_slot_swap_later_preserves_the_same_paid_hand() {
    let (mut app, _, _) = swap_hand();
    let choices = app.world().resource::<DraftState>().choices.clone();
    let entity = app
        .world_mut()
        .query::<(Entity, &DraftActionButton)>()
        .iter(app.world())
        .find(|(_, a)| a.0 == DraftAction::Later)
        .unwrap()
        .0;
    tests::tap(&mut app, entity);
    assert!(app.world().resource::<DraftState>().root.is_none());
    tests::tap_g(&mut app);
    assert_eq!(app.world().resource::<DraftState>().choices, choices);
    assert_eq!(app.world().resource::<GameSession>().gold, 0);
    assert_eq!(app.world().resource::<SkillEconomy>().paid_draws, 1);
}
#[test]
fn full_slot_swap_commit_rechecks_unlock_full_bar_and_new_ownership() {
    for invalid in 0..3 {
        let (mut app, new) = asked();
        match invalid {
            0 => app.world_mut().resource_mut::<GameSession>().level = 2,
            1 => app.world_mut().resource_mut::<PlayerBuild>().skills[2] = 0,
            _ => app.world_mut().resource_mut::<PlayerBuild>().skills[usize::from(new.0)] = 1,
        }
        let ranks = app.world().resource::<PlayerBuild>().skills;
        tests::press_choice(&mut app, 0);
        assert_eq!(app.world().resource::<PlayerBuild>().skills, ranks);
        assert!(app.world().resource::<DraftState>().root.is_some());
        assert_eq!(
            app.world().resource::<SkillEconomy>().pending_payment,
            Some(SkillDrawPayment::Gold(80))
        );
    }
}
#[test]
fn full_slot_sampler_seed_replay_stage_gates_and_last_upgrades_are_optional() {
    for (level, elapsed) in [
        (2, 100.0),
        (3, 100.0),
        (7, 719.9),
        (8, 719.9),
        (8, 720.0),
        (30, 1500.0),
    ] {
        for remaining in [0, 1, 2] {
            let app = full_bar(0, true);
            let mut build = app.world().resource::<PlayerBuild>().clone();
            for rank in &mut build.skills[..remaining] {
                *rank = 1;
            }
            let mut missing = 0;
            let mut swaps = 0;
            let mut ur = 0;
            for seed in 0..256 {
                let mut rng = RunRng::from_seed(seed);
                let mut again = RunRng::from_seed(seed);
                let a = pick_skill_choices(
                    &mut rng,
                    level,
                    elapsed,
                    &build,
                    &SelectedHero::default(),
                    &mut DraftAntiDrought::default(),
                    6,
                );
                let b = pick_skill_choices(
                    &mut again,
                    level,
                    elapsed,
                    &build,
                    &SelectedHero::default(),
                    &mut DraftAntiDrought::default(),
                    6,
                );
                assert_eq!(a, b);
                assert_eq!(rng.0, again.0);
                if (0..remaining).any(|i| !a.contains(&DraftChoice::Skill(SkillId(i as u8)))) {
                    missing += 1;
                }
                let mut ids = std::collections::HashSet::new();
                let mut hand_ur = 0;
                for new in new_ones(&a, &build) {
                    assert!(ids.insert(new.0));
                    assert!(replacement_skill_available(new, level, elapsed, &build));
                    swaps += 1;
                    if new.definition().rarity == Rarity::Ur {
                        hand_ur += 1;
                        ur += 1;
                    }
                }
                assert!(hand_ur <= 1);
                println!(
                    "FULL_SLOT_SAMPLE level={level} elapsed={elapsed} remaining={remaining} seed={seed} choices={a:?} rng={}",
                    rng.0
                );
            }
            if level >= 3 {
                assert!(swaps > 0);
                if remaining > 0 {
                    assert!(missing > 0, "last upgrades remain guaranteed");
                }
            }
            if elapsed < EPIC_SKILL_UNLOCK_AT {
                assert_eq!(ur, 0);
            }
            println!(
                "FULL_SLOT_DISTRIBUTION level={level} elapsed={elapsed} remaining={remaining} seeds=256 swaps={swaps} missing_owned={missing} ur={ur}"
            );
        }
    }
}

#[test]
fn full_slot_native_seed_catalog_uses_actual_sampler() {
    let mut build = PlayerBuild::default();
    build.skills.fill(0);
    build.skills[..6].fill(4);
    for rarity in [Rarity::Sr, Rarity::Ssr] {
        let mut found = false;
        for seed in 0..256 {
            let choices = pick_skill_choices(
                &mut RunRng::from_seed(seed),
                8,
                100.,
                &build,
                &SelectedHero::default(),
                &mut DraftAntiDrought::default(),
                6,
            );
            if new_ones(&choices, &build)
                .iter()
                .any(|new| new.definition().rarity == rarity)
            {
                println!("FULL_SLOT_NATIVE_SEED rarity={rarity:?} seed={seed}");
                found = true;
                break;
            }
        }
        assert!(found);
    }
}

#[test]
fn full_slot_ordinary_sky_seed_catalog_uses_actual_sampler() {
    let mut build = PlayerBuild::default();
    build.skills.fill(0);
    build.skills[..5].fill(4);
    build.skills[24] = 4;
    let mut found = false;
    for seed in 0..4096 {
        let choices = pick_skill_choices(
            &mut RunRng::from_seed(seed),
            8,
            100.,
            &build,
            &SelectedHero::default(),
            &mut DraftAntiDrought::default(),
            6,
        );
        if choices.contains(&DraftChoice::Skill(SkillId(24)))
            && new_ones(&choices, &build).is_empty()
        {
            println!("FULL_SLOT_ORDINARY_SEED seed={seed} choices={choices:?}");
            found = true;
            break;
        }
    }
    assert!(found);
}
