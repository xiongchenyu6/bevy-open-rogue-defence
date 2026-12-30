//! The commander's own screen: who he is and what he can do, the bonds he collects, and what he
//! carries. The battle stands still while it is open.
use super::{
    BasicRelics, BondId, ControlScheme, CraftingState, GameLanguage, GameSession, HeroFusion,
    HeroStatsSnapshot, HeroVitals, PlayerBuild, SelectedHero, SettingsInputSet,
    content::HEROES,
    hero::draft::portrait,
    hero_abilities::{
        effective_ultimate_cooldown, passive_effect, passive_name, ultimate_effect, ultimate_name,
    },
    kit::{self, Frame, Hint, Press, Shape, Tap, Worth, words},
    localization::{hero_name, skill_name},
    market::MarketEffects,
    skill_details::Book,
};
use bevy::{ecs::system::SystemParam, prelude::*};

mod armoury;
mod attributes;
mod bonds;

/// Opens the page that was open last.
#[derive(Component)]
pub(super) struct Open;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Page {
    #[default]
    Attributes,
    Bonds,
    Armoury,
}

#[derive(Resource, Default)]
pub(crate) struct Commander {
    open: bool,
    page: Page,
    /// the bond that is looked at; until he chooses one, the one he is working on
    family: Option<BondId>,
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Do {
    Turn(Page),
    Look(BondId),
    Leave,
}

#[derive(Component)]
struct Screen;

/// What the pages speak of.
#[derive(SystemParam)]
struct Sources<'w> {
    language: Res<'w, GameLanguage>,
    hero: Res<'w, SelectedHero>,
    vitals: Res<'w, HeroVitals>,
    stats: Res<'w, HeroStatsSnapshot>,
    build: Res<'w, PlayerBuild>,
    session: Res<'w, GameSession>,
    fusion: Res<'w, HeroFusion>,
    relics: Res<'w, BasicRelics>,
    effects: Res<'w, MarketEffects>,
    forge: Res<'w, CraftingState>,
    book: Book<'w>,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Commander>()
        .add_systems(PreUpdate, listen.after(kit::Taps).after(SettingsInputSet))
        .add_systems(PostUpdate, lay.before(kit::Look));
}

pub(super) fn reset_run(world: &mut World) {
    world.insert_resource(Commander::default());
}

fn listen(
    mut keyboard: ResMut<ButtonInput<KeyCode>>,
    portraits: Query<&Tap, With<Open>>,
    buttons: Query<(&Tap, &Do)>,
    hero: Res<SelectedHero>,
    mut commander: ResMut<Commander>,
    mut session: ResMut<GameSession>,
) {
    let key = [
        (KeyCode::KeyC, Page::Attributes),
        (KeyCode::KeyH, Page::Bonds),
        (KeyCode::KeyI, Page::Armoury),
    ]
    .into_iter()
    .find_map(|(key, page)| keyboard.just_pressed(key).then_some(page));
    if !commander.open {
        let tapped = portraits.iter().any(|tap| tap.0);
        let wanted = key.or(tapped.then_some(commander.page));
        if let Some(page) = wanted
            && hero.locked
            && !session.paused
            && !session.finished
        {
            commander.open = true;
            commander.page = page;
            session.paused = true;
            keyboard.clear();
        }
        return;
    }
    let escape = keyboard.just_pressed(KeyCode::Escape);
    // the screen takes every key, so that the one that closes it does not open something else
    keyboard.clear();
    let tapped = buttons
        .iter()
        .find_map(|(tap, button)| tap.0.then_some(*button));
    match (tapped, key) {
        (Some(Do::Turn(page)), _) => commander.page = page,
        (Some(Do::Look(family)), _) => commander.family = Some(family),
        (Some(Do::Leave), _) => commander.open = false,
        (None, Some(page)) if page != commander.page => commander.page = page,
        (None, Some(_)) => commander.open = false,
        (None, None) if escape => commander.open = false,
        _ => return,
    }
    session.paused = commander.open;
}

/// The screen is built again when any of this changes.
#[derive(PartialEq, Clone, Copy)]
struct Face {
    shape: Shape,
    language: GameLanguage,
    keys: bool,
    page: Page,
    family: BondId,
}

#[expect(clippy::too_many_arguments, reason = "everything it is built from")]
fn lay(
    mut commands: Commands,
    assets: Res<AssetServer>,
    shape: Res<Shape>,
    scheme: Res<ControlScheme>,
    commander: Res<Commander>,
    sources: Sources,
    old: Query<Entity, With<Screen>>,
    grid: Query<&ScrollPosition, With<bonds::Families>>,
    mut shown: Local<Option<Face>>,
) {
    let face = commander.open.then(|| Face {
        shape: *shape,
        language: *sources.language,
        keys: !scheme.touch() && !scheme.controller(),
        page: commander.page,
        family: commander
            .family
            .unwrap_or_else(|| bonds::in_work(&sources.build)),
    });
    if *shown == face {
        return;
    }
    let scrolled = grid.iter().next().map_or(Vec2::ZERO, |scroll| scroll.0);
    for screen in &old {
        commands.entity(screen).despawn();
    }
    *shown = face;
    let Some(face) = face else {
        return;
    };
    let shape = face.shape;
    commands
        .spawn((Screen, Name::new("Commander"), kit::veil(285)))
        .with_children(|veil| {
            veil.spawn((
                Frame::Panel,
                Node {
                    width: shape.pick(px(1090), percent(98), percent(97)),
                    height: shape.pick(px(640), percent(98), percent(97)),
                    max_width: percent(98),
                    max_height: percent(98),
                    flex_direction: if shape == Shape::Tall {
                        FlexDirection::Column
                    } else {
                        FlexDirection::Row
                    },
                    column_gap: px(shape.pick(26, 14, 0)),
                    row_gap: px(12),
                    padding: Frame::Panel
                        .room(shape.pick(15.0, 6.0, 6.0), shape.pick(13.0, 5.0, 6.0)),
                    ..default()
                },
            ))
            .with_children(|panel| {
                who(panel, &assets, &sources, shape);
                panel
                    .spawn(Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_width: px(0),
                        min_height: px(0),
                        ..kit::column(shape.pick(14.0, 8.0, 10.0))
                    })
                    .with_children(|side| {
                        tabs(side, &face);
                        match face.page {
                            Page::Attributes => attributes::page(side, &sources, shape),
                            Page::Bonds => {
                                bonds::page(side, &sources, shape, face.family, scrolled)
                            }
                            Page::Armoury => armoury::page(side, &sources, shape),
                        }
                        if shape == Shape::Tall {
                            back(side, &face);
                        }
                    });
            });
        });
}

/// Who he is and the two gifts he was born with.
fn who(panel: &mut ChildSpawnerCommands, assets: &AssetServer, sources: &Sources, shape: Shape) {
    let language = *sources.language;
    let kind = sources.hero.kind;
    let hero = &HEROES[kind.index()];
    let name = hero_name(language, kind);
    let level = format!(
        "{} {}",
        language.pick("Level", "等级"),
        sources.vitals.level
    );
    let picture = format!("hero_{}", hero.id);
    if shape == Shape::Tall {
        panel.spawn(kit::row(12.0)).with_children(|who| {
            kit::medal(who, 66.0, picture, ());
            who.spawn(kit::column(2.0)).with_children(|text| {
                text.spawn(kit::title(name, 24.0, kit::GOLD));
                text.spawn(words(level, 15.0, kit::SOFT));
            });
        });
        return;
    }
    panel
        .spawn(Node {
            width: px(shape.pick(262, 178, 0)),
            flex_shrink: 0.0,
            align_items: if shape == Shape::Low {
                AlignItems::Center
            } else {
                AlignItems::Stretch
            },
            ..kit::column(shape.pick(12.0, 6.0, 0.0))
        })
        .with_children(|who| {
            if shape == Shape::Low {
                kit::medal(who, 92.0, picture, ());
            } else {
                let frame = Frame::card(hero.rarity);
                who.spawn((
                    frame,
                    Node {
                        height: px(284),
                        flex_shrink: 0.0,
                        padding: frame.room(4.0, 4.0),
                        ..default()
                    },
                ))
                .with_child(portrait(assets, hero.id, Vec2::new(230.0, 252.0)));
            }
            who.spawn(Node {
                align_items: if shape == Shape::Low {
                    AlignItems::Center
                } else {
                    AlignItems::Start
                },
                ..kit::column(1.0)
            })
            .with_children(|text| {
                text.spawn((
                    kit::title(name, shape.pick(25.0, 18.0, 0.0), kit::GOLD),
                    Name::new("Commander name"),
                ));
                text.spawn(words(level, shape.pick(15.0, 13.0, 0.0), kit::SOFT));
            });
            gifts(who, sources, shape);
        });
}

fn gifts(parent: &mut ChildSpawnerCommands, sources: &Sources, shape: Shape) {
    let language = *sources.language;
    let kind = sources.hero.kind;
    let id = HEROES[kind.index()].id;
    let cooldown = effective_ultimate_cooldown(kind);
    let gifts = [
        (
            format!("passive_{id}"),
            passive_name(language, kind).to_owned(),
            passive_effect(language, kind),
        ),
        (
            format!("ultimate_{id}"),
            ultimate_name(language, kind).to_owned(),
            format!(
                "{} {}",
                ultimate_effect(language, kind),
                if language.is_chinese() {
                    format!("冷却 {cooldown:.0} 秒，自动释放。")
                } else {
                    format!("Every {cooldown:.0} s, by itself.")
                }
            ),
        ),
    ];
    for (icon, name, text) in gifts {
        let mut gift = parent.spawn((
            Node {
                width: percent(100),
                align_items: if shape == Shape::Low {
                    AlignItems::Center
                } else {
                    AlignItems::Start
                },
                column_gap: px(shape.pick(10, 8, 11)),
                ..default()
            },
            Interaction::default(),
        ));
        if shape == Shape::Low {
            gift.insert(Hint::new(name.clone(), text.clone()));
        }
        gift.with_children(|gift| {
            kit::tile(gift, shape.pick(46.0, 38.0, 50.0), icon, Pickable::IGNORE);
            gift.spawn(Node {
                flex_basis: px(0),
                flex_grow: 1.0,
                ..kit::column(1.0)
            })
            .with_children(|side| {
                side.spawn(kit::title(name, shape.pick(16.0, 14.0, 17.0), kit::PAPER));
                if shape != Shape::Low {
                    kit::prose(side, &text, shape.pick(13.5, 0.0, 14.5), kit::SOFT);
                }
            });
        });
    }
}

fn tabs(side: &mut ChildSpawnerCommands, face: &Face) {
    let shape = face.shape;
    let pick = |en, zh| face.language.pick(en, zh);
    side.spawn(Node {
        flex_shrink: 0.0,
        ..kit::row(shape.pick(8.0, 6.0, 6.0))
    })
    .with_children(|row| {
        for (page, label, key) in [
            (Page::Attributes, pick("Attributes", "属性"), "C"),
            (Page::Bonds, pick("Bonds", "羁绊"), "H"),
            (Page::Armoury, pick("Equipment", "装备"), "I"),
        ] {
            let mut node = kit::row(6.0);
            node.justify_content = JustifyContent::Center;
            node.min_height = px(shape.pick(42, 38, 42));
            node.padding = UiRect::horizontal(px(shape.pick(18, 12, 8)));
            node.flex_grow = if shape == Shape::Tall { 1.0 } else { 0.0 };
            node.flex_shrink = 0.0;
            let mut tab = row.spawn((
                Press::Plain,
                Frame::Button,
                node,
                Do::Turn(page),
                Name::new(format!("Commander page {label}")),
            ));
            if page == face.page {
                tab.insert(kit::Lit);
            }
            tab.with_children(|tab| {
                tab.spawn(kit::title(
                    label,
                    shape.pick(17.0, 14.0, 16.0),
                    if page == face.page {
                        kit::GOLD
                    } else {
                        kit::SOFT
                    },
                ));
                if face.keys {
                    tab.spawn(words(key, 12.0, kit::SOFT));
                }
            });
        }
        if shape != Shape::Tall {
            row.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            back(row, face);
        }
    });
}

fn back(parent: &mut ChildSpawnerCommands, face: &Face) {
    let shape = face.shape;
    kit::button(
        parent,
        Press::Gold,
        format!(
            "{}{}",
            face.language.pick("Back into battle", "返回战斗"),
            if face.keys { "  (Esc)" } else { "" }
        ),
        None,
        Node {
            min_height: px(shape.pick(42, 34, 48)),
            ..default()
        },
        (Do::Leave, kit::Back, Name::new("Commander close")),
    );
}

/// A page that can be moved up and down when it is higher than its place.
fn sheet(gap: f32) -> impl Bundle {
    (
        kit::Scroll::default(),
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            overflow: Overflow::scroll_y(),
            ..kit::column(gap)
        },
    )
}

/// The heading of a part of a page.
fn heading(parent: &mut ChildSpawnerCommands, text: &str, shape: Shape) {
    parent.spawn((
        Node {
            width: percent(100),
            padding: UiRect::bottom(px(3)),
            border: UiRect::bottom(px(1)),
            flex_shrink: 0.0,
            ..default()
        },
        BorderColor::all(kit::LINE),
        children![kit::title(text, shape.pick(16.0, 13.5, 16.0), kit::GOLD)],
    ));
}

#[cfg(test)]
mod tests;
