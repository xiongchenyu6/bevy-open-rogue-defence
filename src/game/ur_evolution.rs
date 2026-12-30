//! One irreversible specialisation per mastered UR skill, retained by hero absorption.
use super::{GameLanguage, SkillId};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum UrEvolutionPath {
    Surge,
    Control,
    Sustain,
}
impl UrEvolutionPath {
    pub const ALL: [Self; 3] = [Self::Surge, Self::Control, Self::Sustain];
    pub const fn index(self) -> usize {
        match self {
            Self::Surge => 0,
            Self::Control => 1,
            Self::Sustain => 2,
        }
    }
}
pub fn name(language: GameLanguage, skill: SkillId, path: UrEvolutionPath) -> &'static str {
    let labels = match skill.0 {
        26 => [
            ("Polar Tempest", "极地风暴"),
            ("Frozen Sovereign", "冰封主宰"),
            ("Twin Wyrms", "双龙永冬"),
        ],
        27 => [
            ("Earthbreaker", "裂地泰坦"),
            ("Gravity Sovereign", "引力主宰"),
            ("Gate Guardian", "城门守护"),
        ],
        28 => [
            ("War Engine", "战争引擎"),
            ("Arcane Engine", "秘法引擎"),
            ("Legion Engine", "军团引擎"),
        ],
        29 => [
            ("War Menagerie", "战兽军团"),
            ("Calamity Dice", "灾变骰子"),
            ("Golden Fortune", "黄金命运"),
        ],
        _ => [("Surge", "爆发"), ("Control", "控制"), ("Sustain", "续航")],
    };
    let (en, zh) = labels[path.index()];
    language.pick(en, zh)
}
pub fn sentence(language: GameLanguage, skill: SkillId, path: UrEvolutionPath) -> &'static str {
    let effects = match skill.0 {
        26 => [
            (
                "Every 3 s the wyrm lets a wave of frost loose on up to six enemies.",
                "骨龙每 3 秒释放一次寒潮，打击最多 6 名敌人。",
            ),
            (
                "Every 2 s the wyrm freezes the enemy nearest to you for 1.5 s.",
                "骨龙每 2 秒冻结离你最近的敌人 1.5 秒。",
            ),
            (
                "Two wyrms fight for you at the same time, and they do not leave.",
                "两条骨龙同时为你而战，不再离去。",
            ),
        ],
        27 => [
            (
                "Every 3 s the colossus strikes everybody within 5.5 m.",
                "巨像每 3 秒震击 5.5 米内的敌人。",
            ),
            (
                "Every second the colossus drags enemies within 6 m towards itself and crushes them.",
                "巨像每秒把 6 米内的敌人拖向自己并加以碾压。",
            ),
            (
                "In a fight the colossus restores 2% life to you and to the gate every 4 s.",
                "交战时，巨像每 4 秒为你恢复 2% 生命，并为城门恢复 2% 耐久。",
            ),
        ],
        28 => [
            (
                "Every 4th basic attack strikes once more for 70% of your attack.",
                "每 4 次普通攻击追加一次打击，造成 70% 攻击力的伤害。",
            ),
            (
                "Every 2.5 s an arc leaps to up to four enemies and does spell damage.",
                "每 2.5 秒放出一道电弧，对最多 4 名敌人造成法术伤害。",
            ),
            (
                "Every 3 s up to eight of your summons strike at once.",
                "每 3 秒，最多 8 个召唤物同时追加一次打击。",
            ),
        ],
        29 => [
            (
                "Every 6 s two hunting beasts join you, four at most.",
                "每 6 秒召来两只猎兽，最多同时 4 只。",
            ),
            (
                "Every 5 s up to six enemies are struck from the sky and stunned for 1 s.",
                "每 5 秒从天而降轰击最多 6 名敌人，并使其眩晕 1 秒。",
            ),
            (
                "In a fight you gain 20 gold and 4 wood every 8 s.",
                "交战时每 8 秒获得 20 金币与 4 木材。",
            ),
        ],
        _ => [("", ""), ("", ""), ("", "")],
    };
    let (en, zh) = effects[path.index()];
    language.pick(en, zh)
}
