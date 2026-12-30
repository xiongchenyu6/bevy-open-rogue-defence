//! Between the battles: the road with its six gates, what is trained for good, and how a battle
//! ended. A press of the gold button or Enter always goes on. A battle that was broken off waits at its gate.
#[cfg(not(target_arch = "wasm32"))]
use super::campaign::RunRequest;
use super::{
    CHAPTER_COUNT, ControlScheme, GameLanguage, GameSession, OnboardingInputSet, SettingsInputSet,
    campaign::{CampaignRun, still},
    campaign_progress::{CampaignProgress, CampaignReward},
    kit::{self, Cover, Press, Shape, Tap, words},
    run_record::{Head, RunRecord},
};
use bevy::prelude::*;

mod report;
mod road;
mod training;

/// The game begins on the road and comes back to it.
#[derive(Resource)]
pub struct CampaignMenu(pub bool);

impl Default for CampaignMenu {
    fn default() -> Self {
        Self(true)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Page {
    #[default]
    Road,
    Training,
}

#[derive(Resource, Default)]
struct Map {
    page: Page,
    /// the gate he looks at; until he looks for another one, the farthest that is open, or the one where a battle waits
    stage: Option<usize>,
    /// the gate he wants to march to although a battle waits
    asked: Option<usize>,
    /// seconds since the battle was over
    over: f32,
    /// the page could not fetch the chapter
    unreachable: bool,
}

impl Map {
    fn stage(&self, progress: &CampaignProgress, waiting: Option<&Head>) -> usize {
        self.stage
            .or(waiting.map(|battle| battle.stage))
            .unwrap_or(usize::from(progress.unlocked) - 1)
            .min(CHAPTER_COUNT - 1)
    }
}

/// What the buttons do.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Do {
    /// Looks at a gate, and marches there when he already does.
    Look(usize),
    /// Begins an expedition; asks first if a battle waits.
    March(usize),
    /// Goes on with the battle that waits,
    Continue,
    /// or gives it up for the expedition he was asked about,
    GiveUp,
    /// or does neither.
    Keep,
    Turn(Page),
    Train(usize),
    SaveAgain,
}

/// How long the field stays in view after the battle is over.
const PAUSE: f32 = 2.6;
/// What lies below a painting that does not fill the window.
const GROUND: Color = Color::srgb(0.02, 0.03, 0.045);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<CampaignMenu>()
        .init_resource::<RunRecord>()
        .init_resource::<Map>()
        .add_systems(
            PreUpdate,
            listen
                .after(kit::Taps)
                .after(SettingsInputSet)
                .after(OnboardingInputSet),
        )
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((
                Curtain::default(),
                Name::new("Curtain"),
                kit::filled(),
                BackgroundColor(Color::BLACK),
                GlobalZIndex(1050),
                Pickable::IGNORE,
            ));
        })
        .add_systems(
            PostUpdate,
            (lay, step_aside, unveil).chain().before(kit::Look),
        )
        .add_systems(PostUpdate, part.before(bevy::ui::UiSystems::Layout));
}

/// Between the road and the field the picture comes out of the dark.
#[derive(Component, Default)]
struct Curtain {
    dark: f32,
    before: Option<Scene>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    Road,
    Loading,
    Field,
}

fn part(
    time: Res<Time<Real>>,
    menu: Res<CampaignMenu>,
    readiness: Option<Res<super::AssetReadiness>>,
    mut curtains: Query<(&mut Curtain, &mut BackgroundColor)>,
) {
    /// seconds
    const OPENING: f32 = 0.7;
    let scene = if menu.0 {
        Scene::Road
    } else if readiness.is_some_and(|readiness| !readiness.ready) {
        Scene::Loading
    } else {
        Scene::Field
    };
    for (mut curtain, mut colour) in &mut curtains {
        if curtain.before != Some(scene) {
            (curtain.before, curtain.dark) = (Some(scene), 1.0);
        } else if curtain.dark > 0.0 {
            // a slow frame does not swallow it
            curtain.dark -= time.delta_secs().min(0.05) / OPENING;
        } else {
            continue;
        }
        let dark = curtain.dark.max(0.0);
        colour.0 = Color::BLACK.with_alpha(dark * dark);
    }
}

/// Leaves the expedition and shows the road.
pub(crate) fn open_chapters(world: &mut World) {
    #[cfg(target_arch = "wasm32")]
    super::demand_assets::release_chapter();
    let stage = world.resource::<CampaignRun>().stage;
    super::run_reset::reset_run(world, stage);
    super::run_record::forget(world);
    world.insert_resource(Map::default());
    world.resource_mut::<CampaignMenu>().0 = true;
    world.resource_mut::<GameSession>().paused = true;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shown {
    Page(Page),
    Report,
}

fn shown(menu: &CampaignMenu, map: &Map, session: &GameSession) -> Option<Shown> {
    if menu.0 {
        Some(Shown::Page(map.page))
    } else if session.finished && map.over >= PAUSE {
        Some(Shown::Report)
    } else {
        None
    }
}

#[expect(clippy::too_many_arguments, reason = "the road leads everywhere")]
fn listen(
    time: Res<Time<Real>>,
    buttons: Query<(&Tap, &Do)>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    run: Res<CampaignRun>,
    mut menu: ResMut<CampaignMenu>,
    mut map: ResMut<Map>,
    #[cfg(not(target_arch = "wasm32"))] mut request: ResMut<RunRequest>,
    mut session: ResMut<GameSession>,
    mut progress: ResMut<CampaignProgress>,
    mut record: ResMut<RunRecord>,
) {
    let over = if session.finished {
        map.over + time.delta_secs()
    } else {
        0.0
    };
    if map.over != over {
        map.bypass_change_detection().over = over;
    }
    let Some(page) = shown(&menu, &map, &session) else {
        return;
    };
    if !session.paused {
        session.paused = true;
    }
    let waiting = record.head().map(|battle| battle.stage);
    let stage = map.stage(&progress, record.head());
    let at_once = record.at_once && std::mem::take(&mut record.at_once);
    let next = keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::KeyD]);
    let last = keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::KeyA]);
    let tapped = buttons.iter().find(|(tap, _)| tap.0).map(|(_, what)| *what);
    let wanted = tapped.or(match page {
        _ if at_once => Some(Do::Continue),
        _ if map.asked.is_some() => keys
            .any_just_pressed([KeyCode::Escape, KeyCode::Enter])
            .then_some(Do::Keep),
        Shown::Page(Page::Road) if next => Some(Do::Look((stage + 1).min(CHAPTER_COUNT - 1))),
        Shown::Page(Page::Road) if last => Some(Do::Look(stage.saturating_sub(1))),
        Shown::Page(Page::Road) if keys.just_pressed(KeyCode::Enter) => {
            Some(if waiting == Some(stage) {
                Do::Continue
            } else {
                Do::March(stage)
            })
        }
        Shown::Page(Page::Training) if keys.just_pressed(KeyCode::Escape) => {
            Some(Do::Turn(Page::Road))
        }
        Shown::Report if keys.just_pressed(KeyCode::Enter) => {
            Some(Do::March(report::next(&session, &run, &progress)))
        }
        _ => None,
    });
    // nothing behind the page hears a key
    keys.clear();
    // looking twice at a gate goes there
    let wanted = match wanted {
        Some(Do::Look(gate)) if gate == stage && waiting == Some(gate) => Some(Do::Continue),
        Some(Do::Look(gate)) if gate == stage && progress.can_play(gate) => Some(Do::March(gate)),
        other => other,
    };
    let goal = match wanted {
        Some(Do::March(gate)) if waiting.is_none() => Some(gate),
        Some(Do::GiveUp) => map.asked,
        Some(Do::Continue) => waiting,
        _ => None,
    };
    if let Some(gate) = goal.filter(|gate| progress.can_play(*gate)) {
        record.resume = wanted == Some(Do::Continue);
        #[cfg(target_arch = "wasm32")]
        {
            map.unreachable = !super::demand_assets::request_chapter(gate);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            request.0 = Some(gate);
            menu.0 = false;
        }
        (map.page, map.stage, map.asked) = (Page::Road, None, None);
        return;
    }
    match wanted {
        Some(Do::Look(gate)) => map.stage = Some(gate),
        Some(Do::March(gate)) if progress.can_play(gate) => map.asked = Some(gate),
        Some(Do::Keep) => (map.stage, map.asked) = (None, None),
        Some(Do::Turn(page)) => {
            #[cfg(target_arch = "wasm32")]
            super::demand_assets::release_chapter();
            menu.0 = true;
            map.page = page;
        }
        Some(Do::Train(what)) => {
            if progress.purchase(what)
                && let Err(error) = progress.persist()
            {
                warn!("The training is not saved: {error}");
            }
        }
        Some(Do::SaveAgain) => {
            if let Err(error) = progress.retry_save() {
                warn!("The progress is not saved: {error}");
            }
        }
        _ => {}
    }
}

/// The whole window. It stays while the pages of the road change on it.
#[derive(Component)]
struct Screen {
    report: bool,
}

/// The painting of a gate behind the page; a new one comes up over the old one.
#[derive(Component)]
struct Still {
    stage: usize,
    shape: Shape,
    born: f32,
    age: f32,
}

#[derive(Component)]
struct Content;

/// The page is laid again when any of this changes.
#[derive(PartialEq, Clone)]
struct Face {
    shown: Shown,
    stage: usize,
    /// the battle that waits, and the gate for which it would be given up
    waiting: Option<Head>,
    asked: Option<usize>,
    /// a battle could not be read
    lost: bool,
    shape: Shape,
    language: GameLanguage,
    keys: bool,
    progress: ([u8; 6], u32, u8, Option<String>),
    unreachable: bool,
    /// the numbers of the gates have arrived
    rules: bool,
}

#[expect(clippy::too_many_arguments, reason = "everything the pages speak of")]
fn lay(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<AssetServer>,
    menu: Res<CampaignMenu>,
    map: Res<Map>,
    session: Res<GameSession>,
    progress: Res<CampaignProgress>,
    record: Res<RunRecord>,
    (shape, scheme, language): (Res<Shape>, Res<ControlScheme>, Res<GameLanguage>),
    road: road::Sources,
    report: report::Sources,
    screens: Query<(Entity, &Screen)>,
    contents: Query<Entity, With<Content>>,
    stills: Query<&Still>,
    mut laid: Local<Option<Face>>,
) {
    let face = shown(&menu, &map, &session).map(|shown| Face {
        shown,
        stage: map.stage(&progress, record.head()),
        waiting: record.head().cloned(),
        asked: map.asked,
        lost: record.lost,
        shape: *shape,
        language: *language,
        keys: !scheme.touch() && !scheme.controller(),
        progress: (
            progress.upgrades,
            progress.currency,
            progress.unlocked,
            progress.last_error.clone(),
        ),
        unreachable: map.unreachable,
        rules: road.known(),
    });
    let report_shown = |face: &Face| face.shown == Shown::Report;
    let there = screens
        .iter()
        .next()
        .map(|(entity, screen)| (entity, screen.report));
    if *laid == face && there.is_some() == face.is_some() {
        return;
    }
    *laid = face.clone();
    let kept = face
        .as_ref()
        .and_then(|face| there.filter(|(_, report)| *report == report_shown(face)))
        .map(|(entity, _)| entity);
    for (screen, _) in &screens {
        if kept != Some(screen) {
            commands.entity(screen).despawn();
        }
    }
    let Some(face) = face else {
        return;
    };
    let screen = if let Some(screen) = kept {
        for content in &contents {
            commands.entity(content).despawn();
        }
        screen
    } else {
        let mut screen = commands.spawn((
            Screen {
                report: report_shown(&face),
            },
            Name::new("Campaign"),
            kit::veil(400),
        ));
        if !report_shown(&face) {
            screen.insert(BackgroundColor(GROUND));
        }
        screen.id()
    };
    let newest = stills.iter().max_by(|a, b| a.born.total_cmp(&b.born));
    if !report_shown(&face)
        && (kept.is_none()
            || newest.is_none_or(|still| (still.stage, still.shape) != (face.stage, face.shape)))
    {
        commands.entity(screen).with_children(|screen| {
            let upright = face.shape == Shape::Tall;
            let mut painting = screen.spawn((
                Still {
                    stage: face.stage,
                    shape: face.shape,
                    born: time.elapsed_secs(),
                    age: 0.0,
                },
                Cover {
                    // an upright phone shows half of it: the commander and those he waits for
                    focus: Vec2::new(face.shape.pick(0.5, 0.5, 0.64), 0.5),
                    drift: 0.05,
                },
                ImageNode::new(assets.load(still(face.stage)))
                    .with_color(Color::srgba(1.0, 1.0, 1.0, 0.0)),
                if upright {
                    kit::at(px(0), px(0), px(0), percent(100.0 - road::PAINTED))
                } else {
                    kit::filled()
                },
                Pickable::IGNORE,
            ));
            if upright {
                // it melts into the ground below it
                painting.with_child((
                    kit::filled(),
                    BackgroundGradient::from(LinearGradient::to_bottom(vec![
                        ColorStop::percent(GROUND.with_alpha(0.0), 62.0),
                        ColorStop::percent(GROUND, 97.0),
                    ])),
                    Pickable::IGNORE,
                ));
            }
        });
    }
    commands.entity(screen).with_children(|screen| {
        screen
            .spawn((
                Content,
                Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..kit::filled()
                },
                ZIndex(1),
            ))
            .with_children(|content| match face.shown {
                Shown::Page(Page::Road) if face.asked.is_some() => road::ask(content, &face),
                Shown::Page(Page::Road) => road::lay(content, &face, &road, &progress),
                Shown::Page(Page::Training) => training::lay(content, &face, &progress),
                Shown::Report => report::lay(content, &face, &report, &session, &progress),
            });
    });
}

/// A page over this one has the painting for itself.
fn step_aside(
    screens: Query<&GlobalZIndex, With<Screen>>,
    pages: Query<&GlobalZIndex, (With<kit::Veil>, Without<Screen>)>,
    mut contents: Query<&mut Visibility, With<Content>>,
) {
    let covered = screens
        .iter()
        .any(|screen| pages.iter().any(|page| page.0 > screen.0));
    for mut visibility in &mut contents {
        visibility.set_if_neq(if covered {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

/// A new painting comes up slowly, and what lies under it goes.
fn unveil(
    mut commands: Commands,
    time: Res<Time<Real>>,
    images: Res<Assets<Image>>,
    mut stills: Query<(Entity, &mut Still, &mut ImageNode)>,
) {
    /// seconds a painting takes to come up
    const RISE: f32 = 0.55;
    for (_, mut still, mut image) in &mut stills {
        if still.age < RISE && images.contains(&image.image) {
            still.age = (still.age + time.delta_secs()).min(RISE);
            image.color.set_alpha((still.age / RISE).powi(2));
        }
    }
    let top = stills
        .iter()
        .filter(|(_, still, _)| still.age >= RISE)
        .map(|(_, still, _)| still.born)
        .fold(f32::NEG_INFINITY, f32::max);
    for (entity, still, _) in &stills {
        if still.born < top {
            commands.entity(entity).despawn();
        }
    }
}

/// What he owns, how to get to the settings, and whatever went wrong, along the upper edge.
fn head(
    page: &mut ChildSpawnerCommands,
    face: &Face,
    left: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let (shape, language) = (face.shape, face.language);
    page.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..kit::at(
            px(shape.pick(40, 24, 16)),
            px(shape.pick(28, 18, 14)),
            px(shape.pick(24, 12, 16)),
            auto(),
        )
    })
    .with_children(|line| {
        left(line);
        line.spawn(kit::row(shape.pick(14.0, 10.0, 10.0)))
            .with_children(|right| {
                shards(
                    right,
                    language,
                    face.progress.1,
                    shape.pick(24.0, 19.0, 21.0),
                );
                super::settings::medal(right, language, shape.pick(46.0, 38.0, 44.0));
            });
    });
}

fn shards(parent: &mut ChildSpawnerCommands, language: GameLanguage, count: u32, size: f32) {
    parent
        .spawn((
            kit::row(8.0),
            Interaction::default(),
            kit::Hint::new(
                language.pick("Shards", "碎片"),
                language.pick(
                    "Every expedition brings some, a victory brings many. They pay for training.",
                    "每次远征都会获得，胜利时更多。用于永久强化。",
                ),
            ),
        ))
        .with_children(|purse| {
            kit::tile(purse, size * 1.5, "shard", Pickable::IGNORE);
            purse.spawn((
                kit::title(count.to_string(), size, kit::GOLD),
                kit::lifted(),
            ));
        });
}

/// Says so if something is wrong, and what can be done; `false` if all is well.
fn worry(page: &mut ChildSpawnerCommands, face: &Face, progress: &CampaignProgress) -> bool {
    let language = face.language;
    let text = if progress.can_retry_save() {
        language.pick(
            "The progress could not be saved. It is kept while the game stays open.",
            "进度未能保存。游戏开启期间不会丢失。",
        )
    } else if progress.last_error.is_some() {
        language.pick(
            "The saved progress could not be read. It is left as it is, and nothing of this session is saved.",
            "无法读取已保存的进度。原存档保持不变，本次游戏不会保存。",
        )
    } else if face.lost {
        language.pick(
            "The battle you left could not be read. It is gone; what the campaign has saved is not.",
            "上次未打完的战斗无法读取，已经清除；战役进度不受影响。",
        )
    } else if face.unreachable {
        language.pick(
            "This gate could not be downloaded. Load the page again.",
            "这座城关下载失败，请重新载入页面。",
        )
    } else {
        return false;
    };
    let line = Node {
        width: percent(100),
        ..kit::row(12.0)
    };
    page.spawn((line, Name::new("Campaign worry")))
        .with_children(|line| {
            let text = kit::prose(line, text, face.shape.pick(15.0, 14.0, 15.0), kit::RED);
            line.commands().entity(text).insert(kit::lifted());
            if progress.can_retry_save() {
                kit::button(
                    line,
                    Press::Plain,
                    language.pick("Save again", "重新保存"),
                    None,
                    Node::default(),
                    (Do::SaveAgain, Name::new("Campaign retry save")),
                );
            }
        });
    true
}

#[cfg(test)]
mod tests;
