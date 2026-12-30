use super::{HeroFusion, SkillId};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::attributes::LIFE;
use super::combat::SurvivalSet;
use super::content::{ContentId, HEROES, Rarity, SKILLS};
use super::figures::{Figure, cast};
use super::kit;
use super::{
    GameSession, Hero, HeroIdentity, HeroKind, HeroVitals, PlayerBuild, RecruitmentProgress,
    RecruitmentSource, RunRng, RunSeed, SelectedHero,
};

#[path = "hero_draft.rs"]
pub(super) mod draft;

/// Share of the attributes, of the weapon's blow and of the ultimate of a commander that his
/// successor takes over.
pub(crate) const INHERITED: f32 = 0.45;

/// The figure of a commander.
pub(crate) fn look(kind: HeroKind) -> &'static cast::Look {
    cast::look(match kind {
        HeroKind::StormSavant => "storm_savant",
        HeroKind::EmberRanger => "ember_ranger",
        HeroKind::StoneWarden => "stone_warden",
        HeroKind::SpiritKeeper => "spirit_keeper",
        HeroKind::TideWalker => "tide_walker",
        HeroKind::StarWagerer => "star_wagerer",
        HeroKind::FrostOracle => "frost_oracle",
        HeroKind::IronBerserker => "iron_berserker",
        HeroKind::RiftDancer => "rift_dancer",
        HeroKind::GroveArtificer => "grove_artificer",
        HeroKind::SolarVanguard => "solar_vanguard",
        HeroKind::VoidReaper => "void_reaper",
    })
}

/// The one colour of light that belongs to a commander, linear.
pub(crate) const fn colour(kind: HeroKind) -> Vec3 {
    match kind {
        HeroKind::StormSavant => Vec3::new(0.52, 0.42, 1.0),
        HeroKind::EmberRanger => Vec3::new(1.0, 0.36, 0.06),
        HeroKind::StoneWarden => Vec3::new(1.0, 0.62, 0.20),
        HeroKind::SpiritKeeper => Vec3::new(0.20, 0.90, 0.68),
        HeroKind::TideWalker => Vec3::new(0.06, 0.62, 0.90),
        HeroKind::StarWagerer => Vec3::new(1.0, 0.76, 0.24),
        HeroKind::FrostOracle => Vec3::new(0.36, 0.80, 1.0),
        HeroKind::IronBerserker => Vec3::new(1.0, 0.20, 0.10),
        HeroKind::RiftDancer => Vec3::new(0.92, 0.22, 0.78),
        HeroKind::GroveArtificer => Vec3::new(0.44, 0.90, 0.22),
        HeroKind::SolarVanguard => Vec3::new(1.0, 0.80, 0.36),
        HeroKind::VoidReaper => Vec3::new(0.62, 0.20, 0.96),
    }
}

pub struct HeroPlugin;

const HERO_OFFER_COUNT: usize = 3;
const HERO_OFFER_SEED_SALT: u64 = 0x4845_524F_5F4F_4646;

impl Plugin for HeroPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeroState>()
            .init_resource::<RecruitmentProgress>()
            .init_resource::<HeroFusion>()
            .init_resource::<super::asset_readiness::Needed>()
            .add_systems(Startup, draft::invite)
            .add_systems(
                Update,
                (
                    open_hero_selector,
                    handle_hero_choice,
                    synchronize_hero_growth,
                    trigger_recruitment,
                )
                    .chain()
                    .before(super::progression::ProgressionSet)
                    .before(SurvivalSet),
            )
            .add_systems(PostUpdate, (draft::lay.before(kit::Look), appear));
    }
}

/// Nobody stands before the gate until somebody has been given the command, or he would look out
/// from between the cards of those who offer themselves.
fn appear(
    chosen: Res<SelectedHero>,
    choice: Res<HeroState>,
    mut heroes: Query<&mut Visibility, With<Hero>>,
) {
    let leads = chosen.locked && choice.offered().is_none();
    for mut seen in &mut heroes {
        seen.set_if_neq(if leads {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[derive(Resource, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct HeroState {
    /// who offers themselves
    #[serde(skip)]
    offers: Vec<HeroOffer>,
    /// the one who is looked at
    #[serde(skip)]
    preview: Option<HeroOffer>,
    #[serde(skip)]
    root: Option<Entity>,
    offer_generation: u32,
}

impl HeroState {
    /// Those who stand there to be chosen from.
    pub(super) fn offered(&self) -> Option<&[HeroOffer]> {
        self.root.map(|_| &self.offers[..])
    }

    fn open(&mut self, commands: &mut Commands, offers: Vec<HeroOffer>) {
        self.preview = offers.first().copied();
        self.offers = offers;
        self.root = Some(
            commands
                .spawn((Name::new("Commander recruitment"), kit::veil(100)))
                .id(),
        );
    }
}

/// Gives the command to somebody.
#[derive(Component)]
pub(super) struct HeroChoiceButton(pub(super) HeroOffer);

/// Whoever has the command keeps it.
#[derive(Component)]
pub(super) struct StayButton;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct HeroOffer {
    pub(super) kind: HeroKind,
    starting_skill: ContentId,
}

fn open_hero_selector(
    mut commands: Commands,
    campaign_menu: Option<Res<super::campaign_ui::CampaignMenu>>,
    run_seed: Res<RunSeed>,
    selected_hero: Res<SelectedHero>,
    mut session: ResMut<GameSession>,
    mut state: ResMut<HeroState>,
) {
    if campaign_menu.is_some_and(|menu| menu.0)
        || selected_hero.locked
        || state.root.is_some()
        || session.paused
        || session.finished
    {
        return;
    }
    session.paused = true;
    let offers = roll_hero_offers(run_seed.0, state.offer_generation);
    state.open(&mut commands, offers);
}

#[derive(SystemParam)]
struct HeroChoiceInput<'w, 's> {
    keyboard: Option<ResMut<'w, ButtonInput<KeyCode>>>,
    choices: Query<'w, 's, (&'static kit::Tap, &'static HeroChoiceButton)>,
    folded: Query<'w, 's, (&'static kit::Tap, &'static draft::Unfold)>,
    stays: Query<'w, 's, &'static kit::Tap, With<StayButton>>,
    readiness: Option<Res<'w, super::AssetReadiness>>,
}
fn handle_hero_choice(
    mut commands: Commands,
    mut input: HeroChoiceInput,
    mut session: ResMut<GameSession>,
    mut build: ResMut<PlayerBuild>,
    mut vitals: ResMut<HeroVitals>,
    mut state: ResMut<HeroState>,
    mut selected_hero: ResMut<SelectedHero>,
    mut identities: Query<&mut HeroIdentity, With<Hero>>,
    mut figures: Query<&mut Figure, With<Hero>>,
    mut progress: ResMut<RecruitmentProgress>,
    mut runtime: Option<ResMut<super::bonds::BondRuntime>>,
    mut fusion: ResMut<HeroFusion>,
) {
    if state.root.is_none() || input.readiness.as_ref().is_some_and(|gate| !gate.ready) {
        return;
    }
    if let Some((_, card)) = input.folded.iter().find(|(tap, _)| tap.0) {
        state.preview = Some(card.0);
    }
    let mut chosen = input
        .choices
        .iter()
        .find_map(|(tap, card)| tap.0.then_some(card.0));
    if let Some(keys) = input.keyboard.as_deref_mut()
        && let Some(index) = kit::number_pressed(keys)
    {
        chosen = state.offers.get(index).copied();
        keys.clear();
    }
    let mut stays = input.stays.iter().any(|tap| tap.0);
    // the key that calls them sends them away
    if let Some(keys) = input.keyboard.as_deref_mut()
        && keys.just_pressed(KeyCode::KeyV)
    {
        stays = true;
        keys.clear();
    }
    if stays && progress.pending.is_some() {
        progress.put_off();
        close_overlay(&mut commands, &mut session, &mut state);
        return;
    }
    if chosen.is_some() {
        state.preview = chosen;
    } else {
        return;
    }
    let Some(offer) = state.preview else {
        return;
    };
    if let Some(source) = progress.pending {
        if offer.kind == selected_hero.kind || !progress.claim(source) {
            return;
        }
        // who was not chosen is not asked again
        state.offer_generation += 1;
        fusion.record_absorbed(vitals.kind);
        let missing_health = vitals.max_health - vitals.health;
        if let Some(runtime) = runtime.as_deref_mut() {
            runtime.remove_applied(&mut build, &mut vitals);
        }
        absorb_and_recruit(
            offer.kind,
            session.level,
            &mut progress,
            &mut build,
            &mut vitals,
        );
        if let Some(runtime) = runtime.as_deref_mut() {
            runtime.apply_stats(&mut build, &mut vitals);
        }
        vitals.health = (vitals.max_health - missing_health).clamp(0., vitals.max_health);
    } else {
        if selected_hero.locked || HEROES[offer.kind.index()].rarity != Rarity::R {
            return;
        }
        apply_hero_stats(
            offer.kind,
            offer.starting_skill,
            session.level,
            &mut build,
            &mut vitals,
        );
    }
    let index = SKILLS
        .iter()
        .position(|skill| skill.id == offer.starting_skill)
        .expect("valid starting skill");
    fusion.register_starting_skill(offer.kind, SkillId(index as u8));
    build.skills[index] = build.skills[index].max(
        HEROES[offer.kind.index()]
            .rarity
            .starting_skill_rank()
            .min(SKILLS[index].max_rank),
    );
    selected_hero.kind = offer.kind;
    selected_hero.locked = true;
    for mut identity in &mut identities {
        identity.0 = offer.kind;
    }
    for mut figure in &mut figures {
        figure.change(look(offer.kind));
        figure.play("rise");
    }
    close_overlay(&mut commands, &mut session, &mut state);
}

fn trigger_recruitment(
    mut commands: Commands,
    run_seed: Res<RunSeed>,
    selected: Res<SelectedHero>,
    fusion: Res<HeroFusion>,
    mut session: ResMut<GameSession>,
    mut state: ResMut<HeroState>,
    mut progress: ResMut<RecruitmentProgress>,
    vitals: Res<HeroVitals>,
) {
    if !selected.locked
        || state.root.is_some()
        || session.paused
        || session.finished
        || !vitals.can_act()
        || vitals.health <= 0.
        || !fusion.somebody_left(selected.kind)
    {
        return;
    }
    let source = progress
        .next_milestone(session.level)
        .map(RecruitmentSource::Milestone)
        .or_else(|| {
            (progress.requested && progress.fruit_count > 0).then_some(RecruitmentSource::Fruit)
        });
    progress.requested = false;
    let Some(source) = source else {
        return;
    };
    progress.pending = Some(source);
    // a level brings new faces; a fruit calls those who were sent away the last time
    if source != RecruitmentSource::Fruit {
        state.offer_generation += 1;
    }
    let offers =
        roll_recruitment_offers(run_seed.0, state.offer_generation, selected.kind, &fusion);
    session.paused = true;
    state.open(&mut commands, offers);
}

fn absorb_and_recruit(
    kind: HeroKind,
    level: u32,
    progress: &mut RecruitmentProgress,
    build: &mut PlayerBuild,
    vitals: &mut HeroVitals,
) {
    let old = HeroVitals::for_hero(vitals.kind, level);
    let next = HeroVitals::for_hero(kind, level);
    let left = |points: f32| points * INHERITED;
    progress.absorbed_strength += left(old.strength);
    progress.absorbed_agility += left(old.agility);
    progress.absorbed_intelligence += left(old.intelligence);
    let before = vitals.worth();
    // Replace intrinsic stats and retain all independently accumulated bonuses.
    vitals.strength += next.strength - old.strength + left(old.strength);
    vitals.agility += next.agility - old.agility + left(old.agility);
    vitals.intelligence += next.intelligence - old.intelligence + left(old.intelligence);
    let life = (next.max_health - old.max_health + left(old.strength) * LIFE)
        * vitals.command_health_multiplier;
    vitals.max_health += life;
    vitals.health = (vitals.health + life).clamp(0., vitals.max_health);
    vitals.kind = kind;
    vitals.level = level;
    build.follow(before, vitals.worth());
}

pub(crate) fn synchronize_hero_growth(
    selected: Res<SelectedHero>,
    session: Res<GameSession>,
    mut build: ResMut<PlayerBuild>,
    mut vitals: ResMut<HeroVitals>,
    mut runtime: Option<ResMut<super::bonds::BondRuntime>>,
) {
    let before_health = vitals.health;
    let before_max = vitals.max_health;
    let survival = (
        vitals.alive,
        vitals.deaths,
        vitals.revive_remaining,
        vitals.invulnerable_remaining,
        vitals.stunned_remaining,
    );
    if let Some(runtime) = runtime.as_deref_mut() {
        runtime.remove_applied(&mut build, &mut vitals);
    }
    if vitals.kind != selected.kind {
        let starting_skill = HEROES[selected.kind.index()].starting_skill;
        apply_hero_stats(
            selected.kind,
            starting_skill,
            session.level,
            &mut build,
            &mut vitals,
        );
    } else {
        let before = vitals.worth();
        vitals.synchronize_level(selected.kind, session.level);
        build.follow(before, vitals.worth());
    }
    (
        vitals.alive,
        vitals.deaths,
        vitals.revive_remaining,
        vitals.invulnerable_remaining,
        vitals.stunned_remaining,
    ) = survival;
    if let Some(runtime) = runtime.as_deref_mut() {
        runtime.apply_stats(&mut build, &mut vitals);
    }
    if vitals.alive {
        vitals.health = if before_health <= 0.0 {
            0.0
        } else {
            (before_health + vitals.max_health - before_max).clamp(0.0, vitals.max_health)
        };
        if let Some(runtime) = runtime.as_deref_mut() {
            vitals.heal(runtime.take_kill_healing());
        }
    }
}

fn apply_hero_stats(
    kind: HeroKind,
    starting_skill: ContentId,
    level: u32,
    build: &mut PlayerBuild,
    vitals: &mut HeroVitals,
) {
    vitals.reset_for_hero(kind, level);
    let worth = vitals.worth();
    build.attack_damage = worth.attack;
    build.attacks_per_second = worth.strikes;
    build.move_speed = worth.pace;
    build.projectile_speed = worth.flight;
    build.attack_range = worth.reach;
    build.skills.fill(0);
    if let Some(skill_index) = SKILLS.iter().position(|skill| skill.id == starting_skill) {
        build.skills[skill_index] = HEROES[kind.index()]
            .rarity
            .starting_skill_rank()
            .min(SKILLS[skill_index].max_rank);
    }
}

/// The expedition begins with this commander, whoever was offered: for pictures and trials.
pub fn lead_with(world: &mut World, kind: HeroKind) {
    let skill = SKILLS
        .iter()
        .position(|skill| skill.id == HEROES[kind.index()].starting_skill)
        .expect("valid starting skill");
    let mut state = world.resource_mut::<HeroState>();
    state.preview = None;
    if let Some(root) = state.root.take() {
        world.entity_mut(root).despawn();
    }
    *world.resource_mut::<SelectedHero>() = SelectedHero { kind, locked: true };
    world
        .resource_mut::<HeroFusion>()
        .register_starting_skill(kind, SkillId(skill as u8));
    let mut session = world.resource_mut::<GameSession>();
    session.paused = false;
    let level = session.level;
    world.resource_scope(|world, mut build: Mut<PlayerBuild>| {
        let mut vitals = world.resource_mut::<HeroVitals>();
        apply_hero_stats(kind, SKILLS[skill].id, level, &mut build, &mut vitals);
        build.skills[skill] = build.skills[skill].max(1);
    });
    take_shape(world);
}

/// Whoever has the command is seen on the field.
pub(super) fn take_shape(world: &mut World) {
    let kind = world.resource::<SelectedHero>().kind;
    let mut heroes = world.query_filtered::<(&mut HeroIdentity, &mut Figure), With<Hero>>();
    for (mut identity, mut figure) in heroes.iter_mut(world) {
        identity.0 = kind;
        figure.change(look(kind));
    }
}

fn close_overlay(commands: &mut Commands, session: &mut GameSession, state: &mut HeroState) {
    if let Some(root) = state.root.take() {
        commands.entity(root).despawn();
    }
    session.paused = false;
}

fn roll_hero_offers(seed: u64, generation: u32) -> Vec<HeroOffer> {
    roll_offers(seed, generation, |kind| {
        HEROES[kind.index()].rarity == Rarity::R
    })
}
/// Nobody comes twice.
fn roll_recruitment_offers(
    seed: u64,
    generation: u32,
    current: HeroKind,
    fusion: &HeroFusion,
) -> Vec<HeroOffer> {
    roll_offers(seed, generation, |kind| {
        kind != current && !fusion.has(kind)
    })
}
/// Up to three of those who may come.
fn roll_offers(seed: u64, generation: u32, may: impl Fn(HeroKind) -> bool) -> Vec<HeroOffer> {
    let mut rng = RunRng::from_seed(
        seed ^ HERO_OFFER_SEED_SALT
            ^ (u64::from(generation) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
    );
    let mut pool: Vec<_> = HeroKind::ALL
        .into_iter()
        .filter(|kind| may(*kind))
        .collect();
    let mut offers = Vec::new();
    while !pool.is_empty() && offers.len() < HERO_OFFER_COUNT {
        let kind = take_weighted_hero(&mut pool, &mut rng);
        let skills = HEROES[kind.index()].starting_skill_pool;
        offers.push(HeroOffer {
            kind,
            starting_skill: skills[rng.next_u32() as usize % skills.len()],
        });
    }
    offers
}

fn take_weighted_hero(pool: &mut Vec<HeroKind>, rng: &mut RunRng) -> HeroKind {
    let total_weight: u32 = pool
        .iter()
        .map(|kind| HEROES[kind.index()].rarity.draw_weight())
        .sum();
    let index = weighted_hero_index(pool, rng.next_u32() % total_weight.max(1));
    pool.swap_remove(index)
}

fn weighted_hero_index(pool: &[HeroKind], mut roll: u32) -> usize {
    pool.iter()
        .position(|kind| {
            let weight = HEROES[kind.index()].rarity.draw_weight();
            if roll < weight {
                true
            } else {
                roll -= weight;
                false
            }
        })
        .unwrap_or(pool.len().saturating_sub(1))
}

pub(crate) fn reset_run(world: &mut World) {
    world.insert_resource(HeroState::default());
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::game::{GameLanguage, content::Attribute, skill_evolution::SkillEvolution};

    fn recruitment_app(level: u32) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<HeroState>()
            .init_resource::<RecruitmentProgress>()
            .init_resource::<HeroFusion>()
            .init_resource::<GameLanguage>()
            .init_resource::<RunSeed>()
            .init_resource::<SelectedHero>()
            .init_resource::<GameSession>()
            .init_resource::<PlayerBuild>()
            .insert_resource(HeroVitals::for_hero(HeroKind::StormSavant, level))
            .add_systems(Update, (handle_hero_choice, trigger_recruitment).chain());
        app.world_mut().resource_mut::<SelectedHero>().locked = true;
        app.world_mut().resource_mut::<GameSession>().level = level;
        app
    }

    /// Takes the card that is looked at.
    fn take(app: &mut App) {
        let offer = app.world().resource::<HeroState>().preview.unwrap();
        let card = app
            .world_mut()
            .spawn((HeroChoiceButton(offer), kit::Tap(true)))
            .id();
        app.update();
        app.world_mut().despawn(card);
    }

    #[test]
    fn nobody_is_chosen_before_everything_is_loaded() {
        let mut app = recruitment_app(10);
        app.update();
        let old = app.world().resource::<SelectedHero>().kind;
        app.insert_resource(super::super::AssetReadiness::default());
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Digit1);
        app.insert_resource(keys);
        take(&mut app);
        assert_eq!(app.world().resource::<SelectedHero>().kind, old);
        assert!(app.world().resource::<HeroState>().root.is_some());
        assert!(app.world().resource::<GameSession>().paused);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.world_mut()
            .resource_mut::<super::super::AssetReadiness>()
            .ready = true;
        take(&mut app);
        assert_ne!(app.world().resource::<SelectedHero>().kind, old);
    }

    #[test]
    fn nobody_stands_at_the_gate_while_somebody_is_chosen() {
        let mut app = App::new();
        app.init_resource::<SelectedHero>()
            .init_resource::<HeroState>()
            .add_systems(Update, appear);
        let hero = app.world_mut().spawn((Hero, Visibility::Inherited)).id();
        app.update();
        let seen = |app: &App| *app.world().get::<Visibility>(hero).unwrap();
        assert_eq!(seen(&app), Visibility::Hidden);
        app.world_mut().resource_mut::<SelectedHero>().locked = true;
        app.update();
        assert_eq!(seen(&app), Visibility::Inherited);
        // and again when another one can take over
        app.world_mut().resource_mut::<HeroState>().root = Some(hero);
        app.update();
        assert_eq!(seen(&app), Visibility::Hidden);
    }

    #[test]
    fn a_number_key_takes_the_card_with_that_number() {
        let mut app = recruitment_app(10);
        app.update();
        let third = app.world().resource::<HeroState>().offers[2].kind;
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Digit3);
        app.insert_resource(keys);
        app.update();
        assert_eq!(app.world().resource::<SelectedHero>().kind, third);
    }

    #[test]
    fn unfolding_a_card_only_shows_it() {
        let mut app = recruitment_app(10);
        app.update();
        let second = app.world().resource::<HeroState>().offers[1];
        app.world_mut()
            .spawn((draft::Unfold(second), kit::Tap(true)));
        app.update();
        let state = app.world().resource::<HeroState>();
        assert_eq!(state.preview, Some(second));
        assert!(state.root.is_some());
        assert_eq!(
            app.world().resource::<SelectedHero>().kind,
            HeroKind::StormSavant
        );
    }

    #[test]
    fn milestone_recruitment_queues_ten_twenty_forty_once_each() {
        let mut app = recruitment_app(40);
        app.update();
        for level in [10, 20, 40] {
            assert_eq!(
                app.world().resource::<RecruitmentProgress>().pending,
                Some(RecruitmentSource::Milestone(level))
            );
            let old = app.world().resource::<SelectedHero>().kind;
            assert_ne!(
                app.world().resource::<HeroState>().preview.unwrap().kind,
                old
            );
            take(&mut app);
        }
        let progress = app.world().resource::<RecruitmentProgress>();
        assert_eq!(progress.claimed_milestones, 0b111);
        assert!(progress.pending.is_none());
        app.update();
        assert!(app.world().resource::<HeroState>().root.is_none());
    }

    #[test]
    fn real_recruitment_inherits_skills_and_evolution_when_six_slots_are_full() {
        let mut app = recruitment_app(10);
        app.init_resource::<SkillEvolution>();
        app.world_mut().resource_mut::<PlayerBuild>().skills.fill(0);
        app.world_mut().resource_mut::<PlayerBuild>().skills[..6].fill(5);
        app.world_mut().resource_mut::<SkillEvolution>().tiers[0] = 3;
        app.world_mut()
            .resource_mut::<HeroFusion>()
            .register_starting_skill(HeroKind::StormSavant, SkillId(0));
        app.update();
        let offer = HeroOffer {
            kind: HeroKind::GroveArtificer,
            starting_skill: "bolt_turret",
        };
        let index = SKILLS
            .iter()
            .position(|skill| skill.id == offer.starting_skill)
            .unwrap();
        assert!(index >= 6);
        app.world_mut().resource_mut::<HeroState>().preview = Some(offer);
        take(&mut app);
        let build = app.world().resource::<PlayerBuild>();
        assert!(build.skills[..6].iter().all(|rank| *rank == 5));
        assert!(build.skills[index] > 0);
        assert_eq!(build.skills.iter().filter(|rank| **rank > 0).count(), 7);
        assert_eq!(app.world().resource::<SkillEvolution>().tiers[0], 3);
        assert!(
            app.world()
                .resource::<HeroFusion>()
                .has(HeroKind::StormSavant)
        );
        let fusion = app.world().resource::<HeroFusion>();
        assert_eq!(fusion.count(), 1);
        assert_eq!(fusion.skill_capacity(), 7, "his skill brings its own slot");
    }

    #[test]
    fn nobody_is_offered_who_has_already_served() {
        let mut fusion = HeroFusion::default();
        for (served, kind) in HeroKind::ALL.into_iter().enumerate().skip(1) {
            let left = HeroKind::COUNT - served;
            for seed in 1..20 {
                let offers = roll_recruitment_offers(seed, 1, HeroKind::ALL[0], &fusion);
                assert_eq!(offers.len(), left.min(HERO_OFFER_COUNT));
                assert!(
                    offers
                        .iter()
                        .all(|offer| offer.kind != HeroKind::ALL[0] && !fusion.has(offer.kind))
                );
            }
            fusion.record_absorbed(kind);
        }
        // when everybody has served, neither a level nor a fruit calls anybody
        let mut app = recruitment_app(40);
        app.insert_resource(fusion);
        app.update();
        assert!(app.world().resource::<HeroState>().root.is_none());
        assert!(!app.world().resource::<GameSession>().paused);
    }

    fn offered(app: &App) -> Vec<HeroOffer> {
        app.world().resource::<HeroState>().offers.clone()
    }

    #[test]
    fn whoever_has_the_command_can_keep_it_and_the_call_is_not_lost() {
        let mut app = recruitment_app(10);
        app.init_resource::<ButtonInput<KeyCode>>();
        app.update();
        let first = offered(&app);
        let button = app.world_mut().spawn((StayButton, kit::Tap(true))).id();
        app.update();
        app.world_mut().despawn(button);
        assert_eq!(
            app.world().resource::<SelectedHero>().kind,
            HeroKind::StormSavant
        );
        let progress = app.world().resource::<RecruitmentProgress>();
        assert_eq!((progress.fruit_count, progress.claimed_milestones), (1, 1));
        assert!(progress.pending.is_none());
        assert!(app.world().resource::<HeroState>().root.is_none());
        app.update();
        assert!(!app.world().resource::<GameSession>().paused);

        // V calls the same three, and sends them away again
        let press_v = |app: &mut App| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyV);
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
        };
        for _ in 0..2 {
            app.world_mut()
                .resource_mut::<RecruitmentProgress>()
                .requested = true;
            app.update();
            assert_eq!(offered(&app), first);
            press_v(&mut app);
            assert!(app.world().resource::<HeroState>().root.is_none());
            assert_eq!(app.world().resource::<RecruitmentProgress>().fruit_count, 1);
        }
        // the next level brings others
        app.world_mut().resource_mut::<GameSession>().level = 20;
        app.update();
        assert_ne!(offered(&app), first);
        take(&mut app);
        let progress = app.world().resource::<RecruitmentProgress>();
        assert_eq!(progress.fruit_count, 1, "the fruit is still there");
        assert_eq!(progress.claimed_milestones, 0b11);
    }

    #[test]
    fn the_first_commander_has_to_be_chosen() {
        let mut app = recruitment_app(1);
        app.init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, open_hero_selector.before(handle_hero_choice));
        app.world_mut().resource_mut::<SelectedHero>().locked = false;
        app.update();
        app.world_mut().spawn((StayButton, kit::Tap(true)));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyV);
        app.update();
        assert!(app.world().resource::<HeroState>().root.is_some());
    }

    #[test]
    fn fruit_is_spent_on_card_click_and_retains_build_and_missing_health() {
        let mut app = recruitment_app(1);
        {
            let mut progress = app.world_mut().resource_mut::<RecruitmentProgress>();
            progress.fruit_count = 1;
            progress.requested = true;
        }
        {
            let mut build = app.world_mut().resource_mut::<PlayerBuild>();
            build.skills[7] = 3;
            build.multishot = 4;
            build.pierce = 2;
            build.owned_bond_cards[0] = true;
        }
        let before_skills = app.world().resource::<PlayerBuild>().skills;
        let before_cards = app.world().resource::<PlayerBuild>().owned_bond_cards;
        app.world_mut().resource_mut::<HeroVitals>().health -= 123.;
        app.update();
        assert_eq!(app.world().resource::<RecruitmentProgress>().fruit_count, 1);
        assert!(app.world().resource::<GameSession>().paused);
        take(&mut app);
        let progress = app.world().resource::<RecruitmentProgress>();
        assert_eq!(progress.fruit_count, 0);
        let original = HeroVitals::for_hero(HeroKind::StormSavant, 1);
        assert_eq!(
            (
                progress.absorbed_strength,
                progress.absorbed_agility,
                progress.absorbed_intelligence
            ),
            (
                original.strength * INHERITED,
                original.agility * INHERITED,
                original.intelligence * INHERITED
            )
        );
        let vitals = app.world().resource::<HeroVitals>();
        assert!((vitals.max_health - vitals.health - 123.).abs() < 0.001);
        let build = app.world().resource::<PlayerBuild>();
        assert!(
            build
                .skills
                .iter()
                .zip(before_skills)
                .all(|(after, before)| *after >= before)
        );
        assert_eq!(build.owned_bond_cards, before_cards);
        assert_eq!((build.multishot, build.pierce), (4, 2));
    }

    #[test]
    fn swallowing_changes_identity_and_base_health_without_regranting_skill_slots() {
        let mut progress = RecruitmentProgress::default();
        let mut build = PlayerBuild::default();
        let mut vitals = HeroVitals::for_hero(HeroKind::StormSavant, 20);
        apply_hero_stats(
            HeroKind::StormSavant,
            HEROES[HeroKind::StormSavant.index()].starting_skill,
            20,
            &mut build,
            &mut vitals,
        );
        build.skills.fill(0);
        build.skills[..6].fill(2);
        let skills = build.skills;
        build.attack_damage += 73.5;
        vitals.health -= 321.;
        for kind in [HeroKind::StoneWarden, HeroKind::EmberRanger] {
            absorb_and_recruit(kind, 20, &mut progress, &mut build, &mut vitals);
            let intrinsic = HeroVitals::for_hero(kind, 20);
            assert!(
                (vitals.strength - intrinsic.strength - progress.absorbed_strength).abs() < 0.001
            );
            assert!((vitals.agility - intrinsic.agility - progress.absorbed_agility).abs() < 0.001);
            assert!(
                (vitals.intelligence - intrinsic.intelligence - progress.absorbed_intelligence)
                    .abs()
                    < 0.001
            );
            assert!(
                (vitals.max_health - intrinsic.max_health - progress.absorbed_strength * LIFE)
                    .abs()
                    < 0.01
            );
            assert!((vitals.max_health - vitals.health - 321.).abs() < 0.01);
            assert!((build.attack_damage - vitals.attack_damage() - 73.5).abs() < 0.01);
            assert_eq!(build.skills, skills);
            assert_eq!(vitals.kind, kind);
        }
    }

    #[test]
    fn absorbed_intrinsic_attributes_survive_growth_without_copying_existing_buffs() {
        let mut progress = RecruitmentProgress::default();
        let mut build = PlayerBuild::default();
        let mut vitals = HeroVitals::for_hero(HeroKind::StormSavant, 10);
        vitals.strength += 50.; // Independent equipment bonus, not part of absorbed intrinsic stats.
        let intrinsic = HeroVitals::for_hero(vitals.kind, 10);
        absorb_and_recruit(
            HeroKind::StoneWarden,
            10,
            &mut progress,
            &mut build,
            &mut vitals,
        );
        assert_eq!(progress.absorbed_strength, intrinsic.strength * INHERITED);
        vitals.synchronize_level(HeroKind::StoneWarden, 11);
        let next = HeroVitals::for_hero(HeroKind::StoneWarden, 11);
        let left = intrinsic.strength * INHERITED;
        assert!((vitals.strength - next.strength - left - 50.).abs() < 0.001);
        let before = vitals.strength;
        vitals.synchronize_level(HeroKind::StoneWarden, 11);
        assert_eq!(vitals.strength, before);
        for seed in 1..20 {
            let offers =
                roll_recruitment_offers(seed, 1, HeroKind::StormSavant, &HeroFusion::default());
            assert_eq!(offers.len(), HERO_OFFER_COUNT);
            assert!(
                offers
                    .iter()
                    .all(|offer| offer.kind != HeroKind::StormSavant)
            );
            assert_eq!(
                offers
                    .iter()
                    .map(|offer| offer.kind)
                    .collect::<HashSet<_>>()
                    .len(),
                HERO_OFFER_COUNT
            );
        }
    }

    #[test]
    fn card_growth_survives_level_sync_without_healing_on_idle_frames() {
        use super::super::bond_catalog::BondCardId;
        use super::super::bonds::{BondRuntime, BondsPlugin};
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<SelectedHero>()
            .init_resource::<GameSession>()
            .init_resource::<HeroVitals>()
            .init_resource::<PlayerBuild>()
            .add_plugins(BondsPlugin)
            .add_systems(Update, synchronize_hero_growth);
        app.world_mut()
            .resource_mut::<PlayerBuild>()
            .owned_bond_cards[BondCardId::JourneyStrength.index()] = true;
        app.update();
        let before = app.world().resource::<HeroVitals>().strength;
        app.world_mut().resource_mut::<HeroVitals>().health = 7.;
        for _ in 0..10 {
            app.update();
        }
        assert!((app.world().resource::<HeroVitals>().health - 7.).abs() < 0.001);
        let old_max = app.world().resource::<HeroVitals>().max_health;
        app.world_mut().resource_mut::<GameSession>().level = 2;
        app.update();
        let vitals = app.world().resource::<HeroVitals>();
        let base = HeroVitals::for_hero(vitals.kind, 2);
        assert!((vitals.strength - base.strength - 20.).abs() < 0.001);
        assert!(vitals.strength > before);
        assert!(
            (vitals.health - (7. + vitals.max_health - old_max)).abs() < 0.001,
            "level growth must not restore the old card health bonus"
        );
        assert!(app.world().contains_resource::<BondRuntime>());
        {
            let mut vitals = app.world_mut().resource_mut::<HeroVitals>();
            vitals.alive = false;
            vitals.health = 0.;
            vitals.deaths = 2;
            vitals.revive_remaining = 6.;
        }
        app.world_mut().resource_mut::<SelectedHero>().kind = HeroKind::StoneWarden;
        app.update();
        let dead = app.world().resource::<HeroVitals>();
        assert!(!dead.alive);
        assert_eq!(dead.health, 0.);
        assert_eq!(dead.deaths, 2);
        assert_eq!(dead.revive_remaining, 6.);
    }

    #[test]
    fn hero_offers_are_seeded_and_replayable() {
        let first = roll_hero_offers(0xA11CE, 0);
        let replay = roll_hero_offers(0xA11CE, 0);
        let another_seed = roll_hero_offers(0xB0B, 0);
        let next_generation = roll_hero_offers(0xA11CE, 1);

        assert_eq!(first, replay);
        assert_ne!(first, another_seed);
        assert_ne!(first, next_generation);
    }

    #[test]
    fn a_tap_on_a_card_begins_the_expedition_with_that_commander() {
        let mut app = App::new();
        app.init_resource::<HeroState>()
            .init_resource::<RecruitmentProgress>()
            .init_resource::<HeroFusion>()
            .init_resource::<SelectedHero>()
            .init_resource::<GameSession>()
            .init_resource::<PlayerBuild>()
            .init_resource::<HeroVitals>()
            .add_systems(Update, handle_hero_choice);
        let root = app.world_mut().spawn_empty().id();
        app.world_mut().resource_mut::<HeroState>().root = Some(root);
        app.world_mut().resource_mut::<GameSession>().paused = true;
        let offer = roll_hero_offers(0xA11CE, 0)[0];
        app.world_mut()
            .spawn((HeroChoiceButton(offer), kit::Tap(true)));
        app.update();
        let selected = app.world().resource::<SelectedHero>();
        assert!(selected.locked);
        assert_eq!(selected.kind, offer.kind);
        assert_eq!(app.world().resource::<HeroVitals>().kind, offer.kind);
        assert!(!app.world().resource::<GameSession>().paused);
        assert!(app.world().get_entity(root).is_err());
        let skill_index = SKILLS
            .iter()
            .position(|skill| skill.id == offer.starting_skill)
            .unwrap();
        assert_eq!(
            app.world().resource::<PlayerBuild>().skills[skill_index],
            HEROES[offer.kind.index()].rarity.starting_skill_rank()
        );
    }

    #[test]
    fn hero_rarity_weight_boundaries_are_exact() {
        let intelligence_tiers = [
            HeroKind::StormSavant,
            HeroKind::TideWalker,
            HeroKind::FrostOracle,
            HeroKind::SpiritKeeper,
        ];
        let expected = [
            (0, 0),
            (51, 0),
            (52, 1),
            (79, 1),
            (80, 2),
            (94, 2),
            (95, 3),
            (99, 3),
        ];
        for (roll, index) in expected {
            assert_eq!(weighted_hero_index(&intelligence_tiers, roll), index);
        }
    }

    #[test]
    fn hero_offers_are_unique_cover_all_attributes_and_use_valid_theme_skills() {
        for seed in [1, 2, 0xA11CE, 0xDEAD_BEEF] {
            let offers = roll_hero_offers(seed, 0);
            let unique: HashSet<HeroKind> = offers.iter().map(|offer| offer.kind).collect();
            assert_eq!(unique.len(), 3);
            assert!(
                offers
                    .iter()
                    .all(|offer| HEROES[offer.kind.index()].rarity == Rarity::R)
            );

            for primary in [
                Attribute::Strength,
                Attribute::Agility,
                Attribute::Intelligence,
            ] {
                assert!(
                    offers
                        .iter()
                        .any(|offer| { HEROES[offer.kind.index()].primary == primary })
                );
            }
            for offer in offers {
                let hero = HEROES[offer.kind.index()];
                assert!(hero.starting_skill_pool.contains(&offer.starting_skill));
                assert!(SKILLS.iter().any(|skill| skill.id == offer.starting_skill));
            }
        }
    }

    #[test]
    fn choosing_an_offer_grants_only_its_seeded_starting_skill() {
        for offer in roll_hero_offers(0x5EED, 0) {
            let mut build = PlayerBuild::default();
            build.skills.fill(3);
            let mut vitals = HeroVitals::default();
            apply_hero_stats(offer.kind, offer.starting_skill, 1, &mut build, &mut vitals);

            let granted: Vec<usize> = build
                .skills
                .iter()
                .enumerate()
                .filter_map(|(index, rank)| (*rank > 0).then_some(index))
                .collect();
            assert_eq!(granted.len(), 1);
            assert_eq!(SKILLS[granted[0]].id, offer.starting_skill);
            assert_eq!(
                build.skills[granted[0]],
                HEROES[offer.kind.index()].rarity.starting_skill_rank()
            );
        }
    }
}
