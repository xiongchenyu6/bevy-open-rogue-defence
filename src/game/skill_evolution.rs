//! Three finite post-mastery stages; this is an original progression extension.
pub use super::ur_evolution::UrEvolutionPath;
use super::{BondId, GameLanguage, GameSession, PlayerBuild, SkillId, TrialState};
use bevy::prelude::*;
#[derive(Resource, Default)]
pub struct SkillEvolution {
    pub tiers: [u8; SkillId::COUNT],
    pub paths: [Option<UrEvolutionPath>; SkillId::COUNT],
    /// Historical rank rewards cannot be farmed by replacing and relearning.
    pub(crate) rewarded_ranks: [u8; SkillId::COUNT],
    pub unlocked_stage: u8,
    pub(crate) training_capacity: usize,
}
pub(crate) fn refresh_access(
    session: Res<GameSession>,
    build: Res<PlayerBuild>,
    trial: Option<Res<TrialState>>,
    mut evolution: ResMut<SkillEvolution>,
    fusion: Option<Res<super::HeroFusion>>,
) {
    evolution.training_capacity = fusion.map_or(6, |fusion| fusion.skill_capacity());
    let completed = BondId::ALL
        .into_iter()
        .filter(|id| build.bond_complete(*id))
        .count();
    let depth = trial.map_or(0, |trial| trial.level);
    evolution.unlocked_stage = (1..=3)
        .filter(|tier| {
            session.level >= 20 + 10 * u32::from(*tier)
                && (completed > usize::from(*tier) || depth >= 4 * *tier)
        })
        .max()
        .unwrap_or(0);
    for (index, rank) in build.skills.iter().enumerate() {
        evolution.rewarded_ranks[index] = evolution.rewarded_ranks[index].max(*rank);
    }
}
impl SkillEvolution {
    pub fn skill_capacity(&self) -> usize {
        self.training_capacity.max(6)
    }
    pub fn branch_ready(&self, skill: SkillId, build: &PlayerBuild) -> bool {
        skill.definition().rarity == super::content::Rarity::Ur
            && build.skill_rank(skill) >= skill.definition().max_rank
            && self.paths[usize::from(skill.0)].is_none()
    }
    pub fn eligible(&self, skill: SkillId, build: &PlayerBuild) -> bool {
        let index = usize::from(skill.0);
        skill.definition().rarity != super::content::Rarity::Ur
            && build.skills[index] >= skill.definition().max_rank
            && self.tiers[index] < self.unlocked_stage
    }
}
/// What a mastered skill does besides once it has ascended; every stage does more of it.
pub fn sentence(language: GameLanguage, skill: SkillId) -> &'static str {
    use super::bonds::{DamageElement, DamageProfile};
    match skill.0 {
        6 => language.pick(
            "More blades, on an inner and an outer circle by turns.",
            "环刃增多，交替沿内外两圈飞旋。",
        ),
        4 => language.pick(
            "The skeletons grow together into one giant whose blows sweep through the crowd.",
            "骷髅合为一具巨骨，挥击横扫敌群。",
        ),
        16 => language.pick(
            "The elemental grows, and its waves pass through the whole crowd.",
            "水元素体型暴涨，浪涛贯穿整片敌群。",
        ),
        _ => match DamageProfile::for_skill(usize::from(skill.0)).element {
            DamageElement::Flame => language.pick(
                "From time to time a beam of fire cuts through the ranks as well.",
                "不时追加一道贯穿敌阵的烈焰射线。",
            ),
            DamageElement::Frost => language.pick(
                "From time to time ice breaks out of the ground and freezes a whole group.",
                "不时有寒冰破土而出，冻结成片敌人。",
            ),
            DamageElement::Storm => language.pick(
                "From time to time lightning runs from enemy to enemy as well.",
                "不时释放电弧，在敌人之间连环跳跃。",
            ),
            DamageElement::Tide => language.pick(
                "From time to time a wave rolls through the enemies and throws them back.",
                "不时掀起巨浪，穿过敌群并将其击退。",
            ),
            DamageElement::Physical => language.pick(
                "From time to time a great blow sweeps through the ranks.",
                "不时挥出一记横扫，劈开成片敌群。",
            ),
            _ => language.pick(
                "From time to time bolts seek out several enemies by themselves.",
                "不时射出追踪飞弹，各寻其敌。",
            ),
        },
    }
}

/// What the three stages ask for.
pub fn stages(language: GameLanguage) -> &'static str {
    language.pick(
        "Three stages, at levels 30, 40 and 50, each with 2, 3 and 4 full bonds or 4, 8 and 12 floors of the tower.",
        "共三阶：需 30 / 40 / 50 级，并集齐 2 / 3 / 4 组羁绊，或通过试炼塔 4 / 8 / 12 层。",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stages_require_level_and_actual_bond_or_tower_progress() {
        let mut app = App::new();
        app.init_resource::<GameSession>()
            .init_resource::<PlayerBuild>()
            .init_resource::<TrialState>()
            .init_resource::<SkillEvolution>()
            .add_systems(Update, refresh_access);
        app.world_mut().resource_mut::<GameSession>().level = 50;
        app.update();
        assert_eq!(app.world().resource::<SkillEvolution>().unlocked_stage, 0);
        for (level, depth, stage) in [(29, 12, 0), (30, 4, 1), (40, 8, 2), (50, 12, 3)] {
            app.world_mut().resource_mut::<GameSession>().level = level;
            app.world_mut().resource_mut::<TrialState>().level = depth;
            app.update();
            assert_eq!(
                app.world().resource::<SkillEvolution>().unlocked_stage,
                stage
            );
        }
    }
}
