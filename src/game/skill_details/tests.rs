use super::*;
use crate::game::{
    GameSession, RunRng, encounters::EncounterId, market::MarketItem,
    skill_evolution::SkillEvolution,
};
use bevy::ecs::system::RunSystemOnce;

fn table() -> World {
    let mut world = World::new();
    world.init_resource::<GameLanguage>();
    world.init_resource::<PlayerBuild>();
    world.init_resource::<HeroVitals>();
    world.init_resource::<SkillRuntime>();
    world.init_resource::<BondRuntime>();
    world.init_resource::<MarketEffects>();
    world.init_resource::<EncounterState>();
    world.insert_resource(GameLanguage::English);
    world
}

fn learn(world: &mut World, skill: u8, rank: u8) {
    world.resource_mut::<PlayerBuild>().skills[usize::from(skill)] = rank;
}

/// He buys something at the market.
fn buy(world: &mut World, item: MarketItem) {
    world.resource_scope(|world, mut market: Mut<MarketEffects>| {
        world.resource_scope(|world, mut build: Mut<PlayerBuild>| {
            let mut vitals = world.resource_mut::<HeroVitals>();
            item.apply(
                &mut GameSession::default(),
                &mut build,
                &mut vitals,
                &mut market,
            );
        });
    });
}

fn facts(world: &mut World, skill: u8, rank: u8) -> Vec<Fact> {
    world
        .run_system_once(move |book: Book| book.facts(SkillId(skill), rank, &book.build))
        .unwrap()
}

fn damage(world: &mut World, skill: u8, rank: u8) -> Option<f32> {
    world
        .run_system_once(move |book: Book| book.damage(SkillId(skill), rank, &book.build))
        .unwrap()
}

fn base_damage(world: &mut World, skill: u8, rank: u8) -> Option<f32> {
    world
        .run_system_once(
            move |build: Res<PlayerBuild>, vitals: Res<HeroVitals>, runtime: Res<SkillRuntime>| {
                skills::skill_preview_damage(skill.into(), rank, &build, &vitals, &runtime)
            },
        )
        .unwrap()
}

fn find<'a>(facts: &'a [Fact], name: &str) -> &'a Fact {
    facts
        .iter()
        .find(|fact| fact.name == name)
        .unwrap_or_else(|| panic!("no {name} in {facts:?}"))
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_lesson_shows_what_the_fight_will_use() {
    let mut world = table();
    learn(&mut world, 13, 2);
    let facts = facts(&mut world, 13, 2);
    let (now, then) = (
        base_damage(&mut world, 13, 2).unwrap(),
        base_damage(&mut world, 13, 3).unwrap(),
    );
    let shown = find(&facts, "Damage");
    assert_eq!(shown.now.as_deref(), Some(format!("{now:.0}").as_str()));
    assert_eq!(shown.then, format!("{then:.0}"));
    assert!(shown.changes());
    let radius = find(&facts, "Radius");
    assert_eq!(
        (radius.now.as_deref(), radius.then.as_str()),
        (Some("4 m"), "4.8 m")
    );
    let every = find(&facts, "Every");
    assert_eq!(
        every.now.as_deref(),
        Some(format!("{} s", round(skills::rank_cooldown(13, 2), 10.0)).as_str())
    );
}

#[test]
fn an_unknown_skill_has_no_numbers_yet() {
    let mut world = table();
    for index in 0..SkillId::COUNT as u8 {
        assert!(facts(&mut world, index, 0).iter().all(|f| f.now.is_none()));
    }
}

#[test]
fn a_mastered_skill_never_promises_more_or_less() {
    let mut world = table();
    for index in 0..SkillId::COUNT as u8 {
        let skill = SkillId(index);
        assert_eq!(next_rank(skill, 0), 1);
        assert_eq!(next_rank(skill, 4), 5);
        // the crown lifts a mastered skill to the sixth rank
        for rank in [5, 6] {
            assert_eq!(next_rank(skill, rank), rank);
            learn(&mut world, index, rank);
            for fact in facts(&mut world, index, rank) {
                assert!(!fact.changes(), "{index}: {fact:?}");
            }
        }
        learn(&mut world, index, 0);
    }
}

#[test]
fn the_crown_lifts_the_skill_it_belongs_to() {
    for index in 0..SkillId::COUNT as u8 {
        let mut world = table();
        world.resource_mut::<PlayerBuild>().skills.fill(0);
        learn(&mut world, index, 5);
        buy(&mut world, MarketItem::AscendantCrown);
        let build = world.resource::<PlayerBuild>();
        assert_eq!(build.skill_rank(SkillId(index)), 6);
        let evolution = SkillEvolution {
            unlocked_stage: 1,
            ..default()
        };
        let skill = SkillId(index);
        assert!(evolution.branch_ready(skill, build) || evolution.eligible(skill, build));
    }
    let mut world = table();
    world.resource_mut::<PlayerBuild>().skills.fill(0);
    learn(&mut world, 26, 5);
    buy(&mut world, MarketItem::AscendantCrown);
    let base = base_damage(&mut world, 26, 6).unwrap();
    assert!(close(damage(&mut world, 26, 6).unwrap(), base * 1.3));
}

#[test]
fn the_next_rank_may_win_the_crown_without_touching_the_real_ranks() {
    let mut world = table();
    world.resource_mut::<PlayerBuild>().skills.fill(0);
    learn(&mut world, 27, 4);
    buy(&mut world, MarketItem::AscendantCrown);
    learn(&mut world, 26, 4);
    let ranks = world.resource::<PlayerBuild>().skills;
    let base = |world: &mut World, rank| base_damage(world, 26, rank).unwrap();
    let four = base(&mut world, 4);
    let five = base(&mut world, 5);
    assert!(close(damage(&mut world, 26, 4).unwrap(), four));
    assert!(close(damage(&mut world, 26, 5).unwrap(), five * 1.3));
    assert_eq!(world.resource::<PlayerBuild>().skills, ranks);
}

#[test]
fn passing_strength_counts_but_luck_does_not() {
    let mut world = table();
    learn(&mut world, 26, 5);
    let base = base_damage(&mut world, 26, 5).unwrap();
    let mut rng = RunRng::from_seed(0xC0126);
    world.resource_scope(|world, mut encounters: Mut<EncounterState>| {
        assert!(encounters.bank_for_boss(0));
        world.resource_scope(|world, mut build: Mut<PlayerBuild>| {
            assert!(encounters.open_hand(&mut rng, &build).is_some());
            let mut vitals = world.resource_mut::<HeroVitals>();
            assert!(encounters.accept(
                EncounterId::BloodOath,
                &mut GameSession::default(),
                &mut build,
                &mut vitals,
                &mut rng
            ));
        });
    });
    buy(&mut world, MarketItem::ChaosDie);
    assert!(close(damage(&mut world, 26, 5).unwrap(), base * 1.12));
    buy(&mut world, MarketItem::BloodContract);
    let mut vitals = world.resource_mut::<HeroVitals>();
    vitals.health = vitals.max_health * 0.4;
    assert!(close(damage(&mut world, 26, 5).unwrap(), base * 1.12 * 1.4));
    // the phoenix bursts after he has risen, and then he is no longer near death
    let phoenix = base_damage(&mut world, 25, 1).unwrap();
    assert!(close(damage(&mut world, 25, 1).unwrap(), phoenix * 1.12));
}

#[test]
fn what_deals_no_damage_of_its_own_names_none() {
    let mut world = table();
    for index in [20, 21, 28, 29] {
        assert_eq!(damage(&mut world, index, 5), None);
        assert!(
            facts(&mut world, index, 4)
                .iter()
                .all(|fact| !fact.name.contains("Damage") || fact.name == "Damage taken")
        );
    }
    let echo = facts(&mut world, 20, 1);
    let strength = find(&echo, "Strength");
    assert_eq!(
        strength.then,
        format!("{:.0}%", skills::prism_echo_share(2) * 100.0)
    );
    assert_eq!(find(&echo, "Every").then, "5 spells");
}

#[test]
fn the_wheel_burns_only_on_its_way_back() {
    let mut world = table();
    world.resource_mut::<PlayerBuild>().skills.fill(0);
    world.resource_mut::<PlayerBuild>().attack_damage = 100.0;
    learn(&mut world, 23, 4);
    buy(&mut world, MarketItem::AscendantCrown);
    let base = base_damage(&mut world, 23, 5).unwrap();
    let facts = facts(&mut world, 23, 5);
    assert_eq!(find(&facts, "Damage").then, format!("{base:.0}"));
    assert_eq!(
        find(&facts, "On its way back").then,
        format!("{:.0}", base * 1.3)
    );
}

#[test]
fn every_skill_is_told_in_both_languages_in_a_few_lines() {
    let mut world = table();
    for language in [GameLanguage::English, GameLanguage::SimplifiedChinese] {
        world.insert_resource(language);
        for index in 0..SkillId::COUNT as u8 {
            let skill = SkillId(index);
            let words = sentence(language, skill);
            let most = if language.is_chinese() { 50 } else { 130 };
            assert!(words.chars().count() <= most, "{words}");
            assert_eq!(language.is_chinese(), !words.is_ascii(), "{words}");
            for rank in 0..=5 {
                let facts = facts(&mut world, index, rank);
                assert!((1..=4).contains(&facts.len()), "{index}: {facts:?}");
                for fact in facts {
                    let value = format!("{:?} {}", fact.now, fact.then);
                    assert!(!value.contains("NaN") && !value.contains("inf"), "{value}");
                }
            }
            let all = world
                .run_system_once(move |book: Book| book.telling(skill, 5))
                .unwrap();
            assert!(all.contains(words));
        }
    }
}

#[test]
fn numbers_are_rounded_for_the_eye() {
    assert_eq!(round(4.0, 10.0), "4");
    assert_eq!(round(4.25, 10.0), "4.2");
    assert_eq!(round(12.4, 10.0), "12");
    assert_eq!(round(99.96, 100.0), "100");
}
