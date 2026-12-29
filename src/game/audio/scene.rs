//! Which music it is, and the air of which place.
use super::*;
use crate::game::{BossEnemy, CampaignMenu, CampaignRun, Needed};

/// Decibels at which the air of a place is played; its file is at -20 LUFS.
pub(super) const AIR: f32 = -13.0;
/// So many enemies are a fight, and so few are none.
const MANY: usize = 5;
const FEW: usize = 1;
/// Seconds of peace after which the music believes in it.
const PEACE: f32 = 5.0;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Needed>()
        .add_systems(Last, (choose_music, find_place).in_set(Listen));
}

fn choose_music(
    menu: Option<Res<CampaignMenu>>,
    session: Res<GameSession>,
    real: Res<Time<Real>>,
    enemies: Query<(), With<Enemy>>,
    bosses: Query<(), (With<BossEnemy>, With<Enemy>)>,
    mut sounds: ResMut<Sounds>,
    mut peace: Local<f32>,
) {
    let foes = enemies.iter().count();
    *peace = if foes > FEW {
        0.0
    } else {
        *peace + real.delta_secs()
    };
    let mood = if menu.is_some_and(|menu| menu.0) {
        Mood::Menu
    } else if session.finished {
        if session.victory {
            Mood::Victory
        } else {
            Mood::Defeat
        }
    } else if !bosses.is_empty() || session.save_active {
        Mood::Boss
    } else if foes >= MANY || sounds.mood == Some(Mood::Fight) && *peace < PEACE {
        Mood::Fight
    } else if sounds.mood == Some(Mood::Boss) && *peace < PEACE {
        // the last of a horde are still there
        Mood::Fight
    } else {
        Mood::Calm
    };
    sounds.mood = Some(mood);
}

/// Only the place of this expedition is fetched, when it begins.
fn find_place(
    run: Option<Res<CampaignRun>>,
    menu: Option<Res<CampaignMenu>>,
    server: Res<AssetServer>,
    mut needed: ResMut<Needed>,
    mut sounds: ResMut<Sounds>,
) {
    let Some(run) = run.filter(|_| menu.is_none_or(|menu| !menu.0)) else {
        return;
    };
    let stage = run.stage % PLACES.len();
    let Some(shelf) = &mut sounds.bypass_change_detection().shelf else {
        return;
    };
    if shelf
        .place
        .as_ref()
        .is_some_and(|(place, _)| *place == stage)
    {
        return;
    }
    let file: Handle<Clip> = server.load(format!("audio/places/{}.ogg", PLACES[stage]));
    needed
        .0
        .insert("the air of the place", vec![file.clone().untyped()]);
    shelf.place = Some((stage, file));
}
