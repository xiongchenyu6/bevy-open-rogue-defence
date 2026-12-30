//! The three lairs beyond the parapet. Whoever lives there is its own button: it says who it is when
//! the pointer rests on it, and a press on one that is awake asks whether to fight. Asking costs
//! nothing, and "Later" always stands beside the challenge.
use super::{
    AdventureBossState, AdventureCampRequest, BasicRelics, ControlScheme, Enemy, GameLanguage,
    GameSession, HeroVitals, SettingsInputSet,
    basic_relics::{relic_description, relic_name, relic_picture, relic_word},
    campaign::{CampaignRun, ChapterCatalog},
    controller_input::ControllerFocused,
    encounter_bosses::{
        ADVENTURE_BATTLE_SECONDS, ADVENTURE_BOSSES, ADVENTURE_GUARD_VISUALS, ADVENTURE_OFFER_TIMES,
        ADVENTURE_SITES, AdventureBossChoice,
    },
    hud::Herald,
    kit::{self, Back, Fact, Frame, Hint, Press, Shape, Tap, words},
    waves::wave,
};
use bevy::{
    ecs::system::SystemParam, prelude::*, transform::helper::TransformHelper, window::PrimaryWindow,
};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Lairs>()
        .init_resource::<Pace>()
        .add_systems(Startup, settle)
        .add_systems(
            PreUpdate,
            (knock, answer).after(kit::Taps).after(SettingsInputSet),
        )
        .add_systems(Update, (announce, measure))
        .add_systems(
            PostUpdate,
            (
                place
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::ui::UiSystems::Layout),
                lay.before(kit::Look),
            ),
        );
}

/// Where the lairs are in the picture, in pixels of the interface, and on which of them the pointer
/// rests.
#[derive(Resource, Default)]
pub(super) struct Lairs {
    at: [Option<Rect>; 3],
    pub(super) eyed: Option<usize>,
}

/// How fast the strongest foe on the road loses its life while it is under attack.
#[derive(Resource, Default)]
struct Pace {
    watched: Option<Entity>,
    life: f32,
    /// Seconds since it was last hurt.
    calm: f32,
    lost: f32,
    seconds: f32,
}

impl Pace {
    fn rate(&self) -> Option<f32> {
        (self.lost > 0.0).then(|| self.lost / self.seconds.max(1.0))
    }
}

fn measure(
    time: Res<Time>,
    session: Res<GameSession>,
    enemies: Query<(Entity, &Enemy)>,
    mut pace: ResMut<Pace>,
) {
    if session.elapsed < 1.0 {
        *pace = Pace::default();
    }
    if session.paused || session.finished {
        return;
    }
    let pace = &mut *pace;
    if let Some(watched) = pace.watched {
        // whoever is gone has lost the rest at one blow
        let left = enemies.get(watched).map_or(0.0, |(_, enemy)| enemy.hp);
        let lost = (pace.life - left).max(0.0);
        pace.life = left;
        pace.calm = if lost > 0.0 {
            0.0
        } else {
            pace.calm + time.delta_secs()
        };
        if pace.calm < 1.5 {
            pace.lost += lost;
            pace.seconds += time.delta_secs();
        }
        if pace.seconds > 30.0 {
            // the last half minute says most
            pace.lost *= 0.5;
            pace.seconds *= 0.5;
        }
    }
    let strongest = enemies
        .iter()
        .max_by(|a, b| a.1.max_hp.total_cmp(&b.1.max_hp));
    if let Some((entity, enemy)) = strongest {
        if pace.watched != Some(entity) {
            (pace.watched, pace.life, pace.calm) = (Some(entity), enemy.hp, 9.0);
        }
    } else {
        pace.watched = None;
    }
}

/// How the fight would go: here and now, with this commander.
#[derive(SystemParam)]
struct Odds<'w> {
    session: Res<'w, GameSession>,
    vitals: Res<'w, HeroVitals>,
    pace: Res<'w, Pace>,
    run: Option<Res<'w, CampaignRun>>,
    catalog: Option<Res<'w, ChapterCatalog>>,
}

#[derive(Clone, Copy)]
struct Outlook {
    life: f32,
    /// Seconds until it falls.
    lasts: Option<f32>,
    blow: f32,
    /// So many of them the commander survives.
    bears: u32,
    lives: u32,
}

impl Odds<'_> {
    fn of(&self, index: usize) -> Outlook {
        let leader = &ADVENTURE_BOSSES[index];
        let gate = self.catalog.as_ref().map(|catalog| {
            let stage = self.run.as_ref().map_or(0, |run| run.stage);
            catalog.chapter(stage)
        });
        let life = leader.hp * gate.map_or(1.0, |gate| gate.health_scale);
        let blow = leader.damage
            * wave(self.session.wave).might
            * gate.map_or(1.0, |gate| gate.damage_scale);
        let mut hero = self.vitals.clone();
        hero.alive = true;
        hero.invulnerable_remaining = 0.0;
        hero.health = hero.max_health;
        let hurt = hero.take_physical_damage(blow);
        Outlook {
            life,
            lasts: self.pace.rate().map(|rate| life / rate),
            blow: hurt,
            bears: (((self.vitals.max_health / hurt.max(1.0)).ceil() - 1.0) as u32).min(99),
            lives: self.vitals.lives_remaining(),
        }
    }
}

/// The one who lives there, as something to press.
#[derive(Component)]
pub(super) struct Lair(usize);

fn settle(mut commands: Commands) {
    for index in 0..ADVENTURE_SITES.len() {
        commands.spawn((
            Name::new(format!("Lair {index} entry")),
            Lair(index),
            Button,
            Tap::default(),
            Hint::new("", ""),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            GlobalZIndex(5),
        ));
    }
}

/// What can be done at a lair.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Asleep,
    Awake,
    /// awake, but another leader is on the road
    Waits,
    AtPeace,
    Beaten,
    Empty,
}

impl State {
    fn of(state: &AdventureBossState, index: usize) -> Self {
        let has = |bits: u8| bits & (1 << index) != 0;
        if has(state.completed) {
            Self::Beaten
        } else if has(state.fought) {
            Self::Empty
        } else if has(state.resolved) {
            Self::AtPeace
        } else if !has(state.unlocked) {
            Self::Asleep
        } else if state.active.is_some() {
            Self::Waits
        } else {
            Self::Awake
        }
    }

    fn hint(self, index: usize, language: GameLanguage, touch: bool) -> Hint {
        let leader = &ADVENTURE_BOSSES[index];
        let pick = |en: &'static str, zh: &'static str| language.pick(en, zh);
        if self == Self::Beaten {
            return Hint::new(
                relic_name(index as u8, language),
                relic_description(index as u8, language),
            );
        }
        let text = match self {
            Self::Asleep => {
                let minute = ADVENTURE_OFFER_TIMES[index] / 60.0;
                if language.is_chinese() {
                    format!("沉睡中，第 {minute:.0} 分钟醒来。")
                } else {
                    format!("Asleep until minute {minute:.0}.")
                }
            }
            Self::Awake if touch => pick(
                "Awake. Tap to see what a fight would bring.",
                "已经醒来。点一下，看看挑战能得到什么。",
            )
            .into(),
            Self::Awake => pick(
                "Awake. Click to see what a fight would bring.",
                "已经醒来。点击查看挑战能得到什么。",
            )
            .into(),
            Self::Waits => pick(
                "Awake. First end the fight you are in.",
                "已经醒来。先结束眼前的战斗。",
            )
            .into(),
            _ => pick("It has paid for its peace.", "已经和解，正在沉睡。").into(),
        };
        Hint::new(pick(leader.name_en, leader.name_zh), text)
    }
}

/// The picture of one who stands at `site`, on the ground of the lair and up to its crown.
fn outline(camera: &Camera, place: &GlobalTransform, site: Vec3) -> Option<Rect> {
    let mut rect: Option<Rect> = None;
    for x in [-1.5, 1.5] {
        for z in [-1.5, 1.5] {
            for y in [0.0, 3.0] {
                let corner = site + Vec3::new(x, y, z);
                let at = camera.world_to_viewport(place, corner).ok()?;
                let at = Rect::from_corners(at, at);
                rect = Some(rect.map_or(at, |rect| rect.union(at)));
            }
        }
    }
    rect
}

#[expect(clippy::too_many_arguments, reason = "all that a lair shows")]
fn place(
    state: Res<AdventureBossState>,
    session: Res<GameSession>,
    language: Res<GameLanguage>,
    scheme: Res<ControlScheme>,
    scale: Res<UiScale>,
    cameras: Query<(Entity, &Camera), With<super::BattleCamera>>,
    places: TransformHelper,
    mut lairs: ResMut<Lairs>,
    mut entries: Query<(
        &Lair,
        &Interaction,
        Has<ControllerFocused>,
        &mut Node,
        &mut Hint,
    )>,
) {
    let camera = cameras.single().ok().and_then(|(entity, camera)| {
        let place = places.compute_global_transform(entity).ok()?;
        Some((camera, place))
    });
    let lairs = lairs.bypass_change_detection();
    lairs.eyed = None;
    let calm = !session.paused && !session.finished && !session.save_active;
    for (Lair(index), interaction, focused, mut node, mut hint) in &mut entries {
        let rect = camera
            .as_ref()
            .and_then(|(camera, place)| outline(camera, place, ADVENTURE_SITES[*index]))
            .map(|rect| Rect::from_corners(rect.min / scale.0, rect.max / scale.0));
        lairs.at[*index] = rect;
        let what = State::of(&state, *index);
        let shown = rect.filter(|_| calm && what != State::Empty);
        let wanted = if shown.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != wanted {
            node.display = wanted;
        }
        let Some(rect) = shown else {
            continue;
        };
        let to = kit::at(px(rect.min.x), auto(), px(rect.min.y), auto());
        let size = rect.size().max(Vec2::splat(48.0));
        let to = Node {
            width: px(size.x),
            height: px(size.y),
            ..to
        };
        if *node != to {
            *node = to;
        }
        hint.set_if_neq(what.hint(*index, *language, scheme.touch()));
        if what != State::Beaten && (focused || *interaction != Interaction::None) {
            lairs.eyed = Some(*index);
        }
    }
}

fn knock(
    state: Res<AdventureBossState>,
    language: Res<GameLanguage>,
    scheme: Res<ControlScheme>,
    session: Res<GameSession>,
    entries: Query<(&Lair, &Tap)>,
    mut requests: MessageWriter<AdventureCampRequest>,
    mut herald: Option<ResMut<Herald>>,
) {
    if session.paused || session.finished {
        return;
    }
    let Some((Lair(index), _)) = entries.iter().find(|(_, tap)| tap.0) else {
        return;
    };
    let what = State::of(&state, *index);
    if what == State::Awake {
        requests.write(AdventureCampRequest(*index as u8));
    } else if what != State::Beaten
        && let Some(herald) = &mut herald
    {
        let hint = what.hint(*index, *language, scheme.touch());
        herald.say(hint.title, hint.text, kit::PAPER);
    }
}

/// What a won and a lost challenge brought.
fn announce(
    state: Res<AdventureBossState>,
    relics: Option<Res<BasicRelics>>,
    language: Res<GameLanguage>,
    session: Res<GameSession>,
    mut herald: Option<ResMut<Herald>>,
    mut before: Local<(u8, Option<u8>)>,
) {
    let owned = relics.map_or(0, |relics| {
        (0..3).fold(0, |bits, index| {
            bits | u8::from(relics.owns(index)) << index
        })
    });
    let new = owned & !before.0;
    before.0 = owned;
    let out = state.active.map(|_| state.active_index);
    let back = before.1.filter(|_| out.is_none());
    before.1 = out;
    let Some(herald) = herald.as_mut().filter(|_| !session.finished) else {
        return;
    };
    if new != 0 {
        let index = new.trailing_zeros() as u8;
        herald.say(
            relic_name(index, *language),
            relic_word(index, *language),
            kit::GOLD,
        );
    } else if let Some(index) = back.filter(|index| state.completed & (1 << index) == 0) {
        let leader = &ADVENTURE_BOSSES[usize::from(index)];
        herald.say(
            language.pick(leader.name_en, leader.name_zh),
            language.pick("has gone, and its prize with it", "带着战利品离开了"),
            kit::RED,
        );
    }
}

#[derive(Component)]
struct Offer;

#[derive(Component, Clone, Copy)]
struct Answer(AdventureBossChoice);

fn answer(
    state: Res<AdventureBossState>,
    session: Res<GameSession>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    buttons: Query<(&Tap, &Answer)>,
    mut choices: MessageWriter<AdventureBossChoice>,
) {
    if state.pending.is_none() || session.finished {
        return;
    }
    let tapped = buttons
        .iter()
        .find(|(tap, _)| tap.0)
        .map(|(_, answer)| answer.0);
    let by_key = if keys.just_pressed(KeyCode::Enter) {
        Some(AdventureBossChoice::Fight)
    } else if keys.just_pressed(KeyCode::Escape) {
        Some(AdventureBossChoice::Later)
    } else {
        None
    };
    // the page takes every key, so that none of them does something behind it
    keys.clear();
    if let Some(choice) = tapped.or(by_key) {
        choices.write(choice);
    }
}

/// The offer is laid again when any of this changes.
#[derive(PartialEq, Clone, Copy)]
struct Face {
    index: usize,
    shape: Shape,
    window: Vec2,
    language: GameLanguage,
    keys: bool,
}

#[expect(clippy::too_many_arguments, reason = "everything the offer speaks of")]
fn lay(
    mut commands: Commands,
    state: Res<AdventureBossState>,
    odds: Odds,
    shape: Res<Shape>,
    language: Res<GameLanguage>,
    scheme: Res<ControlScheme>,
    lairs: Res<Lairs>,
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    old: Query<Entity, With<Offer>>,
    mut laid: Local<Option<Face>>,
) {
    let window = windows
        .single()
        .map_or(Vec2::new(1280.0, 720.0), Window::size)
        / scale.0;
    let face = state
        .pending
        .filter(|_| !odds.session.finished)
        .map(|index| Face {
            index: usize::from(index),
            shape: *shape,
            window,
            language: *language,
            keys: !scheme.touch() && !scheme.controller(),
        });
    if *laid == face {
        return;
    }
    for offer in &old {
        commands.entity(offer).despawn();
    }
    let same = laid.map(|laid| laid.index) == face.map(|face| face.index);
    *laid = face;
    let Some(face) = face else {
        return;
    };
    let gap = face.shape.pick(12.0, 6.0, 10.0);
    // beside the one it speaks of, below it on an upright phone
    let wide = face.shape.pick(520.0, 610.0, window.x * 0.95);
    let lair = lairs.at[face.index].unwrap_or(Rect::from_center_size(window * 0.5, Vec2::ZERO));
    let left = match face.shape {
        Shape::Tall => (window.x - wide) * 0.5,
        _ if lair.max.x + wide + 20.0 <= window.x => lair.max.x + 8.0,
        _ => (lair.min.x - wide - 8.0).max(8.0),
    };
    let side = Node {
        width: px(wide),
        justify_content: if face.shape == Shape::Tall {
            JustifyContent::FlexEnd
        } else {
            JustifyContent::Center
        },
        padding: UiRect::vertical(px(8)),
        ..kit::at(px(left), auto(), px(0), px(0))
    };
    commands
        .spawn((Offer, Name::new("Lair offer"), kit::veil(285)))
        .insert(BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.4)))
        .with_children(|veil| {
            veil.spawn(Node {
                flex_direction: FlexDirection::Column,
                ..side
            })
            .with_children(|side| {
                let mut plate = side.spawn((
                    Frame::Panel,
                    Node {
                        width: percent(100),
                        max_height: percent(100),
                        padding: Frame::Panel.room(
                            face.shape.pick(15.0, 7.0, 7.0),
                            face.shape.pick(11.0, 4.0, 7.0),
                        ),
                        ..if face.shape == Shape::Low {
                            Node {
                                align_items: AlignItems::Stretch,
                                ..kit::row(20.0)
                            }
                        } else {
                            kit::column(gap)
                        }
                    },
                ));
                if !same {
                    plate.insert(kit::Arrive::after(0.0));
                }
                let outlook = odds.of(face.index);
                plate.with_children(|plate| {
                    if face.shape != Shape::Low {
                        about(plate, &face, outlook);
                        terms(plate, &face, outlook.lives);
                        return;
                    }
                    let half = || Node {
                        flex_basis: px(0),
                        flex_grow: 1.0,
                        ..kit::column(gap)
                    };
                    plate
                        .spawn(half())
                        .with_children(|left| about(left, &face, outlook));
                    plate
                        .spawn(half())
                        .with_children(|right| terms(right, &face, outlook.lives));
                });
            });
        });
}

impl Face {
    fn size(&self) -> f32 {
        self.shape.pick(15.5, 12.5, 14.5)
    }
}

/// Who it is and what it does.
fn about(plate: &mut ChildSpawnerCommands, face: &Face, outlook: Outlook) {
    let (shape, language, size) = (face.shape, face.language, face.size());
    let pick = |en: &'static str, zh: &'static str| language.pick(en, zh);
    let leader = &ADVENTURE_BOSSES[face.index];
    plate
        .spawn(Node {
            flex_shrink: 0.0,
            ..kit::column(0.0)
        })
        .with_children(|head| {
            head.spawn((
                kit::title(
                    pick(leader.name_en, leader.name_zh),
                    shape.pick(29.0, 20.0, 25.0),
                    kit::GOLD,
                ),
                kit::lifted(),
            ));
            let guards = ADVENTURE_GUARD_VISUALS.len();
            head.spawn(words(
                if language.is_chinese() {
                    format!("巢穴首领，带着 {guards} 名护卫")
                } else {
                    format!("Leader of a lair, with {guards} guards")
                },
                size - 1.0,
                kit::SOFT,
            ));
        });
    let deeds = |plate: &mut ChildSpawnerCommands| {
        for ability in &leader.abilities {
            plate
                .spawn(Node {
                    flex_shrink: 0.0,
                    ..kit::column(0.0)
                })
                .with_children(|deed| {
                    deed.spawn(kit::title(
                        pick(ability.name_en, ability.name_zh),
                        size + 1.0,
                        kit::PAPER,
                    ));
                    let text = pick(ability.description_en, ability.description_zh);
                    kit::prose(deed, text, size - 0.5, kit::SOFT);
                });
        }
    };
    deeds(plate);
    let chinese = language.is_chinese();
    let lasts = match outlook.lasts {
        None => String::new(),
        Some(seconds) if seconds > ADVENTURE_BATTLE_SECONDS => pick(
            " (more than you deal before it leaves)",
            "（它离开前你打不完）",
        )
        .into(),
        Some(seconds) => {
            let about = (seconds / 5.0).ceil() * 5.0;
            if chinese {
                format!("（以你现在的伤害约 {about:.0} 秒）")
            } else {
                format!(" (about {about:.0} s at your pace)")
            }
        }
    };
    let bears = match (outlook.bears, chinese) {
        (0, false) => " (one is enough to fell you)".into(),
        (0, true) => "（一击就会倒下）".into(),
        (blows, false) => format!(" (you withstand {blows})"),
        (blows, true) => format!("（你能承受 {blows} 次）"),
    };
    kit::facts(
        plate,
        &[
            Fact {
                name: pick("Life", "生命"),
                now: None,
                then: format!("{}{lasts}", kit::whole(outlook.life)),
            },
            Fact {
                name: pick("A blow", "单次攻击"),
                now: None,
                then: format!("{:.0}{bears}", outlook.blow),
            },
        ],
        size,
    );
}

/// What it guards, what the fight may cost, and the three answers.
fn terms(plate: &mut ChildSpawnerCommands, face: &Face, lives: u32) {
    let (shape, language, size) = (face.shape, face.language, face.size());
    let pick = |en: &'static str, zh: &'static str| language.pick(en, zh);
    let leader = &ADVENTURE_BOSSES[face.index];
    let relic = face.index as u8;
    plate
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::top(px(shape.pick(10, 0, 8))),
                border: UiRect::top(px(shape.pick(1, 0, 1))),
                flex_shrink: 0.0,
                ..kit::row(12.0)
            },
            BorderColor::all(kit::LINE),
        ))
        .with_children(|prize| {
            let tile = shape.pick(74.0, 48.0, 62.0);
            kit::tile(prize, tile, relic_picture(relic), Pickable::IGNORE);
            prize
                .spawn(Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    ..kit::column(1.0)
                })
                .with_children(|text| {
                    text.spawn(kit::title(
                        relic_name(relic, language),
                        size + 2.0,
                        kit::GOLD,
                    ));
                    kit::prose(
                        text,
                        relic_description(relic, language),
                        size - 0.5,
                        kit::PAPER,
                    );
                });
        });
    plate
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(16),
            row_gap: px(2),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|purse| {
            for (picture, amount) in [
                ("gold", leader.reward_gold),
                ("wood", leader.reward_wood),
                ("insight", leader.reward_xp),
            ] {
                purse.spawn(kit::row(5.0)).with_children(|coin| {
                    kit::tile(coin, size * 1.6, picture, Pickable::IGNORE);
                    coin.spawn(words(amount.to_string(), size, kit::PAPER));
                });
            }
        });
    let seconds = ADVENTURE_BATTLE_SECONDS;
    let risk = match (lives, language.is_chinese()) {
        (0 | 1, false) => format!("It leaves after {seconds:.0} s. This is your last life."),
        (_, false) => {
            format!("It leaves after {seconds:.0} s. Falling costs one of {lives} lives.")
        }
        (0 | 1, true) => format!("{seconds:.0} 秒后它会离开。这是你的最后一条命。"),
        (_, true) => format!("{seconds:.0} 秒后它会离开。倒下会失去 {lives} 条命中的一条。"),
    };
    kit::prose(
        plate,
        &risk,
        size - 0.5,
        if lives <= 1 { kit::RED } else { kit::SOFT },
    );
    plate
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(10),
            row_gap: px(8),
            margin: UiRect::top(px(shape.pick(4, 0, 2))),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|ways| {
            let high = px(shape.pick(48, 38, 46));
            let mut way = |press: Press, label: String, hint: Option<Hint>, node: Node, choice| {
                let button = kit::button(
                    ways,
                    press,
                    label,
                    None,
                    Node {
                        min_height: high,
                        ..node
                    },
                    (Answer(choice), Name::new(format!("Lair {choice:?}"))),
                );
                if let Some(hint) = hint {
                    ways.commands().entity(button).insert(hint);
                }
                if matches!(choice, AdventureBossChoice::Later) {
                    ways.commands().entity(button).insert(Back);
                }
            };
            let half = |grow: f32| Node {
                flex_grow: grow,
                flex_basis: px(0),
                ..default()
            };
            let key = |name: &str| {
                if face.keys {
                    format!("  ({name})")
                } else {
                    String::new()
                }
            };
            way(
                Press::Gold,
                format!("{}{}", pick("Challenge", "挑战"), key("Enter")),
                None,
                half(1.4),
                AdventureBossChoice::Fight,
            );
            way(
                Press::Plain,
                format!("{}{}", pick("Later", "稍后"), key("Esc")),
                None,
                half(1.0),
                AdventureBossChoice::Later,
            );
            let (gold, wood) = (leader.small_gold, leader.small_wood);
            way(
                Press::Plain,
                if language.is_chinese() {
                    format!("和解，得 {gold} 金币与 {wood} 木材")
                } else {
                    format!("Peace for {gold} gold, {wood} wood")
                },
                Some(Hint::new(
                    pick("Peace", "和解"),
                    pick(
                        "A little of its hoard without a fight. The relic stays with it for good.",
                        "不战而得少量财宝，但遗物从此归它所有。",
                    ),
                )),
                Node {
                    flex_basis: percent(100),
                    ..default()
                },
                AdventureBossChoice::TakeReward,
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lair_says_what_can_be_done_there() {
        let mut state = AdventureBossState::default();
        assert_eq!(State::of(&state, 0), State::Asleep);
        state.unlocked = 0b11;
        assert_eq!(State::of(&state, 0), State::Awake);
        state.active = Some(Entity::PLACEHOLDER);
        assert_eq!(State::of(&state, 1), State::Waits);
        state.resolved = 0b11;
        assert_eq!(State::of(&state, 1), State::AtPeace);
        state.fought = 0b01;
        assert_eq!(State::of(&state, 0), State::Empty);
        state.completed = 0b01;
        assert_eq!(State::of(&state, 0), State::Beaten);
        let en = State::Asleep.hint(1, GameLanguage::English, false);
        assert!(en.text.contains("minute 8"), "{}", en.text);
        let zh = State::Asleep.hint(2, GameLanguage::SimplifiedChinese, true);
        assert!(zh.text.contains("13 分钟"), "{}", zh.text);
    }

    #[test]
    fn an_offer_answers_to_buttons_and_keys_and_lets_no_key_through() {
        use AdventureBossChoice::{Fight, Later, TakeReward};
        let mut app = App::new();
        app.init_resource::<GameSession>()
            .init_resource::<AdventureBossState>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<AdventureBossChoice>()
            .add_systems(Update, answer);
        app.world_mut().resource_mut::<AdventureBossState>().pending = Some(1);
        let given = |app: &mut App| {
            app.update();
            let mut messages = app
                .world_mut()
                .resource_mut::<Messages<AdventureBossChoice>>();
            messages.drain().next()
        };
        for (key, wanted) in [
            (KeyCode::Enter, Some(Fight)),
            (KeyCode::Escape, Some(Later)),
            (KeyCode::KeyG, None),
        ] {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(key);
            assert_eq!(given(&mut app), wanted);
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            assert!(!keys.just_pressed(key));
            keys.reset_all();
        }
        for choice in [Fight, TakeReward, Later] {
            let button = app.world_mut().spawn((Tap(true), Answer(choice))).id();
            assert_eq!(given(&mut app), Some(choice));
            app.world_mut().despawn(button);
        }
    }

    #[test]
    fn the_estimate_follows_one_strong_foe_and_not_the_crowd() {
        let mut app = App::new();
        app.insert_resource(GameSession {
            elapsed: 100.0,
            ..default()
        })
        .init_resource::<Time>()
        .init_resource::<Pace>()
        .add_systems(Update, measure);
        let foe = |life: f32| Enemy {
            hp: life,
            max_hp: life,
            speed: 1.0,
            damage: 1.0,
            xp: 1,
            wood: 0,
            gold: 1,
            kill_credit: 1,
            elite: false,
        };
        let strong = app.world_mut().spawn(foe(10_000.0)).id();
        let crowd: Vec<_> = (0..20)
            .map(|_| app.world_mut().spawn(foe(50.0)).id())
            .collect();
        for _ in 0..40 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(250));
            for foe in crowd.iter().chain([&strong]) {
                app.world_mut().get_mut::<Enemy>(*foe).unwrap().hp -= 100.0;
            }
            app.update();
        }
        let rate = app.world().resource::<Pace>().rate().unwrap();
        assert!((rate - 400.0).abs() < 25.0, "{rate}");
    }

    #[test]
    fn every_offer_fits_into_every_window() {
        let mut faults = Vec::new();
        for window in kit::bench::WINDOWS {
            for language in GameLanguage::ALL {
                let mut app = kit::bench::app(window, language);
                app.init_resource::<GameSession>()
                    .init_resource::<HeroVitals>()
                    .insert_resource(Pace {
                        lost: 24_680.0,
                        seconds: 20.0,
                        ..default()
                    })
                    .init_resource::<AdventureBossState>()
                    .insert_resource(Lairs {
                        at: [0.3, 0.55, 0.8].map(|x| {
                            let at = window * Vec2::new(x, 0.18);
                            Some(Rect::from_center_size(at, Vec2::splat(window.y * 0.3)))
                        }),
                        eyed: None,
                    })
                    .add_systems(PostUpdate, lay.before(kit::Look));
                for index in 0..3 {
                    app.world_mut().resource_mut::<AdventureBossState>().pending = Some(index);
                    faults.extend(kit::bench::check(&mut app, "Lair offer"));
                    if Shape::of(window) == Shape::Wide {
                        faults.extend(kit::bench::point_at_everything(&mut app, "Lair offer"));
                    }
                }
            }
        }
        kit::bench::none(faults);
    }
}
