//! Beside the bond cards on a monitor: the family of the card that was pointed at last, which of
//! its cards are there already, and what they bring together.
use super::*;
use crate::game::{bond_catalog::BondCardId, controller_input::ControllerFocused};

/// Which card of the hand it speaks of.
#[derive(Component, Default)]
pub(in crate::game::progression) struct FamilyPlate(Option<usize>);

pub(super) fn plate(hand: &mut ChildSpawnerCommands) {
    hand.spawn((
        FamilyPlate::default(),
        Name::new("Bond family"),
        Frame::Tooltip,
        Node {
            width: px(304),
            height: px(CARD.y),
            flex_shrink: 0.0,
            padding: Frame::Tooltip.room(12.0, 10.0),
            ..kit::column(9.0)
        },
    ));
}

pub(in crate::game::progression) fn turn(
    mut commands: Commands,
    teller: Teller,
    cards: Query<(&DraftButton, &Interaction, Has<ControllerFocused>)>,
    mut plates: Query<(Entity, &mut FamilyPlate)>,
) {
    let Ok((entity, mut plate)) = plates.single_mut() else {
        return;
    };
    let index = cards
        .iter()
        .find(|(_, interaction, focused)| *focused || **interaction != Interaction::None)
        .map(|(card, ..)| card.0)
        .or(plate.0)
        .unwrap_or(0);
    if plate.0 == Some(index) {
        return;
    }
    let (family, gets) = match teller.draft.choices.get(index) {
        Some(DraftChoice::Bond(card)) => (card.definition().family, Some(*card)),
        Some(DraftChoice::ReplaceBond { old, .. }) => (*old, None),
        _ => return,
    };
    plate.0 = Some(index);
    commands
        .entity(entity)
        .despawn_children()
        .with_children(|plate| tell(plate, &teller, family, gets));
}

fn tell(
    plate: &mut ChildSpawnerCommands,
    teller: &Teller,
    family: BondId,
    gets: Option<BondCardId>,
) {
    let (language, build) = (*teller.book.language, &*teller.book.build);
    let def = family.definition();
    let (have, all) = (build.bond(family), def.members.len());
    plate.spawn(kit::row(12.0)).with_children(|head| {
        kit::tile(head, 50.0, def.id, Pickable::IGNORE);
        head.spawn(kit::column(1.0)).with_children(|text| {
            text.spawn(kit::title(bond_name(language, family), 20.0, kit::GOLD));
            text.spawn(words(
                if language.is_chinese() {
                    format!("共 {all} 张，已有 {have} 张")
                } else {
                    format!("{have} of its {all} cards are yours")
                },
                14.0,
                kit::SOFT,
            ));
        });
    });
    plate
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(5),
            flex_shrink: 0.0,
            ..kit::row(5.0)
        })
        .with_children(|row| {
            for member in def.members {
                let card = member.definition();
                let tile = kit::tile(
                    row,
                    40.0,
                    card.id,
                    (
                        Interaction::default(),
                        Hint::new(
                            bond_card_name(language, *member),
                            language.pick(card.description_en, card.description),
                        ),
                    ),
                );
                if gets == Some(*member) {
                    row.commands().entity(tile).insert(kit::Lit);
                } else if !build.owns_bond_card(*member) {
                    row.commands().entity(tile).insert(kit::Shaded);
                }
            }
        });
    plate.spawn((
        Node {
            width: percent(100),
            height: px(1),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(kit::LINE),
    ));
    for bonus in def.bonuses {
        let reached = have >= bonus.required;
        plate
            .spawn(Node {
                align_items: AlignItems::Start,
                flex_shrink: 0.0,
                ..kit::row(8.0)
            })
            .with_children(|line| {
                line.spawn((
                    words(
                        if language.is_chinese() {
                            format!("{} 张", bonus.required)
                        } else {
                            format!("{} cards", bonus.required)
                        },
                        14.0,
                        if reached { kit::GREEN } else { kit::GOLD },
                    ),
                    Node {
                        min_width: px(if language.is_chinese() { 38 } else { 56 }),
                        flex_shrink: 0.0,
                        ..default()
                    },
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
                        14.0,
                        if reached { kit::PAPER } else { kit::SOFT },
                    );
                });
            });
    }
}
