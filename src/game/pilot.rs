//! Plays with the keys, like somebody who knows the game a little: for the simulator and for
//! captures. It sees what the picture shows, takes a moment to react, and errs now and then.
use super::{
    AssetReadiness, BattleCamera, CampaignMenu, DodgeState, DraftChoice, DraftState, Enemy,
    GameSession, Hero, HeroVitals, PlayerBuild, RecruitmentProgress, RunRng, SkillEconomy, SkillId,
    TrialState,
    content::{HEROES, Rarity},
    encounter_bosses::{ADVENTURE_OFFER_TIMES, AdventureBossState, AdventureCampRequest},
    encounters::EncounterState,
    fx::{Fly, Fx, Shape, Show},
    hero::HeroState,
    kit::NUMBERS,
    market::{MarketEffects, MarketItem, MarketState},
    mobile_input::ground_movement,
    progression::{available_bond_cards_at, bond_cost, skill_cost},
    resources::GoldChallengeState,
    road_collision::sweep_and_slide,
    skill_evolution::SkillEvolution,
    trial::{GOLD_LEVEL_COUNT, GOLD_UNLOCK_AT, TOWER_FLOOR_COUNT, TOWER_UNLOCK_AT},
};
use bevy::{ecs::system::SystemParam, input::InputSystems, prelude::*};

/// Seconds between two looks at the field.
const GLANCE: f32 = 0.16;
/// Seconds until a new mark on the ground has sunk in.
const REACTION: f32 = 0.28;
/// Seconds between two things done with the hands, and for reading the cards of a draft.
const HANDS: f32 = 0.6;
const READING: f32 = 1.1;
/// The keys that walk: left, right, up, down.
const WALK: [KeyCode; 4] = [KeyCode::KeyA, KeyCode::KeyD, KeyCode::KeyW, KeyCode::KeyS];

#[derive(Resource)]
pub struct Pilot {
    /// It walks, dodges, learns and buys. Otherwise it only sends somebody out to stand there.
    plays: bool,
    /// Its own dice: those of the run stay as they are.
    dice: RunRng,
    glance: f32,
    hands: f32,
    /// what the hands look after next
    turn: usize,
    market_at: f32,
    way: Vec2,
    tapped: Option<KeyCode>,
    marks: Vec<Mark>,
}

impl Pilot {
    pub fn new(seed: u64, plays: bool) -> Self {
        Self {
            plays,
            dice: RunRng::from_seed(seed ^ 0x9E37_79B9),
            glance: 0.0,
            hands: 1.0,
            turn: 0,
            market_at: 0.0,
            way: Vec2::ZERO,
            tapped: None,
            marks: Vec::new(),
        }
    }

    fn tap(&mut self, keys: &mut ButtonInput<KeyCode>, key: KeyCode, rest: f32) {
        keys.press(key);
        self.tapped = Some(key);
        self.hands = rest * self.dice.range(0.8, 1.4);
    }

    /// The best of some choices, as far as it can tell.
    fn best(&mut self, worth: impl Iterator<Item = f32>) -> usize {
        worth
            .map(|worth| worth + self.dice.range(0.0, 1.3))
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |best| best.0)
    }
}

/// Red ground, as it is drawn.
#[derive(Clone, Copy)]
struct Mark {
    at: Vec3,
    /// half its length and half its breadth
    wide: Vec3,
    high: Vec3,
    round: bool,
    filled: f32,
    age: f32,
    /// it has not escaped him
    noticed: bool,
}

impl Mark {
    /// How far `at` is inside of it; negative outside.
    fn depth(&self, at: Vec3) -> f32 {
        const BODY: f32 = 0.35;
        let away = (at - self.at).with_y(0.0);
        BODY + if self.round {
            self.wide.length() - away.length()
        } else {
            let part = |half: Vec3| half.length() - away.dot(half.normalize_or_zero()).abs();
            part(self.wide).min(part(self.high))
        }
    }
}

/// Remembers which marks are new.
fn look(time: Res<Time>, fx: Res<Fx>, mut pilot: ResMut<Pilot>) {
    let pilot = &mut *pilot;
    let known = std::mem::take(&mut pilot.marks);
    for mote in fx.warnings() {
        let old = known
            .iter()
            .find(|mark| mark.at.distance_squared(mote.at) < 0.5);
        pilot.marks.push(Mark {
            at: mote.at,
            wide: mote.wide,
            high: mote.high,
            round: mote.shape == Shape::Danger,
            filled: mote.how.x,
            age: old.map_or(0.0, |old| old.age + time.delta_secs()),
            noticed: old.map_or_else(|| pilot.dice.range(0.0, 1.0) < 0.93, |old| old.noticed),
        });
    }
}

#[derive(SystemParam)]
struct Sight<'w, 's> {
    session: Res<'w, GameSession>,
    menu: Option<Res<'w, CampaignMenu>>,
    readiness: Option<Res<'w, AssetReadiness>>,
    vitals: Res<'w, HeroVitals>,
    build: Res<'w, PlayerBuild>,
    evolution: Res<'w, SkillEvolution>,
    dodge: Res<'w, DodgeState>,
    heroes: Res<'w, HeroState>,
    camps: Res<'w, AdventureBossState>,
    market: Res<'w, MarketState>,
    effects: Res<'w, MarketEffects>,
    draft: Res<'w, DraftState>,
    economy: Res<'w, SkillEconomy>,
    encounters: Res<'w, EncounterState>,
    recruits: Res<'w, RecruitmentProgress>,
    tower: Res<'w, TrialState>,
    treasure: Res<'w, GoldChallengeState>,
    hero: Query<'w, 's, &'static Transform, With<Hero>>,
    foes: Query<'w, 's, &'static Transform, (With<Enemy>, Without<Hero>)>,
    cameras: Query<'w, 's, &'static GlobalTransform, With<BattleCamera>>,
}

fn play(
    time: Res<Time>,
    mut pilot: ResMut<Pilot>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut knocks: MessageWriter<AdventureCampRequest>,
    sight: Sight,
) {
    let pilot = &mut *pilot;
    if let Some(key) = pilot.tapped.take() {
        keys.release(key);
    }
    pilot.glance -= time.delta_secs();
    pilot.hands -= time.delta_secs();
    let elsewhere = sight.menu.as_ref().is_some_and(|menu| menu.0)
        || sight.readiness.as_ref().is_some_and(|gate| !gate.ready)
        || sight.session.finished;
    if elsewhere || pilot.page(&mut keys, &sight) || sight.session.paused {
        pilot.walk(&mut keys, Vec2::ZERO);
        return;
    }
    if !pilot.plays {
        return;
    }
    if pilot.hands <= 0.0 {
        pilot.manage(&mut keys, &mut knocks, &sight);
    }
    if pilot.glance <= 0.0 {
        pilot.glance = GLANCE * pilot.dice.range(0.8, 1.5);
        pilot.steer(&mut keys, &sight);
    }
    let way = pilot.way;
    pilot.walk(&mut keys, way);
}

fn weight(rarity: Rarity) -> f32 {
    match rarity {
        Rarity::R => 1.0,
        Rarity::Sr => 2.0,
        Rarity::Ssr => 3.2,
        Rarity::Ur => 4.5,
    }
}

impl Pilot {
    /// Deals with whatever lies over the field. Tells whether something does.
    fn page(&mut self, keys: &mut ButtonInput<KeyCode>, sight: &Sight) -> bool {
        let ready = self.hands <= 0.0;
        if let Some(offers) = sight.heroes.offered() {
            if ready {
                let worth = offers.iter().map(|o| weight(HEROES[o.kind.index()].rarity));
                let place = self.best(worth);
                self.tap(keys, NUMBERS[place], HANDS);
            }
        } else if sight.camps.pending.is_some() {
            if ready {
                let brave = sight.life() > 0.5;
                let key = if brave {
                    KeyCode::Enter
                } else {
                    KeyCode::Escape
                };
                self.tap(keys, key, HANDS);
            }
        } else if sight.market.open() {
            if ready {
                self.trade(keys, sight);
            }
        } else if sight.draft.root.is_some() {
            if ready {
                let choices = sight.draft.choices.iter().take(NUMBERS.len());
                let place = self.best(choices.map(|choice| sight.worth(*choice)));
                self.tap(keys, NUMBERS[place], HANDS);
            }
        } else {
            return false;
        }
        true
    }

    fn trade(&mut self, keys: &mut ButtonInput<KeyCode>, sight: &Sight) {
        let (session, effects) = (&sight.session, &sight.effects);
        let gate = session.core_hp / session.core_max_hp.max(1.0);
        let mut goods: Vec<_> = sight
            .market
            .goods(effects)
            .enumerate()
            .map(|(place, (item, price, kept))| (wants(item, gate), place, price, kept))
            .filter(|good| good.0 > 0.0)
            .collect();
        goods.sort_by(|a, b| b.0.total_cmp(&a.0));
        let payable = goods.iter().find(|good| good.2 <= session.kills);
        let keep = goods.first().filter(|_| goods.iter().all(|good| !good.3));
        match payable.or(keep) {
            Some(good) => self.tap(keys, NUMBERS[good.1], HANDS),
            None => self.tap(keys, KeyCode::Escape, HANDS),
        }
    }

    /// One thing for the hands to do, in turns.
    fn manage(
        &mut self,
        keys: &mut ButtonInput<KeyCode>,
        knocks: &mut MessageWriter<AdventureCampRequest>,
        sight: &Sight,
    ) {
        let session = &sight.session;
        if session.save_active || !sight.vitals.can_act() {
            return;
        }
        let now = session.elapsed;
        for _ in 0..8 {
            self.turn = (self.turn + 1) % 8;
            let (key, rest) = match self.turn {
                0 if session.skill_points > 0 || session.gold >= skill_cost(&sight.economy) => {
                    (KeyCode::KeyG, READING)
                }
                1 if session.wood >= bond_cost(session, &sight.encounters)
                    && !available_bond_cards_at(&sight.build, session).is_empty() =>
                {
                    (KeyCode::KeyF, READING)
                }
                2 if sight.encounters.banked > 0 || sight.encounters.pending() => {
                    (KeyCode::KeyE, READING)
                }
                3 if sight.recruits.fruit_count > 0 => (KeyCode::KeyV, READING),
                4 if sight.market.closed_for(session) <= 0.0
                    && now >= self.market_at
                    && sight
                        .market
                        .cheapest(&sight.effects)
                        .is_some_and(|price| session.kills >= price) =>
                {
                    self.market_at = now + 45.0;
                    (KeyCode::KeyB, READING)
                }
                5 if now >= TOWER_UNLOCK_AT
                    && !sight.tower.series
                    && !sight.tower.active
                    && sight.tower.cooldown <= 0.0
                    && usize::from(sight.tower.level) < TOWER_FLOOR_COUNT
                    && sight.life() > 0.6 =>
                {
                    (KeyCode::KeyQ, HANDS)
                }
                6 if now >= GOLD_UNLOCK_AT
                    && !sight.treasure.series
                    && !sight.treasure.active
                    && sight.treasure.cooldown <= 0.0
                    && usize::from(sight.treasure.level) < GOLD_LEVEL_COUNT
                    && sight.life() > 0.6 =>
                {
                    (KeyCode::KeyR, HANDS)
                }
                7 if sight.camps.active.is_none() && sight.life() > 0.7 => {
                    let camp = (0..3u8).find(|camp| {
                        now >= ADVENTURE_OFFER_TIMES[usize::from(*camp)] + 20.0
                            && sight.camps.resolved & (1 << camp) == 0
                    });
                    if let Some(camp) = camp {
                        knocks.write(AdventureCampRequest(camp));
                        self.hands = READING;
                        return;
                    }
                    continue;
                }
                _ => continue,
            };
            self.tap(keys, key, rest);
            return;
        }
        self.hands = HANDS;
    }

    /// Where to go until the next glance, and whether to dodge.
    fn steer(&mut self, keys: &mut ButtonInput<KeyCode>, sight: &Sight) {
        let (Ok(hero), Ok(camera)) = (sight.hero.single(), sight.cameras.single()) else {
            return;
        };
        let (hero, camera) = (hero.translation, camera.rotation());
        let marks: Vec<_> = self
            .marks
            .iter()
            .filter(|mark| mark.noticed && mark.age >= REACTION)
            .copied()
            .collect();
        let foes: Vec<_> = sight.foes.iter().map(|foe| foe.translation).collect();
        let reach = sight.build.attack_range;
        let shy = if reach > 3.5 {
            1.0
        } else if sight.life() < 0.4 {
            0.8
        } else {
            0.0
        };
        // whoever is nearest to the gate comes first
        let target = foes
            .iter()
            .filter(|foe| foe.x < 16.0)
            .min_by(|a, b| {
                let far = |foe: &Vec3| foe.x + 0.6 * foe.distance(hero);
                far(a).total_cmp(&far(b))
            })
            .copied();
        let home = if reach > 3.5 { -1.0 } else { 0.8 };
        let pace = sight.build.move_speed * 0.45;
        let mut ways = Vec::with_capacity(9);
        for x in [-1.0, 0.0, 1.0] {
            for y in [-1.0, 0.0, 1.0] {
                let way = Vec2::new(x, y);
                let ground = ground_movement(way, Some(camera));
                let there = sweep_and_slide(hero, Vec3::new(ground.x, 0.0, ground.y) * pace);
                let mut worth = self.dice.range(0.0, 0.25) - (there.x - home).abs() * 0.08;
                if way == self.way {
                    worth += 0.2;
                }
                for mark in &marks {
                    let depth = mark.depth(there);
                    if depth > 0.0 {
                        worth -= 4.0 + 2.0 * depth;
                    }
                }
                for foe in &foes {
                    worth -= shy * (2.3 - foe.distance(there)).max(0.0);
                }
                if let Some(target) = target {
                    worth -= (target.distance(there) - reach * 0.8).clamp(0.0, 6.0) * 0.8;
                }
                ways.push((worth, way));
            }
        }
        let best = ways
            .into_iter()
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(Vec2::ZERO, |best| best.1);
        self.way = best;
        let late = marks
            .iter()
            .any(|mark| mark.depth(hero) > 0.0 && mark.filled > 0.62);
        let pressed = foes
            .iter()
            .filter(|foe| foe.distance_squared(hero) < 2.6)
            .count()
            >= 4
            && sight.life() < 0.45;
        if (late || pressed) && sight.dodge.ready() && best != Vec2::ZERO {
            let rest = self.hands;
            self.tap(keys, KeyCode::Space, HANDS);
            self.hands = rest;
        }
    }

    fn walk(&self, keys: &mut ButtonInput<KeyCode>, way: Vec2) {
        for (key, wanted) in
            WALK.into_iter()
                .zip([way.x < 0.0, way.x > 0.0, way.y < 0.0, way.y > 0.0])
        {
            if wanted && !keys.pressed(key) {
                keys.press(key);
            } else if !wanted && keys.pressed(key) {
                keys.release(key);
            }
        }
    }
}

impl Sight<'_, '_> {
    fn life(&self) -> f32 {
        self.vitals.health / self.vitals.max_health.max(1.0)
    }

    fn worth(&self, choice: DraftChoice) -> f32 {
        match choice {
            DraftChoice::Skill(skill) => {
                let rank = self.build.skill_rank(skill);
                if rank > 0 {
                    return weight(choice.rarity()) + 1.4 + 0.3 * f32::from(rank);
                }
                let owned = (0..SkillId::COUNT).map(|index| SkillId(index as u8));
                let owned: Vec<_> = owned.filter(|s| self.build.skill_rank(*s) > 0).collect();
                let loss = if owned.len() < self.evolution.skill_capacity() {
                    -1.0
                } else {
                    let losses = owned.iter().map(|skill| self.loss(*skill));
                    losses.fold(f32::INFINITY, f32::min)
                };
                weight(choice.rarity()) - loss
            }
            DraftChoice::Evolution { .. } | DraftChoice::EvolveUr { .. } => 7.0,
            DraftChoice::ReplaceSkill { old, .. } => -self.loss(old),
            DraftChoice::Bond(card) => {
                let family = card.family();
                let have = usize::from(self.build.bond(family));
                let whole = have + 1 == family.definition().members.len();
                weight(card.rarity()) + 0.8 * have as f32 + if whole { 3.0 } else { 0.0 }
            }
            DraftChoice::ReplaceBond { old, .. } => -f32::from(self.build.bond(old)),
            DraftChoice::Encounter(_) => 1.0,
        }
    }

    /// What it would miss if this skill were gone.
    fn loss(&self, skill: SkillId) -> f32 {
        weight(skill.definition().rarity) + 0.6 * f32::from(self.build.skill_rank(skill))
    }
}

/// How much it wants something from the market; nothing it can do without.
fn wants(item: MarketItem, gate: f32) -> f32 {
    match item {
        MarketItem::CorePatch if gate < 0.6 => 9.0,
        MarketItem::CorePatch => 0.0,
        MarketItem::GuardianSeed | MarketItem::LastOath | MarketItem::RevivalSeed => 8.0,
        MarketItem::HardenedPlate | MarketItem::SerratedDisc | MarketItem::ArcLens => 7.0,
        MarketItem::MarketBadge | MarketItem::BloodContract | MarketItem::EchoCore => 6.0,
        MarketItem::SkillTuner | MarketItem::BondCompass => 3.0,
        _ => 5.0,
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        PreUpdate,
        play.after(InputSystems)
            .before(super::controller_input::ControllerInputSet),
    )
    .add_systems(PostUpdate, look.after(Show).before(Fly));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{SpawnDirector, testing::whole_game};

    /// Somebody has been sent out, the road is empty, and there is nothing to buy a card with.
    fn on_the_road(seed: u64, plays: bool) -> App {
        let mut app = whole_game(Vec2::new(1280.0, 720.0));
        app.insert_resource(Pilot::new(seed, plays));
        plugin(&mut app);
        app.world_mut().resource_mut::<SpawnDirector>().enabled = false;
        app.world_mut().resource_mut::<GameSession>().wood = 0;
        assert!(app.world().resource::<HeroState>().offered().is_some());
        for _ in 0..240 {
            app.update();
            if app.world().resource::<HeroState>().offered().is_none() {
                break;
            }
        }
        app
    }

    fn place_of_the_hero(app: &mut App) -> Vec3 {
        let world = app.world_mut();
        world
            .query_filtered::<&Transform, With<Hero>>()
            .single(world)
            .unwrap()
            .translation
    }

    #[test]
    fn a_page_over_the_field_is_answered() {
        let mut app = on_the_road(1, false);
        assert!(app.world().resource::<HeroState>().offered().is_none());
        place_of_the_hero(&mut app);
    }

    #[test]
    fn red_ground_is_left_before_the_blow_falls() {
        let caught = (1..=4)
            .filter(|seed| {
                let mut app = on_the_road(*seed, true);
                for _ in 0..30 {
                    app.update();
                }
                let at = place_of_the_hero(&mut app);
                for step in 0..90 {
                    let filled = step as f32 / 90.0;
                    app.world_mut().resource_mut::<Fx>().warn(at, 1.4, filled);
                    app.update();
                }
                place_of_the_hero(&mut app).distance(at) < 1.4
            })
            .count();
        assert!(caught <= 1, "caught {caught} times out of 4");
    }
}
