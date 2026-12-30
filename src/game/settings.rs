//! The page that holds the battle: back into it, how to play, sound, language, the window, and the
//! way out. In the menu the same page is called settings.
#[cfg(not(target_arch = "wasm32"))]
mod window;

use super::{
    AudioPreferences, AudioSaveStatus, ControlScheme, GameLanguage, GameSession, OnboardingState,
    campaign_ui::CampaignMenu,
    hud::PauseWish,
    kit::{self, Frame, Gauge, Hint, Press, Shape, Tap, words},
    run_record::RunRecord,
};
use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    ui::{RelativeCursorPosition, UiSystems},
};

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SettingsInputSet;

/// Opens the page.
#[derive(Component)]
struct Open;

/// The cogwheel in the corner of a screen.
pub(super) fn medal(parent: &mut ChildSpawnerCommands, language: GameLanguage, size: f32) {
    kit::medal(
        parent,
        size,
        "settings",
        (
            Press::Round,
            Open,
            Hint::new(
                language.pick("Settings", "设置"),
                language.pick(
                    "Sound, language, display and how to play.",
                    "声音、语言、显示与玩法说明。",
                ),
            ),
            Name::new("Settings open"),
        ),
    );
}

/// Where somebody goes who leaves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    Chapters,
    #[cfg(not(target_arch = "wasm32"))]
    Desktop,
}

#[derive(Resource, Default)]
pub(crate) struct SettingsState {
    pub(crate) open: bool,
    held_before: bool,
    language_unsaved: bool,
    /// asked whether he really wants to leave
    asked: Option<Way>,
    /// he does
    leaves: Option<Way>,
}

impl SettingsState {
    fn begin(&mut self, session: &mut GameSession) {
        *self = Self {
            open: true,
            held_before: session.paused,
            ..default()
        };
        session.paused = true;
    }

    fn finish(&mut self, session: &mut GameSession) {
        self.open = false;
        session.paused = self.held_before;
    }
}

/// What the buttons of the page do.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Do {
    Back,
    Guide,
    #[cfg(target_arch = "wasm32")]
    Downloads,
    Leave(Way),
    Stay,
    Go,
    Sound(bool),
    Louder(Channel, i16),
    Speak(GameLanguage),
    #[cfg(not(target_arch = "wasm32"))]
    Fill(bool),
}

/// The gauges that say how loud something is; they can be pulled.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Channel {
    Music,
    Effects,
}

impl Channel {
    fn of(self, audio: &mut AudioPreferences) -> &mut u8 {
        match self {
            Self::Music => &mut audio.music,
            Self::Effects => &mut audio.effects,
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(window::plugin);
    app.init_resource::<SettingsState>()
        .init_resource::<AudioPreferences>()
        .init_resource::<CampaignMenu>()
        .add_systems(
            PreUpdate,
            (input, pull)
                .chain()
                .after(UiSystems::Focus)
                .after(kit::Taps)
                .in_set(SettingsInputSet),
        )
        .add_systems(Update, leave)
        .add_systems(PostUpdate, (lay, show).chain().before(kit::Look));
}

pub(crate) fn reset_run(world: &mut World) {
    world.insert_resource(SettingsState::default());
}

#[expect(clippy::too_many_arguments, reason = "the page changes all of this")]
fn input(
    mut keyboard: ResMut<ButtonInput<KeyCode>>,
    opens: Query<&Tap, With<Open>>,
    buttons: Query<(&Tap, &Do)>,
    menu: Res<CampaignMenu>,
    readiness: Option<Res<super::AssetReadiness>>,
    mut wish: Option<ResMut<PauseWish>>,
    mut state: ResMut<SettingsState>,
    mut guide: Option<ResMut<OnboardingState>>,
    mut session: ResMut<GameSession>,
    mut language: ResMut<GameLanguage>,
    mut audio: ResMut<AudioPreferences>,
    #[cfg(not(target_arch = "wasm32"))] mut fullscreen: Option<ResMut<window::Fullscreen>>,
) {
    #[cfg(target_arch = "wasm32")]
    if super::demand_assets::downloads_open() {
        keyboard.clear();
        return;
    }
    // the guide lies over this page and leads back to it
    if guide.as_ref().is_some_and(|guide| guide.guide) {
        return;
    }
    // while the files of the gate come in, nothing stands there that could be paused
    if readiness.is_some_and(|gate| !gate.ready) && !menu.0 {
        return;
    }
    let wished = wish
        .as_deref_mut()
        .is_some_and(|wish| std::mem::take(&mut wish.0));
    if !state.open {
        if wished || opens.iter().any(|tap| tap.0) {
            state.begin(&mut session);
            keyboard.clear();
        }
        return;
    }
    let back = keyboard.any_just_pressed([KeyCode::Escape, KeyCode::KeyP]);
    // the page takes every key, so that the one that closes it does not open the next one
    keyboard.clear();
    let tapped = buttons
        .iter()
        .find(|(tap, _)| tap.0)
        .map(|(_, button)| *button);
    let wanted = match (tapped, back, state.asked) {
        (Some(button), ..) => button,
        (None, true, Some(_)) => Do::Stay,
        (None, true, None) => Do::Back,
        _ => return,
    };
    match wanted {
        Do::Back => state.finish(&mut session),
        Do::Guide => {
            if let Some(guide) = &mut guide {
                guide.guide = true;
            }
        }
        #[cfg(target_arch = "wasm32")]
        Do::Downloads => super::demand_assets::open_downloads(),
        Do::Leave(way) => state.asked = Some(way),
        Do::Stay => state.asked = None,
        Do::Go => state.leaves = state.asked.take(),
        Do::Sound(on) => audio.muted = !on,
        Do::Louder(channel, step) => {
            let volume = channel.of(&mut audio);
            *volume = (i16::from(*volume) + step).clamp(0, 100) as u8;
        }
        Do::Speak(choice) => {
            *language = choice;
            let saved = crate::preferences::save_language(choice);
            if let Err(error) = &saved {
                warn!("The language is not saved: {error}");
            }
            state.language_unsaved = saved.is_err();
        }
        #[cfg(not(target_arch = "wasm32"))]
        Do::Fill(full) => {
            if let Some(fullscreen) = &mut fullscreen {
                fullscreen.0 = full;
            }
        }
    }
}

fn pull(
    state: Res<SettingsState>,
    gauges: Query<(&Channel, &Interaction, &RelativeCursorPosition)>,
    mut audio: ResMut<AudioPreferences>,
) {
    if !state.open {
        return;
    }
    for (channel, interaction, place) in &gauges {
        let (Interaction::Pressed, Some(place)) = (interaction, place.normalized) else {
            continue;
        };
        let wanted = (((place.x + 0.5) * 20.0).round() * 5.0).clamp(0.0, 100.0) as u8;
        if *channel.of(audio.bypass_change_detection()) != wanted {
            *channel.of(&mut audio) = wanted;
        }
    }
}

fn leave(world: &mut World) {
    match world.resource_mut::<SettingsState>().leaves.take() {
        Some(Way::Chapters) => super::campaign_ui::open_chapters(world),
        #[cfg(not(target_arch = "wasm32"))]
        Some(Way::Desktop) => {
            world.write_message(AppExit::Success);
        }
        None => {}
    }
}

#[derive(Component)]
struct Page;

/// What the page looks like depends on this.
#[derive(Clone, Copy, PartialEq)]
struct Face {
    asked: Option<Way>,
    battle: bool,
    /// the wave at which a battle goes on that is quit
    kept: Option<u32>,
    language: GameLanguage,
    shape: Shape,
    guide: bool,
    muted: bool,
    fullscreen: bool,
    unsaved: bool,
}

#[derive(SystemParam)]
struct Around<'w> {
    state: Res<'w, SettingsState>,
    language: Res<'w, GameLanguage>,
    shape: Res<'w, Shape>,
    scheme: Res<'w, ControlScheme>,
    session: Res<'w, GameSession>,
    menu: Res<'w, CampaignMenu>,
    audio: Res<'w, AudioPreferences>,
    audio_saved: Option<Res<'w, AudioSaveStatus>>,
    guide: Option<Res<'w, OnboardingState>>,
    record: Option<Res<'w, RunRecord>>,
    #[cfg(not(target_arch = "wasm32"))]
    fullscreen: Option<Res<'w, window::Fullscreen>>,
    #[cfg(not(target_arch = "wasm32"))]
    window_unsaved: Option<Res<'w, window::Unsaved>>,
}

impl Around<'_> {
    fn face(&self) -> Face {
        let unsaved =
            self.state.language_unsaved || self.audio_saved.as_ref().is_some_and(|s| s.failed);
        #[cfg(not(target_arch = "wasm32"))]
        let (fullscreen, unsaved) = (
            self.fullscreen.as_ref().is_some_and(|full| full.0),
            unsaved || self.window_unsaved.as_ref().is_some_and(|s| s.0),
        );
        #[cfg(target_arch = "wasm32")]
        let fullscreen = false;
        Face {
            asked: self.state.asked,
            battle: !self.menu.0 && !self.session.finished,
            kept: self.record.as_ref().and_then(|record| record.wave()),
            language: *self.language,
            shape: *self.shape,
            guide: self.guide.is_some(),
            muted: self.audio.muted,
            fullscreen,
            unsaved,
        }
    }
}

fn lay(
    mut commands: Commands,
    around: Around,
    pages: Query<Entity, With<Page>>,
    mut drawn: Local<Option<Face>>,
) {
    let reads = around.guide.as_ref().is_some_and(|guide| guide.guide);
    let face = (around.state.open && !reads).then(|| around.face());
    if *drawn == face && pages.is_empty() == face.is_none() {
        return;
    }
    *drawn = face;
    for page in &pages {
        commands.entity(page).despawn();
    }
    let Some(face) = face else { return };
    let keys = !around.scheme.touch();
    commands
        .spawn((Page, Name::new("Settings"), kit::veil(500)))
        .with_children(|page| match face.asked {
            Some(way) => leaving(page, face, way),
            None => everything(page, face, keys),
        });
}

fn everything(page: &mut ChildSpawnerCommands, face: Face, keys: bool) {
    let shape = face.shape;
    let pick = |en: &'static str, zh: &'static str| face.language.pick(en, zh);
    page.spawn((
        Frame::Panel,
        Node {
            width: shape.pick(px(500), px(780), percent(95)),
            align_items: AlignItems::Center,
            padding: Frame::Panel.room(shape.pick(23.0, 15.0, 11.0), shape.pick(15.0, 4.0, 13.0)),
            ..kit::column(shape.pick(16.0, 8.0, 18.0))
        },
    ))
    .with_children(|panel| {
        panel.spawn((
            kit::title(
                if face.battle {
                    pick("Paused", "战斗暂停")
                } else {
                    pick("Settings", "设置")
                },
                shape.pick(32.0, 24.0, 30.0),
                kit::GOLD,
            ),
            Name::new("Settings heading"),
        ));
        panel.spawn((
            Frame::Divider,
            Node {
                width: px(shape.pick(320, 260, 280)),
                height: px(shape.pick(13, 9, 12)),
                ..default()
            },
            Pickable::IGNORE,
        ));
        let mut halves = panel.spawn(Node {
            width: percent(100),
            flex_direction: if shape == Shape::Low {
                FlexDirection::RowReverse
            } else {
                FlexDirection::Column
            },
            column_gap: px(30),
            row_gap: px(shape.pick(18, 0, 22)),
            ..default()
        });
        halves.with_children(|halves| {
            let half = || Node {
                flex_basis: if shape == Shape::Low { px(0) } else { auto() },
                flex_grow: 1.0,
                ..kit::column(shape.pick(10.0, 8.0, 12.0))
            };
            halves.spawn(half()).with_children(|ways| {
                let mut way = |press, label: &str, name: &str, what: Do| {
                    kit::button(
                        ways,
                        press,
                        label,
                        None,
                        Node {
                            width: percent(100),
                            ..default()
                        },
                        (what, Name::new(name.to_owned())),
                    );
                };
                if face.battle {
                    way(
                        Press::Gold,
                        &format!(
                            "{}{}",
                            pick("Back into battle", "返回战斗"),
                            if keys { "  (Esc)" } else { "" }
                        ),
                        "Settings back",
                        Do::Back,
                    );
                } else {
                    way(Press::Gold, pick("Back", "返回"), "Settings back", Do::Back);
                }
                if face.guide {
                    way(
                        Press::Plain,
                        pick("How to play", "玩法说明"),
                        "Settings guide",
                        Do::Guide,
                    );
                }
                #[cfg(target_arch = "wasm32")]
                way(
                    Press::Plain,
                    pick("Downloads and offline play", "下载与离线游玩"),
                    "Settings downloads",
                    Do::Downloads,
                );
                if face.battle {
                    way(
                        Press::Plain,
                        pick("Leave the expedition", "离开远征"),
                        "Settings chapters",
                        Do::Leave(Way::Chapters),
                    );
                }
                #[cfg(not(target_arch = "wasm32"))]
                way(
                    Press::Plain,
                    pick("Quit the game", "退出游戏"),
                    "Settings quit",
                    Do::Leave(Way::Desktop),
                );
            });
            halves.spawn(half()).with_children(|lines| {
                line(lines, pick("Sound", "声音"), |line| {
                    choice(line, pick("On", "开"), !face.muted, Do::Sound(true));
                    choice(line, pick("Off", "关"), face.muted, Do::Sound(false));
                });
                line(lines, pick("Music", "音乐"), |line| {
                    volume(line, Channel::Music, shape);
                });
                line(lines, pick("Effects", "音效"), |line| {
                    volume(line, Channel::Effects, shape);
                });
                line(lines, pick("Language", "语言"), |line| {
                    for language in GameLanguage::ALL {
                        choice(
                            line,
                            language.pick("English", "简体中文"),
                            language == face.language,
                            Do::Speak(language),
                        );
                    }
                });
                #[cfg(not(target_arch = "wasm32"))]
                line(lines, pick("Display", "显示"), |line| {
                    choice(
                        line,
                        pick("Window", "窗口"),
                        !face.fullscreen,
                        Do::Fill(false),
                    );
                    choice(
                        line,
                        pick("Full screen", "全屏"),
                        face.fullscreen,
                        Do::Fill(true),
                    );
                });
                if face.unsaved {
                    lines.spawn(words(
                        pick(
                            "This holds now but could not be saved on this device.",
                            "更改已生效，但无法保存到此设备。",
                        ),
                        14.0,
                        kit::RED,
                    ));
                }
            });
        });
    });
}

fn line(
    lines: &mut ChildSpawnerCommands,
    label: &str,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    lines
        .spawn(Node {
            width: percent(100),
            ..kit::row(10.0)
        })
        .with_children(|line| {
            line.spawn(Node {
                width: px(78),
                flex_shrink: 0.0,
                ..default()
            })
            .with_child(words(label, 17.0, kit::SOFT));
            line.spawn(Node {
                flex_grow: 1.0,
                ..kit::row(8.0)
            })
            .with_children(content);
        });
}

fn choice(line: &mut ChildSpawnerCommands, label: &str, chosen: bool, what: Do) {
    kit::button(
        line,
        if chosen { Press::Gold } else { Press::Plain },
        label,
        None,
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            padding: UiRect::axes(px(6), px(8)),
            ..default()
        },
        (what, Name::new(format!("{what:?}"))),
    );
}

fn volume(line: &mut ChildSpawnerCommands, channel: Channel, shape: Shape) {
    let step = |line: &mut ChildSpawnerCommands, sign: &str, step: i16| {
        kit::button(
            line,
            Press::Plain,
            sign,
            None,
            Node {
                width: px(46),
                padding: UiRect::axes(px(4), px(8)),
                ..default()
            },
            (
                Do::Louder(channel, step),
                Name::new(format!("{channel:?} {sign}")),
            ),
        );
    };
    step(line, "−", -10);
    let gauge = kit::gauge(
        line,
        Vec2::new(0.0, 24.0),
        Color::srgb(0.93, 0.66, 0.27),
        (
            channel,
            Interaction::default(),
            RelativeCursorPosition::default(),
            Name::new(format!("{channel:?} volume")),
        ),
    );
    line.commands().entity(gauge).insert(Node {
        flex_grow: 1.0,
        height: px(shape.pick(24, 22, 26)),
        border: UiRect::all(px(5)),
        ..default()
    });
    step(line, "+", 10);
}

/// The gauges follow what they stand for.
fn show(audio: Res<AudioPreferences>, mut gauges: Query<(&Channel, &mut Gauge)>) {
    for (channel, mut gauge) in &mut gauges {
        let volume = match channel {
            Channel::Music => audio.music,
            Channel::Effects => audio.effects,
        };
        let value = f32::from(volume) / 100.0;
        if gauge.value != value {
            gauge.value = value;
        }
    }
}

fn leaving(page: &mut ChildSpawnerCommands, face: Face, way: Way) {
    let language = face.language;
    let title = match way {
        Way::Chapters => language.pick("Leave the expedition?", "离开远征？"),
        #[cfg(not(target_arch = "wasm32"))]
        Way::Desktop => language.pick("Quit the game?", "退出游戏？"),
    };
    let text = match (way, face.kept) {
        #[cfg(not(target_arch = "wasm32"))]
        (Way::Desktop, Some(wave)) if face.battle && language.is_chinese() => {
            format!("这场战斗已经记下。下次打开游戏，可以从第 {wave} 波开始时继续。")
        }
        #[cfg(not(target_arch = "wasm32"))]
        (Way::Desktop, Some(wave)) if face.battle => {
            format!("This battle is written down. Next time it goes on at the start of wave {wave}.")
        }
        _ if face.battle => language
            .pick(
                "This expedition ends here. Skills, bonds and purses are lost; what the campaign has saved stays.",
                "本次远征将就此结束，技能、羁绊与资源全部失去；已保存的战役进度会保留。",
            )
            .to_owned(),
        _ => language
            .pick("What the campaign has saved stays.", "已保存的战役进度会保留。")
            .to_owned(),
    };
    question(
        page,
        face.shape,
        [title, &text],
        (
            language.pick("Stay", "留下"),
            (Do::Stay, Name::new("Settings stay")),
        ),
        (
            language.pick("Leave", "离开"),
            (Do::Go, Name::new("Settings go")),
        ),
    );
}

/// Asks before something is lost: one button leads back, the other goes on.
pub(super) fn question(
    page: &mut ChildSpawnerCommands,
    shape: Shape,
    [title, text]: [&str; 2],
    (back, stays): (&str, impl Bundle),
    (on, goes): (&str, impl Bundle),
) {
    page.spawn((
        Frame::Panel,
        Node {
            width: shape.pick(px(500), px(520), percent(92)),
            align_items: AlignItems::Center,
            padding: Frame::Panel.room(19.0, 15.0),
            ..kit::column(18.0)
        },
    ))
    .with_children(|panel| {
        panel.spawn(kit::title(title, 26.0, kit::GOLD));
        let cost = kit::prose(panel, text, 17.0, kit::PAPER);
        let centred = TextLayout::justify(Justify::Center);
        panel.commands().entity(cost).insert(centred);
        panel
            .spawn(Node {
                width: percent(100),
                ..kit::row(12.0)
            })
            .with_children(|row| {
                let half = || Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    ..default()
                };
                kit::button(row, Press::Gold, back, None, half(), (stays, kit::Back));
                kit::button(row, Press::Plain, on, None, half(), goes);
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_and_its_questions_fit_into_every_window() {
        let mut faults = Vec::new();
        for window in kit::bench::WINDOWS {
            for language in GameLanguage::ALL {
                let mut app = kit::bench::app(window, language);
                app.init_resource::<GameSession>()
                    .init_resource::<OnboardingState>()
                    .insert_resource(AudioPreferences {
                        music: 50,
                        effects: 95,
                        muted: false,
                    })
                    .insert_resource(AudioSaveStatus { failed: true })
                    .add_systems(PostUpdate, lay.before(kit::Look));
                for menu in [true, false] {
                    for asked in [None, Some(Way::Chapters), Some(Way::Desktop)] {
                        app.insert_resource(CampaignMenu(menu))
                            .insert_resource(SettingsState {
                                open: true,
                                asked,
                                ..default()
                            });
                        faults.extend(kit::bench::check(&mut app, "Settings"));
                    }
                }
            }
        }
        kit::bench::none(faults);
    }

    fn page() -> App {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<SettingsState>()
            .init_resource::<CampaignMenu>()
            .init_resource::<PauseWish>()
            .init_resource::<GameSession>()
            .insert_resource(GameLanguage::English)
            .insert_resource(AudioPreferences {
                music: 50,
                effects: 95,
                muted: false,
            })
            .add_message::<AppExit>()
            .add_systems(Update, (input, pull, leave).chain());
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }

    fn tap(app: &mut App, what: Do) {
        let button = app.world_mut().spawn((Tap(true), what)).id();
        app.update();
        app.world_mut().despawn(button);
    }

    fn wish(app: &mut App) {
        app.world_mut().resource_mut::<PauseWish>().0 = true;
        app.update();
    }

    fn held(app: &App) -> (bool, bool) {
        (
            app.world().resource::<SettingsState>().open,
            app.world().resource::<GameSession>().paused,
        )
    }

    #[test]
    fn the_battle_holds_while_the_page_is_open_and_goes_on_after_it() {
        let mut app = page();
        wish(&mut app);
        assert_eq!(held(&app), (true, true));
        press(&mut app, KeyCode::Escape);
        assert_eq!(held(&app), (false, false));
    }

    #[test]
    fn a_battle_that_stood_still_before_stands_still_afterwards() {
        let mut app = page();
        app.world_mut().resource_mut::<GameSession>().paused = true;
        let button = app.world_mut().spawn((Tap(true), Open)).id();
        app.update();
        app.world_mut().despawn(button);
        assert_eq!(held(&app), (true, true));
        tap(&mut app, Do::Back);
        assert_eq!(held(&app), (false, true));
    }

    #[test]
    fn the_guide_leads_back_to_this_page() {
        let mut app = page();
        app.init_resource::<OnboardingState>();
        wish(&mut app);
        tap(&mut app, Do::Guide);
        assert!(app.world().resource::<OnboardingState>().guide);
        press(&mut app, KeyCode::Escape);
        assert_eq!(held(&app), (true, true), "the key belongs to the guide");
        app.world_mut().resource_mut::<OnboardingState>().guide = false;
        app.update();
        assert_eq!(held(&app), (true, true));
        press(&mut app, KeyCode::Escape);
        assert_eq!(held(&app), (false, false));
    }

    #[test]
    fn no_key_gets_through_the_page() {
        let mut app = page();
        wish(&mut app);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyG);
        app.update();
        let keys = app.world().resource::<ButtonInput<KeyCode>>();
        assert!(!keys.just_pressed(KeyCode::KeyG));
    }

    #[test]
    fn nobody_leaves_without_being_asked() {
        let mut app = page();
        wish(&mut app);
        tap(&mut app, Do::Leave(Way::Desktop));
        assert_eq!(app.world().resource::<Messages<AppExit>>().len(), 0);
        press(&mut app, KeyCode::Escape);
        assert_eq!(held(&app), (true, true), "back to the page, not out of it");
        tap(&mut app, Do::Go);
        assert_eq!(app.world().resource::<Messages<AppExit>>().len(), 0);
        tap(&mut app, Do::Leave(Way::Desktop));
        tap(&mut app, Do::Go);
        assert_eq!(app.world().resource::<Messages<AppExit>>().len(), 1);
    }

    #[test]
    fn music_and_effects_are_set_apart_and_stay_in_bounds() {
        let mut app = page();
        wish(&mut app);
        tap(&mut app, Do::Louder(Channel::Effects, 10));
        tap(&mut app, Do::Louder(Channel::Music, -10));
        tap(&mut app, Do::Sound(false));
        let audio = app.world().resource::<AudioPreferences>();
        assert_eq!((audio.music, audio.effects, audio.muted), (40, 100, true));
        app.world_mut().spawn((
            Channel::Music,
            Interaction::Pressed,
            RelativeCursorPosition {
                cursor_over: true,
                normalized: Some(Vec2::new(0.24, 0.0)),
            },
        ));
        app.update();
        let audio = app.world().resource::<AudioPreferences>();
        assert_eq!((audio.music, audio.effects), (75, 100));
    }
}
