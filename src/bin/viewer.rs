//! Shows places, cast and effects without the game around them, offscreen and frame by frame.
use bevy::{
    camera::{RenderTarget, ScalingMode},
    math::Vec3Swizzles,
    prelude::*,
    time::TimeUpdateStrategy,
};
use rogue_commander::game::{
    CampaignRun, DamageElement, GameSession, Needed, Plight, air, battle_view,
    figures::{self, Figure, cast},
    fx::{self, Fx, Painter, Pool, Show},
    stage::{self, CAMERA_DISTANCE, Stage},
};
use std::{path::PathBuf, time::Duration};

#[path = "shared/offscreen.rs"]
mod offscreen;

const HELP: &str = "viewer OUTPUT_DIR SCENE FRAMES EVERY [WIDTHxHEIGHT] [X,Y,METRES] [CHAPTER]
Saves every EVERY-th of FRAMES thirtieths of a second and prints how long a frame takes.
X,Y,METRES: middle of the view on the painting and how much of it is seen from top to bottom.
Scenes: ours:NAME,NAME..  each goes through all of its moves, facing the way of the defenders
        foes:NAME,NAME..  the same with those who come up the road
        moods:NAME  what the rules can do to somebody, another thing every second
        fx                every element: scratch, blow, crushing blow, blast
        flow              what lasts: a wave that rolls up the road, ground that burns, whirls and poisons
        warn              warnings on the ground, signs, coins, rubble
        crowd:COUNT:NAME,NAME..  a horde comes up the road
        stand:HERO:NAME,NAME..:BOSS  the commander awaits a horde (the pictures of the menus)
        gate:STATE        the gate whole (0), cracked, broken, fallen (3)";

const STEP: f32 = 1.0 / 30.0;

#[derive(Resource, Clone)]
struct Scene(String);

/// Seconds since everything was loaded.
#[derive(Resource, Default)]
struct Clock(f32);

#[derive(Component)]
struct Extra(usize);

/// Where somebody of the cast stands and where he looks.
#[derive(Component)]
struct Post(Vec3, Vec3);

fn names(list: &str) -> Vec<&'static cast::Look> {
    list.split(',').map(cast::look).collect()
}

fn set_up(mut commands: Commands, scene: Res<Scene>, mut session: ResMut<GameSession>) {
    let (kind, rest) = scene.0.split_once(':').unwrap_or((&scene.0, ""));
    match kind {
        "ours" | "foes" | "moods" => {
            let looks = names(rest);
            let way = if kind == "ours" { Vec3::X } else { Vec3::NEG_X };
            for (i, look) in looks.iter().enumerate() {
                let z = (i as f32 - (looks.len() - 1) as f32 * 0.5) * 3.0;
                let post = Vec3::new(4.0, 0.0, z);
                commands.spawn((
                    Extra(i),
                    Post(post, way),
                    Figure::new(look).seeded(i as f32 * 0.37).facing(way.xz()),
                    Transform::from_translation(post),
                ));
            }
        }
        "crowd" => {
            let (count, list) = rest.split_once(':').expect("crowd:COUNT:NAMES");
            let looks = names(list);
            for i in 0..count.parse().expect("a number") {
                let (a, b) = (i as f32 * 0.618, i as f32 * 0.755);
                commands.spawn((
                    Extra(i),
                    Figure::new(looks[i % looks.len()])
                        .seeded(a.fract())
                        .facing(Vec2::NEG_X),
                    Transform::from_xyz(a.fract() * 20.0, 0.0, b.fract() * 9.0 - 4.5),
                ));
            }
        }
        "stand" => {
            let parts: Vec<_> = rest.split(':').collect();
            let [hero, foes, boss] = parts[..] else {
                panic!("stand:HERO:NAMES:BOSS");
            };
            let looks = names(foes);
            let mut put = |i: usize, look, way, x: f32, z: f32| {
                commands.spawn((
                    Extra(i),
                    Figure::new(look).seeded(i as f32 * 0.37).facing(way),
                    Transform::from_xyz(x, 0.0, z),
                ));
            };
            put(0, cast::look(hero), Vec2::X, 3.4, 0.4);
            put(1, cast::look(boss), Vec2::NEG_X, 14.6, 0.2);
            for i in 0..40 {
                let (a, b) = ((i as f32 * 0.618).fract(), (i as f32 * 0.755).fract());
                let (rank, file) = ((i / 5) as f32, (i % 5) as f32);
                let x = 9.4 + rank * 1.55 + (file % 2.0) * 0.8 + a * 0.6;
                let z = file * 1.95 - 3.9 + b * 0.5 - 0.25;
                if (x - 14.6).abs() > 2.2 || (z - 0.2).abs() > 1.7 {
                    put(i + 2, looks[i * 7 % 11 % looks.len()], Vec2::NEG_X, x, z);
                }
            }
        }
        "gate" => {
            let state: usize = rest.parse().expect("0 to 3");
            session.core_max_hp = 100.0;
            session.core_hp = [100.0, 50.0, 20.0, 0.0][state];
        }
        "fx" | "flow" | "warn" => {}
        _ => panic!("{HELP}"),
    }
}

/// Passes `moment` between the last frame and this one?
fn at(now: f32, moment: f32) -> bool {
    now >= moment && now - STEP < moment
}

fn perform(
    clock: Res<Clock>,
    scene: Res<Scene>,
    mut fx: ResMut<Fx>,
    mut session: ResMut<GameSession>,
    mut extras: Query<(&Extra, Option<&Post>, &mut Figure, &mut Transform)>,
) {
    let now = clock.0;
    session.elapsed = now;
    let kind = scene.0.split(':').next().unwrap_or_default();
    for (extra, post, mut figure, mut transform) in &mut extras {
        if kind == "crowd" {
            transform.translation.x -= STEP * (0.9 + (extra.0 % 5) as f32 * 0.25);
            if transform.translation.x < -3.6 {
                transform.translation.x += 22.0;
            }
            continue;
        }
        if kind == "stand" {
            if extra.0 > 0 {
                transform.translation.x -= STEP * (1.2 + (extra.0 % 5) as f32 * 0.1);
            }
            continue;
        }
        let Some(Post(post, way)) = post else {
            continue;
        };
        let own = now - extra.0 as f32 * 0.1;
        let ahead = match own {
            _ if kind == "moods" => (now % 2.0 - 1.0).abs() - 0.5,
            0.8..1.8 => (own - 1.3) * 1.1,
            1.8..2.4 => (own - 2.1) * 4.5,
            _ => 0.0,
        };
        transform.translation = post + way * ahead;
        if kind == "moods" {
            plight(now).wear(&mut figure);
            continue;
        }
        for blow in 0..figure.look.strikes.len() {
            let start = 2.8 + blow as f32 * 1.2;
            if at(own, start) {
                figure.strike(blow, 0.4, way.xz());
            }
            if at(own, start + 0.4) {
                fx.hit(figure.tip, *way, DamageElement::Physical, 1.0);
            }
        }
        if at(own, 6.6) {
            let cast = figure.look.cast;
            figure.play(cast);
        }
        if at(own, 8.4) || at(own, 9.0) {
            figure.struck(-way.xz(), 1.0, Vec3::ONE);
            fx.hit(post + Vec3::Y * 1.2, -way, DamageElement::Flame, 1.0);
        }
        if at(own, 9.8) {
            figure.fall(-way.xz());
        }
    }
    let elements = [
        DamageElement::Physical,
        DamageElement::Storm,
        DamageElement::Flame,
        DamageElement::Frost,
        DamageElement::Tide,
        DamageElement::Arcane,
        DamageElement::Pure,
    ];
    if kind == "fx" {
        for (i, element) in elements.into_iter().enumerate() {
            let x = -2.4 + i as f32 * 2.3;
            for (row, power) in [0.5, 1.0, 2.0].into_iter().enumerate() {
                if at(now % 1.0, 0.1 + row as f32 * 0.05) {
                    let z = -3.6 + row as f32 * 2.0;
                    fx.hit(Vec3::new(x, 1.1, z), Vec3::X, element, power);
                }
            }
            if at(now % 1.0, 0.25) {
                fx.blast(Vec3::new(x, 0.0, 3.2), 1.6, element);
            }
        }
    }
    if kind == "flow" {
        let front = Vec3::new(-3.0 + 14.0 * (now % 1.7), 0.0, 0.0);
        let sea = fx::colour_of(DamageElement::Tide);
        fx.surge(front, Vec3::X, 7.5, sea, STEP);
        for (i, (pool, element)) in [
            (Pool::Fire, DamageElement::Flame),
            (Pool::Whirl, DamageElement::Tide),
        ]
        .into_iter()
        .enumerate()
        {
            let at = Vec3::new(1.0 + i as f32 * 6.0, 0.0, -2.6);
            fx.pool(at, 1.7, pool, fx::colour_of(element), 1.0, STEP);
        }
        fx.pool(
            Vec3::new(4.0, 0.0, 3.0),
            1.7,
            Pool::Poison,
            Vec3::new(0.30, 0.95, 0.06),
            1.0,
            STEP,
        );
    }
    if kind == "warn" {
        let filled = (now % 1.4) / 1.2;
        if filled <= 1.0 {
            fx.warn(Vec3::new(0.0, 0.0, -2.0), 1.8, filled);
            fx.warn_strip(
                Vec3::new(9.0, 0.0, 3.0),
                Vec3::new(1.0, 0.0, 3.0),
                0.9,
                filled,
            );
            fx.warn_cone(Vec3::new(9.0, 0.0, -2.0), Vec3::NEG_X, 4.5, 0.5, filled);
        }
        if at(now % 1.4, 0.1) {
            let spot = Vec3::new(5.0, 0.0, 0.8);
            fx.sign(
                Vec3::new(12.0, 0.0, 1.0),
                2.2,
                fx::colour_of(DamageElement::Arcane),
                1.2,
            );
            fx.coins(spot, 6);
            fx.hero = Vec3::new(-2.0, 0.0, 0.8);
            fx.rubble(
                Vec3::new(-4.6, 3.0, -2.0),
                Vec3::X,
                14,
                0.35,
                Vec3::new(0.5, 0.44, 0.36),
            );
            fx.mend(Vec3::new(-2.0, 0.0, 2.5), 1.2, 12);
            fx.leaves(Vec3::new(2.4, 1.0, 1.0), 14, Vec3::new(0.35, 0.72, 0.12));
        }
        for i in 0..3 {
            let turn = i as f32 * 0.8 - 0.8;
            if at(now % 1.4, 0.1 + i as f32 * 0.4) {
                let along = Vec3::new(turn.cos(), 0.0, turn.sin());
                let element = elements[i * 2];
                let turns = if i == 1 { -0.45 } else { 0.45 };
                fx.slash(
                    Vec3::new(13.5, 1.2, -2.5),
                    along,
                    2.2,
                    turns,
                    fx::colour_of(element),
                    0.28,
                );
            }
        }
    }
}

/// One thing after the other, and then as much as a late wave has to bear.
fn plight(now: f32) -> Plight {
    let held = |change: fn(&mut Plight)| {
        let mut plight = Plight::default();
        change(&mut plight);
        plight
    };
    let turns = [
        Plight::default(),
        held(|it| it.slowed = true),
        held(|it| it.frozen = true),
        held(|it| it.burning = true),
        held(|it| it.infected = true),
        held(|it| it.wet = true),
        held(|it| it.stunned = true),
        held(|it| it.sealed = true),
        held(|it| (it.frozen, it.infected) = (true, true)),
        held(|it| (it.slowed, it.burning, it.infected, it.wet) = (true, true, true, true)),
    ];
    turns[(now - 1.5 * STEP).max(0.0) as usize % turns.len()]
}

fn suffer(
    clock: Res<Clock>,
    scene: Res<Scene>,
    mut painter: Painter,
    extras: Query<(&Figure, &Transform), With<Post>>,
) {
    if scene.0.starts_with("moods") {
        for (figure, at) in &extras {
            plight(clock.0).hang(&mut painter, at.translation, figure.tall);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [output, scene, frames, every, ..] = args.as_slice() else {
        println!("{HELP}");
        return;
    };
    let output = PathBuf::from(output);
    std::fs::create_dir_all(&output).expect("create the output directory");
    let frames: u32 = frames.parse().expect("FRAMES");
    let every: u32 = every.parse().expect("EVERY");
    let size = args.get(4).map_or(UVec2::new(1280, 720), |size| {
        let (width, height) = size.split_once('x').expect("WIDTHxHEIGHT");
        UVec2::new(
            width.parse().expect("width"),
            height.parse().expect("height"),
        )
    });
    let view: Vec<f32> = args.get(5).map_or(vec![-0.8, 0.8, 12.9], |view| {
        view.split(',')
            .map(|part| part.parse().expect("X,Y,METRES"))
            .collect()
    });

    let run = CampaignRun {
        stage: args
            .get(6)
            .map_or(0, |chapter| chapter.parse().expect("CHAPTER")),
        ..default()
    };

    let mut app = App::new();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .insert_resource(run)
        .insert_resource(Scene(scene.clone()))
        .init_resource::<Clock>()
        .init_resource::<GameSession>()
        .add_plugins(offscreen::plugins(None))
        .add_plugins((figures::plugin, stage::plugin, fx::plugin, air::plugin))
        .add_systems(Startup, set_up)
        .add_systems(Update, perform.run_if(|clock: Res<Clock>| clock.0 > 0.0))
        .add_systems(PostUpdate, suffer.in_set(Show));

    let picture = offscreen::picture(&mut app, size);
    app.finish();
    app.cleanup();

    let mut waited = 0;
    loop {
        offscreen::draw(&mut app);
        waited += 1;
        let world = app.world_mut();
        let naked = world
            .query_filtered::<(), (With<Figure>, Without<Mesh3d>)>()
            .iter(world)
            .count();
        let server = world.resource::<AssetServer>();
        let missing = world
            .resource::<Needed>()
            .0
            .values()
            .flatten()
            .filter(|file| !server.is_loaded_with_dependencies(file.id()))
            .count();
        if naked + missing == 0 {
            break;
        }
        assert!(
            waited < 3000,
            "{missing} files are missing, {naked} figures naked"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let place = app.world().resource::<Stage>().place.clone();
    let eye =
        place.centre + place.right * view[0] + place.up * view[1] - place.look * CAMERA_DISTANCE;
    app.world_mut().spawn((
        battle_view(),
        RenderTarget::Image(picture.clone().into()),
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: view[2],
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_translation(eye).looking_to(place.look, place.up),
    ));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
        STEP,
    )));
    for _ in 0..4 {
        offscreen::draw(&mut app);
    }
    for frame in 0..frames {
        app.world_mut().resource_mut::<Clock>().0 = (frame + 1) as f32 * STEP;
        if frame.is_multiple_of(every) {
            let file = output.join(format!("{frame:04}.png"));
            offscreen::save(app.world_mut(), &picture, file);
        }
        offscreen::draw(&mut app);
    }
    for _ in 0..8 {
        offscreen::draw(&mut app);
    }
    offscreen::measure(&mut app, 120);
}
