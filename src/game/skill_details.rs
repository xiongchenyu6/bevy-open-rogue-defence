//! What the interface says about a skill: one sentence on what it does, and its numbers, taken from
//! the same functions the fight uses.
use super::{
    GameLanguage, HeroVitals, PlayerBuild, SkillId,
    bonds::{BondRuntime, DamageElement, DamageProfile},
    combat::market_outgoing_damage_multiplier,
    content::SkillTrigger,
    encounters::EncounterState,
    kit::Fact,
    market::MarketEffects,
    skills::{self, SkillRuntime},
};
use bevy::{ecs::system::SystemParam, prelude::*};

/// Both languages, in the order of the skills. Numbers that change with the rank stand in the facts.
const SAYS: [(&str, &str); SkillId::COUNT] = [
    (
        "Lightning strikes an enemy and leaps on to others near him.",
        "闪电击中敌人，并跃向附近的其他敌人。",
    ),
    (
        "Some of the basic attacks carry a burning arrow. Its target burns for as much again over 3 s.",
        "部分普通攻击附带火箭，目标在 3 秒内再受到等量燃烧伤害。",
    ),
    (
        "A lance of ice flies through two enemies and slows them by 30%. At rank 5 it freezes them.",
        "冰枪贯穿两名敌人并减速 30%，5 级时将其冻结。",
    ),
    (
        "A wall of water rolls down the road. Whoever it hits is wet and slow.",
        "水墙沿路推进，命中的敌人潮湿并减速。",
    ),
    (
        "Skeletons climb out of the ground and stand guard before the gate.",
        "骷髅破土而出，守在城门之前。",
    ),
    (
        "Ghostly hounds hunt the enemies for 10 s.",
        "灵犬追猎敌人，持续 10 秒。",
    ),
    (
        "Blades circle around you. They cut an enemy at most once a second.",
        "环刃绕身飞旋，对同一敌人每秒最多命中一次。",
    ),
    (
        "Some of the basic attacks loose a fan of arrows that pass through everything.",
        "部分普通攻击射出扇形箭雨，贯穿沿途一切敌人。",
    ),
    (
        "A star flies at an enemy and bursts among those around him.",
        "飞星命中敌人，并在人群中爆裂。",
    ),
    (
        "A blow on the ground breaks the road open before you and stuns for 0.6 s.",
        "重击地面，震裂前方道路，眩晕 0.6 秒。",
    ),
    (
        "Every spell leaves a seal on the enemies it hits. The fourth seal explodes.",
        "法术命中时留下印记，第四枚印记引发爆炸。",
    ),
    (
        "The ground around you glows and burns enemies every 0.5 s.",
        "身周大地灼热，每 0.5 秒灼烧敌人。",
    ),
    (
        "A thundercloud hangs over the enemies for 4 s and strikes every 0.6 s.",
        "雷云笼罩敌群 4 秒，每 0.6 秒落雷一次。",
    ),
    (
        "A meteor falls on the thickest crowd.",
        "陨石砸向最密集的敌群。",
    ),
    (
        "Icicles fall and leave a frozen field for 5 s. Whoever is hit three times in it freezes.",
        "冰锥坠落，留下持续 5 秒的冰原；在其中受击三次的敌人会被冻结。",
    ),
    (
        "A whirlwind drags ordinary enemies together for 4 s.",
        "旋风将普通敌人卷到一处，持续 4 秒。",
    ),
    (
        "An elemental of water fights for 12 s. Its attacks make enemies wet; when it goes, it mends the gate.",
        "水元素协战 12 秒，攻击附加潮湿，消散时修复城门。",
    ),
    (
        "A ballista on the wall fires for 16 s, first at whoever storms the gate. It is silent while the gate is down.",
        "城墙弩炮开火 16 秒，优先射击攻城者；城门倒塌期间停火。",
    ),
    (
        "The strongest enemy falls ill for 8 s and infects those around him. The weakened die at once.",
        "最强的敌人染疫 8 秒并传染周围，虚弱者直接处决。",
    ),
    (
        "Flying swords seek out enemies by themselves.",
        "飞剑自行寻敌斩击。",
    ),
    (
        "Repeats the last spell, weaker.",
        "以较弱的威力重复上一个法术。",
    ),
    (
        "A banner stands for 10 s. Under it you attack faster, take less damage, and the gate mends itself.",
        "战旗屹立 10 秒，提高攻速、减少所受伤害，并持续修复城门。",
    ),
    (
        "A golden blast. Whoever dies in it may leave more gold.",
        "金色爆炸，死于其中的敌人可能留下更多金币。",
    ),
    (
        "A wheel of blood cuts its way out, comes back burning and cuts again.",
        "血轮斩出，燃烧着折返，再次切割。",
    ),
    (
        "Pillars of light come down on many enemies at once.",
        "光柱同时降临于众多敌人。",
    ),
    (
        "A blow that would kill you does not. You rise from the ashes in a blast of fire, without losing a life.",
        "抵消致命一击，于烈焰爆发中重生，不失去生命次数。",
    ),
    (
        "A dragon of ice and bone fights for 20 s. Its breath passes through enemies and freezes them.",
        "骨冰巨龙协战 20 秒，吐息贯穿并冻结敌人。",
    ),
    (
        "A stone ancestor fights for 18 s, draws ordinary enemies to him and slams the ground every 3 s.",
        "石像先祖协战 18 秒，牵引普通敌人，每 3 秒震击地面。",
    ),
    (
        "Strengthens attacks, spells and summons in turn, 4 s each. At rank 5 all three at once.",
        "依次强化攻击、法术与召唤，每项 4 秒；5 级时三者同时生效。",
    ),
    (
        "The die decides: lightning, a rain of fire, healing, gold or hounds.",
        "由命运决定：雷暴、火雨、治疗、金币或灵犬。",
    ),
    (
        "A beam of fire sweeps before you for 2 s and burns every 0.25 s.",
        "烈焰射线在身前扫射 2 秒，每 0.25 秒灼烧一次。",
    ),
    (
        "Mines lie on the road for 15 s and go off under the first foot. At most six lie at once.",
        "地雷在路面埋伏 15 秒，一触即爆，最多同时存在六枚。",
    ),
];

pub(crate) fn sentence(language: GameLanguage, skill: SkillId) -> &'static str {
    let (en, zh) = SAYS[usize::from(skill.0)];
    language.pick(en, zh)
}

/// The rank after the next lesson.
pub(crate) fn next_rank(skill: SkillId, rank: u8) -> u8 {
    rank.max((rank + 1).min(skill.definition().max_rank))
}

/// Everything the numbers of a skill depend on.
#[derive(SystemParam)]
pub(crate) struct Book<'w> {
    pub language: Res<'w, GameLanguage>,
    pub build: Res<'w, PlayerBuild>,
    vitals: Res<'w, HeroVitals>,
    runtime: Res<'w, SkillRuntime>,
    bonds: Res<'w, BondRuntime>,
    market: Res<'w, MarketEffects>,
    encounters: Res<'w, EncounterState>,
}

impl Book<'_> {
    /// The numbers of a skill he has at `rank` (0: not learned), if `build` were his.
    /// The numbers of a skill: as they are, if it is learned, and as they would be a rank higher.
    pub fn facts(&self, skill: SkillId, rank: u8, build: &PlayerBuild) -> Vec<Fact> {
        let next = next_rank(skill, rank);
        let index = usize::from(skill.0);
        let mut facts = Vec::new();
        let mut fact = |name: &'static str, value: &dyn Fn(u8) -> Option<String>| {
            if let Some(then) = value(next) {
                facts.push(Fact {
                    name,
                    now: if rank == 0 { None } else { value(rank) },
                    then,
                });
            }
        };
        let pick = |en, zh| self.language.pick(en, zh);
        let seconds = pick("s", "秒");
        let metres = pick("m", "米");

        fact(damage_name(*self.language, index), &|rank| {
            self.damage(skill, rank, build)
                .map(|damage| round(damage, 100.0))
        });
        if index == 23 {
            fact(pick("On its way back", "折返伤害"), &|rank| {
                self.returning(rank, build)
                    .map(|damage| round(damage, 100.0))
            });
        }
        if let Some((name, count)) = number_of(*self.language, index) {
            fact(name, &|rank| Some(count(rank).to_string()));
        }
        if let Some((name, share)) = share(*self.language, index) {
            fact(name, &|rank| Some(format!("{:.0}%", share(rank) * 100.0)));
        }
        if index == 29 {
            fact(pick("Gold", "金币"), &|rank| {
                Some(format!("{:.0}", skills::fate_gold(rank)))
            });
        }
        match index {
            3 => fact(pick("Width", "宽度"), &|rank| {
                Some(format!("{} {metres}", 11 + rank))
            }),
            17 => fact(pick("Reach", "射程"), &|rank| {
                Some(format!("{:.0} {metres}", skills::turret_reach(rank)))
            }),
            30 => fact(pick("Reach", "射程"), &|rank| {
                Some(format!("{:.0} {metres}", 12.0 * skills::rank_size(rank)))
            }),
            // how far a blade is wide tells nobody anything
            6 => {}
            _ => fact(
                match index {
                    0 => pick("Leaps over", "弹射距离"),
                    9 => pick("Reach", "距离"),
                    18 => pick("Infects within", "传染半径"),
                    27 => pick("Draws from", "牵引半径"),
                    _ => pick("Radius", "半径"),
                },
                &|rank| {
                    skills::skill_effect_radius(index, rank)
                        .map(|radius| format!("{} {metres}", round(radius, 10.0)))
                },
            ),
        }
        match skill.definition().trigger {
            SkillTrigger::Cooldown => fact(pick("Every", "间隔"), &|rank| {
                Some(format!(
                    "{} {seconds}",
                    round(skills::rank_cooldown(index, rank), 10.0)
                ))
            }),
            SkillTrigger::EveryNthAttack(_) => fact(pick("Every", "触发"), &|rank| {
                let n = skills::attacks_between(index, rank);
                Some(format!("{n} {}", pick("attacks", "次普攻")))
            }),
            SkillTrigger::EveryNthSpell(n) => fact(pick("Every", "触发"), &|_| {
                Some(format!("{n} {}", pick("spells", "次法术")))
            }),
            SkillTrigger::Passive if index == 25 => fact(pick("Every", "间隔"), &|_| {
                Some(format!("{:.0} {seconds}", skills::skill_cooldown(index)))
            }),
            SkillTrigger::Passive => {}
        }
        facts
    }

    /// What one hit does before the target defends itself, with everything that strengthens it now.
    pub fn damage(&self, skill: SkillId, rank: u8, build: &PlayerBuild) -> Option<f32> {
        let index = usize::from(skill.0);
        let base = skills::skill_preview_damage(index, rank, build, &self.vitals, &self.runtime)?;
        let profile = if index == 23 {
            DamageProfile::PHYSICAL_ATTACK
        } else {
            DamageProfile::for_skill(index)
        };
        Some(self.strengthened(skill, rank, base, profile, build))
    }

    /// The blood wheel burns when it comes back.
    fn returning(&self, rank: u8, build: &PlayerBuild) -> Option<f32> {
        let base = skills::skill_preview_damage(23, rank, build, &self.vitals, &self.runtime)?;
        let profile = DamageProfile::for_skill(23).with_burn();
        Some(self.strengthened(SkillId(23), rank, base, profile, build))
    }

    fn strengthened(
        &self,
        skill: SkillId,
        rank: u8,
        base: f32,
        profile: DamageProfile,
        build: &PlayerBuild,
    ) -> f32 {
        let mut build = build.clone();
        build.skills[usize::from(skill.0)] = rank;
        let mut vitals = self.vitals.clone();
        if skill.0 == 25 {
            // it bursts after he has risen
            vitals.alive = true;
            vitals.health = skills::ember_rebirth_health(vitals.max_health);
        }
        base * self.bonds.damage_multiplier(profile)
            * market_outgoing_damage_multiplier(&self.market, profile, &build, &vitals)
            * self.encounters.outgoing_damage_multiplier()
    }

    /// What makes this skill stronger, and what else there is to know.
    pub fn footnote(&self, skill: SkillId, rank: u8) -> String {
        let index = usize::from(skill.0);
        let pick = |en: &'static str, zh: &'static str| self.language.pick(en, zh);
        let power = skill.definition().effect.power;
        let mut notes: Vec<String> = Vec::new();
        let grows: Vec<&str> = [
            (
                power.attack_ratio > 0.0 || matches!(index, 7 | 18 | 23),
                pick("attack", "攻击力"),
            ),
            (power.spell_ratio > 0.0, pick("spell power", "法术强度")),
            (power.summon_ratio > 0.0, pick("summon power", "召唤强度")),
        ]
        .into_iter()
        .filter_map(|(grows, name)| grows.then_some(name))
        .collect();
        if !grows.is_empty() {
            notes.push(format!(
                "{}{}{}",
                pick("Grows with your ", "随"),
                grows.join(pick(" and ", "与")),
                pick(".", "提升。")
            ));
        }
        let charge = skills::attack_charge_requirement(index, rank.max(1));
        if charge > 0 {
            notes.push(if self.language.is_chinese() {
                format!("两次施放之间至少需要 {charge} 次普通攻击。")
            } else {
                format!("Takes {charge} basic attacks between two casts.")
            });
        }
        if rank == skill.definition().max_rank {
            notes.push(pick("Mastered.", "已精通。").into());
        }
        notes.join(self.language.pick(" ", ""))
    }

    /// Sentence, numbers and footnote of a skill he has, for the card of words.
    pub fn telling(&self, skill: SkillId, rank: u8) -> String {
        let numbers: Vec<String> = self
            .facts(skill, rank, &self.build)
            .into_iter()
            .map(|fact| {
                let gap = self.language.pick(" ", " ");
                format!("{}{gap}{}", fact.name, fact.now.unwrap_or(fact.then))
            })
            .collect();
        format!(
            "{}\n{}\n{}",
            sentence(*self.language, skill),
            numbers.join(" · "),
            self.footnote(skill, rank)
        )
    }
}

fn damage_name(language: GameLanguage, index: usize) -> &'static str {
    match index {
        11 | 12 | 14 | 18 | 30 => language.pick("Damage each time", "每次伤害"),
        15 => language.pick("Damage in all", "总伤害"),
        1 | 7 => language.pick("Damage an arrow", "每箭伤害"),
        _ => match DamageProfile::for_skill(index).element {
            DamageElement::Physical => language.pick("Damage", "物理伤害"),
            _ => language.pick("Damage", "伤害"),
        },
    }
}

type Count = fn(u8) -> u8;
type Share = fn(u8) -> f32;

fn number_of(language: GameLanguage, index: usize) -> Option<(&'static str, Count)> {
    let (en, zh, count): (_, _, Count) = match index {
        0 => ("Enemies", "命中敌人", skills::arc_chain_hit_count),
        2 => ("Lances", "冰枪", skills::frost_lance_count),
        4 => ("Skeletons at once", "同时骷髅", skills::bone_sentry_cap),
        5 => ("Hounds", "灵犬", skills::spirit_hound_count),
        6 => ("Blades", "环刃", skills::orbit_blade_count),
        7 => ("Arrows", "箭数", skills::piercing_volley_count),
        19 => ("Swords", "飞剑", skills::flying_sword_count),
        24 => ("Enemies", "命中敌人", skills::sky_judgment_target_count),
        _ => return None,
    };
    Some((language.pick(en, zh), count))
}

fn share(language: GameLanguage, index: usize) -> Option<(&'static str, Share)> {
    let (en, zh, share): (_, _, Share) = match index {
        20 => ("Strength", "威力", skills::prism_echo_share),
        21 => ("Damage taken", "所受伤害", |rank| {
            -skills::oath_banner_shield(rank)
        }),
        22 => ("Chance of gold", "金币概率", skills::transmute_chance),
        25 => ("Life regained", "恢复生命", |_| {
            skills::ember_rebirth_health(1.0)
        }),
        28 => ("Strengthens by", "强化幅度", skills::triune_share),
        29 => ("Healing", "治疗", skills::fate_healing),
        _ => return None,
    };
    Some((language.pick(en, zh), share))
}

/// Without decimals from `whole` on, otherwise with one if there is one.
fn round(value: f32, whole: f32) -> String {
    if value >= whole {
        return format!("{value:.0}");
    }
    let text = format!("{value:.1}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
}

#[cfg(test)]
#[path = "skill_details/tests.rs"]
mod tests;
