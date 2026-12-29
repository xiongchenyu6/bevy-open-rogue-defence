//! What the place itself tells, without a word: who sleeps in the lairs beyond the parapet, who has
//! woken up and wants a fight, and that a raid is coming up the road.
use super::{
    AdventureBossState, ArenaEntity, GameSession, RaidWarning,
    combat::ENTRANCE,
    encounter_bosses::{ADVENTURE_COLOURS, ADVENTURE_SITES, leader_look},
    figures::Figure,
    fx::{DUST, Film, Fx, Mote, Shape, Show},
    road_collision::LAIR_HEIGHT,
    stage::Stage,
};
use bevy::prelude::*;

/// The colour of our own lights.
const OURS: Vec3 = Vec3::new(0.24, 0.72, 0.95);
/// Whoever lives in this lair stands in the water.
const POOL: usize = 1;
/// The edge of whoever the pointer rests on.
const EYED: Vec4 = Vec4::new(1.0, 0.86, 0.55, 1.0);
/// A raid announces itself so long before it comes.
const RAID_SECONDS: f32 = 3.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Mood {
    #[default]
    Asleep,
    /// Its offer stands.
    Awake,
    /// It went out to fight and never came home.
    Gone,
    Beaten,
}

impl Mood {
    fn of(state: &AdventureBossState, index: usize) -> Self {
        let has = |bits: u8| bits & (1 << index) != 0;
        if has(state.completed) {
            Self::Beaten
        } else if has(state.fought) {
            Self::Gone
        } else if has(state.unlocked) && !has(state.resolved) {
            Self::Awake
        } else {
            // bought off, it lies down again
            Self::Asleep
        }
    }
}

#[derive(Component)]
struct Sleeper {
    index: usize,
    mood: Mood,
}

fn settle(mut commands: Commands) {
    for (index, site) in ADVENTURE_SITES.into_iter().enumerate() {
        commands.spawn((
            Name::new(format!("Lair {index}")),
            Sleeper {
                index,
                mood: Mood::Asleep,
            },
            Figure::new(leader_look(index))
                .seeded(index as f32 * 0.31)
                .facing(Vec2::new(-0.35, 1.0)),
            Transform::from_translation(site),
            ArenaEntity,
        ));
    }
}

fn lairs(
    time: Res<Time>,
    state: Res<AdventureBossState>,
    lairs: Option<Res<super::camps::Lairs>>,
    mut stage: Option<ResMut<Stage>>,
    mut fx: ResMut<Fx>,
    mut sleepers: Query<(&mut Sleeper, &mut Figure, &mut Visibility)>,
) {
    let (now, dt) = (time.elapsed_secs(), time.delta_secs());
    let eyed = lairs.and_then(|lairs| lairs.eyed);
    for (mut sleeper, mut figure, mut visibility) in &mut sleepers {
        let index = sleeper.index;
        let (site, colour) = (ADVENTURE_SITES[index], ADVENTURE_COLOURS[index]);
        let mood = Mood::of(&state, index);
        if mood != sleeper.mood {
            if mood == Mood::Awake {
                let roar = figure.look.cast;
                figure.play(roar);
                fx.ring_of_dust(site, 2.2, DUST);
                fx.sparks(site + Vec3::Y, Vec3::Y, colour, 18, 1.5);
                fx.flare(site + Vec3::Y * 1.5, 9.0, colour * 2.4, 1.8);
            }
            sleeper.mood = mood;
        }
        let home = matches!(mood, Mood::Asleep | Mood::Awake);
        visibility.set_if_neq(if home {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        figure.calm = (mood == Mood::Asleep).then_some("sleep");
        if home && index == POOL && fx.unit() < dt * 0.7 {
            let seed = fx.unit();
            fx.add(
                Mote::flat(Shape::Ring, site.with_y(LAIR_HEIGHT - 0.06), 1.1)
                    .colour(Vec3::new(0.62, 0.86, 1.0))
                    .cover(0.1)
                    .alpha(0.4)
                    .how([0.93, 0.0, seed, 0.0])
                    .life(2.6)
                    .grow(2.0)
                    .fade(0.25, 0.7),
            );
        }
        let beat = (now * 1.7 + index as f32 * 2.1).sin() * 0.5 + 0.5;
        let mut lamp = |reach: f32, colour: Vec3| {
            if let Some(stage) = stage.as_deref_mut() {
                stage.lamp(site + Vec3::Y * 1.4, reach, colour);
            }
        };
        match mood {
            Mood::Asleep => {
                figure.glow = 0.15 + 0.1 * beat;
                figure.edge = Vec4::ZERO;
            }
            Mood::Awake => {
                figure.glow = 1.1 + 0.6 * beat;
                figure.edge = colour.extend(0.35 + 0.3 * beat);
                lamp(4.8, colour * (0.8 + 0.6 * beat));
                if fx.unit() < dt * 7.0 {
                    let aside = fx.anywhere().with_y(0.0) * 1.5;
                    fx.sparks(site + aside + Vec3::Y * 0.3, Vec3::Y, colour, 1, 0.5);
                }
            }
            Mood::Gone => {}
            Mood::Beaten => {
                lamp(3.6, OURS * (0.5 + 0.2 * beat));
                fx.show(
                    Mote::flat(Shape::Rune, site, 1.3)
                        .colour(OURS)
                        .alpha(0.35 + 0.15 * beat)
                        .turned(now * 0.15),
                );
            }
        }
        if eyed == Some(index) {
            figure.edge = EYED;
        }
    }
}

/// Many feet: dust and a red light roll over the end of the road before they are there.
fn raid(
    time: Res<Time>,
    session: Res<GameSession>,
    raid: Res<RaidWarning>,
    mut stage: Option<ResMut<Stage>>,
    mut fx: ResMut<Fx>,
) {
    if raid.remaining_secs <= 0.0 || session.paused || session.finished {
        return;
    }
    let near = 1.0 - (raid.remaining_secs / RAID_SECONDS).clamp(0.0, 1.0);
    let beat = (time.elapsed_secs() * (6.0 + 9.0 * near)).sin() * 0.5 + 0.5;
    let end = Vec3::X * (ENTRANCE + 0.8);
    if let Some(stage) = stage.as_deref_mut() {
        let light = Vec3::new(1.5, 0.30, 0.05) * (0.35 + 0.65 * near) * (0.6 + 0.6 * beat);
        for z in [-2.6, 2.6] {
            stage.lamp(end + Vec3::new(0.0, 1.6, z), 5.5, light);
        }
    }
    let dt = time.delta_secs();
    if fx.unit() < dt * (14.0 + 26.0 * near) {
        let at = end + Vec3::new(fx.between(-0.6, 2.4), 0.0, fx.between(-4.4, 4.4));
        fx.add(
            Mote::film(Film::Puff, at, 1.5, 1.2)
                .colour(DUST)
                .cover(1.0)
                .alpha(0.55)
                .going(Vec3::new(-1.1, 0.35, 0.0), 0.4)
                .grow(1.5)
                .fade(0.2, 0.45),
        );
    }
    if fx.unit() < dt * 16.0 {
        // the paving jumps under them
        let at = Vec3::new(fx.between(12.5, ENTRANCE), 0.0, fx.between(-4.2, 4.2));
        fx.rubble(at, Vec3::Y, 1, 0.09, Vec3::new(0.46, 0.38, 0.30));
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Startup, settle)
        .add_systems(PostUpdate, (lairs, raid).in_set(Show));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lair_shows_what_can_be_done_there() {
        let mut state = AdventureBossState::default();
        assert_eq!(Mood::of(&state, 1), Mood::Asleep);
        state.unlocked = 0b111;
        assert_eq!(Mood::of(&state, 1), Mood::Awake);
        state.resolved = 0b010;
        assert_eq!(Mood::of(&state, 1), Mood::Asleep, "bought off");
        state.fought = 0b010;
        assert_eq!(Mood::of(&state, 1), Mood::Gone);
        state.completed = 0b010;
        assert_eq!(Mood::of(&state, 1), Mood::Beaten);
        assert_eq!(Mood::of(&state, 2), Mood::Awake);
    }
}
