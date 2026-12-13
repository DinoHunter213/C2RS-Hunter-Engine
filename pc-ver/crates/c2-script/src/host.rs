//! What a game offers the scripts: [`Host`], and the plain values it
//! answers with.
//!
//! Everything a script sees is in the shared world frame of the Herbivores
//! specs (ASSETS section 5): `x` from 0 to 262144, `z` from 0 to -262144,
//! `y` up, 128 units to a metre, headings in degrees with 0 looking along
//! -z and 90 along +x. The game converts its own frame when it answers.

mod creatures;
mod look;

pub use creatures::*;
pub use look::*;

/// Facts about the running game that do not change while scripts run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GameInfo {
    /// The base game's id (MOD-FORMAT section 5): `c2`, `iceage-pc`,
    /// `dinohunter-apk` ...
    pub id: String,
    /// The engine's version.
    pub version: String,
    /// `linux`, `windows`, `macos` or `android`.
    pub platform: String,
    /// The game's language, as a two-letter code.
    pub language: String,
}

/// Which screen the game is on (`game.stage()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    #[default]
    MenuMain,
    MenuHunt,
    MenuOptions,
    MenuAbout,
    Loading,
    Hunt,
    /// Anything else (a viewer, the trophy room).
    Other,
}

impl Stage {
    /// The name scripts get.
    pub fn name(self) -> &'static str {
        match self {
            Stage::MenuMain => "menu_main",
            Stage::MenuHunt => "menu_hunt",
            Stage::MenuOptions => "menu_options",
            Stage::MenuAbout => "menu_about",
            Stage::Loading => "loading",
            Stage::Hunt => "hunt",
            Stage::Other => "none",
        }
    }
}

/// The hunter in a hunt.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerInfo {
    /// His feet.
    pub pos: [f64; 3],
    /// His eyes (the camera).
    pub eye: [f64; 3],
    /// Heading, degrees 0-360.
    pub yaw: f64,
    /// Degrees, + up.
    pub pitch: f64,
    /// Health, 0 to [`Self::max_health`].
    pub health: f64,
    pub max_health: f64,
    pub alive: bool,
    /// The weapon slot in hand, -1 = none.
    pub weapon: i64,
    /// The ammunition of each weapon slot: (left, loaded), `None` for
    /// one that has none (the photo camera) or is not carried.
    pub ammo: Vec<Option<(i64, i64)>>,
    pub swimming: bool,
    pub underwater: bool,
    pub in_water: bool,
}

/// A change a script makes to the hunter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerChange {
    /// To `x`, `z`; on the ground there when `y` is `None`.
    Pos {
        x: f64,
        y: Option<f64>,
        z: f64,
    },
    Yaw(f64),
    Pitch(f64),
    Health(f64),
}

/// The hunt's counters a script reads (`hunt.*`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HuntInfo {
    /// Credits earned this hunt.
    pub credits: i64,
    /// Seconds before the next relocation (teleport).
    pub relocate_cooldown: f64,
    pub resupplies: i64,
    /// `None`: not counted.
    pub relocations: Option<i64>,
    /// The species the call imitates (an index into [`Host::species`]).
    pub call: Option<usize>,
    pub call_cooldown: f64,
    pub trophies: Vec<TrophyInfo>,
    pub stats: HuntStats,
    /// The species licensed for this hunt.
    pub licensed: Vec<usize>,
    pub ship: ShipInfo,
    /// The waves of a survival, when it is one.
    pub survive: Option<SurviveInfo>,
}

/// A trophy of this hunt.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrophyInfo {
    pub species: usize,
    pub weapon: i64,
    pub pose: i64,
    pub points: i64,
    pub scale: f64,
    /// Units.
    pub distance: f64,
}

/// This hunt's statistics.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HuntStats {
    pub shots: i64,
    pub hits: i64,
    pub hunted: i64,
    pub map_opened: i64,
    pub binoculars: i64,
    pub calls: i64,
    pub relocations: i64,
    pub resupplies: i64,
    /// Seconds.
    pub time_alive: f64,
    /// Units.
    pub distance_walked: f64,
    pub distance_swum: f64,
    /// Per weapon slot: (shots, hits).
    pub weapons: Vec<(i64, i64)>,
    /// Kills per species (an index into [`Host::species`]).
    pub by_species: Vec<(usize, i64)>,
}

/// The trophy drop ship.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShipInfo {
    /// `idle`, `approaching`, `lowering`, `lifting` or `leaving`.
    pub state: &'static str,
    pub carrying: Option<u32>,
    pub queue: i64,
    pub pos: [f64; 3],
}

/// A survival's waves.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurviveInfo {
    pub wave: i64,
    pub score: i64,
    pub kills: i64,
    pub time: f64,
}

/// A change a script makes to the hunt's counters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HuntChange {
    Credits(i64),
    RelocateCooldown(f64),
    Resupplies(i64),
    Relocations(i64),
    /// The call imitates this species (an index into [`Host::species`]).
    Call(usize),
    CallCooldown(f64),
}

/// The session's rules (`hunt.rules`), in the API's units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rules {
    pub relocate_delay: f64,
    pub evacuate_delay: f64,
    pub resupply_threshold: f64,
    pub resupply_in_water: bool,
    pub score_multiplier: f64,
    pub unlicensed_score: f64,
    pub combo_bonus: f64,
    pub flyer_credits: i64,
    /// Score bonuses in percent.
    pub bonus_camouflage: f64,
    pub bonus_scent: f64,
    pub bonus_tranquilizer: f64,
    pub bonus_no_radar: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            relocate_delay: 60.0,
            evacuate_delay: 4.0,
            resupply_threshold: 0.67,
            resupply_in_water: false,
            score_multiplier: 1.0,
            unlicensed_score: 0.5,
            combo_bonus: 0.1,
            flyer_credits: 0,
            bonus_camouflage: 0.0,
            bonus_scent: 0.0,
            bonus_tranquilizer: 0.0,
            bonus_no_radar: 0.0,
        }
    }
}

/// A moment inside the hunt's tick that scripts may change or cancel
/// ([`crate::Runtime::hook`]), in the API's terms. Writable fields are read
/// back after the handlers.
#[derive(Debug, Clone, PartialEq)]
pub enum TickEvent {
    Shot {
        weapon: i64,
    },
    Hit {
        creature: u32,
        weapon: i64,
        damage: f64,
        mortal: bool,
    },
    CreatureDamage {
        creature: u32,
        attacker: u32,
        damage: f64,
    },
    PlayerDamage {
        amount: f64,
        /// `fog`, `drowning` or `creature`.
        cause: &'static str,
    },
    PlayerDeath {
        killer: Option<u32>,
    },
    WeaponChange {
        from: i64,
        to: i64,
    },
    Trophy {
        creature: u32,
        points: i64,
    },
    Call {
        species: String,
    },
    Noise {
        pos: [f64; 3],
        radius: f64,
    },
}

impl TickEvent {
    /// Its event's name.
    pub fn name(&self) -> &'static str {
        match self {
            TickEvent::Shot { .. } => "shot",
            TickEvent::Hit { .. } => "hit",
            TickEvent::CreatureDamage { .. } => "creature_damage",
            TickEvent::PlayerDamage { .. } => "player_damage",
            TickEvent::PlayerDeath { .. } => "player_death",
            TickEvent::WeaponChange { .. } => "weapon_change",
            TickEvent::Trophy { .. } => "trophy",
            TickEvent::Call { .. } => "call",
            TickEvent::Noise { .. } => "noise",
        }
    }
}

/// The game, as the scripts reach it. Methods for things that exist only
/// in a hunt have defaults for the menus.
pub trait Host {
    fn game(&self) -> GameInfo;
    fn stage(&self) -> Stage;
    /// The game menu (pause) is open.
    fn paused(&self) -> bool {
        false
    }
    /// The map chosen in the hunt menu, from 0.
    fn area(&self) -> Option<i64> {
        None
    }
    /// The game's time step of the last frame, seconds (0 while paused).
    fn dt(&self) -> f64 {
        0.0
    }
    /// The window, in UI units.
    fn screen(&self) -> (f64, f64) {
        (0.0, 0.0)
    }
    /// A short message on the screen.
    fn message(&mut self, text: &str, seconds: f64);
    /// Every species this game can spawn.
    fn species(&self) -> Vec<SpeciesInfo>;
    /// One of [`Self::species`].
    fn species_at(&self, i: usize) -> Option<SpeciesInfo> {
        self.species().into_iter().nth(i)
    }
    /// The player's credits.
    fn credits(&self) -> i64 {
        0
    }
    /// The hunt's shots fired and shots that hit.
    fn shots(&self) -> (i64, i64) {
        (0, 0)
    }
    /// The hunter, in a hunt.
    fn player(&self) -> Option<PlayerInfo> {
        None
    }
    /// Whether the change was made (outside a hunt it is not).
    fn set_player(&mut self, _change: PlayerChange) -> bool {
        false
    }
    /// The ground's height at a point, in a hunt.
    fn ground(&self, _x: f64, _z: f64) -> Option<f64> {
        None
    }
    /// The water surface's height at a point, if there is water.
    fn water(&self, _x: f64, _z: f64) -> Option<f64> {
        None
    }
    /// The loaded map's time of day: `dawn`, `day` or `night`.
    fn time_of_day(&self) -> Option<&'static str> {
        None
    }
    /// Every creature of the hunt, living and dead, in the game's order.
    fn creatures(&self) -> Vec<CreatureInfo> {
        Vec::new()
    }
    fn creature(&self, _id: u32) -> Option<CreatureInfo> {
        None
    }
    /// Adds a creature of `species` (an index into [`Self::species`]),
    /// standing on the ground at `x`, `z` and facing `yaw` degrees. Its
    /// id, or `None` when it could not be added.
    fn spawn(&mut self, _species: usize, _x: f64, _z: f64, _yaw: f64) -> Option<u32> {
        None
    }
    /// Whether the change was made (the creature exists, and for
    /// [`CreatureChange::Kill`] was alive).
    fn change_creature(&mut self, _id: u32, _change: CreatureChange) -> bool {
        false
    }
    /// The hunt's counters, in a hunt.
    fn hunt(&self) -> Option<HuntInfo> {
        None
    }
    /// Whether the change was made (outside a hunt it is not).
    fn set_hunt(&mut self, _change: HuntChange) -> bool {
        false
    }
    /// The session's rules, and the game's own.
    fn rules(&self) -> Rules {
        Rules::default()
    }
    fn game_rules(&self) -> Rules {
        Rules::default()
    }
    /// Sets the session's rules (the running hunt's too).
    fn set_rules(&mut self, _rules: Rules) {}
    /// Gives (or takes) the player credits, kept with the game's save; his
    /// credits after, `None` when there is no player to give them to.
    fn add_credits(&mut self, _n: i64) -> Option<i64> {
        None
    }
    /// Sets the hunter's full health (from the next hunt on, and in this
    /// one); whether it was set.
    fn set_max_health(&mut self, _health: f64) -> bool {
        false
    }
    /// Changes species `i` (this session's: later hunts keep it); whether
    /// it was changed.
    fn set_species(&mut self, _i: usize, _change: SpeciesChange) -> bool {
        false
    }
    /// The game's values again for everything scripts changed on species
    /// `i`.
    fn reset_species(&mut self, _i: usize) {}
    /// The living creatures of species `i` take its current health and
    /// size; how many.
    fn apply_species(&mut self, _i: usize) -> i64 {
        0
    }

    // Creatures' and species' further parts.

    /// Species `i`'s animations, index 0 first.
    fn species_anims(&self, _i: usize) -> Vec<AnimInfo> {
        Vec::new()
    }

    /// Creature `id` plays its animation on by `dt` seconds; whether it
    /// wrapped around.
    fn animate(&mut self, _id: u32, _dt: f64) -> bool {
        false
    }

    /// Creature `id` plays its model's sound `n` where it stands.
    fn creature_sound(&mut self, _id: u32, _n: usize, _volume: f64) -> bool {
        false
    }

    /// The camera follows creature `id` from `distance` behind; `None`:
    /// the hunter's own again.
    fn follow(&mut self, _id: Option<u32>, _distance: f64) {}

    /// Creature `id` attacks the hunter: within its reach (anywhere with
    /// `force`) it turns to him and plays its attack. Whether it reached
    /// him; [`Host::kill_hunter`] kills him.
    fn attack_hunter(&mut self, _id: u32, _force: bool) -> bool {
        false
    }

    /// The hunter dies to creature `id`, unless god mode or its
    /// `canKillHunter` spares him. Whether he died.
    fn kill_hunter(&mut self, _id: u32) -> bool {
        false
    }

    /// Creature `id` turns to `victim` and plays its attack; whether the
    /// victim was within reach of its mouth.
    fn bite(&mut self, _id: u32, _victim: u32) -> bool {
        false
    }

    /// A new walk target for creature `id` within `radius`, as its AI
    /// picks one.
    fn wander(&mut self, _id: u32, _radius: f64) -> Option<(f64, f64)> {
        None
    }

    /// Creature `id` jumps; false when its species has no jump.
    fn jump(&mut self, _id: u32) -> bool {
        false
    }

    /// Creature `id` roars (turning to `face`); false without a roar or a
    /// sound.
    fn roar(&mut self, _id: u32, _face: Option<(f64, f64)>) -> bool {
        false
    }

    /// `world.invisible` and `world.frozen`: switched when `on` is given;
    /// whether on.
    fn invisible(&mut self, _on: Option<bool>) -> bool {
        false
    }

    fn frozen(&mut self, _on: Option<bool>) -> bool {
        false
    }

    /// What the straight line from `from` to `to` hits first.
    fn trace(&self, _from: [f64; 3], _to: [f64; 3]) -> Option<TraceHit> {
        None
    }

    /// The time of day of the hunts loaded from now on: set when `t` is
    /// given (`Some(None)`: the menu's choice again).
    fn next_time(&mut self, _t: Option<Option<&'static str>>) -> Option<&'static str> {
        None
    }

    /// A random point of the map that meets `q` (x, z).
    fn random_point(&mut self, _q: &PointQuery) -> Option<(f64, f64)> {
        None
    }
    /// Creature fights: whether they are on; `on` turns them on or off.
    fn fights(&mut self, _on: Option<bool>) -> bool {
        false
    }
    /// God mode: the hunter takes no damage and cannot die.
    fn god(&mut self, _on: Option<bool>) -> bool {
        false
    }

    // The weather (`weather`, `world.weather`, `world.wind`).

    /// The loaded map's own weather, as it was before any script changed
    /// it; `None` outside a hunt.
    fn map_weather(&self) -> Option<MapWeather> {
        None
    }
    /// What the game draws from now on; `None`: the map's own again.
    fn draw_weather(&mut self, _sky: Option<&WeatherDraw>) {}
    /// A lightning strike now: its bolt (the flash comes with
    /// [`WeatherDraw::flash`]).
    fn strike(&mut self, _strike: Strike) {}
    /// A strike's thunder, now (its delay has passed).
    fn thunder(&mut self, _strike: Strike) {}
    /// The wind; `None` outside a hunt.
    fn wind(&self) -> Option<WindInfo> {
        None
    }
    /// Changes the wind; false outside a hunt.
    fn set_wind(&mut self, _change: WindChange) -> bool {
        false
    }

    // The HUD (`hud`).

    /// The parts of this edition's HUD.
    fn hud_parts(&self) -> Vec<HudPart> {
        Vec::new()
    }
    /// How part `name` is drawn from now on (also for hunts to come).
    fn set_hud(&mut self, _name: &str, _look: HudLook) {}
    /// Whether the hunt's menu is open; `open` opens or closes it first
    /// (when the game allows it).
    fn hunt_menu(&mut self, _open: Option<bool>) -> bool {
        false
    }

    // Sounds (`sound`).

    /// Plays a sound; false when it cannot (no such sound, not a sound
    /// the game can play).
    fn play_sound(&mut self, _sound: &SoundPlay) -> bool {
        false
    }
    /// The map's ambient sounds' volume, a factor of the game's own.
    fn set_ambience(&mut self, _factor: f64) {}

    // Input (`keys`).

    /// Whether a key or a controller's button is held (`key`: its name,
    /// as the `key` event gives it).
    fn key_down(&self, _key: &str) -> bool {
        false
    }
    /// The mouse: x, y (pixels), left, right, middle.
    fn mouse(&self) -> (f64, f64, bool, bool, bool) {
        (0.0, 0.0, false, false, false)
    }
    /// The player's keys for one of the game's actions (`fire` ...).
    fn binding(&self, _action: &str) -> (Option<String>, Option<String>) {
        (None, None)
    }

    // The rest of `game`.

    /// The game's speed: `factor` sets it first (0.05 to 4).
    fn time_scale(&mut self, _factor: Option<f64>) -> f64 {
        1.0
    }
    /// One of the game's texts by key, in `language` (or the game's).
    fn text(&self, _key: &str, _language: Option<&str>) -> Option<String> {
        None
    }
    /// Replaces one of the game's texts (`None`: its own again).
    fn set_text(&mut self, _key: &str, _text: Option<&str>) {}
    /// Where a world point is on the screen (pixels); `None` behind the
    /// camera or outside a hunt.
    fn project(&self, _pos: [f64; 3]) -> Option<(f64, f64)> {
        None
    }
}
