//! The weather, wind, HUD and sounds a game tells the scripts about, and
//! what scripts give it to draw and play.

/// A colour, each part 0 to 1.
pub type Rgb = [f64; 3];

/// The weather's values: what `weather.current()`, its `target` and the
/// presets hold.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WeatherValues {
    /// Where the distance fog starts and where it is complete (units).
    pub fog_start: f64,
    pub fog_end: f64,
    /// The sky's colour: the clear colour and the fog's.
    pub sky: Rgb,
    /// The sun's light and the shadows' (the map's own are the game's).
    pub sun: Rgb,
    pub shadow: Rgb,
    /// The sky plane's colour and opacity.
    pub sky_plane: [f64; 4],
    /// The clouds' speed, a factor (the map's: 1).
    pub clouds_speed: f64,
    /// Clouds over the whole sky, 0 to 1 (1: the sky is the fog's colour).
    pub cover: f64,
    /// Rain and snowfall, 0 to 1.
    pub rain: f64,
    pub snow: f64,
    /// Random lightning strikes a minute, 0 to 60.
    pub lightning: f64,
}

/// One of the map's fog volumes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FogVolume {
    /// The height its top reaches (units).
    pub altitude: f64,
    /// It hurts the hunter inside it.
    pub poisonous: bool,
}

/// One of the map's water types.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WaterInfo {
    /// Its surface's height (units; fixed: collision and the AI use it).
    pub level: f64,
    pub color: Rgb,
    /// 0 clear to 1 opaque.
    pub opacity: f64,
}

/// The loaded map's own weather.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapWeather {
    /// With no rain, cover or lightning; the map's snow.
    pub values: WeatherValues,
    /// How far the world is drawn (the player's option; units).
    pub view_distance: f64,
    pub fogs: Vec<FogVolume>,
    pub waters: Vec<WaterInfo>,
}

/// What the game draws: the weather's values with the rain's light and a
/// lightning flash on top, the view distance, fog volumes and waters.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WeatherDraw {
    pub values: WeatherValues,
    /// `None`: the player's option.
    pub view_distance: Option<f64>,
    pub fogs: Vec<FogVolume>,
    pub waters: Vec<WaterInfo>,
    /// A lightning flash, 0 (none) to 1 (a close strike's first moment);
    /// already in `values`' colours.
    pub flash: f64,
}

/// A lightning strike.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Strike {
    pub x: f64,
    pub z: f64,
    /// From the hunter, along the ground (units).
    pub distance: f64,
}

/// The wind.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WindInfo {
    /// The direction it blows towards (a heading, degrees).
    pub yaw: f64,
    /// Its speed (the game keeps it in 4 to 18 unless locked; 0 to 100).
    pub speed: f64,
    /// The game's changes of it stop.
    pub locked: bool,
    /// Where it turns and changes to.
    pub target_yaw: f64,
    pub target_speed: f64,
}

/// A change of the wind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindChange {
    Yaw(f64),
    Speed(f64),
    Locked(bool),
}

/// A part of the HUD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudPart {
    pub name: &'static str,
    pub description: &'static str,
    /// It can be moved and scaled.
    pub movable: bool,
}

/// How a HUD part is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudLook {
    pub shown: bool,
    /// Pixels from its own place, x right and y down.
    pub dx: f64,
    pub dy: f64,
    /// 1: its own size (0.25 to 4).
    pub scale: f64,
}

impl Default for HudLook {
    fn default() -> Self {
        Self {
            shown: true,
            dx: 0.0,
            dy: 0.0,
            scale: 1.0,
        }
    }
}

/// A sound to play.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundPlay {
    /// The file name a script gave.
    pub name: String,
    /// The file's real path when it is a mod's own: the same file has the
    /// same path, whatever name found it.
    pub path: Option<std::path::PathBuf>,
    /// The file's bytes when it is a mod's own; `None`: one of the game's
    /// sounds, by name.
    pub wav: Option<std::rc::Rc<[u8]>>,
    /// Where in the world; `None`: for the hunter, not positioned.
    pub at: Option<[f64; 3]>,
    /// 0 to 1.
    pub volume: f64,
    /// How far it carries (units).
    pub radius: f64,
}
