//! A running hunt as the scripts' [`Host`], in the shared world frame
//! (`Herbivores/specs/ASSETS.md` section 5): the PC map transposed, shared
//! `x` = C2RS `z` and shared `z` = -C2RS `x`; the hunter's heading turned
//! by 90 degrees (his 0 looks along C2RS -z, a creature's along C2RS +x).

use std::collections::{HashMap, HashSet};

use c2_core::area::{Area, TimeOfDay};
use c2_core::dino::predation::{self, run::Predators, Goal};
use c2_core::dino::{ai, anim, mee, Species};
use c2_core::game::{GameEvent, Harm, Hunt, HuntTuning, WeaponState, MAX_CALL};
use c2_formats::car::Car;
use c2_script::host::{AnimInfo, KillCamera, PointQuery, TraceHit};
use c2_script::{
    CreatureChange, CreatureInfo, GameInfo, Host, HudLook, HudPart, HuntChange, HuntInfo,
    HuntStats, Kill, MapWeather, PlayerChange, PlayerInfo, Rules, ShipInfo, SoundPlay,
    SpeciesChange, SpeciesInfo, Stage, Strike, TrophyInfo, WeatherDraw, WindChange, WindInfo,
};

use super::look_host;

mod hooks;
mod host;
mod session;

pub(super) use hooks::{run_hook, wants};
pub(super) use session::{
    api_rules, apply_to_living, core_rules, edit_info, edit_species, fights, Extra, Fights, Session,
};
use session::{gaits, keep_in_anims, stored_only};

/// C2RS world position to the shared frame.
pub(super) fn shared(p: [f32; 3]) -> [f64; 3] {
    [f64::from(p[2]), f64::from(p[1]), -f64::from(p[0])]
}

/// Shared `x`, `z` to C2RS `x`, `z`.
pub(super) fn local(x: f64, z: f64) -> (f32, f32) {
    (-z as f32, x as f32)
}

/// The hunter's heading (radians, C2RS) in shared degrees, and back.
fn hunter_yaw(alpha: f32) -> f64 {
    (f64::from(alpha).to_degrees() - 90.0).rem_euclid(360.0)
}

fn hunter_alpha(yaw: f64) -> f32 {
    (yaw + 90.0).to_radians() as f32
}

/// A species as the scripts see it; `ns` is the base game's namespace.
pub(super) fn species_info(ns: &str, index: usize, s: &Species) -> SpeciesInfo {
    let a = s.info.ai;
    let predator = match s.mee.as_ref() {
        Some(_) => mee::ai_info(a).carnivore,
        None => matches!(a, ai::ALLO | ai::VELO | ai::SPINO | ai::CERAT | ai::TREX),
    };
    let mut info = species_basics(ns, index, &s.info, predator);
    info.loaded = !s.ani_time.is_empty();
    info.anim_count = s.ani_time.len() as i64;
    info.radar = s.tuning.radar;
    info.scannable = !s.tuning.hide_binoc;
    info.sound_count = s.sounds as i64;
    let t = &s.tuning;
    info.call_variants = i64::from(t.call_variants.unwrap_or(3));
    info.radar_color = t
        .radar_dot_rgb
        .or(t.radar_rgb)
        .map(|c| c.map(|v| f64::from(v) / 255.0));
    info.radar_mark = t.mystery.then(|| "?".to_string());
    let [walk, run, jump, swim, fly, glide] = gaits(s).map(|g| g.map(f64::from));
    (info.walk_speed, info.run_speed, info.jump_speed) = (walk, run, jump);
    (info.swim_speed, info.fly_speed, info.glide_speed) = (swim, fly, glide);
    info.flee_turn_speed = f64::from(t.flee_turn.unwrap_or(1.0));
    info.kill_radius = t.kill_radius.map(f64::from);
    info.kill_camera = t.kill_camera.map(|k| KillCamera {
        height: f64::from(k.height),
        distance: f64::from(k.distance),
        water_height: f64::from(k.water_height),
        water_distance: f64::from(k.water_distance),
        water_depth: 0.0,
    });
    info
}

/// What a species' definition alone says.
pub(super) fn species_basics(
    ns: &str,
    index: usize,
    d: &c2_core::dino::DinoInfo,
    predator: bool,
) -> SpeciesInfo {
    SpeciesInfo {
        id: species_id(ns, &d.name),
        kind: index as i64,
        name: d.name.clone(),
        predator,
        huntable: d.ai >= 10,
        dangerous: d.danger_call,
        flyer: mee::is_flyer(d.ai),
        loaded: false,
        health: f64::from(d.health0),
        anim_count: 0,
        sound_count: 0,
        mass: f64::from(d.mass),
        size: f64::from(d.length),
        radius: f64::from(d.radius),
        score: f64::from(d.base_score),
        smell: f64::from(d.smell_k),
        sight: f64::from(d.look_k),
        hearing: f64::from(d.hear_k),
        scale_min: f64::from(d.scale0) / 1000.0,
        scale_range: f64::from(d.scale_a.max(0)) / 1000.0,
        radar: None,
        scannable: true,
        carry_height: f64::from(d.sh_delta),
        call_variants: 3,
        flee_turn_speed: 1.0,
        charge_when: "always".into(),
        ..Default::default()
    }
}

/// `<ns>:<name>`, the name in lower case with spaces as `_`
/// (`Herbivores/data/README.md`: `c2:t-rex`).
pub(super) fn species_id(ns: &str, name: &str) -> String {
    format!("{ns}:{}", name.trim().to_lowercase().replace(' ', "_"))
}

/// Per hunt: which creatures the scripts know and whether they lived at
/// the last look, and what scripts keep about the hunt.
#[derive(Default)]
pub(super) struct Census {
    alive: HashMap<u32, bool>,
    /// Credits the player had before this hunt's ones.
    credits_base: i32,
    resupplies: i64,
    /// The species the call imitates, as a script chose it.
    call: Option<usize>,
    /// `c.armor` other than 1, and creatures with `c.canKillHunter` false.
    armor: HashMap<u32, f64>,
    harmless: HashSet<u32>,
    fights: HashMap<u32, Fights>,
    /// Victims of this tick's creature fights, and their killers.
    killers: HashMap<u32, u32>,
    /// Creatures removed during the tick, gone after it.
    removals: Vec<u32>,
    /// The game's own predation while a script turned fights off.
    stash: Option<Box<Predators>>,
    /// Whether the hunt had predation of its own, and its score factor.
    own_fights: bool,
    score_factor: f32,
    /// The species as the game loaded them, and the health and average
    /// size the living ones were made with.
    original: Vec<Species>,
    living: Vec<(i32, f32)>,
}

impl Census {
    /// A new hunt's: the player's credits so far and its species as loaded.
    pub(super) fn new(hunt: &Hunt) -> Self {
        let sp = &hunt.herd.species;
        Self {
            credits_base: hunt.room.score,
            own_fights: hunt.herd.predation.is_some(),
            score_factor: hunt.opts.score_factor,
            original: sp.clone(),
            living: sp.iter().map(|s| (s.info.health0, avg_scale(s))).collect(),
            ..Self::default()
        }
    }
}

impl Census {
    /// Creature `by` dealt `damage` to `id`; `kill`: `id` died of it.
    fn fought(&mut self, by: u32, id: u32, damage: f64, kill: bool) {
        let f = self.fights.entry(by).or_default();
        f.dealt += damage;
        if kill {
            f.kills += 1;
            self.killers.insert(id, by);
        }
        self.fights.entry(id).or_default().taken += damage;
    }
}

fn avg_scale(s: &Species) -> f32 {
    (s.info.scale0 as f32 + s.info.scale_a.max(0) as f32 / 2.0) / 1000.0
}

/// Creatures added and deaths since the last look, as the scripts number
/// them (characters without a number get the next ones).
pub(super) fn census(
    hunt: &mut Hunt,
    census: &mut Census,
    next_id: &mut u32,
    events: &[GameEvent],
) -> (Vec<u32>, Vec<Kill>) {
    let shot: Vec<usize> = events
        .iter()
        .filter_map(|e| match e {
            GameEvent::Killed { index, .. } => Some(*index),
            _ => None,
        })
        .collect();
    let mut seen = HashSet::new();
    let mut new = Vec::new();
    let mut died = Vec::new();
    for (i, c) in hunt.herd.chars.iter_mut().enumerate() {
        if c.uid == 0 || !seen.insert(c.uid) {
            *next_id += 1;
            c.uid = *next_id;
            seen.insert(c.uid);
        }
        let alive = c.health > 0;
        // One a hook numbered during the tick is new too.
        let was = census.alive.insert(c.uid, alive);
        if was.is_none() {
            new.push(c.uid);
        }
        if was == Some(true) && !alive {
            let by_hunter = shot.contains(&i);
            died.push(Kill {
                id: c.uid,
                killer: census.killers.get(&c.uid).copied(),
                by_hunter,
                tranquilized: by_hunter && c.darted,
            });
        }
    }
    census.alive.retain(|id, _| seen.contains(id));
    census.killers.clear();
    (new, died)
}

/// Removes the creatures scripts removed during the tick.
pub(super) fn removals(hunt: &mut Hunt, census: &mut Census) {
    for id in std::mem::take(&mut census.removals) {
        if let Some(i) = hunt.herd.chars.iter().position(|c| c.uid == id) {
            hunt.remove_character(i);
            census.alive.remove(&id);
        }
    }
}

pub(super) struct HuntHost<'a> {
    pub(super) hunt: &'a mut Hunt,
    pub(super) area: &'a Area,
    pub(super) game: &'a GameInfo,
    pub(super) ns: &'a str,
    pub(super) next_id: &'a mut u32,
    pub(super) census: &'a mut Census,
    pub(super) session: &'a mut Session,
    pub(super) message: &'a mut Option<(String, f32)>,
    pub(super) dt: f64,
    /// Inside the hunt's tick (a hook): removals wait for its end.
    pub(super) in_tick: bool,
    /// The species' models, for the shot tracer (`world.trace`); empty
    /// inside the tick's hooks, where it sees no creatures.
    pub(super) cars: &'a [Option<&'a Car>],
}

impl HuntHost<'_> {
    fn index_of(&self, id: u32) -> Option<usize> {
        self.hunt.herd.chars.iter().position(|c| c.uid == id)
    }

    /// Character `index`'s number, given now if it has none.
    fn uid(&mut self, index: usize) -> u32 {
        let c = &mut self.hunt.herd.chars[index];
        if c.uid == 0 {
            *self.next_id += 1;
            c.uid = *self.next_id;
        }
        c.uid
    }

    fn creature_at(&self, index: usize) -> Option<CreatureInfo> {
        let chars = &self.hunt.herd.chars;
        let c = chars.get(index)?;
        let sp = self.hunt.herd.species.get(c.ctype);
        let [tx, _, tz] = shared([c.tgx, 0.0, c.tgz]);
        let goal = c.predation.goal;
        let deg = |r: f32| f64::from(r).to_degrees();
        let ms = |t: i32| f64::from(t) / 1000.0;
        let fights = self.census.fights.get(&c.uid).copied().unwrap_or_default();
        let predator = sp.is_some_and(|s| species_info(self.ns, c.ctype, s).predator);
        let k = c.control.as_deref().cloned().unwrap_or_default();
        let (tint, seen) = crate::look::with(|l| {
            (
                l.tints.get(&c.uid).map(|t| t.map(f64::from)),
                l.seen.get(&c.uid).copied().unwrap_or((false, 0.0)),
            )
        });
        Some(CreatureInfo {
            id: c.uid,
            index,
            species: c.ctype,
            alive: c.health > 0,
            pos: shared(c.pos),
            yaw: deg(c.alpha).rem_euclid(360.0),
            health: f64::from(c.health),
            max_health: sp.map_or(0, |s| s.info.health0).max(c.health).into(),
            scale: f64::from(c.scale),
            state: i64::from(c.state),
            afraid: ms(c.afraid_time),
            target: (tx, tz),
            anim: c.phase as i64,
            anim_count: sp.map_or(0, |s| s.ani_time.len()) as i64,
            anim_time: ms(c.ftime),
            swimming: c.state & c2_core::dino::CS_ON_WATER != 0,
            bleeding: ms(c.blood_ttime),
            pitch: deg(c.beta),
            roll: deg(c.gamma),
            target_yaw: deg(c.tgalpha).rem_euclid(360.0),
            velocity: f64::from(c.vspeed) * 1000.0,
            turn_rate: deg(c.rspeed) * 1000.0,
            stuck: i64::from(c.no_way_cnt),
            target_time: ms(c.tgtime),
            anim_length: ms(sp.map_or(0, |s| s.time(c.phase))),
            blend: (c.prev_phase as i64, ms(c.prev_pf_time), ms(c.pp_morph_time)),
            skid: (ms(c.slide), f64::from(c.slidez), -f64::from(c.slidex)),
            alerted: c.aware_hunter || c.afraid_time > 0,
            hunting_player: predator && c.aware_hunter && c.state != 0,
            team: i64::from(c.team),
            chasing: match goal {
                Goal::Hunt(j) | Goal::Charge(j) => chars.get(j).map(|t| t.uid).filter(|&u| u != 0),
                _ => None,
            },
            attacking: matches!(goal, Goal::Hunt(_) | Goal::Charge(_)),
            fleeing: matches!(goal, Goal::Flee(_) | Goal::Run(_)),
            kills: fights.kills,
            damage_dealt: fights.dealt,
            damage_taken: fights.taken,
            armor: self.census.armor.get(&c.uid).copied().unwrap_or(1.0),
            can_kill_hunter: !self.census.harmless.contains(&c.uid),
            height: sp.map_or(0.0, |s| f64::from(s.height * c.scale)),
            anim_name: sp
                .and_then(|s| s.names.get(anim(s.anims(), c.phase)))
                .cloned()
                .unwrap_or_default(),
            tint,
            ai: k.ai,
            speed: f64::from(k.speed),
            sight: f64::from(k.sight),
            smell: f64::from(k.smell),
            hearing: f64::from(k.hearing),
            tame: k.tame,
            move_speed: f64::from(k.moving),
            turn_speed: f64::from(k.turning),
            anim_speed: f64::from(k.anim),
            visible: seen.0,
            camera_distance: f64::from(seen.1),
            locked: false,
            fight_mode: match goal {
                Goal::Hunt(_) => Some("attack"),
                Goal::Charge(_) => Some("charge"),
                Goal::Flee(_) | Goal::Run(_) => Some("flee"),
                _ => None,
            },
            jumping: k.leap.is_some()
                || sp.is_some_and(|s| {
                    c2_core::dino::control::clip(c, s, c2_core::dino::control::Clip::Jump)
                        == Some(c.phase)
                }),
            aware: c.told.map(|t| t.name()),
        })
    }

    /// Species `i` as the scripts see it: the game's, its call rules by
    /// species id, and what scripts keep of it alone.
    fn species_full(&self, i: usize) -> Option<SpeciesInfo> {
        let all = &self.hunt.herd.species;
        let s = all.get(i)?;
        let mut info = species_info(self.ns, i, s);
        let ids = |l: &Option<Vec<usize>>| {
            l.as_ref().map(|l| {
                l.iter()
                    .filter_map(|&k| all.get(k))
                    .map(|s| species_id(self.ns, &s.info.name))
                    .collect()
            })
        };
        info.answers_calls = ids(&s.tuning.answers_calls);
        info.fears_calls = ids(&s.tuning.fears_calls);
        for e in self.session.species.get(&info.id).into_iter().flatten() {
            if stored_only(e) {
                info.edit(e);
            }
        }
        Some(info)
    }

    /// Water over the ground at shared (`x`, `z`).
    fn wet(&self, x: f64, z: f64) -> bool {
        let (px, pz) = local(x, z);
        self.water(x, z)
            .is_some_and(|w| w > f64::from(self.area.land_height(px, pz)))
    }

    /// The species a hunting call for AI `call` imitates.
    fn call_species(&self, call: i32) -> Option<usize> {
        let sp = &self.hunt.herd.species;
        self.census
            .call
            .filter(|&i| sp.get(i).is_some_and(|s| s.info.ai == call))
            .or_else(|| sp.iter().position(|s| s.mee.is_none() && s.info.ai == call))
            .or_else(|| sp.iter().position(|s| s.info.ai == call))
    }
}

impl HuntHost<'_> {
    /// Creature `id` (at `index`) takes `damage`; whether it died.
    fn hurt(
        &mut self,
        index: usize,
        id: u32,
        damage: i32,
        calm: bool,
        bleed: bool,
        by_hunter: bool,
    ) -> bool {
        // Scoring a kill must not reach back into the scripts.
        let hooks = self.hunt.hooks.take();
        let died = self
            .hunt
            .hurt_character(self.area, index, damage, calm, bleed, by_hunter);
        self.hunt.hooks = hooks;
        if died {
            self.census.alive.insert(id, false);
        }
        died
    }
}

/// What scripts may change of a species, as the game loaded it.
fn restore_species(sp: &mut Species, o: &Species) {
    sp.info = o.info.clone();
    sp.tuning = o.tuning.clone();
    sp.mee = o.mee.clone();
    sp.kps = o.kps.clone();
    sp.ani_time = o.ani_time.clone();
    sp.anifx = o.anifx.clone();
}

/// Unloading the scripts undoes what they changed of the running hunt: its
/// rules and score factor are the game's again, its species as loaded (the
/// living ones made over to them), its fights its own; armor, harmless
/// creatures, teams, the species the call imitates, creatures a script
/// controls and the world's switches are dropped.
pub(super) fn undo(hunt: &mut Hunt, census: &mut Census) {
    hunt.rules = HuntTuning::default();
    hunt.health = hunt.health.min(hunt.rules.max_health);
    hunt.opts.score_factor = census.score_factor;
    for i in 0..hunt.herd.species.len() {
        let Some(o) = census.original.get(i) else {
            continue;
        };
        restore_species(&mut hunt.herd.species[i], o);
        apply_to_living(hunt, &mut census.living, i);
    }
    fights(hunt, &mut census.stash, census.own_fights);
    census.stash = None;
    census.armor.clear();
    census.harmless.clear();
    census.call = None;
    for c in &mut hunt.herd.chars {
        c.team = 0;
        c.control = None;
    }
    hunt.invisible = false;
    hunt.frozen = false;
    hunt.fogs = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_frame_is_the_pc_map_transposed() {
        // A point near the PC map's x edge is near the shared frame's -z edge.
        assert_eq!(
            shared([262_000.0, 5.0, 1_000.0]),
            [1_000.0, 5.0, -262_000.0]
        );
        assert_eq!(local(1_000.0, -262_000.0), (262_000.0, 1_000.0));
        // The hunter looking along C2RS -z (alpha 0) looks along shared -x.
        assert!((hunter_yaw(0.0) - 270.0).abs() < 1e-6);
        assert!((f64::from(hunter_alpha(270.0)) - std::f64::consts::TAU).abs() < 1e-5);
        assert_eq!(species_id("c2", "T-Rex"), "c2:t-rex");
        assert_eq!(species_id("c2", "DB Shotgun"), "c2:db_shotgun");
    }

    #[test]
    fn the_rules_keep_the_games_numbers_until_a_script_changes_one() {
        let game = HuntTuning::default();
        let extra = Extra::default();
        let api = api_rules(&game, 1.0, &extra);
        assert!((api.bonus_camouflage + 15.0).abs() < 1e-4);
        assert!((api.combo_bonus - 0.1).abs() < 1e-6);
        assert!((api.relocate_delay - 60.0).abs() < 1e-9);
        // One rule changed: the others stay the game's exact numbers.
        let mut r = game;
        let mut new = api;
        new.relocate_delay = 30.0;
        core_rules(&mut r, &api, &new);
        assert_eq!(r.teleport_cooldown_ms, 30_000);
        let back = HuntTuning {
            teleport_cooldown_ms: game.teleport_cooldown_ms,
            ..r
        };
        assert_eq!(back, game);
        // A bonus round trip.
        let before = api_rules(&r, 1.0, &extra);
        let mut more = before;
        more.bonus_no_radar += 5.0;
        core_rules(&mut r, &before, &more);
        let after = api_rules(&r, 1.0, &extra);
        assert!((after.bonus_no_radar - more.bonus_no_radar).abs() < 1e-3);
        // A kill without the radar worth nothing: held at -99 %.
        let mut none = after;
        none.bonus_no_radar = -100.0;
        core_rules(&mut r, &after, &none);
        assert!((r.radar_k - 100.0).abs() < 1e-3, "{}", r.radar_k);
    }
}
