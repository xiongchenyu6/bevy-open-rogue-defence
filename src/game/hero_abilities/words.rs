//! What the gifts of the commanders are called and what they do. The numbers are those of the code
//! that makes them happen.
use super::super::GameLanguage;
use super::*;

pub(crate) fn passive_name(language: GameLanguage, kind: HeroKind) -> &'static str {
    let (english, chinese) = match kind {
        HeroKind::StormSavant => ("Echo Formula", "余响算式"),
        HeroKind::EmberRanger => ("Hunt Rhythm", "追猎节拍"),
        HeroKind::StoneWarden => ("Gatekeeper", "守门山势"),
        HeroKind::SpiritKeeper => ("Spirit Pack", "契群"),
        HeroKind::TideWalker => ("Tidal Boundary", "潮霜交界"),
        HeroKind::StarWagerer => ("Lucky Chips", "有利筹码"),
        HeroKind::FrostOracle => ("Ice Prophecy", "冰镜预言"),
        HeroKind::IronBerserker => ("Blood Sustain", "铁血续战"),
        HeroKind::RiftDancer => ("Phase Step", "相位步"),
        HeroKind::GroveArtificer => ("Living Repairs", "活木修缮"),
        HeroKind::SolarVanguard => ("Dawn Oath", "黎明誓约"),
        HeroKind::VoidReaper => ("Void Echo", "虚相回声"),
    };
    language.pick(english, chinese)
}

pub(crate) fn passive_effect(language: GameLanguage, kind: HeroKind) -> String {
    let scale = HEROES[kind.index()].rarity.hero_ability_multiplier();
    let part = |ratio: f32| format!("{:.0}%", ratio * scale * 100.0);
    let (english, chinese) = match kind {
        HeroKind::StormSavant => (
            format!(
                "Every 6th spell projectile calls down one more bolt for {} of your attack.",
                part(0.4)
            ),
            format!(
                "每 6 枚法术投射物追加一道雷霆，造成 {} 攻击力的伤害。",
                part(0.4)
            ),
        ),
        HeroKind::EmberRanger => {
            let most = (ember_attack_speed_multiplier(12) - 1.0) * 100.0;
            (
                format!(
                    "Every basic attack makes the next ones faster, up to {most:.0}%. On the run it wears off."
                ),
                format!("每次普通攻击提高攻击速度，最多 {most:.0}%；移动时逐渐消退。"),
            )
        }
        HeroKind::StoneWarden => {
            let back = stone_guard_refund(100.0) * scale;
            (
                format!(
                    "While you stand within 8 m of the gate, {back:.0}% of the damage it takes is mended at once."
                ),
                format!("位于城门 8 米内时，城门所受伤害的 {back:.0}% 立即修复。"),
            )
        }
        HeroKind::SpiritKeeper => (
            format!(
                "A spirit fights at your side for good. Its shots deal {} of your attack. It counts as a summon.",
                part(1.1)
            ),
            format!(
                "一只灵体永久协战，每次射击造成 {} 攻击力的伤害，占用一个召唤位。",
                part(1.1)
            ),
        ),
        HeroKind::TideWalker => (
            format!(
                "Every 3.2 s the nearest enemy within 12 m is soaked. A soaked one freezes instead, and ice bursts around it for {} of your attack.",
                part(0.55)
            ),
            format!(
                "每 3.2 秒打湿 12 米内最近的敌人；若已潮湿则将其冻结，并爆发寒冰造成 {} 攻击力的伤害。",
                part(0.55)
            ),
        ),
        HeroKind::StarWagerer => {
            let (gold, wood) = ((18.0 * scale).round(), scale.ceil());
            (
                format!("Every 12th kill brings {gold} gold and {wood} wood."),
                format!("每击败 12 名敌人获得 {gold} 金币与 {wood} 木材。"),
            )
        }
        HeroKind::FrostOracle => (
            format!(
                "Every 5th spell projectile makes ice burst from the nearest enemy for {} of your attack.",
                part(0.55)
            ),
            format!(
                "每 5 枚法术投射物在最近的敌人处引爆寒冰，造成 {} 攻击力的伤害。",
                part(0.55)
            ),
        ),
        HeroKind::IronBerserker => {
            let healed = iron_berserker_kill_heal(100.0) * scale;
            (
                format!("Every 8th kill heals {healed:.0}% of your life."),
                format!("每击败 8 名敌人恢复 {healed:.0}% 最大生命。"),
            )
        }
        HeroKind::RiftDancer => {
            let faster = (rift_dancer_attack_speed_multiplier(1.0) - 1.0) * 100.0;
            (
                format!("You attack {faster:.0}% faster while you move."),
                format!("移动时攻击速度提高 {faster:.0}%。"),
            )
        }
        HeroKind::GroveArtificer => {
            let mended = 12.0 * scale;
            (
                format!(
                    "While you stand within 9 m of the gate, it regains {mended:.0} life every 6 s."
                ),
                format!("位于城门 9 米内时，每 6 秒修复 {mended:.0} 点城门耐久。"),
            )
        }
        HeroKind::SolarVanguard => {
            let mended = 24.0 * scale;
            (
                format!("Every 10th kill mends the gate by {mended:.0}."),
                format!("每击败 10 名敌人修复 {mended:.0} 点城门耐久。"),
            )
        }
        HeroKind::VoidReaper => (
            format!(
                "Every 5th basic attack sends out two echoes from the void for {} of your attack each.",
                part(0.45)
            ),
            format!(
                "每 5 次普通攻击追加 2 道虚空回声，各造成 {} 攻击力的伤害。",
                part(0.45)
            ),
        ),
    };
    if language.is_chinese() {
        chinese
    } else {
        english
    }
}

pub(crate) fn ultimate_name(language: GameLanguage, kind: HeroKind) -> &'static str {
    let (english, chinese) = match kind {
        HeroKind::StormSavant => ("Thunder Domain", "雷域"),
        HeroKind::EmberRanger => ("Scarlet Volley", "赤羽齐射"),
        HeroKind::StoneWarden => ("Mountain Anchor", "山岳锚定"),
        HeroKind::SpiritKeeper => ("Spirit March", "万灵行军"),
        HeroKind::TideWalker => ("Still Sea", "静海"),
        HeroKind::StarWagerer => ("Loaded Fate", "满载命运"),
        HeroKind::FrostOracle => ("Absolute Zero", "绝对零度"),
        HeroKind::IronBerserker => ("Iron Rampage", "钢铁狂袭"),
        HeroKind::RiftDancer => ("Phase Tempest", "相位剑暴"),
        HeroKind::GroveArtificer => ("Overdrive Citadel", "城垒超载"),
        HeroKind::SolarVanguard => ("Dawn Bastion", "曙光壁垒"),
        HeroKind::VoidReaper => ("Event Horizon", "事件视界"),
    };
    language.pick(english, chinese)
}

pub(crate) fn ultimate_effect(language: GameLanguage, kind: HeroKind) -> &'static str {
    let (english, chinese) = match kind {
        HeroKind::StormSavant => (
            "A storm stands over the enemies for 6 s and strikes every 0.6 s.",
            "雷域笼罩敌群 6 秒，每 0.6 秒落下一轮雷击。",
        ),
        HeroKind::EmberRanger => (
            "Five volleys fan out into the horde.",
            "向敌群连续射出 5 轮扇形箭雨。",
        ),
        HeroKind::StoneWarden => (
            "Mends the gate and slows everyone within 7.5 m to a crawl for 6 s.",
            "修复城门，并使 7.5 米内的敌人在 6 秒内步履维艰。",
        ),
        HeroKind::SpiritKeeper => (
            "Calls up to six spirit hounds for 12 s.",
            "召来最多 6 只灵兽协战 12 秒。",
        ),
        HeroKind::TideWalker => (
            "Three waves roll down the road. They wound, soak and slow.",
            "3 道巨浪沿道路推进，造成伤害并使敌人潮湿、减速。",
        ),
        HeroKind::StarWagerer => (
            "Fate helps where it hurts: it mends a weak gate, strikes a large horde, or brings gold, wood and skulls.",
            "命运雪中送炭：城门危急时修复，敌群密集时轰击，否则带来金币、木材与击杀数。",
        ),
        HeroKind::FrostOracle => (
            "Freezes the field, slows bosses, and bursts four times.",
            "冻结全场并减速首领，随后引爆 4 次寒霜冲击。",
        ),
        HeroKind::IronBerserker => (
            "Heals a quarter of the missing life and tears into everyone nearby with six blows.",
            "恢复四分之一已损失生命，并以 6 次重击撕开附近敌群。",
        ),
        HeroKind::RiftDancer => (
            "Eight cuts open where the enemies stand.",
            "在敌人脚下接连撕开 8 道裂隙。",
        ),
        HeroKind::GroveArtificer => (
            "Mends the gate, then the fort fires six salvos.",
            "修复城门，随后堡垒连续齐射 6 轮。",
        ),
        HeroKind::SolarVanguard => (
            "Mends gate and commander, then burns the road five times.",
            "治疗城门与指挥官，随后灼烧道路 5 次。",
        ),
        HeroKind::VoidReaper => (
            "An event horizon slows everyone and reaps five times at its heart.",
            "事件视界牵制全场，并在中心收割 5 次。",
        ),
    };
    language.pick(english, chinese)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gift_has_a_name_and_a_sentence_in_both_languages() {
        for kind in HeroKind::ALL {
            for language in GameLanguage::ALL {
                assert!(!passive_name(language, kind).is_empty());
                let ends = language.pick(".", "。");
                assert!(passive_effect(language, kind).ends_with(ends), "{kind:?}");
                assert!(ultimate_effect(language, kind).ends_with(ends), "{kind:?}");
            }
        }
    }

    #[test]
    fn the_numbers_grow_with_the_rarity_of_the_commander() {
        let english = GameLanguage::English;
        assert!(passive_effect(english, HeroKind::StormSavant).contains("40%"));
        assert!(passive_effect(english, HeroKind::VoidReaper).contains("83%"));
        assert!(passive_effect(english, HeroKind::StarWagerer).contains("21 gold and 2 wood"));
    }
}
