//! What stands on the screen during a fight: the march of the waves above, the commander with what
//! he fights with below, purses and challenges beside him, and how much of the gate still stands.
//! It is laid out anew for every shape of window.
use super::{
    ActiveSkill, BondDrawButton, ChallengeKind, ControlScheme, DodgeButton, DodgeState, DraftKind,
    DraftRoot, DraftState, EncounterButton, EncounterState, GameLanguage, GameSession,
    GoldChallengeState, HeroFusion, HeroVitals, PlayerBuild, RecruitmentProgress, SelectedHero,
    SkillDrawButton, SkillId, TrialButton, TrialState,
    content::HEROES,
    kit::{self, Asleep, Frame, Gauge, Hint, Icon, Press, Rim, Shape, Tap, Wait, at, words},
    market::{MarketEffects, MarketState},
    mobile_input::TouchJoystickState,
    progression::{BondEconomy, SkillEconomy},
    skill_details::Book,
    skills::SkillRuntime,
    stage::gate_state,
};
use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    ui::{FocusPolicy, UiGlobalTransform},
};

mod herald;
mod pause;
mod tell;

pub(crate) use herald::Herald;
use pause::BattleSpeed;
pub(crate) use pause::PauseWish;
use tell::{Reading, Topic};

/// Everything the screen speaks of.
#[derive(SystemParam)]
struct State<'w> {
    language: Res<'w, GameLanguage>,
    scheme: Res<'w, ControlScheme>,
    session: Res<'w, GameSession>,
    vitals: Res<'w, HeroVitals>,
    hero: Res<'w, SelectedHero>,
    dodge: Res<'w, DodgeState>,
    ultimate: Res<'w, ActiveSkill>,
    build: Res<'w, PlayerBuild>,
    skills: Res<'w, SkillRuntime>,
    fusion: Res<'w, HeroFusion>,
    economy: Res<'w, SkillEconomy>,
    bonds: Res<'w, BondEconomy>,
    draft: Res<'w, DraftState>,
    encounters: Res<'w, EncounterState>,
    recruitment: Res<'w, RecruitmentProgress>,
    tower: Res<'w, TrialState>,
    treasure: Res<'w, GoldChallengeState>,
    market: Res<'w, MarketState>,
    effects: Res<'w, MarketEffects>,
    speed: Res<'w, BattleSpeed>,
    book: Book<'w>,
}

impl State<'_> {
    /// The skills he has learned, in the order of the slots.
    fn learned(&self) -> impl Iterator<Item = (SkillId, u8)> {
        (0..SkillId::COUNT as u8)
            .map(SkillId)
            .map(|skill| (skill, self.build.skill_rank(skill)))
            .filter(|(_, rank)| *rank > 0)
    }

    fn skill(&self, slot: usize) -> Option<(SkillId, u8)> {
        self.learned().nth(slot)
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((herald::plugin, pause::plugin))
        .add_systems(
            PostUpdate,
            (
                lay_out,
                (
                    (tell::read, swell),
                    tell::explain,
                    meters,
                    waits,
                    slots,
                    offers,
                    recruit,
                    stick,
                    step_aside,
                ),
            )
                .chain()
                .before(kit::Look),
        );
}

pub(super) fn reset_run(world: &mut World) {
    world.insert_resource(BattleSpeed::default());
    world.insert_resource(Herald::default());
}

#[derive(Component)]
struct Hud;

/// What stands at the side of a wide window: purses, trials and offers.
#[derive(Component)]
struct Side;

/// The gauges.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Meter {
    March,
    Health,
    Experience,
    Gate,
}

/// The place of a skill.
#[derive(Component, Clone, Copy)]
struct Slot(usize);

/// One of the five marks under a skill's picture.
#[derive(Component, Clone, Copy)]
struct Pip {
    slot: usize,
    rank: u8,
}

/// One of the three lives.
#[derive(Component, Clone, Copy)]
struct Life(u32);

/// One of the five bosses along the march.
#[derive(Component, Clone, Copy)]
struct Skull(u8);

/// Shows only while there is something to take.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Offer {
    Recruit,
    Encounter,
}

/// What holds a picture back.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Cooling {
    Skill(usize),
    Ultimate,
    Dodge,
    Tower,
    Treasure,
    Skills,
    Bonds,
    Market,
}

/// Recruits with a fruit.
#[derive(Component)]
struct RecruitButton;

/// The ring under the thumb and the knob in it.
#[derive(Component)]
struct Stick;
#[derive(Component)]
struct Knob;

fn lay_out(
    mut commands: Commands,
    shape: Res<Shape>,
    state: State,
    old: Query<Entity, With<Hud>>,
    mut slots: Local<usize>,
) {
    // what he brought along or was given may be more than he can learn
    let places = state.fusion.skill_capacity().max(state.learned().count());
    if !old.is_empty() && !shape.is_changed() && !state.scheme.is_changed() && *slots == places {
        return;
    }
    *slots = places;
    for hud in &old {
        commands.entity(hud).despawn();
    }
    let keys = !state.scheme.touch() && !state.scheme.controller();
    commands
        .spawn((
            Hud,
            Name::new("HUD"),
            kit::filled(),
            GlobalZIndex(10),
            Pickable::IGNORE,
        ))
        .with_children(|hud| match *shape {
            Shape::Wide => wide(hud, places, keys),
            Shape::Low => low(hud, places),
            Shape::Tall => tall(hud, places),
        });
}

/// Every page has the window to itself, and so has the last moment of a battle. Only the cards of a
/// draft leave the HUD in view where there is room for both: what he has helps to choose. They need
/// the place of what stands at the side.
fn step_aside(
    shape: Res<Shape>,
    session: Res<GameSession>,
    pages: Query<Has<DraftRoot>, With<kit::Veil>>,
    mut huds: Query<(&mut Visibility, Has<Side>), Or<(With<Hud>, With<Side>)>>,
) {
    let covered = pages.iter().any(|draft| !draft || *shape != Shape::Wide);
    for (mut visibility, side) in &mut huds {
        visibility.set_if_neq(
            if covered || session.finished || side && !pages.is_empty() {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            },
        );
    }
}

fn wide(hud: &mut ChildSpawnerCommands, places: usize, keys: bool) {
    hud.spawn(at(px(16), auto(), px(16), auto()))
        .with_children(|corner| gate(corner, 40.0, Vec2::new(200.0, 25.0)));
    hud.spawn(Node {
        justify_content: JustifyContent::Center,
        ..at(px(0), px(0), px(10), auto())
    })
    .with_children(|top| march(top, 58.0, Vec2::new(360.0, 17.0), 20.0));
    hud.spawn(Node {
        column_gap: px(8),
        ..at(auto(), px(16), px(14), auto())
    })
    .with_children(|corner| corner_buttons(corner, 46.0, keys));
    // the horde comes in from the lower right: nothing stands there
    hud.spawn((
        Side,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(7),
            ..at(px(16), auto(), auto(), px(16))
        },
    ))
    .with_children(|side| {
        side.spawn(kit::row(10.0)).with_children(|row| {
            offer(row, Offer::Recruit, 54.0, keys);
            offer(row, Offer::Encounter, 54.0, keys);
        });
        side.spawn(Node {
            margin: UiRect::vertical(px(8)),
            ..kit::row(10.0)
        })
        .with_children(|row| challenges(row, 50.0, keys));
        for purse in PURSES {
            purse.plate(side, keys);
        }
    });
    hud.spawn(Node {
        justify_content: JustifyContent::Center,
        ..at(px(0), px(0), auto(), px(12))
    })
    .with_children(|bottom| {
        bottom
            .spawn((
                Frame::Panel,
                FocusPolicy::Block,
                Node {
                    padding: Frame::Panel.room(5.0, 3.0),
                    ..kit::row(14.0)
                },
            ))
            .with_children(|deck| {
                portrait(deck, 74.0);
                vitals(deck, 184.0, 25.0);
                let (rows, size) = if places > 16 { (3, 30.0) } else { (2, 42.0) };
                skills(
                    deck,
                    places,
                    rows,
                    Vec2::new(344.0, size),
                    Vec2::new(6.0, 8.0),
                );
                ultimate(deck, 62.0);
                dodge(deck, 56.0, keys);
            });
    });
}

fn low(hud: &mut ChildSpawnerCommands, places: usize) {
    hud.spawn(Node {
        justify_content: JustifyContent::Center,
        ..at(px(0), px(0), px(6), auto())
    })
    .with_children(|top| march(top, 42.0, Vec2::new(190.0, 13.0), 16.0));
    hud.spawn(Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(8),
        ..at(px(16), auto(), px(8), auto())
    })
    .with_children(|corner| {
        corner.spawn(kit::row(8.0)).with_children(|row| {
            portrait(row, 54.0);
            vitals(row, 126.0, 23.0);
        });
        gate(corner, 26.0, Vec2::new(156.0, 23.0));
        corner
            .spawn(kit::row(7.0))
            .with_children(|row| challenges(row, 40.0, false));
        corner.spawn(kit::row(7.0)).with_children(|row| {
            offer(row, Offer::Recruit, 44.0, false);
            offer(row, Offer::Encounter, 44.0, false);
        });
    });
    hud.spawn(Node {
        column_gap: px(8),
        ..at(auto(), px(16), px(8), auto())
    })
    .with_children(|corner| corner_buttons(corner, 42.0, false));
    hud.spawn(Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(9),
        ..at(auto(), px(16), px(62), auto())
    })
    .with_children(|purses| {
        for purse in PURSES {
            purse.tile(purses, 48.0);
        }
    });
    hud.spawn(Node {
        justify_content: JustifyContent::Center,
        ..at(px(0), px(0), auto(), px(10))
    })
    .with_children(|bottom| {
        let rows = places.div_ceil(10);
        skills(
            bottom,
            places,
            rows,
            Vec2::new(420.0, 38.0),
            Vec2::new(4.0, 8.0),
        );
    });
    hud.spawn(Node {
        align_items: AlignItems::End,
        column_gap: px(10),
        ..at(auto(), px(16), auto(), px(12))
    })
    .with_children(|thumb| {
        ultimate(thumb, 50.0);
        dodge(thumb, 80.0, false);
    });
    stick_ring(hud, at(px(40), auto(), auto(), px(22)), 116.0);
}

fn tall(hud: &mut ChildSpawnerCommands, places: usize) {
    hud.spawn(at(px(10), auto(), px(10), auto()))
        .with_children(|top| march(top, 44.0, Vec2::new(156.0, 14.0), 17.0));
    hud.spawn(at(px(14), auto(), px(62), auto()))
        .with_children(|corner| gate(corner, 32.0, Vec2::new(176.0, 24.0)));
    hud.spawn(Node {
        column_gap: px(6),
        ..at(auto(), px(10), px(11), auto())
    })
    .with_children(|corner| corner_buttons(corner, 42.0, false));
    hud.spawn(Node {
        column_gap: px(8),
        ..at(auto(), px(10), auto(), percent(41))
    })
    .with_children(|row| {
        offer(row, Offer::Recruit, 48.0, false);
        offer(row, Offer::Encounter, 48.0, false);
    });
    hud.spawn((
        Frame::Panel,
        FocusPolicy::Block,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(9),
            height: percent(40),
            padding: Frame::Panel.room(4.0, 4.0),
            ..at(px(0), px(0), auto(), px(0))
        },
    ))
    .with_children(|deck| {
        deck.spawn(Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            ..kit::row(8.0)
        })
        .with_children(|row| {
            portrait(row, 58.0);
            vitals(row, 216.0, 24.0);
            ultimate(row, 54.0);
        });
        // a second row of skills takes its height from what is below
        let (rows, size, tile) = if places > 8 {
            (2, 31.0, 44.0)
        } else {
            (1, 46.0, 50.0)
        };
        skills(
            deck,
            places,
            rows,
            Vec2::new(356.0, size),
            Vec2::new(6.0, 7.0),
        );
        deck.spawn(Node {
            width: percent(100),
            flex_grow: 1.0,
            ..default()
        })
        .with_children(|row| {
            stick_ring(row, at(px(8), auto(), px(6), auto()), tile * 2.56);
            row.spawn(Node {
                width: px(116),
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: px(8),
                ..at(px(152), auto(), px(4), auto())
            })
            .with_children(|middle| {
                let [skills, bonds, market] = PURSES;
                skills.tile(middle, tile);
                bonds.tile(middle, tile);
                middle
                    .spawn(Node {
                        width: percent(100),
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_children(|centre| market.tile(centre, tile));
                challenges(middle, tile, false);
            });
            row.spawn(at(auto(), px(4), px(24), auto()))
                .with_children(|thumb| dodge(thumb, 84.0, false));
        });
    });
}

/// The wave, how far the march has come with its five bosses, and the time that is left.
fn march(parent: &mut ChildSpawnerCommands, ring: f32, bar: Vec2, size: f32) {
    parent
        .spawn((
            kit::row(8.0),
            Topic::March,
            Hint::default(),
            Interaction::default(),
        ))
        .with_children(|march| {
            march
                .spawn((
                    Frame::RoundBack,
                    Node {
                        width: px(ring),
                        height: px(ring),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|medal| {
                    medal.spawn((Reading::Wave, kit::title("", ring * 0.46, kit::GOLD)));
                    medal.spawn((Frame::Round, kit::filled(), Pickable::IGNORE));
                });
            let line = kit::gauge(
                march,
                bar,
                Color::srgb(0.93, 0.66, 0.27),
                (Meter::March, Pickable::IGNORE),
            );
            march.commands().entity(line).with_children(|line| {
                let skull = bar.y * 1.5;
                for boss in 0..5 {
                    line.spawn((
                        Skull(boss),
                        Icon("skull".into()),
                        Node {
                            width: px(skull),
                            height: px(skull),
                            margin: UiRect::left(px(-skull * 0.5)),
                            border_radius: BorderRadius::MAX,
                            ..at(
                                percent((f32::from(boss) + 1.0) * 20.0),
                                auto(),
                                px(-0.45 * bar.y),
                                auto(),
                            )
                        },
                        Pickable::IGNORE,
                    ));
                }
            });
            march.spawn((
                Reading::Clock,
                kit::title("", size, kit::PAPER),
                kit::lifted(),
                Node {
                    min_width: px(size * 2.8),
                    margin: UiRect::left(px(6)),
                    ..default()
                },
            ));
        });
}

fn corner_buttons(parent: &mut ChildSpawnerCommands, size: f32, keys: bool) {
    let speed = kit::medal(
        parent,
        size,
        "",
        (
            Press::Round,
            pause::SpeedButton,
            Topic::Speed,
            Hint::default(),
            Name::new("Battle speed"),
        ),
    );
    parent.commands().entity(speed).with_children(|medal| {
        middle(medal).with_child((Reading::Speed, kit::title("", size * 0.4, kit::GOLD)));
        cap(medal, "T", keys);
    });
    let pause = kit::medal(
        parent,
        size,
        "pause",
        (
            Press::Round,
            pause::PauseButton,
            Topic::Pause,
            Hint::default(),
            Name::new("Battle pause"),
        ),
    );
    parent
        .commands()
        .entity(pause)
        .with_children(|medal| cap(medal, "Esc", keys));
}

/// A node over a tile that keeps its content in the middle.
fn middle<'a>(tile: &'a mut ChildSpawnerCommands) -> EntityCommands<'a> {
    tile.spawn((
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..kit::filled()
        },
        Pickable::IGNORE,
    ))
}

/// The key that does the same.
fn cap(tile: &mut ChildSpawnerCommands, key: &str, shown: bool) {
    if shown {
        tile.spawn((
            Node {
                padding: UiRect::axes(px(4), px(0)),
                border_radius: BorderRadius::all(px(3)),
                ..at(px(-3), auto(), px(-4), auto())
            },
            BackgroundColor(Color::srgba(0.03, 0.04, 0.06, 0.92)),
            Pickable::IGNORE,
        ))
        .with_child(words(key, 11.0, kit::SOFT));
    }
}

/// Small words on a dark strip along the lower edge of a tile.
fn label(tile: &mut ChildSpawnerCommands, reading: Reading, size: f32) {
    tile.spawn((
        Node {
            justify_content: JustifyContent::Center,
            ..at(px(0), px(0), auto(), px(-size * 0.45))
        },
        Pickable::IGNORE,
    ))
    .with_children(|line| {
        line.spawn((
            Node {
                padding: UiRect::axes(px(5), px(0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.04, 0.06, 0.92)),
            Pickable::IGNORE,
        ))
        .with_child((reading, kit::title("", size, kit::PAPER)));
    });
}

fn portrait(parent: &mut ChildSpawnerCommands, size: f32) {
    let medal = kit::medal(
        parent,
        size,
        "hero_storm_savant",
        (
            Press::Round,
            super::commander::Open,
            Topic::Hero,
            Hint::default(),
            Name::new("Look at the commander"),
        ),
    );
    parent.commands().entity(medal).with_children(|medal| {
        label(medal, Reading::Level, size * 0.24);
    });
}

/// The gate, and how much of it still stands. It has a place of its own in every window: he may be
/// far out on the road.
fn gate(parent: &mut ChildSpawnerCommands, picture: f32, bar: Vec2) {
    parent
        .spawn((
            kit::row(7.0),
            Topic::Gate,
            Hint::default(),
            Interaction::default(),
            Name::new("Gate"),
        ))
        .with_children(|gate| {
            gate.spawn((
                Icon("iron_bulwark".into()),
                Node {
                    width: px(picture),
                    height: px(picture),
                    border_radius: BorderRadius::MAX,
                    flex_shrink: 0.0,
                    ..default()
                },
                Pickable::IGNORE,
            ));
            measured(gate, bar, WHOLE, Meter::Gate, Reading::Gate);
        });
}

/// A gauge with its number on it.
fn measured(
    parent: &mut ChildSpawnerCommands,
    size: Vec2,
    colour: Color,
    meter: Meter,
    reading: Reading,
) {
    let bar = kit::gauge(parent, size, colour, (meter, Pickable::IGNORE));
    parent.commands().entity(bar).with_children(|bar| {
        middle(bar).with_child((
            reading,
            words("", size.y * 0.5, Color::WHITE),
            kit::lifted(),
        ));
    });
}

/// His life with the lives he has left, and how near the next level is.
fn vitals(parent: &mut ChildSpawnerCommands, wide: f32, high: f32) {
    parent
        .spawn((
            Node {
                flex_shrink: 0.0,
                ..kit::column(5.0)
            },
            Topic::Life,
            Hint::default(),
            Interaction::default(),
        ))
        .with_children(|column| {
            column.spawn(kit::row(4.0)).with_children(|row| {
                for life in 1..=super::resources::HERO_TOTAL_LIVES {
                    row.spawn((
                        Life(life),
                        Icon("life".into()),
                        Node {
                            width: px(high * 0.82),
                            height: px(high * 0.82),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                }
            });
            measured(
                column,
                Vec2::new(wide, high),
                Color::srgb(0.80, 0.24, 0.20),
                Meter::Health,
                Reading::Health,
            );
            kit::gauge(
                column,
                Vec2::new(wide, high * 0.5),
                Color::srgb(0.50, 0.72, 0.93),
                (Meter::Experience, Pickable::IGNORE),
            );
        });
}

/// All the skills he has, and the places that are left. The pictures give way before they would be
/// wider than `most.x`; they are no larger than `most.y`.
fn skills(parent: &mut ChildSpawnerCommands, places: usize, rows: usize, most: Vec2, gap: Vec2) {
    let across = places.div_ceil(rows);
    let size = (most.x / across as f32 - gap.x).min(most.y);
    parent.spawn(kit::column(gap.y)).with_children(|lines| {
        for first in (0..places).step_by(across) {
            lines.spawn(kit::row(gap.x)).with_children(|line| {
                for slot in first..(first + across).min(places) {
                    skill(line, slot, size);
                }
            });
        }
    });
}

fn skill(parent: &mut ChildSpawnerCommands, slot: usize, size: f32) {
    let tile = kit::tile(
        parent,
        size,
        "empty",
        (
            Slot(slot),
            Cooling::Skill(slot),
            Topic::Skill(slot),
            Hint::default(),
            Interaction::default(),
        ),
    );
    parent.commands().entity(tile).with_children(|tile| {
        tile.spawn((
            Node {
                justify_content: JustifyContent::Center,
                column_gap: px(2),
                ..at(px(0), px(0), auto(), px(-3))
            },
            Pickable::IGNORE,
        ))
        .with_children(|pips| {
            for rank in 1..=5 {
                pips.spawn((
                    Pip { slot, rank },
                    Node {
                        width: px(size * 0.125),
                        height: px(size * 0.125),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    BorderColor::all(Color::srgba(0.02, 0.02, 0.03, 0.9)),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                ));
            }
        });
    });
}

fn ultimate(parent: &mut ChildSpawnerCommands, size: f32) {
    kit::medal(
        parent,
        size,
        "ultimate_storm_savant",
        (
            Cooling::Ultimate,
            Topic::Ultimate,
            Hint::default(),
            Interaction::default(),
        ),
    );
}

fn dodge(parent: &mut ChildSpawnerCommands, size: f32, keys: bool) {
    let medal = kit::medal(
        parent,
        size,
        "dodge",
        (
            Press::Round,
            DodgeButton,
            Cooling::Dodge,
            Topic::Dodge,
            Hint::default(),
            Name::new("Dodge"),
        ),
    );
    parent
        .commands()
        .entity(medal)
        .with_children(|medal| cap(medal, "Space", keys));
}

/// What a resource buys: the plate shows both.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purse {
    Skills,
    Bonds,
    Market,
}

const PURSES: [Purse; 3] = [Purse::Skills, Purse::Bonds, Purse::Market];

impl Purse {
    /// Pictures of the resource and of what it buys, how much there is, what it costs, and the key.
    fn parts(self) -> (&'static str, &'static str, Reading, Reading, &'static str) {
        match self {
            Self::Skills => ("gold", "learn", Reading::Gold, Reading::SkillPrice, "G"),
            Self::Bonds => ("wood", "bond", Reading::Wood, Reading::BondPrice, "F"),
            Self::Market => (
                "skull",
                "market",
                Reading::Skulls,
                Reading::MarketPrice,
                "B",
            ),
        }
    }

    fn mark(self, mut button: EntityCommands) {
        match self {
            Self::Skills => button.insert((
                SkillDrawButton,
                Topic::Skills,
                Cooling::Skills,
                Name::new("Learn a skill"),
            )),
            Self::Bonds => button.insert((
                BondDrawButton,
                Topic::Bonds,
                Cooling::Bonds,
                Name::new("Draw a bond"),
            )),
            Self::Market => button.insert((
                super::market::MarketButton,
                Topic::Market,
                Cooling::Market,
                Name::new("Visit the market"),
            )),
        };
    }

    fn plate(self, parent: &mut ChildSpawnerCommands, keys: bool) {
        let (resource, sink, amount, price, key) = self.parts();
        parent
            .spawn((
                Frame::Plain,
                Node {
                    // the price hangs from the tile
                    padding: Frame::Plain.room(5.0, 5.0).with_bottom(px(16)),
                    ..kit::row(8.0)
                },
            ))
            .with_children(|plate| {
                plate.spawn((
                    Icon(resource.into()),
                    Node {
                        width: px(28),
                        height: px(28),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                plate.spawn((
                    amount,
                    kit::title("", 21.0, kit::PAPER),
                    Node {
                        min_width: px(54),
                        ..default()
                    },
                ));
                let tile = kit::tile(plate, 48.0, sink, (Press::Slot, Hint::default()));
                self.mark(plate.commands().entity(tile));
                plate.commands().entity(tile).with_children(|tile| {
                    label(tile, price, 13.0);
                    cap(tile, key, keys);
                });
            });
    }

    /// For phones: one tile, what there is of what it costs below it.
    fn tile(self, parent: &mut ChildSpawnerCommands, size: f32) {
        let (_, sink, ..) = self.parts();
        let fund = match self {
            Self::Skills => Reading::SkillFund,
            Self::Bonds => Reading::BondFund,
            Self::Market => Reading::MarketFund,
        };
        let tile = kit::tile(parent, size, sink, (Press::Slot, Hint::default()));
        self.mark(parent.commands().entity(tile));
        parent
            .commands()
            .entity(tile)
            .with_children(|tile| label(tile, fund, 13.0));
    }
}

fn challenges(parent: &mut ChildSpawnerCommands, size: f32, keys: bool) {
    let tower = kit::medal(
        parent,
        size,
        "tower",
        (
            Press::Round,
            TrialButton(ChallengeKind::Tower),
            Cooling::Tower,
            Topic::Tower,
            Hint::default(),
            Name::new("Tower trial"),
        ),
    );
    parent.commands().entity(tower).with_children(|medal| {
        label(medal, Reading::Tower, 12.0);
        cap(medal, "Q", keys);
    });
    let treasure = kit::medal(
        parent,
        size,
        "treasure",
        (
            Press::Round,
            TrialButton(ChallengeKind::Gold),
            Cooling::Treasure,
            Topic::Treasure,
            Hint::default(),
            Name::new("Gold trial"),
        ),
    );
    parent.commands().entity(treasure).with_children(|medal| {
        label(medal, Reading::Treasure, 12.0);
        cap(medal, "R", keys);
    });
}

fn offer(parent: &mut ChildSpawnerCommands, offer: Offer, size: f32, keys: bool) {
    let recruit = offer == Offer::Recruit;
    let medal = kit::medal(
        parent,
        size,
        if recruit { "recruit" } else { "encounter" },
        (offer, Press::Round, Hint::default(), Visibility::Hidden),
    );
    let mut medal = parent.commands_mut().entity(medal);
    if recruit {
        medal.insert((RecruitButton, Topic::Recruit, Name::new("Recruit")));
    } else {
        medal.insert((EncounterButton, Topic::Encounter, Name::new("Encounter")));
    }
    medal.with_children(|medal| {
        label(
            medal,
            if recruit {
                Reading::Fruits
            } else {
                Reading::Encounters
            },
            13.0,
        );
        cap(medal, if recruit { "V" } else { "E" }, keys);
    });
}

fn stick_ring(parent: &mut ChildSpawnerCommands, place: Node, size: f32) {
    let knob = size * 0.42;
    parent
        .spawn((
            Stick,
            Frame::Stick,
            Node {
                width: px(size),
                height: px(size),
                ..place
            },
            Pickable::IGNORE,
        ))
        .with_children(|ring| {
            ring.spawn((
                Knob,
                Frame::Knob,
                Node {
                    width: px(knob),
                    height: px(knob),
                    ..at(
                        px((size - knob) * 0.5),
                        auto(),
                        px((size - knob) * 0.5),
                        auto(),
                    )
                },
                Pickable::IGNORE,
            ));
        });
}

/// What one collects swells when it grows.
fn swell(mut commands: Commands, numbers: Query<(Entity, &Reading), Added<Reading>>) {
    for (number, reading) in &numbers {
        if matches!(
            reading,
            Reading::Wave
                | Reading::Level
                | Reading::Gold
                | Reading::Wood
                | Reading::Skulls
                | Reading::Fruits
                | Reading::Encounters
        ) {
            commands.entity(number).insert(kit::Beat::default());
        }
    }
}

/// The gate in one piece, cracked, about to break, and while it is built again.
const WHOLE: Color = Color::srgb(0.42, 0.66, 0.34);
const CRACKED: Color = Color::srgb(0.90, 0.62, 0.20);
const BREAKING: Color = Color::srgb(0.86, 0.22, 0.16);
const RISING: Color = Color::srgb(0.55, 0.60, 0.68);

fn meters(state: State, mut gauges: Query<(&Meter, &mut Gauge)>) {
    let (session, vitals) = (&state.session, &state.vitals);
    for (meter, mut gauge) in &mut gauges {
        let value = match meter {
            Meter::March if session.save_active => {
                1.0 - session.save_remaining / super::archive::ARCHIVE_DURATION
            }
            Meter::March => session.elapsed / session.duration,
            Meter::Health if vitals.alive => vitals.health / vitals.max_health.max(1.0),
            Meter::Health => 0.0,
            Meter::Experience if session.xp_next == u32::MAX => 1.0,
            Meter::Experience => session.xp as f32 / session.xp_next.max(1) as f32,
            Meter::Gate => tell::gate_stands(session),
        };
        if gauge.value != value {
            gauge.value = value;
        }
        if *meter == Meter::Gate {
            let colour = [WHOLE, CRACKED, BREAKING, RISING][gate_state(session)];
            if gauge.colour != colour {
                gauge.colour = colour;
            }
        }
    }
}

impl Cooling {
    /// How much of the wait is left, and whether it calls to be pressed.
    fn stand(self, state: &State) -> (f32, bool) {
        let session = &state.session;
        let idle = !session.save_active;
        match self {
            Self::Skill(slot) => (
                state.skill(slot).map_or(0.0, |(skill, rank)| {
                    state.skills.waiting(usize::from(skill.0), rank)
                }),
                false,
            ),
            Self::Ultimate => {
                let whole = super::hero_abilities::effective_ultimate_cooldown(state.hero.kind);
                let left = state.ultimate.remaining / whole.max(0.1);
                (left, left <= 0.0)
            }
            Self::Dodge => {
                let whole = super::mobile_input::dodge_cooldown(&state.effects);
                (state.dodge.cooldown_remaining / whole.max(0.1), false)
            }
            Self::Tower => tell::trial(
                session.elapsed,
                super::trial::TOWER_UNLOCK_AT,
                state.tower.active,
                state.tower.cooldown / super::trial::TOWER_COOLDOWN,
                idle && usize::from(state.tower.level) < super::trial::TOWER_FLOOR_COUNT,
            ),
            Self::Treasure => tell::trial(
                session.elapsed,
                super::trial::GOLD_UNLOCK_AT,
                state.treasure.active,
                state.treasure.cooldown / super::trial::GOLD_COOLDOWN,
                idle && usize::from(state.treasure.level) < super::trial::GOLD_LEVEL_COUNT,
            ),
            Self::Skills => (0.0, idle && state.can_learn()),
            Self::Bonds => (0.0, idle && state.can_bond()),
            Self::Market => {
                let left = state.market.closed_for(session);
                (left / super::market::MARKET_UNLOCK_AT, state.can_buy())
            }
        }
    }
}

fn waits(
    mut commands: Commands,
    state: State,
    tiles: Query<(Entity, &Cooling, &Children, Has<Asleep>, Has<kit::Lit>)>,
    mut shades: Query<&mut Wait>,
    mut rims: Query<&mut Rim>,
) {
    for (entity, cooling, children, asleep, lit) in &tiles {
        let (left, ready) = cooling.stand(&state);
        for child in children {
            if let Ok(mut shade) = shades.get_mut(*child)
                && shade.0 != left
            {
                shade.0 = left;
            }
            if let Ok(mut rim) = rims.get_mut(*child)
                && rim.ready != ready
            {
                rim.ready = ready;
            }
        }
        let series = match cooling {
            Cooling::Tower => state.tower.series,
            Cooling::Treasure => state.treasure.series,
            _ => false,
        };
        if series != lit {
            if series {
                commands.entity(entity).insert(kit::Lit);
            } else {
                commands.entity(entity).remove::<kit::Lit>();
            }
        }
        let sleeps = matches!(
            cooling,
            Cooling::Tower | Cooling::Treasure | Cooling::Market
        ) && left > 0.0
            && !series;
        if sleeps != asleep {
            if sleeps {
                commands.entity(entity).insert(Asleep);
            } else {
                commands.entity(entity).remove::<Asleep>();
            }
        }
    }
}

/// Pictures and marks: skills, lives, bosses, the face of the commander.
fn slots(
    state: State,
    slots: Query<(&Slot, &Children)>,
    faces: Query<(&Children, &Topic), Without<Slot>>,
    mut icons: Query<(&mut Icon, &mut ImageNode, Option<&Life>, Option<&Skull>), Without<Pip>>,
    mut pips: Query<(&Pip, &mut BackgroundColor, &mut Visibility)>,
) {
    let mut show = |children: &Children, name: String| {
        for child in children {
            if let Ok((mut icon, ..)) = icons.get_mut(*child) {
                icon.set_if_neq(Icon(name.into()));
                break;
            }
        }
    };
    for (slot, children) in &slots {
        let name = state
            .skill(slot.0)
            .map_or("empty", |(skill, _)| skill.definition().id);
        show(children, name.into());
    }
    let hero = HEROES[state.hero.kind.index()].id;
    for (children, topic) in &faces {
        match topic {
            Topic::Hero => show(children, format!("hero_{hero}")),
            Topic::Ultimate => show(children, format!("ultimate_{hero}")),
            _ => {}
        }
    }
    const DIM: Color = Color::srgba(0.42, 0.42, 0.48, 0.85);
    for (_, mut image, life, skull) in &mut icons {
        let lit = match (life, skull) {
            (Some(life), _) => state.vitals.lives_remaining() >= life.0,
            (_, Some(skull)) => state.session.bosses_defeated <= skull.0,
            _ => continue,
        };
        let colour = if lit { Color::WHITE } else { DIM };
        if image.color != colour {
            image.color = colour;
        }
    }
    for (pip, mut colour, mut visibility) in &mut pips {
        let skill = state.skill(pip.slot);
        let most = skill.map_or(0, |(skill, _)| skill.definition().max_rank);
        visibility.set_if_neq(if pip.rank <= most {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let has = skill.is_some_and(|(_, rank)| rank >= pip.rank);
        colour.set_if_neq(BackgroundColor(if has {
            kit::GOLD
        } else {
            Color::srgb(0.16, 0.18, 0.23)
        }));
    }
}

fn offers(state: State, mut offers: Query<(&Offer, &mut Visibility)>) {
    for (offer, mut visibility) in &mut offers {
        let open = match offer {
            Offer::Recruit => state.recruitment.fruit_count > 0,
            Offer::Encounter => state.encounters.banked > 0 || state.encounters.pending(),
        };
        visibility.set_if_neq(if open {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn recruit(
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<GameSession>,
    buttons: Query<&Tap, With<RecruitButton>>,
    mut recruitment: ResMut<RecruitmentProgress>,
) {
    let wanted = keys.just_pressed(KeyCode::KeyV) || buttons.iter().any(|tap| tap.0);
    if wanted && !session.paused && recruitment.pending.is_none() {
        recruitment.requested = true;
    }
}

/// The ring follows the thumb; on a keyboard there is none.
fn stick(
    scheme: Res<ControlScheme>,
    intent: Res<super::MoveIntent>,
    joystick: Res<TouchJoystickState>,
    scale: Res<UiScale>,
    mut rings: Query<
        (
            &mut Visibility,
            &mut ImageNode,
            &ComputedNode,
            &UiGlobalTransform,
            &mut UiTransform,
        ),
        With<Stick>,
    >,
    mut knobs: Query<&mut UiTransform, (With<Knob>, Without<Stick>)>,
) {
    for (mut visibility, mut image, node, place, mut transform) in &mut rings {
        visibility.set_if_neq(if scheme.touch() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let colour = Color::WHITE.with_alpha(if joystick.active() { 1.0 } else { 0.75 });
        if image.color != colour {
            image.color = colour;
        }
        let rest = place.translation * node.inverse_scale_factor
            - Vec2::new(
                length(transform.translation.x),
                length(transform.translation.y),
            );
        let shift = joystick
            .origin()
            .map_or(Vec2::ZERO, |origin| origin / scale.0 - rest);
        transform.set_if_neq(UiTransform::from_translation(Val2::px(shift.x, shift.y)));
        let reach = node.size().x * node.inverse_scale_factor * 0.3;
        for mut knob in &mut knobs {
            let way = intent.0 * reach;
            knob.set_if_neq(UiTransform::from_translation(Val2::px(way.x, way.y)));
        }
    }
}

fn length(value: Val) -> f32 {
    match value {
        Val::Px(value) => value,
        _ => 0.0,
    }
}
