//! Plays the real game without a window, by a script, and keeps pictures of it.
use bevy::{
    camera::ImageRenderTarget,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::MouseButtonInput,
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    time::TimeUpdateStrategy,
    ui::{
        FocusPolicy, UiGlobalTransform, UiStack, UiSystems, clip_check_recursive, ui_focus_system,
    },
    window::WindowResolution,
};
use rogue_commander::game::{
    AdventureBossState, AssetReadiness, AssetReadinessPlugin, AudioRecorder, BattleCamera, BondId,
    CampaignMenu, CampaignProgress, CaptureTarget, ControlScheme, Enemy, GameLanguage, GamePlugin,
    GameSession, Hero, HeroKind, HeroVitals, OnboardingPlugin, OnboardingState, PlayerBuild,
    RunRequest, RunRng, RunSeed, SkillId, SpawnDirector,
    content::HEROES,
    fx::Fx,
    lead_with, parse_run_seed,
    pilot::{self, Pilot},
};
use std::{path::PathBuf, time::Duration, time::Instant};

#[path = "shared/offscreen.rs"]
mod offscreen;

const HELP: &str = "capture OUTPUT_DIR 'STEP; STEP; ..'
First, in any order
  size 1280x720      seed 7      lang zh      touch (fingers instead of a mouse)
  hero storm_savant  chapter 2   auto (the game plays itself)
  menu               begins with the menus instead of the battle
  ratio 3            pixels of the screen for one of the window: 1 with a mouse, 2 with fingers
  lessons            the player is new and gets the lessons of the first battle
Then
  wait S             skip S (the same without drawing)
  until WHAT         draft, lair (its page), boss, dead, back, broken, finished
  shot NAME          film NAME N (every N-th frame from here on)      cut
  key NAME [S]       go X Z [S] (walks there with the arrow keys)
  point AT           press AT [S]      drag X,Y X,Y S      away
                     AT: X,Y in the window, or the name or the text of a button
  set WHAT VALUE     time level xp gold wood points kills hp gate (parts of 1) horde (0 or 1)
  skill N RANK       bond N (all cards of a family)      win      lose
  say                prints how things stand      measure S (time of a frame)
  sound NAME         keeps what is heard from here on: the mix, every bus for itself and the list of cues";

/// Sixty steps a second, as on the screen of a player.
const STEP: f32 = 1.0 / 60.0;

const KEYS: &[(&str, KeyCode)] = &[
    ("1", KeyCode::Digit1),
    ("2", KeyCode::Digit2),
    ("3", KeyCode::Digit3),
    ("4", KeyCode::Digit4),
    ("5", KeyCode::Digit5),
    ("a", KeyCode::KeyA),
    ("b", KeyCode::KeyB),
    ("c", KeyCode::KeyC),
    ("d", KeyCode::KeyD),
    ("e", KeyCode::KeyE),
    ("f", KeyCode::KeyF),
    ("g", KeyCode::KeyG),
    ("h", KeyCode::KeyH),
    ("i", KeyCode::KeyI),
    ("m", KeyCode::KeyM),
    ("p", KeyCode::KeyP),
    ("q", KeyCode::KeyQ),
    ("r", KeyCode::KeyR),
    ("s", KeyCode::KeyS),
    ("t", KeyCode::KeyT),
    ("v", KeyCode::KeyV),
    ("w", KeyCode::KeyW),
    ("space", KeyCode::Space),
    ("enter", KeyCode::Enter),
    ("escape", KeyCode::Escape),
    ("tab", KeyCode::Tab),
    ("shift", KeyCode::ShiftLeft),
    ("up", KeyCode::ArrowUp),
    ("down", KeyCode::ArrowDown),
    ("left", KeyCode::ArrowLeft),
    ("right", KeyCode::ArrowRight),
    ("f1", KeyCode::F1),
];

/// The mouse or the finger. A camera that draws into a picture has no cursor for the engine, so
/// the buttons are told here what is under it.
#[derive(Resource, Default)]
struct Pointer {
    at: Option<Vec2>,
    down: bool,
    pressed: bool,
}

#[allow(clippy::type_complexity)]
fn point(
    pointer: Res<Pointer>,
    stack: Res<UiStack>,
    mut nodes: Query<(
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        Option<&FocusPolicy>,
        Option<&mut Interaction>,
    )>,
    clipping: Query<(&ComputedNode, &UiGlobalTransform, &Node)>,
    parents: Query<&ChildOf, Without<OverrideClip>>,
) {
    let mut free = pointer.at.is_some();
    for &entity in stack.uinodes.iter().rev() {
        let Ok((node, place, seen, policy, interaction)) = nodes.get_mut(entity) else {
            continue;
        };
        let here = free
            && seen.get()
            && pointer.at.is_some_and(|at| {
                node.contains_point(*place, at)
                    && clip_check_recursive(at, entity, &clipping, &parents)
            });
        if let Some(mut interaction) = interaction {
            let held = pointer.down && *interaction == Interaction::Pressed;
            interaction.set_if_neq(match here {
                true if pointer.pressed || held => Interaction::Pressed,
                true => Interaction::Hovered,
                false => Interaction::None,
            });
        }
        free &= !(here && policy.is_none_or(|policy| *policy == FocusPolicy::Block));
    }
}

struct Show {
    app: App,
    picture: ImageRenderTarget,
    output: PathBuf,
    touch: bool,
    /// pixels of the picture for one of the window
    ratio: f32,
    frame: u32,
    film: Option<(String, u32, u32)>,
    sound: Option<String>,
}

/// Sixteen bits, two channels.
fn save_sound(file: PathBuf, sound: &[[f32; 2]]) {
    let size = sound.len() as u32 * 4;
    let mut bytes = Vec::with_capacity(size as usize + 44);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(size + 36).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    bytes.extend_from_slice(&AudioRecorder::RATE.to_le_bytes());
    bytes.extend_from_slice(&(AudioRecorder::RATE * 4).to_le_bytes());
    bytes.extend_from_slice(b"\x04\0\x10\0data");
    bytes.extend_from_slice(&size.to_le_bytes());
    for y in sound.iter().flatten() {
        bytes.extend_from_slice(&((y.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(file, bytes).expect("write the sound");
}

impl Show {
    fn world(&mut self) -> &mut World {
        self.app.world_mut()
    }

    fn step(&mut self) {
        if let Some((name, every, kept)) = &mut self.film
            && self.frame.is_multiple_of(*every)
        {
            let file = self.output.join(format!("{name}.{kept:04}.png"));
            *kept += 1;
            offscreen::save(self.app.world_mut(), &self.picture, file);
        }
        self.frame += 1;
        offscreen::draw(&mut self.app);
        self.world().resource_mut::<Pointer>().pressed = false;
    }

    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round().max(1.0) as u32 {
            self.step();
        }
    }

    /// The battle goes on, but nobody draws it.
    fn skip(&mut self, seconds: f32) {
        self.light(false);
        for _ in 0..(seconds / STEP).round() as u32 {
            self.app.update();
        }
        self.light(true);
        self.wait(STEP * 3.0);
    }

    fn light(&mut self, on: bool) {
        let world = self.world();
        let mut cameras = world.query_filtered::<&mut Camera, With<BattleCamera>>();
        for mut camera in cameras.iter_mut(world) {
            camera.is_active = on;
        }
    }

    /// The battle goes on undrawn until this happens; a film gets its pictures all the same.
    fn until(&mut self, what: &str) {
        let mut left = 2400.0;
        self.light(false);
        while !self.holds(what) {
            left -= STEP;
            assert!(left > 0.0, "forty minutes without '{what}'");
            if let Some((_, every, _)) = self.film
                && (self.frame + 2).is_multiple_of(every)
            {
                self.light(true);
                self.wait(STEP * 3.0);
                self.light(false);
            } else {
                self.frame += 1;
                self.app.update();
            }
        }
        self.light(true);
        self.wait(STEP * 3.0);
    }

    fn holds(&mut self, what: &str) -> bool {
        let session = self.app.world().resource::<GameSession>();
        let vitals = self.app.world().resource::<HeroVitals>();
        match what {
            "draft" => session.paused && !session.finished,
            "lair" => self
                .app
                .world()
                .resource::<AdventureBossState>()
                .pending
                .is_some(),
            "boss" => self
                .app
                .world()
                .resource::<SpawnDirector>()
                .boss_spawned
                .iter()
                .any(|spawned| *spawned),
            "dead" => !vitals.alive,
            "back" => vitals.alive,
            "broken" => session.gate_revive_remaining > 0.0,
            "finished" => session.finished,
            _ => panic!("until {what}?\n{HELP}"),
        }
    }

    fn key(&mut self, code: KeyCode, state: ButtonState) {
        let window = offscreen::window(self.world());
        self.world().write_message(KeyboardInput {
            key_code: code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state,
            text: None,
            repeat: false,
            window,
        });
    }

    fn go(&mut self, goal: Vec2, mut left: f32) {
        let arrows = [
            (KeyCode::ArrowUp, Vec2::Y),
            (KeyCode::ArrowDown, Vec2::NEG_Y),
            (KeyCode::ArrowRight, Vec2::X),
            (KeyCode::ArrowLeft, Vec2::NEG_X),
        ];
        let mut held = [false; 4];
        loop {
            let world = self.app.world_mut();
            let mut heroes = world.query_filtered::<&GlobalTransform, With<Hero>>();
            let here = heroes.single(world).expect("a hero").translation();
            let mut cameras = world.query_filtered::<&GlobalTransform, With<BattleCamera>>();
            let camera = *cameras.single(world).expect("a camera");
            let way = Vec3::new(goal.x - here.x, 0.0, goal.y - here.z);
            left -= STEP;
            let there = way.length() < 0.25 || left <= 0.0;
            // the arrows mean directions of the picture
            let right = camera.right().with_y(0.0).normalize();
            let up = camera.forward().with_y(0.0).normalize();
            let way = Vec2::new(way.dot(right), way.dot(up)).normalize_or_zero();
            for (held, (code, along)) in held.iter_mut().zip(arrows) {
                let wanted = !there && way.dot(along) > 0.38;
                if wanted != *held {
                    *held = wanted;
                    self.key(
                        code,
                        if wanted {
                            ButtonState::Pressed
                        } else {
                            ButtonState::Released
                        },
                    );
                }
            }
            self.step();
            if there {
                break;
            }
        }
    }

    /// Pixels of the window, or the middle of the button that is called or labelled so.
    fn place(&mut self, what: &str) -> Vec2 {
        if let Some((x, y)) = what.split_once(',')
            && let (Ok(x), Ok(y)) = (x.trim().parse(), y.trim().parse())
        {
            return Vec2::new(x, y);
        }
        let ratio = self.ratio;
        let world = self.world();
        let mut texts = world.query::<(Entity, &Text)>();
        let labels: Vec<_> = texts
            .iter(world)
            .filter(|(_, text)| text.0.contains(what))
            .map(|(entity, _)| entity)
            .collect();
        let buttons = world.query_filtered::<(
            Entity,
            Option<&Name>,
            &ComputedNode,
            &UiGlobalTransform,
            &InheritedVisibility,
        ), With<Interaction>>();
        let named = |entity: Entity, name: Option<&Name>| {
            name.is_some_and(|name| name.as_str().contains(what))
                || labels.iter().any(|label| {
                    let mut at = Some(*label);
                    while let Some(node) = at {
                        if node == entity {
                            return true;
                        }
                        at = world.get::<ChildOf>(node).map(ChildOf::parent);
                    }
                    false
                })
        };
        // of several the one with just this name, else the smallest: a panel around a button may be one itself
        let other = |name: Option<&Name>| name.is_none_or(|name| name.as_str() != what);
        buttons
            .iter_manual(world)
            .filter(|(entity, name, node, _, seen)| {
                seen.get() && node.size().min_element() > 1.0 && named(*entity, *name)
            })
            .min_by(|a, b| {
                let size = |node: &ComputedNode| node.size().element_product();
                other(a.1)
                    .cmp(&other(b.1))
                    .then(size(a.2).total_cmp(&size(b.2)))
            })
            .map(|(_, _, _, place, _)| place.translation / ratio)
            .unwrap_or_else(|| panic!("no button '{what}'"))
    }

    fn point(&mut self, at: Option<Vec2>) {
        let world = self.world();
        let window = offscreen::window(world);
        if let Some(mut window) = world.get_mut::<Window>(window) {
            window.set_cursor_position(at);
        }
        let at = at.map(|at| at * self.ratio);
        self.world().resource_mut::<Pointer>().at = at;
    }

    fn finger(&mut self, at: Vec2, phase: TouchPhase) {
        let window = offscreen::window(self.world());
        self.world().write_message(TouchInput {
            phase,
            position: at,
            window,
            force: None,
            id: 1,
        });
    }

    fn drag(&mut self, from: Vec2, to: Vec2, seconds: f32) {
        self.point(Some(from));
        if !self.touch {
            self.step();
        }
        let window = offscreen::window(self.world());
        let button = |state| MouseButtonInput {
            button: MouseButton::Left,
            state,
            window,
        };
        if self.touch {
            self.finger(from, TouchPhase::Started);
        } else {
            self.world().write_message(button(ButtonState::Pressed));
        }
        {
            let mut pointer = self.world().resource_mut::<Pointer>();
            (pointer.down, pointer.pressed) = (true, true);
        }
        let steps = (seconds / STEP).round().max(2.0) as u32;
        for step in 1..=steps {
            self.step();
            let at = from.lerp(to, step as f32 / steps as f32);
            self.point(Some(at));
            if self.touch && from != to {
                self.finger(at, TouchPhase::Moved);
            }
        }
        if self.touch {
            self.finger(to, TouchPhase::Ended);
        } else {
            self.world().write_message(button(ButtonState::Released));
        }
        self.world().resource_mut::<Pointer>().down = false;
        if self.touch {
            self.point(None);
        }
        self.wait(STEP * 2.0);
    }

    fn set(&mut self, what: &str, value: f32) {
        let world = self.world();
        if what == "hp" {
            let mut vitals = world.resource_mut::<HeroVitals>();
            vitals.health = vitals.max_health * value;
            return;
        }
        if what == "horde" {
            world.resource_mut::<SpawnDirector>().enabled = value > 0.0;
            return;
        }
        let mut session = world.resource_mut::<GameSession>();
        let whole = value as u32;
        match what {
            "time" => session.elapsed = value,
            "level" => {
                session.level = whole;
                session.xp = 0;
                session.xp_next = 60 + 18 * (whole - 1);
            }
            "xp" => session.xp = whole,
            "gold" => session.gold = whole,
            "wood" => session.wood = whole,
            "points" => session.skill_points = whole,
            "kills" => (session.kills, session.total_kills) = (whole, whole),
            "gate" => session.core_hp = session.core_max_hp * value,
            _ => panic!("set {what}?\n{HELP}"),
        }
    }

    fn say(&mut self) {
        let world = self.world();
        let foes = world.query::<&Enemy>().iter(world).count();
        let session = world.resource::<GameSession>();
        let vitals = world.resource::<HeroVitals>();
        println!(
            "{:.1} s  wave {}  gate {:.0}/{:.0}  hero {:.0}/{:.0} deaths {}  level {}  gold {} wood {}  kills {}  foes {foes}  {}",
            session.elapsed,
            session.wave,
            session.core_hp,
            session.core_max_hp,
            vitals.health,
            vitals.max_health,
            vitals.deaths,
            session.level,
            session.gold,
            session.wood,
            session.total_kills,
            match (session.finished, session.victory, session.paused) {
                (true, true, _) => "won",
                (true, false, _) => "lost",
                (_, _, true) => "paused",
                _ => "",
            },
        );
    }

    fn measure(&mut self, seconds: f32) {
        offscreen::measure(&mut self.app, (seconds / STEP) as usize);
        let world = self.app.world_mut();
        let foes = world.query::<&Enemy>().iter(world).count();
        let flying = world.resource::<Fx>().count();
        println!("{foes} foes, {flying} motes and chips");
    }

    fn perform(&mut self, step: &str) {
        let words: Vec<&str> = step.split_whitespace().collect();
        let number = |at: usize, otherwise: f32| {
            words.get(at).map_or(otherwise, |word| {
                word.parse()
                    .unwrap_or_else(|_| panic!("'{step}': a number, please"))
            })
        };
        let rest = step.split_once(' ').map_or("", |(_, rest)| rest.trim());
        match words[0] {
            "wait" => self.wait(number(1, 1.0)),
            "skip" => self.skip(number(1, 1.0)),
            "until" => self.until(rest),
            "shot" => {
                let file = self.output.join(format!("{rest}.png"));
                offscreen::save(self.app.world_mut(), &self.picture, file);
                self.step();
            }
            "film" => self.film = Some((words[1].to_owned(), number(2, 2.0) as u32, 0)),
            "cut" => self.film = None,
            "key" => {
                let code = KEYS
                    .iter()
                    .find(|(name, _)| *name == words[1])
                    .unwrap_or_else(|| panic!("key {}?", words[1]))
                    .1;
                self.key(code, ButtonState::Pressed);
                self.wait(number(2, STEP * 2.0));
                self.key(code, ButtonState::Released);
                self.step();
            }
            "go" => self.go(Vec2::new(number(1, 0.0), number(2, 0.0)), number(3, 8.0)),
            "point" => {
                let at = self.place(rest);
                self.point(Some(at));
                self.wait(STEP * 2.0);
            }
            "away" => {
                self.point(None);
                self.wait(STEP * 2.0);
            }
            "press" => {
                // a last word that is a number is how long it is held
                let (what, seconds) = match rest.rsplit_once(' ') {
                    Some((what, seconds)) if !what.ends_with(',') => seconds
                        .parse()
                        .map_or((rest, 0.05), |seconds: f32| (what, seconds)),
                    _ => (rest, 0.05),
                };
                let at = self.place(what);
                self.drag(at, at, seconds);
            }
            "drag" => {
                let (from, to) = (self.place(words[1]), self.place(words[2]));
                self.drag(from, to, number(3, 0.5));
            }
            "set" => self.set(words[1], number(2, 0.0)),
            "skill" => {
                let (skill, rank) = (number(1, 0.0) as usize, number(2, 1.0) as u8);
                assert!(skill < SkillId::COUNT, "there is no skill {skill}");
                self.world().resource_mut::<PlayerBuild>().skills[skill] = rank;
            }
            "bond" => {
                let family = BondId::ALL[number(1, 0.0) as usize];
                let mut build = self.world().resource_mut::<PlayerBuild>();
                for card in family.definition().members {
                    build.owned_bond_cards[card.index()] = true;
                }
            }
            "win" => {
                let mut session = self.world().resource_mut::<GameSession>();
                (session.finished, session.victory, session.paused) = (true, true, true);
            }
            "lose" => {
                let mut vitals = self.world().resource_mut::<HeroVitals>();
                vitals.deaths = 2;
                vitals.health = 0.0;
            }
            "say" => self.say(),
            "measure" => self.measure(number(1, 5.0)),
            "sound" => {
                self.world().resource_mut::<AudioRecorder>().running = true;
                self.sound = Some(rest.to_owned());
            }
            _ => panic!("'{step}'?\n{HELP}"),
        }
    }

    fn save_sounds(&mut self) {
        let Some(name) = self.sound.take() else {
            return;
        };
        let recorder = self.app.world().resource::<AudioRecorder>();
        let file = |part: &str| self.output.join(format!("{name}{part}"));
        save_sound(file(".wav"), &recorder.mix);
        for (bus, sound) in recorder.buses() {
            save_sound(file(&format!(".{bus}.wav")), sound);
        }
        let cues: String = recorder
            .cues()
            .map(|(at, cue)| format!("{at:.3}\t{cue}\n"))
            .collect();
        std::fs::write(file(".tsv"), cues).expect("write the list of cues");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [output, script] = args.as_slice() else {
        println!("{HELP}");
        return;
    };
    let output = PathBuf::from(output);
    std::fs::create_dir_all(&output).expect("create the output directory");

    let (mut size, mut ratio) = (Vec2::new(1280.0, 720.0), None);
    let (mut seed, mut language, mut hero, mut chapter) = (1, GameLanguage::English, None, 0);
    let (mut auto, mut touch, mut menu, mut lessons) = (false, false, false, false);
    let mut steps = Vec::new();
    for step in script
        .split(';')
        .map(str::trim)
        .filter(|step| !step.is_empty())
    {
        let (word, value) = step.split_once(' ').unwrap_or((step, ""));
        match word {
            "size" => {
                let (x, y) = value.split_once('x').expect("size WIDTHxHEIGHT");
                size = Vec2::new(x.parse().expect("width"), y.parse().expect("height"));
            }
            "ratio" => ratio = Some(value.parse().expect("a ratio")),
            "seed" => seed = parse_run_seed(value).expect("a seed"),
            "lang" => language = GameLanguage::parse(value).expect("en or zh"),
            "hero" => {
                let index = HEROES.iter().position(|hero| hero.id == value);
                hero = Some(HeroKind::ALL[index.expect("a hero")]);
            }
            "chapter" => chapter = value.parse().expect("a chapter"),
            "auto" => auto = true,
            "touch" => touch = true,
            "menu" => menu = true,
            "lessons" => lessons = true,
            _ => steps.push(step),
        }
    }

    let ratio = ratio.unwrap_or(if touch { 2.0 } else { 1.0 });
    let size = (size * ratio).as_uvec2();

    let mut app = App::new();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .insert_resource(RunSeed(seed))
        .insert_resource(RunRng::from_seed(seed))
        .init_resource::<Pointer>()
        .insert_resource(if touch {
            ControlScheme::Touch
        } else {
            ControlScheme::Keyboard
        })
        .init_resource::<AudioRecorder>()
        .add_plugins(offscreen::plugins(Some(
            WindowResolution::new(size.x, size.y).with_scale_factor_override(ratio),
        )))
        .add_plugins((GamePlugin, AssetReadinessPlugin, OnboardingPlugin))
        .add_systems(
            PreUpdate,
            point.in_set(UiSystems::Focus).after(ui_focus_system),
        );
    app.world_mut()
        .schedule_scope(PreUpdate, |world, schedule| {
            schedule
                .remove_systems_in_set(
                    ui_focus_system,
                    world,
                    bevy::ecs::schedule::ScheduleCleanupPolicy::RemoveSystemsOnly,
                )
                .expect("the engine looks for the cursor");
        });
    app.insert_resource(language);
    if auto {
        app.insert_resource(Pilot::new(seed, true))
            .add_plugins(pilot::plugin);
    }
    {
        let world = app.world_mut();
        let mut progress = world.resource_mut::<CampaignProgress>();
        progress.unlocked = progress.unlocked.max(chapter as u8 + 1);
        world.resource_mut::<OnboardingState>().known = if lessons { 0 } else { u8::MAX };
    }
    let picture = offscreen::picture(&mut app, size, ratio);
    app.insert_resource(CaptureTarget(picture.clone()));
    app.finish();
    app.cleanup();

    let mut show = Show {
        app,
        picture,
        output,
        touch,
        ratio,
        frame: 0,
        film: None,
        sound: None,
    };
    let started = Instant::now();
    loop {
        offscreen::draw(&mut show.app);
        let gate = show.app.world().resource::<AssetReadiness>();
        if gate.ready {
            break;
        }
        assert!(
            started.elapsed().as_secs() < 90,
            "files are missing: {} of {} loaded, {} failed",
            gate.loaded,
            gate.total,
            gate.failed
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    show.app
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            STEP,
        )));
    if !menu {
        let world = show.world();
        world.resource_mut::<CampaignMenu>().0 = false;
        world.resource_mut::<RunRequest>().0 = Some(chapter);
        show.wait(STEP * 3.0);
        if let Some(kind) = hero {
            lead_with(show.world(), kind);
        }
        show.wait(STEP * 3.0);
    }
    for step in steps {
        show.perform(step);
    }
    show.save_sounds();
    // the last pictures are still on their way
    show.film = None;
    show.wait(STEP * 8.0);
}
