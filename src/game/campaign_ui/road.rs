//! The road: six gates, one after the other. The painting of the one he looks at fills the window.
use super::*;
use crate::game::{
    campaign::{Chapter, ChapterCatalog},
    content::{BOSSES, ENEMIES, HEROES},
    controller_input::ControllerDisabled,
    kit::{Frame, Lit, Rim},
    localization::{chapter_name, hero_name, title_case},
    waves::BESIEGERS,
};
use bevy::ecs::system::SystemParam;

/// Waves of an expedition; every fifth one ends with a boss.
const WAVES: usize = 25;

/// So much of an upright screen the painting takes, in percent; the words stand below.
pub(super) const PAINTED: f32 = 62.0;

#[derive(SystemParam)]
pub(super) struct Sources<'w> {
    assets: Res<'w, AssetServer>,
    catalog: Option<Res<'w, ChapterCatalog>>,
}

impl Sources<'_> {
    pub(super) fn known(&self) -> bool {
        self.catalog.is_some()
    }
}

/// "Gate II", as it is carved into the stone.
pub(super) fn gate_number(language: GameLanguage, stage: usize) -> String {
    if language.is_chinese() {
        format!("第{}关", ["一", "二", "三", "四", "五", "六"][stage])
    } else {
        format!("Gate {}", ["I", "II", "III", "IV", "V", "VI"][stage])
    }
}

fn story(language: GameLanguage, stage: usize) -> &'static str {
    let (english, chinese) = [
        (
            "Here the road leaves the mountains. Raiders come up the pass at first light.",
            "大路从这里走出群山。天刚亮，劫掠者就来了。",
        ),
        (
            "A road of stone between two tides. What the sea took comes back with it.",
            "两潮之间的石堤。海带走的，又随潮水归来。",
        ),
        (
            "The smiths are gone, but the furnaces still burn. The smoke hides whoever comes.",
            "工匠早已离去，熔炉仍在燃烧。浓烟掩住来者。",
        ),
        (
            "One bridge crosses the gorge of blue ice. Whoever holds it holds the north.",
            "蓝冰深谷上仅此一桥。守住它，便守住北方。",
        ),
        (
            "The monks left, and the garden took their walls. Something in it has begun to walk.",
            "僧人已去，花园爬满墙垣。园中有东西在走动。",
        ),
        (
            "The last gate. The sky behind it is torn, and all you have fought came from there.",
            "最后一道门。门外的天空已经撕裂，你对抗过的一切都由此而来。",
        ),
    ][stage];
    language.pick(english, chinese)
}

pub(super) fn lay(
    page: &mut ChildSpawnerCommands,
    face: &Face,
    sources: &Sources,
    progress: &CampaignProgress,
) {
    let (shape, language, stage) = (face.shape, face.language, face.stage);
    let dark = |alpha: f32| Color::srgba(0.015, 0.025, 0.045, alpha);
    // the words lie on the shady side of the painting
    page.spawn((
        kit::filled(),
        BackgroundGradient(if shape == Shape::Tall {
            vec![
                LinearGradient::to_bottom(vec![
                    ColorStop::percent(dark(0.62), 0.0),
                    ColorStop::percent(dark(0.0), 14.0),
                    ColorStop::percent(dark(0.0), 30.0),
                    ColorStop::percent(dark(0.76), 47.0),
                    ColorStop::percent(dark(1.0), PAINTED - 2.0),
                ])
                .into(),
            ]
        } else {
            vec![
                LinearGradient::to_right(vec![
                    ColorStop::percent(dark(0.92), 0.0),
                    ColorStop::percent(dark(0.8), 32.0),
                    ColorStop::percent(dark(0.56), 43.0),
                    ColorStop::percent(dark(0.0), 55.0),
                ])
                .into(),
                LinearGradient::to_bottom(vec![
                    ColorStop::percent(dark(0.5), 0.0),
                    ColorStop::percent(dark(0.0), 18.0),
                    ColorStop::percent(dark(0.0), 62.0),
                    ColorStop::percent(dark(0.86), 100.0),
                ])
                .into(),
            ]
        }),
        Pickable::IGNORE,
    ));
    head(page, face, |left| {
        left.spawn((
            kit::title("ROGUE COMMANDER", shape.pick(36.0, 21.0, 23.0), kit::GOLD),
            kit::lifted(),
        ));
    });
    let open = progress.can_play(stage);
    let block = match shape {
        Shape::Wide => Node {
            width: px(500),
            ..kit::at(px(64), auto(), percent(19), auto())
        },
        Shape::Low => Node {
            width: px(345),
            ..kit::at(px(28), auto(), px(54), auto())
        },
        Shape::Tall => kit::at(px(20), px(20), auto(), px(206)),
    };
    page.spawn(Node {
        align_items: AlignItems::Start,
        flex_direction: FlexDirection::Column,
        row_gap: px(shape.pick(11, 5, 9)),
        ..block
    })
    .with_children(|block| {
        block.spawn((
            words(
                gate_number(language, stage),
                shape.pick(20.0, 15.0, 17.0),
                kit::PAPER,
            ),
            kit::lifted(),
        ));
        block.spawn((
            kit::title(
                chapter_name(language, stage),
                shape.pick(54.0, 32.0, 35.0),
                kit::PAPER,
            ),
            kit::lifted(),
            Name::new("Campaign gate"),
        ));
        // what is wrong is told where the gate would tell its story
        if !worry(block, face, progress) {
            let story = kit::prose(
                block,
                story(language, stage),
                shape.pick(19.0, 14.5, 16.0),
                kit::PAPER,
            );
            block.commands().entity(story).insert(kit::lifted());
        }
        if let Some(catalog) = &sources.catalog {
            numbers(block, face, catalog.chapter(stage));
        }
        let waiting = face.waiting.as_ref().filter(|battle| battle.stage == stage);
        if let Some(battle) = waiting {
            left_standing(block, face, battle);
        } else {
            besiegers(block, face);
            reward(block, face, progress);
        }
        block
            .spawn(Node {
                width: if shape == Shape::Tall {
                    percent(100)
                } else {
                    auto()
                },
                margin: UiRect::top(px(shape.pick(10, 3, 4))),
                flex_wrap: if shape == Shape::Tall {
                    FlexWrap::Wrap
                } else {
                    FlexWrap::NoWrap
                },
                row_gap: px(10),
                ..kit::row(shape.pick(12.0, 8.0, 12.0))
            })
            .with_children(|ways| {
                // three of them stand side by side on a phone that lies
                let padding = UiRect::axes(px(shape.pick(18, 12, 18)), px(8));
                if let Some(battle) = waiting {
                    let label = if shape == Shape::Low {
                        language.pick("Continue", "继续").to_owned()
                    } else if language.is_chinese() {
                        format!("继续第 {} 波", battle.wave)
                    } else {
                        format!("Continue wave {}", battle.wave)
                    };
                    kit::button(
                        ways,
                        Press::Gold,
                        &label,
                        None,
                        Node {
                            min_width: px(shape.pick(220, 126, 200)),
                            min_height: px(shape.pick(58, 42, 54)),
                            padding,
                            flex_grow: if shape == Shape::Tall { 1.0 } else { 0.0 },
                            flex_basis: if shape == Shape::Tall {
                                percent(100)
                            } else {
                                auto()
                            },
                            ..default()
                        },
                        (Do::Continue, Name::new("Campaign continue")),
                    );
                }
                let before = gate_number(language, stage.saturating_sub(1));
                let first = if language.is_chinese() {
                    format!("先守住{before}")
                } else {
                    format!("Hold {before} first")
                };
                let march = kit::button(
                    ways,
                    if open && waiting.is_none() {
                        Press::Gold
                    } else {
                        Press::Plain
                    },
                    if waiting.is_some() {
                        language.pick("Start over", "重新出征")
                    } else if open {
                        language.pick("March out", "出征")
                    } else {
                        first.as_str()
                    },
                    None,
                    Node {
                        min_width: if waiting.is_some() {
                            auto()
                        } else {
                            px(shape.pick(220, 170, 200))
                        },
                        min_height: px(shape.pick(58, 42, 54)),
                        padding,
                        flex_grow: if shape == Shape::Tall { 1.0 } else { 0.0 },
                        ..default()
                    },
                    (Do::March(stage), Name::new("Campaign march")),
                );
                if !open {
                    ways.commands()
                        .entity(march)
                        .insert((kit::Asleep, ControllerDisabled));
                }
                kit::button(
                    ways,
                    Press::Plain,
                    language.pick("Training", "永久强化"),
                    None,
                    Node {
                        min_height: px(shape.pick(58, 42, 54)),
                        padding,
                        ..default()
                    },
                    (Do::Turn(Page::Training), Name::new("Campaign training")),
                );
            });
    });
    strip(page, face, sources, progress);
}

/// The battle that was broken off here.
fn left_standing(block: &mut ChildSpawnerCommands, face: &Face, battle: &Head) {
    let (language, size) = (face.language, face.shape.pick(17.0, 14.0, 15.5));
    let who = hero_name(language, battle.hero);
    let text = if language.is_chinese() {
        format!(
            "你的战斗停在第 {} 波：{who}，等级 {}。它从这一波开始时接着打。",
            battle.wave, battle.level
        )
    } else {
        format!(
            "Your battle waits in wave {}: {who}, level {}. It goes on at the start of that wave.",
            battle.wave, battle.level
        )
    };
    block
        .spawn(Node {
            width: percent(100),
            ..kit::row(10.0)
        })
        .with_children(|line| {
            let face = format!("hero_{}", HEROES[battle.hero.index()].id);
            kit::medal(line, size * 2.6, face, Pickable::IGNORE);
            line.spawn(Node {
                flex_basis: px(0),
                flex_grow: 1.0,
                ..kit::column(0.0)
            })
            .with_children(|words| {
                let text = kit::prose(words, &text, size, kit::PAPER);
                words.commands().entity(text).insert(kit::lifted());
            });
        });
}

/// Another expedition would be the end of the battle that waits.
pub(super) fn ask(page: &mut ChildSpawnerCommands, face: &Face) {
    let (Some(battle), Some(gate)) = (&face.waiting, face.asked) else {
        return;
    };
    let language = face.language;
    let (here, there) = (
        chapter_name(language, battle.stage),
        chapter_name(language, gate),
    );
    let who = hero_name(language, battle.hero);
    let (wave, level) = (battle.wave, battle.level);
    let text = match (language.is_chinese(), battle.stage == gate) {
        (true, true) => format!(
            "{here}还有一场没打完的战斗：第 {wave} 波，{who}，等级 {level}。重新出征，它就没有了。"
        ),
        (true, false) => format!(
            "{here}还有一场没打完的战斗：第 {wave} 波，{who}，等级 {level}。向{there}出征，它就没有了。"
        ),
        (false, true) => format!(
            "At {here} a battle waits for you: wave {wave}, {who}, level {level}. If you start over, it is lost."
        ),
        (false, false) => format!(
            "At {here} a battle waits for you: wave {wave}, {who}, level {level}. If you march to {there}, it is lost."
        ),
    };
    crate::game::settings::question(
        page,
        face.shape,
        [
            language.pick("Give up the battle?", "放弃那场战斗？"),
            &text,
        ],
        (
            language.pick("Keep it", "留着"),
            (Do::Keep, Name::new("Campaign keep")),
        ),
        (
            language.pick("Give it up", "放弃"),
            (Do::GiveUp, Name::new("Campaign give up")),
        ),
    );
}

/// How hard it is here, in four numbers.
fn numbers(block: &mut ChildSpawnerCommands, face: &Face, chapter: Chapter) {
    let (shape, language) = (face.shape, face.language);
    let times = |factor: f32| format!("×{}", (factor * 100.0).round() / 100.0);
    block
        .spawn(Node {
            column_gap: px(shape.pick(28, 20, 18)),
            margin: UiRect::top(px(shape.pick(6, 1, 2))),
            ..default()
        })
        .with_children(|line| {
            for (value, what) in [
                (WAVES.to_string(), language.pick("waves", "波敌人")),
                (BOSSES.len().to_string(), language.pick("bosses", "名首领")),
                (
                    times(chapter.health_scale),
                    language.pick("their life", "敌人生命"),
                ),
                (
                    times(chapter.damage_scale),
                    language.pick("their blows", "敌人伤害"),
                ),
                (times(chapter.gold_scale), language.pick("gold", "金币")),
            ] {
                line.spawn(kit::column(0.0)).with_children(|number| {
                    number.spawn((
                        kit::title(value, shape.pick(24.0, 18.0, 20.0), kit::GOLD),
                        kit::lifted(),
                    ));
                    number.spawn((
                        words(what, shape.pick(14.0, 12.0, 12.5), kit::SOFT),
                        kit::lifted(),
                    ));
                });
            }
        });
}

/// Who comes here more than elsewhere.
fn besiegers(block: &mut ChildSpawnerCommands, face: &Face) {
    let [first, second] = BESIEGERS[face.stage].map(|kind| {
        let def = &ENEMIES[kind];
        if face.language.is_chinese() {
            def.name.to_owned()
        } else {
            title_case(def.id) + "s"
        }
    });
    let text = if face.language.is_chinese() {
        format!("来犯者以{first}与{second}居多。")
    } else {
        format!("Mostly {first} and {second}.")
    };
    let text = kit::prose(block, &text, face.shape.pick(16.0, 13.0, 14.5), kit::PAPER);
    block.commands().entity(text).insert(kit::lifted());
}

fn reward(block: &mut ChildSpawnerCommands, face: &Face, progress: &CampaignProgress) {
    let (shape, language) = (face.shape, face.language);
    let size = shape.pick(16.0, 13.0, 14.5);
    block.spawn(kit::row(8.0)).with_children(|line| {
        let held = progress.cleared[face.stage];
        kit::tile(
            line,
            size * 1.7,
            if held { "victory" } else { "shard" },
            Pickable::IGNORE,
        );
        let text = if held {
            language
                .pick("You have held this gate.", "你已守住这道关。")
                .to_owned()
        } else {
            let first = crate::game::campaign_progress::first_clear_shards(face.stage);
            if language.is_chinese() {
                format!("首次胜利额外获得 {first} 枚碎片。")
            } else {
                format!("The first victory brings {first} more shards.")
            }
        };
        let text = kit::prose(line, &text, size, kit::PAPER);
        line.commands().entity(text).insert(kit::lifted());
    });
}

/// All six gates along the lower edge.
fn strip(
    page: &mut ChildSpawnerCommands,
    face: &Face,
    sources: &Sources,
    progress: &CampaignProgress,
) {
    let (shape, language) = (face.shape, face.language);
    let size = shape.pick(
        Vec2::new(178.0, 104.0),
        Vec2::new(118.0, 62.0),
        Vec2::new(112.0, 84.0),
    );
    let gap = shape.pick(14.0, 8.0, 7.0);
    page.spawn(Node {
        justify_content: JustifyContent::Center,
        flex_wrap: if shape == Shape::Tall {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        column_gap: px(gap),
        row_gap: px(gap),
        ..kit::at(px(8), px(8), auto(), px(shape.pick(26, 12, 18)))
    })
    .with_children(|strip| {
        for stage in 0..CHAPTER_COUNT {
            let open = progress.can_play(stage);
            let mut card = strip.spawn((
                Press::Slot,
                Do::Look(stage),
                Name::new(format!("Campaign chapter {stage}")),
                Node {
                    width: px(size.x),
                    height: px(size.y),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
            if stage == face.stage {
                card.insert(Lit);
            }
            // rounded, or it looks out behind the cut corners of its frame
            let inner = || Node {
                border_radius: BorderRadius::all(px(9)),
                ..kit::at(px(4), px(4), px(4), px(4))
            };
            card.with_children(|card| {
                card.spawn((
                    Cover {
                        focus: Vec2::new(0.5, 0.5),
                        drift: 0.0,
                    },
                    ImageNode::new(sources.assets.load(still(stage))).with_color(if open {
                        Color::WHITE
                    } else {
                        Color::srgb(0.34, 0.38, 0.46)
                    }),
                    inner(),
                    Pickable::IGNORE,
                ));
                card.spawn((
                    BackgroundGradient(vec![
                        LinearGradient::to_bottom(vec![
                            ColorStop::percent(Color::srgba(0.01, 0.02, 0.04, 0.0), 35.0),
                            ColorStop::percent(Color::srgba(0.01, 0.02, 0.04, 0.88), 100.0),
                        ])
                        .into(),
                    ]),
                    inner(),
                    Pickable::IGNORE,
                ));
                card.spawn((Rim::default(), Frame::Slot, kit::filled(), Pickable::IGNORE));
                card.spawn(Node {
                    justify_content: JustifyContent::Center,
                    ..kit::at(px(5), px(5), auto(), px(shape.pick(9, 6, 7)))
                })
                .with_child((
                    kit::title(
                        if shape == Shape::Wide {
                            chapter_name(language, stage).to_owned()
                        } else {
                            gate_number(language, stage)
                        },
                        shape.pick(14.5, 13.0, 14.0),
                        if stage == face.stage {
                            kit::GOLD
                        } else if open {
                            kit::PAPER
                        } else {
                            kit::SOFT
                        },
                    ),
                    kit::lifted(),
                    TextLayout::justify(Justify::Center),
                ));
                let mark = shape.pick(30.0, 22.0, 24.0);
                if !open || progress.cleared[stage] {
                    card.spawn(kit::at(auto(), px(8), px(8), auto()))
                        .with_children(|corner| {
                            kit::medal(
                                corner,
                                mark,
                                if open { "victory" } else { "lock" },
                                Pickable::IGNORE,
                            );
                        });
                }
            });
        }
    });
}
