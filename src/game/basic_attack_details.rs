//! What a basic attack does, in words, from the numbers that combat itself uses.
use super::basic_attacks::{
    BasicWeapon, RICOCHET_DAMAGE_RATIO, RICOCHET_RANGE, class_basic_stats, weapon,
};
use super::{GameLanguage, HeroKind, PlayerBuild};

pub(crate) fn weapon_name(language: GameLanguage, kind: HeroKind) -> &'static str {
    let (english, chinese) = match kind {
        HeroKind::StormSavant => ("Lightning bolt", "雷霆弹"),
        HeroKind::EmberRanger => ("Flaming crossbow", "烈焰弩"),
        HeroKind::StoneWarden => ("Stone sword", "岩刃"),
        HeroKind::SpiritKeeper => ("Spirit orb", "灵体法球"),
        HeroKind::TideWalker => ("Tidal daggers", "潮汐双刃"),
        HeroKind::StarWagerer => ("Arcane star", "奥术星弹"),
        HeroKind::FrostOracle => ("Frost shard", "寒冰棱晶"),
        HeroKind::IronBerserker => ("Blood axe", "血斧"),
        HeroKind::RiftDancer => ("Rift daggers", "裂隙双刃"),
        HeroKind::GroveArtificer => ("Mechanical crossbow", "机巧弩"),
        HeroKind::SolarVanguard => ("Solar sword", "日耀剑"),
        HeroKind::VoidReaper => ("Void scythe", "虚空镰"),
    };
    language.pick(english, chinese)
}

/// `hit` is the damage of one hit, `more_targets` what bonds add to a sweep.
pub(crate) fn attack_words(
    language: GameLanguage,
    kind: HeroKind,
    level: u32,
    build: &PlayerBuild,
    hit: f32,
    more_targets: usize,
) -> String {
    let stats = class_basic_stats(kind, level, build);
    let range = stats.range;
    let weapon = weapon(kind);
    let mut said = Vec::new();
    if weapon.melee() {
        let others = (stats.cleave_targets + more_targets).saturating_sub(1);
        let share = hit * stats.cleave_ratio;
        said.push(if language.is_chinese() {
            format!("挥击 {range:.1} 米内的敌人，造成 {hit:.0} 点伤害。")
        } else {
            format!("Strikes an enemy within {range:.1} m for {hit:.0} damage.")
        });
        if others > 0 {
            said.push(if language.is_chinese() {
                format!("同时波及身前另外 {others} 名敌人，造成 {share:.0} 点伤害。")
            } else {
                format!("The swing also catches {others} more in front of you for {share:.0}.")
            });
        }
        return said.join(language.pick(" ", ""));
    }
    let shots = stats.shots;
    let crossbow = weapon == BasicWeapon::Crossbow;
    said.push(if language.is_chinese() {
        let missile = if crossbow { "支箭" } else { "枚法弹" };
        format!("向 {range:.0} 米内的敌人射出 {shots} {missile}，每次命中造成 {hit:.0} 点伤害。")
    } else {
        let missile = match (crossbow, shots) {
            (true, 1) => "arrow",
            (true, _) => "arrows",
            (false, 1) => "bolt",
            (false, _) => "bolts",
        };
        format!("Shoots {shots} {missile} up to {range:.0} m far. A hit deals {hit:.0} damage.")
    });
    if build.pierce > 1 {
        said.push(if language.is_chinese() {
            format!("最多贯穿 {} 名敌人。", build.pierce)
        } else {
            format!("Each goes through up to {} enemies.", build.pierce)
        });
    }
    if stats.bounces > 0 {
        let kept = RICOCHET_DAMAGE_RATIO * 100.0;
        said.push(if language.is_chinese() {
            format!(
                "随后在 {RICOCHET_RANGE:.0} 米内弹射 {} 次，每次保留 {kept:.0}% 伤害。",
                stats.bounces
            )
        } else {
            format!(
                "Then it leaps on, up to {} times within {RICOCHET_RANGE:.0} m, and keeps {kept:.0}% of its damage each time.",
                stats.bounces
            )
        });
    }
    said.join(language.pick(" ", ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_carry_the_numbers_of_the_attack() {
        let build = PlayerBuild {
            multishot: 2,
            ricochet: 1,
            cleave: 2,
            ..Default::default()
        };
        let archer = class_basic_stats(HeroKind::EmberRanger, 20, &build);
        let words = attack_words(
            GameLanguage::English,
            HeroKind::EmberRanger,
            20,
            &build,
            120.0,
            0,
        );
        assert!(
            words.contains(&format!("{} arrows", archer.shots)),
            "{words}"
        );
        assert!(
            words.contains(&format!("{} times", archer.bounces)),
            "{words}"
        );
        assert!(words.contains("120 damage"), "{words}");

        let warrior = class_basic_stats(HeroKind::StoneWarden, 40, &build);
        let words = attack_words(
            GameLanguage::SimplifiedChinese,
            HeroKind::StoneWarden,
            40,
            &build,
            100.0,
            3,
        );
        let others = warrior.cleave_targets + 3 - 1;
        assert!(words.contains(&format!("另外 {others} 名")), "{words}");
        assert!(
            words.contains(&format!("{:.0} 点", 100.0 * warrior.cleave_ratio)),
            "{words}"
        );
    }
}
