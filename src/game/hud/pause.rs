//! Pause and speed.
use super::super::{ControllerInput, hero::HeroState};
use super::*;
use bevy::{time::Virtual, window::PrimaryWindow};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<BattleSpeed>()
        .init_resource::<PauseWish>()
        .add_systems(
            PreUpdate,
            ask.after(kit::Taps).before(super::super::SettingsInputSet),
        )
        .add_systems(Update, speed);
}

/// How much faster than life the battle runs.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct BattleSpeed(usize);

impl BattleSpeed {
    const TIMES: [u8; 3] = [1, 2, 4];

    pub(crate) fn times(self) -> u8 {
        Self::TIMES[self.0]
    }

    fn turn(&mut self, forward: bool) {
        let count = Self::TIMES.len();
        self.0 = (self.0 + if forward { 1 } else { count - 1 }) % count;
    }
}

#[derive(Component)]
pub(super) struct SpeedButton;
#[derive(Component)]
pub(super) struct PauseButton;

/// Somebody wants the battle to stand still: the settings page opens and holds it, as soon as there is a battle.
#[derive(Resource, Default)]
pub(crate) struct PauseWish(pub(crate) bool);

fn ask(
    keyboard: Res<ButtonInput<KeyCode>>,
    controller: Option<Res<ControllerInput>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    buttons: Query<&Tap, With<PauseButton>>,
    session: Res<GameSession>,
    draft: Res<DraftState>,
    heroes: Res<HeroState>,
    mut wish: ResMut<PauseWish>,
    mut looked: Local<bool>,
) {
    let looks = windows.single().is_ok_and(|window| window.focused);
    let turned_away = *looked && !looks;
    *looked = looks;
    // cards and commanders hold the battle and know no way out of it; every other page has its own
    let choosing = draft.root.is_some() || heroes.offered().is_some();
    wish.0 |= (!session.paused || choosing)
        && !session.finished
        && (turned_away
            || keyboard.any_just_pressed([KeyCode::KeyP, KeyCode::Escape])
            || controller.is_some_and(|input| input.pause)
            || buttons.iter().any(|tap| tap.0));
}

fn speed(
    keyboard: Res<ButtonInput<KeyCode>>,
    controller: Option<Res<ControllerInput>>,
    buttons: Query<&Tap, With<SpeedButton>>,
    mut speed: ResMut<BattleSpeed>,
    mut time: ResMut<Time<Virtual>>,
) {
    let by_pad = controller.map_or(0, |input| input.speed);
    if keyboard.just_pressed(KeyCode::KeyT) || buttons.iter().any(|tap| tap.0) || by_pad > 0 {
        speed.turn(true);
    } else if by_pad < 0 {
        speed.turn(false);
    }
    if speed.is_changed() {
        time.set_relative_speed(f32::from(speed.times()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speed_goes_round() {
        let mut speed = BattleSpeed::default();
        let mut seen = vec![speed.times()];
        for _ in 0..3 {
            speed.turn(true);
            seen.push(speed.times());
        }
        assert_eq!(seen, [1, 2, 4, 1]);
        speed.turn(false);
        assert_eq!(speed.times(), 4);
    }

    #[test]
    fn a_page_with_a_way_out_of_its_own_is_not_paused() {
        let mut app = App::new();
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Escape);
        app.insert_resource(keys)
            .init_resource::<GameSession>()
            .init_resource::<DraftState>()
            .init_resource::<HeroState>()
            .init_resource::<PauseWish>()
            .add_systems(Update, ask);
        let wished = |app: &mut App| {
            app.insert_resource(PauseWish(false));
            app.update();
            app.world().resource::<PauseWish>().0
        };
        assert!(wished(&mut app));
        app.world_mut().resource_mut::<GameSession>().paused = true;
        assert!(!wished(&mut app));
        app.world_mut().resource_mut::<DraftState>().root = Some(Entity::PLACEHOLDER);
        assert!(wished(&mut app));
    }
}
