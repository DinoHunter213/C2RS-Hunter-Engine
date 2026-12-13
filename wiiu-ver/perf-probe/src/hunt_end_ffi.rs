//! What main.c calls for the DHC OS hunt screens (`debrief.rs`) and the
//! hunter's files.
use super::{menu_ref, sd_disk::SdDisk, Simulation};
use alloc::string::String;
use crate::debrief::{self, MenuStore, Pad};
use crate::menu::Menu;
use crate::ui;

/// Reads the hunter's save and record from the SD card, once as the app
/// starts. Returns a bit per file that is there but couldn't be read
/// (`PROFILE_*`).
#[no_mangle]
pub extern "C" fn c2_profile_load(ui: *mut core::ffi::c_void) -> u32 {
    let failed = menu_ref(ui).read_profiles(&mut SdDisk);
    u32::from(failed[0]) | u32::from(failed[1]) << 1
}

/// Writes the hunter's save and record as the menu holds them. Returns a bit
/// per file that couldn't be written (`PROFILE_*`); what failed is kept, and
/// tried again each frame it is due (`retry_saves`).
#[no_mangle]
pub extern "C" fn c2_profile_save(ui: *mut core::ffi::c_void) -> u32 {
    let m = menu_ref(ui);
    super::sd_disk::diag("save-diag: c2_profile_save called");
    let failed = m.save_profiles(&mut SdDisk);
    log_saves(m);
    failed
}

/// The SD card is about to be released (the app may be closing): one more
/// try at what waits, else a recovery copy (`Menu::close_profiles`).
#[no_mangle]
pub extern "C" fn c2_profile_close(ui: *mut core::ffi::c_void) {
    let m = menu_ref(ui);
    m.close_profiles(&mut SdDisk, &app_folder());
    log_saves(m);
}

/// The app's folder under `wiiu/apps/`.
fn app_folder() -> String {
    extern "C" {
        fn c2_app_folder() -> *const core::ffi::c_char;
    }
    // main.c's own NUL-terminated name, kept for the whole run.
    unsafe { core::ffi::CStr::from_ptr(c2_app_folder()) }.to_string_lossy().into_owned()
}

/// What the hunter's files have to say, to the console's log.
fn log_saves(m: &mut Menu) {
    for line in m.take_save_log().into_iter().chain(m.take_diag_log()) {
        // main.c's lines are short: a long reason takes several.
        for part in line.as_bytes().chunks(150) {
            unsafe { super::c2_checkpoint(part.as_ptr(), part.len()) };
        }
    }
}

/// A frame of `ms` for what couldn't be written; whether the notice changed.
pub(super) fn retry_saves(m: &mut Menu, ms: u32) -> bool {
    let changed = m.retry_profiles(&mut SdDisk, ms);
    log_saves(m);
    changed
}

/// 1 if this hunt has the DHC OS screens.
#[no_mangle]
pub extern "C" fn c2_hunt_screens_on(ptr: *mut core::ffi::c_void) -> u32 {
    let sim = unsafe { &*ptr.cast::<Simulation>() };
    u32::from(sim.debrief.is_some())
}

/// One frame of the DHC OS screens, after its ticks: `buttons` newly pressed
/// (`menu.h` MENU_*), whether any is down, and the GamePad's touch (its
/// 854x480). Returns `hunt_screen.h` SCREEN_*; 0 always with the look off.
#[no_mangle]
pub extern "C" fn c2_hunt_screens(ptr: *mut core::ffi::c_void, ui_ptr: *mut core::ffi::c_void, buttons: u32, held: u32, touched: u32, x: f32, y: f32, ms: u32) -> u32 {
    let sim = unsafe { &mut *ptr.cast::<Simulation>() };
    // Every frame of a hunt, with either look.
    let m = menu_ref(ui_ptr);
    retry_saves(m, ms.min(100));
    let Some(screens) = &mut sim.debrief else { return debrief::NONE };
    let pad = Pad {
        ms,
        buttons,
        held: held != 0,
        touch: (touched != 0).then(|| (x * ui::WIDTH / 854.0, y * ui::HEIGHT / 480.0)),
    };
    let state = screens.frame(&mut sim.hunt, &mut MenuStore { menu: m, disk: &mut SdDisk }, &pad);
    match state {
        // The new hunt starts from the trophies as saved.
        debrief::RESTART => sim.saved_room = m.room.clone(),
        debrief::MAIN_MENU => m.notice = screens.note(&sim.hunt),
        _ => {}
    }
    state
}

/// Before the simulation is destroyed and the SD card released: the screens
/// hand over what they couldn't write, and `c2_profile_close` follows.
#[no_mangle]
pub extern "C" fn c2_hunt_screens_close(ptr: *mut core::ffi::c_void, ui: *mut core::ffi::c_void) {
    let sim = unsafe { &mut *ptr.cast::<Simulation>() };
    if let Some(screens) = &mut sim.debrief {
        screens.close(&mut MenuStore { menu: menu_ref(ui), disk: &mut SdDisk });
    }
    c2_profile_close(ui);
}
