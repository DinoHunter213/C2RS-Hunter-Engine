# Test inventory

Every test entry point and what it needs, as of 2026-11-28. The machine-readable
form is the test catalog: `c2test list` shows it and `c2test doctor` says what
can run on a computer ([REGRESSION.md](REGRESSION.md#test-catalog-c2test)).
This page explains what the catalog entries stand for.

"CI" is the public workflows, which have no game files, no GPU tests, no
emulators and no Wine. "Audit" is `tools/regression_audit.py` with the steps of
`tools/regression-audit.example.toml`; a private configuration can differ.

## Entry points

| Entry point | Command (folder) | Needs beyond the toolchain | CI | Audit |
|---|---|---|---|---|
| PC workspace tests | `cargo test --locked --workspace --all-features` (`pc-ver`) | ALSA and udev headers; some tests draw off screen | Linux; Windows runs them without `--all-features` | Yes |
| Portable core | `cargo test --locked -p c2-core --no-default-features --features portable-hunt` (`pc-ver`) | – | Yes | Yes |
| Portable loader | the same with `portable-load` | – | Yes | No |
| Script conformance | `cargo run --locked -p c2-pc --features lua -- script-test crates/c2-script/conformance/NAME GAME [--hunt]` (`pc-ver`): `core_basics`, `core_hunt`, `core_hunt_info`, `core_weather` and `core_misc` (`--hunt` for the second to the fourth) | A game, or `--synthetic` for a made-up one | Yes, `--synthetic` | No |
| 3DS cooker and app logic | `cargo +stable test --locked -p c2-cook` (`3ds-ver`) | – | Yes | Yes |
| Android host | `cargo test --locked` (`android-ver`) | ALSA and udev headers; no SDK or NDK | Yes | No |
| Wii U portable C | `cc -std=c11 -UNDEBUG tests/NAME_test.c -lm` (`wiiu-ver/perf-probe`), 7 files | C compiler | Yes | Yes, also the legacy upload build |
| Tool tests | `python3 -m unittest discover -s tools -p 'test_*.py'` | Python 3.11+, `tools/requirements-test.txt`; one test needs `node` and skips without | Yes | Yes |
| Real-data report | `python tools/real_data_report.py [--require]` | Game installs under `source/` | Reports skips | No |
| Format parity | `c2-parity scan GAME...` (`pc-ver`) | Game installs | No | Yes |
| Gameplay scenarios | `c2-regress run` ([REGRESSION.md](REGRESSION.md)) | Game data; GPU for the render pass | Synthetic parts only | Yes |
| Original-engine scenarios | `c2-regress run --engine original` | Wine, clang, lld-link, Wine headers, original games | No | Yes |
| Texture reviews | `c2-pc texture-review`; `tools/texture-review-original.py` | Game data, GPU; Wine, NumPy and Pillow for the original | No | Yes |
| Native scene review | `tools/scene-review-original.py` | A kept audit work folder, Wine | No | No |
| Render repeat | `cargo test -p c2-pc render_passes_repeat -- --ignored` (`pc-ver`, `C2_ORIGINAL_DIR`) | Carnivores 2, GPU | No | No |
| Hunt end | `cargo test -p c2-pc a_hunts_end_in_both_looks -- --ignored` (`pc-ver`, `C2_ORIGINAL_DIR`) | Carnivores 2, GPU | No | No |
| Hunt view GPU suite | `cargo test -p c2-pc hunt_view:: -- --ignored` (`pc-ver`, `C2_ORIGINAL_DIR`; includes hidden HUD and a made-up phone kit) | Carnivores 2, GPU; the phone-kit test links the game's files, so it runs on Unix only | No | No |
| Phone menus over a PC game | `cargo test -p c2-pc phone_ui_tests -- --ignored` (`pc-ver`, `C2_ORIGINAL_DIR` for the whole-menu test; the blank-cell one needs only a GPU) | made-up kit, Carnivores 2, GPU, symlinks | No | No |
| Script API conformance on a real game | `cargo run --release -p c2-pc --features lua -- script-test crates/c2-script/conformance/core_basics GAME`, and `core_hunt`, `core_hunt_info` and `core_weather` with `--hunt`, and `core_misc` (`pc-ver`) | A game install as `GAME`; the `lua` feature | No; CI runs all five with `--synthetic` | No |
| Menu parity | `c2-regress menu-parity` | Game data, GPU | No | No |
| Pack check and memory plan | `c2-cook --check PACK`, `--plan PACK` | A cooked pack | No | No |
| Predation bench | `c2-parity predation`; `android-ver/bench-predation.sh` | Game data; adb and the NDK for Android | No | No |
| Builds the captures use | `cargo build --release -p c2-pc -p c2-regress` (`pc-ver`); `sh pc-ver/crates/c2-regress/original/build.sh` | clang, lld-link and Wine headers for the hook | The workspace, not these | Yes |
| Console runs | 3DS `autotest.txt` (test build), SELECT then X; Wii U performance CSV (`wiiu-ver/tools/summarize-performance.py`) | Emulator or console | No | No |
| Hand checks | `testing-needed.md` | People and devices | No | No |

The tests that need the user's game read it from `C2_ORIGINAL_DIR`. Without it
each prints `SKIPPED <test>: C2_ORIGINAL_DIR is not set` and passes, so a run
that is meant to cover them sets `C2_REQUIRE_GAME=1`, which makes a missing game
a failure instead. The tests keep their scratch folders under the system's
temporary folder and remove them when they end, also on a failed assertion (a
killed run can leave one behind). Folders of links to the game are unlinked, not
followed. The tests of saves run their first-run and regression-run checks in a
child process with its own user data folder, so the real `isolate` path is the
one exercised; the per-thread folder the other tests use is a separate test seam.

Scenarios, with the games each one names (`c2-regress list --scenario FILE`):
`vanilla_map2_four_dinos` (C2, Ice Age and their APK bases),
`standalone_map2_four_dinos` (Genesis Redux), `kill_animations` (C2, Ice Age,
add-on, JPHL, Triassic and Genesis Redux games), `behaviours` (C2, Ice Age) and
`flee_bounds` (a JPHL pack). Published baselines exist for
`vanilla_map2_four_dinos` only.

## Tests that pass without running

Without its variable, or the local file for the one that reads a fixed path,
each of these returns at once and cargo counts a pass. Nothing counts them.
Only some print a line saying so. `survival_wave_spawns_on_every_original_map`
and `every_games_weapons_fire_until_empty` also pass when the variable names a
folder without the files, so a mistyped path goes unnoticed; the other
variable-gated tests then fail.

| Variable | File (`pc-ver/crates/`) | Tests |
|---|---|---|
| `C2_ORIGINAL_HUNTDAT` | `c2-core/src/game/tests/survival.rs` | `survival_wave_spawns_on_every_original_map` |
| | `c2-core/tests/portable_original_hunt.rs` | both (portable features only) |
| | `c2-core/tests/wiiu_herbivore_hunt.rs` | `wiiu_roster_on_all_five_original_maps`, `distant_ai_bounds_pending_time_and_resumes_immediately`, `menu_options_reach_the_hunt_and_survive_a_restart`, `trophies_trophy_room_and_survival`, `gun_vertices_fit_the_view_model_depth_range` |
| | `c2-core/tests/wiiu_menu.rs` | `every_page_draws_and_the_setup_reaches_a_hunt`, `touches_pick_hexagons_and_settings_survive_a_save`, `hunt_overlay_shows_the_kill`, `survival_modes_use_menu_prices_without_an_animal_selection_or_apk`, `terminal_lists_scroll_and_pick`, `field_guide_lists_on_the_gamepad_and_files_on_the_tv`, `partial_redraws_match_full_draws`, `terminal_partial_redraws_match_full_draws` |
| | `c2-core/tests/wiiu_install.rs` | `a_locked_survival_budget_below_the_cheapest_attacker_still_starts` |
| | `c2-core/tests/wiiu_resident_scenery.rs` | `resident_scenery_preserves_original_visible_streams`, `resident_scenery_crossings_match_a_full_rebuild`, `resident_scenery_long_run_rebuilds_once` |
| | `c2-core/tests/wiiu_resident_terrain.rs`, `wiiu_static_scene.rs` | all |
| `C2_WIIU_INSTALLS` | `c2-core/tests/wiiu_install.rs`, `wiiu_menu.rs` | `installs_open_and_hunt`, `every_animal_has_a_picture` |
| `C2_GAMES_DIR` | `c2-core/tests/dialect_weapons.rs` | `every_games_weapons_fire_until_empty` |
| `C2_FALLEN_KINGS_RES` | `c2-core/tests/radar_authored.rs` | `fallen_kings_bosses` |
| `C2_BILEWATERS_RES` | `c2-core/tests/radar_authored.rs` | `bilewaters_hornet_is_hidden_when_picked` |
| `C2_ORIGINAL_DIR` | `c2-regress/tests/cli.rs` | `canonical_scenario_runs_headless_on_carnivores_2` |
| (path `source/c2-original`) | `c2-launcher/src/jobs/balance.rs` | `overview_reads_without_building_the_game` |

The example audit sets `C2_ORIGINAL_DIR` and `C2_ORIGINAL_HUNTDAT` only, so the
`C2_WIIU_INSTALLS`, `C2_GAMES_DIR` and `*_RES` tests do not run there either.

## Tests that report their skips

The `real_*` files of `c2-mods` read installs under `source/` by path and print
`C2-REAL-SKIP` or `C2-REAL-PARTIAL` ([DEVELOPMENT.md](DEVELOPMENT.md), "CI and
real-data tests"). `real_data_report.py` counts them. Optional variables:
`C2_REQUIRE_REAL_DATA` fails a skip; `C2_PROBE_REPORT_ONLY` and
`C2_CTX_BASELINE` print findings without checking them.

## Ignored tests

Run only with `-- --ignored` (or `--include-ignored`). Neither CI nor the audit
does.

| Needs | Where | Count |
|---|---|---|
| A GPU adapter (use `--test-threads=1`) | `c2-pc`: `render*.rs`, `effects_view.rs`, `texture_review_tests.rs` | 20 |
| A GPU adapter and `C2_ORIGINAL_DIR` | `c2-pc`: `hunt_view/view_tests.rs` | 1 |
| A GPU adapter; synthetic game (`C2_MENU_SHOTS=DIR` writes screens as PNG) | `c2-pc`: `menu/settings_tests/`, `menu/listing_tests.rs` | 39 |
| A Vulkan GPU | `c2-vr`: `animals_tests.rs`, `gpu.rs`, `shader_data_tests.rs`, `terrain_draw_tests.rs` | 5 |
| `C2_ORIGINAL_HUNTDAT`; timings and data dumps | `c2-core`: `wiiu_herbivore_hunt.rs` (2), `wiiu_menu.rs` (2), `wiiu_resident_scenery.rs` (1) | 5 |
| Android SDK and a built APK (`C2RS_APK`, `C2RS_OUT`) | `c2-launcher`: `android/rename.rs` | 1 |
| Local games and `C2_SOURCE_DIR`, `C2_PARITY_DIR` | `3ds-ver/c2-cook/tests/real_weapon_models.rs` | 1 |

## Tests that depend on the features

A file behind `#![cfg(feature = ...)]` compiles to no tests, without a message,
when the feature is off: `c2-core/tests/portable_dino.rs`, `portable_hunt.rs`,
`portable_original_hunt.rs` (portable features), `wiiu_menu.rs`,
`wiiu_install.rs`, `wiiu_herbivore_hunt.rs` (`portable-load`), and
`radar_authored.rs`, `wide_objects.rs` (`std` or `portable-load`). The whole
workspace turns `portable-load` on through `c2-mods`; `cargo test -p c2-core`
alone does not.

## Console sources tested on the host

The console apps have no test harness of their own. A source file is tested only
if a host test includes it by `#[path]`; a `#[cfg(test)]` module in any other
console file never runs.

| Source | Included by |
|---|---|
| `3ds-ver/c2-3ds/src/`: `budget.rs`, `classic_end.rs`, `debrief/scene.rs`, `pack_info.rs`, `rules.rs`, `script.rs`, `menu/guide_layout.rs`, `menu/title_layout.rs` | `c2-cook` |
| `wiiu-ver/perf-probe/src/`: `static_scene.rs`, `install.rs`, `hunt_setup.rs`, `ui.rs`, `menu.rs` (with `guide.rs`, `menu_lists.rs`, `menu_profile.rs`), `dhc_look.rs`, `overlay.rs`, `debrief.rs` | `c2-core` and `c2-mods` tests |

## Gaps

- The silent skips above have no report, unlike the `real_*` tests.
- GPU render tests are run by hand only.
- The audit does not run the portable loader suite, the Android host tests or
  the real-data report.
- `c2-vr` headset behaviour, sound and console input have no automated check.
