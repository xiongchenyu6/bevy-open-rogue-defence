//! The whole game without a window, for tests that need everything at once.
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::MouseButtonInput,
    },
    prelude::*,
    time::TimeUpdateStrategy,
    ui::UiGlobalTransform,
    window::{ExitCondition, WindowPlugin, WindowResolution},
};
use std::time::{Duration, Instant};

/// Everything is loaded and the first commanders offer themselves. A step is a sixtieth of a second.
pub fn whole_game(window: Vec2) -> App {
    whole_game_with(window, |_| ())
}

/// The same, with something more in it from the beginning.
pub fn whole_game_with(window: Vec2, more: impl FnOnce(&mut App)) -> App {
    let size = window.as_uvec2();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    resolution: WindowResolution::new(size.x, size.y),
                    ..default()
                }),
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<bevy::log::LogPlugin>()
            .disable::<bevy::app::TerminalCtrlCHandlerPlugin>()
            .disable::<bevy::render::RenderPlugin>()
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::audio::AudioPlugin>()
            .disable::<bevy::core_pipeline::CorePipelinePlugin>()
            .disable::<bevy::post_process::PostProcessPlugin>()
            .disable::<bevy::anti_alias::AntiAliasPlugin>()
            .disable::<bevy::sprite_render::SpriteRenderPlugin>()
            .disable::<bevy::ui_render::UiRenderPlugin>()
            .disable::<bevy::pbr::PbrPlugin>()
            .disable::<bevy::gizmos_render::GizmoRenderPlugin>()
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>(),
    )
    .init_asset::<StandardMaterial>()
    // the renderer would register the loader for pictures
    .insert_resource(bevy::image::CompressedImageFormatSupport(
        bevy::image::CompressedImageFormats::NONE,
    ))
    .register_asset_loader(bevy::image::ImageLoader::new(
        bevy::image::CompressedImageFormats::NONE,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )))
    .insert_resource(super::RunSeed(0xA11CE))
    .add_plugins((
        super::GamePlugin,
        super::AssetReadinessPlugin,
        super::OnboardingPlugin,
    ));
    app.world_mut().resource_mut::<super::CampaignMenu>().0 = false;
    app.world_mut()
        .resource_mut::<super::OnboardingState>()
        .known = u8::MAX;
    more(&mut app);
    app.finish();
    app.cleanup();
    let start = Instant::now();
    loop {
        app.update();
        let gate = app.world().resource::<super::AssetReadiness>();
        // the numbers of the gates come by themselves
        if gate.ready && app.world().contains_resource::<super::ChapterCatalog>() {
            break;
        }
        assert!(
            start.elapsed().as_secs() < 40,
            "{} of {} files are loaded, {} failed",
            gate.loaded,
            gate.total,
            gate.failed
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    app
}

pub fn key(app: &mut App, key_code: KeyCode, state: ButtonState) {
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<Window>>()
        .single(app.world())
        .unwrap();
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key: Key::Character("".into()),
        state,
        text: None,
        repeat: false,
        window,
    });
}

/// A key goes down and up again.
pub fn press(app: &mut App, key_code: KeyCode) {
    for state in [ButtonState::Pressed, ButtonState::Released] {
        key(app, key_code, state);
        app.update();
    }
}

/// Gives the window another size. Without the renderer nobody else tells the cameras.
pub fn resize(app: &mut App, window: Vec2) {
    let world = app.world_mut();
    let (resolution, target) = super::kit::bench::screen(window);
    for mut window in world.query::<&mut Window>().iter_mut(world) {
        window.resolution = resolution.clone();
    }
    for mut camera in world.query::<&mut Camera>().iter_mut(world) {
        camera.computed.target_info = Some(target.clone());
    }
}

/// Puts the pointer into the window, or takes it away.
pub fn point(app: &mut App, at: Option<Vec2>) {
    let world = app.world_mut();
    for mut window in world.query::<&mut Window>().iter_mut(world) {
        window.set_physical_cursor_position(at.map(|at| at.as_dvec2()));
    }
}

/// Clicks the button called `name`.
fn click(app: &mut App, name: &str) {
    let world = app.world_mut();
    let at = world
        .query::<(&Name, &UiGlobalTransform, &InheritedVisibility)>()
        .iter(world)
        .find(|(own, _, seen)| own.as_str() == name && seen.get())
        .unwrap_or_else(|| panic!("no {name}"))
        .1
        .translation;
    let window = world
        .query_filtered::<Entity, With<Window>>()
        .single(world)
        .unwrap();
    point(app, Some(at));
    app.update();
    for state in [ButtonState::Pressed, ButtonState::Released] {
        app.world_mut().write_message(MouseButtonInput {
            button: MouseButton::Left,
            state,
            window,
        });
        app.update();
    }
    point(app, None);
}

/// Every screen of the battle, with as much on it as there can be.
mod screens {
    use super::*;
    use crate::game::{
        BondCardId, BondId, ControlScheme, DraftChoice, DraftKind, DraftState, EncounterId,
        EncounterState, GameLanguage, GameSession, HeroKind, PlayerBuild, RecruitmentProgress,
        SkillEconomy, SkillId, SpawnDirector, UrEvolutionPath,
        kit::{Icon, Shape, bench},
        market::test_stock,
        progression::BondEconomy,
    };

    /// What keeps the screen called `named`, and the explanations on it, from fitting into every
    /// window in both languages.
    fn unfit(app: &mut App, named: &str) -> Vec<String> {
        let mut faults = Vec::new();
        for window in bench::WINDOWS {
            resize(app, window);
            let wide = Shape::of(window) == Shape::Wide;
            app.world_mut()
                .resource_mut::<ControlScheme>()
                .set_if_neq(if wide {
                    ControlScheme::Keyboard
                } else {
                    ControlScheme::Touch
                });
            for language in GameLanguage::ALL {
                app.insert_resource(language);
                faults.extend(bench::check(app, named));
                if wide {
                    faults.extend(bench::point_at_everything(app, named));
                }
            }
        }
        resize(app, bench::WINDOWS[0]);
        app.insert_resource(ControlScheme::Keyboard);
        bench::settle(app);
        faults
    }

    /// Late in a battle that goes well; nobody comes up the road.
    fn late() -> App {
        let mut app = whole_game(bench::WINDOWS[0]);
        resize(&mut app, bench::WINDOWS[0]);
        press(&mut app, KeyCode::Digit1);
        let world = app.world_mut();
        world.resource_mut::<SpawnDirector>().enabled = false;
        let mut session = world.resource_mut::<GameSession>();
        (session.gold, session.wood, session.kills) = (12_480, 1_265, 2_348);
        (session.level, session.xp, session.elapsed) = (38, 612, 512.0);
        // no cards that open by themselves
        world.resource_mut::<SkillEconomy>().first_free_granted = true;
        world.resource_mut::<BondEconomy>().first_free_granted = true;
        let mut recruits = world.resource_mut::<RecruitmentProgress>();
        (recruits.fruit_count, recruits.claimed_milestones) = (2, u8::MAX);
        world.resource_mut::<EncounterState>().banked = 3;
        let mut build = world.resource_mut::<PlayerBuild>();
        build.skills[..6].copy_from_slice(&[5, 4, 3, 2, 1, 1]);
        for card in (0..BondCardId::COUNT).step_by(3) {
            build.owned_bond_cards[card] = true;
        }
        for card in BondId::ALL[0].definition().members {
            build.owned_bond_cards[card.index()] = true;
        }
        app
    }

    #[test]
    fn the_hud_fits() {
        let mut app = late();
        bench::none(unfit(&mut app, "HUD"));
    }

    /// He may own more skills than he can learn, and the gate may lie in ruins.
    #[test]
    fn all_his_skills_and_the_gate_are_on_the_screen() {
        let mut app = late();
        let faults = everywhere(&mut app, |app, _| {
            let mut faults = Vec::new();
            for owned in [6, 8, 9, 14, 20] {
                let world = app.world_mut();
                let mut build = world.resource_mut::<PlayerBuild>();
                build.skills.fill(0);
                build.skills[..owned].fill(3);
                let mut session = world.resource_mut::<GameSession>();
                (session.core_hp, session.gate_revive_remaining) = (0.0, 0.0);
                for _ in 0..5 {
                    app.update();
                }
                let world = app.world_mut();
                let shown: Vec<_> = world
                    .query::<(&Icon, &InheritedVisibility)>()
                    .iter(world)
                    .filter(|(_, seen)| seen.get())
                    .map(|(icon, _)| icon.0.clone())
                    .collect();
                for skill in (0..owned).map(|id| SkillId(id as u8)) {
                    let id = skill.definition().id;
                    if !shown.iter().any(|icon| icon == id) {
                        faults.push(format!("{owned} skills: {id} cannot be seen"));
                    }
                }
                if !bench::shows(app, "Gate") {
                    faults.push("the gate cannot be seen".into());
                }
                let more = bench::faults(app).into_iter();
                faults.extend(more.map(|fault| format!("{owned} skills: {fault}")));
            }
            faults
        });
        bench::none(faults);
    }

    #[test]
    fn drafts_fit_and_wait_for_later() {
        let mut app = late();
        let mut faults = Vec::new();
        for (key, button) in [
            (KeyCode::KeyG, "Learn a skill"),
            (KeyCode::KeyF, "Draw a bond"),
        ] {
            press(&mut app, key);
            let side = "Tower trial";
            assert!(!bench::shows(&mut app, side), "{button} needs its place");
            faults.extend(unfit(&mut app, "Draft"));
            click(&mut app, "Later");
            app.update();
            assert!(!bench::shows(&mut app, "Draft"), "{button}");
            assert!(bench::shows(&mut app, side));
        }
        bench::none(faults);
    }

    /// So many skills are seen at once when one of them has to go; more of them can be scrolled.
    const SEEN: usize = 14;

    /// Everything a hand can hold, as many as lie side by side, and the rank its skills have already.
    fn hands() -> Vec<(DraftKind, u8, Vec<DraftChoice>)> {
        let skills: Vec<_> = (0..SkillId::COUNT).map(|id| SkillId(id as u8)).collect();
        let mut hands = Vec::new();
        for three in skills.chunks(3) {
            let hand = |choice: &dyn Fn(SkillId) -> DraftChoice| {
                three.iter().map(|skill| choice(*skill)).collect::<Vec<_>>()
            };
            for rank in [0, 1, 4] {
                hands.push((DraftKind::Skill, rank, hand(&DraftChoice::Skill)));
            }
            let grown = hand(&|skill| DraftChoice::Evolution { skill, tier: 2 });
            hands.push((DraftKind::Skill, 5, grown));
        }
        for skill in (26..=29).map(SkillId) {
            let paths = UrEvolutionPath::ALL.map(|path| DraftChoice::EvolveUr { skill, path });
            hands.push((DraftKind::Skill, 5, paths.into()));
        }
        for three in BondCardId::ALL.chunks(3) {
            let hand = three.iter().map(|card| DraftChoice::Bond(*card)).collect();
            hands.push((DraftKind::Bond, 1, hand));
        }
        for seven in BondId::ALL.chunks(7) {
            let new = BondCardId::ALL[0];
            let hand = seven
                .iter()
                .map(|old| DraftChoice::ReplaceBond { old: *old, new });
            hands.push((DraftKind::Bond, 1, hand.collect()));
        }
        // a bar has room for six skills, and for one more with every commander
        for owned in [6, 7, 8, SEEN, 6 + HeroKind::COUNT - 1] {
            for some in skills.chunks(owned) {
                let new = SkillId(6);
                let hand = some
                    .iter()
                    .map(|old| DraftChoice::ReplaceSkill { old: *old, new });
                hands.push((DraftKind::Skill, 3, hand.collect()));
            }
        }
        for three in EncounterId::ALL.chunks(3) {
            let hand = three.iter().map(|event| DraftChoice::Encounter(*event));
            hands.push((DraftKind::Encounter, 1, hand.collect()));
        }
        hands
    }

    #[test]
    fn every_card_has_room_for_its_words() {
        let mut app = late();
        press(&mut app, KeyCode::KeyG);
        let faults = everywhere(&mut app, |app, language| {
            let mut faults = Vec::new();
            for (kind, rank, choices) in hands() {
                let world = app.world_mut();
                let mut build = world.resource_mut::<PlayerBuild>();
                build.skills.fill(0);
                for choice in &choices {
                    if let DraftChoice::Skill(skill)
                    | DraftChoice::Evolution { skill, .. }
                    | DraftChoice::ReplaceSkill { old: skill, .. } = choice
                    {
                        build.skills[usize::from(skill.0)] = rank;
                    }
                }
                let mut draft = world.resource_mut::<DraftState>();
                draft.kind = Some(kind);
                draft.before = match choices[0] {
                    DraftChoice::ReplaceSkill { new, .. } => vec![DraftChoice::Skill(new)],
                    DraftChoice::ReplaceBond { new, .. } => vec![DraftChoice::Bond(new)],
                    _ => Vec::new(),
                };
                let count = choices.len();
                draft.choices = choices;
                // the cards are laid out again
                app.insert_resource(language);
                for _ in 0..3 {
                    app.update();
                }
                faults.extend(bench::faults(app));
                let seen = (1..=count).filter(|card| whole(app, &format!("Card {card}")));
                let seen = seen.count();
                if seen < count.min(SEEN) {
                    faults.push(format!("{seen} of {count} cards are seen"));
                }
            }
            faults
        });
        bench::none(faults);
    }

    /// It lies in the window with all its sides.
    fn whole(app: &mut App, named: &str) -> bool {
        let world = app.world_mut();
        let window = world.query::<&Window>().single(world).unwrap();
        let window = window.physical_size().as_vec2();
        world
            .query::<(&Name, &ComputedNode, &UiGlobalTransform)>()
            .iter(world)
            .filter(|(name, ..)| name.as_str() == named)
            .any(|(_, node, at)| {
                let (from, to) = (
                    at.translation - node.size / 2.0,
                    at.translation + node.size / 2.0,
                );
                from.min_element() >= 0.0 && to.x <= window.x && to.y <= window.y
            })
    }

    #[test]
    fn everything_on_the_stall_has_room_for_its_words() {
        let mut app = late();
        press(&mut app, KeyCode::KeyB);
        let faults = everywhere(&mut app, |app, _| {
            let mut faults = Vec::new();
            for turn in 0.. {
                if !test_stock(app.world_mut(), turn) {
                    break;
                }
                for _ in 0..12 {
                    app.update();
                }
                faults.extend(bench::faults(app));
            }
            faults
        });
        bench::none(faults);
    }

    /// What `look` complains about in every window and in both languages.
    fn everywhere(
        app: &mut App,
        mut look: impl FnMut(&mut App, GameLanguage) -> Vec<String>,
    ) -> Vec<String> {
        let mut faults = Vec::new();
        for window in bench::WINDOWS {
            resize(app, window);
            app.insert_resource(match Shape::of(window) {
                Shape::Wide => ControlScheme::Keyboard,
                Shape::Low | Shape::Tall => ControlScheme::Touch,
            });
            for language in GameLanguage::ALL {
                app.insert_resource(language);
                bench::settle(app);
                faults
                    .extend((look(app, language).iter()).map(|fault| format!("{window} {fault}")));
            }
        }
        faults
    }

    /// Cards and commanders have no way back into the battle, but the pause page has one out of it.
    #[test]
    fn cards_and_commanders_can_be_paused() {
        let mut app = late();
        let paused = |app: &App| app.world().resource::<GameSession>().paused;
        press(&mut app, KeyCode::KeyG);
        for (window, button) in [
            (bench::WINDOWS[0], "Battle pause"),
            (bench::WINDOWS[3], "Settings open"),
            (bench::WINDOWS[5], "Settings open"),
        ] {
            resize(&mut app, window);
            bench::settle(&mut app);
            for by_key in [true, false] {
                if by_key {
                    press(&mut app, KeyCode::Escape);
                } else {
                    click(&mut app, button);
                }
                app.update();
                assert!(bench::shows(&mut app, "Settings"), "{window} {by_key}");
                press(&mut app, KeyCode::Escape);
                app.update();
                assert!(!bench::shows(&mut app, "Settings"));
                assert!(bench::shows(&mut app, "Draft") && paused(&app));
            }
        }
        resize(&mut app, bench::WINDOWS[0]);
        bench::settle(&mut app);
        click(&mut app, "Later");
        app.update();
        press(&mut app, KeyCode::KeyV);
        app.update();
        assert!(bench::shows(&mut app, "Commander recruitment"));
        press(&mut app, KeyCode::Escape);
        app.update();
        assert!(bench::shows(&mut app, "Settings"));
        press(&mut app, KeyCode::Escape);
        app.update();
        assert!(bench::shows(&mut app, "Commander recruitment") && paused(&app));
        press(&mut app, KeyCode::KeyV);
        app.update();
        assert!(!bench::shows(&mut app, "Commander recruitment") && !paused(&app));
    }

    #[test]
    fn pages_fit_and_close_with_the_key_that_opened_them() {
        let mut app = late();
        let mut faults = Vec::new();
        for (key, page) in [
            (KeyCode::KeyB, "Market"),
            (KeyCode::KeyC, "Commander"),
            (KeyCode::KeyH, "Commander"),
            (KeyCode::KeyI, "Commander"),
            (KeyCode::KeyP, "Settings"),
        ] {
            press(&mut app, key);
            faults.extend(unfit(&mut app, page));
            press(&mut app, key);
            app.update();
            assert!(!bench::shows(&mut app, page), "{page}");
        }
        bench::none(faults);
    }
}
