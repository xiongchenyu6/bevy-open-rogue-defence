//! What the screen says: numbers on it, and the words on the card when something is pointed at.
use super::super::{
    GATE_REBUILD_SECONDS, available_bond_cards, available_bond_cards_at,
    localization::{boss_name, hero_name, skill_name},
    progression::{bond_cost, skill_cost},
    trial::{
        GOLD_DURATION, GOLD_LEVEL_COUNT, GOLD_TARGET_COUNT, GOLD_UNLOCK_AT, TOWER_DURATION,
        TOWER_FLOOR_COUNT, TOWER_UNLOCK_AT, gold_prize, tower_prize,
    },
};
use super::*;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Reading {
    Wave,
    Clock,
    Level,
    Health,
    Gate,
    Gold,
    Wood,
    Skulls,
    SkillPrice,
    BondPrice,
    MarketPrice,
    /// What there is and what it costs, in one word.
    SkillFund,
    BondFund,
    MarketFund,
    Tower,
    Treasure,
    Fruits,
    Encounters,
    Speed,
}

/// What a part of the screen is about.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Topic {
    March,
    Gate,
    Hero,
    Life,
    Skill(usize),
    Ultimate,
    Dodge,
    Skills,
    Bonds,
    Market,
    Tower,
    Treasure,
    Recruit,
    Encounter,
    Speed,
    Pause,
}

pub(super) fn minutes(seconds: f32) -> String {
    let seconds = seconds.max(0.0).ceil() as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// How much of the gate stands; while it is built again, how far that has come.
pub(super) fn gate_stands(session: &GameSession) -> f32 {
    if session.core_hp > 0.0 {
        session.core_hp / session.core_max_hp.max(1.0)
    } else {
        1.0 - rebuilt_in(session) / GATE_REBUILD_SECONDS
    }
}

/// Seconds. The moment it falls the clock has not begun yet.
fn rebuilt_in(session: &GameSession) -> f32 {
    if session.gate_revive_remaining > 0.0 {
        session.gate_revive_remaining
    } else {
        GATE_REBUILD_SECONDS
    }
}

/// At most four characters.
fn short(number: u32) -> String {
    match number {
        0..1_000 => number.to_string(),
        1_000..10_000 => format!("{}.{}k", number / 1_000, number / 100 % 10),
        1_000_000.. => format!("{}m", number / 1_000_000),
        _ => format!("{}k", number / 1_000),
    }
}

/// The shade over a challenge and whether it can begin.
pub(super) fn trial(elapsed: f32, opens: f32, running: bool, rest: f32, more: bool) -> (f32, bool) {
    if running {
        (0.0, false)
    } else if !more {
        (1.0, false)
    } else if elapsed < opens {
        (1.0 - elapsed / opens, false)
    } else {
        (rest.clamp(0.0, 1.0), rest <= 0.0)
    }
}

impl State<'_> {
    pub(super) fn can_learn(&self) -> bool {
        self.draft.waits(DraftKind::Skill)
            || self.session.skill_points > 0
            || self.session.gold >= skill_cost(&self.economy)
    }

    pub(super) fn can_bond(&self) -> bool {
        self.draft.waits(DraftKind::Bond)
            || (self.bonds.free()
                || self.session.wood >= bond_cost(&self.session, &self.encounters))
                && !available_bond_cards_at(&self.build, &self.session).is_empty()
    }

    pub(super) fn can_buy(&self) -> bool {
        self.market.closed_for(&self.session) <= 0.0
            && self
                .market
                .cheapest(&self.effects)
                .is_some_and(|price| self.session.kills >= price)
    }

    /// A challenge leads to the next one until it is lost or called off.
    fn goes_on(&self, series: bool) -> &'static str {
        match (series, self.language.is_chinese()) {
            (false, false) => "The next one follows by itself until you lose or press again.",
            (false, true) => "获胜后自动进入下一场，直到失败或再次按下。",
            (true, false) => "One follows the other. Press again to stop after this one.",
            (true, true) => "正在连续挑战，再按一次即在本场后停止。",
        }
    }

    fn free(&self) -> String {
        self.language.pick("Free", "免费").into()
    }

    /// The word on a button whose cards were put off for later.
    fn put_off(&self) -> (String, Color) {
        (self.language.pick("Choose", "待选").into(), kit::GREEN)
    }

    /// "2.6k/10k", or the word that stands for the price.
    fn fund(&self, have: u32, price: Reading) -> (String, Color) {
        let (text, colour) = self.read(price);
        match text.parse() {
            Ok(price) => (format!("{}/{}", short(have), short(price)), colour),
            Err(_) => (text, colour),
        }
    }

    fn read(&self, reading: Reading) -> (String, Color) {
        let (session, vitals) = (&self.session, &self.vitals);
        let payable = |yes: bool| if yes { kit::GOLD } else { kit::SOFT };
        let challenge = |running: bool, left: f32, level: u8, levels: usize| {
            if running {
                (format!("{left:.0}"), kit::GOLD)
            } else if usize::from(level) >= levels {
                ("✓".into(), kit::GREEN)
            } else {
                ((level + 1).to_string(), kit::PAPER)
            }
        };
        match reading {
            Reading::Wave if session.save_active => ("★".into(), kit::GOLD),
            Reading::Wave => (session.wave.to_string(), kit::GOLD),
            Reading::Clock if session.save_active => (minutes(session.save_remaining), kit::GOLD),
            Reading::Clock => (minutes(session.duration - session.elapsed), kit::PAPER),
            Reading::Level => (session.level.to_string(), kit::PAPER),
            Reading::Health if vitals.alive => (
                [vitals.health, vitals.max_health]
                    .map(kit::whole)
                    .join(" / "),
                Color::WHITE,
            ),
            Reading::Health if vitals.lives_remaining() > 0 => (
                format!(
                    "{} {:.0}",
                    self.language.pick("back in", "复活"),
                    vitals.revive_remaining.ceil()
                ),
                kit::GOLD,
            ),
            Reading::Health => (self.language.pick("fallen", "阵亡").into(), kit::RED),
            Reading::Gate if session.core_hp > 0.0 => (
                // it stands until nothing is left of it
                format!(
                    "{} {:.0}%",
                    self.language.pick("Gate", "城门"),
                    (gate_stands(session) * 100.0).max(1.0)
                ),
                Color::WHITE,
            ),
            Reading::Gate => (
                format!(
                    "{} {:.0}",
                    self.language.pick("Gate rises in", "城门重建"),
                    rebuilt_in(session).ceil()
                ),
                kit::GOLD,
            ),
            Reading::Gold => (purse(session.gold), kit::PAPER),
            Reading::Wood => (purse(session.wood), kit::PAPER),
            Reading::Skulls => (purse(session.kills), kit::PAPER),
            Reading::SkillPrice if self.draft.waits(DraftKind::Skill) => self.put_off(),
            Reading::SkillPrice if session.skill_points > 0 => (self.free(), kit::GREEN),
            Reading::SkillPrice => (
                skill_cost(&self.economy).to_string(),
                payable(self.can_learn()),
            ),
            Reading::BondPrice if self.draft.waits(DraftKind::Bond) => self.put_off(),
            Reading::BondPrice => {
                if available_bond_cards_at(&self.build, session).is_empty() {
                    ("–".into(), kit::SOFT)
                } else if self.bonds.free() {
                    (self.free(), kit::GREEN)
                } else {
                    (
                        bond_cost(session, &self.encounters).to_string(),
                        payable(self.can_bond()),
                    )
                }
            }
            Reading::SkillFund => self.fund(session.gold, Reading::SkillPrice),
            Reading::BondFund => self.fund(session.wood, Reading::BondPrice),
            Reading::MarketFund => self.fund(session.kills, Reading::MarketPrice),
            Reading::MarketPrice => {
                let closed = self.market.closed_for(session);
                if closed > 0.0 {
                    (minutes(closed), kit::SOFT)
                } else {
                    self.market
                        .cheapest(&self.effects)
                        .map_or(("–".into(), kit::SOFT), |price| {
                            (price.to_string(), payable(session.kills >= price))
                        })
                }
            }
            Reading::Tower => challenge(
                self.tower.active,
                self.tower.remaining,
                self.tower.level,
                TOWER_FLOOR_COUNT,
            ),
            Reading::Treasure => challenge(
                self.treasure.active,
                self.treasure.remaining,
                self.treasure.level,
                GOLD_LEVEL_COUNT,
            ),
            Reading::Fruits => (self.recruitment.fruit_count.to_string(), kit::PAPER),
            Reading::Encounters => (
                (self.encounters.banked + u8::from(self.encounters.pending())).to_string(),
                kit::PAPER,
            ),
            Reading::Speed => (format!("{}×", self.speed.times()), kit::GOLD),
        }
    }

    fn topic(&self, topic: Topic) -> Hint {
        let (session, vitals) = (&self.session, &self.vitals);
        let zh = self.language.is_chinese();
        let pick = |en: &'static str, zh: &'static str| self.language.pick(en, zh);
        let opens = |at: f32| {
            let left = at - session.elapsed;
            (left > 0.0).then(|| {
                if zh {
                    format!("\n{} 后开启。", minutes(left))
                } else {
                    format!("\nOpens in {}.", minutes(left))
                }
            })
        };
        match topic {
            Topic::March if session.save_active => Hint::new(
                pick("The last minute", "最后一分钟"),
                pick(
                    "The echo of the rift tries to erase what you won. Hold out until the time is over.",
                    "裂隙回响试图抹去你的战果。坚持到时间结束。",
                ),
            ),
            Topic::March => {
                let next = usize::from(session.bosses_defeated.min(4));
                Hint::new(
                    if zh {
                        format!("第 {} 波 / 25", session.wave)
                    } else {
                        format!("Wave {} of 25", session.wave)
                    },
                    if zh {
                        format!(
                            "骷髅标出五名首领的位置。下一名：{}。\n提前清空道路会引来老兵：他们更强，掉落的金币却少。",
                            boss_name(*self.language, next)
                        )
                    } else {
                        format!(
                            "The skulls mark the five bosses. Next: {}.\nClear the road early and veterans come: stronger, with little gold.",
                            boss_name(*self.language, next)
                        )
                    },
                )
            }
            Topic::Gate => Hint::new(
                format!(
                    "{} {} / {}",
                    pick("The gate", "城门"),
                    kit::whole(session.core_hp.max(0.0).ceil()),
                    kit::whole(session.core_max_hp)
                ),
                pick(
                    "Whoever comes through to it batters it down. When it falls, a fifth of your gold is carried off; it rises again in a moment, a fifth stronger.",
                    "冲到城门前的敌人会攻打城门。城门倒塌时，五分之一的金币会被劫走；片刻后重建，耐久提高五分之一。",
                ),
            ),
            Topic::Hero => {
                let hero = &HEROES[self.hero.kind.index()];
                let more = if session.xp_next == u32::MAX {
                    String::new()
                } else if zh {
                    format!("距下一级还需 {} 经验。\n", session.xp_next - session.xp)
                } else {
                    format!(
                        "{} experience to the next level.\n",
                        session.xp_next - session.xp
                    )
                };
                Hint::new(
                    if zh {
                        format!("{} · {} 级", hero.name, session.level)
                    } else {
                        format!(
                            "{} · level {}",
                            hero_name(*self.language, self.hero.kind),
                            session.level
                        )
                    },
                    format!(
                        "{more}{}",
                        pick(
                            "Press for attributes, bonds and equipment.",
                            "点击查看属性、羁绊与装备。",
                        )
                    ),
                )
            }
            Topic::Life => Hint::new(
                if zh {
                    format!("剩余 {} 条命", vitals.lives_remaining())
                } else {
                    format!("{} lives left", vitals.lives_remaining())
                },
                pick(
                    "Whoever falls returns at the gate after a while and has one life less. The expedition is lost with the last one; a fallen gate only costs gold.",
                    "倒下后会在城门处归来，并失去一条命。最后一条命耗尽则远征失败；城门倒塌只会损失金币。",
                ),
            ),
            Topic::Skill(slot) => match self.skill(slot) {
                Some((skill, rank)) => Hint::new(
                    skill_name(*self.language, skill),
                    self.book.telling(skill, rank),
                ),
                None => Hint::new(
                    pick("Free place", "空技能位"),
                    pick("Gold teaches a new skill.", "用金币学习新技能。"),
                ),
            },
            Topic::Ultimate => {
                let kind = self.hero.kind;
                let left = self.ultimate.remaining;
                Hint::new(
                    super::super::hero_abilities::ultimate_name(*self.language, kind),
                    format!(
                        "{}{}",
                        super::super::hero_abilities::ultimate_effect(*self.language, kind),
                        if left <= 0.0 {
                            String::new()
                        } else if zh {
                            format!("\n{left:.0} 秒后就绪。")
                        } else {
                            format!("\nReady in {left:.0} s.")
                        }
                    ),
                )
            }
            Topic::Dodge => Hint::new(
                pick("Dodge", "闪避"),
                pick(
                    "A dash of 3 m where you are heading. Nothing hurts while it lasts.",
                    "朝移动方向冲刺 3 米，期间不受伤害。",
                ),
            ),
            Topic::Skills if self.draft.waits(DraftKind::Skill) => Hint::new(
                pick("Learn a skill", "学习技能"),
                pick(
                    "The cards you put off wait here.",
                    "稍后再选的卡牌留在这里。",
                ),
            ),
            Topic::Bonds if self.draft.waits(DraftKind::Bond) => Hint::new(
                pick("Draw a bond", "抽取羁绊"),
                pick(
                    "The cards you put off wait here.",
                    "稍后再选的卡牌留在这里。",
                ),
            ),
            Topic::Skills => {
                let cost = skill_cost(&self.economy);
                Hint::new(
                    pick("Learn a skill", "学习技能"),
                    match (session.skill_points, zh) {
                        (0, true) => {
                            format!("花 {cost} 金币，从几个技能中选一个；重复选择可升级。")
                        }
                        (0, false) => format!(
                            "{cost} gold for one of several skills. Taking one again raises its rank."
                        ),
                        (free, true) => format!("还有 {free} 次免费学习。"),
                        (free, false) => format!("{free} free to choose."),
                    },
                )
            }
            Topic::Bonds => {
                let title = pick("Draw a bond", "抽取羁绊");
                if available_bond_cards(&self.build).is_empty() {
                    Hint::new(
                        title,
                        pick("Every bond card is yours.", "已拥有全部羁绊卡牌。"),
                    )
                } else if available_bond_cards_at(&self.build, session).is_empty() {
                    Hint::new(
                        title,
                        pick(
                            "New bonds open at level 20, 40 and 50, or after 8, 15 and 20 minutes.",
                            "新的羁绊在 20、40、50 级或第 8、15、20 分钟开放。",
                        ),
                    )
                } else {
                    let cost = bond_cost(session, &self.encounters);
                    Hint::new(
                        title,
                        if zh {
                            format!("花 {cost} 木材选一张羁绊卡牌。集齐一组羁绊后获得强力效果。")
                        } else {
                            format!(
                                "{cost} wood for one of several cards. A complete bond gives a strong effect."
                            )
                        },
                    )
                }
            }
            Topic::Market => Hint::new(
                pick("Black market", "黑市"),
                format!(
                    "{}{}",
                    pick(
                        "Equipment for skulls, one for every fallen enemy. New goods every 3 minutes.",
                        "用骷髅换取装备，每击败一名敌人获得一枚。货品每 3 分钟更新。",
                    ),
                    opens(super::super::market::MARKET_UNLOCK_AT).unwrap_or_default()
                ),
            ),
            Topic::Tower => {
                let (growth, wood) = tower_prize(&self.tower);
                let growth = growth.words(*self.language);
                let floor = usize::from(self.tower.level) + 1;
                if floor > TOWER_FLOOR_COUNT {
                    return Hint::new(
                        pick("Tower trial", "试炼塔"),
                        pick("Every floor is won.", "所有楼层均已通过。"),
                    );
                }
                Hint::new(
                    if zh {
                        format!("试炼塔 · 第 {floor} 层")
                    } else {
                        format!("Tower trial · floor {floor}")
                    },
                    if zh {
                        format!(
                            "召来一名强敌，{TOWER_DURATION:.0} 秒内击败即可永久获得{growth}，另得 {wood} 木材。{}{}",
                            self.goes_on(self.tower.series),
                            opens(TOWER_UNLOCK_AT).unwrap_or_default()
                        )
                    } else {
                        format!(
                            "Calls a strong opponent. Beat it within {TOWER_DURATION:.0} s: {growth} for good and {wood} wood. {}{}",
                            self.goes_on(self.tower.series),
                            opens(TOWER_UNLOCK_AT).unwrap_or_default()
                        )
                    },
                )
            }
            Topic::Treasure => {
                let gold = gold_prize(&self.treasure, &self.encounters);
                let level = usize::from(self.treasure.level) + 1;
                if level > GOLD_LEVEL_COUNT {
                    return Hint::new(
                        pick("Gold trial", "金币挑战"),
                        pick("Every level is won.", "所有等级均已通过。"),
                    );
                }
                Hint::new(
                    if zh {
                        format!("金币挑战 · 第 {level} 级")
                    } else {
                        format!("Gold trial · level {level}")
                    },
                    if zh {
                        format!(
                            "召来 {GOLD_TARGET_COUNT} 名运金者，{GOLD_DURATION:.0} 秒内全部拦下可得 {gold} 金币。{}{}",
                            self.goes_on(self.treasure.series),
                            opens(GOLD_UNLOCK_AT).unwrap_or_default()
                        )
                    } else {
                        format!(
                            "Calls {GOLD_TARGET_COUNT} gold bearers. Stop all of them within {GOLD_DURATION:.0} s for {gold} gold. {}{}",
                            self.goes_on(self.treasure.series),
                            opens(GOLD_UNLOCK_AT).unwrap_or_default()
                        )
                    },
                )
            }
            Topic::Recruit => Hint::new(
                pick("Golden fruit", "黄金果实"),
                pick(
                    "Another commander takes over and keeps skills, bonds and equipment. The old one's nature lives on in them.",
                    "由另一位指挥官接任，保留技能、羁绊与装备，并继承前任的天赋。",
                ),
            ),
            Topic::Encounter => Hint::new(
                pick("Encounter", "奇遇"),
                pick(
                    "One of three events, each with a gain and a price. It waits until you choose.",
                    "三选一，每个事件都有收益与代价，可以稍后再选。",
                ),
            ),
            Topic::Speed => Hint::new(
                pick("Battle speed", "战斗速度"),
                pick("Once, twice or four times as fast.", "一倍、两倍或四倍速。"),
            ),
            Topic::Pause => Hint::new(pick("Pause", "暂停"), ""),
        }
    }
}

pub(super) fn read(state: State, mut texts: Query<(&Reading, &mut Text, &mut TextColor)>) {
    for (reading, mut text, mut colour) in &mut texts {
        let (words, shade) = state.read(*reading);
        if text.0 != words {
            text.0 = words;
        }
        colour.set_if_neq(TextColor(shade));
    }
}

/// The card is only written for what is pointed at.
pub(super) fn explain(
    state: State,
    mut topics: Query<(
        &Topic,
        &Interaction,
        Has<super::super::controller_input::ControllerFocused>,
        &mut Hint,
    )>,
) {
    for (topic, interaction, focused, mut hint) in &mut topics {
        if focused || *interaction != Interaction::None {
            hint.set_if_neq(state.topic(*topic));
        }
    }
}

/// What is in a purse. A longer number would end under the button beside it.
fn purse(amount: u32) -> String {
    match amount {
        0..100_000 => kit::whole(amount as f32),
        _ => format!("{}k", amount / 1_000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_purse_is_written_in_thousands() {
        for (amount, text) in [
            (903, "903"),
            (22_650, "22,650"),
            (99_999, "99,999"),
            (123_456, "123k"),
        ] {
            assert_eq!(purse(amount), text);
        }
    }

    #[test]
    fn a_challenge_waits_opens_runs_and_rests() {
        assert_eq!(trial(9.0, 18.0, false, 0.0, true), (0.5, false));
        assert_eq!(trial(18.0, 18.0, false, 0.0, true), (0.0, true));
        assert_eq!(trial(30.0, 18.0, true, 0.0, true), (0.0, false));
        assert_eq!(trial(60.0, 18.0, false, 0.25, true), (0.25, false));
        assert_eq!(trial(60.0, 18.0, false, 0.0, false), (1.0, false));
    }

    #[test]
    fn a_fallen_gate_counts_four_steps_and_rises_with_them() {
        let mut session = GameSession {
            core_hp: 0.0,
            ..default()
        };
        for (left, steps, stands) in [
            (0.0, 4.0, 0.0),
            (3.01, 4.0, 0.2475),
            (3.0, 3.0, 0.25),
            (2.0, 2.0, 0.5),
            (0.01, 1.0, 0.9975),
        ] {
            session.gate_revive_remaining = left;
            assert_eq!(rebuilt_in(&session).ceil(), steps);
            assert!((gate_stands(&session) - stands).abs() < 1e-4, "{left}");
        }
        session.core_hp = session.core_max_hp * 0.4;
        assert!((gate_stands(&session) - 0.4).abs() < 1e-5);
    }

    #[test]
    fn a_number_on_a_tile_is_short() {
        for (number, text) in [
            (0, "0"),
            (999, "999"),
            (2_661, "2.6k"),
            (10_120, "10k"),
            (3_400_000, "3m"),
        ] {
            assert_eq!(short(number), text);
        }
    }

    #[test]
    fn a_clock_shows_minutes_and_seconds() {
        assert_eq!(minutes(1500.0), "25:00");
        assert_eq!(minutes(61.2), "1:02");
        assert_eq!(minutes(-3.0), "0:00");
    }
}
