//! Six greater pieces of equipment. Whoever has all parts of one has the piece: the smith at the gate
//! joins them at once. It keeps what its parts do and adds something of its own.
use super::market::{MarketEffects, MarketItem, MarketState};
use super::{GameLanguage, HeroVitals, hud::Herald};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipeId {
    Bloodreaver,
    AstralPrism,
    StormBastion,
    Suncoil,
    NightCrown,
    WorldEngine,
}
impl RecipeId {
    pub const ALL: [Self; 6] = [
        Self::Bloodreaver,
        Self::AstralPrism,
        Self::StormBastion,
        Self::Suncoil,
        Self::NightCrown,
        Self::WorldEngine,
    ];
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn name(self, language: GameLanguage) -> &'static str {
        let (en, zh) = match self {
            Self::Bloodreaver => ("Bloodreaver", "血饮战刃"),
            Self::AstralPrism => ("Astral Prism", "星界棱镜"),
            Self::StormBastion => ("Storm Bastion", "风暴壁垒"),
            Self::Suncoil => ("Suncoil", "日耀导体"),
            Self::NightCrown => ("Night Crown", "永夜王冠"),
            Self::WorldEngine => ("World Engine", "世界引擎"),
        };
        language.pick(en, zh)
    }
    /// Its picture in `assets/ui/tiles`.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Bloodreaver => "bloodreaver",
            Self::AstralPrism => "astral_prism",
            Self::StormBastion => "storm_bastion",
            Self::Suncoil => "suncoil",
            Self::NightCrown => "night_crown",
            Self::WorldEngine => "world_engine",
        }
    }
    /// The piece that `item` is a part of.
    pub(crate) fn with(item: MarketItem) -> Option<Self> {
        Self::ALL.into_iter().find(|recipe| {
            recipe
                .ingredients()
                .iter()
                .any(|part| matches!(part, Ingredient::Gear(gear) if *gear == item))
        })
    }
    pub(crate) fn rarity(self) -> super::content::Rarity {
        if self.index() >= 4 {
            super::content::Rarity::Ur
        } else {
            super::content::Rarity::Ssr
        }
    }
    pub fn bonus(self, language: GameLanguage) -> &'static str {
        let (en, zh) = match self {
            Self::Bloodreaver => ("+3 armor pierced, +5% lifesteal", "护甲穿透 +3，吸血 +5%"),
            Self::AstralPrism => (
                "+10% resistance pierced, +15% spell power",
                "法术穿透 +10%，法术强度 +15%",
            ),
            Self::StormBastion => ("+4 armor, +5% evasion", "护甲 +4，闪避 +5%"),
            Self::Suncoil => (
                "+5% critical chance, +15% spell power",
                "暴击率 +5%，法术强度 +15%",
            ),
            Self::NightCrown => (
                "+4 armor pierced, +5% lifesteal, +4 armor",
                "护甲穿透 +4，吸血 +5%，护甲 +4",
            ),
            Self::WorldEngine => (
                "+10% resistance pierced, +10% chance that a spell echoes",
                "法术穿透 +10%，技能回响概率 +10%",
            ),
        };
        language.pick(en, zh)
    }
    pub(crate) fn ingredients(self) -> &'static [Ingredient] {
        use Ingredient::{Crafted, Gear};
        match self {
            Self::Bloodreaver => &[
                Gear(MarketItem::SerratedDisc),
                Gear(MarketItem::BloodContract),
            ],
            Self::AstralPrism => &[Gear(MarketItem::ArcLens), Gear(MarketItem::EchoCore)],
            Self::StormBastion => &[Gear(MarketItem::HardenedPlate), Gear(MarketItem::WindBoots)],
            Self::Suncoil => &[Gear(MarketItem::EmberHeart), Gear(MarketItem::StormCoil)],
            Self::NightCrown => &[
                Crafted(Self::Bloodreaver),
                Crafted(Self::StormBastion),
                Gear(MarketItem::AscendantCrown),
            ],
            Self::WorldEngine => &[
                Crafted(Self::AstralPrism),
                Crafted(Self::Suncoil),
                Gear(MarketItem::PrismaticEngine),
            ],
        }
    }
    pub fn materials(self, language: GameLanguage) -> String {
        self.ingredients()
            .iter()
            .map(|item| item.name(language))
            .collect::<Vec<_>>()
            .join(" + ")
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Ingredient {
    Gear(MarketItem),
    Crafted(RecipeId),
}
impl Ingredient {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Gear(item) => item.id(),
            Self::Crafted(recipe) => recipe.id(),
        }
    }
    pub(crate) fn name(self, language: GameLanguage) -> &'static str {
        match self {
            Self::Gear(item) => item.name(language),
            Self::Crafted(recipe) => recipe.name(language),
        }
    }
}
#[derive(Resource, Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CraftingState {
    active: u8,
    acquired: u8,
}
impl CraftingState {
    pub fn owns(&self, recipe: RecipeId) -> bool {
        self.active & (1 << recipe.index()) != 0
    }
    pub fn acquired(&self, recipe: RecipeId) -> bool {
        self.acquired & (1 << recipe.index()) != 0
    }
    /// How many were ever made.
    pub(crate) fn made(&self) -> u32 {
        self.acquired.count_ones()
    }
    pub fn equipment(&self) -> Vec<RecipeId> {
        RecipeId::ALL
            .into_iter()
            .filter(|recipe| self.owns(*recipe))
            .collect()
    }
    pub(crate) fn ready(&self, recipe: RecipeId, market: &MarketEffects) -> bool {
        !self.acquired(recipe)
            && recipe
                .ingredients()
                .iter()
                .all(|item| self.has_ingredient(*item, market))
    }
    /// Whether `item` is the last part of `recipe` that is missing.
    pub(crate) fn lacks_only(
        &self,
        recipe: RecipeId,
        item: MarketItem,
        market: &MarketEffects,
    ) -> bool {
        recipe.ingredients().iter().all(|part| {
            matches!(part, Ingredient::Gear(gear) if *gear == item)
                || self.has_ingredient(*part, market)
        })
    }
    pub(crate) fn has_ingredient(&self, ingredient: Ingredient, market: &MarketEffects) -> bool {
        match ingredient {
            Ingredient::Gear(item) => market.has(item),
            Ingredient::Crafted(recipe) => self.owns(recipe),
        }
    }
    pub(crate) fn craft(
        &mut self,
        recipe: RecipeId,
        market: &mut MarketEffects,
        vitals: &mut HeroVitals,
    ) -> bool {
        if !self.ready(recipe, market) {
            return false;
        }
        for item in recipe.ingredients() {
            match item {
                Ingredient::Gear(item) => market.consume_equipment(*item),
                Ingredient::Crafted(recipe) => self.active &= !(1 << recipe.index()),
            }
        }
        self.active |= 1 << recipe.index();
        self.acquired |= 1 << recipe.index();
        market.apply_crafting_bonus(recipe, vitals);
        true
    }
}

/// Joins the parts of every piece that is complete.
pub(super) fn forge(
    language: Res<GameLanguage>,
    mut forge: ResMut<CraftingState>,
    mut market: ResMut<MarketEffects>,
    mut vitals: ResMut<HeroVitals>,
    mut stall: ResMut<MarketState>,
    mut herald: Option<ResMut<Herald>>,
) {
    for recipe in RecipeId::ALL {
        if forge.ready(recipe, &market) && forge.craft(recipe, &mut market, &mut vitals) {
            let name = recipe.name(*language);
            stall.tell(
                herald.as_deref_mut(),
                if language.is_chinese() {
                    format!("铸成「{name}」")
                } else {
                    format!("{name} is forged")
                },
                recipe.bonus(*language),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_advanced_chains_require_and_consume_their_real_predecessors_once() {
        let (_, mut vitals, mut market) =
            super::super::market::purchased_crafting_materials_for_test();
        let mut state = CraftingState::default();
        for recipe in [RecipeId::NightCrown, RecipeId::WorldEngine] {
            assert!(!state.craft(recipe, &mut market, &mut vitals));
        }
        for recipe in [
            RecipeId::Bloodreaver,
            RecipeId::StormBastion,
            RecipeId::NightCrown,
            RecipeId::AstralPrism,
            RecipeId::Suncoil,
            RecipeId::WorldEngine,
        ] {
            assert!(state.craft(recipe, &mut market, &mut vitals));
            assert!(!state.craft(recipe, &mut market, &mut vitals));
        }
        assert_eq!(
            state.equipment(),
            vec![RecipeId::NightCrown, RecipeId::WorldEngine]
        );
        assert!(market.equipment().is_empty());
        assert_eq!(market.physical_penetration(), 10.0);
        assert!((market.spell_penetration() - 0.30).abs() < 0.0001);
        assert!((market.life_leech() - 0.15).abs() < 0.0001);
        assert_eq!(vitals.armor, 14.0);
        assert!((market.spell_echo_chance() - 0.30).abs() < 0.0001);
    }

    #[test]
    fn crafting_consumes_inventory_once_retains_all_bonuses_and_checks_advanced_materials() {
        let (_, mut vitals, mut market) =
            super::super::market::purchased_attribute_equipment_for_test();
        let mut state = CraftingState::default();
        assert!(!state.craft(RecipeId::NightCrown, &mut market, &mut vitals));
        assert!(state.craft(RecipeId::Bloodreaver, &mut market, &mut vitals));
        assert_eq!(market.physical_penetration(), 6.0);
        assert!((market.life_leech() - 0.10).abs() < 0.0001);
        assert!(!market.equipment().contains(&MarketItem::SerratedDisc));
        assert!(!market.equipment().contains(&MarketItem::BloodContract));
        assert!(!state.craft(RecipeId::Bloodreaver, &mut market, &mut vitals));
        assert_eq!(market.physical_penetration(), 6.0);
        assert!(state.craft(RecipeId::StormBastion, &mut market, &mut vitals));
        assert_eq!(vitals.armor, 10.0);
        assert!((market.evasion() - 0.13).abs() < 0.0001);
        assert!(!state.craft(RecipeId::NightCrown, &mut market, &mut vitals));
        assert!(state.owns(RecipeId::Bloodreaver));
        assert!(state.owns(RecipeId::StormBastion));
    }
}
