//! What he is worth: how he attacks, the numbers of a fight, and what he has taken over from others.
use super::*;
use crate::game::{
    HeroKind,
    basic_attack_details::{attack_words, weapon_name},
    basic_relics::{relic_description, relic_name, relic_picture},
    content::Attribute,
};

pub(super) fn page(parent: &mut ChildSpawnerCommands, sources: &Sources, shape: Shape) {
    let language = *sources.language;
    let kind = sources.hero.kind;
    let stats = &sources.stats;
    let pick = |en, zh| language.pick(en, zh);
    parent
        .spawn(sheet(shape.pick(15.0, 10.0, 16.0)))
        .with_children(|page| {
            if shape == Shape::Tall {
                page.spawn(kit::column(10.0))
                    .with_children(|page| gifts(page, sources, shape));
            }
            page.spawn(Node {
                flex_shrink: 0.0,
                ..kit::row(shape.pick(14.0, 8.0, 8.0))
            })
            .with_children(|row| {
                let main = HEROES[kind.index()].primary;
                for (attribute, icon, value) in [
                    (Attribute::Strength, "strength_training", stats.strength),
                    (Attribute::Agility, "agility_training", stats.agility),
                    (
                        Attribute::Intelligence,
                        "intelligence_training",
                        stats.intelligence,
                    ),
                ] {
                    root(row, language, shape, attribute, icon, value, attribute == main);
                }
            });
            page.spawn(Node {
                flex_shrink: 0.0,
                align_items: AlignItems::Start,
                ..kit::row(12.0)
            })
            .with_children(|attack| {
                kit::tile(attack, shape.pick(54.0, 40.0, 50.0), "attack", ());
                attack
                    .spawn(Node {
                        flex_basis: px(0),
                        flex_grow: 1.0,
                        ..kit::column(2.0)
                    })
                    .with_children(|text| {
                        text.spawn(kit::title(
                            weapon_name(language, kind),
                            shape.pick(17.0, 14.0, 16.0),
                            kit::PAPER,
                        ));
                        let words = attack_words(
                            language,
                            kind,
                            stats.level,
                            &sources.build,
                            stats.basic_hit_damage,
                            stats.cleave_target_bonus,
                        );
                        kit::prose(text, &words, shape.pick(15.0, 12.5, 14.5), kit::SOFT);
                    });
            });
            skills(page, sources, shape);
            page.spawn(Node {
                flex_direction: if shape == Shape::Tall {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                },
                column_gap: px(shape.pick(26, 14, 0)),
                row_gap: px(14),
                // the lines take the room there is on a large screen
                flex_grow: shape.pick(1.0, 0.0, 0.0),
                max_height: shape.pick(px(200), auto(), auto()),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|groups| {
                for (name, rows) in table(language, sources) {
                    groups
                        .spawn(Node {
                            flex_basis: if shape == Shape::Tall { auto() } else { px(0) },
                            flex_grow: 1.0,
                            justify_content: JustifyContent::SpaceBetween,
                            ..kit::column(0.0)
                        })
                        .with_children(|group| {
                            heading(group, name, shape);
                            for row in rows {
                                line(group, row, shape);
                            }
                        });
                }
            });
            let inherited: Vec<_> = HeroKind::ALL
                .into_iter()
                .filter(|other| sources.fusion.has(*other))
                .collect();
            if !inherited.is_empty() {
                heading(page, pick("Taken over from earlier commanders", "继承自前任指挥官"), shape);
                kit::prose(
                    page,
                    pick(
                        "Every 4th basic attack comes with a blow of one of their weapons, and their ultimates take turns with yours, each with 45% of its force. Their gifts stay awake.",
                        "每 4 次普通攻击轮流追加一种继承武器，终极技能与你的轮流释放，威力均为 45%。他们的天赋持续生效。",
                    ),
                    shape.pick(14.5, 12.5, 14.0),
                    kit::SOFT,
                );
                shelf(page, |shelf| {
                    for other in inherited {
                        kit::medal(
                            shelf,
                            shape.pick(58.0, 46.0, 54.0),
                            format!("hero_{}", HEROES[other.index()].id),
                            (
                                Interaction::default(),
                                Hint::new(
                                    hero_name(language, other),
                                    format!(
                                        "{}\n{}: {}\n{}: {}",
                                        weapon_name(language, other),
                                        passive_name(language, other),
                                        passive_effect(language, other),
                                        ultimate_name(language, other),
                                        ultimate_effect(language, other),
                                    ),
                                ),
                            ),
                        );
                    }
                });
            }
            let prizes: Vec<u8> = (0..3)
                .filter(|index| sources.relics.owns(*index))
                .collect();
            if !prizes.is_empty() {
                heading(page, pick("Relics of the lairs", "巢穴遗物"), shape);
                shelf(page, |shelf| {
                    for index in prizes {
                        kit::tile(
                            shelf,
                            shape.pick(58.0, 46.0, 54.0),
                            relic_picture(index),
                            (
                                Interaction::default(),
                                Hint::new(
                                    relic_name(index, language),
                                    relic_description(index, language),
                                ),
                            ),
                        );
                    }
                });
            }
        });
}

/// All skills he has, also those that find no place under his hands.
fn skills(page: &mut ChildSpawnerCommands, sources: &Sources, shape: Shape) {
    let language = *sources.language;
    let mut skills = sources.build.learned().peekable();
    if skills.peek().is_none() {
        return;
    }
    heading(page, language.pick("Skills", "技能"), shape);
    shelf(page, |shelf| {
        let size = shape.pick(50.0, 42.0, 46.0);
        for (skill, rank) in skills {
            let def = skill.definition();
            let hint = Hint::new(
                skill_name(language, skill),
                sources.book.telling(skill, rank),
            );
            let tile = kit::tile(shelf, size, def.id, (Interaction::default(), hint));
            shelf
                .commands()
                .entity(tile)
                .insert(Worth(def.rarity))
                .with_child(kit::corner_number(rank, size));
        }
    });
}

/// Pictures beside each other, in as many rows as they need.
pub(super) fn shelf(
    parent: &mut ChildSpawnerCommands,
    fill: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(8),
            flex_shrink: 0.0,
            ..kit::row(8.0)
        })
        .with_children(fill);
}

/// One of the three attributes everything grows from.
fn root(
    row: &mut ChildSpawnerCommands,
    language: GameLanguage,
    shape: Shape,
    attribute: Attribute,
    icon: &'static str,
    value: f32,
    main: bool,
) {
    let (name, gives) = match attribute {
        Attribute::Strength => (
            language.pick("Strength", "力量"),
            language.pick("Each point gives 14 life.", "每点提供 14 点生命上限。"),
        ),
        Attribute::Agility => (
            language.pick("Agility", "敏捷"),
            language.pick(
                "10 points give 0.28 attacks and 0.35 m a second.",
                "每 10 点提供每秒 0.28 次攻击与 0.35 米移动速度。",
            ),
        ),
        Attribute::Intelligence => (
            language.pick("Intelligence", "智力"),
            language.pick(
                "Each point gives 2 spell power. 10 points carry your shots 0.25 m further.",
                "每点提供 2 点法术强度；每 10 点增加 0.25 米射程。",
            ),
        ),
    };
    let also = if main {
        language.pick(
            "\nThis is the commander's main attribute: each point also gives 1 attack.",
            "\n主属性：每点额外提供 1 点攻击力。",
        )
    } else {
        ""
    };
    row.spawn((
        Frame::Plain,
        Node {
            flex_basis: px(0),
            flex_grow: 1.0,
            min_width: px(0),
            padding: Frame::Plain.room(shape.pick(6.0, 4.0, 4.0), 4.0),
            flex_wrap: if shape == Shape::Tall {
                FlexWrap::Wrap
            } else {
                FlexWrap::NoWrap
            },
            ..kit::row(shape.pick(11.0, 7.0, 7.0))
        },
        Interaction::default(),
        Hint::new(name, format!("{gives}{also}")),
    ))
    .with_children(|root| {
        kit::tile(root, shape.pick(46.0, 32.0, 34.0), icon, Pickable::IGNORE);
        root.spawn(Node {
            flex_shrink: 1.0,
            ..kit::column(0.0)
        })
        .with_children(|text| {
            text.spawn(kit::title(
                format!("{value:.0}"),
                shape.pick(23.0, 16.0, 18.0),
                if main { kit::GOLD } else { kit::PAPER },
            ));
            if shape != Shape::Tall {
                text.spawn(words(name, shape.pick(13.5, 11.5, 0.0), kit::SOFT));
            }
        });
        // three beside each other leave no room for the word there
        if shape == Shape::Tall {
            root.spawn((words(name, 12.0, kit::SOFT), Node::default()));
        }
    });
}

struct Row {
    name: &'static str,
    value: String,
    hint: String,
}

fn line(group: &mut ChildSpawnerCommands, row: Row, shape: Shape) {
    let size = shape.pick(15.0, 12.5, 15.0);
    group
        .spawn((
            Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(8),
                padding: UiRect::vertical(px(shape.pick(4.0, 1.5, 4.0))),
                ..default()
            },
            Interaction::default(),
            Hint::new(row.name, row.hint),
        ))
        .with_children(|line| {
            line.spawn(words(row.name, size, kit::SOFT));
            line.spawn(words(row.value, size, kit::PAPER));
        });
}

fn table(language: GameLanguage, sources: &Sources) -> [(&'static str, Vec<Row>); 3] {
    let stats = &sources.stats;
    let pick = |en, zh| language.pick(en, zh);
    let row = |en, zh, value: String, hint_en: String, hint_zh: String| Row {
        name: language.pick(en, zh),
        value,
        hint: if language.is_chinese() {
            hint_zh
        } else {
            hint_en
        },
    };
    let share = |value: f32| format!("{:.0}%", value * 100.0);
    let hit = if (stats.basic_hit_max - stats.basic_hit_min).abs() > 0.5 {
        let [least, most] = [stats.basic_hit_min, stats.basic_hit_max].map(kit::whole);
        format!("{least}–{most}")
    } else {
        kit::whole(stats.basic_hit_damage)
    };
    let armor = share(stats.physical_damage_reduction);
    [
        (
            pick("Defense", "生存"),
            vec![
                row(
                    "Life",
                    "生命",
                    [stats.health, stats.max_health]
                        .map(kit::whole)
                        .join(" / "),
                    "At 0 the commander falls and comes back at the gate a while later. The third fall ends the battle.".into(),
                    "归零时指挥官倒下，稍后在城门处复活。第 3 次倒下时战斗失败。".into(),
                ),
                row(
                    "Armor",
                    "护甲",
                    format!("{:.0}", stats.armor),
                    format!("Blows and arrows hurt {armor} less."),
                    format!("受到的物理伤害降低 {armor}。"),
                ),
                row(
                    "Resistance",
                    "法术抗性",
                    share(stats.magic_resistance),
                    "Spells and curses hurt this much less.".into(),
                    "受到的法术伤害按此比例降低。".into(),
                ),
                row(
                    "Evasion",
                    "闪避率",
                    share(stats.evasion),
                    "This share of all blows misses.".into(),
                    "按此概率完全避开一次攻击。".into(),
                ),
                row(
                    "Speed",
                    "移动速度",
                    format!("{:.1}", stats.move_speed),
                    "Meters a second.".into(),
                    "每秒移动的米数。".into(),
                ),
            ],
        ),
        (
            pick("Attack", "攻击"),
            vec![
                row(
                    "Damage",
                    "伤害",
                    hit,
                    "What one hit of the basic attack deals, before the enemy's armor.".into(),
                    "普通攻击单次命中的伤害，未计敌人护甲。".into(),
                ),
                row(
                    "Attacks a second",
                    "每秒攻击",
                    format!("{:.2}", stats.attacks_per_second),
                    "Many skills also wait for a number of basic attacks.".into(),
                    "许多技能也需要累计普通攻击次数。".into(),
                ),
                row(
                    "Critical",
                    "暴击",
                    format!("{} · ×{:.2}", share(stats.crit_chance), stats.crit_multiplier),
                    "How often a hit is critical, and how much more it deals then.".into(),
                    "暴击的概率与伤害倍率。".into(),
                ),
                row(
                    "Lifesteal",
                    "吸血",
                    share(stats.life_leech),
                    "This share of the damage dealt comes back as life.".into(),
                    "按造成伤害的此比例恢复生命。".into(),
                ),
                row(
                    "Armor pierced",
                    "护甲穿透",
                    format!("{:.0}", stats.physical_penetration),
                    "So many points of the enemy's armor do not count.".into(),
                    "无视敌人的此点数护甲。".into(),
                ),
            ],
        ),
        (
            pick("Magic", "法术与召唤"),
            vec![
                row(
                    "Spell power",
                    "法术强度",
                    format!("{:.0}", stats.spell_power),
                    "The cards of skills say how far they grow with it.".into(),
                    "技能卡牌会说明其受法术强度提升的程度。".into(),
                ),
                row(
                    "Resistance pierced",
                    "法术穿透",
                    share(stats.spell_penetration),
                    "This share of the enemy's resistance does not count.".into(),
                    "无视敌人此比例的法术抗性。".into(),
                ),
                row(
                    "Echo",
                    "回响",
                    share(stats.spell_echo_chance),
                    "Chance that a skill strikes a second time, weaker.".into(),
                    "技能以较低威力再次释放的概率。".into(),
                ),
                row(
                    "Summon power",
                    "召唤强度",
                    format!("{:.0}", stats.summon_power),
                    "Summons strike harder with it. It grows with spell power and attack.".into(),
                    "决定召唤物的伤害，随法术强度与攻击力提升。".into(),
                ),
                row(
                    "Summons at once",
                    "召唤上限",
                    stats.summon_cap.to_string(),
                    "So many fight at the commander's side at the same time.".into(),
                    "同时协战的召唤物数量上限。".into(),
                ),
            ],
        ),
    ]
}
