use super::support::{setup, weapon_ticks};
use crate::area::Area;
use crate::game::{GameEvent, Hook, Hooks, Hunt, HuntInput, WeaponState};
use alloc::{boxed::Box, rc::Rc, vec, vec::Vec};
use c2_formats::car::Car;
use core::cell::RefCell;

/// A frontend's hooks for the tests: it hears every hook, lets `edit`
/// change it, and cancels those named in `cancel`.
struct Script {
    heard: Rc<RefCell<Vec<Hook>>>,
    cancel: &'static [&'static str],
    edit: fn(&mut Hook),
}

impl Hooks for Script {
    fn wants(&self, _: &str) -> bool {
        true
    }

    fn run(&mut self, _: &mut Hunt, _: &Area, hook: &mut Hook) -> bool {
        (self.edit)(hook);
        self.heard.borrow_mut().push(*hook);
        self.cancel.contains(&hook.name())
    }
}

fn hook(
    h: &mut Hunt,
    cancel: &'static [&'static str],
    edit: fn(&mut Hook),
) -> Rc<RefCell<Vec<Hook>>> {
    let heard = Rc::new(RefCell::new(Vec::new()));
    h.hooks = Some(Box::new(Script {
        heard: Rc::clone(&heard),
        cancel,
        edit,
    }));
    heard
}

/// Draws the rifle and fires once at the animal ahead.
fn draw_and_fire(h: &mut Hunt, area: &Area, car: &Car, out: &mut Vec<GameEvent>) {
    let cars = [Some(car), Some(car)];
    let draw = HuntInput {
        toggle_weapon: true,
        ..Default::default()
    };
    weapon_ticks(h, area, &cars, draw, 1, out);
    weapon_ticks(h, area, &cars, HuntInput::default(), 12, out);
    let fire = HuntInput {
        fire: true,
        ..Default::default()
    };
    weapon_ticks(h, area, &cars, fire, 1, out);
}

fn names(heard: &Rc<RefCell<Vec<Hook>>>) -> Vec<&'static str> {
    heard.borrow().iter().map(Hook::name).collect()
}

#[test]
fn hooks_hear_the_draw_the_shot_its_hit_and_the_noise_in_order() {
    let (area, mut h, car) = setup(false);
    let health = h.herd.chars[0].health;
    let heard = hook(&mut h, &[], |_| {});
    draw_and_fire(&mut h, &area, &car, &mut Vec::new());
    assert_eq!(names(&heard), ["weapon_change", "shot", "hit", "noise"]);
    let heard = heard.borrow();
    assert_eq!(heard[0], Hook::WeaponChange { from: None, to: 0 });
    assert!(matches!(
        heard[2],
        Hook::Hit {
            index: 0,
            weapon: 0,
            mortal: false,
            ..
        }
    ));
    // The rifle's power 4, as without hooks.
    assert_eq!(h.herd.chars[0].health, health - 4);
}

#[test]
fn a_cancelled_hit_leaves_the_animal_unhurt() {
    let (area, mut h, car) = setup(true);
    let health = h.herd.chars[0].health;
    hook(&mut h, &["hit"], |_| {});
    let mut ev = Vec::new();
    draw_and_fire(&mut h, &area, &car, &mut ev);
    assert_eq!(h.herd.chars[0].health, health);
    assert!(!h.herd.chars[0].damaged);
    assert!(!ev.iter().any(|e| matches!(e, GameEvent::Killed { .. })));
    // The round still hit it (the record counts it).
    let shots: Vec<_> = h.tally.shots().collect();
    assert_eq!(shots, [(0, 1, 1)]);
}

#[test]
fn a_hook_sets_the_damage_of_a_deadly_hit() {
    let (area, mut h, car) = setup(true);
    let health = h.herd.chars[0].health;
    let heard = hook(&mut h, &[], |hook| {
        if let Hook::Hit { damage, .. } = hook {
            *damage = 1.0;
        }
    });
    draw_and_fire(&mut h, &area, &car, &mut Vec::new());
    // It heard all its health; one point was taken and it lives.
    assert!(heard.borrow().iter().any(|k| matches!(
        k,
        Hook::Hit { mortal: true, damage, .. } if *damage == 1.0
    )));
    assert_eq!(h.herd.chars[0].health, health - 1);
    assert_eq!(h.successes, 0);
}

#[test]
fn a_kills_points_are_what_the_trophy_hook_says() {
    let (area, mut h, car) = setup(true);
    let heard = hook(&mut h, &[], |hook| {
        if let Hook::Trophy { points, .. } = hook {
            *points = 1234;
        }
    });
    draw_and_fire(&mut h, &area, &car, &mut Vec::new());
    assert!(names(&heard).contains(&"trophy"));
    assert_eq!(h.room.score, 1234);
    assert_eq!(h.kills[0].score, 1234);
}

#[test]
fn huge_points_and_full_health_saturate() {
    let (area, mut h, car) = setup(true);
    hook(&mut h, &[], |hook| {
        if let Hook::Trophy { points, .. } = hook {
            *points = i32::MAX;
        }
    });
    h.room.score = i32::MAX - 10;
    draw_and_fire(&mut h, &area, &car, &mut Vec::new());
    // The kill is held at the most one is worth; the score saturates.
    assert_eq!(h.kills[0].score, 1_000_000);
    assert_eq!(h.room.score, i32::MAX);
    // Full health as high as it goes: regeneration stops there.
    h.rules.max_health = i32::MAX;
    h.health = i32::MAX - 1;
    let cars = [Some(&car), Some(&car)];
    h.tick(&area, &cars, &HuntInput::default(), 10, &mut Vec::new());
    assert_eq!(h.health, i32::MAX);
}

#[test]
fn a_cancelled_weapon_change_keeps_the_weapon_away() {
    let (area, mut h, car) = setup(false);
    hook(&mut h, &["weapon_change"], |_| {});
    let mut ev = Vec::new();
    draw_and_fire(&mut h, &area, &car, &mut ev);
    assert_eq!(h.weapons.state, WeaponState::Hidden);
    assert_eq!(h.shots_made, 0);
}

#[test]
fn a_spared_hunter_lives_on() {
    let (area, mut h, _) = setup(false);
    let heard = hook(&mut h, &["player_death"], |_| {});
    // As drowning leaves him.
    h.health = -20;
    h.kill_hunter(&area, None, 0, true, &mut Vec::new());
    assert_eq!(heard.borrow()[0], Hook::PlayerDeath { killer: None });
    assert!(h.death.is_none());
    assert_eq!(h.health, 1);
}

#[test]
fn without_hooks_nothing_is_asked() {
    let (area, mut h, car) = setup(false);
    assert!(h.hooks.is_none());
    let health = h.herd.chars[0].health;
    draw_and_fire(&mut h, &area, &car, &mut Vec::new());
    assert_eq!(h.herd.chars[0].health, health - 4);
}

/// A hunt whose herd is two raptors and a stegosaurus side by side, with
/// predation on, and hooks that hear everything.
fn predation_hunt() -> (Area, Hunt, Rc<RefCell<Vec<Hook>>>) {
    use crate::dino::predation::tests::{herd, RAPTOR, STEGO};
    let (area, mut h, _) = setup(false);
    let p = c2_formats::predation::Predation::default();
    h.herd = herd(&p, &area, &[(RAPTOR, 0.0), (RAPTOR, 50.0), (STEGO, 100.0)]);
    let heard = hook(&mut h, &[], |_| {});
    (area, h, heard)
}

#[test]
fn a_second_held_bite_at_a_victim_already_dead_goes_unheard() {
    use crate::dino::predation::Goal;
    let (area, mut h, heard) = predation_hunt();
    let health = h.herd.chars[2].health;
    h.herd.chars[0].predation.goal = Goal::Hunt(2);
    h.herd.chars[1].predation.goal = Goal::Hunt(2);
    h.herd.predation.as_deref_mut().unwrap().held = Some(vec![(0, 2), (1, 2)]);
    h.land_strikes(&area);
    // The first bite kills; the second can no longer land.
    assert_eq!(
        *heard.borrow(),
        [
            Hook::CreatureDamage {
                index: 2,
                attacker: 0,
                damage: health as f32
            },
            Hook::CreatureKill {
                index: 2,
                attacker: 0,
                health
            }
        ]
    );
    assert_eq!(h.herd.chars[2].health, 0);
    assert!(h.herd.chars[2].predation.killed_by_animal);
}

#[test]
fn a_held_bite_of_an_attacker_killed_first_goes_unheard() {
    use crate::dino::predation::Goal;
    let (area, mut h, heard) = predation_hunt();
    let health = h.herd.chars[1].health;
    // Two raptors strike each other in one step: the first bite kills.
    h.herd.chars[0].predation.goal = Goal::Hunt(1);
    h.herd.chars[1].predation.goal = Goal::Hunt(0);
    h.herd.predation.as_deref_mut().unwrap().held = Some(vec![(0, 1), (1, 0)]);
    h.land_strikes(&area);
    assert_eq!(
        *heard.borrow(),
        [
            Hook::CreatureDamage {
                index: 1,
                attacker: 0,
                damage: health as f32
            },
            Hook::CreatureKill {
                index: 1,
                attacker: 0,
                health
            }
        ]
    );
    assert_eq!(h.herd.chars[1].health, 0);
    assert!(
        h.herd.chars[0].health > 0,
        "the dead raptor's bite never landed"
    );
}

#[test]
fn kills_that_landed_at_once_are_heard_after_the_step() {
    let (area, mut h, heard) = predation_hunt();
    h.herd.predation.as_deref_mut().unwrap().landed = Some(vec![(0, 2, 40)]);
    h.land_strikes(&area);
    assert_eq!(
        *heard.borrow(),
        [Hook::CreatureKill {
            index: 2,
            attacker: 0,
            health: 40
        }]
    );
    assert_eq!(h.herd.predation.as_deref().unwrap().landed, None);
}

/// Hooks whose `creature_damage` handler kills the attacker.
struct KillsTheAttacker(Rc<RefCell<Vec<Hook>>>);

impl Hooks for KillsTheAttacker {
    fn wants(&self, _: &str) -> bool {
        true
    }

    fn run(&mut self, hunt: &mut Hunt, _: &Area, hook: &mut Hook) -> bool {
        self.0.borrow_mut().push(*hook);
        if let Hook::CreatureDamage { attacker, .. } = *hook {
            hunt.herd.chars[attacker].health = 0;
        }
        false
    }
}

#[test]
fn a_held_bite_counts_as_a_kill_only_once_it_lands() {
    use crate::dino::predation::Goal;
    let (area, mut h, _) = predation_hunt();
    let heard = Rc::new(RefCell::new(Vec::new()));
    h.hooks = Some(Box::new(KillsTheAttacker(Rc::clone(&heard))));
    let health = h.herd.chars[2].health;
    h.herd.chars[0].predation.goal = Goal::Hunt(2);
    h.herd.predation.as_deref_mut().unwrap().held = Some(vec![(0, 2)]);
    h.land_strikes(&area);
    // The handler killed the attacker: the bite never lands, and no kill
    // is heard.
    assert_eq!(
        *heard.borrow(),
        [Hook::CreatureDamage {
            index: 2,
            attacker: 0,
            damage: health as f32
        }]
    );
    assert_eq!(h.herd.chars[2].health, health);
}

#[test]
fn a_held_bite_short_of_a_kill_is_heard_with_the_damage_it_did() {
    use crate::dino::predation::Goal;
    let (area, mut h, _) = predation_hunt();
    // Every bite takes 3 health.
    let heard = hook(&mut h, &[], |hook| {
        if let Hook::CreatureDamage { damage, .. } = hook {
            *damage = 3.0;
        }
    });
    let health = h.herd.chars[2].health;
    h.herd.chars[0].predation.goal = Goal::Hunt(2);
    h.herd.predation.as_deref_mut().unwrap().held = Some(vec![(0, 2)]);
    h.land_strikes(&area);
    assert_eq!(
        *heard.borrow(),
        [
            Hook::CreatureDamage {
                index: 2,
                attacker: 0,
                damage: 3.0
            },
            Hook::CreatureHurt {
                index: 2,
                attacker: 0,
                damage: 3
            }
        ]
    );
    assert_eq!(h.herd.chars[2].health, health - 3);
}

/// Hooks whose `creature_damage` handler leaves the victim 2 health.
struct WoundsTheVictim(Rc<RefCell<Vec<Hook>>>);

impl Hooks for WoundsTheVictim {
    fn wants(&self, _: &str) -> bool {
        true
    }

    fn run(&mut self, hunt: &mut Hunt, _: &Area, hook: &mut Hook) -> bool {
        self.0.borrow_mut().push(*hook);
        if let Hook::CreatureDamage { index, .. } = *hook {
            hunt.herd.chars[index].health = 2;
        }
        false
    }
}

#[test]
fn a_held_kill_is_heard_with_the_health_the_victim_had_as_it_landed() {
    use crate::dino::predation::Goal;
    let (area, mut h, _) = predation_hunt();
    let heard = Rc::new(RefCell::new(Vec::new()));
    h.hooks = Some(Box::new(WoundsTheVictim(Rc::clone(&heard))));
    let health = h.herd.chars[2].health;
    assert!(health > 2);
    h.herd.chars[0].predation.goal = Goal::Hunt(2);
    h.herd.predation.as_deref_mut().unwrap().held = Some(vec![(0, 2)]);
    h.land_strikes(&area);
    // The bite still kills, and the kill counts the 2 health it took, not
    // the health from before the handler ran.
    assert_eq!(
        *heard.borrow(),
        [
            Hook::CreatureDamage {
                index: 2,
                attacker: 0,
                damage: health as f32
            },
            Hook::CreatureKill {
                index: 2,
                attacker: 0,
                health: 2
            }
        ]
    );
    assert_eq!(h.herd.chars[2].health, 0);
}
