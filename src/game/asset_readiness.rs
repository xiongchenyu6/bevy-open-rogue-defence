//! Presentation-only readiness: installed explicitly by the windowed entry point.
//! Recruitment owns its pause; this gate never changes the session pause flag.
use super::{
    GameLanguage,
    kit::{self, Press, Shape, Tap},
    localization::{UiFont, chapter_name},
};
use bevy::{
    asset::{LoadState, RecursiveDependencyLoadState, UntypedAssetId},
    prelude::*,
};
use std::collections::{HashMap, HashSet};

/// Files without which no battle may begin, by who needs them.
#[derive(Resource, Default)]
pub struct Needed(pub HashMap<&'static str, Vec<UntypedHandle>>);

#[derive(Resource, Default)]
pub struct AssetReadiness {
    pub ready: bool,
    pub loaded: usize,
    pub total: usize,
    pub failed: usize,
    required: Vec<UntypedAssetId>,
    failures: Vec<(UntypedAssetId, bevy::asset::AssetPath<'static>)>,
    retrying: bool,
    retry_paths: HashSet<bevy::asset::AssetPath<'static>>,
}
impl AssetReadiness {
    pub fn is_retrying(&self) -> bool {
        self.retrying
    }
}
#[derive(Component)]
pub(super) struct LoadingFallback;
#[derive(Component)]
struct RetryLoading;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AssetReadinessInputSet;

pub struct AssetReadinessPlugin;
impl Plugin for AssetReadinessPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AssetReadiness>()
            .init_resource::<Needed>()
            .add_systems(
                PreUpdate,
                (track_failures, retry, inspect)
                    .chain()
                    .in_set(AssetReadinessInputSet)
                    .after(kit::Taps),
            )
            .add_systems(PostUpdate, draw.before(kit::Look))
            .configure_sets(
                Update,
                (super::combat::CombatSet, super::combat::SurvivalSet).run_if(combat_ready),
            );
    }
}
fn combat_ready(gate: Res<AssetReadiness>) -> bool {
    gate.ready
}

fn track_failures(
    mut events: MessageReader<bevy::asset::UntypedAssetLoadFailedEvent>,
    mut gate: ResMut<AssetReadiness>,
) {
    for event in events.read() {
        // A fresh failure result ends the attempt; the old Failed state may
        // remain visible in AssetServer throughout a genuine asynchronous retry.
        if gate.retrying
            && gate
                .retry_paths
                .iter()
                .any(|path| path.without_label() == event.path.without_label())
        {
            gate.retrying = false;
        }
        if !gate.failures.iter().any(|(id, _)| *id == event.id) {
            gate.failures.push((event.id, event.path.clone()));
        }
    }
}
fn retry(
    server: Res<AssetServer>,
    mut gate: ResMut<AssetReadiness>,
    buttons: Query<&Tap, With<RetryLoading>>,
) {
    if gate.retrying || !buttons.iter().any(|tap| tap.0) {
        return;
    }
    let mut paths = HashSet::new();
    // Keep the live requested label: a failed scene may have no parent asset handle.
    // Reloading that label reads its file and rebuilds its nested assets as well.
    for &id in &gate.required {
        if failed(&server, id)
            && let Some(path) = server.get_path(id)
        {
            paths.insert(path.into_owned());
            if let Some((own, _, dependencies)) = server.get_load_states(id) {
                let error = match (own, dependencies) {
                    (LoadState::Failed(error), _)
                    | (_, RecursiveDependencyLoadState::Failed(error)) => Some(error),
                    _ => None,
                };
                if let Some(error) = error {
                    for (dependency, path) in &gate.failures {
                        if let Some(LoadState::Failed(dependency_error)) =
                            server.get_load_state(*dependency)
                            && std::sync::Arc::ptr_eq(&error, &dependency_error)
                        {
                            paths.insert(path.clone());
                        }
                    }
                }
            }
        }
    }
    if paths.is_empty() {
        return;
    }
    for path in &paths {
        server.reload(path.clone());
    }
    gate.retry_paths = paths;
    gate.retrying = true;
}
fn failed(server: &AssetServer, id: UntypedAssetId) -> bool {
    server
        .get_load_states(id)
        .is_some_and(|(own, _, dependencies)| {
            matches!(own, LoadState::Failed(_))
                || matches!(dependencies, RecursiveDependencyLoadState::Failed(_))
        })
}
fn inspect(
    server: Res<AssetServer>,
    needed: Res<Needed>,
    audio: Option<Res<super::audio::GameAudio>>,
    font: Option<Res<UiFont>>,
    mut gate: ResMut<AssetReadiness>,
) {
    if gate.ready && !needed.is_changed() {
        return;
    }
    let Some(font) = font else {
        gate.ready = false;
        return;
    };
    // Anybody may appear during the expedition, so everybody has to be there.
    let mut ids: HashSet<_> = needed.0.values().flatten().map(|file| file.id()).collect();
    if let Some(audio) = audio {
        ids.extend(audio.required_ids());
    }
    ids.extend([&font.text, &font.title].map(|face| face.id().untyped()));
    gate.required = ids.into_iter().collect();
    gate.total = gate.required.len();
    gate.loaded = gate
        .required
        .iter()
        .filter(|&&id| server.is_loaded_with_dependencies(id))
        .count();
    gate.failed = gate
        .required
        .iter()
        .filter(|&&id| failed(&server, id))
        .count();
    gate.ready = gate.loaded == gate.total;
    if gate.ready {
        gate.retrying = false;
    }
}
/// What stands on the page while everything is fetched; it is laid again when any of this changes.
#[derive(Component, Clone, Copy, PartialEq)]
struct Page {
    shape: Shape,
    language: GameLanguage,
    stage: usize,
    /// something did not arrive
    broken: bool,
    /// our own faces are there
    faces: bool,
}

/// Grows with what has arrived.
#[derive(Component)]
struct Bar;

#[expect(clippy::too_many_arguments, reason = "everything the page speaks of")]
fn draw(
    mut commands: Commands,
    gate: Res<AssetReadiness>,
    server: Res<AssetServer>,
    font: Option<Res<UiFont>>,
    language: Res<GameLanguage>,
    shape: Res<Shape>,
    menu: Res<super::CampaignMenu>,
    run: Res<super::CampaignRun>,
    pages: Query<(Entity, &Page)>,
    mut bars: Query<&mut Node, With<Bar>>,
) {
    let page = (!gate.ready && !menu.0).then(|| Page {
        shape: *shape,
        language: *language,
        stage: run.stage,
        broken: gate.failed > 0 && !gate.retrying,
        faces: font.as_ref().is_some_and(|font| {
            [&font.text, &font.title]
                .iter()
                .all(|face| server.is_loaded_with_dependencies(face.id()))
        }),
    });
    let mut stands = false;
    for (entity, old) in &pages {
        if Some(*old) == page {
            stands = true;
        } else {
            commands.entity(entity).despawn();
        }
    }
    let part = gate.loaded as f32 / gate.total.max(1) as f32;
    for mut bar in &mut bars {
        let width = percent(100.0 * part);
        if bar.width != width {
            bar.width = width;
        }
    }
    let Some(page) = page.filter(|_| !stands) else {
        return;
    };
    let shape = page.shape;
    commands
        .spawn((page, Name::new("Expedition loading"), kit::veil(1000)))
        .insert(BackgroundColor(Color::srgb(0.02, 0.03, 0.05)))
        .with_children(|root| {
            root.spawn((
                ImageNode::new(server.load(super::campaign::still(page.stage))),
                kit::Cover {
                    focus: Vec2::new(0.42, 0.5),
                    drift: 0.06,
                },
                kit::filled(),
                Pickable::IGNORE,
            ));
            root.spawn((
                kit::filled(),
                BackgroundGradient::from(LinearGradient::to_top(vec![
                    ColorStop::percent(Color::srgba(0.02, 0.03, 0.05, 0.96), 0),
                    ColorStop::percent(Color::srgba(0.02, 0.03, 0.05, 0.75), 30),
                    ColorStop::percent(Color::srgba(0.02, 0.03, 0.05, 0.12), 75),
                ])),
                Pickable::IGNORE,
            ));
            let edge = shape.pick(54.0, 26.0, 20.0);
            root.spawn(Node {
                ..kit::at(px(edge), px(edge), auto(), px(edge))
            })
            .with_children(|foot| {
                foot.spawn(Node {
                    width: percent(100),
                    max_width: px(620),
                    ..kit::column(shape.pick(12.0, 8.0, 12.0))
                })
                .with_children(|column| below(column, &page));
            });
        });
}

/// The name of the gate, how far everything is, and a rule to read meanwhile, or what went wrong.
fn below(column: &mut ChildSpawnerCommands, page: &Page) {
    let (shape, language) = (page.shape, page.language);
    // Without our own faces only the plain one of the engine is left, and it knows no Chinese.
    let spoken = if page.faces {
        language
    } else {
        GameLanguage::English
    };
    if page.faces {
        column.spawn((
            kit::title(
                chapter_name(language, page.stage),
                shape.pick(46.0, 28.0, 34.0),
                kit::GOLD,
            ),
            kit::lifted(),
        ));
    }
    column
        .spawn((
            Node {
                width: percent(100),
                height: px(5),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(kit::LINE),
        ))
        .with_child((
            Bar,
            Node {
                width: px(0),
                height: percent(100),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(kit::GOLD),
        ));
    let size = shape.pick(18.0, 14.0, 16.0);
    if page.broken {
        let text = spoken.pick(
            "Some files of the game did not arrive.",
            "部分游戏文件未能载入。",
        );
        let again = spoken.pick("Try again", "重试");
        let mut line = column.spawn(kit::words(text, size, kit::PAPER));
        if !page.faces {
            line.insert(LoadingFallback);
        }
        let button = kit::button(
            column,
            Press::Gold,
            if page.faces { again } else { "" },
            None,
            Node {
                align_self: AlignSelf::Start,
                min_width: px(170),
                ..default()
            },
            (RetryLoading, Name::new("Retry loading")),
        );
        if !page.faces {
            let label = (LoadingFallback, kit::words(again, size, kit::PAPER));
            column.commands().entity(button).with_child(label);
        }
    } else if page.faces {
        let rules = super::onboarding::rules(language);
        kit::prose(column, rules[page.stage % rules.len()].1, size, kit::PAPER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::io::{
        AssetReader, AssetReaderError, AssetSourceBuilder, AssetSourceId, PathStream,
        file::FileAssetReader,
    };
    use bevy::asset::{AssetLoader, AssetMetaCheck, AssetPlugin, LoadContext, io::Reader};
    use std::{
        future::poll_fn,
        path::Path,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, AtomicUsize, Ordering},
        },
        task::{Poll, Waker},
    };
    #[derive(Default)]
    struct ReadGate {
        open: AtomicBool,
        reads: AtomicUsize,
        waiters: Mutex<Vec<Waker>>,
    }
    impl ReadGate {
        async fn wait(&self) {
            poll_fn(|context| {
                let mut waiters = self.waiters.lock().unwrap();
                if self.open.load(Ordering::SeqCst) {
                    Poll::Ready(())
                } else {
                    waiters.push(context.waker().clone());
                    Poll::Pending
                }
            })
            .await;
        }
        fn release(&self) {
            self.open.store(true, Ordering::SeqCst);
            for waker in self.waiters.lock().unwrap().drain(..) {
                waker.wake();
            }
        }
    }
    struct ControlledReader {
        file: FileAssetReader,
        gate: Arc<ReadGate>,
    }
    impl AssetReader for ControlledReader {
        async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
            if path == Path::new("held.readyfixture") {
                self.gate.reads.fetch_add(1, Ordering::SeqCst);
                self.gate.wait().await;
            }
            self.file.read(path).await
        }
        async fn read_meta<'a>(
            &'a self,
            path: &'a Path,
        ) -> Result<impl Reader + 'a, AssetReaderError> {
            self.file.read_meta(path).await
        }
        async fn read_directory<'a>(
            &'a self,
            path: &'a Path,
        ) -> Result<Box<PathStream>, AssetReaderError> {
            self.file.read_directory(path).await
        }
        async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
            self.file.is_directory(path).await
        }
    }

    #[derive(Asset, TypePath)]
    struct Fixture(Vec<u8>, #[dependency] Option<Handle<Fixture>>);
    #[derive(Default, TypePath)]
    struct FixtureLoader;
    impl AssetLoader for FixtureLoader {
        type Asset = Fixture;
        type Settings = ();
        type Error = std::io::Error;
        async fn load(
            &self,
            reader: &mut dyn Reader,
            _: &(),
            context: &mut LoadContext<'_>,
        ) -> Result<Fixture, Self::Error> {
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes).await?;
            let dependency = std::str::from_utf8(&bytes)
                .ok()
                .and_then(|text| text.strip_prefix("dep:"))
                .map(|path| context.load(path.to_owned()));
            Ok(Fixture(bytes, dependency))
        }
        fn extensions(&self) -> &[&str] {
            &["readyfixture"]
        }
    }
    fn wait_for(app: &mut App, id: UntypedAssetId, ready: bool) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            app.update();
            let server = app.world().resource::<AssetServer>();
            if if ready {
                server.is_loaded_with_dependencies(id)
            } else {
                failed(server, id)
            } {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "asset loader never reached requested state"
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    #[test]
    fn real_long_retry_keeps_pending_until_new_failure_then_allows_another_attempt() {
        let dir = std::env::temp_dir().join(format!("readiness-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let io_gate = Arc::new(ReadGate::default());
        io_gate.release();
        let reader_gate = io_gate.clone();
        let reader_root = dir.clone();
        let mut app = App::new();
        app.register_asset_source(
            AssetSourceId::Default,
            AssetSourceBuilder::new(move || {
                Box::new(ControlledReader {
                    file: FileAssetReader::new(&reader_root),
                    gate: reader_gate.clone(),
                })
            }),
        );
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin {
                meta_check: AssetMetaCheck::Never,
                ..default()
            })
            .init_asset::<Fixture>()
            .init_asset_loader::<FixtureLoader>()
            .init_resource::<AssetReadiness>()
            .add_systems(PreUpdate, (track_failures, retry).chain());
        let handle: Handle<Fixture> = app
            .world()
            .resource::<AssetServer>()
            .load("held.readyfixture");
        let id = handle.id().untyped();
        wait_for(&mut app, id, false);
        app.update(); // Consume initial failure message before starting the attempt.
        app.world_mut().resource_mut::<AssetReadiness>().required = vec![id];
        io_gate.open.store(false, Ordering::SeqCst);
        let button = app.world_mut().spawn((RetryLoading, Tap(true))).id();
        app.update();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while io_gate.reads.load(Ordering::SeqCst) < 2 {
            app.update();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let held_until = std::time::Instant::now() + std::time::Duration::from_millis(1100);
        while std::time::Instant::now() < held_until {
            app.update();
            assert!(app.world().resource::<AssetReadiness>().is_retrying());
            assert!(failed(app.world().resource::<AssetServer>(), id));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app.world_mut().entity_mut(button).insert(Tap(false));
        app.update();
        app.world_mut().entity_mut(button).insert(Tap(true));
        app.update();
        assert_eq!(
            io_gate.reads.load(Ordering::SeqCst),
            2,
            "fresh repeated click cannot start another read while pending"
        );
        app.world_mut().entity_mut(button).insert(Tap(false));
        io_gate.release(); // The still-missing file produces a genuinely new failure.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.world().resource::<AssetReadiness>().is_retrying() {
            app.update();
            assert!(
                std::time::Instant::now() < deadline,
                "new failure did not unlock retry"
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        std::fs::write(dir.join("held.readyfixture"), b"recovered").unwrap();
        app.world_mut().entity_mut(button).insert(Tap(false));
        app.update();
        app.world_mut().entity_mut(button).insert(Tap(true));
        app.update();
        wait_for(&mut app, id, true);
        assert_eq!(
            app.world()
                .resource::<Assets<Fixture>>()
                .get(&handle)
                .unwrap()
                .0,
            b"recovered"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn pending_gate_stops_combat_from_first_frame_without_taking_pause_ownership() {
        #[derive(Resource, Default)]
        struct Attacks(u32);
        let mut app = App::new();
        app.init_resource::<AssetReadiness>()
            .init_resource::<super::super::GameSession>()
            .init_resource::<Attacks>()
            .configure_sets(Update, super::super::combat::CombatSet.run_if(combat_ready))
            .add_systems(
                Update,
                (|mut session: ResMut<super::super::GameSession>, mut attacks: ResMut<Attacks>| {
                    session.elapsed += 1.;
                    attacks.0 += 1;
                })
                .in_set(super::super::combat::CombatSet),
            );
        app.update();
        assert_eq!(
            app.world().resource::<super::super::GameSession>().elapsed,
            0.
        );
        assert_eq!(app.world().resource::<Attacks>().0, 0);
        assert!(!app.world().resource::<super::super::GameSession>().paused);
        app.world_mut().resource_mut::<AssetReadiness>().ready = true;
        app.update();
        assert_eq!(app.world().resource::<Attacks>().0, 1);
        app.world_mut().resource_mut::<AssetReadiness>().ready = false;
        app.world_mut()
            .resource_mut::<super::super::GameSession>()
            .paused = true;
        app.update();
        assert_eq!(app.world().resource::<Attacks>().0, 1);
        assert!(app.world().resource::<super::super::GameSession>().paused);
    }
    #[test]
    fn real_failed_file_retry_button_reloads_restored_asset_without_changing_pause() {
        let dir = std::env::temp_dir().join(format!("expedition-readiness-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin {
                file_path: dir.to_string_lossy().into(),
                meta_check: AssetMetaCheck::Never,
                ..default()
            })
            .init_asset::<Fixture>()
            .init_asset_loader::<FixtureLoader>()
            .init_resource::<AssetReadiness>()
            .add_systems(PreUpdate, (track_failures, retry).chain());
        std::fs::write(dir.join("parent.readyfixture"), b"dep:child.readyfixture").unwrap();
        let parent: Handle<Fixture> = app
            .world()
            .resource::<AssetServer>()
            .load("parent.readyfixture");
        wait_for(&mut app, parent.id().untyped(), false);
        let handle: Handle<Fixture> = app
            .world()
            .resource::<AssetServer>()
            .load("restored.readyfixture");
        let id = handle.id().untyped();
        wait_for(&mut app, id, false);
        app.world_mut().resource_mut::<AssetReadiness>().required = vec![id, parent.id().untyped()];
        // Unrequired failures must not be retried or included in progress.
        let unused: Handle<Fixture> = app
            .world()
            .resource::<AssetServer>()
            .load("unused.readyfixture");
        wait_for(&mut app, unused.id().untyped(), false);
        app.insert_resource(super::super::GameSession {
            paused: true,
            ..default()
        });
        std::fs::write(dir.join("restored.readyfixture"), b"restored").unwrap();
        std::fs::write(dir.join("child.readyfixture"), b"child restored").unwrap();
        app.world_mut().spawn((RetryLoading, Tap(true)));
        wait_for(&mut app, id, true);
        wait_for(&mut app, parent.id().untyped(), true);
        assert!(app.world().resource::<super::super::GameSession>().paused);
        app.world_mut()
            .resource_mut::<super::super::GameSession>()
            .paused = false;
        app.update();
        assert!(!app.world().resource::<super::super::GameSession>().paused);
        assert_eq!(
            app.world()
                .resource::<Assets<Fixture>>()
                .get(&handle)
                .unwrap()
                .0,
            b"restored"
        );
        assert!(failed(
            app.world().resource::<AssetServer>(),
            unused.id().untyped()
        ));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
