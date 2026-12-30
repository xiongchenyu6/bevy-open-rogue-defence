//! The cards of a draft on the table: what each of them says and how they lie in every shape of
//! window. What is dealt and what a card does when it is taken is decided in `progression.rs`.
use crate::game::{
    BondId, ControlScheme, DraftAction, DraftActionButton, DraftButton, DraftChoice, DraftKind,
    DraftRoot, DraftState, GameLanguage, GameSession, SkillId,
    content::Rarity,
    controller_input::ControllerDisabled,
    kit::{self, Arrive, Asleep, Fact, Frame, Hint, Press, Raise, Shape, Worth, words},
    localization::{bond_card_name, bond_name, skill_name},
    settings,
    skill_details::{self, Book},
    skill_evolution::{self, SkillEvolution},
    ur_evolution,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use std::borrow::Cow;

pub(super) mod family;

/// The card in the hand. On a touch screen the first tap only picks a card up.
#[derive(Resource, Default)]
pub(super) struct Picked(pub Option<usize>);

/// Takes the card in the hand.
#[derive(Component)]
pub(super) struct TakeButton;

/// Opens the table for the cards in `draft`; [`deal`] lays them on it.
pub(super) fn open(commands: &mut Commands, draft: &mut DraftState) {
    if let Some(old) = draft.root.take() {
        commands.entity(old).despawn();
    }
    let root = commands
        .spawn((DraftRoot, Name::new("Draft"), kit::veil(150)))
        .id();
    draft.root = Some(root);
}

/// One of the marks for the ranks of a skill or the cards of a family.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mark {
    Has,
    /// what this card adds
    Gets,
    Lacks,
}

/// What a card says.
struct Offer {
    picture: Cow<'static, str>,
    rarity: Rarity,
    title: String,
    /// what it is, above the marks; or what it takes the place of
    kind: String,
    ousts: bool,
    marks: Vec<Mark>,
    text: String,
    facts: Vec<Fact>,
    /// what else it brings, or what it costs
    more: Option<(String, Color)>,
    /// for the card of words, where there is no room to say it
    hint: String,
    asleep: bool,
}

#[derive(SystemParam)]
pub(super) struct Teller<'w> {
    book: Book<'w>,
    session: Res<'w, GameSession>,
    draft: Res<'w, DraftState>,
    evolution: Res<'w, SkillEvolution>,
}

impl Teller<'_> {
    fn pick(&self, en: &'static str, zh: &'static str) -> &'static str {
        self.book.language.pick(en, zh)
    }

    /// The cards are what he has, and one of them goes.
    fn gives_up(&self) -> bool {
        !self.draft.before.is_empty()
    }

    fn heading(&self) -> String {
        let language = *self.book.language;
        if let Some(DraftChoice::EvolveUr { skill, .. }) = self.draft.choices.first() {
            return format!(
                "{} · {}",
                skill_name(language, *skill),
                self.pick("choose its path", "选择进化之路")
            );
        }
        match self.draft.kind {
            Some(DraftKind::Bond) if self.gives_up() => self.pick("Give up a bond", "舍弃一组羁绊"),
            Some(DraftKind::Bond) => self.pick("Draw a bond", "抽取羁绊"),
            Some(DraftKind::Encounter) => self.pick("A stranger at the gate", "城门来客"),
            _ if self.gives_up() => self.pick("Give up a skill", "舍弃一个技能"),
            _ => self.pick("Learn a skill", "学习技能"),
        }
        .into()
    }

    /// One line under the heading where the cards alone do not explain what is asked.
    fn question(&self) -> Option<String> {
        let language = *self.book.language;
        let chinese = language.is_chinese();
        Some(match self.draft.choices.first()? {
            DraftChoice::EvolveUr { .. } => self
                .pick(
                    "One path for this expedition. It stays when another commander joins.",
                    "本次远征只能选择一条道路，招募其他指挥官后依然保留。",
                )
                .into(),
            DraftChoice::ReplaceBond { new, .. } if chinese => format!(
                "手中已有七组羁绊。为「{}」舍弃其中一组，其卡牌与效果随之失去。",
                bond_card_name(language, *new)
            ),
            DraftChoice::ReplaceBond { new, .. } => format!(
                "You hold seven bonds. One of them has to go, with all its cards, to make room for {}.",
                bond_card_name(language, *new)
            ),
            DraftChoice::ReplaceSkill { new, .. } if chinese => format!(
                "技能位已满。为「{}」舍弃其中一个，其等级随之失去。",
                skill_name(language, *new)
            ),
            DraftChoice::ReplaceSkill { new, .. } => format!(
                "Every place is taken. One skill has to go, with its ranks, to make room for {}.",
                skill_name(language, *new)
            ),
            _ => return None,
        })
    }

    fn offer(&self, choice: DraftChoice) -> Offer {
        let language = *self.book.language;
        let build = &*self.book.build;
        let blank = Offer {
            picture: "".into(),
            rarity: choice.rarity(),
            title: String::new(),
            kind: String::new(),
            ousts: false,
            marks: Vec::new(),
            text: String::new(),
            facts: Vec::new(),
            more: None,
            hint: String::new(),
            asleep: false,
        };
        match choice {
            DraftChoice::Skill(skill) => {
                let rank = build.skill_rank(skill);
                let full = super::active_skill_slots(build) >= self.evolution.skill_capacity();
                Offer {
                    picture: skill.definition().id.into(),
                    title: skill_name(language, skill),
                    kind: if rank > 0 {
                        rank_words(language, rank + 1)
                    } else if full {
                        self.pick("New: another skill has to go", "新技能：需舍弃一个技能")
                            .into()
                    } else {
                        self.pick("New skill", "新技能").into()
                    },
                    ousts: rank == 0 && full,
                    marks: marks(rank, 1, skill.definition().max_rank),
                    text: skill_details::sentence(language, skill).into(),
                    facts: self.book.facts(skill, rank, build),
                    more: self.footnote(skill, rank),
                    ..blank
                }
            }
            DraftChoice::Evolution { skill, tier } => Offer {
                picture: skill.definition().id.into(),
                rarity: Rarity::Ssr,
                title: skill_name(language, skill),
                kind: self.pick("Ascension", "升华").into(),
                marks: marks(tier - 1, 1, 3),
                text: skill_evolution::sentence(language, skill).into(),
                more: Some((skill_evolution::stages(language).into(), kit::SOFT)),
                ..blank
            },
            DraftChoice::EvolveUr { skill, path } => Offer {
                picture: skill.definition().id.into(),
                title: ur_evolution::name(language, skill, path).into(),
                kind: skill_name(language, skill),
                text: ur_evolution::sentence(language, skill, path).into(),
                ..blank
            },
            DraftChoice::ReplaceSkill { old, .. } => {
                let rank = build.skill_rank(old);
                let path = self.evolution.paths[usize::from(old.0)];
                Offer {
                    picture: old.definition().id.into(),
                    rarity: old.definition().rarity,
                    title: path.map_or_else(
                        || skill_name(language, old),
                        |path| ur_evolution::name(language, old, path).into(),
                    ),
                    marks: marks(rank, 0, old.definition().max_rank),
                    hint: self.book.telling(old, rank),
                    ..blank
                }
            }
            DraftChoice::Bond(card) => {
                let def = card.definition();
                let family = def.family;
                Offer {
                    picture: def.id.into(),
                    title: bond_card_name(language, card),
                    kind: bond_name(language, family),
                    marks: family
                        .definition()
                        .members
                        .iter()
                        .map(|member| match *member {
                            member if member == card => Mark::Gets,
                            member if build.owns_bond_card(member) => Mark::Has,
                            _ => Mark::Lacks,
                        })
                        .collect(),
                    text: language.pick(def.description_en, def.description).into(),
                    more: self
                        .next_bonus(family)
                        .map(|(required, bonus)| (self.bonus(required, bonus), kit::SOFT)),
                    hint: self.family(family),
                    ..blank
                }
            }
            DraftChoice::ReplaceBond { old: family, .. } => Offer {
                picture: family.definition().id.into(),
                rarity: Rarity::R,
                title: bond_name(language, family),
                marks: family
                    .definition()
                    .members
                    .iter()
                    .map(|member| {
                        if build.owns_bond_card(*member) {
                            Mark::Has
                        } else {
                            Mark::Lacks
                        }
                    })
                    .collect(),
                hint: self.family(family),
                ..blank
            },
            DraftChoice::Encounter(event) => {
                let affordable = event.affordable(&self.session);
                Offer {
                    picture: event.picture().into(),
                    title: event.name(language).into(),
                    text: event.effect(language).into(),
                    more: Some((
                        format!(
                            "{}{}{}",
                            self.pick("But: ", "代价："),
                            event.cost(language),
                            if affordable {
                                ""
                            } else {
                                self.pick(" You do not have that much.", "金币不足。")
                            }
                        ),
                        kit::RED,
                    )),
                    asleep: !affordable,
                    ..blank
                }
            }
        }
    }

    /// What a skill grows with and what it waits for.
    fn footnote(&self, skill: SkillId, rank: u8) -> Option<(String, Color)> {
        let note = self.book.footnote(skill, rank);
        (!note.is_empty()).then_some((note, kit::SOFT))
    }

    /// The bonus of a family that is not reached yet; the last one if all are.
    fn next_bonus(&self, family: BondId) -> Option<(u8, &'static str)> {
        let bonuses = family.definition().bonuses;
        let bonus = bonuses
            .iter()
            .find(|bonus| bonus.required > self.book.build.bond(family))
            .or(bonuses.last())?;
        Some((
            bonus.required,
            self.book
                .language
                .pick(bonus.description_en, bonus.description),
        ))
    }

    fn bonus(&self, required: u8, bonus: &str) -> String {
        if self.book.language.is_chinese() {
            format!("集齐 {required} 张：{bonus}")
        } else {
            format!("With {required} cards: {bonus}")
        }
    }

    /// All cards of a family, and what they bring together.
    fn family(&self, family: BondId) -> String {
        let language = *self.book.language;
        let mut lines: Vec<String> = family
            .definition()
            .members
            .iter()
            .map(|card| {
                let def = card.definition();
                format!(
                    "{} {} · {}",
                    if self.book.build.owns_bond_card(*card) {
                        "✓"
                    } else {
                        "–"
                    },
                    bond_card_name(language, *card),
                    language.pick(def.description_en, def.description)
                )
            })
            .collect();
        lines.extend(family.definition().bonuses.iter().map(|bonus| {
            self.bonus(
                bonus.required,
                language.pick(bonus.description_en, bonus.description),
            )
        }));
        lines.join("\n")
    }
}

fn rank_words(language: GameLanguage, rank: u8) -> String {
    if language.is_chinese() {
        format!("升至 {rank} 级")
    } else {
        format!("To rank {rank}")
    }
}

fn marks(has: u8, gets: u8, of: u8) -> Vec<Mark> {
    (0..of.max(has))
        .map(|mark| {
            if mark < has {
                Mark::Has
            } else if mark < has + gets {
                Mark::Gets
            } else {
                Mark::Lacks
            }
        })
        .collect()
}

/// How the cards of a hand lie.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lie {
    /// upright, the picture above, everything on it
    Upright,
    /// the picture beside the title, everything on it
    Across,
    /// only picture, title and marks; for more than four cards
    Small,
    /// the same side by side in rows; for all skills he has
    Rows,
}

/// How large an upright card is, and how far apart the parts of it lie.
const CARD: Vec2 = Vec2::new(252.0, 384.0);
const GAP: f32 = 6.5;
/// And a small one on a monitor, where four lie side by side.
const SMALL: Vec2 = Vec2::new(150.0, 176.0);

pub(super) fn deal(
    mut commands: Commands,
    shape: Res<Shape>,
    scheme: Res<ControlScheme>,
    teller: Teller,
    mut picked: ResMut<Picked>,
    mut dealt: Local<Option<Entity>>,
) {
    let Some(root) = teller.draft.root else {
        *dealt = None;
        return;
    };
    if *dealt == Some(root)
        && !shape.is_changed()
        && !scheme.is_changed()
        && !teller.book.language.is_changed()
    {
        return;
    }
    let again = dealt.replace(root) == Some(root);
    if !again {
        picked.0 = None;
    }
    let keys = !scheme.touch() && !scheme.controller();
    let offers: Vec<Offer> = teller
        .draft
        .choices
        .iter()
        .map(|choice| teller.offer(*choice))
        .collect();
    let lie = match *shape {
        _ if offers.len() > 7 => Lie::Rows,
        _ if offers.len() > 4 => Lie::Small,
        Shape::Wide => Lie::Upright,
        Shape::Low | Shape::Tall => Lie::Across,
    };
    // on a monitor the cards lie between the march and the deck, which is highest when it shows
    // three rows of skills: what he has helps to choose. On an upright phone they lie where a thumb
    // reaches them
    let (justify, room) = shape.pick(
        (
            JustifyContent::Center,
            UiRect::top(px(52)).with_bottom(px(146)),
        ),
        (JustifyContent::Center, UiRect::ZERO),
        (JustifyContent::End, UiRect::bottom(px(26))),
    );
    commands
        .entity(root)
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.justify_content = justify;
            node.padding = room;
        });
    commands
        .entity(root)
        .despawn_children()
        .with_children(|table| {
            // on a monitor the button of the battle can be pressed, on a phone the cards cover it
            if *shape != Shape::Wide {
                table
                    .spawn(kit::at(auto(), px(10), px(10), auto()))
                    .with_children(|corner| {
                        settings::medal(corner, *teller.book.language, shape.pick(0.0, 38.0, 44.0));
                    });
            }
            let size = shape.pick(34.0, 24.0, 25.0);
            table
                .spawn(Node {
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(px(12)),
                    ..kit::column(shape.pick(6.0, 2.0, 4.0))
                })
                .with_children(|head| {
                    if *shape == Shape::Tall {
                        // the commander may stand where the heading is: from here on it is dark
                        head.spawn((
                            Node {
                                width: vw(100),
                                height: vh(100),
                                margin: UiRect::left(vw(-50)),
                                ..kit::at(percent(50), auto(), px(-48), auto())
                            },
                            BackgroundGradient::from(LinearGradient::to_bottom(vec![
                                ColorStop::px(kit::NIGHT.with_alpha(0.0), 0.0),
                                ColorStop::px(kit::NIGHT.with_alpha(0.86), 72.0),
                            ])),
                            Pickable::IGNORE,
                        ));
                    }
                    head.spawn((
                        kit::title(teller.heading(), size, kit::GOLD),
                        kit::lifted(),
                        Name::new("Draft heading"),
                    ));
                    head.spawn((
                        Frame::Divider,
                        Node {
                            width: px(shape.pick(340.0, 240.0, 240.0)),
                            height: px(shape.pick(14.0, 9.0, 11.0)),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    if let Some(question) = teller.question() {
                        let size = shape.pick(17.0, 14.0, 15.0);
                        let line = kit::prose(head, &question, size, kit::PAPER);
                        head.commands()
                            .entity(line)
                            .insert((TextLayout::justify(Justify::Center), kit::lifted()));
                    }
                });
            if lie == Lie::Rows {
                hand(table, &offers, *shape, lie, keys, again);
            } else {
                table
                    .spawn(Node {
                        margin: UiRect::vertical(px(shape.pick(12.0, 8.0, 12.0))),
                        // the cards of a phone are parts of this width
                        width: shape.pick(auto(), percent(98), percent(98)),
                        ..kit::row(24.0)
                    })
                    .with_children(|side| {
                        hand(side, &offers, *shape, lie, keys, again);
                        if teller.draft.kind == Some(DraftKind::Bond) && *shape == Shape::Wide {
                            family::plate(side);
                        }
                    });
            }
            table
                .spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    row_gap: px(8),
                    ..kit::row(shape.pick(14.0, 10.0, 6.0))
                })
                .with_children(|row| choices(row, &teller, *shape, scheme.touch()));
        });
}

/// The cards beside each other. Many of them lie in rows that can be scrolled.
fn hand(
    parent: &mut ChildSpawnerCommands,
    offers: &[Offer],
    shape: Shape,
    lie: Lie,
    keys: bool,
    again: bool,
) {
    let mut row = parent.spawn(Node {
        flex_direction: if shape == Shape::Tall && lie == Lie::Across {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        },
        flex_wrap: if matches!(lie, Lie::Small | Lie::Rows) {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        justify_content: JustifyContent::Center,
        column_gap: px(shape.pick(24.0, 10.0, 10.0)),
        row_gap: px(10),
        width: shape.pick(auto(), percent(100), percent(100)),
        max_width: if lie == Lie::Small && shape == Shape::Wide {
            px(4.0 * SMALL.x + 3.0 * 24.0)
        } else {
            auto()
        },
        ..default()
    });
    row.with_children(|row| {
        for (index, offer) in offers.iter().enumerate() {
            card(row, offer, index, shape, lie, keys, again);
        }
    });
    if lie == Lie::Rows {
        row.insert(kit::Scroll::default())
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.overflow = Overflow::scroll_y();
                node.min_height = px(0);
                node.row_gap = px(6);
                node.column_gap = px(8);
                // a card that is held up and the numbers under the last row stay whole
                node.padding = UiRect::vertical(px(12));
                node.width = shape.pick(auto(), percent(98), percent(98));
                node.max_width = percent(98);
            });
    }
}

fn choices(row: &mut ChildSpawnerCommands, teller: &Teller, shape: Shape, touch: bool) {
    let mut action = |action: DraftAction, label: String, title: &str, text: &str| {
        let button = kit::button(
            row,
            Press::Plain,
            label,
            None,
            Node {
                // all four lie beside each other on an upright phone
                padding: UiRect::axes(px(shape.pick(18.0, 14.0, 11.0)), px(8)),
                ..default()
            },
            (
                DraftActionButton(action),
                Hint::new(title, text),
                Name::new(format!("{action:?}")),
            ),
        );
        if action == DraftAction::Refresh && teller.session.skill_rerolls == 0 {
            row.commands().entity(button).insert(Asleep);
        }
        if matches!(action, DraftAction::Later | DraftAction::Back) {
            row.commands().entity(button).insert(kit::Back);
        }
    };
    let zh = teller.book.language.is_chinese();
    let kind = teller.draft.kind;
    let left = teller.session.skill_rerolls;
    let gives_up = teller.gives_up();
    if !gives_up && kind != Some(DraftKind::Encounter) {
        let label = teller.pick("Redeal", "换牌");
        action(
            DraftAction::Refresh,
            format!("{label} ×{left}"),
            label,
            &if zh {
                format!("换一手新牌，还可使用 {left} 次。")
            } else {
                format!("Deals a new hand. {left} left.")
            },
        );
    }
    if !gives_up && kind != Some(DraftKind::Encounter) {
        let label = teller.pick("Take none", "全部放弃");
        action(
            DraftAction::Abandon,
            label.into(),
            label,
            teller.pick(
                "The cards go back, and you gain a redeal for another time.",
                "放弃这手牌，换牌次数 +1。",
            ),
        );
    }
    if gives_up {
        let label = teller.pick("Back", "返回");
        action(
            DraftAction::Back,
            label.into(),
            label,
            teller.pick(
                "To the cards on the table. Nothing is given up.",
                "回到刚才的手牌，不舍弃任何东西。",
            ),
        );
    } else {
        let label = teller.pick("Later", "稍后");
        action(
            DraftAction::Later,
            label.into(),
            label,
            teller.pick(
                "Back into battle. The cards wait for you, already paid.",
                "返回战场。这手牌会保留，无需再次付费。",
            ),
        );
    }
    if touch {
        let take = kit::button(
            row,
            Press::Gold,
            if gives_up {
                teller.pick("Give up", "舍弃")
            } else {
                teller.pick("Take", "选取")
            },
            None,
            Node {
                min_width: px(shape.pick(180.0, 150.0, 96.0)),
                ..default()
            },
            (TakeButton, Name::new("Take")),
        );
        row.commands().entity(take).insert(Asleep);
    }
}

fn card(
    row: &mut ChildSpawnerCommands,
    offer: &Offer,
    index: usize,
    shape: Shape,
    lie: Lie,
    keys: bool,
    again: bool,
) {
    let (width, height) = match lie {
        Lie::Upright => (px(CARD.x), px(CARD.y)),
        Lie::Across => shape.pick(
            (px(300), px(300)),
            (percent(32.5), px(268)),
            // as tall as its words need
            (percent(100), auto()),
        ),
        Lie::Small => shape.pick(
            (px(SMALL.x), px(SMALL.y)),
            (percent(23.5), px(92)),
            (percent(47), px(92)),
        ),
        Lie::Rows => shape.pick(
            (px(182), px(78)),
            (percent(19), px(62)),
            (percent(48.5), px(62)),
        ),
    };
    let frame = Frame::card(offer.rarity);
    let mut card = row.spawn((
        kit::Raise::default(),
        DraftButton(index),
        frame,
        Name::new(format!("Card {}", index + 1)),
        Node {
            width,
            height,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(if lie == Lie::Upright { GAP } else { 5.0 }),
            padding: match lie {
                Lie::Upright => frame.room(8.0, 6.0),
                Lie::Across | Lie::Small => frame.room(8.0, shape.pick(5.0, 5.0, 4.4)),
                Lie::Rows => frame.room(5.0, 2.0),
            },
            ..default()
        },
    ));
    if shape != Shape::Wide && !offer.hint.is_empty() {
        card.insert(Hint::new(offer.title.clone(), offer.hint.clone()));
    }
    if offer.asleep {
        card.insert((Asleep, ControllerDisabled));
    }
    if !again {
        card.insert(Arrive::after(index as f32 * 0.07));
    }
    card.with_children(|card| match lie {
        Lie::Upright => {
            kit::tile(
                card,
                120.0,
                offer.picture.clone(),
                (Face, Worth(offer.rarity), Pickable::IGNORE),
            );
            name(card, offer, 22.0, Justify::Center);
            body(card, offer, 16.0, Justify::Center, false);
        }
        Lie::Across => {
            card.spawn(Node {
                width: percent(100),
                ..kit::row(11.0)
            })
            .with_children(|head| {
                kit::tile(
                    head,
                    shape.pick(90.0, 62.0, 54.0),
                    offer.picture.clone(),
                    (Worth(offer.rarity), Pickable::IGNORE),
                );
                head.spawn(Node {
                    flex_shrink: 1.0,
                    ..kit::column(3.0)
                })
                .with_children(|words| {
                    name(words, offer, shape.pick(21.0, 17.0, 20.0), Justify::Left);
                });
            });
            body(
                card,
                offer,
                shape.pick(15.0, 14.0, 14.5),
                Justify::Left,
                shape == Shape::Tall,
            );
        }
        Lie::Small | Lie::Rows if lie == Lie::Rows || shape != Shape::Wide => {
            let (picture, size) = match lie {
                Lie::Rows => shape.pick((50.0, 15.0), (40.0, 13.0), (40.0, 13.0)),
                _ => (46.0, 14.0),
            };
            card.spawn(Node {
                width: percent(100),
                height: percent(100),
                ..kit::row(7.0)
            })
            .with_children(|head| {
                kit::tile(
                    head,
                    picture,
                    offer.picture.clone(),
                    (Worth(offer.rarity), Pickable::IGNORE),
                );
                head.spawn(Node {
                    flex_shrink: 1.0,
                    ..kit::column(4.0)
                })
                .with_children(|words| name(words, offer, size, Justify::Left));
            });
        }
        Lie::Small | Lie::Rows => {
            kit::tile(
                card,
                66.0,
                offer.picture.clone(),
                (Worth(offer.rarity), Pickable::IGNORE),
            );
            name(card, offer, 16.0, Justify::Center);
        }
    });
    if keys && index < kit::NUMBERS.len() {
        card.with_children(|card| kit::number_key(card, index + 1));
    }
}

fn name(parent: &mut ChildSpawnerCommands, offer: &Offer, size: f32, justify: Justify) {
    parent.spawn((
        kit::title(offer.title.clone(), size, kit::PAPER),
        TextLayout::justify(justify),
    ));
    if !offer.kind.is_empty() {
        parent.spawn((
            words(
                offer.kind.clone(),
                size * 0.68,
                if offer.ousts { kit::RED } else { kit::SOFT },
            ),
            TextLayout::justify(justify),
        ));
    }
    if !offer.marks.is_empty() {
        parent
            // a large family stands closer together
            .spawn((
                kit::row(if offer.marks.len() > 6 { 2.0 } else { 4.0 }),
                Pickable::IGNORE,
            ))
            .with_children(|row| {
                for mark in &offer.marks {
                    let side = size * 0.42;
                    row.spawn((
                        Node {
                            width: px(side),
                            height: px(side),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(match mark {
                            Mark::Has => kit::PAPER,
                            Mark::Gets => kit::GOLD,
                            Mark::Lacks => Color::srgba(0.0, 0.0, 0.0, 0.5),
                        }),
                        BorderColor::all(match mark {
                            Mark::Gets => Color::srgb(1.0, 0.95, 0.8),
                            _ => Color::srgb(0.38, 0.36, 0.34),
                        }),
                        Pickable::IGNORE,
                    ));
                }
            });
    }
}

fn body(
    card: &mut ChildSpawnerCommands,
    offer: &Offer,
    size: f32,
    justify: Justify,
    upright_phone: bool,
) {
    card.spawn(Node {
        width: percent(100),
        flex_direction: FlexDirection::Column,
        ..default()
    })
    .with_children(|text| {
        let line = kit::prose(text, &offer.text, size, kit::PAPER);
        text.commands()
            .entity(line)
            .insert(TextLayout::justify(justify));
    });
    if !upright_phone {
        // the rest lies at the lower end, as far down on every card
        card.spawn(Node {
            flex_grow: 1.0,
            ..default()
        });
    }
    if let Some((more, colour)) = &offer.more {
        card.spawn(Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .with_children(|text| {
            let line = kit::prose(text, more, size * 0.9, *colour);
            text.commands()
                .entity(line)
                .insert(TextLayout::justify(justify));
        });
    }
    if upright_phone {
        kit::facts_aside(card, &offer.facts, size * 0.92);
    } else {
        kit::facts(card, &offer.facts, size * 0.92);
    }
}

/// The picture of an upright card.
#[derive(Component)]
pub(super) struct Face;

/// The pictures of a hand are equally large, and make room for the card that has most to say.
pub(super) fn make_room(
    cards: Query<(&ComputedNode, &Children), With<DraftButton>>,
    parts: Query<(&ComputedNode, &Node), Without<Face>>,
    mut faces: Query<(&ComputedNode, &mut Node), With<Face>>,
) {
    let mut over = 0.0_f32;
    for (card, children) in &cards {
        // not laid out yet, or without a picture that could give way
        if card.size.y == 0.0 || !children.iter().any(|child| faces.contains(child)) {
            return;
        }
        let measure = |child| {
            let face = faces.get(child).map(|(part, _)| part.size.y);
            face.ok().or_else(|| {
                let (part, node) = parts.get(child).ok()?;
                (node.position_type == PositionType::Relative).then_some(part.size.y)
            })
        };
        let heights: Vec<f32> = children.iter().filter_map(measure).collect();
        let gaps = GAP * (heights.len() as f32 - 1.0);
        let room =
            (card.content_box().height() - heights.iter().sum::<f32>()) * card.inverse_scale_factor;
        over = over.max(gaps - room);
    }
    if over > 0.5 {
        for (_, mut face) in &mut faces {
            if let Val::Px(size) = face.width {
                (face.width, face.height) = (px(size - over), px(size - over));
            }
        }
    }
}

/// The picked card stays up, and can be taken.
pub(super) fn hold(
    mut commands: Commands,
    picked: Res<Picked>,
    mut cards: Query<(&DraftButton, &mut Raise)>,
    takes: Query<Entity, (With<TakeButton>, With<Asleep>)>,
) {
    for (button, mut card) in &mut cards {
        let up = picked.0 == Some(button.0);
        if card.up != up {
            card.up = up;
        }
    }
    if picked.0.is_some() {
        for take in &takes {
            commands.entity(take).remove::<Asleep>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_tell_what_is_there_and_what_is_added() {
        use Mark::{Gets, Has, Lacks};
        assert_eq!(marks(0, 1, 3), [Gets, Lacks, Lacks]);
        assert_eq!(marks(2, 1, 5), [Has, Has, Gets, Lacks, Lacks]);
        assert_eq!(marks(3, 1, 3), [Has, Has, Has]);
    }
}
