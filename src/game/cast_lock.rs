//! A blow or a spell takes the hero's feet for a moment: he slows down.
//! A dodge breaks out of it at once.
use super::{
    Autoplay, GameSession, HeroVitals,
    deeds::{Deeds, Watch},
};
use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) enum CastLockKind {
    #[default]
    None,
    BasicAttack,
    SkillSpell,
    Ultimate,
}

#[derive(Resource, Debug, Clone, Copy, Default)]
pub(crate) struct HeroCastLock {
    kind: CastLockKind,
    elapsed: f32,
    total: f32,
    windup: f32,
}

impl HeroCastLock {
    /// A lesser act never interrupts a greater one.
    pub(crate) fn trigger(&mut self, kind: CastLockKind, total: f32, windup: f32) {
        if self.is_active() && kind < self.kind {
            return;
        }
        *self = Self {
            kind,
            elapsed: 0.0,
            total,
            windup,
        };
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    fn tick(&mut self, dt: f32) {
        self.elapsed += dt;
        if self.elapsed >= self.total {
            self.clear();
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.kind != CastLockKind::None && self.elapsed < self.total
    }

    /// Share of his speed that is left.
    pub(crate) fn move_speed_scale(&self) -> f32 {
        if !self.is_active() {
            return 1.0;
        }
        let (winding, start, end) = match self.kind {
            CastLockKind::None => return 1.0,
            CastLockKind::BasicAttack => (0.30, 0.30, 0.88),
            CastLockKind::SkillSpell => (0.08, 0.15, 0.74),
            CastLockKind::Ultimate => (0.0, 0.10, 0.68),
        };
        if self.elapsed < self.windup {
            return winding;
        }
        let t = (self.elapsed - self.windup) / (self.total - self.windup).max(0.001);
        start + (end - start) * t * t * (3.0 - 2.0 * t)
    }
}

fn commit(
    time: Res<Time>,
    session: Res<GameSession>,
    autoplay: Option<Res<Autoplay>>,
    vitals: Res<HeroVitals>,
    deeds: Res<Deeds>,
    mut lock: ResMut<HeroCastLock>,
) {
    if session.paused || session.finished {
        return;
    }
    if !vitals.can_act() || deeds.dodge.is_some() {
        lock.clear();
        return;
    }
    lock.tick(time.delta_secs());
    if deeds.ultimate.is_some() {
        lock.trigger(CastLockKind::Ultimate, 0.40, 0.16);
    } else if deeds.spell.is_some() {
        lock.trigger(CastLockKind::SkillSpell, 0.22, 0.08);
    } else if deeds.blow.is_some() && autoplay.is_none() {
        lock.trigger(CastLockKind::BasicAttack, 0.12, 0.05);
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<HeroCastLock>()
        .add_systems(Update, commit.after(Watch));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_root_him_longer_than_blows_and_wear_off() {
        let mut lock = HeroCastLock::default();
        assert_eq!(lock.move_speed_scale(), 1.0);
        lock.trigger(CastLockKind::SkillSpell, 0.22, 0.08);
        assert!(lock.move_speed_scale() < 0.1);
        lock.trigger(CastLockKind::BasicAttack, 0.12, 0.05);
        assert_eq!(lock.kind, CastLockKind::SkillSpell);
        lock.tick(0.15);
        assert!((0.15..0.74).contains(&lock.move_speed_scale()));
        lock.trigger(CastLockKind::Ultimate, 0.40, 0.16);
        assert_eq!(lock.move_speed_scale(), 0.0);
        lock.tick(0.5);
        assert!(!lock.is_active());
    }
}
