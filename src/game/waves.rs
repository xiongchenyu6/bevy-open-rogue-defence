//! Who comes up the road in each of the 25 minutes, and how strong they are.
use super::CHAPTER_COUNT;

#[derive(Clone, Copy, Debug)]
pub struct WaveDef {
    pub count: u16,
    /// Times the health of the catalog.
    pub health: f32,
    /// Times the damage of the catalog, for everybody who strikes the commander in this minute.
    pub might: f32,
    /// `(enemy catalog index, integer weight)` pairs.
    pub mix: &'static [(usize, u8)],
}

const W01: &[(usize, u8)] = &[(0, 100)];
const W02: &[(usize, u8)] = &[(0, 70), (1, 30)];
const W03: &[(usize, u8)] = &[(0, 55), (1, 25), (3, 20)];
const W04: &[(usize, u8)] = &[(0, 45), (1, 30), (4, 25)];
const W05: &[(usize, u8)] = &[(0, 60), (2, 25), (3, 15)];
const W06: &[(usize, u8)] = &[(0, 40), (1, 35), (3, 25)];
const W07: &[(usize, u8)] = &[(0, 35), (4, 35), (2, 20), (5, 10)];
const W08: &[(usize, u8)] = &[(1, 40), (0, 25), (3, 20), (8, 15)];
const W09: &[(usize, u8)] = &[(0, 35), (3, 25), (2, 25), (5, 15)];
const W10: &[(usize, u8)] = &[(0, 35), (3, 30), (2, 25), (6, 10)];
const W11: &[(usize, u8)] = &[(0, 25), (1, 25), (7, 20), (3, 20), (4, 10)];
const W12: &[(usize, u8)] = &[(1, 30), (9, 20), (0, 20), (3, 15), (8, 15)];
const W13: &[(usize, u8)] = &[(0, 25), (2, 20), (7, 20), (4, 20), (5, 15)];
const W14: &[(usize, u8)] = &[(0, 30), (3, 25), (9, 20), (8, 15), (6, 10)];
const W15: &[(usize, u8)] = &[(2, 25), (0, 25), (4, 20), (6, 15), (10, 15)];
const W16: &[(usize, u8)] = &[(1, 25), (7, 20), (9, 20), (3, 20), (5, 15)];
const W17: &[(usize, u8)] = &[(4, 25), (2, 20), (0, 20), (3, 20), (8, 15)];
const W18: &[(usize, u8)] = &[(7, 20), (9, 20), (0, 20), (3, 15), (10, 15), (6, 10)];
const W19: &[(usize, u8)] = &[(0, 20), (2, 20), (4, 20), (5, 15), (8, 15), (11, 10)];
const W20: &[(usize, u8)] = &[(0, 20), (1, 20), (2, 20), (6, 15), (10, 15), (11, 10)];
const W21: &[(usize, u8)] = &[(7, 20), (4, 20), (3, 20), (10, 15), (0, 15), (9, 10)];
const W22: &[(usize, u8)] = &[(2, 20), (3, 20), (0, 15), (5, 15), (8, 15), (6, 15)];
const W23: &[(usize, u8)] = &[(4, 20), (9, 20), (0, 15), (7, 15), (10, 15), (11, 15)];
const W24: &[(usize, u8)] = &[(2, 20), (1, 20), (6, 15), (11, 15), (5, 15), (8, 15)];
const W25: &[(usize, u8)] = &[(0, 25), (6, 15), (11, 15), (10, 15), (9, 15), (7, 15)];

/// The curves follow what a commander of that minute can deal and bear (docs/combat-balance.md).
#[rustfmt::skip]
pub const WAVES: [WaveDef; 25] = [
    WaveDef { count: 18, health: 2.2, might: 3.0, mix: W01 },
    WaveDef { count: 24, health: 4.0, might: 4.5, mix: W02 },
    WaveDef { count: 28, health: 7.0, might: 5.5, mix: W03 },
    WaveDef { count: 32, health: 11.5, might: 6.4, mix: W04 },
    WaveDef { count: 24, health: 17.0, might: 7.0, mix: W05 },
    WaveDef { count: 40, health: 23.0, might: 8.0, mix: W06 },
    WaveDef { count: 44, health: 31.0, might: 9.8, mix: W07 },
    WaveDef { count: 54, health: 37.0, might: 13.4, mix: W08 },
    WaveDef { count: 60, health: 46.0, might: 18.0, mix: W09 },
    WaveDef { count: 56, health: 57.0, might: 24.0, mix: W10 },
    WaveDef { count: 76, health: 73.0, might: 30.0, mix: W11 },
    WaveDef { count: 84, health: 92.0, might: 37.0, mix: W12 },
    WaveDef { count: 90, health: 114.0, might: 45.0, mix: W13 },
    WaveDef { count: 96, health: 139.0, might: 54.0, mix: W14 },
    WaveDef { count: 74, health: 168.0, might: 64.0, mix: W15 },
    WaveDef { count: 102, health: 200.0, might: 75.0, mix: W16 },
    WaveDef { count: 110, health: 238.0, might: 87.0, mix: W17 },
    WaveDef { count: 118, health: 290.0, might: 105.0, mix: W18 },
    WaveDef { count: 126, health: 345.0, might: 121.0, mix: W19 },
    WaveDef { count: 94, health: 408.0, might: 137.0, mix: W20 },
    WaveDef { count: 136, health: 478.0, might: 154.0, mix: W21 },
    WaveDef { count: 146, health: 560.0, might: 171.0, mix: W22 },
    WaveDef { count: 156, health: 656.0, might: 188.0, mix: W23 },
    WaveDef { count: 166, health: 768.0, might: 206.0, mix: W24 },
    WaveDef { count: 124, health: 900.0, might: 225.0, mix: W25 },
];

/// The table of the minute that carries this number, the first one before the battle.
pub fn wave(number: u32) -> &'static WaveDef {
    &WAVES[(number.max(1) as usize).min(WAVES.len()) - 1]
}

/// What each gate is known for: one in three who come there is of the first kind from minute 5 on
/// or, from minute 10 on, of the second.
pub const BESIEGERS: [[usize; 2]; CHAPTER_COUNT] =
    [[1, 0], [2, 3], [4, 11], [7, 6], [9, 8], [5, 10]];

/// Who comes: the gate has a word in it, everybody else is drawn from the table of the minute.
pub fn choose_archetype(number: u32, gate: usize, luck: u32, roll: u32) -> usize {
    let kinds = match number {
        0..5 => 0,
        5..10 => 1,
        _ => 2,
    };
    if kinds > 0 && luck.is_multiple_of(3) {
        return BESIEGERS[gate.min(CHAPTER_COUNT - 1)][(luck / 3) as usize % kinds];
    }
    from_table(wave(number), roll)
}

fn from_table(wave: &WaveDef, roll: u32) -> usize {
    let total: u32 = wave.mix.iter().map(|(_, weight)| u32::from(*weight)).sum();
    let mut cursor = roll % total.max(1);
    for (archetype, weight) in wave.mix {
        let weight = u32::from(*weight);
        if cursor < weight {
            return *archetype;
        }
        cursor -= weight;
    }
    wave.mix.last().map(|entry| entry.0).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_has_exact_duration_and_valid_mixes() {
        assert_eq!(WAVES.len(), 25);
        assert_eq!(
            WAVES.iter().map(|wave| wave.count as u32).sum::<u32>(),
            2_078
        );
        for wave in WAVES {
            assert_eq!(
                wave.mix.iter().map(|entry| entry.1 as u16).sum::<u16>(),
                100
            );
            assert!(wave.mix.iter().all(|entry| entry.0 < 12));
        }
    }

    #[test]
    fn every_gate_has_its_own_besiegers() {
        for (gate, kinds) in BESIEGERS.into_iter().enumerate() {
            let count = |number: u32, gate: usize, kind: usize| {
                let mut luck = 7_u32;
                (0..6_000)
                    .filter(|_| {
                        luck = luck.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        let roll = luck.rotate_left(16);
                        choose_archetype(number, gate, luck >> 8, roll) == kind
                    })
                    .count()
            };
            let elsewhere = (gate + 3) % CHAPTER_COUNT;
            for (kind, number) in kinds.into_iter().zip([6, 13]) {
                assert!(
                    count(number, gate, kind) > count(number, elsewhere, kind) + 600,
                    "gate {gate}, kind {kind}"
                );
            }
            // the first minutes are the same everywhere
            assert_eq!(count(2, gate, 0), count(2, elsewhere, 0));
        }
    }

    #[test]
    fn weighted_choice_is_deterministic_and_in_range() {
        for (wave_index, wave) in WAVES.into_iter().enumerate() {
            for roll in 0..256 {
                let choice = from_table(&wave, roll);
                assert!(
                    wave.mix.iter().any(|entry| entry.0 == choice),
                    "wave {wave_index}"
                );
            }
        }
    }
}

/// Three distinct assaults with quiet gaps, including the opening minute.
/// Preserve each minute's health/reward budget instead of adding free pressure.
fn assault_groups(wave: WaveDef) -> [(f32, u16); 3] {
    let scouts = wave.count / 4;
    let main = wave.count * 9 / 20;
    [
        (4.0, scouts),
        (20.0, main),
        (44.0, wave.count - scouts - main),
    ]
}

pub fn scheduled_spawn_count(_wave_number: u32, wave: WaveDef, seconds: f32) -> u16 {
    assault_groups(wave)
        .into_iter()
        .filter(|(arrival, _)| seconds >= *arrival)
        .map(|(_, count)| count)
        .sum()
}

/// How soon the next group comes and how many they are; `spawned` of this minute are here already.
pub fn rush_warning(wave: WaveDef, seconds: f32, spawned: u16) -> Option<(f32, u16)> {
    let mut due = 0;
    assault_groups(wave)
        .into_iter()
        .find_map(|(arrival, count)| {
            due += count;
            (due > spawned && (arrival - 3.0..arrival).contains(&seconds))
                .then(|| (arrival - seconds, (due - spawned).min(count)))
        })
}

/// Positions in the original per-minute budget promoted to leading elites.
pub fn rush_champion(wave_number: u32, wave: WaveDef, spawned: u16) -> bool {
    wave_number >= 4
        && [20.0, 44.0]
            .iter()
            .any(|arrival| spawned == scheduled_spawn_count(wave_number, wave, arrival - 0.001))
}

#[cfg(test)]
mod rush_tests {
    use super::*;
    #[test]
    fn rushes_keep_all_original_budgets_and_have_three_second_warnings() {
        for (index, wave) in WAVES.iter().copied().enumerate() {
            let number = index as u32 + 1;
            assert_eq!(scheduled_spawn_count(number, wave, 59.999), wave.count);
            {
                assert!(
                    scheduled_spawn_count(number, wave, 20.0)
                        > scheduled_spawn_count(number, wave, 19.999) + 1
                );
                assert!(
                    scheduled_spawn_count(number, wave, 44.0)
                        > scheduled_spawn_count(number, wave, 43.999) + 1
                );
                assert_eq!(rush_warning(wave, 17.0, 0).unwrap().0, 3.0);
                assert!(rush_warning(wave, 20.0, 0).is_none());
                assert_eq!(rush_warning(wave, 41.0, 0).unwrap().0, 3.0);
            }
        }
    }
    #[test]
    fn opening_minute_has_groups_and_quiet_gaps_without_trickle() {
        assert_eq!(scheduled_spawn_count(1, WAVES[0], 0.0), 0);
        assert_eq!(scheduled_spawn_count(1, WAVES[0], 4.0), 4);
        assert_eq!(scheduled_spawn_count(1, WAVES[0], 20.0), 12);
        assert_eq!(scheduled_spawn_count(1, WAVES[0], 44.0), 18);
        for (index, wave) in WAVES.iter().copied().enumerate() {
            let number = index as u32 + 1;
            for (start, end) in [(4.0, 19.999), (20.0, 43.999), (44.0, 59.999)] {
                assert_eq!(
                    scheduled_spawn_count(number, wave, start),
                    scheduled_spawn_count(number, wave, end)
                );
            }
            assert_eq!(rush_warning(wave, 1.0, 0), Some((3.0, wave.count / 4)));
        }
    }

    #[test]
    fn nobody_is_announced_who_came_early() {
        let wave = WAVES[11];
        let main = scheduled_spawn_count(12, wave, 20.0);
        assert_eq!(rush_warning(wave, 18.0, main), None);
        assert_eq!(rush_warning(wave, 18.0, main - 3), Some((2.0, 3)));
    }

    #[test]
    fn promotion_adds_exactly_two_elites_without_extra_spawn_budget() {
        for (index, wave) in WAVES.iter().copied().enumerate() {
            let number = index as u32 + 1;
            let count = (0..wave.count)
                .filter(|spawned| rush_champion(number, wave, *spawned))
                .count();
            assert_eq!(count, if number >= 4 { 2 } else { 0 });
        }
    }
}
