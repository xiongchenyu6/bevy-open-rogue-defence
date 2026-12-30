//! The stall of the black market: five goods for the skulls of the fallen, what each of them changes,
//! and which greater piece it goes into. What lies there and what a purchase does is decided in
//! `market.rs`.
use super::*;
use crate::game::{
    ControlScheme,
    kit::{Arrive, Asleep, Fact, Frame, Hint, Icon, Press, Shape, Worth, words},
};

/// The buttons of the stall.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Deal {
    /// buys what lies in this place, or has it set aside until it can be paid
    Take(usize),
    /// other goods
    Fresh,
    Leave,
}

#[derive(Component)]
pub(super) struct Stall;

/// What changes while it stands.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    Purse,
    Restock,
    Notice,
}

/// What it shows; it is built again when any of this changes.
#[derive(PartialEq, Clone)]
pub(super) struct Face {
    shape: Shape,
    language: GameLanguage,
    keys: bool,
    goods: [Good; OFFER_COUNT],
    fresh: (u32, bool),
    owned: Vec<&'static str>,
}

#[derive(PartialEq, Clone, Copy)]
struct Good {
    item: MarketItem,
    price: u32,
    payable: bool,
    /// set aside: bought by itself as soon as it can be paid
    kept: bool,
    sold_out: bool,
}

#[expect(clippy::too_many_arguments, reason = "a purchase changes all of it")]
pub(super) fn lay(
    mut commands: Commands,
    shape: Res<Shape>,
    scheme: Res<ControlScheme>,
    language: Res<GameLanguage>,
    state: Res<MarketState>,
    effects: Res<MarketEffects>,
    forge: Res<CraftingState>,
    session: Res<GameSession>,
    build: Res<PlayerBuild>,
    vitals: Res<HeroVitals>,
    old: Query<Entity, With<Stall>>,
    mut shown: Local<Option<Face>>,
) {
    if !state.open {
        *shown = None;
        for stall in &old {
            commands.entity(stall).despawn();
        }
        return;
    }
    let fresh = state.refresh_price(&effects);
    let face = Face {
        shape: *shape,
        language: *language,
        keys: !scheme.touch() && !scheme.controller(),
        goods: std::array::from_fn(|place| {
            let item = state.offers[place].item;
            let price = discounted_cost(item.price(), &effects);
            Good {
                item,
                price,
                payable: session.kills >= price,
                kept: state.marked[place] == Some(item),
                sold_out: effects.owns(item),
            }
        }),
        fresh: (fresh, session.kills >= fresh),
        owned: possessions(&effects, &forge),
    };
    if shown.as_ref() == Some(&face) && !old.is_empty() {
        return;
    }
    for stall in &old {
        commands.entity(stall).despawn();
    }
    let before = shown.replace(face.clone());
    commands
        .spawn((Stall, Name::new("Market"), kit::veil(280)))
        .with_children(|veil| {
            veil.spawn((
                Frame::Panel,
                Node {
                    width: shape.pick(px(1080), percent(98), percent(97)),
                    max_width: percent(98),
                    max_height: percent(99),
                    padding: Frame::Panel
                        .room(shape.pick(17.0, 4.0, 4.0), shape.pick(11.0, 4.0, 5.0)),
                    ..kit::column(shape.pick(16.0, 7.0, 10.0))
                },
            ))
            .with_children(|panel| {
                head(panel, &face);
                let mut goods = panel.spawn(Node {
                    column_gap: px(shape.pick(14, 7, 0)),
                    row_gap: px(8),
                    ..default()
                });
                if face.shape == Shape::Tall {
                    // on a short phone the last good is reached by scrolling
                    goods
                        .insert(kit::Scroll::default())
                        .entry::<Node>()
                        .and_modify(|mut node| {
                            node.flex_direction = FlexDirection::Column;
                            node.overflow = Overflow::scroll_y();
                            node.min_height = px(0);
                        });
                }
                goods.with_children(|goods| {
                    for (place, good) in face.goods.iter().enumerate() {
                        let new = before
                            .as_ref()
                            .is_none_or(|before| before.goods[place].item != good.item);
                        let words = Words {
                            kind: kind(*language, good.item),
                            text: good.item.effect_text(*language),
                            part: part_of(good.item, &effects, &forge),
                            facts: changes(good.item, *language, &build, &vitals, &effects),
                        };
                        card(goods, &face, place, good, &words, new);
                    }
                });
                foot(panel, &face);
            });
        });
}

/// What is said about a good.
struct Words {
    kind: &'static str,
    text: &'static str,
    /// the piece it goes into, and whether this is the last part of it
    part: Option<(RecipeId, bool)>,
    facts: Vec<Fact>,
}

fn head(panel: &mut ChildSpawnerCommands, face: &Face) {
    let shape = face.shape;
    let pick = |en, zh| face.language.pick(en, zh);
    panel
        .spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..kit::row(12.0)
        })
        .with_children(|head| {
            head.spawn(Node {
                flex_direction: if shape == Shape::Low {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                },
                align_items: if shape == Shape::Low {
                    AlignItems::Center
                } else {
                    AlignItems::Start
                },
                column_gap: px(14),
                ..default()
            })
            .with_children(|text| {
                text.spawn((
                    kit::title(
                        pick("Black market", "黑市"),
                        shape.pick(32.0, 21.0, 27.0),
                        kit::GOLD,
                    ),
                    Name::new("Market heading"),
                ));
                text.spawn((
                    Line::Restock,
                    words("", shape.pick(15.0, 13.0, 14.0), kit::SOFT),
                ));
            });
            head.spawn((
                Frame::Plain,
                Node {
                    padding: Frame::Plain.room(6.0, 3.0),
                    ..kit::row(8.0)
                },
                Interaction::default(),
                Hint::new(
                    pick("Skulls", "骷髅"),
                    pick(
                        "One for every enemy that falls. The traders take nothing else.",
                        "每击败一名敌人获得一枚，商人只收骷髅。",
                    ),
                ),
            ))
            .with_children(|purse| {
                let size = shape.pick(28.0, 20.0, 26.0);
                picture(purse, "skull", size, true);
                purse.spawn((Line::Purse, kit::title("", size * 0.78, kit::PAPER)));
            });
        });
}

fn picture(parent: &mut ChildSpawnerCommands, name: &'static str, size: f32, round: bool) {
    parent.spawn((
        Icon(name.into()),
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            border_radius: if round {
                BorderRadius::MAX
            } else {
                BorderRadius::all(px(size * 0.12))
            },
            ..default()
        },
        Pickable::IGNORE,
    ));
}

fn card(
    goods: &mut ChildSpawnerCommands,
    face: &Face,
    place: usize,
    good: &Good,
    says: &Words,
    new: bool,
) {
    let shape = face.shape;
    let name = good.item.name(face.language);
    let frame = Frame::card(good.item.build_rarity());
    let mut card = goods.spawn((
        frame,
        Name::new(format!("Market goods {place}")),
        Node {
            flex_basis: if shape == Shape::Tall { auto() } else { px(0) },
            flex_grow: 1.0,
            flex_shrink: if shape == Shape::Tall { 0.0 } else { 1.0 },
            min_height: px(shape.pick(388, 258, 104)),
            flex_direction: if shape == Shape::Tall {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            },
            align_items: AlignItems::Center,
            column_gap: px(11),
            row_gap: px(shape.pick(7, 2, 0)),
            padding: frame.room(shape.pick(6.0, 5.0, 5.0), shape.pick(5.0, 3.5, 4.5)),
            ..default()
        },
        UiTransform::default(),
        Interaction::default(),
    ));
    if new {
        card.insert(Arrive::after(place as f32 * 0.05));
    }
    // where there is no room, the card of words tells the rest
    let mut hint = Vec::new();
    if shape != Shape::Wide {
        hint.extend(says.facts.iter().map(|fact| match &fact.now {
            Some(now) if fact.changes() => format!("{}: {now} → {}", fact.name, fact.then),
            _ => format!("{}: {}", fact.name, fact.then),
        }));
    }
    if let Some((recipe, _)) = says.part {
        hint.push(format!(
            "{}: {}\n{}",
            recipe.name(face.language),
            recipe.materials(face.language),
            recipe.bonus(face.language)
        ));
    }
    if !hint.is_empty() {
        card.insert(Hint::new(name, hint.join("\n")));
    }
    card.with_children(|card| {
        kit::tile(
            card,
            shape.pick(104.0, 46.0, 70.0),
            good.item.id(),
            (Worth(good.item.build_rarity()), Pickable::IGNORE),
        );
        if shape == Shape::Tall {
            card.spawn(Node {
                flex_basis: px(0),
                flex_grow: 1.0,
                ..kit::column(3.0)
            })
            .with_children(|text| {
                text.spawn(kit::title(name, 17.0, kit::PAPER));
                kit::prose(text, says.text, 13.5, kit::PAPER);
                part(text, face, says, 12.5);
            });
            card.spawn(Node {
                width: px(96),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|side| take(side, face, place, good));
            return;
        }
        card.spawn((
            kit::title(name, shape.pick(19.0, 14.0, 0.0), kit::PAPER),
            TextLayout::justify(Justify::Center),
        ));
        if shape == Shape::Wide {
            card.spawn(words(says.kind, 13.0, kit::SOFT));
        }
        if face.keys {
            kit::number_key(card, place + 1);
        }
        let text = kit::prose(card, says.text, shape.pick(15.0, 12.5, 0.0), kit::PAPER);
        card.commands()
            .entity(text)
            .insert(TextLayout::justify(Justify::Center));
        card.spawn(Node {
            flex_grow: 1.0,
            ..default()
        });
        part(card, face, says, shape.pick(13.5, 12.0, 0.0));
        if shape == Shape::Wide {
            kit::facts(card, &says.facts, 14.0);
        }
        take(card, face, place, good);
    });
}

/// The greater piece a good belongs to.
fn part(parent: &mut ChildSpawnerCommands, face: &Face, says: &Words, size: f32) {
    let Some((recipe, last)) = says.part else {
        return;
    };
    let name = recipe.name(face.language);
    parent
        .spawn((
            Node {
                max_width: percent(100),
                ..kit::row(5.0)
            },
            Pickable::IGNORE,
        ))
        .with_children(|line| {
            picture(line, recipe.id(), size * 1.45, false);
            line.spawn(words(
                match (last, face.language.is_chinese()) {
                    // on a narrow card the picture says that it is a part
                    _ if face.shape == Shape::Low => name.into(),
                    (true, false) => format!("Completes {name}"),
                    (false, false) => format!("Part of {name}"),
                    (true, true) => format!("集齐「{name}」"),
                    (false, true) => format!("「{name}」部件"),
                },
                size,
                if last { kit::GOLD } else { kit::SOFT },
            ));
        });
}

fn take(parent: &mut ChildSpawnerCommands, face: &Face, place: usize, good: &Good) {
    let pick = |en, zh| face.language.pick(en, zh);
    let (press, label, words) = if good.sold_out {
        (Press::Plain, pick("Yours", "已拥有"), String::new())
    } else if good.payable {
        (Press::Gold, pick("Buy", "购买"), String::new())
    } else if good.kept {
        (
            Press::Plain,
            pick("Reserved", "已预定"),
            pick(
                "It is yours as soon as you have the skulls for it. Press again to let it go.",
                "骷髅足够时自动购买。再次点击可取消。",
            )
            .into(),
        )
    } else {
        (
            Press::Plain,
            pick("Reserve", "预定"),
            pick(
                "The trader sets it aside for you and hands it over as soon as you have the skulls for it.",
                "商人为你保留此物，骷髅足够时自动购买。",
            )
            .into(),
        )
    };
    let shape = face.shape;
    let button = parent
        .spawn((
            press,
            Node {
                width: percent(100),
                min_height: px(shape.pick(44, 36, 62)),
                flex_shrink: 0.0,
                flex_direction: if shape == Shape::Tall {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: px(7),
                row_gap: px(2),
                ..default()
            },
            if press == Press::Gold {
                Frame::Gold
            } else {
                Frame::Button
            },
            Deal::Take(place),
            Name::new(format!("Market offer {place}")),
        ))
        .with_children(|button| {
            let size = shape.pick(18.0, 14.0, 16.0);
            let colour = if good.payable || good.kept {
                kit::PAPER
            } else {
                kit::SOFT
            };
            button.spawn(kit::title(
                format!("{}{label}", if good.kept { "✓ " } else { "" }),
                size,
                colour,
            ));
            if !good.sold_out {
                button
                    .spawn((kit::row(4.0), Pickable::IGNORE))
                    .with_children(|price| {
                        picture(price, "skull", size * 1.15, true);
                        price.spawn(kit::title(
                            good.price.to_string(),
                            size,
                            if good.payable { colour } else { kit::RED },
                        ));
                    });
            }
        })
        .id();
    if good.sold_out {
        parent.commands().entity(button).insert(Asleep);
    }
    if !words.is_empty() {
        parent
            .commands()
            .entity(button)
            .insert(Hint::new(label, words));
    }
}

fn foot(panel: &mut ChildSpawnerCommands, face: &Face) {
    let shape = face.shape;
    let pick = |en, zh| face.language.pick(en, zh);
    panel
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            justify_content: JustifyContent::SpaceBetween,
            row_gap: px(8),
            ..kit::row(12.0)
        })
        .with_children(|foot| {
            foot.spawn(Node {
                flex_basis: if shape == Shape::Tall {
                    percent(100)
                } else {
                    px(0)
                },
                flex_grow: 1.0,
                ..kit::column(4.0)
            })
            .with_children(|side| {
                if shape != Shape::Low && !face.owned.is_empty() {
                    side.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        row_gap: px(4),
                        ..kit::row(4.0)
                    })
                    .with_children(|owned| {
                        for piece in &face.owned {
                            kit::tile(owned, 34.0, *piece, Pickable::IGNORE);
                        }
                    });
                }
                side.spawn((
                    Line::Notice,
                    words("", shape.pick(15.0, 13.0, 14.0), kit::GREEN),
                    Name::new("Market notice"),
                ));
            });
            let (price, payable) = face.fresh;
            let fresh = kit::button(
                foot,
                Press::Plain,
                pick("Other goods", "更换货品"),
                None,
                Node {
                    min_height: px(shape.pick(46, 38, 48)),
                    flex_grow: if shape == Shape::Tall { 1.0 } else { 0.0 },
                    ..default()
                },
                (
                    Deal::Fresh,
                    Name::new("Market refresh"),
                    Hint::new(
                        pick("Other goods", "更换货品"),
                        pick(
                            "The traders unpack five other things. It costs more every time.",
                            "更换全部五件货品，每次费用递增。",
                        ),
                    ),
                ),
            );
            foot.commands().entity(fresh).with_children(|button| {
                picture(button, "skull", 20.0, true);
                button.spawn(kit::title(
                    price.to_string(),
                    17.0,
                    if payable { kit::PAPER } else { kit::RED },
                ));
            });
            if !payable {
                foot.commands().entity(fresh).insert(Asleep);
            }
            kit::button(
                foot,
                Press::Gold,
                format!(
                    "{}{}",
                    pick("Back into battle", "返回战斗"),
                    if face.keys { "  (B)" } else { "" }
                ),
                None,
                Node {
                    min_height: px(shape.pick(46, 38, 48)),
                    flex_grow: if shape == Shape::Tall { 1.0 } else { 0.0 },
                    ..default()
                },
                (Deal::Leave, kit::Back, Name::new("Market close")),
            );
        });
}

pub(super) fn show(
    language: Res<GameLanguage>,
    state: Res<MarketState>,
    session: Res<GameSession>,
    mut lines: Query<(&Line, &mut Text)>,
) {
    for (line, mut text) in &mut lines {
        let says = match line {
            Line::Purse => session.kills.to_string(),
            Line::Restock => {
                let left = (state.next_stock_at - session.elapsed).max(0.0).ceil() as u32;
                format!(
                    "{} {}:{:02}",
                    language.pick("New goods in", "补货倒计时"),
                    left / 60,
                    left % 60
                )
            }
            Line::Notice => state.notice.clone(),
        };
        text.set_if_neq(Text(says));
    }
}

fn kind(language: GameLanguage, item: MarketItem) -> &'static str {
    if item.is_consumable() {
        language.pick("Works at once", "立即生效")
    } else {
        language.pick("Equipment", "装备")
    }
}

/// The piece that is made of this item and others, and whether the others are there.
fn part_of(
    item: MarketItem,
    effects: &MarketEffects,
    forge: &CraftingState,
) -> Option<(RecipeId, bool)> {
    let recipe = RecipeId::with(item)?;
    (!forge.acquired(recipe) && !effects.owns(item))
        .then(|| (recipe, forge.lacks_only(recipe, item, effects)))
}

/// What a purchase changes in numbers, taken from the purchase itself on copies of the state.
fn changes(
    item: MarketItem,
    language: GameLanguage,
    build: &PlayerBuild,
    vitals: &HeroVitals,
    effects: &MarketEffects,
) -> Vec<Fact> {
    if item.is_consumable() || effects.owns(item) {
        return Vec::new();
    }
    let (mut next_build, mut next_vitals, mut next_effects) =
        (build.clone(), vitals.clone(), effects.clone());
    item.apply(
        &mut GameSession::default(),
        &mut next_build,
        &mut next_vitals,
        &mut next_effects,
    );
    const NAMES: [(&str, &str, bool); 15] = [
        ("Attack", "攻击力", false),
        ("Life", "生命上限", false),
        ("Armor", "护甲", false),
        ("Spell power", "法术强度", false),
        ("Speed", "移动速度", false),
        ("Armor pierced", "护甲穿透", false),
        ("Resistance pierced", "法术穿透", true),
        ("Evasion", "闪避", true),
        ("Critical", "暴击", true),
        ("Lifesteal", "吸血", true),
        ("Echo", "回响", true),
        ("Summon speed", "召唤物攻速", true),
        ("After effects", "元素余波", true),
        ("Summon power", "召唤强度", false),
        ("More summons", "额外召唤", false),
    ];
    let show = |value: f32, percent: bool| {
        let number = if value.fract().abs() < 0.05 || value >= 100.0 {
            format!("{value:.0}")
        } else {
            format!("{value:.1}")
        };
        format!("{number}{}", if percent { "%" } else { "" })
    };
    numbers(build, vitals, effects)
        .into_iter()
        .zip(numbers(&next_build, &next_vitals, &next_effects))
        .zip(NAMES)
        .filter(|((now, then), _)| (now - then).abs() > 0.0001)
        .take(3)
        .map(|((now, then), (en, zh, percent))| Fact {
            name: language.pick(en, zh),
            now: Some(show(now, percent)),
            then: show(then, percent),
        })
        .collect()
}

fn numbers(build: &PlayerBuild, vitals: &HeroVitals, effects: &MarketEffects) -> [f32; 15] {
    [
        build.attack_damage,
        vitals.max_health,
        vitals.armor,
        effects.effective_spell_power(vitals.spell_power()),
        build.move_speed,
        effects.physical_penetration(),
        effects.spell_penetration() * 100.0,
        effects.evasion() * 100.0,
        effects.critical_chance() * 100.0,
        effects.life_leech() * 100.0,
        effects.spell_echo_chance() * 100.0,
        effects.summon_attack_speed_multiplier() * 100.0,
        effects.element_reaction_multiplier() * 100.0,
        effects.effective_summon_power(vitals.summon_power()),
        f32::from(effects.summon_cap_bonus()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_shows_what_the_purchase_would_change_without_changing_it() {
        let build = PlayerBuild::default();
        let vitals = HeroVitals::for_hero(crate::game::HeroKind::IronBerserker, 1);
        let effects = MarketEffects::default();
        let english = GameLanguage::English;
        let facts = changes(
            MarketItem::HardenedPlate,
            english,
            &build,
            &vitals,
            &effects,
        );
        assert_eq!(
            facts,
            [
                Fact {
                    name: "Life",
                    now: Some(format!("{:.0}", vitals.max_health)),
                    then: format!("{:.0}", vitals.max_health * 1.2),
                },
                Fact {
                    name: "Armor",
                    now: Some("0".into()),
                    then: "6".into(),
                },
            ]
        );
        assert_eq!(vitals.armor, 0.0);
        let (_, _, owned) = purchased_attribute_equipment_for_test();
        assert!(changes(MarketItem::HardenedPlate, english, &build, &vitals, &owned).is_empty());
    }

    #[test]
    fn every_good_and_every_greater_piece_has_a_picture() {
        let goods = CONSUMABLES.into_iter().chain(ALL_EQUIPMENT);
        for id in goods
            .map(MarketItem::id)
            .chain(RecipeId::ALL.map(RecipeId::id))
        {
            assert!(kit::painted(id), "{id}");
        }
    }
}
