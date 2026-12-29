//! Listens to pages and rewards: buttons, cards, coins, bonds, what is forged and won.
use super::*;
use crate::game::{
    BondId, CraftingState, DraftRoot, DraftState, GoldChallengeState, HeroFusion, PlayerBuild,
    TrialState,
    fx::Fx,
    kit::{Asleep, Press, Tap, Taps},
};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Before>()
        // a pressed button may be gone at the end of the frame
        .add_systems(PreUpdate, buttons.after(Taps))
        .add_systems(Last, (pages, loot, growth).chain().in_set(Listen));
}

/// How things stood a frame ago.
#[derive(Resource, Default)]
pub(super) struct Before {
    still: bool,
    cards: bool,
    wood: u32,
    known: bool,
    bonds: usize,
    heroes: usize,
    pieces: u32,
    won: u32,
}

pub(super) fn reset_run(world: &mut World) {
    world.insert_resource(Before::default());
}

pub(super) fn buttons(
    taps: Query<(&Press, &Tap), Changed<Tap>>,
    refused: Query<&Interaction, (With<Press>, With<Asleep>, Changed<Interaction>)>,
    mut sounds: ResMut<Sounds>,
) {
    for (press, _) in taps.iter().filter(|(_, tap)| tap.0) {
        sounds.play(match press {
            Press::Gold => Cue::TapGold,
            _ => Cue::Tap,
        });
    }
    if refused.iter().any(|touch| *touch == Interaction::Pressed) {
        sounds.play(Cue::Deny);
    }
}

/// Seconds between two cards that are dealt.
const NEXT_CARD: f32 = 0.085;

fn pages(
    session: Res<GameSession>,
    fresh: Query<(), Added<DraftRoot>>,
    draft: Res<DraftState>,
    mut before: ResMut<Before>,
    mut sounds: ResMut<Sounds>,
) {
    let (still, cards) = (session.still(), draft.root.is_some());
    if !fresh.is_empty() {
        for card in 0..draft.choices.len().min(5) {
            sounds.play(Cue::Deal).from(card as f32 * NEXT_CARD);
        }
    } else if still && !before.still && !cards {
        sounds.play(Cue::Open);
    } else if !still && before.still && !before.cards {
        sounds.play(Cue::Close);
    }
    (before.still, before.cards) = (still, cards);
}

fn loot(
    session: Res<GameSession>,
    fx: Res<Fx>,
    mut before: ResMut<Before>,
    mut sounds: ResMut<Sounds>,
) {
    if fx.caught > 0 {
        let many = (fx.caught as f32).log2().min(3.0);
        sounds.play(Cue::Coin).at(fx.hero).gain(many * 1.2);
    }
    if session.wood > before.wood && before.known {
        sounds.play(Cue::Wood).at(fx.hero);
    }
    before.wood = session.wood;
}

fn growth(
    build: Res<PlayerBuild>,
    fusion: Res<HeroFusion>,
    forge: Res<CraftingState>,
    tower: Res<TrialState>,
    treasure: Res<GoldChallengeState>,
    mut before: ResMut<Before>,
    mut sounds: ResMut<Sounds>,
) {
    let bonds = BondId::ALL
        .into_iter()
        .filter(|bond| build.bond_complete(*bond))
        .count();
    let heroes = fusion.count();
    let pieces = forge.made();
    let won = u32::from(tower.level) + u32::from(treasure.level);
    if before.known {
        for (more, cue) in [
            (bonds > before.bonds, Cue::Bond),
            (heroes > before.heroes, Cue::Recruit),
            (pieces > before.pieces, Cue::Forge),
            (won > before.won, Cue::Done),
        ] {
            if more {
                sounds.play(cue);
            }
        }
    }
    before.known = true;
    (before.bonds, before.heroes, before.pieces, before.won) = (bonds, heroes, pieces, won);
}
