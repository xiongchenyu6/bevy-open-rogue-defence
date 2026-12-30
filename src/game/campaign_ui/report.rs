//! How the battle ended, with whom, with what, and what it brought.
use super::*;
use crate::game::{
    BondId, DamageLedger, HeroFusion, HeroVitals, PlayerBuild, RunSeed, SelectedHero, SkillId,
    basic_attack_details::weapon_name,
    content::{BOSSES, HEROES, Rarity, SKILLS},
    hero::draft::portrait,
    hero_abilities::ultimate_name,
    kit::{Arrive, Frame, Hint, Worth},
    localization::{bond_name, chapter_name, foe_name, hero_name, skill_name, within},
};
use bevy::ecs::system::SystemParam;
use std::borrow::Cow;

#[derive(SystemParam)]
pub(super) struct Sources<'w> {
    assets: Res<'w, AssetServer>,
    hero: Res<'w, SelectedHero>,
    build: Res<'w, PlayerBuild>,
    ledger: Res<'w, DamageLedger>,
    vitals: Res<'w, HeroVitals>,
    fusion: Res<'w, HeroFusion>,
    run: Res<'w, CampaignRun>,
    reward: Res<'w, CampaignReward>,
    seed: Res<'w, RunSeed>,
}

/// Where Enter leads: onwards after a victory, back to the same gate after a defeat.
pub(super) fn next(session: &GameSession, run: &CampaignRun, progress: &CampaignProgress) -> usize {
    let on = run.stage + 1;
    if session.victory && progress.can_play(on) {
        on
    } else {
        run.stage
    }
}

fn clock(seconds: f32) -> String {
    let seconds = seconds.max(0.0) as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub(super) fn lay(
    page: &mut ChildSpawnerCommands,
    face: &Face,
    sources: &Sources,
    session: &GameSession,
    progress: &CampaignProgress,
) {
    let (shape, language) = (face.shape, face.language);
    let hero = &HEROES[sources.hero.kind.index()];
    let tall = shape == Shape::Tall;
    page.spawn((
        Frame::Panel,
        Arrive::after(0.0),
        UiTransform::default(),
        Name::new("Campaign report"),
        Node {
            width: shape.pick(px(930), percent(97), percent(95)),
            max_height: percent(98),
            padding: Frame::Panel.room(shape.pick(19.0, 5.0, 7.0), shape.pick(19.0, 4.0, 7.0)),
            flex_direction: if tall {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            },
            column_gap: px(shape.pick(32, 18, 0)),
            row_gap: px(8),
            ..default()
        },
    ))
    .with_children(|panel| {
        panel
            .spawn(Node {
                flex_direction: if tall {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                },
                align_items: AlignItems::Center,
                column_gap: px(14),
                row_gap: px(6),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|who| {
                let size = shape.pick(
                    Vec2::new(260.0, 336.0),
                    Vec2::new(170.0, 214.0),
                    Vec2::new(102.0, 124.0),
                );
                let frame = Frame::card(hero.rarity);
                who.spawn((
                    frame,
                    Node {
                        padding: frame.room(4.0, 4.0),
                        ..default()
                    },
                ))
                .with_child(portrait(&sources.assets, hero.id, size - 32.0));
                who.spawn(Node {
                    align_items: if tall {
                        AlignItems::Start
                    } else {
                        AlignItems::Center
                    },
                    ..kit::column(0.0)
                })
                .with_children(|name| {
                    name.spawn(kit::title(
                        hero_name(language, sources.hero.kind),
                        shape.pick(22.0, 17.0, 20.0),
                        kit::PAPER,
                    ));
                    name.spawn(words(
                        if language.is_chinese() {
                            format!("等级 {}", session.level)
                        } else {
                            format!("Level {}", session.level)
                        },
                        shape.pick(16.0, 13.5, 15.0),
                        kit::SOFT,
                    ));
                    let now = sources.hero.kind;
                    let others = sources.fusion.kinds(now).filter(|kind| *kind != now);
                    name.spawn(kit::row(5.0)).with_children(|row| {
                        for kind in others {
                            let hint = Hint::new(
                                hero_name(language, kind),
                                language.pick("Fought with you", "曾与你并肩作战"),
                            );
                            let face = format!("hero_{}", HEROES[kind.index()].id);
                            let size = shape.pick(46.0, 32.0, 36.0);
                            kit::medal(row, size, face, (hint, Interaction::default()));
                        }
                    });
                });
            });
        panel
            .spawn(Node {
                flex_grow: 1.0,
                flex_basis: if tall { auto() } else { px(0) },
                ..kit::column(shape.pick(12.0, 6.0, 8.0))
            })
            .with_children(|side| {
                outcome(side, face, sources, session);
                deeds(side, face, session);
                carried(side, face, sources);
                brought(side, face, sources);
                worry(side, face, progress);
                ways(side, face, sources, session, progress);
            });
    });
}

fn outcome(side: &mut ChildSpawnerCommands, face: &Face, sources: &Sources, session: &GameSession) {
    let (shape, language, stage) = (face.shape, face.language, sources.run.stage);
    let gate = chapter_name(language, stage);
    let time = clock(session.elapsed);
    side.spawn(kit::column(2.0)).with_children(|words_| {
        words_.spawn((
            kit::title(
                if session.victory {
                    language.pick("The gate holds", "关口守住了")
                } else {
                    language.pick("Defeat", "战败")
                },
                shape.pick(46.0, 28.0, 34.0),
                if session.victory { kit::GOLD } else { kit::RED },
            ),
            Name::new("Campaign outcome"),
        ));
        let line = match (session.victory, language.is_chinese()) {
            (true, false) => format!("{gate} stands. The last boss fell and the road is quiet."),
            (true, true) => format!("{gate}屹立不倒。最后的首领已倒下，大路重归宁静。"),
            (false, chinese) => {
                let killer = sources.vitals.struck_by.map(|foe| foe_name(language, foe));
                let gate = within(gate);
                match (killer, chinese) {
                    (Some(foe), false) => {
                        format!("At {gate} your commander fell to {foe}, after {time}.")
                    }
                    (None, false) => format!("At {gate} your commander fell, after {time}."),
                    (Some(foe), true) => format!("在{gate}，指挥官于 {time} 倒在{foe}手下。"),
                    (None, true) => format!("在{gate}，指挥官于 {time} 倒下。"),
                }
            }
        };
        kit::prose(words_, &line, shape.pick(17.0, 13.5, 15.0), kit::PAPER);
    });
    side.spawn((
        Frame::Divider,
        Node {
            width: percent(100),
            height: px(shape.pick(13, 8, 11)),
            ..default()
        },
        Pickable::IGNORE,
    ));
}

fn deeds(side: &mut ChildSpawnerCommands, face: &Face, session: &GameSession) {
    let (shape, language) = (face.shape, face.language);
    side.spawn(Node {
        column_gap: px(shape.pick(38, 24, 22)),
        ..default()
    })
    .with_children(|line| {
        for (value, what) in [
            (
                clock(session.elapsed),
                language.pick("held out", "坚守时长"),
            ),
            (
                session.total_kills.to_string(),
                language.pick("enemies beaten", "击败敌人"),
            ),
            (
                format!("{} / {}", session.bosses_defeated, BOSSES.len()),
                language.pick("bosses beaten", "击败首领"),
            ),
        ] {
            line.spawn(kit::column(0.0)).with_children(|number| {
                number.spawn(kit::title(value, shape.pick(27.0, 19.0, 22.0), kit::PAPER));
                number.spawn(words(what, shape.pick(14.5, 12.0, 13.0), kit::SOFT));
            });
        }
    });
}

/// Something that fought for the commander.
struct Hand {
    picture: Cow<'static, str>,
    name: String,
    /// of a skill
    learned: Option<(u8, Rarity)>,
    damage: f32,
}

/// Everything that did damage or was learned, the best first.
fn hands(face: &Face, sources: &Sources) -> Vec<Hand> {
    let (language, kind, ledger) = (face.language, sources.hero.kind, &sources.ledger);
    let other = |picture: Cow<'static, str>, name: &str, damage| Hand {
        picture,
        name: name.to_owned(),
        learned: None,
        damage,
    };
    let mut hands = vec![
        other("attack".into(), weapon_name(language, kind), ledger.weapon),
        other(
            format!("ultimate_{}", HEROES[kind.index()].id).into(),
            ultimate_name(language, kind),
            ledger.ultimate,
        ),
        other("bond".into(), language.pick("Bonds", "羁绊"), ledger.bonds),
        other(
            "market".into(),
            language.pick("Equipment", "装备"),
            ledger.equipment,
        ),
    ];
    hands.extend(
        SKILLS.iter().enumerate().map(|(index, skill)| Hand {
            picture: skill.id.into(),
            name: skill_name(language, SkillId(index as u8)),
            learned: (sources.build.skills[index] > 0)
                .then_some((sources.build.skills[index], skill.rarity)),
            damage: ledger.skills[index],
        }),
    );
    let whole = ledger.whole().max(1.0);
    hands.retain(|hand| hand.learned.is_some() || hand.damage / whole >= 0.01);
    hands.sort_by(|a, b| b.damage.total_cmp(&a.damage));
    hands
}

/// What the pictures below it are.
fn heading(
    side: &mut ChildSpawnerCommands,
    face: &Face,
    english: &'static str,
    chinese: &'static str,
) {
    side.spawn(words(
        face.language.pick(english, chinese),
        face.shape.pick(14.5, 12.0, 13.0),
        kit::SOFT,
    ));
}

/// The skills and the finished bonds he fought with.
fn carried(side: &mut ChildSpawnerCommands, face: &Face, sources: &Sources) {
    let gap = face.shape.pick(5.0, 1.0, 3.0);
    side.spawn(kit::column(gap)).with_children(|side| {
        heading(side, face, "Share of all damage dealt", "占全部伤害的比例");
        blows(side, face, sources);
    });
    let whole = |family: &BondId| sources.build.bond_complete(*family);
    if !BondId::ALL.iter().any(whole) {
        return;
    }
    side.spawn(kit::column(gap)).with_children(|side| {
        heading(side, face, "Complete bonds", "集齐的羁绊");
        side.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(face.shape.pick(8, 5, 6)),
            row_gap: px(4),
            ..default()
        })
        .with_children(|row| {
            for family in BondId::ALL.into_iter().filter(whole) {
                let def = family.definition();
                let last = def.bonuses.last().expect("a family gives something");
                let hint = Hint::new(
                    bond_name(face.language, family),
                    face.language.pick(last.description_en, last.description),
                );
                let size = face.shape.pick(50.0, 34.0, 40.0);
                kit::medal(row, size, def.id, (hint, Interaction::default()));
            }
        });
    });
}

fn blows(side: &mut ChildSpawnerCommands, face: &Face, sources: &Sources) {
    let (shape, language) = (face.shape, face.language);
    let size = shape.pick(50.0, 34.0, 40.0);
    let whole = sources.ledger.whole().max(1.0);
    let row = Node {
        flex_wrap: FlexWrap::Wrap,
        column_gap: px(shape.pick(8, 5, 6)),
        row_gap: px(4),
        ..default()
    };
    let mut hands = hands(face, sources);
    // on a large screen the three that did most stand out, with their names
    let best = if shape == Shape::Wide {
        let some = hands.iter().take(3).filter(|hand| hand.damage > 0.0);
        some.count()
    } else {
        0
    };
    let rest = hands.split_off(best);
    if best > 0 {
        side.spawn(Node {
            column_gap: px(22),
            ..row.clone()
        })
        .with_children(|row| {
            for hand in hands {
                let part = 100.0 * hand.damage / whole;
                row.spawn(kit::row(8.0)).with_children(|line| {
                    let hint = (Hint::new(hand.name.clone(), ""), Interaction::default());
                    let tile = kit::tile(line, size * 1.1, hand.picture, hint);
                    if let Some((_, rarity)) = hand.learned {
                        line.commands().entity(tile).insert(Worth(rarity));
                    }
                    line.spawn(kit::column(0.0)).with_children(|told| {
                        told.spawn(kit::title(format!("{part:.0}%"), 24.0, kit::GOLD));
                        told.spawn(words(hand.name, 14.5, kit::PAPER));
                    });
                });
            }
        });
    }
    side.spawn(row).with_children(|row| {
        for hand in rest {
            let part = 100.0 * hand.damage / whole;
            let mut told = match (hand.learned, language.is_chinese()) {
                (Some((rank, _)), false) => format!("Rank {rank}. "),
                (Some((rank, _)), true) => format!("{rank} 级。"),
                (None, _) => String::new(),
            };
            if hand.damage > 0.0 {
                let done = kit::whole(hand.damage);
                told += &if language.is_chinese() {
                    format!("造成 {done} 伤害，占全部的 {part:.0}%。")
                } else {
                    format!("Did {done} damage, {part:.0}% of all.")
                };
            }
            row.spawn(Node {
                align_items: AlignItems::Center,
                ..kit::column(0.0)
            })
            .with_children(|cell| {
                let hint = (Hint::new(hand.name, told), Interaction::default());
                let tile = kit::tile(cell, size, hand.picture, hint);
                if let Some((rank, rarity)) = hand.learned {
                    cell.commands()
                        .entity(tile)
                        .insert(Worth(rarity))
                        .with_child((
                            kit::title(rank.to_string(), size * 0.34, kit::GOLD),
                            kit::lifted(),
                            kit::at(auto(), px(size * 0.13), auto(), px(size * 0.06)),
                        ));
                }
                cell.spawn(words(
                    if part >= 0.5 {
                        format!("{part:.0}%")
                    } else {
                        "–".to_owned()
                    },
                    shape.pick(13.0, 11.0, 11.5),
                    kit::SOFT,
                ));
            });
        }
    });
}

fn brought(side: &mut ChildSpawnerCommands, face: &Face, sources: &Sources) {
    let (shape, language) = (face.shape, face.language);
    let Some(gain) = &sources.reward.last else {
        return;
    };
    let size = shape.pick(15.5, 12.5, 14.0);
    side.spawn(kit::row(12.0)).with_children(|line| {
        kit::tile(
            line,
            shape.pick(58.0, 40.0, 48.0),
            "shard",
            Pickable::IGNORE,
        );
        line.spawn((
            kit::title(
                format!("+{}", gain.reward),
                shape.pick(40.0, 26.0, 32.0),
                kit::GOLD,
            ),
            Name::new("Campaign reward total"),
        ));
        line.spawn(Node {
            flex_shrink: 1.0,
            ..kit::column(1.0)
        })
        .with_children(|parts| {
            let mut part = |text: String, colour: Color| {
                parts.spawn(words(text, size, colour));
            };
            part(
                language
                    .pick("shards for training", "碎片，可用于永久强化")
                    .to_owned(),
                kit::PAPER,
            );
            if gain.first_clear_bonus > 0 {
                part(
                    format!(
                        "{} +{}",
                        language.pick("First victory here", "首次胜利"),
                        gain.first_clear_bonus
                    ),
                    kit::SOFT,
                );
            }
            if gain.imprint_bonus > 0 {
                part(
                    format!(
                        "{} +{}",
                        language.pick("The echo beaten in time", "限时击败裂隙回响"),
                        gain.imprint_bonus
                    ),
                    kit::SOFT,
                );
            }
        });
    });
}

fn ways(
    side: &mut ChildSpawnerCommands,
    face: &Face,
    sources: &Sources,
    session: &GameSession,
    progress: &CampaignProgress,
) {
    let (shape, language) = (face.shape, face.language);
    let stage = sources.run.stage;
    let next = next(session, &sources.run, progress);
    side.spawn(Node {
        flex_wrap: FlexWrap::Wrap,
        column_gap: px(10),
        row_gap: px(8),
        margin: UiRect::top(px(shape.pick(8, 0, 4))),
        ..default()
    })
    .with_children(|row| {
        let mut way = |press: Press, label: &str, name: &'static str, what: Do| {
            kit::button(
                row,
                press,
                label,
                None,
                Node {
                    flex_grow: 1.0,
                    min_height: px(shape.pick(52, 38, 48)),
                    ..default()
                },
                (what, Name::new(name)),
            )
        };
        if next != stage {
            way(
                Press::Gold,
                &format!(
                    "{}{}",
                    language.pick("On to ", "前往"),
                    within(chapter_name(language, next))
                ),
                "Campaign next",
                Do::March(next),
            );
        }
        way(
            if next == stage {
                Press::Gold
            } else {
                Press::Plain
            },
            language.pick("Once more", "再战一次"),
            "Campaign retry",
            Do::March(stage),
        );
        way(
            Press::Plain,
            language.pick("Training", "永久强化"),
            "Campaign training",
            Do::Turn(Page::Training),
        );
        let road = way(
            Press::Plain,
            language.pick("The road", "返回大路"),
            "Campaign chapters",
            Do::Turn(Page::Road),
        );
        row.commands().entity(road).insert(kit::Back);
    });
    if shape != Shape::Low {
        side.spawn((
            words(
                format!("{} {:016X}", language.pick("Seed", "种子"), sources.seed.0),
                11.5,
                Color::srgba(0.7, 0.68, 0.62, 0.6),
            ),
            Name::new("Campaign result seed"),
        ));
    }
}
