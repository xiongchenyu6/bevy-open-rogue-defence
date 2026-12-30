use bevy::prelude::*;

use super::content::{BOSSES, ENEMIES, HEROES};
use super::encounter_bosses::ADVENTURE_BOSSES;
use super::{BondCardId, BondId, Foe, HeroKind, SkillId};

/// The two faces of the interface. Both hold every Latin and Chinese character the player reads,
/// because a browser offers no system font to fall back on.
const TEXT_FONT: &str = "fonts/text.ttf";
const TITLE_FONT: &str = "fonts/title.ttf";

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum GameLanguage {
    #[default]
    English,
    SimplifiedChinese,
}

impl GameLanguage {
    pub const ALL: [Self; 2] = [Self::English, Self::SimplifiedChinese];

    pub fn parse(value: &str) -> Option<Self> {
        let normalized = value.trim().to_ascii_lowercase().replace('_', "-");
        match normalized.as_str() {
            "en" | "en-us" | "en-gb" | "english" => Some(Self::English),
            "zh" | "zh-cn" | "zh-hans" | "cn" | "chinese" => Some(Self::SimplifiedChinese),
            _ => None,
        }
    }

    pub const fn query_code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::SimplifiedChinese => "zh-CN",
        }
    }

    pub const fn html_lang(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::SimplifiedChinese => "zh-Hans",
        }
    }

    pub const fn is_chinese(self) -> bool {
        matches!(self, Self::SimplifiedChinese)
    }

    pub const fn pick<'a>(self, english: &'a str, chinese: &'a str) -> &'a str {
        match self {
            Self::English => english,
            Self::SimplifiedChinese => chinese,
        }
    }
}

#[derive(Resource, Clone)]
pub(super) struct UiFont {
    pub(super) text: Handle<Font>,
    pub(super) title: Handle<Font>,
}

/// This text is set in the title face.
#[derive(Component, Clone, Copy)]
pub(super) struct Title;

impl FromWorld for UiFont {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            text: assets.load(TEXT_FONT),
            title: assets.load(TITLE_FONT),
        }
    }
}

pub struct LocalizationPlugin;

impl Plugin for LocalizationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameLanguage>()
            .init_resource::<UiFont>()
            .add_observer(apply_ui_font);
    }
}

fn apply_ui_font(
    added: On<Add, TextFont>,
    faces: Res<UiFont>,
    mut fonts: Query<(&mut TextFont, Has<Title>), Without<super::asset_readiness::LoadingFallback>>,
) {
    if let Ok((mut font, title)) = fonts.get_mut(added.entity) {
        let face = if title { &faces.title } else { &faces.text };
        font.font = face.clone().into();
    }
}

/// "storm_savant" as "Storm Savant"
pub fn title_case(id: &str) -> String {
    let mut name = String::with_capacity(id.len());
    for word in id.split('_') {
        if !name.is_empty() {
            name.push(' ');
        }
        let (first, rest) = word.split_at(word.len().min(1));
        name.push_str(&first.to_ascii_uppercase());
        name.push_str(rest);
    }
    name
}

/// The six gates along the road.
pub fn chapter_name(language: GameLanguage, stage: usize) -> &'static str {
    let (english, chinese) = [
        ("The Dawn Pass", "曙光山口"),
        ("The Tidal Causeway", "潮汐堤道"),
        ("The Ember Foundry", "余烬铸场"),
        ("The Frozen Bridge", "冰封长桥"),
        ("The Green Cloister", "苍翠回廊"),
        ("The Rift Citadel", "裂隙王城"),
    ][stage.min(super::CHAPTER_COUNT - 1)];
    language.pick(english, chinese)
}

pub fn hero_name(language: GameLanguage, hero: HeroKind) -> String {
    if language.is_chinese() {
        HEROES[hero.index()].name.to_string()
    } else {
        title_case(HEROES[hero.index()].id)
    }
}

pub fn skill_name(language: GameLanguage, skill: SkillId) -> String {
    if language.is_chinese() {
        skill.definition().name.to_string()
    } else {
        match skill.0 {
            0 => "Violet Chain",
            1 => "Fire Arrow",
            2 => "Frost Arrow",
            3 => "Boundless Sea",
            4 => "Raise Dead",
            6 => "Returning Wind Blade",
            7 => "Archery",
            12 => "Thunder Storm",
            14 => "Falling Ice",
            15 => "Tornado",
            16 => "Water Elemental",
            26 => "Frost Bone Dragon",
            30 => "Flame Ray",
            31 => "Goblin Mine",
            _ => return skill.title(),
        }
        .to_string()
    }
}

pub fn bond_name(language: GameLanguage, bond: BondId) -> String {
    if language.is_chinese() {
        bond.definition().name.to_string()
    } else {
        bond.definition().name_en.to_string()
    }
}

pub fn bond_card_name(language: GameLanguage, card: BondCardId) -> String {
    let def = card.definition();
    language.pick(def.name_en, def.name).to_string()
}

/// The name of a place or a person as it stands in the middle of a sentence.
pub fn within(name: &str) -> String {
    match name.strip_prefix("The ") {
        Some(rest) => format!("the {rest}"),
        None => name.to_owned(),
    }
}

/// Whoever struck the commander, in the middle of a sentence.
pub fn foe_name(language: GameLanguage, foe: Foe) -> String {
    match foe {
        Foe::Horde(kind) => {
            let def = &ENEMIES[usize::from(kind).min(ENEMIES.len() - 1)];
            if language.is_chinese() {
                def.name.to_owned()
            } else {
                let name = title_case(def.id);
                let vowel = name.starts_with(['A', 'E', 'I', 'O', 'U']);
                format!("{} {name}", if vowel { "an" } else { "a" })
            }
        }
        Foe::Boss(index) => {
            let name = boss_name(language, usize::from(index));
            if language.is_chinese() || name.starts_with("The ") {
                within(&name)
            } else {
                format!("the {name}")
            }
        }
        Foe::Lord(index) => {
            let lord = &ADVENTURE_BOSSES[usize::from(index).min(ADVENTURE_BOSSES.len() - 1)];
            language.pick(lord.name_en, lord.name_zh).to_owned()
        }
    }
}

pub fn boss_name(language: GameLanguage, index: usize) -> String {
    let boss = &BOSSES[index.min(BOSSES.len() - 1)];
    language.pick(boss.name_en, boss.name).to_string()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const FACES: [(&str, &[u8]); 2] = [
        (TEXT_FONT, include_bytes!("../../assets/fonts/text.ttf")),
        (TITLE_FONT, include_bytes!("../../assets/fonts/title.ttf")),
    ];
    const PLAYER_FACING_SOURCES: &[&str] = &[
        include_str!("asset_readiness.rs"),
        include_str!("onboarding.rs"),
        include_str!("controller_input.rs"),
        include_str!("content.rs"),
        include_str!("bond_catalog.rs"),
        include_str!("bond_catalog/expanded.rs"),
        include_str!("skill_evolution.rs"),
        include_str!("ur_evolution.rs"),
        include_str!("campaign_ui.rs"),
        include_str!("campaign_ui/road.rs"),
        include_str!("campaign_ui/training.rs"),
        include_str!("campaign_ui/report.rs"),
        include_str!("hero.rs"),
        include_str!("hero_draft.rs"),
        include_str!("localization.rs"),
        include_str!("market.rs"),
        include_str!("market/stall.rs"),
        include_str!("progression.rs"),
        include_str!("progression/draft.rs"),
        include_str!("progression/draft/family.rs"),
        include_str!("kit.rs"),
        include_str!("hud.rs"),
        include_str!("hud/tell.rs"),
        include_str!("hud/herald.rs"),
        include_str!("hero_abilities/words.rs"),
        include_str!("commander.rs"),
        include_str!("commander/attributes.rs"),
        include_str!("commander/bonds.rs"),
        include_str!("commander/armoury.rs"),
        include_str!("basic_attack_details.rs"),
        include_str!("basic_relics.rs"),
        include_str!("encounter_bosses.rs"),
        include_str!("camps.rs"),
        include_str!("crafting.rs"),
        include_str!("settings.rs"),
        include_str!("skill_details.rs"),
        include_str!("debug_menu.rs"),
        include_str!("encounters.rs"),
        include_str!("campaign/config.rs"),
        include_str!("finale.rs"),
        include_str!("resources.rs"),
        include_str!("run_record.rs"),
        include_str!("../../web/index.html"),
        include_str!("../../web/downloads.js"),
        include_str!("../../web/game-cache.js"),
        include_str!("../../web/pwa.js"),
    ];

    #[test]
    fn language_parser_accepts_canonical_and_browser_style_codes() {
        assert_eq!(GameLanguage::parse("en"), Some(GameLanguage::English));
        assert_eq!(
            GameLanguage::parse("zh_Hans"),
            Some(GameLanguage::SimplifiedChinese)
        );
        assert_eq!(
            GameLanguage::parse("ZH-cn"),
            Some(GameLanguage::SimplifiedChinese)
        );
        assert_eq!(GameLanguage::parse("fr"), None);
    }

    #[test]
    fn catalog_names_are_localized_without_changing_ids() {
        assert_eq!(
            hero_name(GameLanguage::SimplifiedChinese, HeroKind::StormSavant),
            "玄霆术师"
        );
        assert_eq!(
            skill_name(GameLanguage::English, SkillId(0)),
            "Violet Chain"
        );
        assert_eq!(
            bond_name(GameLanguage::SimplifiedChinese, BondId::Journey),
            "启程"
        );
    }

    /// Each of these once stood beside the word that is used for the same thing now.
    #[test]
    fn one_thing_has_one_name_in_all_texts() {
        for [a, b] in [
            ["金币", "试炼"], // 金币挑战
            ["爬塔", "怪物"], // 试炼塔中的敌人
            ["职业", "果实"], // 黄金果实
            ["击杀", "数"],   // 骷髅
            ["杀敌", "数"],
            ["最大", "生命"],    // 生命上限
            ["招募", "英雄"],    // 指挥官
            ["卡", "片"],        // 卡牌
            ["range ", "units"], // m
            ["Max ", "health"],  // life
        ] {
            let retired = format!("{a}{b}");
            for source in PLAYER_FACING_SOURCES {
                assert!(!source.contains(&retired), "{retired}");
            }
        }
    }

    #[test]
    fn numbers_stand_apart_from_chinese_words() {
        let chinese = |c: char| ('\u{4e00}'..='\u{9fff}').contains(&c);
        for source in PLAYER_FACING_SOURCES {
            for line in source.lines() {
                let crowded = line.chars().zip(line.chars().skip(1)).any(|(a, b)| {
                    chinese(a) && b.is_ascii_digit()
                        || (a.is_ascii_digit() || a == '%') && chinese(b)
                });
                assert!(!crowded, "{}", line.trim());
            }
        }
    }

    #[test]
    fn both_faces_cover_every_player_facing_character() {
        let mut required: BTreeSet<char> = (' '..='~').chain([super::super::kit::TIE]).collect();
        required.extend(
            PLAYER_FACING_SOURCES
                .iter()
                .flat_map(|source| source.chars())
                .filter(|character| !character.is_control()),
        );
        for (name, bytes) in FACES {
            assert!(
                bytes.len() < 1_000_000,
                "{name} grew to {} bytes",
                bytes.len()
            );
            let face = ttf_parser::Face::parse(bytes, 0).expect(name);
            let missing: String = required
                .iter()
                .filter(|character| face.glyph_index(**character).is_none())
                .collect();
            assert!(
                missing.is_empty(),
                "{name} lacks {missing}: run tools/ui/font.py"
            );
        }
    }
}
