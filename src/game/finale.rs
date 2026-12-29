//! The last moments of an expedition, before its report. After a victory a light goes out from the
//! gate, and whoever it reaches on the road burns up; after a defeat the enemy cheers. The picture
//! closes in on the commander.
use super::{
    BattleCamera, Enemy, GATE_POSITION, GameLanguage, GameSession, Hero, HeroVitals,
    combat::{ARRIVALS, CombatSet},
    figures::Figure,
    fx::{Fx, Mote, Shape, Show},
    hud::Herald,
    kit,
    road_collision::HALF_WIDTH,
    roster::Field,
    stage::{LOOK, Stage},
};
use bevy::prelude::*;

/// Metres a second at which the light runs down the road.
const QUICK: f32 = 19.0;
/// The commander lifts the weapon first.
const BREATH: f32 = 0.3;
/// So long the picture takes to close in.
const CLOSING: f32 = 1.6;
const DAWN: Vec3 = Vec3::new(1.0, 0.74, 0.32);

/// Seconds since the end.
#[derive(Resource, Default)]
struct Finale(Option<f32>);

fn front(age: f32) -> f32 {
    GATE_POSITION.x + (age - BREATH).max(0.0) * QUICK
}

fn begin(
    time: Res<Time<Real>>,
    session: Res<GameSession>,
    language: Res<GameLanguage>,
    vitals: Res<HeroVitals>,
    mut finale: ResMut<Finale>,
    mut herald: ResMut<Herald>,
    mut fx: ResMut<Fx>,
    mut heroes: Query<&mut Figure, With<Hero>>,
) {
    if !session.finished {
        finale.0 = None;
        return;
    }
    if let Some(age) = &mut finale.0 {
        *age += time.delta_secs().min(0.05);
        return;
    }
    finale.0 = Some(0.0);
    fx.hush();
    if session.victory {
        herald.last(
            language.pick("The gate holds", "城门守住了"),
            language.pick("The road is quiet", "大道归于平静"),
            kit::GOLD,
        );
        if vitals.alive
            && let Ok(mut figure) = heroes.single_mut()
        {
            figure.aim(-LOOK.xz());
            figure.play("victory");
        }
    } else {
        herald.last(
            language.pick("The expedition is over", "远征结束"),
            language.pick("The last life is spent", "最后一条命已耗尽"),
            kit::RED,
        );
    }
}

/// The rules: whoever the light has reached is gone.
fn burn(
    mut commands: Commands,
    session: Res<GameSession>,
    finale: Res<Finale>,
    enemies: Query<(Entity, &Transform), With<Enemy>>,
    mut field: Field,
) {
    let Some(age) = finale.0.filter(|_| session.finished && session.victory) else {
        return;
    };
    let front = front(age);
    for (enemy, at) in &enemies {
        // those in the lairs are higher up, but no further away
        if at.translation.x <= front {
            field.roster.fell(&mut commands, enemy);
        }
    }
}

fn show(
    time: Res<Time<Real>>,
    session: Res<GameSession>,
    finale: Res<Finale>,
    mut field: Field,
    mut stage: Option<ResMut<Stage>>,
    mut cameras: Query<&mut BattleCamera>,
    mut enemies: Query<&mut Figure, With<Enemy>>,
) {
    let close = finale.0.map_or(0.0, |age| {
        let t = (age / CLOSING).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    });
    for mut camera in &mut cameras {
        if camera.close != close {
            camera.close = close;
        }
    }
    let Some(age) = finale.0 else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    if !session.victory {
        for mut figure in &mut enemies {
            if !figure.acting() && field.fx.unit() < dt * 0.9 {
                let cheer = figure.look.cast;
                figure.play(cheer);
            }
        }
        return;
    }
    let front = front(age);
    if age < BREATH || front > ARRIVALS.1 {
        return;
    }
    let at = Vec3::X * front;
    for (up, wide, high, alpha) in [(1.1, 1.25, 2.4, 0.55), (0.3, 1.05, 0.8, 0.9)] {
        field.fx.show(
            Mote::plane(
                Shape::Glow,
                at + Vec3::Y * up,
                Vec3::Z * HALF_WIDTH * wide,
                Vec3::Y * high,
            )
            .colour(DAWN * 1.6)
            .cover(0.0)
            .alpha(alpha),
        );
    }
    if field.fx.unit() < dt * 40.0 {
        let aside = Vec3::Z * HALF_WIDTH * field.fx.between(-0.95, 0.95);
        let bright = DAWN.lerp(Vec3::ONE, 0.3);
        let from = at + aside + Vec3::Y * 0.3;
        field
            .fx
            .sparks(from, Vec3::new(0.3, 1.0, 0.0), bright, 3, 0.7);
    }
    if let Some(stage) = stage.as_deref_mut() {
        for z in [-2.4, 2.4] {
            stage.lamp(at + Vec3::new(-0.6, 1.4, z), 6.0, DAWN * 1.2);
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Finale>()
        .add_systems(Update, (begin, burn).chain().after(CombatSet))
        .add_systems(PostUpdate, show.in_set(Show));
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            figures::cast,
            fx::Fx,
            roster::{Rank, Roster},
        },
        *,
    };
    use bevy::ecs::system::RunSystemOnce;

    fn fought(victory: bool) -> (App, [Entity; 2]) {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<GameLanguage>()
            .init_resource::<HeroVitals>()
            .init_resource::<Herald>()
            .init_resource::<Fx>()
            .init_resource::<Roster>()
            .init_resource::<Finale>()
            .insert_resource(GameSession {
                finished: true,
                victory,
                paused: true,
                ..default()
            })
            .add_systems(Update, (begin, burn).chain());
        let enemies = [2.0, 15.0].map(|x| {
            app.world_mut()
                .run_system_once(move |mut commands: Commands, mut field: Field| {
                    let body = (cast::look("rift_sapper"), 1.0, Vec3::X * x);
                    let entity = field
                        .roster
                        .admit(&mut commands, Rank::Horde, &[body])
                        .unwrap()[0];
                    commands.entity(entity).insert(Enemy {
                        hp: 10.0,
                        max_hp: 10.0,
                        speed: 1.0,
                        damage: 1.0,
                        xp: 0,
                        gold: 0,
                        wood: 0,
                        kill_credit: 0,
                        elite: false,
                    });
                    entity
                })
                .unwrap()
        });
        (app, enemies)
    }

    fn pass(app: &mut App, seconds: f32) {
        for _ in 0..(seconds / 0.05).round() as usize {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(std::time::Duration::from_millis(50));
            app.update();
        }
    }

    #[test]
    fn the_light_of_a_victory_takes_the_near_ones_first_and_then_everybody() {
        let (mut app, [near, far]) = fought(true);
        let lives = |app: &App, who| app.world().get::<Enemy>(who).is_some();
        pass(&mut app, 0.1);
        assert!(lives(&app, near) && lives(&app, far));
        pass(&mut app, 0.7);
        assert!(!lives(&app, near) && lives(&app, far));
        pass(&mut app, 0.8);
        assert!(!lives(&app, far));
    }

    #[test]
    fn a_defeat_leaves_the_enemy_standing() {
        let (mut app, enemies) = fought(false);
        pass(&mut app, 2.5);
        assert!(
            enemies
                .iter()
                .all(|enemy| app.world().get::<Enemy>(*enemy).is_some())
        );
    }
}
