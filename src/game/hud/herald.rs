//! What the battle announces: short words that pass by themselves, the life of a boss above, and
//! the life of the gate over the gate.
use super::super::{
    BossEnemy, CampaignRun, Enemy, GATE_POSITION, GATE_REBUILD_SECONDS,
    bosses::{BossRuntime, PARTS, Stand},
    encounter_bosses::{ADVENTURE_BOSSES, AdventureBossState, EncounterBoss},
    localization::{boss_name, chapter_name},
    stage::gate_state,
};
use super::*;
use bevy::transform::helper::TransformHelper;
use std::collections::VecDeque;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Herald>()
        .add_systems(Startup, set_up)
        .add_systems(Update, (watch, trials, cry, boss))
        .add_systems(
            PostUpdate,
            gate.after(bevy::camera::CameraUpdateSystems)
                .before(bevy::ui::UiSystems::Layout),
        );
}

struct Notice {
    title: String,
    text: String,
    colour: Color,
    age: f32,
    /// How large the first line is, as a multiple of the usual size.
    size: f32,
}

/// Words that wait to be said.
#[derive(Resource, Default)]
pub(crate) struct Herald(VecDeque<Notice>);

/// So long words stand.
const STAY: f32 = 2.3;
const FADE: f32 = 0.25;

impl Herald {
    pub(crate) fn say(&mut self, title: impl Into<String>, text: impl Into<String>, colour: Color) {
        // whoever is late says less
        self.0.truncate(2);
        self.0.push_back(Notice {
            title: title.into(),
            text: text.into(),
            colour,
            age: 0.0,
            size: 1.0,
        });
    }

    /// Somebody great comes: his name is written large, and nothing else is said before it.
    pub(crate) fn announce(
        &mut self,
        title: impl Into<String>,
        text: impl Into<String>,
        colour: Color,
    ) {
        self.0.clear();
        self.say(title, text, colour);
        self.0[0].size = 1.7;
    }

    /// Nothing else is said after it.
    pub(crate) fn last(
        &mut self,
        title: impl Into<String>,
        text: impl Into<String>,
        colour: Color,
    ) {
        self.0.clear();
        self.say(title, text, colour);
        self.0[0].size = 2.6;
    }
}

#[derive(Component)]
struct Ribbon;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Line {
    Title,
    Text,
}
#[derive(Component)]
struct BossBar;
#[derive(Component)]
struct BossName;
#[derive(Component)]
struct BossLife;
/// Where one part of a lord's life ends.
#[derive(Component)]
struct Notch;
#[derive(Component)]
struct GateBar;
/// Shows the life of the gate, over the gate and beside the commander.
#[derive(Component)]
pub(super) struct GateLife;
#[derive(Component)]
struct GateCount;
#[derive(Component)]
struct GateDigit;

fn set_up(mut commands: Commands) {
    commands
        .spawn((
            Ribbon,
            Name::new("Herald"),
            Frame::Ribbon,
            Node {
                position_type: PositionType::Absolute,
                justify_self: JustifySelf::Center,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(70), px(9)),
                ..kit::column(1.0)
            },
            Visibility::Hidden,
            GlobalZIndex(9),
            Pickable::IGNORE,
        ))
        .with_children(|ribbon| {
            ribbon.spawn((
                Line::Title,
                kit::title("", 25.0, kit::GOLD),
                TextLayout::new(Justify::Center, LineBreak::NoWrap),
            ));
            ribbon.spawn((
                Line::Text,
                words("", 15.0, kit::PAPER),
                TextLayout::new(Justify::Center, LineBreak::NoWrap),
            ));
        });
    commands
        .spawn((
            BossBar,
            Name::new("Boss"),
            Node {
                position_type: PositionType::Absolute,
                justify_self: JustifySelf::Center,
                align_items: AlignItems::Center,
                ..kit::column(1.0)
            },
            Visibility::Hidden,
            GlobalZIndex(9),
            Pickable::IGNORE,
        ))
        .with_children(|bar| {
            bar.spawn((BossName, kit::title("", 17.0, kit::PAPER), kit::lifted()));
            let life = kit::gauge(
                bar,
                Vec2::new(400.0, 16.0),
                Color::srgb(0.86, 0.30, 0.14),
                (BossLife, Pickable::IGNORE),
            );
            bar.commands().entity(life).with_children(|life| {
                for part in 1..PARTS {
                    life.spawn((
                        Notch,
                        Node {
                            width: px(2),
                            height: percent(100),
                            ..at(
                                percent(100.0 * f32::from(part) / f32::from(PARTS)),
                                auto(),
                                px(0),
                                auto(),
                            )
                        },
                        BackgroundColor(Color::srgba(0.04, 0.05, 0.08, 0.9)),
                        ZIndex(1),
                        Pickable::IGNORE,
                    ));
                }
            });
        });
    commands
        .spawn((
            GateBar,
            Name::new("Gate life"),
            at(px(0), auto(), px(0), auto()),
            Visibility::Hidden,
            GlobalZIndex(5),
            Pickable::IGNORE,
        ))
        .with_children(|bar| {
            kit::gauge(
                bar,
                Vec2::new(GATE_BAR, 13.0),
                Color::srgb(0.93, 0.66, 0.27),
                (GateLife, Pickable::IGNORE),
            );
        });
    commands
        .spawn((
            GateCount,
            Name::new("Gate countdown"),
            Frame::RoundBack,
            Node {
                width: px(GATE_RING),
                height: px(GATE_RING),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..at(px(0), auto(), px(0), auto())
            },
            Visibility::Hidden,
            GlobalZIndex(5),
            Pickable::IGNORE,
        ))
        .with_children(|ring| {
            ring.spawn((GateDigit, kit::title("", 40.0, kit::GOLD)));
            ring.spawn((Frame::RoundReady, kit::filled(), Pickable::IGNORE));
        });
}

/// Of a lord whom nothing hurts at the moment.
const STEEL: Color = Color::srgb(0.66, 0.80, 1.0);
const GATE_BAR: f32 = 118.0;
const GATE_RING: f32 = 76.0;

/// What was so a moment ago.
#[derive(Default)]
struct Before {
    wave: u32,
    bosses: usize,
    slain: u8,
    down: bool,
    breaking: bool,
    dead: bool,
    last: bool,
    /// it has been said what it means that a lord stands fast
    held: bool,
}

fn watch(
    language: Res<GameLanguage>,
    session: Res<GameSession>,
    vitals: Res<HeroVitals>,
    run: Option<Res<CampaignRun>>,
    bosses: Query<&BossEnemy, Without<EncounterBoss>>,
    lords: Query<(&BossEnemy, &Enemy, &Stand)>,
    mut before: Local<Before>,
    mut herald: ResMut<Herald>,
) {
    let pick = |en: &'static str, zh: &'static str| language.pick(en, zh);
    let mut now = Before {
        wave: session.wave,
        bosses: bosses.iter().count(),
        slain: session.bosses_defeated,
        down: session.core_hp <= 0.0,
        breaking: gate_state(&session) == 2,
        dead: !vitals.alive,
        last: session.save_active,
        held: before.held && !lords.is_empty(),
    };
    // a new expedition begins where the count of waves or bosses falls back
    if now.wave < before.wave || now.slain < before.slain {
        herald.0.clear();
        *before = now;
        return;
    }
    if session.paused || session.finished {
        return;
    }
    if now.wave != before.wave && !now.last {
        if now.wave == 1
            && let Some(run) = run
        {
            herald.say(
                chapter_name(*language, run.stage),
                pick("Hold out until the clock runs down", "坚守到倒计时结束"),
                kit::GOLD,
            );
        } else {
            let title = if language.is_chinese() {
                format!("第 {} 波", now.wave)
            } else {
                format!("Wave {}", now.wave)
            };
            herald.say(title, "", kit::GOLD);
        }
    }
    if now.bosses > before.bosses
        && let Some(boss) = bosses.iter().last()
    {
        herald.announce(
            boss_name(*language, usize::from(boss.index)),
            pick("comes up the road", "正沿大道而来"),
            kit::RED,
        );
    }
    if !now.held
        && let Some((lord, ..)) = lords.iter().find(|(_, enemy, stand)| stand.holds(enemy))
    {
        now.held = true;
        let name = boss_name(*language, usize::from(lord.index));
        herald.say(
            if language.is_chinese() {
                format!("{name}岿然不动")
            } else {
                format!("{name} stands fast")
            },
            pick(
                "Nothing hurts him for a moment: mind his blows",
                "此刻刀枪不入，先躲开他的攻击",
            ),
            kit::PAPER,
        );
    }
    if now.slain > before.slain {
        herald.say(
            boss_name(*language, usize::from(now.slain - 1)),
            pick("has fallen", "已被击败"),
            kit::GOLD,
        );
    }
    if now.breaking && !before.breaking && !before.down {
        herald.say(
            pick("The gate is breaking", "城门即将倒塌"),
            pick(
                "If it falls they carry off your gold",
                "一旦倒塌，敌人会劫走金币",
            ),
            kit::RED,
        );
    }
    if now.down != before.down {
        if now.down {
            let text = match (session.plundered, language.is_chinese()) {
                (0, _) => pick("It stands again in a moment", "片刻后重建").to_owned(),
                (gold, false) => format!("{gold} gold carried off"),
                (gold, true) => format!("{gold} 金币被劫走"),
            };
            herald.say(pick("The gate is down", "城门已倒塌"), text, kit::RED);
        } else {
            herald.say(
                pick("The gate stands again", "城门已重建"),
                pick("A fifth stronger than before", "耐久提高五分之一"),
                kit::GREEN,
            );
        }
    }
    if now.dead && !before.dead {
        let left = vitals.lives_remaining();
        let text = match (left, language.is_chinese()) {
            (0, _) => String::new(),
            (1, false) => "One life left".into(),
            (_, false) => format!("{left} lives left"),
            (_, true) => format!("剩余 {left} 条命"),
        };
        herald.say(pick("You have fallen", "你已倒下"), text, kit::RED);
    }
    if now.last && !before.last {
        herald.say(
            pick("The last minute", "最后一分钟"),
            pick("Hold out against the echo", "抵挡裂隙回响"),
            kit::RED,
        );
    }
    *before = now;
}

/// Won and lost challenges.
fn trials(
    language: Res<GameLanguage>,
    session: Res<GameSession>,
    encounters: Res<EncounterState>,
    tower: Res<TrialState>,
    treasure: Res<GoldChallengeState>,
    mut before: Local<[(u8, bool); 2]>,
    mut herald: ResMut<Herald>,
) {
    let now = [
        (tower.level, tower.active),
        (treasure.level, treasure.active),
    ];
    let was = std::mem::replace(&mut *before, now);
    if session.finished || session.save_active {
        return;
    }
    let zh = language.is_chinese();
    let [floor, level] = now.map(|now| now.0);
    if now[0].0 > was[0].0 {
        let title = if zh {
            format!("试炼塔第 {floor} 层已通过")
        } else {
            format!("Tower floor {floor} won")
        };
        let growth = tower
            .last_growth
            .map(|growth| growth.words(*language))
            .unwrap_or_default();
        herald.say(title, growth, kit::GREEN);
    } else if was[0].1 && !now[0].1 && now[0].0 == was[0].0 {
        herald.say(
            language.pick("The challenger has gone", "挑战者已离开"),
            language.pick("The tower waits for another try", "试炼塔等待你再次挑战"),
            kit::RED,
        );
    }
    if now[1].0 > was[1].0 {
        let won = GoldChallengeState {
            level: level - 1,
            ..default()
        };
        let gold = super::super::trial::gold_prize(&won, &encounters);
        let (title, text) = if zh {
            (
                format!("金币挑战第 {level} 级已通过"),
                format!("金币 +{gold}"),
            )
        } else {
            (format!("Gold trial {level} won"), format!("+{gold} gold"))
        };
        herald.say(title, text, kit::GREEN);
    } else if was[1].1 && !now[1].1 && now[1].0 == was[1].0 {
        herald.say(
            language.pick("The gold got away", "运金者逃脱了"),
            "",
            kit::RED,
        );
    }
}

fn cry(
    time: Res<Time<Real>>,
    shape: Res<Shape>,
    session: Res<GameSession>,
    boss: Query<&Visibility, (With<BossBar>, Without<Ribbon>)>,
    mut herald: ResMut<Herald>,
    mut ribbons: Query<
        (&mut Visibility, &mut Node, &mut ImageNode, &mut UiTransform),
        With<Ribbon>,
    >,
    mut lines: Query<(&Line, &mut Text, &mut TextColor, &mut TextFont, &mut Node), Without<Ribbon>>,
) {
    let Ok((mut visibility, mut node, mut image, mut transform)) = ribbons.single_mut() else {
        return;
    };
    let Some(notice) = herald.0.front_mut().filter(|_| !session.still()) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    notice.age += time.delta_secs().min(0.05);
    let stay = if notice.text.is_empty() {
        STAY * 0.7
    } else {
        STAY
    };
    let seen = (notice.age / FADE)
        .min((stay - notice.age) / FADE)
        .clamp(0.0, 1.0);
    visibility.set_if_neq(Visibility::Inherited);
    let below_boss = boss.iter().any(|seen| *seen != Visibility::Hidden);
    let lower = if below_boss { 46.0 } else { 0.0 } + (notice.size - 1.0) * 24.0;
    let top = px(shape.pick(86.0, 54.0, 66.0) + lower);
    let great = 1.0 + (notice.size - 1.0) * shape.pick(1.0, 0.45, 0.2);
    // the rules of its picture lie at a seventh of its height: the words stay between them
    let tall = 30.0 * great + if notice.text.is_empty() { 0.0 } else { 19.0 };
    let padding = UiRect::axes(px(70), px((tall * 0.2 + 5.0).round()));
    if node.top != top || node.padding != padding {
        node.top = top;
        node.padding = padding;
    }
    image.color = Color::WHITE.with_alpha(seen * 0.92);
    let late = (1.0 - (notice.age / FADE).min(1.0)).powi(2);
    transform.set_if_neq(UiTransform::from_translation(Val2::px(0.0, -14.0 * late)));
    for (line, mut text, mut colour, mut font, mut node) in &mut lines {
        let (words, shade, size) = match line {
            Line::Title => (&notice.title, notice.colour, 25.0 * great),
            Line::Text => (&notice.text, kit::PAPER, 15.0),
        };
        if font.font_size != FontSize::Px(size) {
            font.font_size = FontSize::Px(size);
        }
        if text.0 != *words {
            text.0.clone_from(words);
        }
        colour.set_if_neq(TextColor(shade.with_alpha(seen)));
        let display = if words.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
    }
    if notice.age >= stay {
        herald.0.pop_front();
    }
}

fn boss(
    language: Res<GameLanguage>,
    session: Res<GameSession>,
    shape: Res<Shape>,
    runtime: Res<BossRuntime>,
    camps: Option<Res<AdventureBossState>>,
    bosses: Query<(
        Entity,
        &BossEnemy,
        &Enemy,
        Option<&Stand>,
        Option<&EncounterBoss>,
    )>,
    mut bars: Query<(&mut Visibility, &mut Node), With<BossBar>>,
    mut notches: Query<&mut Visibility, (With<Notch>, Without<BossBar>)>,
    mut names: Query<(&mut Text, &mut TextColor), With<BossName>>,
    mut lives: Query<(&mut Gauge, &mut Node), (With<BossLife>, Without<BossBar>)>,
    time: Res<Time<Real>>,
    mut entered: Local<Option<(Entity, f32)>>,
) {
    let (Ok((mut visibility, mut node)), Ok((mut name, mut colour)), Ok((mut life, mut bar))) =
        (bars.single_mut(), names.single_mut(), lives.single_mut())
    else {
        return;
    };
    let boss = bosses
        .iter()
        .filter(|(_, _, enemy, ..)| enemy.hp > 0.0 && !session.finished)
        // the lord of the wave goes before the leader of a camp
        .min_by_key(|(.., camp)| camp.is_some());
    if session.still() {
        // a page is open, and its title stands where the bar would be
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    let Some((entity, boss, enemy, stand, camp)) = boss else {
        visibility.set_if_neq(Visibility::Hidden);
        *entered = None;
        return;
    };
    // first his name alone
    let since = match &mut *entered {
        Some((who, since)) if *who == entity => {
            *since += time.delta_secs();
            *since
        }
        _ => {
            *entered = Some((entity, 0.0));
            0.0
        }
    };
    if camp.is_none() && since < STAY {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    let top = px(shape.pick(74.0, 50.0, 60.0));
    if node.top != top {
        node.top = top;
    }
    let width = px(shape.pick(400.0, 260.0, 280.0));
    if bar.width != width {
        bar.width = width;
    }
    let mut words = match camp {
        Some(camp) => {
            let leader = &ADVENTURE_BOSSES[usize::from(camp.index)];
            language.pick(leader.name_en, leader.name_zh).to_string()
        }
        None => boss_name(*language, usize::from(boss.index)),
    };
    if camp.is_some()
        && let Some(camps) = &camps
    {
        words.push_str(&format!("  {}", tell::minutes(camps.remaining_secs)));
    }
    let holds = stand.is_some_and(|stand| stand.holds(enemy));
    if holds {
        words.push_str(language.pick(" stands fast", "岿然不动"));
    }
    if name.0 != words {
        name.0 = words;
    }
    for mut notch in &mut notches {
        notch.set_if_neq(if stand.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    colour.set_if_neq(TextColor(if holds {
        STEEL
    } else if runtime.is_enraged(entity) {
        kit::RED
    } else {
        kit::PAPER
    }));
    let left = enemy.hp / enemy.max_hp.max(1.0);
    if life.value != left {
        life.value = left;
    }
}

/// Over the gate, as long as it matters: after a blow, while it is weak, and while it is down.
fn gate(
    time: Res<Time>,
    session: Res<GameSession>,
    scale: Res<UiScale>,
    cameras: Query<(Entity, &Camera), With<super::super::BattleCamera>>,
    places: TransformHelper,
    mut bars: Query<(&mut Visibility, &mut Node), (With<GateBar>, Without<GateCount>)>,
    mut lives: Query<&mut Gauge, With<GateLife>>,
    mut rings: Query<(&mut Visibility, &mut Node), (With<GateCount>, Without<GateBar>)>,
    mut digits: Query<&mut Text, With<GateDigit>>,
    mut last: Local<(f32, f32)>,
) {
    let (Ok((mut bar, mut bar_node)), Ok((mut ring, mut ring_node))) =
        (bars.single_mut(), rings.single_mut())
    else {
        return;
    };
    let whole = session.core_max_hp.max(1.0);
    let left = (session.core_hp / whole).clamp(0.0, 1.0);
    if left < last.0 - 0.0001 {
        last.1 = 4.0;
    }
    last.0 = left;
    last.1 -= time.delta_secs();
    let down = session.core_hp <= 0.0;
    let on_screen = cameras.single().ok().and_then(|(entity, camera)| {
        let place = places.compute_global_transform(entity).ok()?;
        camera
            .world_to_viewport(&place, GATE_POSITION + Vec3::Y * 3.4)
            .ok()
            .map(|at| at / scale.0)
    });
    let show = |yes: bool| {
        if yes && on_screen.is_some() && !session.finished {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    bar.set_if_neq(show(!down && (last.1 > 0.0 || left < 0.5)));
    ring.set_if_neq(show(down));
    let Some(spot) = on_screen else {
        return;
    };
    let put = |node: &mut Mut<Node>, size: Vec2| {
        let (left, top) = (px(spot.x - size.x * 0.5), px(spot.y - size.y * 0.5));
        if node.left != left || node.top != top {
            (node.left, node.top) = (left, top);
        }
    };
    put(&mut bar_node, Vec2::new(GATE_BAR, 13.0));
    put(&mut ring_node, Vec2::splat(GATE_RING));
    for mut life in &mut lives {
        if life.value != left {
            life.value = left;
        }
    }
    let count = countdown(&session);
    for mut digit in &mut digits {
        if digit.0 != count {
            digit.0.clone_from(&count);
        }
    }
}

fn countdown(session: &GameSession) -> String {
    let left = if session.gate_revive_remaining > 0.0 {
        session.gate_revive_remaining
    } else {
        GATE_REBUILD_SECONDS
    };
    left.ceil().clamp(1.0, GATE_REBUILD_SECONDS).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gate_counts_four_steps() {
        let mut session = GameSession {
            core_hp: 0.0,
            ..default()
        };
        for (left, expected) in [(0.0, "4"), (3.01, "4"), (3.0, "3"), (2.0, "2"), (0.01, "1")] {
            session.gate_revive_remaining = left;
            assert_eq!(countdown(&session), expected);
        }
    }

    #[test]
    fn only_three_notices_wait_and_the_oldest_comes_first() {
        let mut herald = Herald::default();
        for title in ["a", "b", "c", "d"] {
            herald.say(title, "", Color::WHITE);
        }
        let titles: Vec<_> = herald
            .0
            .iter()
            .map(|notice| notice.title.as_str())
            .collect();
        assert_eq!(titles, ["a", "b", "d"]);
    }

    #[test]
    fn the_largest_words_fit_into_every_window() {
        for window in kit::bench::WINDOWS {
            let mut app = kit::bench::app(window, GameLanguage::English);
            app.init_resource::<GameSession>()
                .init_resource::<Herald>()
                .add_systems(Startup, set_up)
                .add_systems(Update, cry);
            kit::bench::settle(&mut app);
            app.world_mut().resource_mut::<Herald>().last(
                "The expedition is over",
                "The last life is spent",
                kit::RED,
            );
            kit::bench::check(&mut app, "Herald");
            let world = app.world_mut();
            let mut lines = world.query_filtered::<&ComputedNode, With<Line>>();
            for line in lines.iter(world) {
                assert!(line.size.x < window.x * 0.92, "{window}: {}", line.size);
            }
        }
    }

    fn field() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<GameLanguage>()
            .init_resource::<GameSession>()
            .init_resource::<HeroVitals>()
            .init_resource::<Herald>()
            .add_systems(Update, watch);
        app.world_mut().resource_mut::<GameSession>().wave = 1;
        app.update();
        app.world_mut().resource_mut::<Herald>().0.clear();
        app
    }

    fn said(app: &App) -> Vec<String> {
        let herald = app.world().resource::<Herald>();
        herald.0.iter().map(|notice| notice.title.clone()).collect()
    }

    #[test]
    fn a_new_wave_and_a_fallen_gate_are_announced_once() {
        let mut app = field();
        app.world_mut().resource_mut::<GameSession>().wave = 2;
        app.update();
        app.update();
        assert_eq!(said(&app), ["Wave 2"]);
        app.world_mut().resource_mut::<GameSession>().core_hp = 0.0;
        app.update();
        app.update();
        assert_eq!(said(&app), ["Wave 2", "The gate is down"]);
    }

    #[test]
    fn a_new_expedition_forgets_the_old_words() {
        let mut app = field();
        app.world_mut().resource_mut::<GameSession>().wave = 9;
        app.update();
        app.world_mut().insert_resource(GameSession::default());
        app.update();
        assert!(said(&app).is_empty());
    }
}
