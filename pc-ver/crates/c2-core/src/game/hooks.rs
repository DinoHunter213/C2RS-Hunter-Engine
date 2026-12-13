//! Hooks inside the hunt's tick, for a frontend's script mods (c2-pc's
//! `lua` feature): the moments a script may change or cancel, at the place
//! in the tick where the game decides them. Without hooks
//! ([`Hunt::hooks`] is `None`, as always without script mods) nothing here
//! runs and the hunt is exactly the game's.
//!
//! [`HuntTuning`] holds the hunt's rules a frontend may change; its
//! defaults are the game's own numbers.

#[cfg(not(feature = "std"))]
use alloc::boxed::Box;

use super::Hunt;
use crate::area::Area;
use crate::dino::predation::run::{Landed, Predators};

/// A moment of the tick a hook hears of. Fields a handler may change are
/// read back after it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hook {
    /// The hunter fires weapon slot `weapon` (each round of it follows).
    Shot { weapon: usize },
    /// A round of the hunter hit character `index`, which loses `damage`
    /// health (all of it when the round found a `mortal` spot). Writable:
    /// `damage`.
    Hit {
        index: usize,
        weapon: usize,
        damage: f32,
        mortal: bool,
    },
    /// Character `attacker` strikes character `index` (predation): it
    /// loses `damage` health, all of it for a kill. Writable: `damage`.
    CreatureDamage {
        index: usize,
        attacker: usize,
        damage: f32,
    },
    /// Character `attacker` killed character `index`, which had `health`
    /// as the strike landed: in the herd's step (predation, while nothing
    /// hooks `creature_damage`), or with a held strike that landed. Heard
    /// after the step, for the frontend's counts, which count kills and
    /// their damage here only: nothing to change, and no script event.
    CreatureKill {
        index: usize,
        attacker: usize,
        health: i32,
    },
    /// A held strike of character `attacker` landed on character `index`
    /// and took `damage` of its health, not all of it. Heard as
    /// `CreatureKill` is, for the frontend's counts of damage.
    CreatureHurt {
        index: usize,
        attacker: usize,
        damage: i32,
    },
    /// The hunter loses `amount` health ([`super::MAX_HEALTH`] is full) this
    /// tick. Writable: `amount`.
    PlayerDamage { amount: i32, cause: Harm },
    /// The hunter is about to die: to character `killer`, or to the place
    /// he is in (`None`: drowning, poisonous fog).
    PlayerDeath { killer: Option<usize> },
    /// The hunter takes weapon slot `to` (`from`: the one in hand).
    WeaponChange { from: Option<usize>, to: usize },
    /// The hunt scores the kill of character `index`: `points` credits.
    /// Writable: `points`.
    Trophy { index: usize, points: i32 },
    /// The hunter calls, imitating AI `call` (a hunting call, 10 and up).
    Call { call: i32 },
    /// A noise animals hear within `radius` of `pos` (a shot). Writable:
    /// `radius`.
    Noise { pos: [f32; 3], radius: f32 },
}

impl Hook {
    /// The script event it is (`creature_kill` and `creature_hurt`: the
    /// frontend's alone).
    pub fn name(&self) -> &'static str {
        match self {
            Hook::Shot { .. } => "shot",
            Hook::Hit { .. } => "hit",
            Hook::CreatureDamage { .. } => "creature_damage",
            Hook::CreatureKill { .. } => "creature_kill",
            Hook::CreatureHurt { .. } => "creature_hurt",
            Hook::PlayerDamage { .. } => "player_damage",
            Hook::PlayerDeath { .. } => "player_death",
            Hook::WeaponChange { .. } => "weapon_change",
            Hook::Trophy { .. } => "trophy",
            Hook::Call { .. } => "call",
            Hook::Noise { .. } => "noise",
        }
    }
}

/// What hurts the hunter where he is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Harm {
    Drowning,
    Fog,
}

/// A frontend's handlers for [`Hook`]s.
pub trait Hooks {
    /// Whether anything handles hook `name` ([`Hook::name`]): the hunt
    /// skips the rest when not.
    fn wants(&self, name: &str) -> bool;

    /// Runs the handlers of `hook` (they may change its writable fields and
    /// the hunt); whether one cancelled it. Characters a handler removes
    /// must stay in place until the tick is over: indices in `hook` and in
    /// the rest of the tick refer to them.
    fn run(&mut self, hunt: &mut Hunt, area: &Area, hook: &mut Hook) -> bool;
}

impl Hunt {
    /// Whether hook `name` is handled.
    pub(super) fn hooked(&self, name: &str) -> bool {
        self.hooks.as_ref().is_some_and(|h| h.wants(name))
    }

    /// After the herd's step: the hooks hear of the kills predation
    /// landed at once, and land the strikes it held for them, each after
    /// its `creature_damage` (a kill bite's damage is all the victim's
    /// health), and of what each one did once it landed (`CreatureKill`,
    /// `CreatureHurt`). A held strike that can no longer land (one before
    /// it killed its victim or its attacker) goes unheard.
    pub(super) fn land_strikes(&mut self, area: &Area) {
        let Some(p) = self.herd.predation.as_deref_mut() else {
            return;
        };
        let (landed, held) = (p.landed.take(), p.held.take());
        for (attacker, index, health) in landed.into_iter().flatten() {
            let mut hook = Hook::CreatureKill {
                index,
                attacker,
                health,
            };
            self.hook(area, &mut hook);
        }
        for (attacker, index) in held.into_iter().flatten() {
            if !Predators::can_land(attacker, index, &self.herd.chars) {
                continue;
            }
            let mut hook = Hook::CreatureDamage {
                index,
                attacker,
                damage: self.herd.chars[index].health as f32,
            };
            let cancelled = self.hook(area, &mut hook);
            let damage = match hook {
                Hook::CreatureDamage { damage, .. } if !cancelled => Some(damage as i32),
                _ => None,
            };
            let Some(p) = self.herd.predation.as_deref() else {
                continue;
            };
            let (chars, species) = (&mut self.herd.chars, &self.herd.species);
            // What it did counts once it has landed: a hook may have
            // killed either of them, or turned the attacker away.
            let mut hook = match p.land(attacker, index, chars, species, area, damage) {
                Landed::Killed(health) => Hook::CreatureKill {
                    index,
                    attacker,
                    health,
                },
                Landed::Hurt(damage) if damage > 0 => Hook::CreatureHurt {
                    index,
                    attacker,
                    damage,
                },
                _ => continue,
            };
            self.hook(area, &mut hook);
        }
    }

    /// Runs `hook`'s handlers; whether they cancelled it.
    pub(super) fn hook(&mut self, area: &Area, hook: &mut Hook) -> bool {
        let Some(mut h) = self.hooks.take() else {
            return false;
        };
        let cancelled = h.wants(hook.name()) && h.run(self, area, hook);
        self.hooks.get_or_insert(h);
        cancelled
    }
}

/// A hunt's rules a frontend may change (script mods' `hunt.rules`, a
/// `HuntRules` there). The defaults are the game's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HuntTuning {
    /// From one teleport until the next may start, ms
    /// ([`super::TELEPORT_COOLDOWN_MS`]).
    pub teleport_cooldown_ms: i32,
    /// From confirming the exit until a living hunter is taken out, ms.
    pub evacuate_ms: i32,
    /// A kill's points are multiplied by each of these when it applies.
    pub camo_k: f32,
    pub scent_k: f32,
    pub tranq_k: f32,
    pub radar_k: f32,
    /// ... and by this when it was not a target of the hunt (the original
    /// halves it).
    pub off_target_k: f32,
    /// Each kill already scored this hunt adds `1 / combo_div` to the next
    /// one's points.
    pub combo_div: f32,
    /// Credits for each flyer shot down (none in the original).
    pub flyer_credits: i32,
    /// The hunter's full health: health recovers up to it.
    pub max_health: i32,
}

impl Default for HuntTuning {
    fn default() -> Self {
        Self {
            teleport_cooldown_ms: super::TELEPORT_COOLDOWN_MS,
            evacuate_ms: 4000,
            camo_k: 0.85,
            scent_k: 0.80,
            tranq_k: 1.25,
            radar_k: 0.70,
            off_target_k: 0.5,
            combo_div: 10.0,
            flyer_credits: 0,
            max_health: super::MAX_HEALTH,
        }
    }
}

/// The type [`Hunt::hooks`] holds.
pub type BoxedHooks = Box<dyn Hooks>;
