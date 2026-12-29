//! The bonds: families of cards, what each card gives, and what a family gives when it grows.
use super::*;
use crate::game::{localization::bond_name, progression::bond_stage_requirement};

/// The grid of all families; keeps its place when another one is looked at.
#[derive(Component)]
pub(super) struct Families;

fn size(family: BondId) -> usize {
    family.definition().members.len()
}

fn owned(build: &PlayerBuild, family: BondId) -> usize {
    usize::from(build.bond(family))
}

fn parent_done(build: &PlayerBuild, family: BondId) -> bool {
    family
        .definition()
        .prerequisite
        .is_none_or(|parent| build.bond_complete(parent))
}

fn stage_reached(session: &GameSession, family: BondId) -> bool {
    bond_stage_requirement(family)
        .is_none_or(|(level, seconds)| session.level >= level || session.elapsed >= seconds)
}

/// How near to the front a family stands: begun, finished, open, closed.
fn rank(build: &PlayerBuild, session: &GameSession, family: BondId) -> u8 {
    match owned(build, family) {
        some if some >= size(family) => 1,
        some if some > 0 => 0,
        _ if parent_done(build, family) && stage_reached(session, family) => 2,
        _ => 3,
    }
}

/// The family he has the largest part of without having all of it.
pub(super) fn in_work(build: &PlayerBuild) -> BondId {
    BondId::ALL
        .into_iter()
        .filter(|family| (1..size(*family)).contains(&owned(build, *family)))
        .max_by_key(|family| {
            (
                owned(build, *family) * 100 / size(*family),
                *family == BondId::Journey,
            )
        })
        .unwrap_or(BondId::Journey)
}

pub(super) fn page(
    parent: &mut ChildSpawnerCommands,
    sources: &Sources,
    shape: Shape,
    chosen: BondId,
    scrolled: Vec2,
) {
    let (language, build, session) = (*sources.language, &*sources.build, &*sources.session);
    let mut families = BondId::ALL;
    families.sort_by_key(|family| rank(build, session, *family));
    let tile = shape.pick(56.0, 44.0, 43.0);
    let columns = shape.pick(5.0, 4.0, 7.0);
    let gap = shape.pick(9.0, 7.0, 6.0);
    parent
        .spawn(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            flex_direction: if shape == Shape::Tall {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            },
            column_gap: px(shape.pick(24, 14, 0)),
            row_gap: px(12),
            ..default()
        })
        .with_children(|page| {
            page.spawn((
                Families,
                kit::Scroll::default(),
                ScrollPosition(scrolled),
                Node {
                    width: px(columns * tile + (columns - 1.0) * gap),
                    max_height: percent(100),
                    flex_shrink: 0.0,
                    flex_wrap: FlexWrap::Wrap,
                    align_content: AlignContent::Start,
                    align_self: if shape == Shape::Tall {
                        AlignSelf::Center
                    } else {
                        AlignSelf::Start
                    },
                    column_gap: px(gap),
                    row_gap: px(shape.pick(6, 4, 4)),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
            ))
            .with_children(|grid| {
                for family in families {
                    let (have, all) = (owned(build, family), size(family));
                    grid.spawn(Node {
                        width: px(tile),
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        ..kit::column(0.0)
                    })
                    .with_children(|cell| {
                        let button = kit::tile(
                            cell,
                            tile,
                            family.definition().id,
                            (
                                Press::Slot,
                                Do::Look(family),
                                Name::new(format!("Bond family {}", family.definition().id)),
                            ),
                        );
                        if family == chosen {
                            cell.commands().entity(button).insert(kit::Lit);
                        }
                        if rank(build, session, family) == 3 {
                            cell.commands().entity(button).insert(kit::Shaded);
                        }
                        cell.spawn(words(
                            format!("{have}/{all}"),
                            shape.pick(13.0, 11.0, 11.5),
                            if have >= all {
                                kit::GOLD
                            } else if have > 0 {
                                kit::PAPER
                            } else {
                                kit::SOFT
                            },
                        ));
                    });
                }
            });
            page.spawn(sheet(shape.pick(11.0, 7.0, 9.0)))
                .with_children(|page| family(page, language, build, session, shape, chosen));
        });
}

/// Everything about one family.
fn family(
    page: &mut ChildSpawnerCommands,
    language: GameLanguage,
    build: &PlayerBuild,
    session: &GameSession,
    shape: Shape,
    family: BondId,
) {
    let small = shape.pick(14.5, 12.5, 14.0);
    let have = owned(build, family);
    let def = family.definition();
    page.spawn(Node {
        flex_shrink: 0.0,
        justify_content: JustifyContent::SpaceBetween,
        ..kit::row(10.0)
    })
    .with_children(|head| {
        head.spawn((
            kit::title(
                bond_name(language, family),
                shape.pick(22.0, 17.0, 20.0),
                kit::GOLD,
            ),
            Name::new("Bond family name"),
        ));
        head.spawn(kit::title(
            format!("{have} / {}", size(family)),
            shape.pick(18.0, 14.0, 17.0),
            kit::PAPER,
        ));
    });
    for (met, text) in conditions(language, build, session, family) {
        page.spawn(words(text, small, if met { kit::SOFT } else { kit::RED }));
    }
    for bonus in def.bonuses {
        let reached = have >= usize::from(bonus.required);
        page.spawn((
            Frame::Plain,
            Node {
                align_items: AlignItems::Start,
                flex_shrink: 0.0,
                padding: UiRect::axes(px(12), px(8)),
                ..kit::row(10.0)
            },
        ))
        .with_children(|line| {
            line.spawn(kit::title(
                if reached {
                    "✓".to_owned()
                } else {
                    bonus.required.to_string()
                },
                shape.pick(18.0, 14.0, 17.0),
                if reached { kit::GREEN } else { kit::GOLD },
            ));
            line.spawn(Node {
                flex_basis: px(0),
                flex_grow: 1.0,
                ..default()
            })
            .with_children(|text| {
                kit::prose(
                    text,
                    language.pick(bonus.description_en, bonus.description),
                    small,
                    if reached { kit::PAPER } else { kit::SOFT },
                );
            });
        });
    }
    for card in def.members {
        let mine = build.owned_bond_cards[card.index()];
        let card = card.definition();
        page.spawn(Node {
            align_items: AlignItems::Start,
            flex_shrink: 0.0,
            ..kit::row(11.0)
        })
        .with_children(|line| {
            let tile = kit::tile(
                line,
                shape.pick(48.0, 38.0, 46.0),
                card.id,
                kit::Worth(card.rarity),
            );
            if !mine {
                line.commands().entity(tile).insert(kit::Shaded);
            }
            line.spawn(Node {
                flex_basis: px(0),
                flex_grow: 1.0,
                ..kit::column(1.0)
            })
            .with_children(|text| {
                text.spawn(kit::title(
                    format!(
                        "{}{}",
                        language.pick(card.name_en, card.name),
                        if mine { "  ✓" } else { "" }
                    ),
                    shape.pick(16.0, 13.5, 15.5),
                    if mine { kit::PAPER } else { kit::SOFT },
                ));
                kit::prose(
                    text,
                    language.pick(card.description_en, card.description),
                    small,
                    kit::SOFT,
                );
            });
        });
    }
}

/// What has to be done before cards of a family are dealt, and whether it is.
fn conditions(
    language: GameLanguage,
    build: &PlayerBuild,
    session: &GameSession,
    family: BondId,
) -> Vec<(bool, String)> {
    let mut conditions = Vec::new();
    if let Some(parent) = family.definition().prerequisite {
        let met = parent_done(build, family);
        let name = bond_name(language, parent);
        conditions.push((
            met,
            match (language.is_chinese(), met) {
                (false, true) => format!("Open since {name} is complete"),
                (false, false) => format!("Opens when {name} is complete"),
                (true, true) => format!("已集齐「{name}」，可以抽取"),
                (true, false) => format!("集齐「{name}」后可抽取"),
            },
        ));
    }
    if let Some((level, seconds)) = bond_stage_requirement(family)
        && !stage_reached(session, family)
    {
        let minutes = seconds / 60.0;
        conditions.push((
            false,
            if language.is_chinese() {
                format!("{level} 级或第 {minutes:.0} 分钟后可抽取")
            } else {
                format!("Opens at level {level} or after {minutes:.0} minutes")
            },
        ));
    }
    conditions
}
