use super::*;
use crate::game::{
    ArchiveOutcome, DamageLedger, HeroFusion, HeroVitals, PlayerBuild, RunSeed, SelectedHero,
    campaign::ChapterCatalog,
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
        .init_resource::<CampaignProgress>()
        .init_resource::<CampaignReward>()
        .init_resource::<CampaignRun>()
        .init_resource::<RunRequest>()
        .init_resource::<SelectedHero>()
        .init_resource::<PlayerBuild>()
        .init_resource::<DamageLedger>()
        .init_resource::<HeroVitals>()
        .init_resource::<HeroFusion>()
        .insert_resource(RunSeed(7))
        .insert_resource(ChapterCatalog::read_native().unwrap())
        .add_plugins(plugin);
    app.update();
    app
}

/// Presses a button that does this.
fn tap(app: &mut App, what: Do) {
    let button = app.world_mut().spawn((what, Tap(true))).id();
    app.update();
    app.world_mut().despawn(button);
}

fn key(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
}

fn finish(app: &mut App, victory: bool) {
    app.world_mut().resource_mut::<CampaignMenu>().0 = false;
    let mut session = app.world_mut().resource_mut::<GameSession>();
    (session.finished, session.victory, session.elapsed) = (true, victory, 754.0);
    app.world_mut().resource_mut::<Map>().over = PAUSE;
    app.update();
}

fn names(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    world
        .query::<&Name>()
        .iter(world)
        .map(|name| name.to_string())
        .collect()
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
fn a_gate_is_looked_at_first_and_entered_with_the_second_press() {
    let mut app = app();
    app.world_mut().resource_mut::<CampaignProgress>().unlocked = 3;
    tap(&mut app, Do::Look(1));
    assert_eq!(app.world().resource::<RunRequest>().0, None);
    assert_eq!(app.world().resource::<Map>().stage, Some(1));
    tap(&mut app, Do::Look(1));
    assert_eq!(app.world().resource::<RunRequest>().0, Some(1));
    assert!(!app.world().resource::<CampaignMenu>().0);
}

#[test]
fn a_closed_gate_can_be_looked_at_but_not_entered() {
    let mut app = app();
    for _ in 0..2 {
        tap(&mut app, Do::Look(5));
        assert_eq!(app.world().resource::<Map>().stage, Some(5));
    }
    tap(&mut app, Do::March(5));
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.world().resource::<RunRequest>().0, None);
    assert!(app.world().resource::<CampaignMenu>().0);
}

#[test]
fn the_road_can_be_walked_with_the_keys() {
    let mut app = app();
    app.world_mut().resource_mut::<CampaignProgress>().unlocked = 2;
    key(&mut app, KeyCode::ArrowLeft);
    assert_eq!(app.world().resource::<Map>().stage, Some(0));
    key(&mut app, KeyCode::KeyD);
    assert_eq!(app.world().resource::<Map>().stage, Some(1));
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.world().resource::<RunRequest>().0, Some(1));
}

#[test]
fn a_lesson_is_paid_once_for_each_press() {
    let mut app = app();
    app.world_mut().resource_mut::<CampaignProgress>().currency = 100;
    tap(&mut app, Do::Train(0));
    app.update();
    let progress = app.world().resource::<CampaignProgress>();
    assert_eq!((progress.upgrades[0], progress.currency), (1, 85));
}

#[test]
fn the_field_stays_in_view_for_a_moment_before_the_report_comes() {
    let mut app = app();
    app.world_mut().resource_mut::<CampaignMenu>().0 = false;
    app.update();
    app.world_mut().resource_mut::<GameSession>().finished = true;
    app.update();
    assert!(!names(&mut app).contains(&"Campaign report".to_owned()));
    app.world_mut().resource_mut::<Map>().over = PAUSE;
    app.update();
    assert!(names(&mut app).contains(&"Campaign report".to_owned()));
}

#[test]
fn a_defeat_leads_back_to_the_same_gate_and_a_victory_to_the_next() {
    let mut lost = app();
    finish(&mut lost, false);
    assert!(!names(&mut lost).contains(&"Campaign next".to_owned()));
    key(&mut lost, KeyCode::Enter);
    assert_eq!(lost.world().resource::<RunRequest>().0, Some(0));
    let mut won = app();
    won.world_mut().resource_mut::<CampaignProgress>().unlocked = 2;
    finish(&mut won, true);
    assert!(names(&mut won).contains(&"Campaign next".to_owned()));
    key(&mut won, KeyCode::Enter);
    assert_eq!(won.world().resource::<RunRequest>().0, Some(1));
}

#[test]
fn every_page_fits_into_every_window_in_both_languages() {
    let mut faults = Vec::new();
    for window in kit::bench::WINDOWS {
        for language in GameLanguage::ALL {
            let mut app = with_everything(kit::bench::app(window, language));
            let foreign = |app: &mut App| {
                for text in texts(app) {
                    let chinese = text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
                    assert!(language.is_chinese() || !chinese, "{window}: {text}");
                }
            };
            app.world_mut().resource_mut::<CampaignProgress>().unlocked = 3;
            app.world_mut().resource_mut::<CampaignProgress>().cleared[0] = true;
            for stage in 0..CHAPTER_COUNT {
                app.world_mut().resource_mut::<Map>().stage = Some(stage);
                faults.extend(kit::bench::check(&mut app, "Campaign march"));
                foreign(&mut app);
            }
            app.world_mut().resource_mut::<CampaignProgress>().upgrades = [0, 1, 9, 10, 4, 3];
            tap(&mut app, Do::Turn(Page::Training));
            faults.extend(kit::bench::check(&mut app, "Campaign upgrade card 5"));
            if Shape::of(window) == Shape::Wide {
                faults.extend(kit::bench::point_at_everything(&mut app, "Campaign"));
            }
            foreign(&mut app);
            let mut progress = CampaignProgress::default();
            let mut reward = CampaignReward::default();
            reward.settle(&mut progress, 0, true, 812, ArchiveOutcome::Captured);
            app.insert_resource(reward).insert_resource(progress);
            let mut build = app.world_mut().resource_mut::<PlayerBuild>();
            build.skills[3..11].fill(4);
            build.owned_bond_cards[..30].fill(true);
            let mut ledger = app.world_mut().resource_mut::<DamageLedger>();
            ledger.skills[3..11].fill(123_456.0);
            (ledger.weapon, ledger.ultimate) = (987_654.0, 55_555.0);
            (ledger.bonds, ledger.equipment) = (44_444.0, 33_333.0);
            for victory in [true, false] {
                finish(&mut app, victory);
                faults.extend(kit::bench::check(&mut app, "Campaign reward total"));
                foreign(&mut app);
            }
        }
    }
    kit::bench::none(faults);
}

#[cfg(not(target_arch = "wasm32"))]
mod saving {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("campaign-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn saving_again_keeps_rewards_and_training_and_repeats_neither() {
        let dir = folder("again");
        let path = dir.join("progress.save");
        let mut progress = CampaignProgress::load_from_path(&path).unwrap();
        progress.persist().unwrap();
        let backup = dir.with_extension("backup");
        let _ = std::fs::remove_dir_all(&backup);
        std::fs::rename(&dir, &backup).unwrap();
        std::fs::write(&dir, "temporarily blocked directory").unwrap();
        let mut reward = CampaignReward::default();
        reward
            .settle(&mut progress, 0, true, 200, ArchiveOutcome::TimedOut)
            .unwrap();
        assert!(progress.purchase(0));
        assert!(progress.persist().is_err());
        let (currency, upgrades) = (progress.currency, progress.upgrades);
        let mut app = app();
        app.insert_resource(progress);
        app.update();
        assert!(names(&mut app).contains(&"Campaign retry save".to_owned()));
        tap(&mut app, Do::SaveAgain);
        assert!(app.world().resource::<CampaignProgress>().can_retry_save());
        std::fs::remove_file(&dir).unwrap();
        std::fs::rename(&backup, &dir).unwrap();
        tap(&mut app, Do::SaveAgain);
        let progress = app.world().resource::<CampaignProgress>();
        assert_eq!((progress.currency, progress.upgrades), (currency, upgrades));
        assert!(progress.last_error.is_none());
        let saved = CampaignProgress::load_from_path(&path).unwrap();
        assert_eq!((saved.currency, saved.upgrades), (currency, upgrades));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_save_that_could_not_be_read_is_never_written_over() {
        let dir = folder("unread");
        let path = dir.join("progress.save");
        std::fs::write(&path, "broken save").unwrap();
        let error = CampaignProgress::load_from_path(&path).unwrap_err();
        let mut app = app();
        app.world_mut()
            .resource_mut::<CampaignProgress>()
            .last_error = Some(error);
        tap(&mut app, Do::SaveAgain);
        assert!(!app.world().resource::<CampaignProgress>().can_retry_save());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "broken save");
        assert!(!names(&mut app).contains(&"Campaign retry save".to_owned()));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
