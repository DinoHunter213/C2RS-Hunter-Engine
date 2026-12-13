#include "ffi_layout.h"
#include <coreinit/debug.h>
#include <coreinit/cache.h>
#include <coreinit/screen.h>
#include <sndcore2/core.h>
#include <sndcore2/voice.h>
#include <gx2/clear.h>
#include <gx2/draw.h>
#include <gx2/display.h>
#include <gx2/swap.h>
#include <gx2/state.h>
#include <gx2/event.h>
#include <gx2/registers.h>
#include <gx2/shaders.h>
#include <gx2/texture.h>
#include <gx2/surface.h>
#include <gx2/sampler.h>
#include <gx2/utils.h>
#include <gx2/mem.h>
#include <gx2r/buffer.h>
#include <gx2r/draw.h>
#include <whb/gfx.h>
#include <coreinit/filesystem.h>
#include <coreinit/thread.h>
#include <coreinit/time.h>
#include <coreinit/title.h>
#include <coreinit/memory.h>
#include <sysapp/launch.h>
#include <malloc.h>
#include <math.h>
#include <padscore/kpad.h>
#include <proc_ui/procui.h>
#include <padscore/wpad.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <vpad/input.h>
#include <whb/log.h>
#include <whb/log_console.h>
#include <whb/proc.h>
#include <whb/sdcard.h>

extern const unsigned char c2_sample_shader[];
extern const unsigned char c2_opaque_shader[];
extern const unsigned char c2_menu_shader[];
extern int32_t c2_sky_texture(void *, uint8_t *, uint32_t);
extern uint32_t c2_sky_vertices(void *, float *, float *);
extern void c2_fog_color(void *, float *);
extern uint32_t c2_daylight(void *, float *, float *);
static float world_daylight[4] = {0, 0, 1, 1};
static float world_flashlight = 0;
extern int32_t c2_map_texture(void *, uint8_t *, uint32_t);
extern void c2_map_player(void *, float *, float *, float *, float *);
extern uint32_t c2_water_vertices(void *, float *, float *);
extern int32_t c2_scenery_atlas(void *, uint8_t *, uint32_t);
extern uint32_t c2_scenery_vertices(void *, float *, float *, uint32_t);
typedef struct { uint32_t first, count; } SceneryRange;
extern int32_t c2_scenery_resident_prepare(void *, int32_t, float *, float *, uint32_t, SceneryRange *, uint32_t, uint32_t *);
extern uint32_t c2_scenery_resident_ranges(void *, SceneryRange *, uint32_t, uint32_t *);
extern uint32_t c2_terrain_resident_update(void *, int32_t, float *, float *, float *, float *, SceneryRange *, uint32_t, uint32_t *);
extern void c2_terrain_resident_ranges(void *, SceneryRange *, SceneryRange *, uint32_t, uint32_t *, uint32_t *, uint32_t *, uint32_t *);
extern int32_t c2_hunt_load(void *, uint32_t, void **);
extern uint32_t c2_hunt_outcome(void *);
extern void c2_hunt_finish(void *, void *, uint32_t);
extern void c2_set_clock(void *, int32_t, int32_t, int32_t, int32_t, int32_t);
extern uint32_t c2_death_active(void *);
extern float c2_hunt_zoom(void *);
extern float c2_water_time(void *);
extern int32_t c2_actor_atlas(void *, uint8_t *, uint32_t);
extern uint32_t c2_actor_vertices(void *, float *, float *, uint32_t, uint32_t);
extern int32_t c2_sound_clip(void *, uint32_t, uint32_t, const uint8_t **, uint32_t *);
extern uint32_t c2_sound_kinds(void *);
extern uint32_t c2_weapon_count(void *);
extern uint32_t c2_weapon_transparent_start(void);
extern uint32_t c2_shadow_start(void);
extern int32_t c2_weapon_label(void *, uint32_t, char *, uint32_t);
extern uint32_t c2_call_count(void *);
extern uint32_t c2_call_page(void *);
extern int32_t c2_call_at(void *, uint32_t, uint32_t);
extern int32_t c2_call_label(void *, uint32_t, char *, uint32_t);
extern void c2_set_radar(void *, uint32_t);
extern uint32_t c2_radar_blips(void *, RadarBlip *, uint32_t);
extern void c2_hud_state(void *, HudState *);
extern uint32_t c2_hunt_dead(void *, uint32_t *, uint32_t *);
extern int32_t c2_restart_hunt(void *, uint32_t);
extern int32_t c2_icon_atlas(void *, uint8_t *, uint32_t, uint32_t, uint32_t);
extern void c2_scenery_camera(void *, float *);
extern void c2_static_view_key(void *, float *);
extern int32_t c2_terrain_atlas(void *, uint8_t *, uint32_t);
extern uint32_t c2_terrain_vertices(void *, float *, float *);
extern void c2_move_tick(void *, float, float, float, float, uint32_t, Snapshot *);
extern void c2_move_destroy(void *);
void *c2_move_alloc(size_t n, size_t a) {
    if (a < sizeof(void *)) a = sizeof(void *);
    void *p = memalign(a, n);
    if (!p) OSReport("C2 out of memory: %u bytes (align %u)\n", (unsigned)n, (unsigned)a);
    return p;
}
void c2_move_free(void *p) { free(p); }
void c2_move_panic(const char *message);
/* GPU timestamps (gx2.rpl; not in WUT's headers). */
extern void GX2SampleBottomGPUCycle(uint64_t *result);
extern uint64_t GX2GPUTimeToCPUTime(uint64_t time);
void c2_hunt_stage(uint32_t stage) { OSReport("C2 hunt diagnostic stage %u\n", stage); }
void c2_hunt_values(uint32_t toggle, uint32_t hidden, uint32_t underwater, int32_t health, uint32_t active) {
    OSReport("C2 binoculars toggle %u hidden %u underwater %u health %d active %u\n", toggle, hidden, underwater, health, active);
}
typedef struct { int16_t *samples; uint32_t count; } AudioClip;
/* The hunt's sounds by kind and slot (lib.rs KIND_*): effects, calls,
 * random sounds, ambient loops, the carried weapons, the characters. */
enum { AUDIO_FX = 0, AUDIO_AMBIENT = 3, AUDIO_SLOTS = 128 };
static AudioClip *audio_clips;
static uint32_t audio_kinds;
static AXVoice *audio_voices[8];
static AXVoice *ambient_voice;
static int32_t audio_owner[8];
static uint32_t audio_kind[8], audio_slot[8];
static bool audio_initialized;
static int ambient_active;
static int32_t ambient_zone;
static float ambient_gain;
static void audio_init(void *sim) {
    AXInitParams params = {0}; params.renderer = AX_INIT_RENDERER_48KHZ; params.pipeline = AX_INIT_PIPELINE_SINGLE;
    AXInitWithParams(&params);
    if (!AXIsInit()) { OSReport("C2 audio initialization failed\n"); return; }
    audio_initialized = true;
    audio_kinds = c2_sound_kinds(sim);
    audio_clips = calloc((size_t)audio_kinds * AUDIO_SLOTS, sizeof(AudioClip));
    if (!audio_clips) audio_kinds = 0;
    for (uint32_t kind = 0; kind < audio_kinds; ++kind) for (uint32_t slot = 0; slot < AUDIO_SLOTS; ++slot) {
        const uint8_t *src = NULL; uint32_t len = 0;
        if (c2_sound_clip(sim, kind, slot, &src, &len) || len < 2) continue;
        int16_t *samples = memalign(64, len);
        if (!samples) continue;
        for (uint32_t n = 0; n < len / 2; ++n) samples[n] = (int16_t)((uint16_t)src[n * 2] | ((uint16_t)src[n * 2 + 1] << 8));
        DCFlushRange(samples, len);
        audio_clips[kind * AUDIO_SLOTS + slot] = (AudioClip){samples, len / 2};
    }
    for (unsigned i = 0; i < 8; ++i) { audio_voices[i] = AXAcquireVoice(31, NULL, NULL); audio_owner[i] = -1; }
    ambient_voice = AXAcquireVoice(31, NULL, NULL);
}
void c2_stop_animal(uint32_t index) {
    if (!audio_initialized) return;
    for (unsigned i = 0; i < 8; ++i) if (audio_voices[i] && audio_owner[i] == (int32_t)index) {
        AXVoiceBegin(audio_voices[i]); AXSetVoiceState(audio_voices[i], AX_VOICE_STATE_STOPPED); AXVoiceEnd(audio_voices[i]);
        audio_owner[i] = -1;
    }
}
void c2_play_sound(uint32_t kind, uint32_t slot, int32_t owner, float left, float right) {
    if (!audio_initialized || kind >= audio_kinds || slot >= AUDIO_SLOTS) return;
    if (left <= 0.0f && right <= 0.0f) return;
    AudioClip *clip = &audio_clips[kind * AUDIO_SLOTS + slot]; if (!clip->samples || !clip->count) return;
    AXVoice *voice = NULL; unsigned voice_index = 0;
    for (unsigned i = 0; i < 8; ++i) if (audio_voices[i] && !AXIsVoiceRunning(audio_voices[i])) { voice = audio_voices[i]; voice_index = i; break; }
    if (!voice) return;
    audio_owner[voice_index] = owner;
    audio_kind[voice_index] = kind; audio_slot[voice_index] = slot;
    AXVoiceOffsets offsets = {0}; offsets.dataType = AX_VOICE_FORMAT_LPCM16; offsets.data = clip->samples; offsets.endOffset = clip->count - 1;
    AXVoiceVeData ve = {0x8000, 0};
    AXVoiceDeviceMixData mix[6] = {0};
    mix[0].bus[0].volume = (uint16_t)(fminf(fmaxf(left, 0.0f), 1.0f) * 32768.0f);
    mix[1].bus[0].volume = (uint16_t)(fminf(fmaxf(right, 0.0f), 1.0f) * 32768.0f);
    AXVoiceBegin(voice);
    AXSetVoiceOffsets(voice, &offsets); AXSetVoiceVe(voice, &ve);
    AXSetVoiceDeviceMix(voice, AX_DEVICE_TYPE_TV, 0, mix); AXSetVoiceDeviceMix(voice, AX_DEVICE_TYPE_DRC, 0, mix);
    AXSetVoiceSrcType(voice, AX_VOICE_SRC_TYPE_LINEAR); AXSetVoiceSrcRatio(voice, 22050.0f / (float)AXGetInputSamplesPerSec());
    AXSetVoiceState(voice, AX_VOICE_STATE_PLAYING); AXVoiceEnd(voice);
}
void c2_set_ambient(int32_t zone, float gain) {
    if (!audio_initialized || !ambient_voice) return;
    AXVoiceBegin(ambient_voice);
    AXSetVoiceState(ambient_voice, AX_VOICE_STATE_STOPPED);
    AudioClip *clip = audio_kinds <= AUDIO_AMBIENT ? NULL : zone < 0 ? &audio_clips[AUDIO_FX * AUDIO_SLOTS + 6] : zone < AUDIO_SLOTS ? &audio_clips[AUDIO_AMBIENT * AUDIO_SLOTS + zone] : NULL;
    ambient_active = clip && clip->count; ambient_zone = zone; ambient_gain = gain;
    if (clip && clip->count) {
        AXVoiceOffsets offsets = {0}; offsets.dataType = AX_VOICE_FORMAT_LPCM16;
        offsets.loopingEnabled = AX_VOICE_LOOP_ENABLED; offsets.data = clip->samples; offsets.endOffset = clip->count - 1;
        AXVoiceVeData ve = {0x8000, 0}; AXVoiceDeviceMixData mix[6] = {0};
        mix[0].bus[0].volume = mix[1].bus[0].volume = (uint16_t)(fminf(fmaxf(gain, 0.0f), 1.0f) * 32768.0f);
        AXSetVoiceOffsets(ambient_voice, &offsets); AXSetVoiceVe(ambient_voice, &ve);
        AXSetVoiceDeviceMix(ambient_voice, AX_DEVICE_TYPE_TV, 0, mix); AXSetVoiceDeviceMix(ambient_voice, AX_DEVICE_TYPE_DRC, 0, mix);
        AXSetVoiceSrcType(ambient_voice, AX_VOICE_SRC_TYPE_LINEAR); AXSetVoiceSrcRatio(ambient_voice, 22050.0f / (float)AXGetInputSamplesPerSec());
        AXSetVoiceState(ambient_voice, AX_VOICE_STATE_PLAYING);
    }
    AXVoiceEnd(ambient_voice);
}
static void audio_silence(int keep_death_sound) {
    if (!audio_initialized) return;
    for (unsigned i=0;i<8;++i) {
        if (keep_death_sound && audio_kind[i] == AUDIO_FX && audio_slot[i] >= 7) continue;
        if (audio_voices[i]) { AXVoiceBegin(audio_voices[i]); AXSetVoiceState(audio_voices[i], AX_VOICE_STATE_STOPPED); AXVoiceEnd(audio_voices[i]); }
        audio_owner[i] = -1;
    }
    if (ambient_voice) { AXVoiceBegin(ambient_voice); AXSetVoiceState(ambient_voice, AX_VOICE_STATE_STOPPED); AXVoiceEnd(ambient_voice); }
}
static void audio_shutdown(void) {
    if (!audio_initialized) return;
    for (unsigned i = 0; i < 8; ++i) if (audio_voices[i]) { AXSetVoiceState(audio_voices[i], AX_VOICE_STATE_STOPPED); AXFreeVoice(audio_voices[i]); }
    if (ambient_voice) { AXSetVoiceState(ambient_voice, AX_VOICE_STATE_STOPPED); AXFreeVoice(ambient_voice); ambient_voice = NULL; }
    AXQuit();
    for (uint32_t i = 0; audio_clips && i < audio_kinds * AUDIO_SLOTS; ++i) free(audio_clips[i].samples);
    free(audio_clips); audio_clips = NULL; audio_kinds = 0; memset(audio_voices, 0, sizeof(audio_voices));
    memset(audio_kind, 0, sizeof(audio_kind)); memset(audio_slot, 0, sizeof(audio_slot));
    audio_initialized = false;
}

// Compact built-in 5x7 font; unknown characters are blank.
static void audio_resume(void *sim) {
    audio_init(sim);
    if (ambient_active) c2_set_ambient(ambient_zone, ambient_gain);
}
static const char glyph_chars[] = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ.:/-+";
static const uint8_t glyph_rows[][7] = {
{14,17,19,21,25,17,14},{4,12,4,4,4,4,14},{14,17,1,2,4,8,31},{30,1,1,14,1,1,30},{2,6,10,18,31,2,2},{31,16,16,30,1,1,30},{14,16,16,30,17,17,14},{31,1,2,4,8,8,8},{14,17,17,14,17,17,14},{14,17,17,15,1,1,14},
{14,17,17,31,17,17,17},{30,17,17,30,17,17,30},{14,17,16,16,16,17,14},{30,17,17,17,17,17,30},{31,16,16,30,16,16,31},{31,16,16,30,16,16,16},{14,17,16,23,17,17,15},{17,17,17,31,17,17,17},{14,4,4,4,4,4,14},{7,2,2,2,18,18,12},{17,18,20,24,20,18,17},{16,16,16,16,16,16,31},{17,27,21,21,17,17,17},{17,25,21,19,17,17,17},{14,17,17,17,17,17,14},{30,17,17,30,16,16,16},{14,17,17,17,21,18,13},{30,17,17,30,20,18,17},{15,16,16,14,1,1,30},{31,4,4,4,4,4,4},{17,17,17,17,17,17,14},{17,17,17,17,17,10,4},{17,17,17,21,21,21,10},{17,17,10,4,10,17,17},{17,17,10,4,4,4,4},{31,1,2,4,8,16,31},
{0,0,0,0,0,6,6},{0,6,6,0,6,6,0},{1,2,2,4,8,8,16},{0,0,0,31,0,0,0},{0,4,4,31,4,4,0}
};
static void perf_line(GX2Texture *tex, int row, const char *text) {
    uint8_t *pixels = tex->surface.image;
    for (int c = 0; text[c] && c < 42; ++c) {
        const char *g = strchr(glyph_chars, text[c]);
        if (!g) continue;
        size_t index = (size_t)(g - glyph_chars);
        for (int y = 0; y < 7; ++y) for (int x = 0; x < 5; ++x) {
            if (!(glyph_rows[index][y] & (1 << (4-x)))) continue;
            for (int yy = 0; yy < 2; ++yy) for (int xx = 0; xx < 2; ++xx) {
                uint8_t *p = pixels + ((row * 19 + 5 + y * 2 + yy) * tex->surface.pitch + 5 + c * 12 + x * 2 + xx) * 4;
                p[0] = 255; p[1] = 255; p[2] = 255; p[3] = 255;
            }
        }
    }
}
typedef struct { uint64_t frame, wait, terrain, scenery, water, sky, map, draw, present, simulation, actors; uint32_t frames, terrain_v, scenery_v, water_v, actor_v, vsync, tiled_atlases, static_cache_enabled, resident_enabled, resident_active, tv_scaled; } Perf;
static double avg_ms(uint64_t ticks, uint32_t frames) { return frames ? (double)OSTicksToMicroseconds(ticks) / (1000.0 * frames) : 0.0; }
static void perf_update(GX2Texture *tex, const Perf *p) {
    uint8_t *pixels = tex->surface.image;
    for (uint32_t y = 0; y < tex->surface.height; ++y) for (uint32_t x = 0; x < tex->surface.width; ++x) {
        uint8_t *q = pixels + (y * tex->surface.pitch + x) * 4;
        q[0] = 8; q[1] = 16; q[2] = 10; q[3] = 255;
    }
    char line[64];
    snprintf(line, sizeof(line), "AVG MS FRAME %.1f WAIT %.1f", avg_ms(p->frame,p->frames), avg_ms(p->wait,p->frames)); perf_line(tex,0,line);
    snprintf(line, sizeof(line), "CPU TERRAIN %.1f SCENERY %.1f", avg_ms(p->terrain,p->frames), avg_ms(p->scenery,p->frames)); perf_line(tex,1,line);
    snprintf(line, sizeof(line), "CPU WATER %.1f SKY %.1f MAP %.1f", avg_ms(p->water,p->frames), avg_ms(p->sky,p->frames), avg_ms(p->map,p->frames)); perf_line(tex,2,line);
    snprintf(line, sizeof(line), "CPU DRAW %.1f PRESENT %.1f", avg_ms(p->draw,p->frames), avg_ms(p->present,p->frames)); perf_line(tex,3,line);
    snprintf(line, sizeof(line), "CPU SIM %.1f ACTORS %.1f", avg_ms(p->simulation,p->frames),avg_ms(p->actors,p->frames)); perf_line(tex,4,line);
    snprintf(line, sizeof(line), "%c%c%c%c%c T %u S %u A %u", p->vsync ? 'V' : 'N', p->tiled_atlases == 2 ? 'M' : p->tiled_atlases ? 'F' : 'L', p->static_cache_enabled ? 'C' : 'B', p->resident_enabled ? (p->resident_active ? 'R' : 'F') : 'B', p->tv_scaled ? 'S' : 'N', p->terrain_v,p->scenery_v,p->actor_v); perf_line(tex,5,line);
    GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, tex->surface.image, tex->surface.imageSize);
}
#include "menu.h"
#include "call_picker.h"

/* Button edges (either controller) to c2_move_tick bits. A question takes
 * A, B and Y; the trophy room's ZL / ZR / X / Y move, remove and lock. + is
 * the exit prompt, D-pad Right the pause. */
enum { BTN_A = 1, BTN_B = 2, BTN_X = 4, BTN_Y = 8, BTN_UP = 16, BTN_DOWN = 32, BTN_RIGHT = 64,
       BTN_ZL = 128, BTN_ZR = 256, BTN_PLUS = 512 };
static uint32_t hunt_edges(uint32_t b, int prompt, int trophy) {
    uint32_t f = 0;
    if (prompt) {
        if (b & BTN_A) f |= IN_YES;
        if (b & BTN_B) f |= IN_NO;
        if (b & BTN_Y) f |= IN_RESTART;
    } else {
        if (b & BTN_B) f |= 2;
        if (b & BTN_Y) f |= trophy ? IN_TROPHY_LOCK : 4096;
    }
    if (b & BTN_UP) f |= 4;
    if (b & BTN_DOWN) f |= 128;
    if (b & BTN_ZL) f |= trophy ? IN_TROPHY_PREV : 8;
    if ((b & BTN_ZR) && trophy) f |= IN_TROPHY_NEXT;
    if (b & BTN_X) f |= trophy ? IN_TROPHY_REMOVE : 32;
    if (b & BTN_PLUS) f |= IN_ESCAPE;
    if (b & BTN_RIGHT) f |= IN_PAUSE;
    return f;
}
/* Advanced observer mode, and whether D-pad Left is multi ammo's ammo switch
 * or (advanced observer) fly rather than the vsync probe toggle. */
static int free_observer_on(const HuntChoice *m) { return m->observer && m->free_observer && m->mode == MODE_HUNT; }
static int left_is_extra(const HuntChoice *m) {
    return free_observer_on(m) || (m->multi_ammo && m->tranq && m->half_tranq && m->mode == MODE_HUNT && !m->observer);
}
/* The GamePad map's zoom button: HUD texels 448..512 x 64..128, shown at
 * 618..662 x 6..50 of the 854x480 screen. */
static int zoom_hit(int x, int y) { return x >= 610 && x < 670 && y < 58; }
/* The teleport button under a picked spot: HUD texels 256..448 x 64..128,
 * shown at 346..508 x 420..474. */
static int confirm_hit(int x, int y) { return x >= 340 && x < 514 && y >= 412 && y < 480; }
static void hud_update(GX2Texture *tex, const HudState *hud, const char *weapon, const char *unarmed, int zoomed, int menu_button) {
    memset(tex->surface.image, 0, tex->surface.imageSize);
    /* DHC OS: the MENU button (menu_button_hit), "MENU" in a frame. */
    if (menu_button) {
        for (int y = 64; y < 128; ++y) for (int x = 0; x < 128; ++x) {
            int edge = x < 4 || x >= 124 || y < 68 || y >= 124;
            uint8_t *p = (uint8_t *)tex->surface.image + (y * tex->surface.pitch + x) * 4;
            p[0] = edge ? 242 : 0; p[1] = edge ? 217 : 0; p[2] = edge ? 51 : 0; p[3] = 255;
        }
        for (int c = 0; c < 4; ++c) {
            int g = (int)(strchr(glyph_chars, "MENU"[c]) - glyph_chars);
            for (int y = 0; y < 7; ++y) for (int x = 0; x < 5; ++x) if (glyph_rows[g][y] & (1 << (4-x)))
                for (int yy = 0; yy < 4; ++yy) for (int xx = 0; xx < 4; ++xx) {
                    uint8_t *p = (uint8_t *)tex->surface.image + ((82 + y*4 + yy) * tex->surface.pitch + 18 + c*24 + x*4 + xx) * 4;
                    p[0] = 242; p[1] = 217; p[2] = 51; p[3] = 255;
                }
        }
    }
    for (int y = 64; y < 128; ++y) for (int x = 448; x < 512; ++x) {
        int edge = x < 452 || x >= 508 || y < 68 || y >= 124;
        uint8_t *p = (uint8_t *)tex->surface.image + (y * tex->surface.pitch + x) * 4;
        p[0] = edge ? 242 : 0; p[1] = edge ? 217 : 0; p[2] = edge ? 51 : 0; p[3] = 255;
    }
    /* "-" zooms out; "+" back in. */
    int glyph = (int)(strchr(glyph_chars, zoomed ? '+' : '-') - glyph_chars);
    for (int y = 0; y < 7; ++y) for (int x = 0; x < 5; ++x) if (glyph_rows[glyph][y] & (1 << (4-x)))
        for (int yy = 0; yy < 6; ++yy) for (int xx = 0; xx < 6; ++xx) {
            uint8_t *p = (uint8_t *)tex->surface.image + ((75 + y*6 + yy) * tex->surface.pitch + 465 + x*6 + xx) * 4;
            p[0] = 242; p[1] = 217; p[2] = 51; p[3] = 255;
        }
    /* The teleport button: "TELEPORT" in a frame. */
    for (int y = 64; y < 128; ++y) for (int x = 256; x < 448; ++x) {
        int edge = x < 260 || x >= 444 || y < 68 || y >= 124;
        uint8_t *p = (uint8_t *)tex->surface.image + (y * tex->surface.pitch + x) * 4;
        p[0] = edge ? 242 : 0; p[1] = edge ? 217 : 0; p[2] = edge ? 51 : 0; p[3] = 255;
    }
    for (int c = 0; c < 8; ++c) {
        int g = (int)(strchr(glyph_chars, "TELEPORT"[c]) - glyph_chars);
        for (int y = 0; y < 7; ++y) for (int x = 0; x < 5; ++x) if (glyph_rows[g][y] & (1 << (4-x)))
            for (int yy = 0; yy < 3; ++yy) for (int xx = 0; xx < 3; ++xx) {
                uint8_t *p = (uint8_t *)tex->surface.image + ((86 + y*3 + yy) * tex->surface.pitch + 281 + c*18 + x*3 + xx) * 4;
                p[0] = 242; p[1] = 217; p[2] = 51; p[3] = 255;
            }
    }
    char line[40];
    /* Multi ammo: both kinds in place of the name (the HUD shows two rows),
     * the loaded one marked with +. */
    if (weapon && hud->lethal >= 0)
        snprintf(line, sizeof(line), "%sLETHAL:%d %sTRANQ:%d", hud->darts ? "" : "+", hud->lethal, hud->darts ? "+" : "", hud->tranq);
    else if (weapon && hud->mode) snprintf(line, sizeof(line), "%s %d %s", weapon, hud->ammo, hud->mode == 2 ? "FULL" : "SEMI");
    else if (weapon) snprintf(line, sizeof(line), "%s %d", weapon, hud->ammo);
    else snprintf(line, sizeof(line), "%s", unarmed);
    perf_line(tex, 0, line);
    snprintf(line, sizeof(line), "KILLS %u", hud->kills); perf_line(tex, 1, line);
    GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, tex->surface.image, tex->surface.imageSize);
}

#include "stream_upload.h"
#include "map_view.h"
#include "atlas_layout.h"
#include "static_view.h"
#include "tv_target.h"

static FSClient client;
/* The install's folder under wiiu/apps/: named by install.txt in the
 * .wuhb's bundled content (one .wuhb per game, each its own folder on the
 * SD card), else carnivores-probe. */
static char app_folder[64] = "carnivores-probe";
/* 1: running from a .wuhb with install.txt; 0: a plain .rpx. */
static uint32_t app_bundled;
#ifndef C2_BUILD_ID
#define C2_BUILD_ID "unknown"
#endif
static void save_diag(const char *name, const char *call, long status, const char *detail);
static int app_path(char *out, size_t n, const char *name) {
    /* "card:PATH" (recovery copies, menu_profile.rs) is from the card's root. */
    if (!strncmp(name, "card:", 5)) return snprintf(out, n, "%s/%s", WHBGetSdCardMountPath(), name + 5) < (int)n;
    return snprintf(out, n, "%s/wiiu/apps/%s/%s", WHBGetSdCardMountPath(), app_folder, name) < (int)n;
}
static void app_folder_init(void) {
    FSCmdBlock cmd; FSFileHandle file;
    static uint8_t text[64] __attribute__((aligned(64)));
    FSInitCmdBlock(&cmd);
    if (FSOpenFile(&client, &cmd, "/vol/content/install.txt", "r", &file, FS_ERROR_FLAG_ALL) != FS_STATUS_OK) return;
    FSStatus got = FSReadFile(&client, &cmd, text, 1, sizeof(text) - 1, file, 0, FS_ERROR_FLAG_ALL);
    FSCloseFile(&client, &cmd, file, FS_ERROR_FLAG_ALL);
    if (got <= 0) return;
    char name[64]; int n = 0;
    for (int i = 0; i < got && n < 63; ++i) {
        char c = (char)text[i];
        if (c == '\r' || c == '\n') break;
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '-' || c == '_' || c == ' ' || c == '.')) return;
        name[n++] = c;
    }
    if (n == 0 || name[0] == '.') return;
    name[n] = 0;
    memcpy(app_folder, name, (size_t)n + 1);
    app_bundled = 1;
}
/* For Rust (lib.rs SdBackend): a file of the install by its path in the
 * app's folder; its size (-1 if missing), and its bytes into `out`. */
static int sd_relative(char *out, size_t n, const char *path, size_t len) {
    char name[192];
    if (len >= sizeof(name)) return 0;
    memcpy(name, path, len); name[len] = 0;
    return app_path(out, n, name);
}
int64_t c2_sd_size(const char *path, size_t len) {
    char full[256]; FSCmdBlock cmd; FSStat stat;
    if (!sd_relative(full, sizeof(full), path, len)) return -1;
    FSInitCmdBlock(&cmd);
    if (FSGetStat(&client, &cmd, full, &stat, FS_ERROR_FLAG_ALL) != FS_STATUS_OK) return -1;
    return (int64_t)stat.size;
}
/* 0: the file is there; 1: it is not; else the system's error. */
int32_t c2_sd_stat(const char *path, size_t len) {
    char full[256]; FSCmdBlock cmd; FSStat stat;
    if (!sd_relative(full, sizeof(full), path, len)) return -1002;
    FSInitCmdBlock(&cmd);
    FSStatus s = FSGetStat(&client, &cmd, full, &stat, FS_ERROR_FLAG_ALL);
    return s == FS_STATUS_OK ? 0 : s == FS_STATUS_NOT_FOUND ? 1 : (int32_t)s;
}
/* `to` must not exist (sd_disk.rs renames onto free names only). */
int32_t c2_sd_rename(const char *from, size_t from_len, const char *to, size_t to_len) {
    char a[256], b[256]; FSCmdBlock cmd;
    if (!sd_relative(a, sizeof(a), from, from_len) || !sd_relative(b, sizeof(b), to, to_len)) return -1002;
    FSInitCmdBlock(&cmd);
    FSStatus s = FSRename(&client, &cmd, a, b, FS_ERROR_FLAG_ALL);
    save_diag(b, "rename-to", s, "");
    return (int32_t)s;
}
const char *c2_app_folder(void) { return app_folder; }
/* 0: the folder was made, or its name is taken (sd_disk.rs makes parents first). */
int32_t c2_sd_mkdir(const char *path, size_t len) {
    char full[256]; FSCmdBlock cmd;
    if (!sd_relative(full, sizeof(full), path, len)) return -1002;
    FSInitCmdBlock(&cmd);
    FSStatus s = FSMakeDir(&client, &cmd, full, FS_ERROR_FLAG_ALL);
    return s == FS_STATUS_OK || s == FS_STATUS_EXISTS ? 0 : (int32_t)s;
}
int32_t c2_sd_remove(const char *path, size_t len) {
    char full[256]; FSCmdBlock cmd;
    if (!sd_relative(full, sizeof(full), path, len)) return -1002;
    FSInitCmdBlock(&cmd);
    FSStatus s = FSRemove(&client, &cmd, full, FS_ERROR_FLAG_ALL);
    save_diag(full, "remove", s, "");
    return (int32_t)s;
}
int32_t c2_sd_load(const char *path, size_t len, uint8_t *out, uint32_t size) {
    static uint8_t bounce[128 * 1024] __attribute__((aligned(64)));
    char full[256]; FSCmdBlock cmd; FSFileHandle file;
    if (!sd_relative(full, sizeof(full), path, len)) return -1;
    FSInitCmdBlock(&cmd);
    FSStatus s = FSOpenFile(&client, &cmd, full, "r", &file, FS_ERROR_FLAG_ALL);
    if (s != FS_STATUS_OK) return s;
    uint32_t pos = 0;
    while (s == FS_STATUS_OK && pos < size) {
        uint32_t n = size - pos; if (n > sizeof(bounce)) n = sizeof(bounce);
        FSStatus got = FSReadFile(&client, &cmd, bounce, 1, n, file, 0, FS_ERROR_FLAG_ALL);
        if (got < 0) { s = got; break; }
        if ((uint32_t)got != n) { s = -1001; break; }
        memcpy(out + pos, bounce, n);
        pos += n;
    }
    FSCloseFile(&client, &cmd, file, FS_ERROR_FLAG_ALL);
    return s == FS_STATUS_OK ? 0 : (int32_t)s;
}
#include "performance.h"
static void startup_checkpoint(const char *message);
static void lifecycle_checkpoint(const char *message);
static int startup_log_open(void);
/* Rust's progress (lib.rs) and save reports (hunt_end_ffi.rs) into the
 * startup log, or once that is closed the lifecycle log. */
void c2_checkpoint(const char *message, size_t len) {
    char line[160];
    if (len >= sizeof(line)) len = sizeof(line) - 1;
    memcpy(line, message, len); line[len] = 0;
    if (startup_log_open()) startup_checkpoint(line); else lifecycle_checkpoint(line);
}
#include "lifecycle.h"
/* Adds to a file of the install, opened, flushed and closed each time, so
 * it survives a crash (the benchmark's results). 0, or the system's error. */
int32_t c2_sd_append(const char *path, size_t len, const uint8_t *data, uint32_t size) {
    static uint8_t buffer[4096] __attribute__((aligned(64)));
    char full[256]; FSCmdBlock cmd; FSFileHandle file;
    if (!sd_relative(full, sizeof(full), path, len) || size > sizeof(buffer)) return -1002;
    memcpy(buffer, data, size);
    FSInitCmdBlock(&cmd);
    FSStatus s = FSOpenFile(&client, &cmd, full, "a", &file, FS_ERROR_FLAG_ALL);
    if (s != FS_STATUS_OK) return s;
    FSStatus wrote = FSWriteFile(&client, &cmd, buffer, 1, size, file, 0, FS_ERROR_FLAG_ALL);
    FSStatus flushed = FSFlushFile(&client, &cmd, file, FS_ERROR_FLAG_ALL);
    FSStatus closed = FSCloseFile(&client, &cmd, file, FS_ERROR_FLAG_ALL);
    return wrote != (FSStatus)size ? -1001 : flushed != FS_STATUS_OK ? flushed : closed;
}
static void bench_panic(const char *message);
/* A Rust panic: keep the capture's last rows and the message on the SD card,
 * then stop with the message on screen. */
void c2_move_panic(const char *message) {
    OSReport("C2 %s\n", message);
    performance_flush();
    bench_panic(message);
    lifecycle_checkpoint(message);
    /* Kept with logging off too: it costs nothing until the game stops. */
    c2_sd_append("crash.log", 9, (const uint8_t *)message, strlen(message));
    OSFatal(message);
    for (;;) {}
}
/* Flush startup checkpoints to SD so a hardware GPU hang leaves evidence.
 * OSScreen is no longer usable after the handoff to GX2. */
static FSCmdBlock startup_cmd;
static FSFileHandle startup_file;
static int startup_open, startup_console;
static int startup_log_open(void) { return startup_open; }
static void startup_checkpoint(const char *message) {
    OSReport("C2 startup: %s\n", message);
    if (startup_console) { WHBLogPrint(message); WHBLogConsoleDraw(); }
    if (startup_open) {
        uint8_t line[256] __attribute__((aligned(64)));
        int n = snprintf((char *)line, sizeof(line), "%s\n", message);
        if (n > 0 && n < (int)sizeof(line)) {
            FSStatus written = FSWriteFile(&client, &startup_cmd, line, 1, n, startup_file, 0, FS_ERROR_FLAG_NONE);
            if (written == n) FSFlushFile(&client, &startup_cmd, startup_file, FS_ERROR_FLAG_NONE);
        }
    }
}
static void startup_trace_open(void) {
    if (!logging_enabled) return;
    char path[256];
    app_path(path, sizeof(path), "startup.log");
    FSInitCmdBlock(&startup_cmd);
    startup_open = FSOpenFile(&client, &startup_cmd, path, "w", &startup_file, FS_ERROR_FLAG_NONE) == FS_STATUS_OK;
    startup_checkpoint("Hardware startup trace v3; SD mount and FS client: PASS");
    if (!startup_open) startup_checkpoint("WARNING: startup.log could not be opened for writing");
}
static void startup_trace_close(void) {
    if (startup_open) {
        FSCloseFile(&client, &startup_cmd, startup_file, FS_ERROR_FLAG_NONE);
        startup_open = 0;
    }
}
/* Applies the setting at once: opens the logs, or closes them. */
static void set_logging(int on) {
    logging_enabled = on;
    if (on) {
        lifecycle_trace_open();
        exit_log_open();
    } else {
        startup_trace_close();
        lifecycle_trace_close();
        exit_log_close();
    }
}
static int32_t load_file(const char *name, uint8_t **data, uint32_t *len) {
    char path[256]; FSCmdBlock cmd; FSFileHandle file; FSStat stat;
    char checkpoint[128]; snprintf(checkpoint, sizeof(checkpoint), "Reading %s...", name);
    startup_checkpoint(checkpoint);
    if (!app_path(path, sizeof(path), name)) return -1002;
    FSInitCmdBlock(&cmd);
    FSStatus s = FSOpenFile(&client, &cmd, path, "r", &file, FS_ERROR_FLAG_ALL);
    if (s != FS_STATUS_OK) return s;
    s = FSGetStatFile(&client, &cmd, file, &stat, FS_ERROR_FLAG_ALL);
    uint8_t *p = NULL;
    if (s == FS_STATUS_OK && (stat.size == 0 || stat.size > 64u * 1024u * 1024u)) s = -1002;
    if (s == FS_STATUS_OK) { p = memalign(64, (stat.size + 63u) & ~63u); if (!p) s = -1003; }
    uint32_t pos = 0;
    while (s == FS_STATUS_OK && pos < stat.size) {
        uint32_t n = stat.size - pos; if (n > 4096) n = 4096;
        FSStatus got = FSReadFile(&client, &cmd, p + pos, 1, n, file, 0, FS_ERROR_FLAG_ALL);
        if (got < 0) { s = got; break; }
        if ((uint32_t)got != n) { s = -1001; break; }
        pos += n;
    }
    FSStatus closed = FSCloseFile(&client, &cmd, file, FS_ERROR_FLAG_ALL);
    if (s == FS_STATUS_OK && closed != FS_STATUS_OK) s = closed;
    if (s != FS_STATUS_OK) { free(p); return s; }
    *data = p; *len = stat.size;
    snprintf(checkpoint, sizeof(checkpoint), "%s read: PASS (%u bytes)", name, stat.size);
    startup_checkpoint(checkpoint);
    return 0;
}
/* The world's shaders (terrain.vert with terrain.frag, or with
 * terrain_opaque.frag): two vertex streams, position and texture/light, 32
 * bytes a vertex. The camera and the fog (colour, and the mode in w) are
 * uniforms, set per draw: -1 sky, -2 world space with object fog, -3
 * CPU-projected terrain, -4 world space with terrain fog, 0 none. */
typedef struct { WHBGfxShaderGroup group; GX2UniformVar *eye, *angles, *fog, *zoom, *daylight; uint32_t sampler; } WorldShader;
/* The scope's zoom this frame (c2_hunt_zoom), for the world draws only. */
static float world_zoom = 1.0f;
/* The water shimmer's time this frame (c2_water_time). */
static float world_water_t = 0.0f;
static void world_shader_load(WorldShader *w, const unsigned char *gsh) {
    if (!WHBGfxLoadGFDShaderGroup(&w->group, 0, gsh)
        || !WHBGfxInitShaderAttribute(&w->group, "aPosition", 0, 0, GX2_ATTRIB_FORMAT_FLOAT_32_32_32_32)
        || !WHBGfxInitShaderAttribute(&w->group, "aTexLight", 1, 0, GX2_ATTRIB_FORMAT_FLOAT_32_32_32_32)
        || !WHBGfxInitFetchShader(&w->group)) OSFatal("Terrain probe: graphics setup failed");
    w->eye = GX2GetVertexUniformVar(w->group.vertexShader, "uEye");
    w->angles = GX2GetVertexUniformVar(w->group.vertexShader, "uAngles");
    w->fog = GX2GetVertexUniformVar(w->group.vertexShader, "uFog");
    w->zoom = GX2GetVertexUniformVar(w->group.vertexShader, "uZoom");
    w->daylight = GX2GetVertexUniformVar(w->group.vertexShader, "uDaylight");
    if (!w->eye || !w->angles || !w->fog || !w->zoom || !w->daylight) OSFatal("Scenery probe: camera or fog uniforms missing");
    if (w->group.pixelShader->samplerVarCount != 1) OSFatal("Terrain texture probe: shader sampler missing");
    w->sampler = w->group.pixelShader->samplerVars[0].location;
}
static void world_shader_use(const WorldShader *w, const float fog[3], float mode) {
    GX2SetFetchShader(&w->group.fetchShader); GX2SetVertexShader(w->group.vertexShader); GX2SetPixelShader(w->group.pixelShader);
    const float f[4] = {fog[0], fog[1], fog[2], mode};
    GX2SetVertexUniformReg(w->fog->offset, 4, f);
    const float z[4] = {mode < 0.0f ? world_zoom : 1.0f, world_water_t, mode == 0.0f ? 0.0f : world_flashlight, 0.0f};
    GX2SetVertexUniformReg(w->zoom->offset, 4, z);
    const float neutral[4] = {0, 0, 1, 1};
    GX2SetVertexUniformReg(w->daylight->offset, 4, mode == 0.0f ? neutral : world_daylight);
}
static void world_camera(const WorldShader *w, void *sim) {
    float camera[8]; c2_scenery_camera(sim, camera);
    GX2SetVertexUniformReg(w->eye->offset, 4, camera);
    GX2SetVertexUniformReg(w->angles->offset, 4, camera + 4);
}
static void init_quad(GX2RBuffer *pos, GX2RBuffer *attr, const GX2RBuffer *template, const float verts[24], const float uvs[24]) {
    memset(pos, 0, sizeof(*pos)); memset(attr, 0, sizeof(*attr));
    pos->flags = template->flags; pos->elemSize = template->elemSize; pos->elemCount = template->elemCount;
    attr->flags = template->flags; attr->elemSize = template->elemSize; attr->elemCount = template->elemCount;
    if (!GX2RCreateBuffer(pos) || !GX2RCreateBuffer(attr)) OSFatal("HUD: buffer allocation failed");
    float *p = GX2RLockBufferEx(pos, 0), *a = GX2RLockBufferEx(attr, 0);
    if (!p || !a) OSFatal("HUD: buffer lock failed");
    memcpy(p, verts, 24 * sizeof(float)); memcpy(a, uvs, 24 * sizeof(float));
    GX2RUnlockBufferEx(pos, 0); GX2RUnlockBufferEx(attr, 0);
}
static void init_weapon_grid(GX2RBuffer *pos, GX2RBuffer *attr, const GX2RBuffer *template) {
    memset(pos, 0, sizeof(*pos)); memset(attr, 0, sizeof(*attr));
    pos->flags = template->flags; pos->elemSize = template->elemSize; pos->elemCount = 48;
    attr->flags = template->flags; attr->elemSize = template->elemSize; attr->elemCount = 48;
    if (!GX2RCreateBuffer(pos) || !GX2RCreateBuffer(attr)) OSFatal("HUD: weapon grid allocation failed");
    float *p = GX2RLockBufferEx(pos, 0), *a = GX2RLockBufferEx(attr, 0);
    if (!p || !a) OSFatal("HUD: weapon grid lock failed");
    /* Two columns, four rows (c2_icon_atlas's 128x64 cells). */
    for (int slot=0; slot<8; ++slot) {
        float x0=-0.98f+(slot%2)*0.19f, x1=x0+0.19f;
        float y1=0.86f-(slot/2)*(1.72f/4.0f), y0=y1-1.72f/4.0f;
        float u0=(slot%2)*0.25f, u1=u0+0.25f;
        float v0=(slot/2)*0.25f, v1=v0+0.25f;
        float verts[24]={x0,y1,0,1,x1,y1,0,1,x1,y0,0,1,x0,y1,0,1,x1,y0,0,1,x0,y0,0,1};
        float uvs[24]={u0,v0,1,0,u1,v0,1,0,u1,v1,1,0,u0,v0,1,0,u1,v1,1,0,u0,v1,1,0};
        memcpy(p+slot*24,verts,sizeof(verts)); memcpy(a+slot*24,uvs,sizeof(uvs));
    }
    GX2RUnlockBufferEx(pos, 0); GX2RUnlockBufferEx(attr, 0);
}
/* A menu texture at one display's own resolution. */
static void menu_texture(GX2Texture *t, uint32_t width, uint32_t height) {
    memset(t, 0, sizeof(*t));
    t->surface.dim = GX2_SURFACE_DIM_TEXTURE_2D;
    t->surface.width = width; t->surface.height = height; t->surface.depth = 1;
    t->surface.mipLevels = 1; t->surface.format = GX2_SURFACE_FORMAT_UNORM_R8_G8_B8_A8;
    t->surface.aa = GX2_AA_MODE1X; t->surface.use = GX2_SURFACE_USE_TEXTURE;
    t->surface.tileMode = GX2_TILE_MODE_LINEAR_ALIGNED;
    GX2CalcSurfaceSizeAndAlignment(&t->surface);
    t->surface.image = memalign(t->surface.alignment, t->surface.imageSize);
    if (!t->surface.image) OSFatal("Menu: texture allocation failed");
    t->viewNumMips = 1; t->viewNumSlices = 1;
    t->compMap = GX2_COMP_MAP(GX2_SQ_SEL_R, GX2_SQ_SEL_G, GX2_SQ_SEL_B, GX2_SQ_SEL_A);
    GX2InitTextureRegs(t);
}
/* Either controller's newly pressed buttons (or the left stick's pushes) as
 * c2_menu_input and c2_hunt_screens take them. */
static uint32_t vpad_menu_buttons(uint32_t t) {
    uint32_t buttons = 0;
    if (t & (VPAD_BUTTON_UP | VPAD_STICK_L_EMULATION_UP)) buttons |= MENU_UP;
    if (t & (VPAD_BUTTON_DOWN | VPAD_STICK_L_EMULATION_DOWN)) buttons |= MENU_DOWN;
    if (t & (VPAD_BUTTON_LEFT | VPAD_STICK_L_EMULATION_LEFT)) buttons |= MENU_LEFT;
    if (t & (VPAD_BUTTON_RIGHT | VPAD_STICK_L_EMULATION_RIGHT)) buttons |= MENU_RIGHT;
    if (t & VPAD_BUTTON_A) buttons |= MENU_A;
    if (t & VPAD_BUTTON_B) buttons |= MENU_B;
    if (t & VPAD_BUTTON_PLUS) buttons |= MENU_PLUS;
    if (t & VPAD_BUTTON_L) buttons |= MENU_L;
    if (t & VPAD_BUTTON_R) buttons |= MENU_R;
    if (t & VPAD_BUTTON_X) buttons |= MENU_X;
    if (t & VPAD_BUTTON_Y) buttons |= MENU_Y;
    return buttons;
}
static uint32_t pro_menu_buttons(uint32_t t) {
    uint32_t buttons = 0;
    if (t & (WPAD_PRO_BUTTON_UP | WPAD_PRO_STICK_L_EMULATION_UP)) buttons |= MENU_UP;
    if (t & (WPAD_PRO_BUTTON_DOWN | WPAD_PRO_STICK_L_EMULATION_DOWN)) buttons |= MENU_DOWN;
    if (t & (WPAD_PRO_BUTTON_LEFT | WPAD_PRO_STICK_L_EMULATION_LEFT)) buttons |= MENU_LEFT;
    if (t & (WPAD_PRO_BUTTON_RIGHT | WPAD_PRO_STICK_L_EMULATION_RIGHT)) buttons |= MENU_RIGHT;
    if (t & WPAD_PRO_BUTTON_A) buttons |= MENU_A;
    if (t & WPAD_PRO_BUTTON_B) buttons |= MENU_B;
    if (t & WPAD_PRO_BUTTON_PLUS) buttons |= MENU_PLUS;
    if (t & WPAD_PRO_TRIGGER_L) buttons |= MENU_L;
    if (t & WPAD_PRO_TRIGGER_R) buttons |= MENU_R;
    if (t & WPAD_PRO_BUTTON_X) buttons |= MENU_X;
    if (t & WPAD_PRO_BUTTON_Y) buttons |= MENU_Y;
    return buttons;
}
/* Buttons (not the sticks) that, while down, keep a DHC OS screen from
 * taking an answer. */
#define VPAD_SCREEN_HELD (VPAD_BUTTON_A | VPAD_BUTTON_B | VPAD_BUTTON_X | VPAD_BUTTON_Y | VPAD_BUTTON_UP | VPAD_BUTTON_DOWN | \
    VPAD_BUTTON_LEFT | VPAD_BUTTON_RIGHT | VPAD_BUTTON_L | VPAD_BUTTON_R | VPAD_BUTTON_ZL | VPAD_BUTTON_ZR | \
    VPAD_BUTTON_PLUS | VPAD_BUTTON_MINUS | VPAD_BUTTON_STICK_L | VPAD_BUTTON_STICK_R)
#define PRO_SCREEN_HELD (WPAD_PRO_BUTTON_A | WPAD_PRO_BUTTON_B | WPAD_PRO_BUTTON_X | WPAD_PRO_BUTTON_Y | WPAD_PRO_BUTTON_UP | \
    WPAD_PRO_BUTTON_DOWN | WPAD_PRO_BUTTON_LEFT | WPAD_PRO_BUTTON_RIGHT | WPAD_PRO_TRIGGER_L | WPAD_PRO_TRIGGER_R | \
    WPAD_PRO_BUTTON_ZL | WPAD_PRO_BUTTON_ZR | WPAD_PRO_BUTTON_PLUS | WPAD_PRO_BUTTON_MINUS | \
    WPAD_PRO_BUTTON_STICK_L | WPAD_PRO_BUTTON_STICK_R)
#include "menu_screen.h"
/* from_pc.rs: this version runs, so an update to it is done. */
extern void c2_app_confirm(const char *, size_t, uint32_t);
/* The menu was left with MENU_FROM_PC. */
static int menu_left_for_pc;
/* The title and hunt setup (death = 0, returns 1 to hunt) or the death
 * screen (returns HUNT_RESTART or HUNT_MAIN_MENU). Drawn by Rust into a
 * 1920x1080 TV texture and an 854x480 GamePad texture, redrawn on change. */
static int run_menu(void *ui, int death, uint32_t shots, uint32_t kills) {
    c2_menu_open(ui, death, shots, kills);
    MenuScreen screen;
    menu_screen_open(&screen, !death);
    startup_checkpoint("Menu: textures and vertex buffers PASS; initializing controllers...");
    if (!death) { KPADInit(); WPADEnableURCC(TRUE); }
    startup_checkpoint("Menu: controllers initialized; entering frame loop...");
    int menu_touch = 0, dirty = 1, final_frame = 0;
    OSTime input_ready = OSGetTime() + (death ? OSMillisecondsToTicks(400) : 0);
    uint32_t menu_frames = 0, action = MENU_NONE;
    while (app_running()) {
        if (menu_frames == 0) startup_checkpoint("Menu: first frame entered; polling controllers...");
        uint32_t buttons = 0;
        VPADStatus v = {0}; VPADReadError verr = VPAD_READ_NO_SAMPLES;
        int input = OSGetTime() >= input_ready && !final_frame;
        if (VPADRead(VPAD_CHAN_0, &v, 1, &verr) > 0) {
            buttons |= vpad_menu_buttons(v.trigger);
            VPADTouchData touch = {0}; VPADGetTPCalibratedPointEx(VPAD_CHAN_0, VPAD_TP_854X480, &touch, &v.tpNormal);
            int touched = touch.touched && touch.validity == VPAD_VALID;
            if (input && touched && !menu_touch && c2_menu_touch(ui, touch.x, touch.y)) dirty = 1;
            menu_touch = touched;
        }
        for (int channel = 0; channel < 4; ++channel) {
            KPADStatus p = {0}; KPADError err = KPAD_ERROR_NO_SAMPLES;
            if (KPADReadEx((KPADChan)channel, &p, 1, &err) && p.extensionType == WPAD_EXT_PRO_CONTROLLER) {
                buttons |= pro_menu_buttons(p.pro.trigger);
            }
        }
        if (input && buttons && c2_menu_input(ui, buttons)) dirty = 1;
        if (c2_menu_tick(ui)) dirty = 1;
        action = c2_menu_action(ui);
#if C2_AUTOHUNT
        /* Testing without input (Cemu): the title's picks, hunted. */
        if (!death && menu_frames == 60) action = MENU_HUNT;
#endif
        /* One more frame shows the loading notice (or the last state)
         * before leaving the menu. */
        if (action != MENU_NONE && !final_frame) { final_frame = 1; dirty = 1; }
        GX2DrawDone();
        if (dirty) {
            uint64_t took[2], inval[2];
            for (int i = 0; i < 2; ++i) {
                OSTime start = OSGetTime();
                c2_menu_draw(ui, screen.tex[i].surface.image, screen.tex[i].surface.pitch, screen.tex[i].surface.width, screen.tex[i].surface.height, (uint32_t)i);
                OSTime drawn = OSGetTime();
                GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, screen.tex[i].surface.image, screen.tex[i].surface.imageSize);
                took[i] = OSTicksToMicroseconds(drawn - start);
                inval[i] = OSTicksToMicroseconds(OSGetTime() - drawn);
            }
            c2_menu_drawn(ui);
            static uint32_t redraws;
            if (++redraws <= 200) {
                char checkpoint[96];
                snprintf(checkpoint, sizeof(checkpoint), "Menu: redraw %u raster TV %llu us, GamePad %llu us; invalidate TV %llu us, GamePad %llu us", redraws,
                         (unsigned long long)took[0], (unsigned long long)took[1],
                         (unsigned long long)inval[0], (unsigned long long)inval[1]);
                startup_checkpoint(checkpoint);
            }
            dirty = 0;
        }
        menu_screen_present(&screen);
        if (menu_frames == 0) startup_checkpoint("Menu: first frame presented PASS");
        ++menu_frames;
        if (!death && menu_frames == 30) c2_app_confirm(app_folder, strlen(app_folder), app_bundled);
        if (menu_frames % 600 == 0) {
            char checkpoint[96];
            snprintf(checkpoint, sizeof(checkpoint), "Menu: frame %u returned", menu_frames);
            startup_checkpoint(checkpoint);
        }
        if (final_frame) break;
    }
    /* Each menu frame ends with WHBGfxFinishRender completion. After HOME,
     * WHB's release callback already waited and the system owns the GPU:
     * waiting again there never returns (owner's 2026-10-30 hang). */
    if (!lifecycle_exiting) GX2DrawDone();
    if (lifecycle_exiting) lifecycle_checkpoint("menu: HOME exit; freeing menu resources");
    menu_screen_close(&screen);
    if (!death) KPADShutdown();
    if (lifecycle_exiting) lifecycle_checkpoint("menu: resources freed");
    OSReport("C2 menu: exit action %u\n", action);
    if (death) return action == MENU_RESTART ? HUNT_RESTART : HUNT_MAIN_MENU;
    /* Quit takes the HOME path: ProcUI's own EXITING cleanup. SYSLaunchMenu
     * here ran RELEASE_FOREGROUND against torn-down graphics and hung. */
    if (action == MENU_EXIT) lifecycle_request_exit();
    menu_left_for_pc = action == MENU_FROM_PC;
    return action == MENU_HUNT;
}
/* Save diagnostics: one line per file-system call of a save, the raw status
 * and the file's own name only. */
static void save_diag(const char *name, const char *call, long status, const char *detail) {
    const char *leaf = strrchr(name, '/');
    char line[160];
    snprintf(line, sizeof(line), "save-diag: fs %s %s = %ld%s", call, leaf ? leaf + 1 : name, status, detail);
    lifecycle_checkpoint(line);
}
static int32_t save_file(const char *name, const void *data, uint32_t len) {
    char path[256]; FSCmdBlock cmd; FSFileHandle file;
    if (!app_path(path, sizeof(path), name)) return -1002;
    uint8_t *buffer = memalign(64, len ? (len + 63u) & ~63u : 64u);
    if (!buffer) return -1003;
    memcpy(buffer, data, len);
    FSInitCmdBlock(&cmd);
    FSStatus s = FSOpenFile(&client, &cmd, path, "w", &file, FS_ERROR_FLAG_ALL);
    save_diag(name, "open", s, "");
    if (s == FS_STATUS_OK) {
        FSStatus wrote = FSWriteFile(&client, &cmd, buffer, 1, len, file, 0, FS_ERROR_FLAG_ALL);
        char detail[48]; snprintf(detail, sizeof(detail), " (%lu requested)", (unsigned long)len);
        save_diag(name, "write", wrote, detail);
        FSStatus flushed = FSFlushFile(&client, &cmd, file, FS_ERROR_FLAG_ALL);
        save_diag(name, "flush", flushed, "");
        FSStatus closed = FSCloseFile(&client, &cmd, file, FS_ERROR_FLAG_ALL);
        save_diag(name, "close", closed, "");
        s = wrote != (FSStatus)len ? -1001 : flushed != FS_STATUS_OK ? flushed : closed;
    }
    free(buffer);
    return s;
}
/* For Rust (sd_disk.rs): a whole file by its name in the app's folder. */
int32_t c2_sd_write(const char *path, size_t len, const uint8_t *data, uint32_t size) {
    char name[192];
    if (len >= sizeof(name)) return -1002;
    memcpy(name, path, len); name[len] = 0;
    return save_file(name, data, size);
}
/* The hunter's save and record, as the menu holds them, to the SD card:
 * each written beside the file and renamed into place (menu_profile.rs). */
static void save_profile(void *ui) {
    lifecycle_checkpoint("save-diag: save_profile entered");
    uint32_t failed = c2_profile_save(ui);
    for (uint32_t which = 0; which < 2; ++which) {
        char checkpoint[96];
        snprintf(checkpoint, sizeof(checkpoint), "%s: save %s", profile_files[which], failed & (1u << which) ? "FAIL" : "PASS");
        lifecycle_checkpoint(checkpoint);
    }
}
// Fold the live Wii U timebase and a session counter into the game's PRNG seed.
static uint32_t next_hunt_seed(void) {
    static uint32_t serial;
    uint64_t ticks = OSGetTime();
    uint32_t seed = (uint32_t)ticks ^ (uint32_t)(ticks >> 32) ^ (++serial * 0x9e3779b9u);
    OSReport("C2 population seed %u: 48 targets, 18 ambient animals\n", seed);
    return seed;
}
#include "from_pc.h"
#include "benchmark.h"
static void bench_panic(const char *message) {
    if (!bench.running) return;
    char line[256];
    int n = snprintf(line, sizeof(line), "%.250s\n", message);
    if (n > 0 && n < (int)sizeof(line)) c2_sd_append(bench_progress, strlen(bench_progress), (const uint8_t *)line, (uint32_t)n);
}
static int run_session(void *ui) {
    int session_result = HUNT_EXIT;
    uint32_t hunt_seed = 0;
    int mounted = 0, added = 0, graphics_ready = 0, load_failed = 0; void *sim = NULL;
    static int install_opened;
    HuntChoice menu = {0};
    WHBLogConsoleInit();
    startup_console = 1;
    WHBLogPrint("Carnivores Wii U stock hunt");
    WHBLogPrint("Loading hunt menu from SD..."); WHBLogConsoleDraw();
    if (!WHBMountSdCard()) { WHBLogPrint("SD mount: FAIL"); goto end_load; }
    mounted = 1;
    startup_checkpoint("SD mount: PASS; adding FS client...");
    FSStatus s = FSAddClient(&client, FS_ERROR_FLAG_ALL);
    if (s != FS_STATUS_OK) { WHBLogPrintf("FS client: FAIL %d", s); goto end_load; }
    added = 1;
    /* Which install this is (install.txt in the .wuhb), before any log. */
    app_folder_init();
    {
        uint8_t *data = NULL; uint32_t len = 0;
        logging_enabled = !load_file("settings.txt", &data, &len) && c2_settings_logging(data, len);
        free(data);
    }
    startup_trace_open();
    lifecycle_trace_open();
    exit_log_open();
    int32_t status = 0;
    /* The game (its rules, lists, menu pictures and descriptions), once per
     * app run, from this .wuhb's folder. Without one, it is fetched from the
     * PC (from_pc.h), which may pick another folder: the settings and saves
     * below are then that folder's. */
    if (!install_opened) {
        char checkpoint[128];
        /* A download the power cut short while moving into place. */
        c2_install_recover(app_folder, strlen(app_folder), app_bundled);
        for (;;) {
            snprintf(checkpoint, sizeof(checkpoint), "Install wiiu/apps/%s: opening...", app_folder);
            startup_checkpoint(checkpoint);
            status = c2_install_open(ui);
            snprintf(checkpoint, sizeof(checkpoint), "Install: %s (%d)", status ? "FAIL" : "PASS", (int)status);
            startup_checkpoint(checkpoint);
            if (!status) break;
            if (startup_console) { WHBLogConsoleFree(); startup_console = 0; }
            if (!get_game(status)) {
                lifecycle_request_exit();
                status = 0;
                goto end_load;
            }
        }
        install_opened = 1;
        status = 0;
    }
    /* A benchmark run reads and writes no settings or saves. */
    int benching = bench_session(ui);
    if (benching < 0) { lifecycle_request_exit(); goto end_load; }
    int trophy_room = 0;
    if (benching) {
        /* The next scene's hunt, or none once the results have been shown. */
        bench_next(ui, &menu, &sim);
        graphics_ready = 1;
        goto end_load;
    }
    {
        uint8_t *data = NULL; uint32_t len = 0;
        if (!load_file("settings.txt", &data, &len)) c2_menu_load_settings(ui, data, len);
        free(data);
    }
    static int profile_loaded;
    if (!profile_loaded) {
        startup_checkpoint("Reading the hunter's save and record...");
        uint32_t unreadable = c2_profile_load(ui);
        for (uint32_t which = 0; which < 2; ++which) {
            char checkpoint[96];
            snprintf(checkpoint, sizeof(checkpoint), "%s: read %s", profile_files[which],
                     unreadable & (1u << which) ? "FAIL; it will not be written over" : "done");
            startup_checkpoint(checkpoint);
        }
    }
    profile_loaded = 1;
    startup_checkpoint("Menu files loaded; switching from console to GX2...");
    if (startup_console) WHBLogConsoleFree();
    startup_console = 0;
    int start_hunt = run_menu(ui, 0, 0, 0);
    c2_menu_choice(ui, &menu);
    {
        char text[768]; uint32_t len = c2_menu_settings(ui, text, sizeof(text));
        if (len && save_file("settings.txt", text, len)) startup_checkpoint("settings.txt: save FAIL");
    }
    set_logging(c2_menu_logging(ui));
    graphics_ready = 1;
    /* The PC screens, then the app closes: the new files are read at the
     * next start. */
    if (menu_left_for_pc && !lifecycle_exiting) {
        char folder[sizeof(app_folder)];
        get_screens(0, 0, folder);
        if (!lifecycle_exiting) lifecycle_request_exit();
        goto end_load;
    }
    if (!start_hunt) goto end_load;
    trophy_room = menu.mode == MODE_TROPHY;
    WHBLogPrint(trophy_room ? "Loading the trophy room..." : "Loading the hunt...");
    startup_checkpoint("Hunt: loading from the install...");
    hunt_seed = next_hunt_seed();
    status = c2_hunt_load(ui, hunt_seed, &sim);
    if (status) { char checkpoint[64]; snprintf(checkpoint, sizeof(checkpoint), "Hunt load: FAIL %d", (int)status); startup_checkpoint(checkpoint); WHBLogPrint(checkpoint); sim = NULL; load_failed = 1; goto end_load; }
    {
        /* The console's local time, for the trophies' dates. */
        OSCalendarTime now; OSTicksToCalendarTime(OSGetTime(), &now);
        c2_set_clock(sim, now.tm_year, now.tm_mon + 1, now.tm_mday, now.tm_hour, now.tm_min);
    }
    WHBLogPrint("Hunt and audio: READY"); WHBLogConsoleDraw();
end_load:
    startup_checkpoint(sim ? "Hunt loading complete; releasing SD client" : "Session loading/menu ended without a hunt; releasing SD client");
    /* The card goes with this session (a hunt's goes after it, through
     * c2_hunt_screens_close): a save still waiting is written or copied. */
    if (!sim && added) { lifecycle_checkpoint("save-diag: session release: c2_profile_close"); c2_profile_close(ui); }
    lifecycle_checkpoint("end_load: closing startup trace");
    startup_trace_close();
    lifecycle_checkpoint("end_load: startup trace closed");
    if (!sim) {
        lifecycle_trace_close();
        /* Leaving the process: the SD client stays for the exit log. */
        session_sd_release(mounted, added, !(load_failed && !lifecycle_exiting));
    }
    if (sim) {
        WHBLogPrint("L stick move, R stick look");
        WHBLogPrint("A jump; B sprint; D-pad up crouch");
        WHBLogPrint("D-pad down changes the selected call.");
    }
    WHBLogPrint("Use HOME to exit.");
    lifecycle_checkpoint("end_load: console draw (console already freed by the menu handoff)");
    WHBLogConsoleDraw();
    lifecycle_checkpoint("end_load: console draw returned");
    /* A failed load returns to the title, which shows why (c2_hunt_load
     * sets its notice); the menu keeps the hunter's picks. */
    if (!sim && load_failed && !lifecycle_exiting) {
        WHBGfxShutdown();
        lifecycle_checkpoint("end_load: hunt load failed; back to the title");
        return HUNT_MAIN_MENU;
    }
    /* Quit or HOME: same exit, no console loop on torn-down graphics. */
    if (!sim && lifecycle_exiting) { if (graphics_ready) WHBGfxShutdown(); WHBLogConsoleFree(); return HUNT_EXIT; }
    if (!sim) { if (graphics_ready) { WHBGfxShutdown(); if (!lifecycle_exiting) WHBLogConsoleInit(); } while (app_running()) { WHBLogConsoleDraw(); OSSleepTicks(OSMillisecondsToTicks(16)); } WHBLogConsoleFree(); return HUNT_EXIT; }
    lifecycle_checkpoint("hunt init: console free");
    WHBLogConsoleFree();
    lifecycle_checkpoint("hunt init: console free returned; audio init");
    ambient_active = 0;
    audio_init(sim);
    lifecycle_checkpoint("hunt init: audio init returned; loading world shaders");
    lifecycle_sim = sim;
    /* world: with the cut-out discard (scenery, animals, the gun, sky, map
     * and HUD); opaque: never discards, so the GPU tests depth before
     * shading (terrain and water, which have no cut-out texels). */
    WorldShader world = {0}, opaque = {0}; GX2RBuffer positions = {0}, colors = {0};
    world_shader_load(&world, c2_sample_shader); world_shader_load(&opaque, c2_opaque_shader);
    lifecycle_checkpoint("hunt init: world shaders loaded; building atlases");
    GX2Texture atlas = {0}; GX2Sampler sampler = {0};
    atlas.surface.dim = GX2_SURFACE_DIM_TEXTURE_2D;
    atlas.surface.width = 2048; atlas.surface.height = 2048; atlas.surface.depth = 1;
    atlas.surface.mipLevels = 1; atlas.surface.format = GX2_SURFACE_FORMAT_UNORM_R8_G8_B8_A8;
    atlas.surface.aa = GX2_AA_MODE1X; atlas.surface.use = GX2_SURFACE_USE_TEXTURE;
    atlas.surface.tileMode = GX2_TILE_MODE_LINEAR_ALIGNED;
    GX2CalcSurfaceSizeAndAlignment(&atlas.surface);
    atlas.surface.image = memalign(atlas.surface.alignment, atlas.surface.imageSize);
    if (!atlas.surface.image) OSFatal("Terrain texture probe: atlas allocation failed");
    memset(atlas.surface.image, 0, atlas.surface.imageSize);
    if (c2_terrain_atlas(sim, atlas.surface.image, atlas.surface.pitch) != 0) OSFatal("Terrain texture probe: atlas data invalid or too many textures");
    GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, atlas.surface.image, atlas.surface.imageSize);
    atlas.viewNumMips = 1; atlas.viewNumSlices = 1;
    atlas.compMap = GX2_COMP_MAP(GX2_SQ_SEL_R, GX2_SQ_SEL_G, GX2_SQ_SEL_B, GX2_SQ_SEL_A);
    GX2InitTextureRegs(&atlas);
    GX2InitSampler(&sampler, GX2_TEX_CLAMP_MODE_CLAMP, GX2_TEX_XY_FILTER_MODE_LINEAR);
    /* Bilinear within the nearest mip level: the same four texel reads as
     * before, from a level that fits the texture cache in the distance. */
    GX2InitSamplerZMFilter(&sampler, GX2_TEX_Z_FILTER_MODE_POINT, GX2_TEX_MIP_FILTER_MODE_POINT);
    GX2InitSamplerLOD(&sampler, 0.0f, (float)(ATLAS_MIP_LEVELS - 1), 0.0f);
    GX2Texture object_atlas = {0};
    object_atlas.surface.dim = GX2_SURFACE_DIM_TEXTURE_2D;
    object_atlas.surface.width = 2048; object_atlas.surface.height = 2048; object_atlas.surface.depth = 1;
    object_atlas.surface.mipLevels = 1; object_atlas.surface.format = GX2_SURFACE_FORMAT_UNORM_R8_G8_B8_A8;
    object_atlas.surface.aa = GX2_AA_MODE1X; object_atlas.surface.use = GX2_SURFACE_USE_TEXTURE;
    object_atlas.surface.tileMode = GX2_TILE_MODE_LINEAR_ALIGNED;
    GX2CalcSurfaceSizeAndAlignment(&object_atlas.surface);
    object_atlas.surface.image = memalign(object_atlas.surface.alignment, object_atlas.surface.imageSize);
    if (!object_atlas.surface.image) OSFatal("Scenery probe: object atlas allocation failed");
    memset(object_atlas.surface.image, 0, object_atlas.surface.imageSize);
    if (c2_scenery_atlas(sim, object_atlas.surface.image, object_atlas.surface.pitch) != 0) OSFatal("Scenery probe: invalid or too many object textures");
    GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, object_atlas.surface.image, object_atlas.surface.imageSize);
    object_atlas.viewNumMips = 1; object_atlas.viewNumSlices = 1;
    object_atlas.compMap = GX2_COMP_MAP(GX2_SQ_SEL_R, GX2_SQ_SEL_G, GX2_SQ_SEL_B, GX2_SQ_SEL_A);
    GX2InitTextureRegs(&object_atlas);
    GX2Texture actor_atlas = {0};
    actor_atlas.surface.dim = GX2_SURFACE_DIM_TEXTURE_2D;
    actor_atlas.surface.width = 2048; actor_atlas.surface.height = 2048; actor_atlas.surface.depth = 1;
    actor_atlas.surface.mipLevels = 1; actor_atlas.surface.format = GX2_SURFACE_FORMAT_UNORM_R8_G8_B8_A8;
    actor_atlas.surface.aa = GX2_AA_MODE1X; actor_atlas.surface.use = GX2_SURFACE_USE_TEXTURE;
    actor_atlas.surface.tileMode = GX2_TILE_MODE_LINEAR_ALIGNED;
    GX2CalcSurfaceSizeAndAlignment(&actor_atlas.surface);
    actor_atlas.surface.image = memalign(actor_atlas.surface.alignment, actor_atlas.surface.imageSize);
    if (!actor_atlas.surface.image) OSFatal("Hunt probe: actor atlas allocation failed");
    memset(actor_atlas.surface.image, 0, actor_atlas.surface.imageSize);
    if (c2_actor_atlas(sim, actor_atlas.surface.image, actor_atlas.surface.pitch)) OSFatal("Hunt probe: invalid actor atlas");
    GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, actor_atlas.surface.image, actor_atlas.surface.imageSize);
    actor_atlas.viewNumMips = 1; actor_atlas.viewNumSlices = 1;
    actor_atlas.compMap = GX2_COMP_MAP(GX2_SQ_SEL_R, GX2_SQ_SEL_G, GX2_SQ_SEL_B, GX2_SQ_SEL_A);
    GX2InitTextureRegs(&actor_atlas);
    GX2Texture tiled_atlas = {0}, tiled_object_atlas = {0}, tiled_actor_atlas = {0};
    GX2Texture flat_atlas = {0}, flat_object_atlas = {0}, flat_actor_atlas = {0};
    int tiled_available = atlas_tiled_copy(&atlas, &tiled_atlas, &flat_atlas)
        && atlas_tiled_copy(&object_atlas, &tiled_object_atlas, &flat_object_atlas)
        && atlas_tiled_copy(&actor_atlas, &tiled_actor_atlas, &flat_actor_atlas);
    lifecycle_checkpoint("hunt init: atlases built and tiled-copy attempted");
    int tiled_atlases = tiled_available;
    if (tiled_available) {
        /* Nothing draws from the linear atlases once the tiled ones pass:
         * give back their 40 MiB. */
        free(atlas.surface.image); free(object_atlas.surface.image); free(actor_atlas.surface.image);
        atlas.surface.image = object_atlas.surface.image = actor_atlas.surface.image = NULL;
    }
    /* R3 (right stick click): a diagnostic that draws the world without its
     * mip levels, for a same-session A/B. Capture column tiled_atlases:
     * 0 linear, 1 tiled without mips, 2 tiled with mips. */
    int mipmaps = 1;
    /* D-pad Left: a diagnostic that turns vsync off (tearing) so a capture
     * shows how fast frames really are instead of 30/60 FPS steps. */
    int vsync = 1;
    /* The debug overlay (frame times) starts hidden; L+R shows it. */
    int metrics_visible = 0;
    GX2SetSwapInterval(1);
    OSReport("C2 tiled atlases with mips available %d; R3 switches mips off\n", tiled_available);
    GX2RBuffer object_positions = {0}, object_attrs = {0};
    object_positions.flags = GX2R_RESOURCE_BIND_VERTEX_BUFFER | GX2R_RESOURCE_USAGE_CPU_WRITE | GX2R_RESOURCE_USAGE_GPU_READ;
    object_positions.elemSize = 4 * sizeof(float); object_positions.elemCount = 1048576; /* every original window fits (AREA4 peaks at 742,053) */
    object_attrs.flags = object_positions.flags; object_attrs.elemSize = object_positions.elemSize; object_attrs.elemCount = object_positions.elemCount;
    if (!GX2RCreateBuffer(&object_positions) || !GX2RCreateBuffer(&object_attrs)) OSFatal("Scenery probe: object buffer allocation failed");
    GX2RBuffer actor_positions = {0}, actor_attrs = {0}, weapon_positions = {0}, weapon_attrs = {0};
    actor_positions.flags = object_positions.flags; actor_positions.elemSize = object_positions.elemSize; actor_positions.elemCount = 65536;
    actor_attrs = actor_positions; weapon_positions = actor_positions; weapon_attrs = actor_positions;
    if (!GX2RCreateBuffer(&actor_positions) || !GX2RCreateBuffer(&actor_attrs) || !GX2RCreateBuffer(&weapon_positions) || !GX2RCreateBuffer(&weapon_attrs)) OSFatal("Hunt probe: actor buffer allocation failed");
    positions.flags = GX2R_RESOURCE_BIND_VERTEX_BUFFER | GX2R_RESOURCE_USAGE_CPU_WRITE | GX2R_RESOURCE_USAGE_GPU_READ;
    positions.elemSize = 4 * sizeof(float); positions.elemCount = 148 * 148 * 6;
    colors.flags = positions.flags; colors.elemSize = positions.elemSize; colors.elemCount = positions.elemCount;
    if (!GX2RCreateBuffer(&positions) || !GX2RCreateBuffer(&colors)) OSFatal("Terrain probe: buffer creation failed");
    GX2Texture map_tex = {0};
    map_tex.surface.dim = GX2_SURFACE_DIM_TEXTURE_2D;
    map_tex.surface.width = 1024; map_tex.surface.height = 1024; map_tex.surface.depth = 1;
    map_tex.surface.mipLevels = 1; map_tex.surface.format = GX2_SURFACE_FORMAT_UNORM_R8_G8_B8_A8;
    map_tex.surface.aa = GX2_AA_MODE1X; map_tex.surface.use = GX2_SURFACE_USE_TEXTURE;
    map_tex.surface.tileMode = GX2_TILE_MODE_LINEAR_ALIGNED;
    GX2CalcSurfaceSizeAndAlignment(&map_tex.surface);
    map_tex.surface.image = memalign(map_tex.surface.alignment, map_tex.surface.imageSize);
    if (!map_tex.surface.image) OSFatal("Map probe: texture allocation failed");
    memset(map_tex.surface.image, 0, map_tex.surface.imageSize);
    if (c2_map_texture(sim, map_tex.surface.image, map_tex.surface.pitch)) OSFatal("Map probe: texture generation failed");
    map_tex.viewNumMips = 1; map_tex.viewNumSlices = 1;
    map_tex.compMap = GX2_COMP_MAP(GX2_SQ_SEL_R, GX2_SQ_SEL_G, GX2_SQ_SEL_B, GX2_SQ_SEL_A);
    GX2InitTextureRegs(&map_tex);
    GX2Sampler map_sampler = {0};
    GX2InitSampler(&map_sampler, GX2_TEX_CLAMP_MODE_CLAMP, GX2_TEX_XY_FILTER_MODE_POINT);
    GX2RBuffer map_pos = {0}, map_attr[2] = {{0}};
    map_pos.flags = positions.flags; map_pos.elemSize = 4 * sizeof(float); map_pos.elemCount = 6;
    if (!GX2RCreateBuffer(&map_pos)) OSFatal("Map probe: buffer allocation failed");
    // Immutable positions, independent UV streams: neither display rewrites a
    // buffer already submitted by the other display in this frame.
    const float map_verts[24] = {-0.5625f,1,0,1, 0.5625f,1,0,1, 0.5625f,-1,0,1,
                                 -0.5625f,1,0,1, 0.5625f,-1,0,1, -0.5625f,-1,0,1};
    float *map_vertex_data = GX2RLockBufferEx(&map_pos, 0);
    if (!map_vertex_data) OSFatal("Map probe: position lock failed");
    memcpy(map_vertex_data, map_verts, sizeof(map_verts));
    GX2RUnlockBufferEx(&map_pos, 0);
    for (int display = 0; display < 2; ++display) {
        map_attr[display].flags = map_pos.flags;
        map_attr[display].elemSize = map_pos.elemSize; map_attr[display].elemCount = 6;
        if (!GX2RCreateBuffer(&map_attr[display])) OSFatal("Map probe: UV allocation failed");
    }
    GX2RBuffer water_pos = {0}, water_attr = {0};
    water_pos.flags = positions.flags; water_pos.elemSize = positions.elemSize; water_pos.elemCount = positions.elemCount;
    water_attr.flags = positions.flags; water_attr.elemSize = positions.elemSize; water_attr.elemCount = positions.elemCount;
    if (!GX2RCreateBuffer(&water_pos) || !GX2RCreateBuffer(&water_attr)) OSFatal("Water probe: buffer allocation failed");
    GX2Texture sky_tex = {0};
    sky_tex.surface.dim = GX2_SURFACE_DIM_TEXTURE_2D;
    sky_tex.surface.width = 256; sky_tex.surface.height = 256; sky_tex.surface.depth = 1;
    sky_tex.surface.mipLevels = 1; sky_tex.surface.format = GX2_SURFACE_FORMAT_UNORM_R8_G8_B8_A8;
    sky_tex.surface.aa = GX2_AA_MODE1X; sky_tex.surface.use = GX2_SURFACE_USE_TEXTURE;
    sky_tex.surface.tileMode = GX2_TILE_MODE_LINEAR_ALIGNED;
    GX2CalcSurfaceSizeAndAlignment(&sky_tex.surface);
    sky_tex.surface.image = memalign(sky_tex.surface.alignment, sky_tex.surface.imageSize);
    if (!sky_tex.surface.image) OSFatal("Sky probe: texture allocation failed");
    memset(sky_tex.surface.image, 0, sky_tex.surface.imageSize);
    if (c2_sky_texture(sim, sky_tex.surface.image, sky_tex.surface.pitch)) OSFatal("Sky probe: invalid sky");
    GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, sky_tex.surface.image, sky_tex.surface.imageSize);
    sky_tex.viewNumMips = 1; sky_tex.viewNumSlices = 1;
    sky_tex.compMap = GX2_COMP_MAP(GX2_SQ_SEL_R, GX2_SQ_SEL_G, GX2_SQ_SEL_B, GX2_SQ_SEL_A);
    GX2InitTextureRegs(&sky_tex);
    GX2Sampler sky_sampler = {0};
    GX2InitSampler(&sky_sampler, GX2_TEX_CLAMP_MODE_WRAP, GX2_TEX_XY_FILTER_MODE_LINEAR);
    GX2RBuffer sky_pos = {0}, sky_attr = {0};
    sky_pos.flags = positions.flags; sky_pos.elemSize = positions.elemSize; sky_pos.elemCount = 8 * 8 * 6;
    sky_attr.flags = positions.flags; sky_attr.elemSize = positions.elemSize; sky_attr.elemCount = 8 * 8 * 6;
    if (!GX2RCreateBuffer(&sky_pos) || !GX2RCreateBuffer(&sky_attr)) OSFatal("Sky probe: buffer allocation failed");
    GX2Texture perf_tex = {0};
    perf_tex.surface.dim = GX2_SURFACE_DIM_TEXTURE_2D; perf_tex.surface.width = 512; perf_tex.surface.height = 128; perf_tex.surface.depth = 1;
    perf_tex.surface.mipLevels = 1; perf_tex.surface.format = GX2_SURFACE_FORMAT_UNORM_R8_G8_B8_A8;
    perf_tex.surface.aa = GX2_AA_MODE1X; perf_tex.surface.use = GX2_SURFACE_USE_TEXTURE; perf_tex.surface.tileMode = GX2_TILE_MODE_LINEAR_ALIGNED;
    GX2CalcSurfaceSizeAndAlignment(&perf_tex.surface);
    perf_tex.surface.image = memalign(perf_tex.surface.alignment, perf_tex.surface.imageSize);
    if (!perf_tex.surface.image) OSFatal("Perf probe: texture allocation failed");
    perf_tex.viewNumMips = 1; perf_tex.viewNumSlices = 1;
    perf_tex.compMap = GX2_COMP_MAP(GX2_SQ_SEL_R, GX2_SQ_SEL_G, GX2_SQ_SEL_B, GX2_SQ_SEL_A); GX2InitTextureRegs(&perf_tex);
    GX2RBuffer perf_pos = {0}, perf_attr = {0};
    perf_pos.flags = map_pos.flags; perf_pos.elemSize = map_pos.elemSize; perf_pos.elemCount = 6;
    perf_attr = perf_pos;
    if (!GX2RCreateBuffer(&perf_pos) || !GX2RCreateBuffer(&perf_attr)) OSFatal("Perf probe: buffer allocation failed");
    const float pv[24] = {-0.98f,0.96f,0,1, -0.10f,0.96f,0,1, -0.10f,0.57f,0,1, -0.98f,0.96f,0,1, -0.10f,0.57f,0,1, -0.98f,0.57f,0,1};
    const float pa[24] = {0,0,1,0, 1,0,1,0, 1,1,1,0, 0,0,1,0, 1,1,1,0, 0,1,1,0};
    float *pp = GX2RLockBufferEx(&perf_pos,0), *pt = GX2RLockBufferEx(&perf_attr,0);
    if (!pp || !pt) OSFatal("Perf probe: buffer lock failed");
    memcpy(pp,pv,sizeof(pv)); memcpy(pt,pa,sizeof(pa)); GX2RUnlockBufferEx(&perf_pos,0); GX2RUnlockBufferEx(&perf_attr,0);
    Perf perf = {0}; perf_update(&perf_tex, &perf);
    /* GPU time of the previous frame's TV and GamePad passes (written by the
     * GPU at the bottom of its pipe; read after the next frame's wait). */
    static uint64_t gpu_stamp[8] __attribute__((aligned(64)));
    uint64_t gpu_tv = 0, gpu_drc = 0;
    GX2Texture hud_tex = perf_tex;
    hud_tex.surface.image = memalign(hud_tex.surface.alignment, hud_tex.surface.imageSize);
    if (!hud_tex.surface.image) OSFatal("HUD: texture allocation failed");
    GX2InitTextureRegs(&hud_tex);
    GX2Texture icons_tex = perf_tex;
    icons_tex.surface.height = 256;
    GX2CalcSurfaceSizeAndAlignment(&icons_tex.surface);
    int call_page = 0, prev_call_page = -1;
    icons_tex.surface.image = memalign(icons_tex.surface.alignment, icons_tex.surface.imageSize);
    if (!icons_tex.surface.image) OSFatal("HUD: icon texture allocation failed");
    memset(icons_tex.surface.image, 0, icons_tex.surface.imageSize);
    HudState hud = {0}; c2_hud_state(sim, &hud);
    /* DHC OS (hunt_screen.h): the screen over the hunt as of the last frame,
     * and the finger on the GamePad for it. */
    const int screens_on = (int)c2_hunt_screens_on(sim);
    uint32_t screen = SCREEN_NONE;
    int screen_touched = 0; float screen_x = 0, screen_y = 0;
    if (c2_icon_atlas(sim, icons_tex.surface.image, icons_tex.surface.pitch, call_page, hud.weapon)) OSFatal("HUD: invalid icon images");
    GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, icons_tex.surface.image, icons_tex.surface.imageSize);
    GX2InitTextureRegs(&icons_tex);
    GX2RBuffer hud_pos = {0}, hud_attr = {0};
    GX2RBuffer panel_kills_pos = {0}, panel_kills_attr = {0};
    GX2RBuffer panel_ammo_pos = {0}, panel_ammo_attr = {0}, gun_icon_pos = {0}, gun_icon_attr = {0}, call_icon_pos = {0}, call_icon_attr = {0};
    const float hv[24] = {0.54f,-0.76f,0,1, 0.98f,-0.76f,0,1, 0.98f,-0.96f,0,1, 0.54f,-0.76f,0,1, 0.98f,-0.96f,0,1, 0.54f,-0.96f,0,1};
    const float ha[24] = {0,0,1,1, .5f,0,1,1, .5f,.3125f,1,1, 0,0,1,1, .5f,.3125f,1,1, 0,.3125f,1,1};
    /* GamePad panel labels in the strip above the pictures: the carried
     * weapon and its ammo over the guns, the kills over the calls (HUD rows
     * 0 and 1). */
    const float tav[24] = {-0.98f,0.97f,0,1, -0.60f,0.97f,0,1, -0.60f,0.87f,0,1, -0.98f,0.97f,0,1, -0.60f,0.87f,0,1, -0.98f,0.87f,0,1};
    const float taa[24] = {0,0,1,1, .5f,0,1,1, .5f,.15625f,1,1, 0,0,1,1, .5f,.15625f,1,1, 0,.15625f,1,1};
    const float tkv[24] = {0.60f,0.97f,0,1, 0.98f,0.97f,0,1, 0.98f,0.87f,0,1, 0.60f,0.97f,0,1, 0.98f,0.87f,0,1, 0.60f,0.87f,0,1};
    const float tka[24] = {0,.1484f,1,1, .5f,.1484f,1,1, .5f,.3047f,1,1, 0,.1484f,1,1, .5f,.3047f,1,1, 0,.3047f,1,1};
    const float civ[24] = {0.60f,0.86f,0,1, 0.98f,0.86f,0,1, 0.98f,-0.86f,0,1, 0.60f,0.86f,0,1, 0.98f,-0.86f,0,1, 0.60f,-0.86f,0,1};
    const float cia[24] = {.5f,0,1,0, 1,0,1,0, 1,1,1,0, .5f,0,1,0, 1,1,1,0, .5f,1,1,0};
    init_quad(&hud_pos, &hud_attr, &map_pos, hv, ha);
    init_quad(&panel_ammo_pos, &panel_ammo_attr, &map_pos, tav, taa);
    init_quad(&panel_kills_pos, &panel_kills_attr, &map_pos, tkv, tka);
    /* The map's zoom button (zoom_hit). */
    GX2RBuffer zoom_pos = {0}, zoom_attr = {0};
    const float zv[24] = {0.4473f,0.975f,0,1, 0.5504f,0.975f,0,1, 0.5504f,0.7917f,0,1, 0.4473f,0.975f,0,1, 0.5504f,0.7917f,0,1, 0.4473f,0.7917f,0,1};
    const float za[24] = {.875f,.5f,1,1, 1,.5f,1,1, 1,1,1,1, .875f,.5f,1,1, 1,1,1,1, .875f,1,1,1};
    init_quad(&zoom_pos, &zoom_attr, &map_pos, zv, za);
    /* The teleport button (confirm_hit). */
    GX2RBuffer confirm_pos = {0}, confirm_attr = {0};
    const float cv[24] = {-0.1897f,-0.75f,0,1, 0.1897f,-0.75f,0,1, 0.1897f,-0.975f,0,1, -0.1897f,-0.75f,0,1, 0.1897f,-0.975f,0,1, -0.1897f,-0.975f,0,1};
    const float ca[24] = {.5f,.5f,1,1, .875f,.5f,1,1, .875f,1,1,1, .5f,.5f,1,1, .875f,1,1,1, .5f,1,1,1};
    init_quad(&confirm_pos, &confirm_attr, &map_pos, cv, ca);
    /* DHC OS: the button that opens the field menu. */
    GX2RBuffer field_menu_pos = {0}, field_menu_attr = {0};
    init_quad(&field_menu_pos, &field_menu_attr, &map_pos, menu_button_verts, menu_button_uvs);
    init_weapon_grid(&gun_icon_pos, &gun_icon_attr, &map_pos); init_quad(&call_icon_pos, &call_icon_attr, &map_pos, civ, cia);
    HudState prev_hud = {-1, 2, -1, -1, UINT32_MAX};
    /* The overlay (kill notice, trophy plaque, messages, questions): Rust
     * draws a 1024x512 texture and its quads; the menu shader shows them
     * blended by alpha. */
    WHBGfxShaderGroup overlay_shader = {0};
    if (!WHBGfxLoadGFDShaderGroup(&overlay_shader, 0, c2_menu_shader)
        || !WHBGfxInitShaderAttribute(&overlay_shader, "aPosition", 0, 0, GX2_ATTRIB_FORMAT_FLOAT_32_32_32_32)
        || !WHBGfxInitShaderAttribute(&overlay_shader, "aTexLight", 1, 0, GX2_ATTRIB_FORMAT_FLOAT_32_32_32_32)
        || !WHBGfxInitFetchShader(&overlay_shader)) OSFatal("Overlay: shader setup failed");
    lifecycle_checkpoint("hunt init: overlay shader ready");
    uint32_t overlay_sampler_location = overlay_shader.pixelShader->samplerVars[0].location;
    GX2Texture overlay_tex; menu_texture(&overlay_tex, 1024, 1024);
    memset(overlay_tex.surface.image, 0, overlay_tex.surface.imageSize);
    GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, overlay_tex.surface.image, overlay_tex.surface.imageSize);
    GX2RBuffer overlay_pos = {0}, overlay_uv = {0};
    overlay_pos.flags = map_pos.flags; overlay_pos.elemSize = 4 * sizeof(float); overlay_pos.elemCount = OVERLAY_QUADS * 6;
    overlay_uv = overlay_pos;
    if (!GX2RCreateBuffer(&overlay_pos) || !GX2RCreateBuffer(&overlay_uv)) OSFatal("Overlay: buffer allocation failed");
    uint32_t overlay_quads = 0;
    float fog_color[3]; c2_fog_color(sim, fog_color);
    uint32_t daylight_stamp = c2_daylight(sim, world_daylight, &world_flashlight);
    const float no_fog[3] = {0.0f, 0.0f, 0.0f};
    /* L3 (left stick click): a diagnostic that draws the TV's world at the
     * TV's own resolution instead of 720p, for a same-session A/B. */
    TvTarget tv_target; tv_target_init(&tv_target);
    int tv_scaled = 1;
    GX2Sampler tv_sampler = {0}; GX2InitSampler(&tv_sampler, GX2_TEX_CLAMP_MODE_CLAMP, GX2_TEX_XY_FILTER_MODE_LINEAR);
    GX2RBuffer tv_quad_pos = {0}, tv_quad_uv = {0};
    const float tqv[24] = {-1,1,0,1, 1,1,0,1, 1,-1,0,1, -1,1,0,1, 1,-1,0,1, -1,-1,0,1};
    const float tqa[24] = {0,0,1,0, 1,0,1,0, 1,1,1,0, 0,0,1,0, 1,1,1,0, 0,1,1,0};
    init_quad(&tv_quad_pos, &tv_quad_uv, &map_pos, tqv, tqa);
    static uint8_t saved[151 * 151 * 4]; int old_x = -1, old_z = -1;
    static struct { uint32_t offset; uint8_t rgba[4]; } old_blips[256 * 140 + 400];
    uint32_t old_blip_count = 0;
    int gamepad_game = 0, static_cache_enabled = 1;
    /* R: the map over the TV's view (the PC's); the GamePad map's zoom. */
    int tv_map = 0, drc_zoom = 0, hud_dirty = 1;
    /* A spot tapped on the GamePad map (world units), waiting for the
     * teleport button. */
    int tele_pick = 0; float tele_x = 0, tele_z = 0;
    float drc_uv[24]; map_view_uv(512, 512, 256, drc_uv);
    StaticView static_view = {0};
    int resident_enabled = 1;
    struct { int attempted, active; float cell[2]; uint32_t range_count; } resident = {0};
    static SceneryRange scenery_ranges[149 * 149], scenery_written[149 * 149];
    /* Resident terrain/water follows the PLUS residency toggle. Blocks of 4x4
     * cells: 37x37 ranges at most. reset forces a full rewrite. */
    struct { int active, reset; float cell[2]; uint32_t terrain_ranges, water_ranges; } terrain_resident = {0, 1};
    static SceneryRange terrain_ranges[37 * 37], water_ranges[37 * 37], terrain_written[37 * 37];
    Snapshot snap = {0};
    const uint64_t step_ticks = OSMillisecondsToTicks(16);
    uint64_t accumulated = 0; OSTime previous_time = OSGetTime();
    uint32_t pending_toggles = 0;
    int reported_gamepad = 0, reported_pro = 0, gamepad_connected = 0, touch_down = 0;
    VPADStatus gamepad = {0}; KPADStatus pro[4] = {0}; int pro_valid[4] = {0};
    if (sim) { KPADInit(); WPADEnableURCC(TRUE); }
    /* Observer mode and the trophy room carry no weapons. */
    const uint32_t carried_weapons = c2_weapon_count(sim);
    lifecycle_checkpoint("hunt init: opening profiler");
    /* The benchmark keeps its own figures: no per-frame capture. It takes
     * no input, and draws as with the GamePad in hand. */
    if (bench.running) gamepad_connected = 1;
    else if (logging_enabled) performance_open(&menu, hunt_seed, tiled_available, tv_target.available);
    lifecycle_checkpoint("hunt init: complete; entering hunt frame loop");
    /* `perf.frames` restarts every 30 frames; this does not. */
    uint32_t hunt_frames = 0;
    while (app_running()) {
        if (sim) {
            struct { uint32_t shots, kills; } death = {0};
            OSTime frame_start = OSGetTime(), mark, draw_start;
            uint64_t frame_wait = 0, draw_wait = 0, gun_ticks = 0, map_cache_ticks = 0;
            uint32_t sim_ticks = 0;
            /* Take the overlay's 30-frame averages now; draw them into its
             * texture after the GPU wait below. */
            uint64_t overlay_start = OSGetTime();
            static Perf overlay_perf; int overlay_due = perf.frames >= 30;
            if (overlay_due) { overlay_perf = perf; memset(&perf, 0, sizeof(perf)); }
            uint64_t overlay_ticks = OSGetTime() - overlay_start;
            Perf before = perf;
            VPADStatus sample = {0}; VPADReadError error = VPAD_READ_NO_SAMPLES;
            uint32_t flags = 0, screen_buttons = 0;
            if (bench.running && bench_stop_asked()) { GX2DrawDone(); lifecycle_request_exit(); break; }
            int32_t n = bench.running ? 0 : VPADRead(VPAD_CHAN_0, &sample, 1, &error);
            if (n > 0) {
                gamepad_connected = 1;
                gamepad = sample;
                if (!reported_gamepad) { reported_gamepad = 1; }
                screen_buttons |= vpad_menu_buttons(sample.trigger);
                /* A DHC OS screen takes the buttons and the touch. */
                if (screen != SCREEN_NONE) sample.trigger = 0;
                uint32_t t = sample.trigger, edges = 0;
                if (t & VPAD_BUTTON_A) edges |= BTN_A;
                if (t & VPAD_BUTTON_B) edges |= BTN_B;
                if (t & VPAD_BUTTON_X) edges |= BTN_X;
                if (t & VPAD_BUTTON_Y) edges |= BTN_Y;
                if (t & VPAD_BUTTON_UP) edges |= BTN_UP;
                if (t & VPAD_BUTTON_DOWN) edges |= BTN_DOWN;
                if (t & VPAD_BUTTON_RIGHT) edges |= BTN_RIGHT;
                if (t & VPAD_BUTTON_ZL) edges |= BTN_ZL;
                if (t & VPAD_BUTTON_ZR) edges |= BTN_ZR;
                if (t & VPAD_BUTTON_PLUS) edges |= BTN_PLUS;
                flags |= hunt_edges(edges, hud.prompt, trophy_room);
                /* Toggle once when either button completes the chord. Suppress
                 * the individual Left/R action while its partner is held. */
                uint32_t held = sample.hold | t;
                const uint32_t metrics_chord = VPAD_BUTTON_LEFT | VPAD_BUTTON_R;
                if ((held & metrics_chord) == metrics_chord && (t & metrics_chord)) metrics_visible = !metrics_visible;
                if ((t & VPAD_BUTTON_LEFT) && !(held & VPAD_BUTTON_R)) { if (left_is_extra(&menu)) flags |= IN_AMMO_SWITCH; else { vsync = !vsync; GX2SetSwapInterval(vsync ? 1 : 0); } }
                if ((sample.trigger & VPAD_BUTTON_Y) && free_observer_on(&menu)) flags |= IN_TIME_STOP;
                if (sample.trigger & VPAD_BUTTON_STICK_R) { if (menu.dynamic_time && !trophy_room) flags |= IN_NIGHT_VISION; else mipmaps = !mipmaps; }
                if (sample.trigger & VPAD_BUTTON_STICK_L) { if (menu.dynamic_time && !trophy_room) flags |= IN_FLASHLIGHT; else tv_scaled = !tv_scaled; }
                if ((t & VPAD_BUTTON_R) && !(held & VPAD_BUTTON_LEFT)) tv_map = !tv_map;
                if (sample.trigger & VPAD_BUTTON_MINUS) { gamepad_game = !gamepad_game; tele_pick = 0; }
                VPADTouchData touch = {0};
                VPADGetTPCalibratedPointEx(VPAD_CHAN_0, VPAD_TP_854X480, &touch, &sample.tpNormal);
                int down = touch.touched && touch.validity == VPAD_VALID;
                screen_touched = down;
                if (down) { screen_x = touch.x; screen_y = touch.y; }
                if (down && !touch_down && !gamepad_game && screen == SCREEN_NONE) {
                    float tx, tz;
                    if (zoom_hit(touch.x, touch.y)) { drc_zoom = !drc_zoom; hud_dirty = 1; }
                    /* The trophy room's opens the frozen menu: + there leaves at once. */
                    else if (screens_on && menu_button_hit(touch.x, touch.y)) flags |= trophy_room ? IN_PAUSE : IN_ESCAPE;
                    else if (tele_pick && confirm_hit(touch.x, touch.y)) { c2_teleport(sim, tele_x, tele_z); tele_pick = 0; }
                    else if (menu.teleport && map_view_touch(drc_uv, touch.x, touch.y, &tx, &tz)) { tele_pick = 1; tele_x = tx * 256.0f; tele_z = tz * 256.0f; }
                    else if (touch.x < 187 && touch.y < 32 && hud.mode && !hud.prompt) flags |= IN_MODE_SWITCH; /* the weapon strip */
                    else if (touch.x < 187) {
                        int slot=(touch.y/120)*2+(touch.x>=94);
                        if(slot<(int)carried_weapons) flags |= 64 | ((uint32_t)slot<<16);
                    }
                    else {
                        int hit = call_hit(touch.x, touch.y);
                        if (hit == 6 && call_page > 0) --call_page;
                        else if (hit == 7 && (uint32_t)(call_page+1)*6 < c2_call_count(sim)) ++call_page;
                        else if (hit >= 0 && hit < 6) {
                            int target = c2_call_at(sim, (uint32_t)call_page, (uint32_t)hit);
                            if (target >= 0) flags |= 32 | ((uint32_t)(target+1) << IN_CALL_SHIFT);
                        }
                    }
                }
                touch_down = down;
            } else if (error == VPAD_READ_INVALID_CONTROLLER || error == VPAD_READ_UNINITIALIZED) {
                memset(&gamepad, 0, sizeof(gamepad)); gamepad_connected = 0; touch_down = 0; screen_touched = 0;
            }
            float lx = gamepad.leftStick.x, ly = gamepad.leftStick.y;
            float rx = gamepad.rightStick.x, ry = gamepad.rightStick.y;
            if ((gamepad.hold & VPAD_BUTTON_A) && !hud.prompt) flags |= 1;
            if ((gamepad.hold & VPAD_BUTTON_ZR) && !trophy_room) flags |= 16;
            for (int channel = 0; channel < (bench.running ? 0 : 4); ++channel) {
                KPADStatus sample_pro = {0}; KPADError kerr = KPAD_ERROR_NO_SAMPLES;
                uint32_t count = KPADReadEx((KPADChan)channel, &sample_pro, 1, &kerr);
                if (count > 0) {
                    pro_valid[channel] = sample_pro.extensionType == WPAD_EXT_PRO_CONTROLLER;
                    if (pro_valid[channel]) {
                        pro[channel] = sample_pro;
                        if (!reported_pro) { reported_pro = 1; }
                        screen_buttons |= pro_menu_buttons(sample_pro.pro.trigger);
                        if (screen != SCREEN_NONE) sample_pro.pro.trigger = 0;
                        uint32_t t = sample_pro.pro.trigger, edges = 0;
                        if (t & WPAD_PRO_BUTTON_A) edges |= BTN_A;
                        if (t & WPAD_PRO_BUTTON_B) edges |= BTN_B;
                        if (t & WPAD_PRO_BUTTON_X) edges |= BTN_X;
                        if (t & WPAD_PRO_BUTTON_Y) edges |= BTN_Y;
                        if (t & WPAD_PRO_BUTTON_UP) edges |= BTN_UP;
                        if (t & WPAD_PRO_BUTTON_DOWN) edges |= BTN_DOWN;
                        if (t & WPAD_PRO_BUTTON_RIGHT) edges |= BTN_RIGHT;
                        if (t & WPAD_PRO_BUTTON_ZL) edges |= BTN_ZL;
                        if (t & WPAD_PRO_BUTTON_ZR) edges |= BTN_ZR;
                        if (t & WPAD_PRO_BUTTON_PLUS) edges |= BTN_PLUS;
                        flags |= hunt_edges(edges, hud.prompt, trophy_room);
                        /* Toggle once when either button completes the chord. Suppress
                         * the individual Left/R action while its partner is held. */
                        uint32_t held = sample_pro.pro.hold | t;
                        const uint32_t metrics_chord = WPAD_PRO_BUTTON_LEFT | WPAD_PRO_BUTTON_R;
                        if ((held & metrics_chord) == metrics_chord && (t & metrics_chord)) metrics_visible = !metrics_visible;
                        if ((t & WPAD_PRO_BUTTON_LEFT) && !(held & WPAD_PRO_BUTTON_R)) { if (left_is_extra(&menu)) flags |= IN_AMMO_SWITCH; else { vsync = !vsync; GX2SetSwapInterval(vsync ? 1 : 0); } }
                        if ((sample_pro.pro.trigger & WPAD_PRO_BUTTON_Y) && free_observer_on(&menu)) flags |= IN_TIME_STOP;
                        if (sample_pro.pro.trigger & WPAD_PRO_BUTTON_STICK_R) { if (menu.dynamic_time && !trophy_room) flags |= IN_NIGHT_VISION; else mipmaps = !mipmaps; }
                        if (sample_pro.pro.trigger & WPAD_PRO_BUTTON_STICK_L) { if (menu.dynamic_time && !trophy_room) flags |= IN_FLASHLIGHT; else tv_scaled = !tv_scaled; }
                        if ((t & WPAD_PRO_BUTTON_R) && !(held & WPAD_PRO_BUTTON_LEFT)) tv_map = !tv_map;
                        if (sample_pro.pro.trigger & WPAD_PRO_BUTTON_MINUS) gamepad_game = !gamepad_game;
                    }
                } else if (kerr != KPAD_ERROR_NO_SAMPLES) { pro_valid[channel] = 0; }
                if (!pro_valid[channel]) continue;
                if ((pro[channel].pro.hold & WPAD_PRO_BUTTON_A) && !hud.prompt) flags |= 1;
                if ((pro[channel].pro.hold & WPAD_PRO_BUTTON_ZR) && !trophy_room) flags |= 16;
                if (pro[channel].pro.leftStick.x > 0.25f || pro[channel].pro.leftStick.x < -0.25f) lx = pro[channel].pro.leftStick.x;
                if (pro[channel].pro.leftStick.y > 0.25f || pro[channel].pro.leftStick.y < -0.25f) ly = pro[channel].pro.leftStick.y;
                if (pro[channel].pro.rightStick.x > 0.25f || pro[channel].pro.rightStick.x < -0.25f) rx = pro[channel].pro.rightStick.x;
                if (pro[channel].pro.rightStick.y > 0.25f || pro[channel].pro.rightStick.y < -0.25f) ry = pro[channel].pro.rightStick.y;
            }
            // Retain edge-triggered toggles across frames with no simulation step.
            pending_toggles ^= flags & (4270u | IN_NIGHT_VISION | IN_FLASHLIGHT);
            pending_toggles |= flags & (32u | IN_ESCAPE | IN_YES | IN_NO | IN_RESTART | IN_PAUSE | (15u << 20));
            /* A tapped call carries its index + 1 from IN_CALL_SHIFT; the latest wins. */
            const uint32_t call_bits = ~0u << IN_CALL_SHIFT;
            if (flags & call_bits) pending_toggles = (pending_toggles & ~call_bits) | (flags & call_bits);
            /* A tapped weapon carries its slot in bits 16-18; the latest tap wins. */
            if (flags & 64) pending_toggles = (pending_toggles & ~(64u | (7u << 16))) | (flags & (64u | (7u << 16)));
            OSTime now = OSGetTime();
            uint64_t elapsed = now > previous_time ? (uint64_t)(now - previous_time) : 0;
            previous_time = now;
            // Drop excess time after a long pause instead of an unbounded catch-up.
            const uint64_t max_elapsed = OSMillisecondsToTicks(128);
            if (elapsed > max_elapsed) elapsed = max_elapsed;
            accumulated += elapsed;
            if (accumulated > max_elapsed) accumulated = max_elapsed;
            mark = OSGetTime();
            /* The benchmark runs a fixed game time per frame instead. */
            if (bench.running) {
                accumulated = 0;
                if (!bench.pause) { c2_bench_step(bench.handle, sim, bench.frame); sim_ticks = 2; }
            }
            while (accumulated >= step_ticks) {
                ++sim_ticks;
                c2_move_tick(sim, lx, ly, rx, ry, (flags & 17) | pending_toggles, &snap);
                pending_toggles = 0;
                accumulated -= step_ticks;
                if (c2_hunt_dead(sim, &death.shots, &death.kills) || c2_hunt_outcome(sim)) break;
            }
            perf.simulation += OSGetTime() - mark;
            /* DHC OS: after the ticks the screens take the input, and finish
             * and save the hunt themselves; SCREEN_NONE with the look off. */
            uint32_t screen_held = gamepad.hold & VPAD_SCREEN_HELD;
            for (int channel = 0; channel < 4; ++channel) if (pro_valid[channel]) screen_held |= pro[channel].pro.hold & PRO_SCREEN_HELD;
            uint32_t was = screen;
            screen = c2_hunt_screens(sim, ui, screen_buttons, screen_held != 0, (uint32_t)screen_touched, screen_x, screen_y,
                                     (uint32_t)OSTicksToMilliseconds(elapsed));
            /* A press that opened or answered a screen is not the hunt's. */
            if (screen != SCREEN_NONE || was != SCREEN_NONE) pending_toggles = 0;
            if (screen != SCREEN_NONE) tele_pick = 0;
            if (screen == SCREEN_STILL && was != SCREEN_STILL) audio_silence(1);
            if (screen == SCREEN_MAIN_MENU) {
                lifecycle_checkpoint("save-diag: DHC OS screens path to the title: save_profile not called here");
                GX2DrawDone();
                audio_silence(1);
                session_result = HUNT_MAIN_MENU;
                break;
            }
            /* Left (the exit confirmed): the trophies, score and kills are
             * saved, back to the title. Y at the exit prompt starts over
             * unsaved; dying keeps only the kills in the record. */
            uint32_t outcome = c2_hunt_outcome(sim);
            if (outcome == 1) {
                GX2DrawDone();
                audio_silence(1);
                lifecycle_checkpoint("save-diag: leave path: hunt left, finishing and saving");
                c2_hunt_finish(sim, ui, 1);
                save_profile(ui);
                session_result = HUNT_MAIN_MENU;
                break;
            }
            int dead = c2_hunt_dead(sim, &death.shots, &death.kills);
            if (outcome == 2 || dead || screen == SCREEN_RESTART) {
                int action = HUNT_RESTART;
                if (screen == SCREEN_RESTART) {
                    audio_silence(0);
                } else {
                    lifecycle_checkpoint("save-diag: death/restart path: finishing and saving");
                    c2_hunt_finish(sim, ui, 0);
                    save_profile(ui);
                }
                if (dead) {
                    audio_silence(1);
                    GX2DrawDone();
                    action = run_menu(ui, 1, death.shots, death.kills);
                    audio_silence(0);
                }
                if (action == HUNT_RESTART) {
                    hunt_seed = next_hunt_seed();
                    if (c2_restart_hunt(sim, hunt_seed)) OSFatal("Hunt restart failed");
                    static_view.valid = 0; resident.attempted = 0; resident.active = 0; terrain_resident.reset = 1;
                    pending_toggles = 0; accumulated = 0; previous_time = OSGetTime();
                    memset(&gamepad, 0, sizeof(gamepad)); memset(pro, 0, sizeof(pro)); memset(pro_valid, 0, sizeof(pro_valid));
                    memset(&perf, 0, sizeof(perf)); touch_down = 0; tv_map = 0; tele_pick = 0;
                    prev_hud = (HudState){-1, 2, -1, -1, UINT32_MAX};
                    screen = SCREEN_NONE; screen_touched = 0;
                    continue;
                }
                session_result = action;
                break;
            }
            /* The previous frame was submitted without waiting: the CPU ran
             * input and simulation while the GPU drew it. Wait here, before
             * the first CPU write to anything the GPU reads. */
            mark = OSGetTime(); GX2DrawDone(); frame_wait += OSGetTime() - mark;
            /* GPU is idle before rewriting the small sky texture. Atlases stay resident. */
            uint32_t next_daylight = c2_daylight(sim, world_daylight, &world_flashlight);
            if (next_daylight != 0) c2_fog_color(sim, fog_color);
            if (next_daylight != daylight_stamp) {
                if (c2_sky_texture(sim, sky_tex.surface.image, sky_tex.surface.pitch)) OSFatal("Dynamic sky update failed");
                GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, sky_tex.surface.image, sky_tex.surface.imageSize);
                daylight_stamp = next_daylight;
            }
            DCInvalidateRange(gpu_stamp, sizeof(gpu_stamp));
            if (gpu_stamp[1] > gpu_stamp[0] && gpu_stamp[2] >= gpu_stamp[1]) {
                gpu_tv = GX2GPUTimeToCPUTime(gpu_stamp[1]) - GX2GPUTimeToCPUTime(gpu_stamp[0]);
                gpu_drc = GX2GPUTimeToCPUTime(gpu_stamp[2]) - GX2GPUTimeToCPUTime(gpu_stamp[1]);
            }
            overlay_start = OSGetTime();
            if (overlay_due && metrics_visible) perf_update(&perf_tex, &overlay_perf);
            overlay_ticks += OSGetTime() - overlay_start;
            OSTime hud_start = OSGetTime();
            c2_hud_state(sim, &hud);
            if (hud.call != prev_hud.call) call_page = (int)c2_call_page(sim);
            if (hud.call != prev_hud.call || hud.weapon != prev_hud.weapon || call_page != prev_call_page) {
                if (c2_icon_atlas(sim, icons_tex.surface.image, icons_tex.surface.pitch, call_page, hud.weapon)) OSFatal("HUD: call icon update failed");
                call_labels(&icons_tex, sim, call_page);
                prev_call_page = call_page;
                GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, icons_tex.surface.image, icons_tex.surface.imageSize);
            }
            if (hud.call != prev_hud.call || hud.weapon != prev_hud.weapon || hud.ammo != prev_hud.ammo || hud.weapon_ready != prev_hud.weapon_ready || hud.kills != prev_hud.kills || hud.lethal != prev_hud.lethal || hud.tranq != prev_hud.tranq || hud.darts != prev_hud.darts || hud.mode != prev_hud.mode || hud_dirty) { char weapon[24]; hud_update(&hud_tex, &hud, c2_weapon_label(sim, (uint32_t)hud.weapon, weapon, sizeof(weapon)) ? NULL : weapon, menu.mode == MODE_TROPHY ? "TROPHY ROOM" : "OBSERVER", drc_zoom, screens_on); prev_hud = hud; hud_dirty = 0; }
            {
                float *op = GX2RLockBufferEx(&overlay_pos, 0), *ou = GX2RLockBufferEx(&overlay_uv, 0);
                if (!op || !ou) OSFatal("Overlay: buffer lock failed");
                uint32_t r = c2_overlay_draw(ui, sim, overlay_tex.surface.image, overlay_tex.surface.pitch, op, ou, tv_map ? OVERLAY_MAP : 0);
                GX2RUnlockBufferEx(&overlay_pos, 0); GX2RUnlockBufferEx(&overlay_uv, 0);
                overlay_quads = r & 255;
                if (r & 256) GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, overlay_tex.surface.image, overlay_tex.surface.imageSize);
            }
            bench.hud = OSGetTime() - hud_start;
            memset(&stream_upload, 0, sizeof(stream_upload));
            int atlas_mode = tiled_atlases ? 1 + mipmaps : 0;
            GX2Texture *terrain_tex = !tiled_atlases ? &atlas : mipmaps ? &tiled_atlas : &flat_atlas;
            GX2Texture *object_tex = !tiled_atlases ? &object_atlas : mipmaps ? &tiled_object_atlas : &flat_object_atlas;
            GX2Texture *actor_tex = !tiled_atlases ? &actor_atlas : mipmaps ? &tiled_actor_atlas : &flat_actor_atlas;
            perf.tiled_atlases = atlas_mode; perf.vsync = vsync; perf.static_cache_enabled = static_cache_enabled;
            int death_active = c2_death_active(sim);
            world_zoom = c2_hunt_zoom(sim);
            world_water_t = c2_water_time(sim);
            /* A DHC OS screen shows over the world on both displays, as the
             * death playback does. */
            int world_only = death_active || screen != SCREEN_NONE;
            int show_map[2] = {map_view_visible(world_only, 0, gamepad_game, 0),
                              map_view_visible(world_only, 0, gamepad_game, 1)};
            int world_visible = !show_map[0] || !show_map[1];
            uint32_t count = 0, object_count = 0, actor_count = 0, weapon_count = 0, water_count = 0, sky_count = 0;
            int static_reused = 0;
            uint32_t scenery_uploaded = 0;
            if (world_visible) {
                float static_key[7]; c2_static_view_key(sim, static_key);
                if (resident_enabled && (!resident.attempted || resident.cell[0] != static_key[5] || resident.cell[1] != static_key[6])) {
                    mark = OSGetTime();
                    float *rp = stream_lock(&object_positions), *ra = stream_lock(&object_attrs);
                    if (!rp || !ra) OSFatal("Scenery: resident buffer lock failed");
                    uint32_t written = 0;
                    int32_t uploaded = c2_scenery_resident_prepare(sim, !resident.attempted || !resident.active, rp, ra,
                                                                   object_positions.elemCount, scenery_written, 149 * 149, &written);
                    scenery_uploaded = uploaded < 0 ? 0u : (uint32_t)uploaded;
                    stream_unlock_ranges(&object_positions, scenery_written, written); stream_unlock_ranges(&object_attrs, scenery_written, written);
                    resident.attempted = 1; resident.active = uploaded >= 0;
                    resident.cell[0] = static_key[5]; resident.cell[1] = static_key[6];
                    static_view.valid = 0;
                    perf.scenery += OSGetTime() - mark;
                }
                if (resident_enabled != terrain_resident.active) {
                    terrain_resident.active = resident_enabled; terrain_resident.reset = 1;
                }
                if (terrain_resident.active && (terrain_resident.reset || terrain_resident.cell[0] != static_key[5] || terrain_resident.cell[1] != static_key[6])) {
                    mark = OSGetTime();
                    float *tp = stream_lock(&positions), *ta = stream_lock(&colors);
                    float *wp = stream_lock(&water_pos), *wa = stream_lock(&water_attr);
                    if (!tp || !ta || !wp || !wa) OSFatal("Terrain: resident buffer lock failed");
                    uint32_t written = 0;
                    if (c2_terrain_resident_update(sim, terrain_resident.reset, tp, ta, wp, wa, terrain_written, 37 * 37, &written) == UINT32_MAX)
                        OSFatal("Terrain: resident range overflow");
                    GX2RBuffer *streams[4] = {&positions, &colors, &water_pos, &water_attr};
                    for (int i = 0; i < 4; ++i) stream_unlock_ranges(streams[i], terrain_written, written);
                    terrain_resident.reset = 0;
                    terrain_resident.cell[0] = static_key[5]; terrain_resident.cell[1] = static_key[6];
                    static_view.valid = 0;
                    perf.terrain += OSGetTime() - mark;
                }
                static_reused = static_view_matches(&static_view, static_key, static_cache_enabled);
                if (static_reused) {
                    count = static_view.terrain; object_count = static_view.scenery;
                    water_count = static_view.water; sky_count = static_view.sky;
                }
                mark = OSGetTime();
                float *p, *c;
                if (!static_reused) {
                    if (terrain_resident.active) {
                        c2_terrain_resident_ranges(sim, terrain_ranges, water_ranges, 37 * 37, &terrain_resident.terrain_ranges, &count,
                                                   &terrain_resident.water_ranges, &water_count);
                    } else {
                        p = stream_lock(&positions); c = stream_lock(&colors);
                        if (!p || !c) OSFatal("Terrain probe: buffer lock failed");
                        count = c2_terrain_vertices(sim, p, c);
                        stream_unlock(&positions, count); stream_unlock(&colors, count);
                    }
                    perf.terrain += OSGetTime() - mark; mark = OSGetTime();
                    if (resident.active) {
                        resident.range_count = c2_scenery_resident_ranges(sim, scenery_ranges, 149*149, &object_count);
                        if (resident.range_count == UINT32_MAX) OSFatal("Scenery: resident range overflow");
                    } else {
                        p = stream_lock(&object_positions); c = stream_lock(&object_attrs);
                        if (!p || !c) OSFatal("Scenery probe: object buffer lock failed");
                        object_count = c2_scenery_vertices(sim, p, c, object_positions.elemCount);
                        scenery_uploaded = object_count;
                        stream_unlock(&object_positions, object_count); stream_unlock(&object_attrs, object_count);
                    }
                    perf.scenery += OSGetTime() - mark; mark = OSGetTime();
                }
                mark = OSGetTime();
                p = stream_lock(&actor_positions); c = stream_lock(&actor_attrs);
                if (!p || !c) OSFatal("Hunt probe: actor buffer lock failed");
                actor_count = c2_actor_vertices(sim, p, c, actor_positions.elemCount, 0);
                stream_unlock(&actor_positions, actor_count); stream_unlock(&actor_attrs, actor_count);
                uint64_t gun_start = OSGetTime();
                p = stream_lock(&weapon_positions); c = stream_lock(&weapon_attrs);
                if (!p || !c) OSFatal("Hunt probe: weapon buffer lock failed");
                weapon_count = c2_actor_vertices(sim, p, c, weapon_positions.elemCount, 1);
                stream_unlock(&weapon_positions, weapon_count); stream_unlock(&weapon_attrs, weapon_count);
                gun_ticks = OSGetTime() - gun_start;
                perf.actors += OSGetTime() - mark; perf.actor_v = actor_count; mark = OSGetTime();
                if (!static_reused) {
                    if (!terrain_resident.active) {
                        p = stream_lock(&water_pos); c = stream_lock(&water_attr);
                        if (!p || !c) OSFatal("Water probe: buffer lock failed");
                        water_count = c2_water_vertices(sim, p, c);
                        stream_unlock(&water_pos, water_count); stream_unlock(&water_attr, water_count);
                    }
                    perf.water += OSGetTime() - mark; mark = OSGetTime();
                    p = stream_lock(&sky_pos); c = stream_lock(&sky_attr);
                    if (!p || !c) OSFatal("Sky probe: buffer lock failed");
                    sky_count = c2_sky_vertices(sim, p, c);
                    stream_unlock(&sky_pos, sky_count); stream_unlock(&sky_attr, sky_count);
                    perf.sky += OSGetTime() - mark;
                    static_view_save(&static_view, static_key, count, object_count, water_count, sky_count);
                }
            }
            mark = OSGetTime();
            perf.resident_enabled = resident_enabled; perf.resident_active = resident.active;
            perf.tv_scaled = tv_scaled && tv_target.available;
            perf.terrain_v = count; perf.scenery_v = object_count; perf.water_v = water_count; perf.actor_v = actor_count;
            float px, pz, dir_x, dir_z; c2_map_player(sim, &px, &pz, &dir_x, &dir_z);
            if (show_map[0] || show_map[1]) {
                // Restore the underlying map before painting the next mobile-style overlay.
                uint8_t *map_pixels = map_tex.surface.image;
                while (old_blip_count) { --old_blip_count; memcpy(map_pixels + old_blips[old_blip_count].offset, old_blips[old_blip_count].rgba, 4); }
                if (old_x >= 0) for (int dz = 0; dz < 151; ++dz) for (int dx = 0; dx < 151; ++dx)
                    memcpy(map_pixels + ((old_z + dz) * map_tex.surface.pitch + old_x + dx) * 4, saved + (dz * 151 + dx) * 4, 4);
                int mx = (int)px - 75, mz = (int)pz - 75;
                if (mx < 0) mx = 0; if (mx > 873) mx = 873;
                if (mz < 0) mz = 0; if (mz > 873) mz = 873;
                for (int dz = 0; dz < 151; ++dz) for (int dx = 0; dx < 151; ++dx) {
                    uint8_t *pixel = map_pixels + ((mz + dz) * map_tex.surface.pitch + mx + dx) * 4;
                    memcpy(saved + (dz * 151 + dx) * 4, pixel, 4);
                    float ax = (mx + dx) - px, az = (mz + dz) - pz;
                    float forward = ax * dir_x + az * dir_z;
                    float side = ax * -dir_z + az * dir_x;
                    float radius2 = ax * ax + az * az;
                    // The view range is 74 cells each way: a ring (wider
                    // zoomed out, where a texel is half a screen pixel).
                    int ring = drc_zoom ? radius2 >= 5256.25f && radius2 <= 5700.25f
                                        : radius2 >= 5402.25f && radius2 <= 5550.25f;
                    if (menu.map_mobile) {
                        // The mobile game's: a yellow line and a forward sector.
                        if (radius2 <= 5476.0f && forward >= 0 && side >= -forward * 0.8f && side <= forward * 0.8f) {
                            pixel[0] = (uint8_t)((pixel[0] * 55 + 255 * 45) / 100);
                            pixel[1] = (uint8_t)((pixel[1] * 55 + 217 * 45) / 100);
                            pixel[2] = (uint8_t)((pixel[2] * 55 + 26 * 45) / 100);
                        }
                        if (ring) { pixel[0] = 255; pixel[1] = 217; pixel[2] = 26; }
                    } else if (ring) {
                        // The original's: 48 green dots.
                        float turn = atan2f(az, ax) * (48.0f / 6.2831853f);
                        if (turn - floorf(turn) < 0.3f) { pixel[0] = 0; pixel[1] = 143; pixel[2] = 0; }
                    }
                    // The hunter (red; yellow in the mobile look).
                    if (radius2 <= (drc_zoom ? 9.0f : 4.0f)) {
                        pixel[0] = menu.map_mobile ? 255 : 247; pixel[1] = menu.map_mobile ? 217 : 0; pixel[2] = menu.map_mobile ? 26 : 0;
                    }
                }
                // Animals: 3x3 texels on the GamePad's zoomed-in map; on a
                // whole-map view (a texel under half a GamePad pixel) a disc
                // 9 across, on a dark rim (every rim first, so a neighbour's
                // doesn't cut a dot), to be seen on green ground.
                RadarBlip blips[256]; uint32_t blip_count = c2_radar_blips(sim, blips, 256);
                int whole = drc_zoom || !show_map[1];
                for (int pass = whole ? 0 : 1; pass < 2; ++pass) for (uint32_t i = 0; i < blip_count; ++i) {
                    int x = (int)blips[i].x, z = (int)blips[i].z, reach = whole ? 5 : 1;
                    uint32_t rgba = pass == 0 ? 0x101010ffu : blips[i].rgba;
                    for (int dz = -reach; dz <= reach; ++dz) for (int dx = -reach; dx <= reach; ++dx) {
                        int bx = x + dx, bz = z + dz, d2 = dx * dx + dz * dz;
                        if (bx < 0 || bx >= 1024 || bz < 0 || bz >= 1024 || (whole && d2 > (pass == 0 ? 26 : 16))) continue;
                        uint32_t offset = (bz * map_tex.surface.pitch + bx) * 4;
                        old_blips[old_blip_count].offset = offset;
                        memcpy(old_blips[old_blip_count++].rgba, map_pixels + offset, 4);
                        map_pixels[offset] = rgba >> 24; map_pixels[offset + 1] = rgba >> 16;
                        map_pixels[offset + 2] = rgba >> 8; map_pixels[offset + 3] = rgba;
                    }
                }
                // The teleport spot picked: a yellow ring.
                if (tele_pick) {
                    int x = (int)(tele_x / 256.0f), z = (int)(tele_z / 256.0f), r0 = whole ? 49 : 9, r1 = whole ? 81 : 20;
                    for (int dz = -9; dz <= 9; ++dz) for (int dx = -9; dx <= 9; ++dx) {
                        int bx = x + dx, bz = z + dz, d2 = dx * dx + dz * dz;
                        if (bx < 0 || bx >= 1024 || bz < 0 || bz >= 1024 || d2 < r0 || d2 > r1) continue;
                        uint32_t offset = (bz * map_tex.surface.pitch + bx) * 4;
                        old_blips[old_blip_count].offset = offset;
                        memcpy(old_blips[old_blip_count++].rgba, map_pixels + offset, 4);
                        map_pixels[offset] = 242; map_pixels[offset + 1] = 217; map_pixels[offset + 2] = 51; map_pixels[offset + 3] = 255;
                    }
                }
                old_x = mx; old_z = mz;
                uint64_t cache_start = OSGetTime();
                GX2Invalidate(GX2_INVALIDATE_MODE_CPU_TEXTURE, map_tex.surface.image, map_tex.surface.imageSize);
                map_cache_ticks = OSGetTime() - cache_start;
            }
            // The preceding frame wait protects these CPU writes. Both streams
            // are prepared before either display can submit map draws.
            for (int display = 0; display < 2; ++display) if (show_map[display]) {
                float attrs[24]; map_view_uv(px, pz, display == 1 && !drc_zoom ? 256.0f : 1024.0f, attrs);
                if (display == 1) memcpy(drc_uv, attrs, sizeof(attrs));
                float *ma = GX2RLockBufferEx(&map_attr[display], 0);
                if (!ma) OSFatal("Map probe: UV lock failed");
                memcpy(ma, attrs, sizeof(attrs));
                GX2RUnlockBufferEx(&map_attr[display], 0);
            }
            perf.map += OSGetTime() - mark;
            draw_start = OSGetTime();
            if (hunt_frames == 0) lifecycle_checkpoint("hunt frame 0: simulation done; WHBGfxBeginRender");
            OSTime begin_start = OSGetTime();
            WHBGfxBeginRender();
            bench.begin_wait = OSGetTime() - begin_start;
            GX2SampleBottomGPUCycle(&gpu_stamp[0]);
            uint32_t tv_world = 0;
            for (int display = 0; display < 2; ++display) {
                if (display == 0) WHBGfxBeginRenderTV(); else WHBGfxBeginRenderDRC();
                /* The TV's world goes to its 720p target (tv_target.h). */
                int scaled = display == 0 && !show_map[0] && tv_scaled && tv_target_bind(&tv_target);
                if (scaled) {
                    GX2ClearColor(&tv_target.color, fog_color[0], fog_color[1], fog_color[2], 1.0f);
                    GX2ClearDepthStencilEx(&tv_target.depth, tv_target.depth.depthClear, 0, GX2_CLEAR_FLAGS_DEPTH);
                    WHBGfxBeginRenderTV(); // the clears leave their own state
                    GX2SetColorBuffer(&tv_target.color, GX2_RENDER_TARGET_0); GX2SetDepthBuffer(&tv_target.depth);
                    GX2SetScissor(0, 0, TV_WORLD_WIDTH, TV_WORLD_HEIGHT);
                } else if (show_map[display]) WHBGfxClearColor(0.06f, 0.16f, 0.09f, 1.0f);
                else WHBGfxClearColor(fog_color[0], fog_color[1], fog_color[2], 1.0f);
                /* Set after the clear, which restores the context state. The
                 * world uses depth 0.02..1; the view model gets the front
                 * 0..0.02 with its own depth test (as on the 3DS), so its
                 * inner parts stay hidden and the world never covers it. */
                GX2ColorBuffer *target = scaled ? &tv_target.color : display == 0 ? WHBGfxGetTVColourBuffer() : WHBGfxGetDRCColourBuffer();
                float target_w = (float)target->surface.width, target_h = (float)target->surface.height;
                if (display == 0 && !show_map[0]) tv_world = target->surface.height;
                GX2SetViewport(0.0f, 0.0f, target_w, target_h, 0.02f, 1.0f);
                if (show_map[display]) {
                    GX2SetDepthOnlyControl(FALSE, FALSE, GX2_COMPARE_FUNC_ALWAYS);
                    GX2SetCullOnlyControl(GX2_FRONT_FACE_CCW, FALSE, FALSE);
                    GX2SetShaderMode(GX2_SHADER_MODE_UNIFORM_REGISTER);
                    world_shader_use(&world, no_fog, 0.0f);
                    GX2SetPixelTexture(&map_tex, world.sampler); GX2SetPixelSampler(&map_sampler, world.sampler);
                    GX2RSetAttributeBuffer(&map_pos, 0, map_pos.elemSize, 0); GX2RSetAttributeBuffer(&map_attr[display], 1, map_attr[display].elemSize, 0);
                    GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 6, 0, 1);
                    if (display == 1) {
                        GX2SetPixelTexture(&icons_tex, world.sampler);
                        GX2RSetAttributeBuffer(&gun_icon_pos, 0, gun_icon_pos.elemSize, 0); GX2RSetAttributeBuffer(&gun_icon_attr, 1, gun_icon_attr.elemSize, 0);
                        GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 48, 0, 1);
                        GX2RSetAttributeBuffer(&call_icon_pos, 0, call_icon_pos.elemSize, 0); GX2RSetAttributeBuffer(&call_icon_attr, 1, call_icon_attr.elemSize, 0);
                        GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 6, 0, 1);
                        GX2SetPixelTexture(&hud_tex, world.sampler);
                        GX2RSetAttributeBuffer(&panel_ammo_pos, 0, panel_ammo_pos.elemSize, 0); GX2RSetAttributeBuffer(&panel_ammo_attr, 1, panel_ammo_attr.elemSize, 0);
                        GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 6, 0, 1);
                        GX2RSetAttributeBuffer(&panel_kills_pos, 0, panel_kills_pos.elemSize, 0); GX2RSetAttributeBuffer(&panel_kills_attr, 1, panel_kills_attr.elemSize, 0);
                        GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 6, 0, 1);
                        GX2RSetAttributeBuffer(&zoom_pos, 0, zoom_pos.elemSize, 0); GX2RSetAttributeBuffer(&zoom_attr, 1, zoom_attr.elemSize, 0);
                        GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 6, 0, 1);
                        if (screens_on) {
                            GX2RSetAttributeBuffer(&field_menu_pos, 0, field_menu_pos.elemSize, 0); GX2RSetAttributeBuffer(&field_menu_attr, 1, field_menu_attr.elemSize, 0);
                            GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 6, 0, 1);
                        }
                        if (tele_pick) {
                            GX2RSetAttributeBuffer(&confirm_pos, 0, confirm_pos.elemSize, 0); GX2RSetAttributeBuffer(&confirm_attr, 1, confirm_attr.elemSize, 0);
                            GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 6, 0, 1);
                        }
                    }
                    if (display == 0) WHBGfxFinishRenderTV(); else WHBGfxFinishRenderDRC();
                    continue;
                }
                GX2SetDepthOnlyControl(FALSE, FALSE, GX2_COMPARE_FUNC_ALWAYS);
                GX2SetCullOnlyControl(GX2_FRONT_FACE_CCW, FALSE, FALSE);
                GX2SetShaderMode(GX2_SHADER_MODE_UNIFORM_REGISTER);
                world_shader_use(&world, fog_color, -1.0f);
                GX2SetPixelTexture(&sky_tex, world.sampler); GX2SetPixelSampler(&sky_sampler, world.sampler);
                GX2RSetAttributeBuffer(&sky_pos, 0, sky_pos.elemSize, 0); GX2RSetAttributeBuffer(&sky_attr, 1, sky_attr.elemSize, 0);
                GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, sky_count, 0, 1);
                GX2SetDepthOnlyControl(TRUE, TRUE, GX2_COMPARE_FUNC_LESS);
                GX2SetCullOnlyControl(GX2_FRONT_FACE_CCW, FALSE, FALSE);
                GX2SetShaderMode(GX2_SHADER_MODE_UNIFORM_REGISTER);
                const float terrain_fog = terrain_resident.active ? -4.0f : -3.0f;
                world_shader_use(&opaque, fog_color, terrain_fog);
                GX2SetPixelTexture(terrain_tex, opaque.sampler); GX2SetPixelSampler(&sampler, opaque.sampler);
                GX2RSetAttributeBuffer(&positions, 0, positions.elemSize, 0); GX2RSetAttributeBuffer(&colors, 1, colors.elemSize, 0);
                if (terrain_resident.active) {
                    world_camera(&opaque, sim);
                    for (uint32_t range = 0; range < terrain_resident.terrain_ranges; ++range)
                        GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, terrain_ranges[range].count, terrain_ranges[range].first, 1);
                } else GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, count, 0, 1);
                if (object_count || actor_count) {
                    world_shader_use(&world, fog_color, -2.0f);
                    world_camera(&world, sim);
                    GX2SetPixelSampler(&sampler, world.sampler);
                }
                if (object_count) {
                    GX2SetPixelTexture(object_tex, world.sampler);
                    GX2RSetAttributeBuffer(&object_positions, 0, object_positions.elemSize, 0);
                    GX2RSetAttributeBuffer(&object_attrs, 1, object_attrs.elemSize, 0);
                    if (resident.active) {
                        for (uint32_t range = 0; range < resident.range_count; ++range)
                            GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, scenery_ranges[range].count, scenery_ranges[range].first, 1);
                    } else GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, object_count, 0, 1);
                }
                if (actor_count) {
                    GX2SetPixelTexture(actor_tex, world.sampler);
                    GX2RSetAttributeBuffer(&actor_positions, 0, actor_positions.elemSize, 0);
                    GX2RSetAttributeBuffer(&actor_attrs, 1, actor_attrs.elemSize, 0);
                    /* The animals, then (Show shadows) their shadows: blended over
                     * the ground, no depth write. */
                    const uint32_t actor_solid = c2_shadow_start() < actor_count ? c2_shadow_start() : actor_count;
                    if (actor_solid) GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, actor_solid, 0, 1);
                    if (actor_solid < actor_count) {
                        GX2SetDepthOnlyControl(TRUE, FALSE, GX2_COMPARE_FUNC_LESS);
                        GX2SetColorControl(GX2_LOGIC_OP_COPY, 1, FALSE, TRUE);
                        GX2SetBlendControl(GX2_RENDER_TARGET_0, GX2_BLEND_MODE_SRC_ALPHA, GX2_BLEND_MODE_INV_SRC_ALPHA, GX2_BLEND_COMBINE_MODE_ADD,
                                           TRUE, GX2_BLEND_MODE_ZERO, GX2_BLEND_MODE_ONE, GX2_BLEND_COMBINE_MODE_ADD);
                        GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, actor_count - actor_solid, actor_solid, 1);
                        GX2SetColorControl(GX2_LOGIC_OP_COPY, 0, FALSE, TRUE);
                        GX2SetDepthOnlyControl(TRUE, TRUE, GX2_COMPARE_FUNC_LESS);
                    }
                }
                if (water_count) {
                    world_shader_use(&opaque, fog_color, terrain_fog);
                    GX2SetPixelTexture(terrain_tex, opaque.sampler); GX2SetPixelSampler(&sampler, opaque.sampler);
                    GX2RSetAttributeBuffer(&water_pos, 0, water_pos.elemSize, 0);
                    GX2RSetAttributeBuffer(&water_attr, 1, water_attr.elemSize, 0);
                    if (terrain_resident.active) {
                        world_camera(&opaque, sim);
                        for (uint32_t range = 0; range < terrain_resident.water_ranges; ++range)
                            GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, water_ranges[range].count, water_ranges[range].first, 1);
                    } else GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, water_count, 0, 1);
                }
                if (weapon_count) {
                    GX2SetViewport(0.0f, 0.0f, target_w, target_h, 0.0f, 0.02f);
                    GX2SetDepthOnlyControl(TRUE, TRUE, GX2_COMPARE_FUNC_LESS);
                    world_shader_use(&world, fog_color, 1.0f);
                    GX2SetPixelTexture(actor_tex, world.sampler); GX2SetPixelSampler(&sampler, world.sampler);
                    GX2RSetAttributeBuffer(&weapon_positions, 0, weapon_positions.elemSize, 0);
                    GX2RSetAttributeBuffer(&weapon_attrs, 1, weapon_attrs.elemSize, 0);
                    const uint32_t weapon_solid = c2_weapon_transparent_start() < weapon_count ? c2_weapon_transparent_start() : weapon_count;
                    if (weapon_solid) GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, weapon_solid, 0, 1);
                    if (weapon_solid < weapon_count) {
                        /* Holo-sight glass: blended over the gun, no depth write. */
                        GX2SetDepthOnlyControl(TRUE, FALSE, GX2_COMPARE_FUNC_LESS);
                        GX2SetColorControl(GX2_LOGIC_OP_COPY, 1, FALSE, TRUE);
                        GX2SetBlendControl(GX2_RENDER_TARGET_0, GX2_BLEND_MODE_SRC_ALPHA, GX2_BLEND_MODE_INV_SRC_ALPHA, GX2_BLEND_COMBINE_MODE_ADD,
                                           TRUE, GX2_BLEND_MODE_ZERO, GX2_BLEND_MODE_ONE, GX2_BLEND_COMBINE_MODE_ADD);
                        GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, weapon_count - weapon_solid, weapon_solid, 1);
                        GX2SetColorControl(GX2_LOGIC_OP_COPY, 0, FALSE, TRUE);
                    }
                    GX2SetViewport(0.0f, 0.0f, target_w, target_h, 0.02f, 1.0f);
                }
                GX2SetDepthOnlyControl(FALSE, FALSE, GX2_COMPARE_FUNC_ALWAYS);
                if (scaled) {
                    /* The world is done: scale it up onto the TV's own
                     * buffer; the rest draws over it at full resolution. */
                    GX2Invalidate(GX2_INVALIDATE_MODE_COLOR_BUFFER | GX2_INVALIDATE_MODE_TEXTURE,
                                  tv_target.color.surface.image, tv_target.color.surface.imageSize);
                    GX2ColorBuffer *tv = WHBGfxGetTVColourBuffer();
                    GX2SetColorBuffer(tv, GX2_RENDER_TARGET_0); GX2SetDepthBuffer(WHBGfxGetTVDepthBuffer());
                    target_w = (float)tv->surface.width; target_h = (float)tv->surface.height;
                    GX2SetViewport(0.0f, 0.0f, target_w, target_h, 0.02f, 1.0f);
                    GX2SetScissor(0, 0, tv->surface.width, tv->surface.height);
                    GX2SetFetchShader(&overlay_shader.fetchShader); GX2SetVertexShader(overlay_shader.vertexShader); GX2SetPixelShader(overlay_shader.pixelShader);
                    GX2SetPixelTexture(&tv_target.texture, overlay_sampler_location); GX2SetPixelSampler(&tv_sampler, overlay_sampler_location);
                    GX2RSetAttributeBuffer(&tv_quad_pos, 0, tv_quad_pos.elemSize, 0); GX2RSetAttributeBuffer(&tv_quad_uv, 1, tv_quad_uv.elemSize, 0);
                    GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 6, 0, 1);
                }
                world_shader_use(&world, no_fog, 0.0f);
                GX2SetPixelTexture(&hud_tex, world.sampler); GX2SetPixelSampler(&map_sampler, world.sampler);
                if (display == 1 || !gamepad_connected) {
                    GX2RSetAttributeBuffer(&hud_pos, 0, hud_pos.elemSize, 0); GX2RSetAttributeBuffer(&hud_attr, 1, hud_attr.elemSize, 0);
                    GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 6, 0, 1);
                }
                if (display == 0 && metrics_visible) {
                    GX2SetPixelTexture(&perf_tex, world.sampler); GX2SetPixelSampler(&sampler, world.sampler);
                    GX2RSetAttributeBuffer(&perf_pos, 0, perf_pos.elemSize, 0); GX2RSetAttributeBuffer(&perf_attr, 1, perf_attr.elemSize, 0);
                    GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, 6, 0, 1);
                }
                if (overlay_quads) {
                    GX2SetColorControl(GX2_LOGIC_OP_COPY, 1, FALSE, TRUE);
                    GX2SetBlendControl(GX2_RENDER_TARGET_0, GX2_BLEND_MODE_SRC_ALPHA, GX2_BLEND_MODE_INV_SRC_ALPHA, GX2_BLEND_COMBINE_MODE_ADD,
                                       TRUE, GX2_BLEND_MODE_ZERO, GX2_BLEND_MODE_ONE, GX2_BLEND_COMBINE_MODE_ADD);
                    GX2SetFetchShader(&overlay_shader.fetchShader); GX2SetVertexShader(overlay_shader.vertexShader); GX2SetPixelShader(overlay_shader.pixelShader);
                    GX2SetPixelTexture(&overlay_tex, overlay_sampler_location); GX2SetPixelSampler(&sampler, overlay_sampler_location);
                    GX2RSetAttributeBuffer(&overlay_pos, 0, overlay_pos.elemSize, 0); GX2RSetAttributeBuffer(&overlay_uv, 1, overlay_uv.elemSize, 0);
                    GX2DrawEx(GX2_PRIMITIVE_MODE_TRIANGLES, overlay_quads * 6, 0, 1);
                    GX2SetColorControl(GX2_LOGIC_OP_COPY, 0, FALSE, TRUE);
                }
                if (display == 0) WHBGfxFinishRenderTV(); else WHBGfxFinishRenderDRC();
                GX2SampleBottomGPUCycle(&gpu_stamp[1 + display]);
            }
            mark = OSGetTime();
            perf.draw += (uint64_t)(mark - draw_start) - draw_wait;
            /* WHBGfxFinishRender without its GX2DrawDone: the GPU draws this
             * frame while the CPU starts the next one. */
            if (hunt_frames == 0) lifecycle_checkpoint("hunt frame 0: draws submitted; swapping");
            GX2SwapScanBuffers(); GX2Flush();
            GX2SetTVEnable(TRUE); GX2SetDRCEnable(TRUE);
            if (hunt_frames++ == 0) lifecycle_checkpoint("hunt frame 0: presented");
            perf.present += OSGetTime() - mark;
            perf.wait += frame_wait + draw_wait; perf.frame += OSGetTime() - frame_start; perf.frames++;
            performance_frame(&perf, &before, frame_start, hunt_seed, tv_map, gamepad_game,
                sim_ticks, gun_ticks, map_cache_ticks, overlay_ticks, frame_wait, draw_wait, gpu_tv, gpu_drc, vsync,
                count, object_count, actor_count, weapon_count, water_count, sky_count, death_active, atlas_mode, static_cache_enabled, static_reused, resident_enabled, resident.active && world_visible,
                world_visible ? (resident.active ? resident.range_count : (object_count ? 1u : 0u)) : 0u, scenery_uploaded, tv_world);
            if (bench.running && bench_frame_end(sim, &perf, &before, frame_wait + draw_wait)) {
                /* The next scene is a session of its own. */
                GX2DrawDone();
                audio_silence(0);
                session_result = HUNT_MAIN_MENU;
                break;
            }
        }
    }
    /* The last frame may still be drawing; wait unless ProcUI already took
     * the GPU (the foreground release waited for it). */
    if (!lifecycle_exiting) GX2DrawDone();
    if (session_result != HUNT_MAIN_MENU) bench_stop();
    lifecycle_checkpoint("cleanup: profiler close begin");
    performance_close();
    lifecycle_checkpoint("cleanup: profiler close complete; audio stop begin");
    lifecycle_sim = NULL; lifecycle_suspended_audio = 0;
    audio_shutdown();
    lifecycle_checkpoint("cleanup: audio stopped; geometry free begin");
    // The last frame completed above or at the foreground release. Avoid a
    // redundant foreground-only wait after ProcUI has released the display.
    GX2RDestroyBufferEx(&positions, 0); GX2RDestroyBufferEx(&colors, 0);
    GX2RDestroyBufferEx(&object_positions, 0); GX2RDestroyBufferEx(&object_attrs, 0);
    GX2RDestroyBufferEx(&actor_positions, 0); GX2RDestroyBufferEx(&actor_attrs, 0);
    GX2RDestroyBufferEx(&weapon_positions, 0); GX2RDestroyBufferEx(&weapon_attrs, 0); free(actor_atlas.surface.image);
    GX2RDestroyBufferEx(&tv_quad_pos, 0); GX2RDestroyBufferEx(&tv_quad_uv, 0);
    GX2RDestroyBufferEx(&sky_pos, 0); GX2RDestroyBufferEx(&sky_attr, 0); free(sky_tex.surface.image);
    GX2RDestroyBufferEx(&water_pos, 0); GX2RDestroyBufferEx(&water_attr, 0);
    GX2RDestroyBufferEx(&perf_pos, 0); GX2RDestroyBufferEx(&perf_attr, 0); free(perf_tex.surface.image);
    GX2RDestroyBufferEx(&hud_pos, 0); GX2RDestroyBufferEx(&hud_attr, 0); free(hud_tex.surface.image);
    GX2RDestroyBufferEx(&overlay_pos, 0); GX2RDestroyBufferEx(&overlay_uv, 0); free(overlay_tex.surface.image);
    WHBGfxFreeShaderGroup(&overlay_shader);
    GX2RDestroyBufferEx(&panel_ammo_pos, 0); GX2RDestroyBufferEx(&panel_ammo_attr, 0);
    GX2RDestroyBufferEx(&panel_kills_pos, 0); GX2RDestroyBufferEx(&panel_kills_attr, 0);
    GX2RDestroyBufferEx(&zoom_pos, 0); GX2RDestroyBufferEx(&zoom_attr, 0);
    GX2RDestroyBufferEx(&confirm_pos, 0); GX2RDestroyBufferEx(&confirm_attr, 0);
    GX2RDestroyBufferEx(&field_menu_pos, 0); GX2RDestroyBufferEx(&field_menu_attr, 0);
    GX2RDestroyBufferEx(&gun_icon_pos, 0); GX2RDestroyBufferEx(&gun_icon_attr, 0); GX2RDestroyBufferEx(&call_icon_pos, 0); GX2RDestroyBufferEx(&call_icon_attr, 0); free(icons_tex.surface.image);
    GX2RDestroyBufferEx(&map_pos, 0); GX2RDestroyBufferEx(&map_attr[0], 0); GX2RDestroyBufferEx(&map_attr[1], 0); free(map_tex.surface.image);
    free(tiled_atlas.surface.image); free(tiled_object_atlas.surface.image); free(tiled_actor_atlas.surface.image);
    free(tiled_atlas.surface.mipmaps); free(tiled_object_atlas.surface.mipmaps); free(tiled_actor_atlas.surface.mipmaps);
    free(object_atlas.surface.image); free(atlas.surface.image);
    WHBGfxFreeShaderGroup(&world.group); WHBGfxFreeShaderGroup(&opaque.group);
    lifecycle_checkpoint("cleanup: geometry/textures freed; graphics shutdown begin");
    WHBGfxShutdown();
    lifecycle_checkpoint("cleanup: graphics shutdown complete; controllers/simulation free begin");
    if (sim) KPADShutdown();
    /* A save still waiting is tried once more, else kept in a recovery copy. */
    if (sim) { lifecycle_checkpoint("save-diag: cleanup: c2_hunt_screens_close"); c2_hunt_screens_close(sim, ui); }
    c2_move_destroy(sim);
    lifecycle_checkpoint("cleanup: simulation freed; closing trace and releasing SD next");
    lifecycle_trace_close();
    session_sd_release(mounted, added, session_result != HUNT_MAIN_MENU);
    lifecycle_checkpoint("cleanup: SD released (or deferred to exit); session complete");
    return session_result;
}

int main(int argc, char **argv) {
    /* HBL supplies the executable path. Keep RPX installs beside their own
     * data; WUHB's bundled install.txt takes precedence in app_folder_init. */
    if (argc > 0 && argv && argv[0]) {
        const char *apps = strstr(argv[0], "/wiiu/apps/");
        if (apps) {
            const char *name = apps + strlen("/wiiu/apps/");
            const char *slash = strchr(name, '/');
            size_t len = slash ? (size_t)(slash - name) : 0;
            if (len > 0 && len < sizeof(app_folder) && name[0] != '.') {
                size_t i;
                for (i = 0; i < len; ++i) {
                    char c = name[i];
                    if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
                          (c >= '0' && c <= '9') || c == '-' || c == '_')) break;
                }
                if (i == len) { memcpy(app_folder, name, len); app_folder[len] = 0; }
            }
        }
    }
    WHBProcInit();
    // WHB registers the HBL HOME-denied handler; keep our deferred-shutdown
    // loop informed as well, without polling WHBProcIsRunning again.
    ProcUIRegisterCallback(PROCUI_CALLBACK_HOME_BUTTON_DENIED, lifecycle_home_denied, NULL, 100);
    /* The console's own font for the menus; the bitmap font if unavailable. */
    void *font = NULL; uint32_t font_size = 0;
    if (!OSGetSharedData(OS_SHAREDDATATYPE_FONT_STANDARD, 0, &font, &font_size)) { font = NULL; font_size = 0; }
    void *ui = c2_menu_new(font, font_size);
    while (app_running()) {
        if (run_session(ui) != HUNT_MAIN_MENU) break;
    }
    lifecycle_checkpoint("main: resource cleanup complete; final exit begins");
    // Graphics/audio have already been dismantled; the final exit clears the
    // callbacks, then shuts ProcUI down (after SYSLaunchMenu when needed).
    lifecycle_final_exit();
    WHBProcShutdown();
    return 0;
}
