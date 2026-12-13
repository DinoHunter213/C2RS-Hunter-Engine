//! What script mods change of the hunt's look and sound (`crate::look`):
//! the weather on the view (fog, colours, sky, how far it draws, the map's
//! fog volumes and waters), rain, snow and lightning with their sounds,
//! the scripts' own sounds, a camera following a creature, and what each
//! frame showed, written back for the scripts. With `Look::default()` (no
//! script mods) none of it changes anything.

use std::collections::HashMap;
use std::sync::Arc;

use c2_core::effects::Snowfall;
use c2_core::rng::MsRand;
use c2_core::CELL;

use super::*;
use crate::audio::Clip;
use crate::look::{ScreenCamera, Sky};
use crate::render::{Disc, DiscRenderer, LookGlobals, Streak, StreakRenderer};

/// How long a lightning bolt shows (seconds).
const BOLT_SECONDS: f32 = 0.2;
/// How high above the ground a bolt starts (units).
const BOLT_HEIGHT: f32 = 7000.0;
/// Raindrops at a rain of 1.
const RAIN_DROPS: f32 = 3000.0;
/// The rain falls in a box this wide around the camera, this tall (units).
const RAIN_BOX: f32 = 2400.0;
const RAIN_TALL: f32 = 1600.0;
/// How fast it falls, how far the wind carries it a second per unit of the
/// wind's speed (units a second), and how long a streak is (seconds of
/// its fall).
const RAIN_SPEED: f32 = 1500.0;
const RAIN_DRIFT: f32 = 40.0;
const RAIN_STREAK: f32 = 0.06;
/// Snowflakes at a snow of 1 (Ice Age's density).
const SNOW_FLAKES: f32 = 2048.0;
/// The rain loop's gain at a rain of 1 (about the ambient loop's), and its
/// share under water.
const RAIN_GAIN: f32 = 0.5;
const RAIN_UNDERWATER: f32 = 0.25;
/// Script sounds kept ready to play (by their samples).
const CLIP_CACHE: usize = 32;
/// The most bytes of clips kept (8 a frame): 128 MB, 32 MB on Android.
/// With the sound files and the decoded samples kept for scripts
/// (`c2-script`'s `sound.rs`, `scripts/look_host.rs`, 16 MB each there)
/// that is at most 256 MB on a PC and 64 MB on a phone, which has far less
/// memory for the whole game, its textures and Lua's 128 MB included. 32 MB
/// still holds about three minutes of the game's 22 kHz sounds; a clip that
/// falls out is made again when it plays next, and one larger than the
/// limit is made for each play and never kept.
const CLIP_BYTES: usize = if cfg!(target_os = "android") {
    32 << 20
} else {
    128 << 20
};

/// A water as a sky changes it: a factor on its texture's colour and the
/// depth coefficient to draw it with (`TerrainRenderer::set_waters`);
/// `None`: as the map has it.
type WaterLook = Option<([f32; 3], f32)>;

/// The hunt view's side of the scripts' look.
#[derive(Default)]
pub(super) struct ScriptLook {
    /// The fog volumes last put on the view (`Hunt::fogs`).
    fogs: Option<Vec<(f32, bool)>>,
    /// The map's own waters ([`crate::look::map_water`]), once a sky gave
    /// waters, and what was last uploaded in their place (empty: theirs).
    own_waters: Option<Vec<WaterLook>>,
    waters: Vec<WaterLook>,
    /// The view's own drawn radius and the one a sky's view distance gave it.
    radius: Option<(u32, u32)>,
    /// The clouds' scroll (ms) while a sky sets their speed.
    clouds: Option<f64>,
    /// The render clock at the last frame (seconds).
    last: Option<f64>,
    /// Lightning on the screen: its streaks and its age (seconds).
    bolts: Vec<(Vec<Streak>, f32)>,
    strikes: u32,
    /// Seconds of rain fallen (the drops' clock).
    rain_t: f64,
    /// This frame's rain and the snow beyond the map's own.
    rain: Vec<Streak>,
    snow: Vec<Disc>,
    /// A snowfall of the view's own: the flakes past the map's, or all.
    snowfall: Option<(Snowfall, MsRand)>,
    /// How many of the map's own flakes to draw; `None`: all.
    pub(super) snow_shown: Option<usize>,
    /// Creatures' tints by uid, this frame's.
    pub(super) tints: HashMap<u32, [f32; 4]>,
    /// The camera follows a creature (third person).
    pub(super) following: bool,
    streaks: Option<StreakRenderer>,
    discs: Option<DiscRenderer>,
    /// Sounds: the scripts', the made rain.
    clips: Clips,
    made_rain: Option<Clip>,
}

impl ScriptLook {
    /// A script sound's clip, made once per sample buffer.
    fn clip(&mut self, samples: &Arc<[i16]>, rate: u32, channels: u16) -> Option<Clip> {
        self.clips.get(samples, rate, channels)
    }
}

/// Script sounds' clips by their samples, with their size, the oldest
/// first out past [`CLIP_CACHE`] clips or `limit` bytes. A clip larger than
/// `limit` is not kept.
struct Clips {
    list: Vec<(Arc<[i16]>, Clip, usize)>,
    bytes: usize,
    limit: usize,
}

impl Default for Clips {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            bytes: 0,
            limit: CLIP_BYTES,
        }
    }
}

impl Clips {
    fn get(&mut self, samples: &Arc<[i16]>, rate: u32, channels: u16) -> Option<Clip> {
        if let Some((_, c, _)) = self.list.iter().find(|(s, ..)| Arc::ptr_eq(s, samples)) {
            return Some(c.clone());
        }
        let c = Clip::from_samples(samples, rate, channels)?;
        let size = samples.len() / usize::from(channels.max(1)) * 8;
        if size > self.limit {
            return Some(c);
        }
        while !self.list.is_empty()
            && (self.list.len() >= CLIP_CACHE || self.bytes + size > self.limit)
        {
            self.bytes -= self.list.remove(0).2;
        }
        self.bytes += size;
        self.list.push((samples.clone(), c.clone(), size));
        Some(c)
    }
}

impl HuntView {
    /// After the scripts' frame: their sounds and thunder through the
    /// hunt's audio, the rain's loop, the ambience, and the camera on a
    /// followed creature. `paused`: the settings are over the hunt.
    pub(super) fn look_update(&mut self, paused: bool) {
        let (sounds, thunder, rain, ambience, rain_sound, thunder_sound, follow) =
            crate::look::with(|l| {
                (
                    std::mem::take(&mut l.sounds),
                    std::mem::take(&mut l.thunder),
                    l.sky.as_ref().map_or(0.0, |s| s.rain),
                    l.ambience,
                    l.rain_sound.clone(),
                    l.thunder_sound.clone(),
                    l.follow,
                )
            });
        // No clip is made for a sound with no voice left to play it.
        for s in &sounds {
            if self.audio.voices_full() {
                break;
            }
            if let Some(c) = self.look.clip(&s.samples, s.rate, s.channels) {
                let volume = s.volume.clamp(0.0, 1.0) * 256.0;
                self.audio.play_script(&c, s.at, volume, s.radius);
            }
        }
        for d in thunder {
            if self.audio.voices_full() {
                break;
            }
            self.look.strikes = self.look.strikes.wrapping_add(1);
            let gain = crate::made_sounds::thunder_gain(d);
            let (clip, volume) = match &thunder_sound {
                Some(s) => (
                    self.look.clip(&s.samples, s.rate, s.channels),
                    256.0 * gain * s.volume.clamp(0.0, 1.0),
                ),
                None => {
                    let pcm = crate::made_sounds::thunder(d, self.look.strikes);
                    (Clip::from_samples(&pcm, crate::made_sounds::RATE, 1), 256.0)
                }
            };
            if let Some(c) = clip {
                self.audio.play_script(&c, None, volume, 1.0);
            }
        }
        let quiet = paused || self.hunt.paused || self.hunt.finished();
        let mut gain = if quiet {
            0.0
        } else {
            rain.clamp(0.0, 1.0) * RAIN_GAIN
        };
        if self.hunt.player.underwater {
            gain *= RAIN_UNDERWATER;
        }
        let clip = match &rain_sound {
            Some(s) if gain > 0.0 => {
                gain *= s.volume.clamp(0.0, 1.0);
                self.look.clip(&s.samples, s.rate, s.channels)
            }
            None if gain > 0.0 => {
                if self.look.made_rain.is_none() {
                    let pcm = crate::made_sounds::rain();
                    self.look.made_rain = Clip::from_samples(&pcm, crate::made_sounds::RATE, 1);
                }
                self.look.made_rain.clone()
            }
            _ => None,
        };
        self.audio.set_rain(clip.as_ref(), gain);
        self.audio.set_ambient_factor(ambience.max(0.0));
        self.look.following = false;
        if let Some((uid, distance)) = follow {
            self.follow_creature(uid, distance);
        }
    }

    /// The camera `distance` units behind creature `uid`, a little above,
    /// looking at it; the listener with it.
    fn follow_creature(&mut self, uid: u32, distance: f32) {
        let Some(c) = self
            .hunt
            .herd
            .chars
            .iter()
            .find(|c| c.uid == uid && uid != 0)
        else {
            return;
        };
        // Where it faces (`lookx`, `lookz` in the AIs).
        let (s, k) = c.alpha.sin_cos();
        let ahead = Vec3::new(k, 0.0, s);
        let target = Vec3::from(c.pos) + Vec3::Y * 200.0;
        let d = distance.max(100.0);
        let mut eye = target - ahead * d + Vec3::Y * d * 0.35;
        let ground = self.view.area().land_up_h(eye.x, eye.z) + 64.0;
        eye.y = eye.y.max(ground);
        let to = target - eye;
        self.view.cam.pos = eye;
        self.view.cam.yaw = -to.x.atan2(-to.z);
        self.view.cam.pitch = to.y.atan2(Vec3::new(to.x, 0.0, to.z).length());
        self.audio.set_camera(eye.to_array(), -self.view.cam.yaw);
        self.look.following = true;
    }

    /// Before the frame is drawn: a script's sky on the view, its bolts
    /// taken and aged, and the rain and snow for this frame.
    pub(super) fn look_view(&mut self, gpu: &Gpu) {
        let (sky, bolts) = crate::look::with(|l| {
            if !l.tints.is_empty() || !self.look.tints.is_empty() {
                self.look.tints.clone_from(&l.tints);
            }
            (l.sky.clone(), std::mem::take(&mut l.bolts))
        });
        let now = self.view.render_time().as_secs_f64();
        let dt = self.look.last.map_or(0.0, |t| (now - t).clamp(0.0, 0.25));
        self.look.last = Some(now);
        self.sky_on_view(gpu, sky.as_ref(), now, dt);
        self.strike(&bolts);
        for b in &mut self.look.bolts {
            b.1 += dt as f32;
        }
        self.look.bolts.retain(|b| b.1 < BOLT_SECONDS);
        self.make_rain(sky.as_ref().map_or(0.0, |s| s.rain), dt);
        self.make_snow(sky.as_ref().map(|s| s.snow), dt);
    }

    /// The sky's fog, colours, light, clouds, reach, fog volumes and waters
    /// on the view, or the map's own again without one.
    fn sky_on_view(&mut self, gpu: &Gpu, sky: Option<&Sky>, now: f64, dt: f64) {
        let Some(s) = sky else {
            self.view.look_fog = None;
            self.view.look_clear = None;
            self.view.set_look(gpu, LookGlobals::default());
            self.look.clouds = None;
            if let Some((own, ours)) = self.look.radius.take() {
                if self.view.radius == ours {
                    self.view.radius = own;
                }
            }
            self.fogs_on_view(gpu);
            self.waters_on_view(gpu, None);
            return;
        };
        self.view.look_fog = Some(s.fog);
        self.view.look_clear = Some(s.clear_rgb);
        let period = 131_072.0;
        let clouds = self.look.clouds.get_or_insert((now * 1000.0) % period);
        *clouds = (*clouds + dt * 1000.0 * f64::from(s.clouds_speed)).rem_euclid(period);
        let [r, g, b] = s.sun;
        let [sr, sg, sb] = s.shadow;
        self.view.set_look(
            gpu,
            LookGlobals {
                lit: [r, g, b, 1.0],
                shade: [sr, sg, sb, s.cover.clamp(0.0, 1.0)],
                sky: s.sky_plane,
                clouds: [*clouds as f32, 0.0, 0.0, 0.0],
            },
        );
        match s.view_distance {
            Some(units) => {
                let cells = (units / CELL).ceil().clamp(8.0, 1024.0) as u32;
                let own = match self.look.radius {
                    Some((own, ours)) if self.view.radius == ours => own,
                    _ => self.view.radius,
                };
                self.view.radius = cells;
                self.look.radius = Some((own, cells));
            }
            None => {
                if let Some((own, ours)) = self.look.radius.take() {
                    if self.view.radius == ours {
                        self.view.radius = own;
                    }
                }
            }
        }
        self.fogs_on_view(gpu);
        self.waters_on_view(gpu, Some(&s.waters));
    }

    /// The fog volumes as the hunt has them (a script's weather, which the
    /// poison check reads at tick time), or the map's own: drawn only, the
    /// area stays as loaded.
    fn fogs_on_view(&mut self, gpu: &Gpu) {
        let given = self.hunt.fogs.as_deref().filter(|f| !f.is_empty());
        if given == self.look.fogs.as_deref() {
            return;
        }
        self.look.fogs = given.map(<[_]>::to_vec);
        self.view.look_fogs = given.map(|g| c2_core::fog::with_given(&self.view.area.rsc.fogs, g));
        self.view.write_fog_tops(gpu);
    }

    /// The map's waters as a sky gives them (colour, opacity), or their own.
    /// A water given as the map has it is drawn as before.
    fn waters_on_view(&mut self, gpu: &Gpu, waters: Option<&[([f32; 3], f32)]>) {
        let looks: Vec<WaterLook> = match waters.filter(|w| !w.is_empty()) {
            Some(given) => {
                let area = self.view.area();
                let own = self.look.own_waters.get_or_insert_with(|| {
                    (0..area.rsc.waters.len())
                        .map(|i| crate::look::map_water(area, i))
                        .collect()
                });
                let looks: Vec<_> = own
                    .iter()
                    .zip(&area.rsc.waters)
                    .enumerate()
                    .map(|(i, (own, w))| {
                        let (rgb, o) = *given.get(i)?;
                        let (own_rgb, own_o) = (*own)?;
                        water_look(rgb, o, own_rgb, own_o, w.transp)
                    })
                    .collect();
                if looks.iter().all(Option::is_none) {
                    Vec::new()
                } else {
                    looks
                }
            }
            None => Vec::new(),
        };
        if looks != self.look.waters {
            self.view.set_waters(gpu, &looks);
            self.look.waters = looks;
        }
    }

    /// New bolts at (x, z), each from the clouds to the ground; past the
    /// drawn distance, at its edge in their direction (on the sky there).
    fn strike(&mut self, bolts: &[[f32; 2]]) {
        let eye = self.view.cam.pos;
        let far = self.view.radius as f32 * CELL * 0.95;
        for &[x, z] in bolts {
            let mut d = glam::Vec2::new(x - eye.x, z - eye.z);
            if d.length() > far {
                d = d.normalize_or_zero() * far;
            }
            let (x, z) = (eye.x + d.x, eye.z + d.y);
            let area = self.view.area();
            let cell = |v: f32| (v / CELL).max(0.0) as usize;
            let ground = area
                .water_level(cell(x), cell(z))
                .unwrap_or(f32::MIN)
                .max(area.land_height(x, z));
            self.look.strikes = self.look.strikes.wrapping_add(1);
            let width = 2.0 / self.screen.1.max(1) as f32;
            let streaks = bolt_streaks([x, ground, z], BOLT_HEIGHT, self.look.strikes, width);
            self.look.bolts.push((streaks, 0.0));
        }
    }

    /// The rain's streaks around the camera for this frame.
    fn make_rain(&mut self, rain: f32, dt: f64) {
        self.look.rain.clear();
        let n = (rain.clamp(0.0, 1.0) * RAIN_DROPS) as usize;
        if n == 0 || self.hunt.player.underwater {
            self.look.rain_t = 0.0;
            return;
        }
        self.look.rain_t += dt;
        let w = &self.hunt.wind;
        let drift = Vec3::from(w.nv()) * w.speed * RAIN_DRIFT;
        let fall = drift - Vec3::Y * RAIN_SPEED;
        let width = 2.4 / self.screen.1.max(1) as f32;
        let alpha = 0.18 + 0.17 * rain.clamp(0.0, 1.0);
        rain_streaks(
            self.view.cam.pos,
            fall,
            self.look.rain_t,
            n,
            width,
            alpha,
            &mut self.look.rain,
        );
    }

    /// A sky's snow: the map's own snowfall thinned, or flakes of the view's
    /// own added (to all of it when the map has none). `None`: the map's.
    fn make_snow(&mut self, snow: Option<f32>, dt: f64) {
        self.look.snow.clear();
        self.look.snow_shown = None;
        let Some(snow) = snow else {
            self.look.snowfall = None;
            return;
        };
        let want = (snow.clamp(0.0, 1.0) * SNOW_FLAKES).round() as usize;
        let own = self.hunt.effects.snow.as_ref();
        let (extra, kind) = match own {
            Some(s) if want <= s.flakes.len() => {
                self.look.snow_shown = Some(want);
                (0, s.kind)
            }
            Some(s) => (want - s.flakes.len(), s.kind),
            None => (want, c2_formats::mee::Snow::ICE_AGE),
        };
        if extra == 0 {
            self.look.snowfall = None;
            return;
        }
        let kind = c2_formats::mee::Snow {
            dens: extra as i32,
            ..kind
        };
        let (fall, rng) = self.look.snowfall.get_or_insert_with(|| {
            let seed = self.seed ^ 0x534e_4f57;
            (Snowfall::new(kind, extra), MsRand::new(seed))
        });
        if fall.kind != kind {
            // More or fewer: the flakes falling keep falling.
            let flakes = std::mem::take(&mut fall.flakes);
            *fall = Snowfall::new(kind, extra);
            fall.flakes = flakes;
        }
        let h = &self.hunt;
        let p = &h.player;
        fall.step(
            self.view.area(),
            rng,
            (p.x, p.z),
            (h.wind.nv(), h.wind.speed),
            p.alpha,
            h.real_time,
            (dt * 1000.0).round() as i32,
        );
        self.look.snow.extend(crate::effects_view::snow_discs(fall));
    }

    /// The scripts' rain, snow and lightning, after the world and its water
    /// (the weapon in hand, drawn earlier, still hides what is behind it).
    pub(super) fn draw_weather(&mut self, gpu: &Gpu, pass: &mut wgpu::RenderPass<'_>) {
        let l = &mut self.look;
        if l.rain.is_empty() && l.bolts.is_empty() && l.snow.is_empty() {
            return;
        }
        let globals = self.view.globals();
        if !l.snow.is_empty() {
            l.discs
                .get_or_insert_with(|| DiscRenderer::new(gpu, globals))
                .draw(gpu, pass, globals, &l.snow);
        }
        let bolts: Vec<Streak> = l
            .bolts
            .iter()
            .flat_map(|(s, age)| {
                let k = bolt_strength(*age);
                s.iter().map(move |s| Streak {
                    colour: [s.colour[0], s.colour[1], s.colour[2], s.colour[3] * k],
                    ..*s
                })
            })
            .collect();
        l.streaks
            .get_or_insert_with(|| StreakRenderer::new(gpu, globals))
            .draw(gpu, pass, globals, &l.rain, &bolts);
    }

    /// What this frame showed, for the scripts: the camera, and each
    /// creature drawn or not and how far.
    pub(super) fn look_seen(&self, screen: (u32, u32), aspect: f32) {
        let far = self.view.radius as f32 * CELL;
        let proj = crate::camera::projection(aspect, far * 1.5, self.view.zoom);
        let camera = ScreenCamera {
            view_proj: (proj * self.view.cam.view()).to_cols_array_2d(),
            width: screen.0 as f32,
            height: screen.1 as f32,
        };
        let eye = self.view.cam.pos;
        let shown = !self.blacked_out();
        crate::look::with(|l| {
            l.camera = Some(camera);
            l.seen.clear();
            for (i, c) in self.hunt.herd.chars.iter().enumerate() {
                if c.uid != 0 {
                    let d = Vec3::from(c.pos).distance(eye);
                    l.seen.insert(c.uid, (shown && self.dinos.drawn(i), d));
                }
            }
        });
    }
}

/// A water's look from a sky against the map's own: `None` when it is the
/// map's (drawn exactly so); else a factor on its texture's colour (its
/// mean becomes `rgb`) and the depth coefficient to draw with (the
/// opacity, or the RSC's own `transp` when that is unchanged).
fn water_look(
    rgb: [f32; 3],
    opacity: f32,
    own_rgb: [f32; 3],
    own_opacity: f32,
    transp: f32,
) -> WaterLook {
    let same_colour = rgb
        .iter()
        .zip(own_rgb)
        .all(|(a, b)| (a - b).abs() < 1.0 / 512.0);
    let same_opacity = (opacity - own_opacity).abs() < 1e-4;
    if same_colour && same_opacity {
        return None;
    }
    let factor = if same_colour {
        [1.0; 3]
    } else {
        core::array::from_fn(|k| (rgb[k] / own_rgb[k].max(1.0 / 255.0)).clamp(0.0, 3.98))
    };
    let transp = if same_opacity {
        transp
    } else {
        opacity.clamp(0.0, 1.0)
    };
    Some((factor, transp))
}

/// How bright a bolt is `age` seconds in: a flash, a flicker, then out.
fn bolt_strength(age: f32) -> f32 {
    let t = age / BOLT_SECONDS;
    if t < 0.25 {
        1.0
    } else if t < 0.4 {
        0.35
    } else {
        (1.0 - (t - 0.4) / 0.6).clamp(0.0, 1.0) * 0.9
    }
}

/// A small hash of `i` and `seed` to 0..1.
fn hash01(i: u32, seed: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ seed.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// A lightning bolt's points from `height` above `ground` down to it: a
/// jagged main channel and a few shorter branches off it, the same for the
/// same `seed`. Each line is a list of points, the main channel first.
pub(super) fn bolt_path(ground: [f32; 3], height: f32, seed: u32) -> Vec<Vec<[f32; 3]>> {
    let steps = 24u32;
    let seg = height / steps as f32;
    let mut lines = Vec::new();
    let mut main = Vec::new();
    let (mut x, mut z) = (ground[0], ground[2]);
    // The top drifts off the strike's spot; the bottom ends on it.
    let lean = |k: u32| (hash01(k, seed) - 0.5) * height * 0.25;
    let (tx, tz) = (lean(1001), lean(1002));
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let y = ground[1] + height * (1.0 - t);
        let jag = if i == steps { 0.0 } else { seg * 0.9 };
        let bx = ground[0] + tx * (1.0 - t);
        let bz = ground[2] + tz * (1.0 - t);
        x = bx + (hash01(i * 2, seed) - 0.5) * jag + (x - bx) * 0.3;
        z = bz + (hash01(i * 2 + 1, seed) - 0.5) * jag + (z - bz) * 0.3;
        if i == steps {
            (x, z) = (ground[0], ground[2]);
        }
        main.push([x, y, z]);
    }
    for b in 0..3u32 {
        let from = 4 + (hash01(500 + b, seed) * (steps as f32 - 10.0)) as usize;
        let mut p = main[from];
        let dir = hash01(600 + b, seed) * std::f32::consts::TAU;
        let mut branch = vec![p];
        let len = 3 + (hash01(700 + b, seed) * 5.0) as u32;
        for j in 0..len {
            let wob = (hash01(800 + b * 16 + j, seed) - 0.5) * 0.8;
            p = [
                p[0] + (dir + wob).cos() * seg * 0.8,
                p[1] - seg * (0.6 + 0.4 * hash01(900 + b * 16 + j, seed)),
                p[2] + (dir + wob).sin() * seg * 0.8,
            ];
            if p[1] <= ground[1] {
                break;
            }
            branch.push(p);
        }
        if branch.len() > 1 {
            lines.push(branch);
        }
    }
    lines.insert(0, main);
    lines
}

/// [`bolt_path`] as streaks: the main channel wider and brighter than
/// its branches; `width` is a pixel in screen units.
fn bolt_streaks(ground: [f32; 3], height: f32, seed: u32, width: f32) -> Vec<Streak> {
    let colour = [0.85, 0.9, 1.0, 1.0];
    bolt_path(ground, height, seed)
        .iter()
        .enumerate()
        .flat_map(|(i, line)| {
            let (w, a) = if i == 0 { (16.0, 1.0) } else { (9.0, 0.6) };
            line.windows(2).map(move |p| Streak {
                a: p[0],
                wa: w * width,
                b: p[1],
                wb: w * width,
                colour: [colour[0], colour[1], colour[2], a],
            })
        })
        .collect()
}

/// `n` raindrops falling with velocity `fall` (units a second), `t`
/// seconds in, in a box around `eye` that each drop wraps through (the
/// rain stays put in the world as the camera moves). Each streak runs from
/// the drop back along its fall.
fn rain_streaks(
    eye: Vec3,
    fall: Vec3,
    t: f64,
    n: usize,
    width: f32,
    alpha: f32,
    out: &mut Vec<Streak>,
) {
    let (b, h) = (f64::from(RAIN_BOX), f64::from(RAIN_TALL));
    let tail = fall * RAIN_STREAK;
    let wrap = |v: f64, size: f64| v - size * (v / size + 0.5).floor();
    for i in 0..n as u32 {
        let (u, v, w) = (hash01(i, 1), hash01(i, 2), hash01(i, 3));
        // Where in its fall the drop is: 0 at the top of the box.
        let phase = (f64::from(w) + t * f64::from(RAIN_SPEED) / h).fract();
        let at = |base: f32, vel: f32, cam: f32| {
            let p = f64::from(base) * b + f64::from(vel) * t;
            f64::from(cam) + wrap(p - f64::from(cam), b)
        };
        let x = at(u, fall.x, eye.x) as f32;
        let z = at(v, fall.z, eye.z) as f32;
        let y = eye.y + RAIN_TALL * 0.5 - (phase * h) as f32;
        let head = Vec3::new(x, y, z);
        out.push(Streak {
            a: head.to_array(),
            wa: width,
            b: (head - tail).to_array(),
            wb: width * 0.6,
            colour: [0.72, 0.76, 0.82, alpha],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bolt_runs_from_the_clouds_to_the_strike() {
        let ground = [5000.0, 300.0, 7000.0];
        let lines = bolt_path(ground, 7000.0, 9);
        let main = &lines[0];
        assert_eq!(main.last().copied(), Some(ground));
        assert!((main[0][1] - 7300.0).abs() < 1e-3);
        // Downward all the way, jagged but near the strike's column.
        for w in main.windows(2) {
            assert!(w[1][1] < w[0][1]);
        }
        let off = main
            .iter()
            .map(|p| (p[0] - ground[0]).hypot(p[2] - ground[2]))
            .fold(0.0, f32::max);
        assert!(off > 0.0 && off < 7000.0 * 0.5, "{off}");
        assert!(lines.len() > 1, "branches");
        for b in &lines[1..] {
            assert!(b.iter().all(|p| p[1] > ground[1]));
        }
        assert_eq!(bolt_path(ground, 7000.0, 9), lines);
        assert_ne!(bolt_path(ground, 7000.0, 10), lines);
    }

    #[test]
    fn the_clips_kept_stay_under_the_limit() {
        // 1,600 bytes kept at most: a clip of 100 mono samples takes 800.
        let mut c = Clips {
            limit: 1600,
            ..Default::default()
        };
        let sounds: Vec<Arc<[i16]>> = (0..3).map(|i| vec![i; 100].into()).collect();
        for s in &sounds {
            assert!(c.get(s, 22_050, 1).is_some());
        }
        // The last two: the oldest went first.
        assert_eq!((c.list.len(), c.bytes), (2, 1600));
        assert!(Arc::ptr_eq(&c.list[0].0, &sounds[1]));
        // One already kept is not made again.
        assert!(c.get(&sounds[2], 22_050, 1).is_some());
        assert_eq!(c.list.len(), 2);
        // One larger than the limit is made but not kept, and the others stay.
        let big: Arc<[i16]> = vec![7; 201].into();
        assert!(c.get(&big, 22_050, 1).is_some());
        assert_eq!((c.list.len(), c.bytes), (2, 1600));
        assert!(!c.list.iter().any(|(s, ..)| Arc::ptr_eq(s, &big)));
        // No more than CLIP_CACHE, whatever their size.
        let mut c = Clips::default();
        for i in 0..CLIP_CACHE as i16 + 5 {
            assert!(c.get(&vec![i; 10].into(), 22_050, 1).is_some());
        }
        assert_eq!(c.list.len(), CLIP_CACHE);
    }

    #[test]
    fn a_bolt_flashes_then_goes_out() {
        assert_eq!(bolt_strength(0.0), 1.0);
        assert!(bolt_strength(0.06) < 0.5);
        assert!(bolt_strength(BOLT_SECONDS * 0.99) < 0.05);
    }

    #[test]
    fn rain_falls_around_the_camera_slanted_by_the_wind() {
        let eye = Vec3::new(10000.0, 500.0, 20000.0);
        let fall = Vec3::new(300.0, -RAIN_SPEED, 0.0);
        let mut a = Vec::new();
        rain_streaks(eye, fall, 3.0, 500, 0.01, 0.3, &mut a);
        assert_eq!(a.len(), 500);
        for s in &a {
            let head = Vec3::from(s.a);
            assert!((head.x - eye.x).abs() <= RAIN_BOX / 2.0 + 1.0);
            assert!((head.z - eye.z).abs() <= RAIN_BOX / 2.0 + 1.0);
            assert!((head.y - eye.y).abs() <= RAIN_TALL / 2.0 + 1.0);
            // The tail is up and upwind of the head.
            assert!(s.b[1] > s.a[1] && s.b[0] < s.a[0]);
        }
        // A moment later most drops are lower.
        let mut b = Vec::new();
        rain_streaks(eye, fall, 3.05, 500, 0.01, 0.3, &mut b);
        let lower = a.iter().zip(&b).filter(|(a, b)| b.a[1] < a.a[1]).count();
        assert!(lower > 400, "{lower}");
    }

    #[test]
    fn a_water_given_as_the_map_has_it_is_left_alone() {
        let own = [0.2, 0.3, 0.4];
        assert_eq!(water_look(own, 0.5, own, 0.5, 0.5), None);
        // A new colour: a factor taking the texture's mean to it.
        let (k, t) = water_look([0.4, 0.3, 0.2], 0.5, own, 0.5, 2.5).unwrap();
        assert!((k[0] - 2.0).abs() < 1e-5 && (k[1] - 1.0).abs() < 1e-5);
        assert_eq!(t, 2.5, "the RSC's own coefficient while the opacity stays");
        // A new opacity: drawn as that coefficient.
        assert_eq!(water_look(own, 0.9, own, 0.5, 0.5), Some(([1.0; 3], 0.9)));
    }
}
