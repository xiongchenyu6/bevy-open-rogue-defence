//! What a commander learns for good. It counts in every expedition that begins afterwards.
use super::*;
use crate::game::{
    campaign_progress::{MAX_UPGRADE_LEVEL, UPGRADE_PER_LEVEL},
    controller_input::ControllerDisabled,
    kit::Frame,
};

fn lesson(language: GameLanguage, what: usize) -> (&'static str, &'static str, &'static str) {
    let (icon, english, chinese) = [
        (
            "strength_training",
            ("Strength", "14 life each"),
            ("力量", "每点 14 点生命"),
        ),
        (
            "agility_training",
            ("Agility", "faster attacks and steps"),
            ("敏捷", "提高攻击与移动速度"),
        ),
        (
            "intelligence_training",
            ("Intelligence", "2 spell power each"),
            ("智力", "每点 2 点法术强度"),
        ),
        (
            "vitality",
            ("Life", "to endure more"),
            ("生命", "承受更多伤害"),
        ),
        (
            "attack",
            ("Attack", "for every weapon"),
            ("攻击力", "对所有武器生效"),
        ),
        (
            "insight",
            ("Spell power", "for every skill"),
            ("法术强度", "对所有技能生效"),
        ),
    ][what];
    if language.is_chinese() {
        (icon, chinese.0, chinese.1)
    } else {
        (icon, english.0, english.1)
    }
}

pub(super) fn lay(page: &mut ChildSpawnerCommands, face: &Face, progress: &CampaignProgress) {
    let (shape, language) = (face.shape, face.language);
    page.spawn((
        kit::filled(),
        BackgroundColor(Color::srgba(0.015, 0.025, 0.045, 0.74)),
        Pickable::IGNORE,
    ));
    head(page, face, |left| {
        kit::button(
            left,
            Press::Plain,
            language.pick("Back to the road", "返回大路"),
            None,
            Node {
                min_height: px(shape.pick(46, 38, 44)),
                ..default()
            },
            (
                Do::Turn(Page::Road),
                kit::Back,
                Name::new("Campaign chapters"),
            ),
        );
    });
    page.spawn(Node {
        width: shape.pick(px(1040), percent(96), percent(94)),
        align_items: AlignItems::Center,
        margin: UiRect::top(px(shape.pick(20, 44, 56))),
        ..kit::column(shape.pick(10.0, 6.0, 8.0))
    })
    .with_children(|page| {
        page.spawn((
            kit::title(
                language.pick("Training", "永久强化"),
                shape.pick(38.0, 22.0, 28.0),
                kit::GOLD,
            ),
            kit::lifted(),
        ));
        page.spawn((
            words(
                language.pick(
                    "What is learned here stays for every expedition to come.",
                    "在此学会的一切，将伴随今后的每次远征。",
                ),
                shape.pick(17.0, 13.5, 14.5),
                kit::PAPER,
            ),
            kit::lifted(),
            TextLayout::justify(Justify::Center),
        ));
        worry(page, face, progress);
        page.spawn(Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            justify_content: JustifyContent::Center,
            column_gap: px(shape.pick(16, 10, 8)),
            row_gap: px(shape.pick(16, 10, 8)),
            margin: UiRect::top(px(shape.pick(12, 2, 4))),
            ..default()
        })
        .with_children(|cards| {
            for what in 0..UPGRADE_PER_LEVEL.len() {
                card(cards, face, progress, what);
            }
        });
    });
}

fn card(cards: &mut ChildSpawnerCommands, face: &Face, progress: &CampaignProgress, what: usize) {
    let (shape, language) = (face.shape, face.language);
    let (icon, name, text) = lesson(language, what);
    let level = progress.upgrades[what];
    let gain = |level: u8| format!("+{}", f32::from(level) * UPGRADE_PER_LEVEL[what]);
    cards
        .spawn((
            Frame::Panel,
            Name::new(format!("Campaign upgrade card {what}")),
            Node {
                width: shape.pick(px(330), percent(32), percent(100)),
                padding: UiRect::all(px(shape.pick(20, 11, 11))),
                flex_direction: if shape == Shape::Tall {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                },
                align_items: if shape == Shape::Tall {
                    AlignItems::Center
                } else {
                    AlignItems::Stretch
                },
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(10),
                row_gap: px(shape.pick(12, 6, 6)),
                ..default()
            },
        ))
        .with_children(|card| {
            let cost = progress.upgrade_cost(what);
            let gains = |line: &mut ChildSpawnerCommands| {
                line.spawn(kit::row(6.0)).with_children(|gains| {
                    if level > 0 {
                        gains.spawn(kit::title(
                            gain(level),
                            shape.pick(21.0, 15.0, 16.0),
                            if cost.is_some() { kit::SOFT } else { kit::GOLD },
                        ));
                    }
                    if cost.is_some() {
                        if level > 0 {
                            gains.spawn(words("→", shape.pick(18.0, 14.0, 14.0), kit::SOFT));
                        }
                        gains.spawn(kit::title(
                            gain(level + 1),
                            shape.pick(21.0, 15.0, 16.0),
                            kit::GOLD,
                        ));
                    }
                });
            };
            let mut words_side = kit::row(shape.pick(14.0, 9.0, 10.0));
            if shape == Shape::Tall {
                (words_side.flex_basis, words_side.flex_grow) = (px(0), 1.0);
            }
            card.spawn(words_side).with_children(|line| {
                kit::tile(line, shape.pick(72.0, 46.0, 54.0), icon, Pickable::IGNORE);
                line.spawn(Node {
                    flex_basis: px(0),
                    flex_grow: 1.0,
                    ..kit::column(shape.pick(3.0, 1.0, 2.0))
                })
                .with_children(|side| {
                    side.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        ..kit::row(10.0)
                    })
                    .with_children(|line| {
                        line.spawn(kit::title(name, shape.pick(21.0, 16.0, 17.0), kit::PAPER));
                        if shape == Shape::Tall {
                            gains(line);
                        }
                    });
                    if shape != Shape::Low {
                        side.spawn(words(text, shape.pick(14.0, 12.0, 12.5), kit::SOFT));
                    }
                    pips(side, level, shape);
                });
            });
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(10),
                ..kit::row(10.0)
            })
            .with_children(|line| {
                if shape != Shape::Tall {
                    gains(line);
                }
                let Some(cost) = cost else {
                    line.spawn(words(
                        language.pick("mastered", "已精通"),
                        shape.pick(16.0, 13.0, 14.0),
                        kit::GOLD,
                    ));
                    return;
                };
                let payable = progress.currency >= cost;
                let button = kit::button(
                    line,
                    if payable { Press::Gold } else { Press::Plain },
                    cost.to_string(),
                    Some("shard"),
                    Node {
                        min_width: px(shape.pick(110, 84, 88)),
                        min_height: px(shape.pick(46, 38, 46)),
                        ..default()
                    },
                    (Do::Train(what), Name::new(format!("Campaign buy {what}"))),
                );
                if !payable {
                    line.commands()
                        .entity(button)
                        .insert((kit::Asleep, ControllerDisabled));
                }
            });
        });
}

/// One stroke for every level.
fn pips(parent: &mut ChildSpawnerCommands, level: u8, shape: Shape) {
    parent
        .spawn(Node {
            margin: UiRect::top(px(3)),
            ..kit::row(3.0)
        })
        .with_children(|row| {
            for i in 0..MAX_UPGRADE_LEVEL {
                row.spawn((
                    Node {
                        width: px(shape.pick(14, 9, 10)),
                        height: px(shape.pick(6, 5, 5)),
                        border_radius: BorderRadius::all(px(2)),
                        ..default()
                    },
                    BackgroundColor(if i < level {
                        kit::GOLD
                    } else {
                        Color::srgba(0.9, 0.85, 0.7, 0.16)
                    }),
                ));
            }
        });
}
