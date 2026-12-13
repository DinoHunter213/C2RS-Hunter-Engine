//! The creatures and species a game tells the scripts about, and the
//! changes scripts make to them.

use super::*;

/// A species the game can spawn (`world.species()`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpeciesInfo {
    /// The namespaced content id (`c2:t-rex`).
    pub id: String,
    /// Its type number: the game's own index of the species.
    pub kind: i64,
    pub name: String,
    pub predator: bool,
    pub huntable: bool,
    pub dangerous: bool,
    pub flyer: bool,
    /// Its model is loaded (it can be spawned).
    pub loaded: bool,
    /// Full health of a new one, in the game's units.
    pub health: f64,
    pub anim_count: i64,
    pub sound_count: i64,
    /// Tons.
    pub mass: f64,
    /// Metres (the trophy's length).
    pub size: f64,
    /// Body radius, units.
    pub radius: f64,
    /// Trophy points.
    pub score: f64,
    /// How well it smells, sees and hears the hunter (1 = normal).
    pub smell: f64,
    pub sight: f64,
    pub hearing: f64,
    /// Sizes of new ones: from `scale_min` to `scale_min + scale_range`.
    pub scale_min: f64,
    pub scale_range: f64,
    /// On the radar: always, never, or `None` by the game's rule.
    pub radar: Option<bool>,
    /// The binoculars show it.
    pub scannable: bool,
    /// The drop ship's hover height over its body (units).
    pub carry_height: f64,
    /// How many of the three call variants its call plays (1 to 3).
    pub call_variants: i64,
    /// Its blood trail's colour, its radar dot's colour and the mark the
    /// radar draws for it (`None`: the game's).
    pub blood_color: Option<Rgb>,
    pub radar_color: Option<Rgb>,
    pub radar_mark: Option<String>,
    /// Its trophy-room poses and animation sets, as a script set them.
    pub trophy_pose: Option<serde_json::Value>,
    pub anim_sets: Option<serde_json::Value>,
    /// Units per ms (times its size) while it walks, runs, leaps, swims,
    /// flies and glides: its own, else its AI's (`None`: no such gait).
    pub walk_speed: Option<f64>,
    pub run_speed: Option<f64>,
    pub jump_speed: Option<f64>,
    pub swim_speed: Option<f64>,
    pub fly_speed: Option<f64>,
    pub glide_speed: Option<f64>,
    /// A factor on its turning while alarmed.
    pub flee_turn_speed: f64,
    /// How close its attack reaches the hunter (`None`: its AI's own).
    pub kill_radius: Option<f64>,
    /// Species ids whose call it answers, and whose call alarms it
    /// (`None`: the game's rule).
    pub answers_calls: Option<Vec<String>>,
    pub fears_calls: Option<Vec<String>>,
    /// A fleeing plant eater runs at the hunter this close instead, and
    /// when ("always", "hurt", "unhurt").
    pub charge: Option<f64>,
    pub charge_when: String,
    /// The death camera of its kills.
    pub kill_camera: Option<KillCamera>,
    /// Species ids whose model the hunter's body has in its kills.
    pub hunter_model: Option<Vec<String>>,
}

impl SpeciesInfo {
    /// Takes a script's change (as the game makes it); animations are not
    /// part of it. Whether it was one of its parts.
    pub fn edit(&mut self, change: &SpeciesChange) -> bool {
        use SpeciesChange as C;
        match change.clone() {
            C::Health(v) => self.health = v.round(),
            C::Mass(v) => self.mass = v,
            C::Size(v) => self.size = v,
            C::Radius(v) => self.radius = v,
            C::Score(v) => self.score = v,
            C::Smell(v) => self.smell = v,
            C::Sight(v) => self.sight = v,
            C::Hearing(v) => self.hearing = v,
            C::ScaleMin(v) => self.scale_min = v,
            C::ScaleRange(v) => self.scale_range = v,
            C::Dangerous(b) => self.dangerous = b,
            C::Radar(r) => self.radar = r,
            C::Scannable(b) => self.scannable = b,
            C::CarryHeight(v) => self.carry_height = v,
            C::CallVariants(n) => self.call_variants = n,
            C::BloodColor(c) => self.blood_color = c,
            C::RadarColor(c) => self.radar_color = c,
            C::RadarMark(m) => self.radar_mark = m,
            C::TrophyPose(v) => self.trophy_pose = v,
            C::AnimSets(v) => self.anim_sets = v,
            C::WalkSpeed(v) => self.walk_speed = v,
            C::RunSpeed(v) => self.run_speed = v,
            C::JumpSpeed(v) => self.jump_speed = v,
            C::SwimSpeed(v) => self.swim_speed = v,
            C::FlySpeed(v) => self.fly_speed = v,
            C::GlideSpeed(v) => self.glide_speed = v,
            C::FleeTurnSpeed(v) => self.flee_turn_speed = v,
            C::KillRadius(v) => self.kill_radius = v,
            C::AnswersCalls(v) => self.answers_calls = v,
            C::FearsCalls(v) => self.fears_calls = v,
            C::Charge(v) => self.charge = v,
            C::ChargeWhen(w) => self.charge_when = w,
            C::KillCamera(k) => self.kill_camera = k,
            C::HunterModel(v) => self.hunter_model = v,
            _ => return false,
        }
        true
    }
}

/// The death camera of a species' kills (`killCamera`), units.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KillCamera {
    pub height: f64,
    pub distance: f64,
    pub water_height: f64,
    pub water_distance: f64,
    pub water_depth: f64,
}

/// One animation of a species' model (`s:anims()`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnimInfo {
    pub name: String,
    pub fps: f64,
    pub frames: i64,
    /// Seconds.
    pub length: f64,
    /// The sound it plays, -1 = none.
    pub sound: i64,
}

/// What `world.trace` hit first.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceHit {
    /// "terrain", "water", "object" or "creature".
    pub what: &'static str,
    pub pos: [f64; 3],
    pub creature: Option<u32>,
}

/// The conditions of `world.randomPoint`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PointQuery {
    /// In water (else on land).
    pub water: bool,
    pub near_water: Option<f64>,
    pub away_from_water: Option<f64>,
    pub min_height: Option<f64>,
    pub max_height: Option<f64>,
    pub max_slope: Option<f64>,
    pub min_hunter_distance: Option<f64>,
    pub max_hunter_distance: Option<f64>,
    /// A place this species can stand on.
    pub species: Option<usize>,
}

/// A change a script makes to a species ([`Host::set_species`]).
#[derive(Debug, Clone, PartialEq)]
pub enum SpeciesChange {
    Health(f64),
    Mass(f64),
    Size(f64),
    Radius(f64),
    Score(f64),
    Smell(f64),
    Sight(f64),
    Hearing(f64),
    ScaleMin(f64),
    ScaleRange(f64),
    Dangerous(bool),
    Radar(Option<bool>),
    Scannable(bool),
    CarryHeight(f64),
    CallVariants(i64),
    BloodColor(Option<Rgb>),
    RadarColor(Option<Rgb>),
    RadarMark(Option<String>),
    TrophyPose(Option<serde_json::Value>),
    AnimSets(Option<serde_json::Value>),
    /// `None`: its definition's again.
    WalkSpeed(Option<f64>),
    RunSpeed(Option<f64>),
    JumpSpeed(Option<f64>),
    SwimSpeed(Option<f64>),
    FlySpeed(Option<f64>),
    GlideSpeed(Option<f64>),
    FleeTurnSpeed(f64),
    KillRadius(Option<f64>),
    AnswersCalls(Option<Vec<String>>),
    FearsCalls(Option<Vec<String>>),
    Charge(Option<f64>),
    ChargeWhen(String),
    KillCamera(Option<KillCamera>),
    HunterModel(Option<Vec<String>>),
    /// Animation `anim`'s frames per second, and its sound (-1 = none).
    AnimFps(usize, f64),
    AnimSound(usize, i64),
}

/// One creature of the hunt.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CreatureInfo {
    /// Unique while the scripts run; never reused.
    pub id: u32,
    /// Its slot in the game's list of characters.
    pub index: usize,
    /// Its species: an index into [`Host::species`].
    pub species: usize,
    pub alive: bool,
    /// Its feet.
    pub pos: [f64; 3],
    /// Heading, degrees 0-360.
    pub yaw: f64,
    pub health: f64,
    pub max_health: f64,
    pub scale: f64,
    /// Its AI's state number.
    pub state: i64,
    /// Its AI's fear timer, seconds.
    pub afraid: f64,
    /// Where its AI walks to.
    pub target: (f64, f64),
    /// The animation playing (0 = its model's first).
    pub anim: i64,
    pub anim_count: i64,
    /// Seconds into the animation playing.
    pub anim_time: f64,
    pub swimming: bool,
    /// Seconds of bleeding left.
    pub bleeding: f64,
    /// Body pitch and roll, degrees.
    pub pitch: f64,
    pub roll: f64,
    /// The heading its AI turns to, degrees.
    pub target_yaw: f64,
    /// Units per second forward; degrees per second turning.
    pub velocity: f64,
    pub turn_rate: f64,
    /// Its blocked-path counter.
    pub stuck: i64,
    /// Seconds on its walk target.
    pub target_time: f64,
    /// Seconds the animation playing lasts.
    pub anim_length: f64,
    /// The animation it blends from: (animation, its time, the blend's
    /// time), seconds.
    pub blend: (i64, f64, f64),
    /// The skid after a hard turn: seconds, and its direction.
    pub skid: (f64, f64, f64),
    /// It knows about the hunter; it chases him.
    pub alerted: bool,
    pub hunting_player: bool,
    /// Creature fights: its team, the creature it goes for, whether it
    /// attacks or flees right now.
    pub team: i64,
    pub chasing: Option<u32>,
    pub attacking: bool,
    pub fleeing: bool,
    /// Creature fights: its kills, the damage it dealt and took.
    pub kills: i64,
    pub damage_dealt: f64,
    pub damage_taken: f64,
    /// The share of every damage it takes (1 = all).
    pub armor: f64,
    /// Its attacks on the hunter kill him.
    pub can_kill_hunter: bool,
    /// Its model's height at its scale (units), and the name of the
    /// animation playing.
    pub height: f64,
    pub anim_name: String,
    /// A colour over its model: r, g, b and strength, 0 to 1.
    pub tint: Option<[f64; 4]>,
    /// Scripts' control: its AI runs, its time factor, its senses'
    /// factors, it ignores the hunter, factors on its AI's moving, turning
    /// and animations.
    pub ai: bool,
    pub speed: f64,
    pub sight: f64,
    pub smell: f64,
    pub hearing: f64,
    pub tame: bool,
    pub move_speed: f64,
    pub turn_speed: f64,
    pub anim_speed: f64,
    /// Drawn in the last frame, and its distance to the camera then.
    pub visible: bool,
    pub camera_distance: f64,
    /// A trophy room's locked trophy.
    pub locked: bool,
    /// This frame's fight plan: "attack", "charge", "flank", "flee" or
    /// "watch".
    pub fight_mode: Option<&'static str>,
    /// Its jump plays.
    pub jumping: bool,
    /// What told it of the hunter, while it knows of him.
    pub aware: Option<&'static str>,
}

/// A change a script makes to a creature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CreatureChange {
    /// It dies (no killer, no trophy): its death animation and a body.
    Kill,
    /// It disappears.
    Remove,
    /// To `x`, `z`; on the ground there when `y` is `None`.
    Pos {
        x: f64,
        y: Option<f64>,
        z: f64,
    },
    Yaw(f64),
    /// Above 0; 0 is [`CreatureChange::Kill`].
    Health(f64),
    Scale(f64),
    Target {
        x: f64,
        z: f64,
    },
    Afraid(f64),
    State(i64),
    /// Plays animation `n` (blending into it).
    Anim(i64),
    /// Seconds into the animation playing.
    AnimTime(f64),
    TargetTime(f64),
    /// Its team for creature fights (0 = none).
    Team(i64),
    /// It goes after creature `id` (creature fights), or stops.
    Chase(Option<u32>),
    /// It notices danger for that many seconds (flees or attacks).
    Alert(f64),
    /// It is calm again: no fear, unaware of the hunter.
    Calm,
    /// It takes `damage` as from a shot: unless `calm` the alarm, if
    /// `bleed` a blood trail; at 0 health the death path (the hunter's
    /// kill when `by_hunter`).
    Hurt {
        damage: f64,
        calm: bool,
        bleed: bool,
        by_hunter: bool,
    },
    /// It dies through the game's path as the hunter's kill: score,
    /// trophy and the drop ship.
    DieByHunter,
    /// The share of every damage it takes (1 = all).
    Armor(f64),
    /// Whether its attacks on the hunter kill him.
    CanKillHunter(bool),
    /// Whether its AI runs (false: scripts move and animate it).
    Ai(bool),
    /// Its time factor (0 freezes it).
    Speed(f64),
    Sight(f64),
    Smell(f64),
    Hearing(f64),
    Tame(bool),
    MoveSpeed(f64),
    TurnSpeed(f64),
    AnimSpeed(f64),
    /// Seconds of bleeding left.
    Bleeding(f64),
    /// The skid: seconds, and its direction.
    Skid {
        time: f64,
        x: f64,
        z: f64,
    },
    /// A colour over its model (r, g, b, strength), or none.
    Tint(Option<[f64; 4]>),
}
