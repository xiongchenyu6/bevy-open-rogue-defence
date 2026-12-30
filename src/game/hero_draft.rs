//! The commanders who offer themselves: what each of them brings and how the cards lie in every
//! shape of window. Who comes and what the choice does is decided in `hero.rs`.
use super::{HeroChoiceButton, HeroOffer, HeroState, StayButton};
use crate::game::{
    ControlScheme, GameLanguage, HeroKind, RecruitmentProgress, RecruitmentSource, SelectedHero,
    SkillId,
    asset_readiness::Needed,
    basic_attack_details::weapon_name,
    content::{Attribute, HEROES, SKILLS},
    hero_abilities::{passive_effect, passive_name, ultimate_effect, ultimate_name},
    kit::{self, Arrive, Frame, Hint, Press, Raise, Shape, words},
    localization::{hero_name, skill_name},
    settings, skill_details,
};
use bevy::prelude::*;

/// Opens a card that lies folded; on small windows only one lies open.
#[derive(Component)]
pub(super) struct Unfold(pub(super) HeroOffer);

/// The table is laid again when any of this changes.
#[derive(PartialEq, Clone, Copy)]
pub(super) struct Face {
    root: Entity,
    shape: Shape,
    language: GameLanguage,
    keys: bool,
    /// the card that lies open where there is no room for all of them
    open: Option<HeroOffer>,
    /// who has the command and may keep it
    stays: Option<HeroKind>,
}

/// Nobody chooses among blank cards: the portraits are there before the battle begins.
pub(super) fn invite(assets: Res<AssetServer>, mut needed: ResMut<Needed>) {
    let portraits = HEROES
        .iter()
        .map(|hero| assets.load::<Image>(file(hero.id)).untyped());
    needed.0.insert("portraits", portraits.collect());
}

fn file(id: &str) -> String {
    format!("ui/portraits/{id}.webp")
}

/// The upper part of a painted portrait, as much of it as `size` has room for.
pub(in crate::game) fn portrait(assets: &AssetServer, id: &str, size: Vec2) -> impl Bundle {
    /// what every portrait measures
    const WHOLE: Vec2 = Vec2::new(640.0, 800.0);
    let shape = size.x / size.y;
    let rect = if shape > WHOLE.x / WHOLE.y {
        let high = WHOLE.x / shape;
        let top = (WHOLE.y - high).min(24.0);
        Rect::new(0.0, top, WHOLE.x, top + high)
    } else {
        let wide = WHOLE.y * shape;
        let left = (WHOLE.x - wide) * 0.5;
        Rect::new(left, 0.0, left + wide, WHOLE.y)
    };
    (
        ImageNode {
            image: assets.load(file(id)),
            rect: Some(rect),
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        Node {
            width: px(size.x),
            height: px(size.y),
            flex_shrink: 0.0,
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
        Pickable::IGNORE,
    )
}

#[expect(clippy::too_many_arguments, reason = "everything the cards speak of")]
pub(super) fn lay(
    mut commands: Commands,
    assets: Res<AssetServer>,
    shape: Res<Shape>,
    scheme: Res<ControlScheme>,
    language: Res<GameLanguage>,
    state: Res<HeroState>,
    progress: Res<RecruitmentProgress>,
    leader: Res<SelectedHero>,
    mut laid: Local<Option<Face>>,
) {
    let face = state.root.map(|root| Face {
        root,
        shape: *shape,
        language: *language,
        keys: !scheme.touch() && !scheme.controller(),
        open: state.preview.filter(|_| *shape != Shape::Wide),
        stays: progress.pending.map(|_| leader.kind),
    });
    if *laid == face {
        return;
    }
    let again = laid.is_some_and(|laid| face.is_some_and(|face| face.root == laid.root));
    *laid = face;
    let Some(face) = face else {
        return;
    };
    let (shape, language) = (face.shape, face.language);
    commands
        .entity(face.root)
        .despawn_children()
        .with_children(|table| {
            table
                .spawn(kit::at(auto(), px(14), px(14), auto()))
                .with_children(|corner| {
                    settings::medal(corner, language, shape.pick(46.0, 38.0, 44.0))
                });
            head(table, &face, progress.pending, &leader);
            let offers = &state.offers;
            if shape == Shape::Wide {
                table
                    .spawn(Node {
                        column_gap: px(24),
                        margin: UiRect::top(px(10)),
                        ..default()
                    })
                    .with_children(|row| {
                        for (index, offer) in offers.iter().enumerate() {
                            let frame = Frame::card(HEROES[offer.kind.index()].rarity);
                            let mut card = row.spawn((
                                Raise::default(),
                                frame,
                                HeroChoiceButton(*offer),
                                Name::new(format!("Commander card {index}")),
                                Node {
                                    width: px(344),
                                    // the number of the key hangs on the lower edge
                                    padding: frame.room(6.0, 6.0).with_bottom(px(24)),
                                    ..kit::column(11.0)
                                },
                            ));
                            if !again {
                                card.insert(Arrive::after(index as f32 * 0.08));
                            }
                            card.with_children(|card| {
                                whole(card, &assets, offer, &face);
                                if face.keys {
                                    kit::number_key(card, index + 1);
                                }
                            });
                        }
                    });
                stay(table, &face);
                return;
            }
            // one card lies open, the others beside or under it are folded
            let open = face.open.unwrap_or(offers[0]);
            let frame = Frame::card(HEROES[open.kind.index()].rarity);
            table
                .spawn(Node {
                    width: percent(97),
                    flex_direction: if shape == Shape::Low {
                        FlexDirection::Row
                    } else {
                        FlexDirection::Column
                    },
                    column_gap: px(12),
                    row_gap: px(9),
                    margin: UiRect::top(px(shape.pick(0, 6, 12))),
                    ..default()
                })
                .with_children(|place| {
                    place
                        .spawn(Node {
                            flex_direction: if shape == Shape::Low {
                                FlexDirection::Column
                            } else {
                                FlexDirection::Row
                            },
                            width: shape.pick(auto(), px(250), percent(100)),
                            flex_shrink: 0.0,
                            column_gap: px(8),
                            row_gap: px(8),
                            ..default()
                        })
                        .with_children(|list| {
                            for offer in offers {
                                folded(list, offer, *offer == open, &face);
                            }
                            if shape == Shape::Low {
                                stay(list, &face);
                            }
                        });
                    place
                        .spawn((
                            frame,
                            Node {
                                flex_grow: 1.0,
                                min_width: px(0),
                                padding: frame.room(6.0, 5.0),
                                ..kit::column(9.0)
                            },
                        ))
                        .with_children(|card| {
                            whole(card, &assets, &open, &face);
                            card.spawn(Node {
                                width: percent(100),
                                ..kit::row(8.0)
                            })
                            .with_children(|ways| {
                                if shape == Shape::Tall {
                                    stay(ways, &face);
                                }
                                kit::button(
                                    ways,
                                    Press::Gold,
                                    language.pick("Take command", "由其出战"),
                                    None,
                                    Node {
                                        flex_grow: 1.0,
                                        min_height: px(shape.pick(0, 38, 50)),
                                        padding: UiRect::axes(px(10), px(6)),
                                        ..default()
                                    },
                                    (HeroChoiceButton(open), Name::new("Commander card 0")),
                                );
                            });
                        });
                });
        });
}

/// Nobody has to be taken.
fn stay(parent: &mut ChildSpawnerCommands, face: &Face) {
    let (shape, language) = (face.shape, face.language);
    let Some(leader) = face.stays else {
        return;
    };
    let name = hero_name(language, leader);
    let label = format!(
        "{}{}",
        if language.is_chinese() {
            format!("仍由{name}指挥")
        } else {
            format!("Keep {name}")
        },
        if face.keys { "  (V)" } else { "" }
    );
    kit::button(
        parent,
        Press::Plain,
        label,
        None,
        Node {
            min_height: px(shape.pick(42, 38, 50)),
            margin: UiRect::top(px(shape.pick(12, 0, 0))),
            padding: UiRect::axes(px(shape.pick(18, 10, 10)), px(6)),
            ..default()
        },
        (
            StayButton,
            kit::Back,
            Hint::new(
                language.pick("Nobody new", "暂不更换"),
                language.pick(
                    "The call stays with you as a golden fruit: with it you can call them again whenever you want.",
                    "这次机会会化为一枚黄金果实，之后随时可以再次招募。",
                ),
            ),
            Name::new("Commander stays"),
        ),
    );
}

fn head(
    table: &mut ChildSpawnerCommands,
    face: &Face,
    pending: Option<RecruitmentSource>,
    leader: &SelectedHero,
) {
    let (shape, language) = (face.shape, face.language);
    let heading = match pending {
        None => language
            .pick("Who holds the gate?", "谁来守城？")
            .to_owned(),
        Some(RecruitmentSource::Milestone(level)) if language.is_chinese() => {
            format!("{level} 级：新的指挥官")
        }
        Some(RecruitmentSource::Milestone(level)) => format!("Level {level}: a new commander"),
        Some(RecruitmentSource::Fruit) => language
            .pick(
                "A golden fruit calls a new commander",
                "黄金果实：新的指挥官",
            )
            .to_owned(),
    };
    table.spawn((
        kit::title(heading, shape.pick(34.0, 22.0, 25.0), kit::GOLD),
        kit::lifted(),
        TextLayout::justify(Justify::Center),
        Name::new("Commander heading"),
    ));
    if pending.is_some() {
        let old = hero_name(language, leader.kind);
        // on a monitor the height is short, not the width
        let apart = shape.pick(" ", "\n", "\n");
        table.spawn((
            words(
                if language.is_chinese() {
                    format!("新指挥官接替{old}，保留全部技能与羁绊。\n同时继承{old} 45% 的属性、武器与终极技能威力。")
                } else {
                    format!("Whoever you choose leads from now on and keeps all skills and bonds.{apart}{old} lives on in them: 45% of the attributes, the weapon and the ultimate.")
                },
                shape.pick(16.0, 13.0, 14.0),
                kit::PAPER,
            ),
            TextLayout::justify(Justify::Center),
            kit::lifted(),
            Node {
                max_width: percent(94),
                margin: UiRect::top(px(shape.pick(6, 2, 4))),
                ..default()
            },
        ));
    }
}

/// What he fights with, in a word.
fn calling(language: GameLanguage, offer: &HeroOffer) -> String {
    let main = match HEROES[offer.kind.index()].primary {
        Attribute::Strength => language.pick("Strength", "力量"),
        Attribute::Agility => language.pick("Agility", "敏捷"),
        Attribute::Intelligence => language.pick("Intelligence", "智力"),
    };
    format!("{main} · {}", weapon_name(language, offer.kind))
}

/// The three gifts of a commander: picture, name, words.
fn gifts(language: GameLanguage, offer: &HeroOffer) -> [(String, String, String); 3] {
    let hero = &HEROES[offer.kind.index()];
    let skill = SkillId(
        SKILLS
            .iter()
            .position(|skill| skill.id == offer.starting_skill)
            .expect("a starting skill is a skill") as u8,
    );
    let rank = hero.rarity.starting_skill_rank();
    let mut first = skill_name(language, skill);
    if rank > 1 {
        first = if language.is_chinese() {
            format!("{first} · {rank} 级")
        } else {
            format!("{first}, rank {rank}")
        };
    }
    [
        (
            offer.starting_skill.to_owned(),
            first,
            skill_details::sentence(language, skill).to_owned(),
        ),
        (
            format!("passive_{}", hero.id),
            passive_name(language, offer.kind).to_owned(),
            passive_effect(language, offer.kind),
        ),
        (
            format!("ultimate_{}", hero.id),
            ultimate_name(language, offer.kind).to_owned(),
            ultimate_effect(language, offer.kind).to_owned(),
        ),
    ]
}

/// Everything about a commander.
fn whole(card: &mut ChildSpawnerCommands, assets: &AssetServer, offer: &HeroOffer, face: &Face) {
    let (shape, language) = (face.shape, face.language);
    let id = HEROES[offer.kind.index()].id;
    let name = |parent: &mut ChildSpawnerCommands| {
        parent.spawn(kit::column(0.0)).with_children(|text| {
            text.spawn(kit::title(
                hero_name(language, offer.kind),
                shape.pick(25.0, 19.0, 23.0),
                kit::PAPER,
            ));
            text.spawn(words(
                calling(language, offer),
                shape.pick(14.5, 12.5, 14.0),
                kit::SOFT,
            ));
        });
    };
    if shape == Shape::Low {
        card.spawn(Node {
            column_gap: px(12),
            flex_grow: 1.0,
            ..default()
        })
        .with_children(|row| {
            row.spawn(portrait(assets, id, Vec2::new(150.0, 214.0)));
            row.spawn(Node {
                flex_basis: px(0),
                flex_grow: 1.0,
                ..kit::column(6.0)
            })
            .with_children(|side| {
                name(side);
                for gift in gifts(language, offer) {
                    line(side, gift, 36.0, 12.5);
                }
            });
        });
        return;
    }
    // as wide as the card, not a width of its own: a card that measures the same in the narrow trial
    // pass of the layout as in the real one would keep the height of the narrow one
    let size = shape.pick(Vec2::new(310.0, 236.0), Vec2::ZERO, Vec2::new(340.0, 236.0));
    card.spawn(portrait(assets, id, size))
        .entry::<Node>()
        .and_modify(|mut node| node.width = percent(100));
    name(card);
    for gift in gifts(language, offer) {
        line(card, gift, shape.pick(48.0, 0.0, 46.0), 14.0);
    }
}

fn line(
    parent: &mut ChildSpawnerCommands,
    (icon, name, text): (String, String, String),
    side: f32,
    size: f32,
) {
    parent
        .spawn(Node {
            width: percent(100),
            align_items: AlignItems::Start,
            column_gap: px(10),
            ..default()
        })
        .with_children(|gift| {
            kit::tile(gift, side, icon, Pickable::IGNORE);
            gift.spawn(Node {
                flex_basis: px(0),
                flex_grow: 1.0,
                ..kit::column(1.0)
            })
            .with_children(|words| {
                words.spawn(kit::title(name, size * 1.14, kit::GOLD));
                kit::prose(words, &text, size, kit::PAPER);
            });
        });
}

/// A card of which only the name is seen.
fn folded(list: &mut ChildSpawnerCommands, offer: &HeroOffer, open: bool, face: &Face) {
    let language = face.language;
    let tall = face.shape == Shape::Tall;
    let hero = &HEROES[offer.kind.index()];
    let mut card = list.spawn((
        Press::Plain,
        Frame::Button,
        Unfold(*offer),
        Name::new(format!("Look at {}", hero.id)),
        Node {
            flex_direction: if tall {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            },
            flex_basis: if tall { px(0) } else { auto() },
            flex_grow: if tall { 1.0 } else { 0.0 },
            align_items: AlignItems::Center,
            column_gap: px(11),
            row_gap: px(4),
            padding: Frame::Button.room(5.0, 5.0),
            ..default()
        },
    ));
    if open {
        card.insert(kit::Lit);
    }
    card.with_children(|card| {
        kit::medal(card, 58.0, format!("hero_{}", hero.id), Pickable::IGNORE);
        card.spawn(kit::column(1.0)).with_children(|text| {
            text.spawn((
                kit::title(
                    hero_name(language, offer.kind),
                    if tall { 14.0 } else { 16.0 },
                    if open { kit::GOLD } else { kit::PAPER },
                ),
                TextLayout::justify(if tall { Justify::Center } else { Justify::Left }),
            ));
            if !tall {
                text.spawn(words(calling(language, offer), 12.5, kit::SOFT));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(window: Vec2, language: GameLanguage) -> App {
        let mut app = kit::bench::app(window, language);
        app.init_resource::<HeroState>()
            .init_resource::<RecruitmentProgress>()
            .init_resource::<SelectedHero>()
            .add_systems(PostUpdate, lay.before(kit::Look));
        app
    }

    fn deal(app: &mut App, offers: &[HeroOffer], pending: Option<RecruitmentSource>) {
        let world = app.world_mut();
        world.resource_mut::<RecruitmentProgress>().pending = pending;
        world.resource_scope(|world, mut state: Mut<HeroState>| {
            if let Some(old) = state.root.take() {
                world.despawn(old);
            }
            state.open(&mut world.commands(), offers.to_vec());
        });
        world.flush();
    }

    #[test]
    fn every_commander_can_be_read_and_taken_in_every_window_and_language() {
        let mut faults = Vec::new();
        for window in kit::bench::WINDOWS {
            for language in GameLanguage::ALL {
                let mut app = app(window, language);
                let kinds = |kinds: [HeroKind; 3]| {
                    kinds.map(|kind| HeroOffer {
                        kind,
                        starting_skill: HEROES[kind.index()].starting_skill_pool[0],
                    })
                };
                use HeroKind::*;
                for (offers, pending) in [
                    (kinds([StormSavant, EmberRanger, StoneWarden]), None),
                    (
                        kinds([TideWalker, StarWagerer, FrostOracle]),
                        Some(RecruitmentSource::Milestone(10)),
                    ),
                    (
                        kinds([SpiritKeeper, IronBerserker, RiftDancer]),
                        Some(RecruitmentSource::Fruit),
                    ),
                    (
                        kinds([GroveArtificer, SolarVanguard, VoidReaper]),
                        Some(RecruitmentSource::Milestone(40)),
                    ),
                ] {
                    deal(&mut app, &offers, pending);
                    for looked_at in &offers {
                        app.world_mut().resource_mut::<HeroState>().preview = Some(*looked_at);
                        faults.extend(kit::bench::check(&mut app, "Commander card 0"));
                        let world = app.world_mut();
                        let taken: Vec<_> = world
                            .query::<&HeroChoiceButton>()
                            .iter(world)
                            .map(|card| card.0)
                            .collect();
                        assert!(taken.contains(looked_at));
                        assert_eq!(taken.len(), Shape::of(window).pick(3, 1, 1));
                        let stays = kit::bench::shows(&mut app, "Commander stays");
                        assert_eq!(
                            stays,
                            pending.is_some(),
                            "only a second one can be declined"
                        );
                    }
                }
            }
        }
        kit::bench::none(faults);
    }
}
