//! What he carries, and the six greater pieces the smith makes of it.
use super::{attributes::shelf, *};
use crate::game::{RecipeId, crafting::Ingredient};

pub(super) fn page(parent: &mut ChildSpawnerCommands, sources: &Sources, shape: Shape) {
    let language = *sources.language;
    let pick = |en, zh| language.pick(en, zh);
    let small = shape.pick(14.5, 12.5, 14.0);
    parent
        .spawn(sheet(shape.pick(13.0, 8.0, 12.0)))
        .with_children(|page| {
            heading(page, pick("Carried", "已装备"), shape);
            let goods = sources.effects.equipment();
            let pieces = sources.forge.equipment();
            if goods.is_empty() && pieces.is_empty() {
                page.spawn(words(
                    pick(
                        "Nothing yet. The traders of the black market sell equipment for skulls.",
                        "暂无装备。黑市商人出售装备，只收骷髅。",
                    ),
                    small,
                    kit::SOFT,
                ));
            } else {
                shelf(page, |shelf| {
                    let side = shape.pick(58.0, 46.0, 52.0);
                    for piece in pieces {
                        kit::tile(
                            shelf,
                            side,
                            piece.id(),
                            (
                                kit::Worth(piece.rarity()),
                                Interaction::default(),
                                Hint::new(piece.name(language), whole(piece, language)),
                            ),
                        );
                    }
                    for good in goods {
                        kit::tile(
                            shelf,
                            side,
                            good.id(),
                            (
                                kit::Worth(good.build_rarity()),
                                Interaction::default(),
                                Hint::new(good.name(language), good.effect_text(language)),
                            ),
                        );
                    }
                });
            }
            heading(page, pick("Greater pieces", "合成装备"), shape);
            kit::prose(
                page,
                pick(
                    "Carry all parts, and the smith at the gate joins them at once, for nothing. The piece keeps what its parts do.",
                    "集齐全部部件后，城门铁匠会立即免费铸成，并保留各部件的效果。",
                ),
                small,
                kit::SOFT,
            );
            page.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                flex_shrink: 0.0,
                column_gap: percent(2),
                row_gap: px(shape.pick(12, 7, 10)),
                ..default()
            })
            .with_children(|list| {
                for piece in RecipeId::ALL {
                    recipe(list, sources, shape, piece);
                }
            });
        });
}

/// What a greater piece does: its own gift after those of its parts.
fn whole(piece: RecipeId, language: GameLanguage) -> String {
    let mut lines = vec![piece.bonus(language).to_owned()];
    for part in piece.ingredients() {
        match part {
            Ingredient::Gear(item) => lines.push(item.effect_text(language).to_owned()),
            Ingredient::Crafted(piece) => lines.push(whole(*piece, language)),
        }
    }
    lines.join("\n")
}

fn recipe(list: &mut ChildSpawnerCommands, sources: &Sources, shape: Shape, piece: RecipeId) {
    let language = *sources.language;
    let made = sources.forge.acquired(piece);
    let part = shape.pick(42.0, 32.0, 38.0);
    let name = || {
        kit::title(
            format!("{}{}", piece.name(language), if made { "  ✓" } else { "" }),
            shape.pick(16.0, 13.5, 15.5),
            if made { kit::GOLD } else { kit::PAPER },
        )
    };
    list.spawn((
        Frame::Plain,
        Node {
            width: if shape == Shape::Tall {
                percent(100)
            } else {
                // two and their gap are a little less than the whole: rounded up they would not fit
                percent(48.8)
            },
            flex_shrink: 0.0,
            padding: Frame::Plain.room(6.0, 5.0),
            ..kit::column(shape.pick(7.0, 4.0, 6.0))
        },
    ))
    .with_children(|card| {
        card.spawn(kit::row(5.0)).with_children(|row| {
            for ingredient in piece.ingredients() {
                let mine = made || sources.forge.has_ingredient(*ingredient, &sources.effects);
                let text = match ingredient {
                    Ingredient::Gear(item) => item.effect_text(language),
                    Ingredient::Crafted(piece) => piece.bonus(language),
                };
                let tile = kit::tile(
                    row,
                    part,
                    ingredient.id(),
                    (
                        Interaction::default(),
                        Hint::new(ingredient.name(language), text),
                    ),
                );
                if !mine {
                    row.commands().entity(tile).insert(kit::Shaded);
                }
            }
            row.spawn(kit::title("→", part * 0.5, kit::SOFT));
            let tile = kit::tile(
                row,
                part * 1.2,
                piece.id(),
                (
                    kit::Worth(piece.rarity()),
                    Interaction::default(),
                    Hint::new(piece.name(language), whole(piece, language)),
                ),
            );
            if !made {
                row.commands().entity(tile).insert(kit::Shaded);
            }
            // beside the pictures, unless the plates are as narrow as on a lying phone
            if shape != Shape::Low {
                row.spawn((
                    name(),
                    Node {
                        margin: UiRect::left(px(6)),
                        ..default()
                    },
                ));
            }
        });
        if shape == Shape::Low {
            card.spawn(name());
        }
        kit::prose(
            card,
            piece.bonus(language),
            shape.pick(14.0, 12.0, 13.5),
            kit::SOFT,
        );
    });
}
