use super::*;
use crate::game::{
    EncounterState, HeroKind, SkillId, bonds::BondRuntime, kit::bench, skills::SkillRuntime,
};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<GameLanguage>()
        .init_resource::<ControlScheme>()
        .init_resource::<Shape>();
    with_everything(app)
}

fn with_everything(mut app: App) -> App {
    app.init_resource::<GameSession>()
        .init_resource::<PlayerBuild>()
        .init_resource::<HeroVitals>()
        .init_resource::<HeroStatsSnapshot>()
        .init_resource::<HeroFusion>()
        .init_resource::<BasicRelics>()
        .init_resource::<MarketEffects>()
        .init_resource::<CraftingState>()
        .init_resource::<SkillRuntime>()
        .init_resource::<BondRuntime>()
        .init_resource::<EncounterState>()
        .insert_resource(SelectedHero {
            kind: HeroKind::StoneWarden,
            locked: true,
        })
        .add_plugins(plugin);
    app.update();
    app
}

fn press(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
}

fn screens(app: &mut App) -> usize {
    app.world_mut()
        .query_filtered::<(), With<Screen>>()
        .iter(app.world())
        .count()
}

fn texts(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut texts: Vec<_> = world
        .query::<&Text>()
        .iter(world)
        .map(|text| text.0.clone())
        .collect();
    texts.extend(
        world
            .query::<&TextSpan>()
            .iter(world)
            .map(|span| span.0.clone()),
    );
    texts
}

#[test]
fn the_battle_stands_still_while_it_is_open_and_the_same_key_closes_it() {
    let mut app = app();
    assert_eq!(screens(&mut app), 0);
    press(&mut app, KeyCode::KeyH);
    assert_eq!(screens(&mut app), 1);
    assert!(app.world().resource::<GameSession>().paused);
    press(&mut app, KeyCode::KeyI);
    assert_eq!(app.world().resource::<Commander>().page, Page::Armoury);
    assert!(app.world().resource::<GameSession>().paused);
    press(&mut app, KeyCode::KeyI);
    assert_eq!(screens(&mut app), 0);
    assert!(!app.world().resource::<GameSession>().paused);
}

#[test]
fn escape_closes_it_and_nothing_else_hears_the_key() {
    let mut app = app();
    press(&mut app, KeyCode::KeyC);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();
    assert_eq!(screens(&mut app), 0);
    assert!(
        !app.world()
            .resource::<ButtonInput<KeyCode>>()
            .just_pressed(KeyCode::Escape)
    );
}

#[test]
fn it_does_not_open_over_another_page_or_without_a_commander() {
    let mut app = app();
    app.world_mut().resource_mut::<GameSession>().paused = true;
    press(&mut app, KeyCode::KeyC);
    assert_eq!(screens(&mut app), 0);
    app.world_mut().resource_mut::<GameSession>().paused = false;
    app.world_mut().resource_mut::<SelectedHero>().locked = false;
    press(&mut app, KeyCode::KeyC);
    assert_eq!(screens(&mut app), 0);
}

#[test]
fn the_bonds_open_at_the_family_he_is_working_on() {
    let mut app = app();
    assert_eq!(bonds::in_work(app.world().resource()), BondId::Journey);
    let card = BondId::Ranger.definition().members[0];
    app.world_mut()
        .resource_mut::<PlayerBuild>()
        .owned_bond_cards[card.index()] = true;
    press(&mut app, KeyCode::KeyH);
    let texts = texts(&mut app);
    assert!(texts.contains(&"Ranger".to_owned()), "{texts:?}");
    assert!(texts.contains(&"Opens when Agility is complete".to_owned()));
}

#[test]
fn every_skill_he_has_is_on_the_page() {
    let mut app = app();
    let known: Vec<_> = (0..SkillId::COUNT as u8).step_by(3).map(SkillId).collect();
    for skill in &known {
        app.world_mut().resource_mut::<PlayerBuild>().skills[usize::from(skill.0)] = 2;
    }
    press(&mut app, KeyCode::KeyC);
    let world = app.world_mut();
    let told: Vec<_> = world.query::<&Hint>().iter(world).collect();
    for skill in known {
        let name = skill_name(GameLanguage::default(), skill);
        assert!(told.iter().any(|hint| hint.title == name), "{name}");
    }
}

#[test]
fn every_page_fits_into_every_window_in_both_languages() {
    let mut faults = Vec::new();
    for window in bench::WINDOWS {
        for language in GameLanguage::ALL {
            let mut app = with_everything(bench::app(window, language));
            let (build, vitals, effects) =
                crate::game::market::purchased_attribute_equipment_for_test();
            let mut build = build;
            build
                .skills
                .iter_mut()
                .step_by(2)
                .for_each(|rank| *rank = 5);
            app.insert_resource(build)
                .insert_resource(vitals)
                .insert_resource(effects);
            app.world_mut()
                .resource_mut::<HeroFusion>()
                .record_absorbed(HeroKind::EmberRanger);
            app.world_mut().resource_mut::<BasicRelics>().grant(1);
            for key in [KeyCode::KeyC, KeyCode::KeyH, KeyCode::KeyI] {
                press(&mut app, key);
                assert_eq!(screens(&mut app), 1);
                faults.extend(bench::check(&mut app, "Commander close"));
                for text in texts(&mut app) {
                    let chinese = text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
                    assert!(language.is_chinese() || !chinese, "{window}: {text}");
                }
            }
            press(&mut app, KeyCode::KeyH);
            for family in BondId::ALL {
                app.world_mut().resource_mut::<Commander>().family = Some(family);
                faults.extend(bench::check(&mut app, "Bond family name"));
            }
        }
    }
    bench::none(faults);
}
