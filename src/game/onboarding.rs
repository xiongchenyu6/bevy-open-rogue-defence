//! What a newcomer has to know. The first battles teach themselves: small lessons wait for their
//! moment, lie beside the fight without stopping it, and end when the player does what they say.
//! "How to play" opens one page with the keys and the rules.
use super::{
    AdventureBossState, CampaignMenu, ControlScheme, DodgeState, GameLanguage, GameSession,
    HeroVitals, MoveIntent, SelectedHero,
    encounters::EncounterState,
    kit::{self, Arrive, Back, Frame, Press, Shape, Tap},
    market::{MarketEffects, MarketState},
    progression::{BondEconomy, SkillEconomy, bond_cost, skill_cost},
};
use crate::preferences;
use bevy::{ecs::system::SystemParam, prelude::*};

/// Something to learn, in the order of its urgency.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lesson {
    Life,
    Gate,
    Walk,
    Dodge,
    Skill,
    Bond,
    Market,
    Lair,
}

/// What the player steers with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    Keys,
    Fingers,
    Pad,
}

impl Way {
    fn of(scheme: &ControlScheme) -> Self {
        if scheme.touch() {
            Self::Fingers
        } else if scheme.controller() {
            Self::Pad
        } else {
            Self::Keys
        }
    }

    fn pick<T>(self, keys: T, fingers: T, pad: T) -> T {
        match self {
            Self::Keys => keys,
            Self::Fingers => fingers,
            Self::Pad => pad,
        }
    }
}

/// A lesson nobody follows goes away by itself.
const PATIENCE: f32 = 40.0;
/// What has just happened is explained for so long.
const EXPLAINED: f32 = 8.0;
/// A lesson that was followed says so before it goes.
const PRAISE: f32 = 1.1;
/// Quiet between two lessons.
const REST: f32 = 1.5;
/// So long he has to walk until he can.
const WALKED: f32 = 0.7;

impl Lesson {
    const ALL: [Self; 8] = [
        Self::Life,
        Self::Gate,
        Self::Walk,
        Self::Dodge,
        Self::Skill,
        Self::Bond,
        Self::Market,
        Self::Lair,
    ];

    fn bit(self) -> u8 {
        1 << self as u8
    }

    /// It speaks of what has just happened and there is nothing to do.
    fn news(self) -> bool {
        matches!(self, Self::Life | Self::Gate)
    }

    fn picture(self) -> &'static str {
        match self {
            Self::Life => "life",
            Self::Gate => "iron_bulwark",
            Self::Walk => "journey_agility",
            Self::Dodge => "dodge",
            Self::Skill => "learn",
            Self::Bond => "bond",
            Self::Market => "market",
            Self::Lair => "elite_hunt",
        }
    }

    fn title(self, language: GameLanguage) -> &'static str {
        match self {
            Self::Life => language.pick("You will be back", "你会归来"),
            Self::Gate => language.pick("The gate has fallen", "城门倒塌"),
            Self::Walk => language.pick("Walk", "移动"),
            Self::Dodge => language.pick("Dodge", "闪避"),
            Self::Skill => language.pick("Learn a skill", "学习技能"),
            Self::Bond => language.pick("Draw a bond", "抽取羁绊"),
            Self::Market => language.pick("The black market is open", "黑市开张"),
            Self::Lair => language.pick("Something has woken up", "有东西醒了"),
        }
    }

    fn text(self, language: GameLanguage, way: Way) -> &'static str {
        match self {
            Self::Life => language.pick(
                "In a moment you stand at the gate again. The third death ends the expedition.",
                "片刻后你会在城门处归来。第三次倒下，远征就此结束。",
            ),
            Self::Gate => language.pick(
                "A fifth of your gold is gone. It rises again, a fifth stronger; until then everybody turns on you.",
                "五分之一的金币已被劫走。重建后耐久提高五分之一；在此之前，敌人都会扑向你。",
            ),
            Self::Walk => way.pick(
                language.pick(
                    "W A S D or the arrow keys. Attacks happen by themselves.",
                    "用 W A S D 或方向键。攻击会自动进行。",
                ),
                language.pick(
                    "Drag a thumb anywhere on the left half of the screen. Attacks happen by themselves.",
                    "拇指在屏幕左半边任意位置拖动。攻击会自动进行。",
                ),
                language.pick(
                    "The left stick. Attacks happen by themselves.",
                    "用左摇杆。攻击会自动进行。",
                ),
            ),
            Self::Dodge => way.pick(
                language.pick(
                    "Space: a dash in which nothing hurts. Red marks show where a blow will land.",
                    "空格键冲刺，期间不受伤害。红色标记是攻击将要落下的地方。",
                ),
                language.pick(
                    "The winged boot: a dash in which nothing hurts. Red marks show where a blow will land.",
                    "点飞靴冲刺，期间不受伤害。红色标记是攻击将要落下的地方。",
                ),
                language.pick(
                    "A: a dash in which nothing hurts. Red marks show where a blow will land.",
                    "按 A 冲刺，期间不受伤害。红色标记是攻击将要落下的地方。",
                ),
            ),
            Self::Skill => way.pick(
                language.pick("Gold teaches skills: press G.", "金币用来学习技能：按 G。"),
                language.pick("Gold teaches skills: tap the book.", "金币用来学习技能：点书本。"),
                language.pick(
                    "Gold teaches skills: B reaches the buttons, A presses them.",
                    "金币用来学习技能：按 B 切到按钮，按 A 确认。",
                ),
            ),
            Self::Bond => way.pick(
                language.pick(
                    "Wood draws bonds: press F. Cards of one bond strengthen each other.",
                    "木材用来抽取羁绊：按 F。同一羁绊的卡牌互相增强。",
                ),
                language.pick(
                    "Wood draws bonds: tap the rings. Cards of one bond strengthen each other.",
                    "木材用来抽取羁绊：点圆环。同一羁绊的卡牌互相增强。",
                ),
                language.pick(
                    "Wood draws bonds: B, then the rings. Cards of one bond strengthen each other.",
                    "木材用来抽取羁绊：按 B 选圆环。同一羁绊的卡牌互相增强。",
                ),
            ),
            Self::Market => way.pick(
                language.pick(
                    "The skulls of the fallen buy equipment: press B.",
                    "用击杀所得的骷髅换取装备：按 B。",
                ),
                language.pick(
                    "The skulls of the fallen buy equipment: tap the sack.",
                    "用击杀所得的骷髅换取装备：点货袋。",
                ),
                language.pick(
                    "The skulls of the fallen buy equipment: B, then the sack.",
                    "用击杀所得的骷髅换取装备：按 B 选货袋。",
                ),
            ),
            Self::Lair => way.pick(
                language.pick(
                    "Its lair beyond the wall glows. Click on the leader to see what a fight would bring.",
                    "墙外的巢穴亮了起来。点击首领，看看挑战能得到什么。",
                ),
                language.pick(
                    "Its lair beyond the wall glows. Tap the leader to see what a fight would bring.",
                    "墙外的巢穴亮了起来。点一下首领，看看挑战能得到什么。",
                ),
                language.pick(
                    "Its lair beyond the wall glows. B, then the leader: see what a fight would bring.",
                    "墙外的巢穴亮了起来。按 B 选中首领，看看挑战能得到什么。",
                ),
            ),
        }
    }
}

struct Now {
    lesson: Lesson,
    age: f32,
    /// seconds since it was followed
    followed: Option<f32>,
}

#[derive(Resource)]
pub struct OnboardingState {
    /// One bit for every lesson that was given.
    pub known: u8,
    /// The page with the keys and the rules is open.
    pub guide: bool,
    now: Option<Now>,
    rest: f32,
    walked: f32,
    /// whether the battle stood still before the page was opened
    held: Option<bool>,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            known: preferences::load_lessons(),
            guide: false,
            now: None,
            rest: REST,
            walked: 0.0,
            held: None,
        }
    }
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OnboardingInputSet;

pub struct OnboardingPlugin;

impl Plugin for OnboardingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OnboardingState>()
            .add_systems(
                PreUpdate,
                listen
                    .in_set(OnboardingInputSet)
                    .after(super::SettingsInputSet)
                    .after(kit::Taps),
            )
            .add_systems(
                PostUpdate,
                (teach, lay, open_guide).chain().before(kit::Look),
            );
    }
}

pub(crate) fn reset_run(world: &mut World) {
    if let Some(mut state) = world.get_resource_mut::<OnboardingState>() {
        *state = OnboardingState {
            known: state.known,
            ..default()
        };
    }
}

/// Everything a lesson waits for.
#[derive(SystemParam)]
struct Moment<'w> {
    session: Res<'w, GameSession>,
    menu: Res<'w, CampaignMenu>,
    hero: Res<'w, SelectedHero>,
    vitals: Res<'w, HeroVitals>,
    dodge: Res<'w, DodgeState>,
    skills: Res<'w, SkillEconomy>,
    bonds: Res<'w, BondEconomy>,
    encounters: Res<'w, EncounterState>,
    market: Res<'w, MarketState>,
    effects: Res<'w, MarketEffects>,
    lairs: Res<'w, AdventureBossState>,
}

impl Moment<'_> {
    fn fighting(&self) -> bool {
        self.hero.locked && !self.menu.0 && !self.session.paused && !self.session.finished
    }

    fn due(&self, lesson: Lesson, known: u8) -> bool {
        let session = &self.session;
        match lesson {
            Lesson::Life => !self.vitals.alive && self.vitals.lives_remaining() > 0,
            Lesson::Gate => session.gate_revive_remaining > 0.0,
            Lesson::Walk => true,
            // when something has hit him for the first time
            Lesson::Dodge => {
                known & Lesson::Walk.bit() != 0
                    && self.vitals.health < self.vitals.max_health * 0.98
            }
            Lesson::Skill => session.skill_points == 0 && session.gold >= skill_cost(&self.skills),
            Lesson::Bond => {
                self.bonds.free() || session.wood >= bond_cost(session, &self.encounters)
            }
            Lesson::Market => {
                self.market.closed_for(session) <= 0.0
                    && self
                        .market
                        .cheapest(&self.effects)
                        .is_some_and(|price| session.kills >= price)
            }
            Lesson::Lair => {
                self.lairs.unlocked & !self.lairs.resolved != 0 && self.lairs.active.is_none()
            }
        }
    }

    fn followed(&self, lesson: Lesson, walked: f32) -> bool {
        match lesson {
            Lesson::Life | Lesson::Gate => false,
            Lesson::Walk => walked >= WALKED,
            Lesson::Dodge => !self.dodge.ready(),
            // the first ones are put before him without his doing
            Lesson::Skill => self.skills.paid_draws > 0,
            Lesson::Bond => self.session.bond_draws > 0,
            Lesson::Market => self.market.open(),
            Lesson::Lair => self.lairs.pending.is_some(),
        }
    }
}

fn teach(
    time: Res<Time<Real>>,
    moment: Moment,
    walk: Res<MoveIntent>,
    mut state: ResMut<OnboardingState>,
) {
    let state = state.bypass_change_detection();
    let before = state.known;
    if before == u8::MAX && state.now.is_none() {
        return;
    }
    // whoever does something before it is asked of him has no need of the lesson
    for lesson in Lesson::ALL {
        if moment.hero.locked && moment.followed(lesson, state.walked) {
            state.known |= lesson.bit();
            if let Some(now) = state.now.as_mut().filter(|now| now.lesson == lesson) {
                now.followed.get_or_insert(0.0);
            }
        }
    }
    if moment.fighting() {
        let dt = time.delta_secs().min(0.1);
        if walk.0 != Vec2::ZERO {
            state.walked += dt;
        }
        if let Some(now) = &mut state.now {
            now.age += dt;
            let over = match &mut now.followed {
                Some(since) => {
                    *since += dt;
                    *since > PRAISE
                }
                None if now.lesson.news() => now.age > EXPLAINED,
                None => now.age > PATIENCE,
            };
            if over {
                state.known |= now.lesson.bit();
                state.now = None;
                state.rest = REST;
            }
        }
        state.rest -= dt;
        let next = Lesson::ALL
            .into_iter()
            .find(|lesson| state.known & lesson.bit() == 0 && moment.due(*lesson, state.known));
        if let Some(lesson) = next
            && match &state.now {
                // what has just happened does not wait
                Some(now) => lesson.news() && !now.lesson.news(),
                None => lesson.news() || state.rest <= 0.0,
            }
        {
            state.now = Some(Now {
                lesson,
                age: 0.0,
                followed: None,
            });
        }
    }
    if state.known != before
        && let Err(error) = preferences::save_lessons(state.known)
    {
        warn!("the lessons that were given could not be saved: {error}");
    }
}

#[derive(Component)]
struct Plate;

/// What the plate shows; it is laid again when any of this changes.
#[derive(Clone, Copy, PartialEq)]
struct Face {
    lesson: Lesson,
    followed: bool,
    way: Way,
    shape: Shape,
    language: GameLanguage,
}

fn lay(
    mut commands: Commands,
    state: Res<OnboardingState>,
    session: Res<GameSession>,
    shape: Res<Shape>,
    language: Res<GameLanguage>,
    scheme: Res<ControlScheme>,
    pages: Query<(), With<kit::Veil>>,
    plates: Query<Entity, With<Plate>>,
    mut laid: Local<Option<Face>>,
) {
    let face = state
        .now
        .as_ref()
        .filter(|_| pages.is_empty() && !session.finished)
        .map(|now| Face {
            lesson: now.lesson,
            followed: now.followed.is_some(),
            way: Way::of(&scheme),
            shape: *shape,
            language: *language,
        });
    if *laid == face {
        return;
    }
    for plate in &plates {
        commands.entity(plate).despawn();
    }
    let same = laid.is_some_and(|laid| face.is_some_and(|face| face.lesson == laid.lesson));
    *laid = face;
    let Some(face) = face else {
        return;
    };
    let (shape, language, lesson) = (face.shape, face.language, face.lesson);
    let below = shape.pick(px(112), px(58), percent(41));
    commands
        .spawn((
            Plate,
            Name::new("Lesson"),
            Node {
                justify_content: JustifyContent::Center,
                ..kit::at(px(0), px(0), auto(), below)
            },
            GlobalZIndex(11),
            Pickable::IGNORE,
        ))
        .with_children(|line| {
            let mut plate = line.spawn((
                Frame::Tooltip,
                Node {
                    max_width: shape.pick(px(520), px(400), percent(94)),
                    padding: Frame::Tooltip
                        .room(shape.pick(9.0, 6.0, 7.0), shape.pick(6.0, 4.0, 5.0)),
                    ..kit::row(12.0)
                },
                Pickable::IGNORE,
            ));
            if !same {
                plate.insert(Arrive::after(0.0));
            }
            plate.with_children(|plate| {
                let tile = kit::tile(
                    plate,
                    shape.pick(52.0, 40.0, 46.0),
                    lesson.picture(),
                    Pickable::IGNORE,
                );
                if face.followed {
                    plate.commands().entity(tile).insert(kit::Lit);
                }
                plate
                    .spawn(Node {
                        flex_shrink: 1.0,
                        ..kit::column(1.0)
                    })
                    .with_children(|text| {
                        let title = lesson.title(language);
                        text.spawn(kit::title(
                            title,
                            shape.pick(19.0, 15.0, 17.0),
                            if face.followed { kit::GREEN } else { kit::GOLD },
                        ));
                        kit::prose(
                            text,
                            lesson.text(language, face.way),
                            shape.pick(15.5, 13.0, 14.5),
                            kit::PAPER,
                        );
                    });
            });
        });
}

/// The rules of an expedition, each with its picture.
pub(super) fn rules(language: GameLanguage) -> [(&'static str, &'static str); 7] {
    [
        (
            "attack",
            language.pick(
                "Attacks happen by themselves. Where you stand is up to you.",
                "攻击会自动进行，站在哪里由你决定。",
            ),
        ),
        (
            "gold",
            language.pick(
                "Gold teaches skills, wood draws bonds, skulls buy equipment.",
                "金币学技能，木材抽羁绊，骷髅换装备。",
            ),
        ),
        (
            "iron_bulwark",
            language.pick(
                "A fallen gate costs a fifth of your gold. After 4 seconds it rises again, a fifth stronger. Until then everybody turns on you.",
                "城门倒塌会损失五分之一的金币。4 秒后它自行重建，耐久提高五分之一。在此之前，敌人都会扑向你。",
            ),
        ),
        (
            "life",
            language.pick(
                "You have 3 lives. The last one ends the expedition.",
                "你有 3 条命，全部耗尽则远征失败。",
            ),
        ),
        (
            "elite_hunt",
            language.pick(
                "The leaders beyond the wall wake up one by one. Beat one and its relic is yours.",
                "墙外巢穴中的首领会逐一醒来。击败它们，夺取遗物。",
            ),
        ),
        (
            "skull",
            language.pick(
                "5 bosses come. After the last one hold out for 1 more minute.",
                "共有 5 名首领来袭。击败最后一名后，再坚守 1 分钟。",
            ),
        ),
        (
            "shard",
            language.pick(
                "Every expedition brings shards. They pay for training that stays.",
                "每次远征都带回碎片，用于永久强化。",
            ),
        ),
    ]
}

/// What is pressed or tapped, and what it does.
fn controls(language: GameLanguage, way: Way) -> Vec<(&'static str, &'static str)> {
    let pick = |en, zh| language.pick(en, zh);
    match way {
        Way::Keys => vec![
            ("W A S D", pick("walk", "移动")),
            (pick("Space", "空格"), pick("dodge", "闪避")),
            ("G", pick("learn a skill", "学习技能")),
            ("F", pick("draw a bond", "抽取羁绊")),
            ("B", pick("black market", "黑市")),
            ("Q  R", pick("tower trial, gold trial", "试炼塔、金币挑战")),
            ("E", pick("encounter", "奇遇")),
            (
                "C  H  I",
                pick("attributes, bonds, equipment", "属性、羁绊、装备"),
            ),
            ("1 – 7", pick("take a card", "选取卡牌")),
            ("T", pick("battle speed", "战斗速度")),
            ("Esc", pick("pause", "暂停")),
        ],
        Way::Fingers => vec![
            (
                "journey_agility",
                pick(
                    "Drag a thumb over the left half to walk.",
                    "拇指在左半边拖动即可移动。",
                ),
            ),
            ("dodge", pick("The winged boot dodges.", "飞靴用来闪避。")),
            (
                "learn",
                pick(
                    "Tap a card to pick it up, again to take it.",
                    "点一下拿起卡牌，再点一下选取。",
                ),
            ),
            (
                "elite_hunt",
                pick(
                    "Tap a leader in its lair to challenge it.",
                    "点击巢穴中的首领发起挑战。",
                ),
            ),
            (
                "insight",
                pick(
                    "Long-press any icon to read what it is.",
                    "长按任何图标，查看它的说明。",
                ),
            ),
        ],
        Way::Pad => vec![
            (pick("Stick", "左摇杆"), pick("walk", "移动")),
            ("A", pick("dodge, press", "闪避、确认")),
            ("B", pick("to the buttons and back", "切到按钮或返回")),
            ("LB  RB", pick("battle speed", "战斗速度")),
            ("Start", pick("pause", "暂停")),
        ],
    }
}

#[derive(Component)]
struct Guide;

fn listen(
    mut state: ResMut<OnboardingState>,
    mut session: ResMut<GameSession>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    buttons: Query<&Tap, With<Guide>>,
) {
    if !state.guide {
        return;
    }
    if state.held.is_none() {
        state.held = Some(session.paused);
    }
    session.paused = true;
    let done = keys.any_just_pressed([KeyCode::Escape, KeyCode::Enter, KeyCode::Space])
        || buttons.iter().any(|tap| tap.0);
    // the page takes every key, so that none of them does something behind it
    keys.clear();
    if done {
        state.guide = false;
        session.paused = state.held.take().unwrap_or(false);
    }
}

fn open_guide(
    mut commands: Commands,
    state: Res<OnboardingState>,
    shape: Res<Shape>,
    language: Res<GameLanguage>,
    scheme: Res<ControlScheme>,
    mut laid: Local<Option<(Entity, Shape, GameLanguage, Way)>>,
) {
    let face = (*shape, *language, Way::of(&scheme));
    if let Some((page, ..)) = *laid
        && (!state.guide || *laid != Some((page, face.0, face.1, face.2)))
    {
        commands.entity(page).despawn();
        *laid = None;
    }
    if !state.guide || laid.is_some() {
        return;
    }
    let (shape, language, way) = face;
    let rules = rules(language);
    let page = commands
        .spawn((Name::new("Guide"), kit::veil(900)))
        .with_children(|page| {
            page.spawn((
                kit::title(
                    language.pick("How to play", "玩法说明"),
                    shape.pick(34.0, 21.0, 27.0),
                    kit::GOLD,
                ),
                kit::lifted(),
            ));
            page.spawn((
                Frame::Panel,
                Node {
                    width: shape.pick(px(980), percent(96), percent(95)),
                    max_height: percent(shape.pick(78, 72, 80)),
                    margin: UiRect::vertical(px(shape.pick(14, 6, 10))),
                    padding: Frame::Panel
                        .room(shape.pick(23.0, 9.0, 7.0), shape.pick(15.0, 4.0, 7.0)),
                    ..default()
                },
            ))
            .with_children(|plate| {
                plate
                    .spawn((
                        kit::Scroll::default(),
                        Node {
                            width: percent(100),
                            column_gap: px(shape.pick(40, 24, 0)),
                            row_gap: px(16),
                            flex_direction: if shape == Shape::Tall {
                                FlexDirection::Column
                            } else {
                                FlexDirection::Row
                            },
                            overflow: Overflow::scroll_y(),
                            ..default()
                        },
                    ))
                    .with_children(|panel| {
                        let size = shape.pick(16.5, 13.0, 15.0);
                        let left = shape.pick(px(330), px(270), percent(100));
                        // both columns are equally long where the first one has pictures too;
                        // elsewhere the shorter one stretches
                        let (hands, rest) = rules.split_at(usize::from(way == Way::Fingers));
                        let justify_content = JustifyContent::SpaceBetween;
                        panel
                            .spawn(Node {
                                width: left,
                                flex_shrink: 0.0,
                                justify_content,
                                ..kit::column(shape.pick(11.0, 6.0, 9.0))
                            })
                            .with_children(|list| {
                                for (what, does) in controls(language, way) {
                                    if way == Way::Fingers {
                                        rule(list, what, does, size);
                                    } else {
                                        key(list, what, does, size);
                                    }
                                }
                                for (picture, text) in hands {
                                    rule(list, picture, text, size);
                                }
                            });
                        panel
                            .spawn(Node {
                                flex_basis: if shape == Shape::Tall { auto() } else { px(0) },
                                flex_grow: 1.0,
                                justify_content,
                                ..kit::column(shape.pick(12.0, 7.0, 10.0))
                            })
                            .with_children(|list| {
                                for (picture, text) in rest {
                                    rule(list, picture, text, size);
                                }
                            });
                    });
            });
            kit::button(
                page,
                Press::Gold,
                language.pick("Back", "返回"),
                None,
                Node {
                    min_width: px(170),
                    min_height: px(shape.pick(46, 40, 48)),
                    ..default()
                },
                (Guide, Back, Name::new("Guide back")),
            );
        })
        .id();
    *laid = Some((page, shape, language, way));
}

/// A picture and what it stands for.
fn rule(list: &mut ChildSpawnerCommands, picture: &'static str, text: &str, size: f32) {
    let line = Node {
        width: percent(100),
        ..kit::row(12.0)
    };
    list.spawn(line).with_children(|line| {
        kit::tile(line, size * 2.5, picture, Pickable::IGNORE);
        line.spawn(Node {
            flex_basis: px(0),
            flex_grow: 1.0,
            ..kit::column(0.0)
        })
        .with_children(|words| {
            kit::prose(words, text, size, kit::PAPER);
        });
    });
}

/// A key and what it does.
fn key(list: &mut ChildSpawnerCommands, name: &str, does: &str, size: f32) {
    list.spawn(kit::row(14.0)).with_children(|line| {
        line.spawn((
            Frame::Tooltip,
            Node {
                min_width: px(size * 5.6),
                justify_content: JustifyContent::Center,
                padding: Frame::Tooltip.room(6.0, 4.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_child(kit::title(name, size, kit::GOLD));
        kit::prose(line, does, size, kit::PAPER);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(100),
            ))
            .init_resource::<GameSession>()
            .insert_resource(CampaignMenu(false))
            .insert_resource(SelectedHero {
                locked: true,
                ..default()
            })
            .init_resource::<HeroVitals>()
            .init_resource::<DodgeState>()
            .init_resource::<SkillEconomy>()
            .init_resource::<BondEconomy>()
            .init_resource::<EncounterState>()
            .init_resource::<MarketState>()
            .init_resource::<MarketEffects>()
            .init_resource::<AdventureBossState>()
            .init_resource::<MoveIntent>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(OnboardingState {
                known: 0,
                ..default()
            })
            .add_systems(PreUpdate, listen)
            .add_systems(Update, teach);
        let mut session = app.world_mut().resource_mut::<GameSession>();
        (session.gold, session.wood, session.skill_points) = (0, 0, 0);
        app
    }

    fn seconds(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 10.0).round() as usize {
            app.update();
        }
    }

    fn lesson(app: &App) -> Option<Lesson> {
        let state = app.world().resource::<OnboardingState>();
        state.now.as_ref().map(|now| now.lesson)
    }

    #[test]
    fn walking_comes_first_and_ends_when_he_has_walked() {
        let mut app = app();
        seconds(&mut app, REST + 0.3);
        assert_eq!(lesson(&app), Some(Lesson::Walk));
        app.world_mut().resource_mut::<MoveIntent>().0 = Vec2::X;
        seconds(&mut app, WALKED + PRAISE + 0.5);
        assert_eq!(lesson(&app), None);
        seconds(&mut app, REST);
        assert_eq!(lesson(&app), None, "nothing has hit him yet");
        app.world_mut().resource_mut::<HeroVitals>().health *= 0.9;
        seconds(&mut app, 0.2);
        assert_eq!(lesson(&app), Some(Lesson::Dodge));
    }

    #[test]
    fn whoever_does_it_unasked_is_not_taught() {
        let mut app = app();
        app.world_mut().resource_mut::<MoveIntent>().0 = Vec2::X;
        app.world_mut()
            .resource_mut::<DodgeState>()
            .cooldown_remaining = 3.0;
        seconds(&mut app, REST + 1.0);
        assert_eq!(lesson(&app), None);
        app.world_mut().resource_mut::<GameSession>().gold = 500;
        seconds(&mut app, 0.2);
        assert_eq!(lesson(&app), Some(Lesson::Skill));
        app.world_mut().resource_mut::<SkillEconomy>().paid_draws = 1;
        seconds(&mut app, 0.2);
        let state = app.world().resource::<OnboardingState>();
        assert_ne!(state.known & Lesson::Skill.bit(), 0);
    }

    #[test]
    fn a_fallen_gate_is_explained_at_once() {
        let mut app = app();
        seconds(&mut app, REST + 0.3);
        assert_eq!(lesson(&app), Some(Lesson::Walk));
        app.world_mut()
            .resource_mut::<GameSession>()
            .gate_revive_remaining = 4.0;
        seconds(&mut app, 0.1);
        assert_eq!(lesson(&app), Some(Lesson::Gate));
        let mut session = app.world_mut().resource_mut::<GameSession>();
        session.gate_revive_remaining = 0.0;
        seconds(&mut app, EXPLAINED + REST + 0.4);
        // and what it interrupted comes back
        assert_eq!(lesson(&app), Some(Lesson::Walk));
    }

    #[test]
    fn who_knows_everything_is_left_alone() {
        let mut app = app();
        app.world_mut().resource_mut::<OnboardingState>().known = u8::MAX;
        app.world_mut().resource_mut::<GameSession>().gold = 5000;
        seconds(&mut app, 20.0);
        assert_eq!(lesson(&app), None);
        reset_run(app.world_mut());
        assert_eq!(app.world().resource::<OnboardingState>().known, u8::MAX);
    }

    #[test]
    fn the_guide_holds_the_battle_takes_the_keys_and_gives_both_back() {
        for before in [false, true] {
            let mut app = app();
            app.world_mut().resource_mut::<GameSession>().paused = before;
            app.world_mut().resource_mut::<OnboardingState>().guide = true;
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(KeyCode::KeyG);
            app.update();
            assert!(app.world().resource::<GameSession>().paused);
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            assert!(!keys.just_pressed(KeyCode::KeyG));
            keys.press(KeyCode::Escape);
            app.update();
            assert_eq!(app.world().resource::<GameSession>().paused, before);
            assert!(!app.world().resource::<OnboardingState>().guide);
        }
    }

    #[test]
    fn lessons_and_guide_fit_into_every_window() {
        let mut faults = Vec::new();
        for window in kit::bench::WINDOWS {
            for language in GameLanguage::ALL {
                let mut app = kit::bench::app(window, language);
                app.init_resource::<GameSession>()
                    .insert_resource(OnboardingState {
                        known: 0,
                        ..default()
                    })
                    .add_systems(PostUpdate, (lay, open_guide).before(kit::Look));
                for scheme in [
                    ControlScheme::Keyboard,
                    ControlScheme::Touch,
                    ControlScheme::Controller,
                ] {
                    app.insert_resource(scheme);
                    for lesson in Lesson::ALL {
                        for followed in [None, Some(0.0)] {
                            app.world_mut().resource_mut::<OnboardingState>().now = Some(Now {
                                lesson,
                                age: 0.0,
                                followed,
                            });
                            faults.extend(kit::bench::check(&mut app, "Lesson"));
                        }
                    }
                    app.world_mut().resource_mut::<OnboardingState>().guide = true;
                    faults.extend(kit::bench::check(&mut app, "Guide back"));
                    app.world_mut().resource_mut::<OnboardingState>().guide = false;
                }
            }
        }
        kit::bench::none(faults);
    }
}
