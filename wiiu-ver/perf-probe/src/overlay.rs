//! What the hunt says over the world, as on the PC: the last kill's notice
//! (bottom right), the trophy plaque (`TROPHY_G.TGA`, or `TROPHY.TGA` in the
//! trophy room) with the trophy's record, messages ("Trophy!", survival
//! waves), a survival's wave and kills, the questions waiting for A / B,
//! the original's map over the view (`DrawHMap`, R), the button hints and
//! the scope's cross-hairs (`DrawOpticCross`), or the phone's scope mask
//! when the install has it (`HUNTDAT/MOBILE/SCOPE.RGBA`, c2-cook's
//! `--phone-pictures scope`). While the hunter is hurt, the health bar is
//! top right (`RenderHealthBar`).
//! Drawn into regions of one small texture, each only when its text
//! changes; C shows the visible ones as quads over the TV and GamePad view.
//! While a save waits to be written, its notice is in the bottom left.
//! A DHC OS screen (`debrief.rs`) takes the whole texture in their place.
use crate::menu::{Menu, PIC_MAP_FRAME, PIC_PLAQUE_HUNT, PIC_PLAQUE_ROOM};
use crate::ui::{measure, rect, Canvas, Rect, Rgba, HEIGHT, WIDTH};
use alloc::{format, string::String, vec::Vec};
use c2_core::{area::Area, dhc::hunt_end::countdown, game::radar::{RadarKind, MYSTERY_PIXELS}, game::{Hunt, HEALTH_BAR_ALPHA, HEALTH_BAR_BACK}, save_queue::NOTICE};

/// The overlay texture (pixels) and its scale: the TV's pixels per logical
/// unit, so the text is as sharp on the TV as the menus.
pub const TEX_W: usize = 1024;
pub const TEX_H: usize = 1024;
const SCALE: f32 = 1.5;
/// Quads C may be asked to draw (`menu.h` OVERLAY_QUADS), 6 vertices of 4
/// floats each for positions and as many for texture coordinates. Fewer than
/// the regions: the scope mask's four and the cross-hairs' two never show
/// together.
pub const MAX_QUADS: usize = 13;
pub const QUAD_FLOATS: usize = 24;
const REGION_COUNT: usize = 15;

// The scope mask first, under everything else.
const SCOPE_L: usize = 0;
const SCOPE_R: usize = 1;
const SIDE_L: usize = 2;
const SIDE_R: usize = 3;
const PLAQUE: usize = 4;
const KILL: usize = 5;
const MESSAGE: usize = 6;
const PROMPT: usize = 7;
const STATUS: usize = 8;
const MAP: usize = 9;
const HINTS: usize = 10;
const CROSS_H: usize = 11;
const CROSS_V: usize = 12;
const NOTICE_REGION: usize = 13;
const HEALTH: usize = 14;
/// Steps of the health bar's length (and colour) that are redrawn.
const HEALTH_STEPS: f32 = 80.0;
/// The scope mask's file: `C2SC`, width and height (u16 LE), RGBA8 rows;
/// the mask's left half, 180x240 (`c2_mods::mobile::SCOPE`).
pub const SCOPE_FILE: &str = "HUNTDAT/MOBILE/SCOPE.RGBA";
const SCOPE_TEX: (usize, usize) = (180, 240);
/// Each region's place in the texture (logical units at `SCALE`).
const REGIONS: [Rect; REGION_COUNT] = [
    // The scope's half mask at one texel a pixel (both halves read it),
    // right of the map frame; a black patch each for the sides.
    rect(200.0, 360.0, SCOPE_TEX.0 as f32 / SCALE, SCOPE_TEX.1 as f32 / SCALE),
    rect(200.0, 360.0, SCOPE_TEX.0 as f32 / SCALE, SCOPE_TEX.1 as f32 / SCALE),
    rect(24.0, 610.0, 8.0, 8.0),
    rect(36.0, 610.0, 8.0, 8.0),
    rect(0.0, 0.0, 280.0, 142.0),
    rect(290.0, 0.0, 392.0, 142.0),
    rect(0.0, 148.0, 682.0, 64.0),
    rect(0.0, 216.0, 682.0, 64.0),
    rect(0.0, 284.0, 260.0, 64.0),
    // The map frame at one texel per original pixel (276x290).
    rect(0.0, 360.0, 276.0 / SCALE, 290.0 / SCALE),
    rect(0.0, 560.0, 682.0, 44.0),
    // A solid patch each for the cross-hairs' two bars, stretched.
    rect(0.0, 610.0, 8.0, 8.0),
    rect(12.0, 610.0, 8.0, 8.0),
    rect(0.0, 626.0, 270.0, 30.0),
    // The health bar at full length: a quarter of the screen and its edges.
    rect(0.0, 664.0, 323.0, 6.0),
];
/// The map frame's size and where the overview sits in it (`GenerateMapImage`).
const FRAME: (usize, usize) = (276, 290);
const FRAME_MAP: (i32, i32) = (11, 23);
/// The view range on the map: 74 cells (the Wii U's), 4 cells a pixel.
const MAP_RANGE: f32 = 74.0 / 4.0;

const BOX: Rgba = [0, 0, 0, 178];
const GOLD: Rgba = [242, 217, 51, 255];
const LIGHT: Rgba = [230, 230, 230, 255];
const GREY: Rgba = [191, 191, 191, 255];
const YELLOW: Rgba = [191, 191, 0, 255];
const SHADOW: Rgba = [0, 0, 0, 255];
/// The save notice's words.
const AMBER: Rgba = [255, 184, 102, 255];

/// The last kill (6 s) and the last message (2 s), from the hunt's events.
#[derive(Default)]
pub struct Notice {
    kill: Option<(String, i32, f32, bool)>,
    kill_ms: i32,
    pub night_bonus: Option<u8>,
    message: Option<String>,
    message_ms: i32,
    /// Leaving after the exit was confirmed (the original's 4 s).
    pub leaving: bool,
}

impl Notice {
    pub fn kill(&mut self, name: String, score: i32, range: f32, tranq: bool) {
        self.kill = Some((name, score, range, tranq));
        self.kill_ms = 6000;
        self.night_bonus = None;
    }
    pub fn message(&mut self, text: String, ms: i32) {
        self.message = Some(text);
        self.message_ms = ms;
    }
    pub fn tick(&mut self, dt: i32) {
        self.message_ms -= dt;
        if self.message_ms <= 0 {
            self.message = None;
        }
        self.kill_ms -= dt;
        if self.kill_ms <= 0 {
            self.kill = None;
        }
    }
}

/// The trophy room's question.
#[derive(Clone, Copy, PartialEq)]
pub enum Ask {
    Remove,
    Lock,
}

/// What each region shows now (`None`: hidden), to redraw only changes.
#[derive(Default)]
pub struct Overlay {
    shown: [Option<String>; REGION_COUNT],
    /// The frame with the area's overview painted in, made once.
    map_base: Option<Vec<Rgba>>,
    /// The scope mask's pixels, read once.
    scope: Option<Vec<Rgba>>,
    /// What the DHC OS screen drawn over the texture says.
    screen: Option<String>,
}

/// The scope mask from the install, at [`SCOPE_TEX`].
fn scope_pixels(menu: &Menu) -> Option<Vec<Rgba>> {
    let d = menu.install.as_ref()?.vfs.read(SCOPE_FILE).ok()?;
    let head = d.get(..8)?;
    let w = usize::from(u16::from_le_bytes([head[4], head[5]]));
    let h = usize::from(u16::from_le_bytes([head[6], head[7]]));
    if &head[..4] != b"C2SC" || (w, h) != SCOPE_TEX {
        return None;
    }
    Some(d.get(8..8 + w * h * 4)?.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect())
}

/// The hunt state the overlay reads.
pub struct View<'a> {
    /// The game's names (areas, weapons) for the plaques.
    pub menu: &'a Menu,
    pub hunt: &'a Hunt,
    pub area: &'a Area,
    /// R: the map over the view.
    pub map: bool,
    pub map_mobile: bool,
    pub hints: bool,
    pub notice: &'a Notice,
    pub ask: Option<Ask>,
    pub units_us: bool,
    pub night: bool,
    /// Where the scope's cross-hairs go (NDC), while looking through one.
    pub cross: Option<[f32; 2]>,
    /// Looking through a scope with the phone's mask in the install.
    pub masked: bool,
}

impl Overlay {
    /// Redraw the regions that changed into `c` (the whole texture) and
    /// write a quad per visible region into `pos` / `uv` (NDC, texture
    /// coordinates). Returns (quads, whether any pixel changed).
    pub fn draw(&mut self, menu: &Menu, v: &View, c: &mut Canvas, pos: &mut [f32], uv: &mut [f32]) -> (usize, bool) {
        let mut changed = false;
        let mut quads = 0;
        // A screen drew over the regions: all of them start again.
        if self.screen.take().is_some() {
            c.set_clip(None);
            c.clear(whole());
            self.shown = Default::default();
            changed = true;
        }
        for region in 0..REGION_COUNT {
            let content = self.content(v, region);
            let key = content.as_ref().map(|(k, _)| k.clone());
            if key != self.shown[region] {
                let area = REGIONS[region];
                c.set_clip(None);
                c.clear(area);
                if let Some((_, lines)) = &content {
                    self.paint(menu, v, c, region, lines);
                }
                self.shown[region] = key;
                changed = true;
            }
            let Some((_, lines)) = &content else { continue };
            if quads == MAX_QUADS {
                continue;
            }
            let (src, dst) = self.place(menu, v, region, lines);
            quad(&mut pos[quads * QUAD_FLOATS..], &mut uv[quads * QUAD_FLOATS..], src, dst);
            quads += 1;
        }
        (quads, changed)
    }

    /// A screen in place of the regions: `paint` draws it into the cleared
    /// texture when `key` (everything it says) changes, and each of
    /// `pieces` shows a part of it (texture) somewhere (screen), as
    /// `place` does. Returns what `draw` returns.
    pub fn draw_screen(&mut self, c: &mut Canvas, pos: &mut [f32], uv: &mut [f32], key: String, paint: impl FnOnce(&mut Canvas), pieces: &[(Rect, Rect)]) -> (usize, bool) {
        let changed = self.screen.as_ref() != Some(&key);
        if changed {
            c.set_clip(None);
            c.clear(whole());
            paint(c);
            self.screen = Some(key);
        }
        let pieces = &pieces[..pieces.len().min(MAX_QUADS)];
        for (n, &(src, dst)) in pieces.iter().enumerate() {
            quad(&mut pos[n * QUAD_FLOATS..], &mut uv[n * QUAD_FLOATS..], src, dst);
        }
        (pieces.len(), changed)
    }

    /// A region's text: its key (everything drawn) and lines.
    fn content(&self, v: &View, region: usize) -> Option<(String, Vec<String>)> {
        let h = v.hunt;
        let lines: Vec<String> = match region {
            PLAQUE => plaque_lines(v, h.trophy_body?)?,
            // The plaque says it already: one notice a kill.
            KILL if h.trophy_body.is_some() && !h.opts.trophy => return None,
            KILL => {
                let (name, score, range, tranq) = v.notice.kill.as_ref()?;
                let dist = if v.units_us { format!("Range: {:.0} ft", range / 0.3) } else { format!("Range: {range:.0} m") };
                let bonus = v.notice.night_bonus.unwrap_or(if v.night { 10 } else { 0 });
                let points = if bonus != 0 { format!("+{score} points (night +{bonus}%)") } else { format!("+{score} points") };
                let how = if *tranq { "Tranquilized (+25%, no trophy)" } else { "Killed" };
                alloc::vec![name.clone(), points, dist, String::from(how)]
            }
            MESSAGE => alloc::vec![v.notice.message.clone()?],
            PROMPT => match evacuation(v) {
                Some(lines) => lines,
                None => alloc::vec![prompt(v)?],
            },
            MAP if !v.map || h.health <= 0 => return None,
            // Its key: every dot (blips move a pixel at a time) and the
            // mobile look's cone (in 2 degree steps).
            MAP => {
                let cone = if v.map_mobile { (h.player.alpha.to_degrees() / 2.0) as i32 } else { 0 };
                alloc::vec![map_dots(v).iter().fold(format!("{cone}/"), |mut k, (x, y, c)| {
                    k.push_str(&format!("{x},{y},{}/", c[1]));
                    k
                })]
            }
            HINTS => alloc::vec![hints(v)?],
            SCOPE_L | SCOPE_R | SIDE_L | SIDE_R if v.masked => alloc::vec![String::new()],
            // The PC's rule: only near the middle of the view; the mask has
            // its own.
            CROSS_H | CROSS_V if !v.masked => {
                let [x, y] = v.cross?;
                if x.abs() > 1.0 || y.abs() > 0.5 {
                    return None;
                }
                // Its key: the colour, repainted on a change of weapon.
                alloc::vec![format!("{:?}", h.scope_cross_rgba())]
            }
            NOTICE_REGION if v.menu.save_failing() => alloc::vec![String::from(NOTICE)],
            HEALTH => alloc::vec![format!("{}", (h.health_bar()?.fraction() * HEALTH_STEPS) as u32)],
            STATUS => {
                let s = h.survival.as_ref()?;
                let wave = if s.wave == 0 { String::from("Get ready") } else { format!("Wave {}", s.wave) };
                alloc::vec![wave, format!("Kills: {}", h.kills.len())]
            }
            _ => return None,
        };
        let mut key = format!("{region}");
        for l in &lines {
            key.push('\u{1f}');
            key.push_str(l);
        }
        Some((key, lines))
    }

    fn paint(&mut self, menu: &Menu, v: &View, c: &mut Canvas, region: usize, lines: &[String]) {
        let r = REGIONS[region];
        let font = menu.font();
        match region {
            NOTICE_REGION => {
                menu.notice_drawn(crate::menu::profile::Place::HuntOverlay);
                c.fill(r, BOX);
                c.text_centered(font, r, 18.0, AMBER, &lines[0]);
            }
            CROSS_H | CROSS_V => c.fill(r, v.hunt.scope_cross_rgba()),
            HEALTH => {
                if let Some(bar) = v.hunt.health_bar() {
                    // From the region's corner, past the 1.5 unit edge.
                    let at = bar.rects_at(r.x + 1.5, r.y, WIDTH * 0.25, HEIGHT);
                    for ([x, y, w, h], [red, green, blue]) in [(at.back, HEALTH_BAR_BACK), (at.fill, bar.rgb())] {
                        c.fill(rect(x, y, w, h), [red, green, blue, HEALTH_BAR_ALPHA]);
                    }
                }
            }
            SIDE_L | SIDE_R => c.fill(r, SHADOW),
            SCOPE_L | SCOPE_R => {
                if self.scope.is_none() {
                    self.scope = scope_pixels(menu);
                }
                if let Some(px) = &self.scope {
                    c.blit_px((r.x * SCALE) as usize, (r.y * SCALE) as usize, SCOPE_TEX.0, px);
                }
            }
            MAP => {
                let base = self.map_base.get_or_insert_with(|| map_base(menu, v.area));
                let (x0, y0) = ((r.x * SCALE) as usize, (r.y * SCALE) as usize);
                c.blit_px(x0, y0, FRAME.0, base);
                let (ox, oy) = (x0 as i32 + FRAME_MAP.0, y0 as i32 + FRAME_MAP.1);
                if v.map_mobile {
                    // The mobile game's: a yellow frame and view cone.
                    let y = [255, 217, 26, 255];
                    c.fill_px(ox - 2, oy - 2, 260, 2, y);
                    c.fill_px(ox - 2, oy + 256, 260, 2, y);
                    c.fill_px(ox - 2, oy, 2, 256, y);
                    c.fill_px(ox + 256, oy, 2, 256, y);
                    let p = &v.hunt.player;
                    let (cx, cy) = (p.x / 1024.0, p.z / 1024.0);
                    let half = libm::atanf(0.8);
                    let rr = MAP_RANGE as i32 + 1;
                    for dy in -rr..=rr {
                        for dx in -rr..=rr {
                            let (fx, fy) = (dx as f32, dy as f32);
                            if fx * fx + fy * fy > MAP_RANGE * MAP_RANGE {
                                continue;
                            }
                            // Ahead is -z on the map (up): the yaw from north.
                            let a = libm::atan2f(fx, -fy) - p.alpha;
                            let a = libm::atan2f(libm::sinf(a), libm::cosf(a));
                            if a.abs() <= half {
                                c.fill_px(ox + cx as i32 + dx, oy + cy as i32 + dy, 1, 1, [255, 217, 26, 115]);
                            }
                        }
                    }
                }
                for (x, y, col) in map_dots(v) {
                    c.fill_px(ox + x, oy + y, if col[3] == 254 { 1 } else { 2 }, if col[3] == 254 { 1 } else { 2 }, [col[0], col[1], col[2], 255]);
                }
            }
            HINTS => {
                let size = 18.0;
                let parts: Vec<&str> = lines[0].split('\u{1}').collect();
                let w = parts.iter().map(|t| measure(font, size, t)).sum::<f32>() + 24.0;
                let k = (r.w / w).min(1.0);
                let b = rect(r.x + (r.w - w * k) * 0.5, r.y + 4.0, w * k, r.h - 8.0);
                c.fill(b, BOX);
                let mut x = b.x + 12.0 * k;
                for (n, t) in parts.iter().enumerate() {
                    x += c.text(font, x, b.y + (b.h - size * k) * 0.5, size * k, if n % 2 == 0 { GOLD } else { LIGHT }, t);
                }
            }
            PLAQUE => {
                let pic = if v.hunt.opts.trophy { PIC_PLAQUE_ROOM } else { PIC_PLAQUE_HUNT };
                let (w, h) = plaque_size(menu, v);
                let k = w / 210.0;
                match menu.picture(pic) {
                    Some(img) => {
                        let src = rect(0.0, 0.0, img.w as f32, img.h as f32);
                        c.image_cached(&mut menu.tiles().borrow_mut(), 1000 + pic as u32, img, src, rect(r.x, r.y, w, h), crate::ui::Clip::None, 1.0)
                    }
                    None => {
                        c.fill(rect(r.x, r.y, w, h), [40, 32, 20, 255]);
                        c.frame(rect(r.x, r.y, w, h), 2.0, [120, 100, 60, 255]);
                    }
                }
                // Label grey, value yellow, a black shadow (`DrawTrophyText`).
                let avail = w - 28.0 * k;
                for (i, line) in lines.iter().enumerate() {
                    let base = 9.5 * k;
                    let plain: String = line.chars().filter(|&ch| ch != '\u{1}').collect();
                    let size = base.min(base * avail / measure(font, base, &plain).max(1.0));
                    let mut x = r.x + 14.0 * k;
                    let y = r.y + (11.0 + 16.0 * i as f32) * k;
                    // Parts alternate label / value, split by \u{1}.
                    for (n, part) in line.split('\u{1}').enumerate() {
                        let col = if n % 2 == 0 { GREY } else { YELLOW };
                        c.text(font, x + 1.0, y + 1.0, size, SHADOW, part);
                        x += c.text(font, x, y, size, col, part);
                    }
                }
            }
            KILL | STATUS => {
                let size = 20.0;
                let (bw, bh) = box_size(menu, lines, size);
                // Right-aligned in its region (the kill notice hugs the right
                // edge of the screen).
                let b = rect(r.x + r.w - bw, r.y, bw, bh);
                c.fill(b, BOX);
                for (i, l) in lines.iter().enumerate() {
                    let col = if region == STATUS || i == 1 { GOLD } else { LIGHT };
                    c.text(font, b.x + 12.0, b.y + 8.0 + i as f32 * 26.0, size, col, l);
                }
            }
            // The countdown: the seconds over the warning.
            PROMPT if lines.len() == 2 => {
                let b = rect(r.x + 90.0, r.y + 2.0, r.w - 180.0, r.h - 4.0);
                c.fill(b, BOX);
                c.text_centered(font, rect(b.x, b.y + 2.0, b.w, 32.0), 26.0, GOLD, &lines[0]);
                c.text_centered(font, rect(b.x, b.y + 36.0, b.w, 20.0), 17.0, LIGHT, &lines[1]);
            }
            _ => {
                let size = if region == MESSAGE { 34.0 } else { 24.0 };
                let w = measure(font, size, &lines[0]).min(r.w - 24.0) + 32.0;
                let b = rect(r.x + (r.w - w) * 0.5, r.y + 4.0, w, r.h - 8.0);
                c.fill(b, BOX);
                let col = if region == MESSAGE || v.ask.is_some() || v.hunt.exit_prompt || v.hunt.paused { GOLD } else { LIGHT };
                c.text_centered(font, b, size, col, &lines[0]);
            }
        }
    }

    /// Where a visible region's pixels are (texture, logical units at
    /// `SCALE`) and where they go on the screen (logical 1280x720).
    fn place(&self, menu: &Menu, v: &View, region: usize, lines: &[String]) -> (Rect, Rect) {
        let r = REGIONS[region];
        match region {
            PLAQUE => {
                let (w, h) = plaque_size(menu, v);
                let src = rect(r.x, r.y, w, h);
                let x = if v.hunt.opts.trophy { WIDTH - w - 16.0 } else { (WIDTH - w) * 0.5 };
                (src, rect(x, HEIGHT - h - 12.0, w, h))
            }
            MAP => {
                // The PC's: centred, at twice the original's size on 1080 lines.
                let (w, h) = (FRAME.0 as f32 * 2.0 / SCALE, FRAME.1 as f32 * 2.0 / SCALE);
                (r, rect((WIDTH - w) * 0.5, HEIGHT * 0.5 - (FRAME.1 as f32 * 0.5 + 6.0) * 2.0 / SCALE, w, h))
            }
            HINTS => (r, rect((WIDTH - r.w) * 0.5, HEIGHT - r.h - 4.0, r.w, r.h)),
            NOTICE_REGION => (r, rect(12.0, HEIGHT - r.h - 4.0, r.w, r.h)),
            // The original's place: a quarter long, a twentieth in from the
            // right, a fortieth down.
            HEALTH => (r, rect(WIDTH * 0.7 - 1.5, HEIGHT / 40.0, r.w, r.h)),
            // As tall as the screen, the right half mirrored (a source
            // read right to left); half a texel in from the edges, which
            // border cleared texels.
            SCOPE_L | SCOPE_R => {
                let e = 0.5 / SCALE;
                let src = rect(r.x + e, r.y + e, r.w - 2.0 * e, r.h - 2.0 * e);
                let half = HEIGHT * r.w / r.h;
                if region == SCOPE_L {
                    (src, rect(WIDTH * 0.5 - half, 0.0, half, HEIGHT))
                } else {
                    (rect(src.x + src.w, src.y, -src.w, src.h), rect(WIDTH * 0.5, 0.0, half, HEIGHT))
                }
            }
            SIDE_L | SIDE_R => {
                let side = (WIDTH * 0.5 - HEIGHT * SCOPE_TEX.0 as f32 / SCOPE_TEX.1 as f32).max(0.0) + 1.0;
                let src = rect(r.x + 2.0, r.y + 2.0, 4.0, 4.0);
                (src, rect(if region == SIDE_L { 0.0 } else { WIDTH - side }, 0.0, side, HEIGHT))
            }
            CROSS_H | CROSS_V => {
                // The patch's middle (no blending with its cleared edge);
                // bars a twelfth of the width each way, one pixel thick.
                let src = rect(r.x + 2.0, r.y + 2.0, 4.0, 4.0);
                let [x, y] = v.cross.unwrap_or([0.0, 0.0]);
                let (sx, sy) = ((x + 1.0) * 0.5 * WIDTH, (1.0 - y) * 0.5 * HEIGHT);
                let (w, t) = (WIDTH / 12.0, 1.0);
                let dst = if region == CROSS_H { rect(sx - w, sy, 2.0 * w, t) } else { rect(sx, sy - w, t, 2.0 * w) };
                (src, dst)
            }
            KILL | STATUS => {
                let (bw, bh) = box_size(menu, lines, 20.0);
                let src = rect(r.x + r.w - bw, r.y, bw, bh);
                // The notice above the corner HUD (weapon and ammo); the
                // survival's wave top right, under the health bar.
                let top = if v.hunt.health_bar().is_some() { 32.0 } else { 16.0 };
                let y = if region == KILL { HEIGHT * 0.87 - bh - 8.0 } else { top };
                (src, rect(WIDTH - bw - 16.0, y, bw, bh))
            }
            // The countdown stays at the top, clear of the hunt.
            PROMPT if lines.len() == 2 => (r, rect((WIDTH - r.w) * 0.5, 20.0, r.w, r.h)),
            _ => {
                let y = if region == MESSAGE { HEIGHT * 0.25 - r.h * 0.5 } else { HEIGHT * 0.40 };
                (r, rect((WIDTH - r.w) * 0.5, y, r.w, r.h))
            }
        }
    }
}

fn box_size(menu: &Menu, lines: &[String], size: f32) -> (f32, f32) {
    let w = lines.iter().map(|l| measure(menu.font(), size, l)).fold(0.0, f32::max) + 24.0;
    (w.min(REGIONS[KILL].w), lines.len() as f32 * 26.0 + 14.0)
}

/// The plaque picture's size on the screen: the original's 210 wide
/// (`TROPHY_G.TGA` 210x106, `TROPHY.TGA` 210x124), a third bigger.
fn plaque_size(menu: &Menu, v: &View) -> (f32, f32) {
    let pic = if v.hunt.opts.trophy { PIC_PLAQUE_ROOM } else { PIC_PLAQUE_HUNT };
    let (w, h) = menu.picture(pic).map_or((210.0, 106.0), |i| (i.w as f32, i.h as f32));
    let k = 280.0 / w;
    (280.0, (h * k).min(REGIONS[PLAQUE].h))
}

/// `DrawTrophyText`: the trophy's record, label and value parts split by
/// `\u{1}`.
fn plaque_lines(v: &View, slot: usize) -> Option<Vec<String>> {
    let b = v.hunt.room.bodies.get(slot)?;
    let info = v.hunt.herd.species.get(usize::try_from(b.ctype).ok()?).map(|s| &s.info)?;
    let weapon = usize::try_from(b.weapon).map_or("", |w| v.menu.weapon_name(w));
    let (sc, us) = (b.scale, v.units_us);
    let (weight, len, range) = if us {
        (format!("{:.2}t", info.mass * sc * sc / 0.907), format!("{:.2}ft", info.length * sc / 0.3), format!("{:.1}ft", b.range / 0.3))
    } else {
        (format!("{:.2}T", info.mass * sc * sc), format!("{:.2}m", info.length * sc), format!("{:.1}m", b.range))
    };
    let (d, m, y) = (b.date & 255, (b.date >> 10) & 255, b.date >> 20);
    let date = if us { format!("{m}.{d}.{y}") } else { format!("{d}.{m}.{y}") };
    let time = format!("{}:{:02}", (b.time >> 10) & 255, b.time & 255);
    let lock = if b.locked() { "  (locked)" } else { "" };
    let area = v.menu.area_numbered(b.area());
    Some(alloc::vec![
        format!("Name: \u{1}{}{lock}", info.name),
        format!("Weight: \u{1}{weight}  \u{1}Length: \u{1}{len}"),
        format!("Weapon: \u{1}{weapon}  \u{1}Score: \u{1}{}", b.score),
        format!("Range: \u{1}{range}  \u{1}Area: \u{1}{area}"),
        format!("Date: \u{1}{date}  \u{1}Time: \u{1}{time}"),
    ])
}

/// The whole texture, in logical units.
fn whole() -> Rect {
    rect(0.0, 0.0, TEX_W as f32 / SCALE, TEX_H as f32 / SCALE)
}

/// With the DHC OS look, the countdown to leaving in two lines (the
/// original look says "Leaving the hunt...").
fn evacuation(v: &View) -> Option<Vec<String>> {
    if !v.menu.dhc_terminal() {
        return None;
    }
    let c = countdown(v.hunt)?;
    let seconds = format!("{}   {} seconds left", c.title, c.seconds);
    Some(alloc::vec![seconds, String::from(c.note)])
}

/// The question waiting for A / B, or the trophy room's controls.
fn prompt(v: &View) -> Option<String> {
    let h = v.hunt;
    if h.health <= 0 {
        return None;
    }
    if v.notice.leaving {
        return Some(String::from("Leaving the hunt..."));
    }
    if h.exit_prompt {
        return Some(String::from(if h.survival.is_some() { "End the survival?   A: yes   B: no   Y: restart" } else { "Leave the hunt?   A: yes   B: no   Y: restart" }));
    }
    if h.paused {
        return Some(String::from("Paused   D-pad Right: resume   +: leave"));
    }
    if let Some((_, ms)) = h.teleport.pending {
        return Some(format!("Teleporting in {}", (ms + 999) / 1000));
    }
    if !h.opts.trophy {
        return None;
    }
    let locked = h.trophy_body.and_then(|s| h.room.bodies.get(s)).is_some_and(|b| b.locked());
    Some(String::from(match v.ask {
        Some(Ask::Remove) => "Remove this trophy?   A: yes   B: no",
        Some(Ask::Lock) if locked => "Unlock this trophy?   A: yes   B: no",
        Some(Ask::Lock) => "Lock this trophy (it can't be removed)?   A: yes   B: no",
        None if h.trophy_body.is_some() => "ZL / ZR: move   X: remove   Y: lock   +: leave",
        None => "+: leave the trophy room",
    }))
}

// Six vertices: `src` (texture, logical units at SCALE) shown at `dst`
// (screen, logical 1280x720).
fn quad(pos: &mut [f32], uv: &mut [f32], src: Rect, dst: Rect) {
    let (x0, x1) = (dst.x / WIDTH * 2.0 - 1.0, (dst.x + dst.w) / WIDTH * 2.0 - 1.0);
    let (y0, y1) = (1.0 - dst.y / HEIGHT * 2.0, 1.0 - (dst.y + dst.h) / HEIGHT * 2.0);
    let (u0, u1) = (src.x * SCALE / TEX_W as f32, (src.x + src.w) * SCALE / TEX_W as f32);
    let (v0, v1) = (src.y * SCALE / TEX_H as f32, (src.y + src.h) * SCALE / TEX_H as f32);
    let corners = [(x0, y0, u0, v0), (x1, y0, u1, v0), (x1, y1, u1, v1), (x0, y0, u0, v0), (x1, y1, u1, v1), (x0, y1, u0, v1)];
    for (i, (x, y, u, v)) in corners.into_iter().enumerate() {
        pos[i * 4..i * 4 + 4].copy_from_slice(&[x, y, 0.0, 1.0]);
        uv[i * 4..i * 4 + 4].copy_from_slice(&[u, v, 1.0, 0.0]);
    }
}

/// A canvas over the overlay texture.
pub fn canvas(px: &mut [u8], pitch: usize) -> Canvas<'_> {
    Canvas::with_scale(px, pitch, TEX_W, TEX_H, SCALE)
}

/// The frame (`MAPFRAME.TGA`) with the area's overview (`Hunt::map_image`)
/// painted in at (11, 23), as `GenerateMapImage` does.
fn map_base(menu: &Menu, area: &Area) -> Vec<Rgba> {
    let mut px = match menu.picture(PIC_MAP_FRAME).filter(|i| (i.w, i.h) == FRAME) {
        Some(img) => img.px.clone(),
        None => alloc::vec![[24, 30, 22, 255]; FRAME.0 * FRAME.1],
    };
    let map = Hunt::map_image(area);
    for y in 0..256 {
        for x in 0..256 {
            let i = (y + FRAME_MAP.1 as usize) * FRAME.0 + x + FRAME_MAP.0 as usize;
            px[i] = c2_core::color::rgb555_to_rgba8(map[y * 256 + x], 255);
        }
    }
    px
}

/// The map's dots, in overview pixels: the view range (the original's
/// dotted ring, or the mobile game's yellow line), the radar's animals (the
/// picked ones green, other huntables blue) and the hunter (red; yellow in
/// the mobile look). Alpha 254 marks a one-pixel dot.
fn map_dots(v: &View) -> Vec<(i32, i32, Rgba)> {
    let h = v.hunt;
    let p = &h.player;
    let (cx, cy) = (((p.x as i32 / 512) * 2) as f32 / 4.0, ((p.z as i32 / 512) * 2) as f32 / 4.0);
    let mut out = Vec::new();
    let (ring, n) = if v.map_mobile { ([255, 217, 26, 254], 128) } else { ([0, 143, 0, 254], 48) };
    for i in 0..n {
        let a = i as f32 / n as f32 * core::f32::consts::TAU;
        let (x, y) = (cx + libm::cosf(a) * MAP_RANGE, cy + libm::sinf(a) * MAP_RANGE);
        out.push((x as i32 + 1, y as i32 + 1, [0, 31, 0, 254]));
        out.push((x as i32, y as i32, ring));
    }
    // `Hunt::radar_dot`, shared with the other front ends: picked animals
    // green, authored marks in their colour (a "?" when `Mystery`), other
    // huntables blue, a tracker hit in its own colour.
    for c in h.herd.chars.iter() {
        let Some(d) = h.radar_dot(c, false) else { continue };
        if d.kind != RadarKind::Tracked && (!h.opts.radar || c.health <= 0) {
            continue;
        }
        let col = match (d.rgb, d.kind) {
            (Some([r, g, b]), _) => [r, g, b, 255],
            (None, RadarKind::Picked) => [0, 247, 0, 255],
            (None, _) => [51, 140, 255, 255],
        };
        let (x, y) = ((c.pos[0] / 1024.0) as i32, (c.pos[2] / 1024.0) as i32);
        if d.mystery {
            out.extend(MYSTERY_PIXELS.iter().map(|&(gx, gy)| (x + gx, y + gy, col)));
        } else {
            out.push((x, y, col));
        }
    }
    out.push((cx as i32 + 1, cy as i32 + 1, [64, 0, 0, 255]));
    out.push((cx as i32, cy as i32, if v.map_mobile { [255, 217, 26, 255] } else { [247, 0, 0, 255] }));
    out
}

/// The controls along the bottom (button, action, ... split by `\u{1}`), as
/// the PC's hint bar; none over the plaque, a question or the map.
fn hints(v: &View) -> Option<String> {
    let h = v.hunt;
    if !v.hints || h.health <= 0 || h.exit_prompt || h.paused || v.map || h.trophy_body.is_some() {
        return None;
    }
    let armed = !h.weapons.info.is_empty();
    let mut parts: Vec<(&str, &str)> = Vec::new();
    if h.opts.trophy {
        parts.extend([("L stick ", "Walk   "), ("R stick ", "Look   "), ("+ ", "Leave")]);
    } else {
        if armed {
            parts.extend([("ZR ", "Fire   "), ("ZL ", "Holster   "), ("Y ", "Next gun   ")]);
        }
        if h.survival.is_none() {
            parts.extend([("X ", "Call   "), ("Down ", "Animal   ")]);
        }
        parts.extend([("A ", "Jump   "), ("B ", "Sprint   "), ("Up ", "Crouch   "), ("R ", "Map   "), ("+ ", "Menu")]);
    }
    Some(parts.iter().map(|(b, a)| format!("{b}\u{1}{a}")).collect::<Vec<_>>().join("\u{1}"))
}
