# Decisions and deviations

## 2026-12-10 — Consoles verify the PC they talk to

Replaces the plaintext token of MP-2 and the "Not authenticated" limit of MP-6, which let any host on the
network pose as the launcher and offer a paired console an app. How it works: `docs/LAN.md`.

- **Pairing is SPAKE2 (RFC 9382) over edwards25519;** every later connection proves both ends hold the key it
  produced, and tags each request and reply. The transfer is still not encrypted.
- **Not release signing.** The launcher builds each `.cia` and `.wuhb` itself, with the install's name and art,
  so no key held by the project can sign what a console receives. It would also cover app updates only, not
  game files, and would stop self-built apps from updating.
- **New dependency: `curve25519-dalek`** (with `subtle`), for the curve arithmetic only. Homemade curve code
  can pass every test and still leak through timing. It builds for the `no_std` PowerPC target and the 3DS.
  SPAKE2, HMAC and the message format are the project's own, the HMAC checked against RFC 4231. RFC 9382
  publishes no test vectors for edwards25519, so SPAKE2 is tested against itself, not another implementation.
- **The Wii U gathers its own randomness** (clock at each frame, GamePad sensor noise): no secure generator is
  available to the app, and the earlier clock-seeded generator would have let a recording of a pairing be
  searched for the key. The quality of this on hardware has not been measured.
- **Transfer protocol version 2.** Version 1 was never released, so there is no compatibility path: consoles
  and launcher built before this have to be updated by hand, and pair again.

## 2026-12-10 — Updating the console apps from the PC (MP-6)

A 3DS or Wii U app can replace itself with the app the PC launcher used to build that install. Consoles never
update from the internet. How it works: `docs/LAN.md`. The original game has no counterpart.

- **The console apps are not added to the desktop bundle.** Building them needs the devkitPro toolchains and
  third-party packaging tools, which the release workflow does not have. A newer launcher therefore does not
  bring newer apps: every app carries a version stamp, and the launcher says when the app in its tools folder
  is older or newer than itself, and when an install was built with an older app than the one it now has.
- **The launcher sends the app file an install was built with,** not the one in the tools folder. The name,
  title ID and art are in that file, so updating means: replace the app in the tools folder, build the install
  again, update on the console. The version is written beside the built file (`<file>.version`), because a
  `.cia` or `.wuhb` holds the app compressed.
- **One version number** for the launcher and both apps: the `pc-ver` workspace's.
- **The running app is never overwritten.** The download is checked beside it first. A `.cia` goes through the
  system's installer, which keeps the old title until the new one is complete. A file app is renamed to
  `-previous` and the new one renamed into place; the previous one stays startable until the new one has drawn
  its menu. If the console refuses any step, the app is left as it was and the player is told where the new
  file is. Whether real hardware allows a running `.wuhb` or title to be replaced is not yet tested.
- **A `.cia`'s title version is the app's version,** so FBI and other installers show it instead of 0.0.0. A
  title version holds at most 63.63.15; a larger part is capped. A `.wuhb` has no version field (`wuhbtool`
  takes only names, author and art). Whether the system accepts reinstalling the same or an older version over
  a title is part of the hardware test.
- **Entry point: X twice on the title screen.** The game is closed before the PC screens open (the pack file
  would otherwise be held open), and the app exits afterwards.
- **An update is code the console will run.** It happens only when picked and confirmed, from the paired PC
  (see "Consoles verify the PC they talk to"), and the file must have this install's name, the right format
  and, for a `.cia`, this title ID.

## 2026-12-10 — Getting games from the PC on the 3DS, Wii U and Android (MP-3)

The client side of MP-2 (`docs/LAN.md`). The original game has no counterpart.

- **One flow for all three**, in `c2_core::from_pc`: screens, protocol, download and install, as blocking code
  over a small `Platform` trait. It is tested on the PC against the real server. Apps only draw and move bytes.
- **Each app draws with what it has without a game:** the 3DS bottom screen's text console (there is no font
  outside a pack), the Wii U's menu renderer with the system font, `c2-pc`'s HUD on Android.
- **A 3DS pack goes in the running app's folder**, not `3ds/<folder>/` as MP-2 suggested: the app looks only
  there, and `<folder>` is the PC's name for its build. The pack keeps its file name, so saves keyed by it stay.
- **Nothing installed changes until the whole replacement is verified.** Files are gathered beside the
  destination, then moved with a journal that is finished on the next start if interrupted. This needs free
  space for the changed files on top of the installed ones.
- **The server is not trusted:** each kind of build may only write its own files, so no list can reach a save,
  another app or the app's settings.
- **A game download never replaces the running Wii U app file.** Updating the app is separate (MP-6, above).
- **Android games are a third package kind** (3): the launcher's Android package `files/`, without the APK.
  The APK gains the `INTERNET` permission. After installing, the app asks to be opened again, because it runs
  one screen loop per process.
- **The 3DS connects without `TcpStream::connect_timeout`**, which waits with `poll` and reported a hang-up for
  a good connection when run in an emulator. It repeats a non-blocking `connect` instead.

## 2026-12-10 — LAN transfer to consoles (MP-2)

The PC launcher can send its 3DS packs and Wii U installs over the local network. Protocol and client
instructions: `docs/LAN.md`. The original game has no counterpart.

- **Off at every start.** Whether sharing was on is not remembered.
- **Own binary protocol over TCP**, with UDP discovery. It lives in `c2_formats::net::lan` behind the `lan`
  feature, allocates nothing and does no I/O of its own, so the `no_std` Wii U app, the 3DS and Android use the
  same code as the tests. The feature adds `sha2` to `c2-formats`; the launcher adds `if-addrs` (interface
  list) and `getrandom`.
- **Its version is separate** from the gameplay `PROTOCOL_VERSION`, which will change with netcode: an
  out-of-date console app must still be able to reach the launcher to be updated (MP-6).
- **No encryption.** TLS or a password-authenticated key exchange is too much for the consoles' memory budget
  and toolchains, and a 4-digit code cannot protect a plaintext handshake against a listener. The protection
  is against other devices on the network asking, not against one capturing traffic. UI and docs say so.
- **Local network only:** a private IPv4 address on an interface that is not a tunnel or VPN; peers must be in
  its subnet; packets have a TTL of 1. Tailscale is excluded by its address range on every platform.
- **Pairing** as decided below, and three points it did not cover. A code also closes after ten wrong tries
  from any devices, since one that changes address and ID would otherwise never reach five. Wrong tries are
  counted across codes and launcher restarts until a successful pairing. A pairing is remembered (as a hash of
  the token) until removed in the launcher, so a console types the code once.
- **A block is by address or client ID**, so it also shuts out a paired device at a blocked address.
- **An unreadable `lan.toml` stops sharing** rather than being set aside like other settings files, which would
  lift every block.
- **What is offered** is what the launcher's console output folders hold (`.c2pk` files; the files a Wii U
  install lists, plus its `.wuhb`/`.rpx`). Saves and logs are never offered.
- **Full transfer with resume.** A download can continue from an offset, and each file has its own SHA-256.
  Incremental transfer inside a `.c2pk` is later work and needs two new request kinds.

## 2026-12-10 — Content fingerprint and protocol version (MP-1)

Every build now states what it holds, so two devices can tell whether they have the same modset.

- **Values.** `protocol = 1` and `fingerprint = <64 hex digits>` (SHA-256) in `INFO.TXT`
  (`docs/FORMATS.md`, "Pack identity"). The types are in `c2_formats::net` (no `std`, for the console
  clients); the builders compute the value (`c2_mods::fingerprint`).
- **Computed before anything a platform or player adds.** It covers the game as the recipe or add-ons make
  it. Texture and sound conversion, 3DS scenery thinning, `--areas`, `--no-sound`, balance files, borrowed
  phone pictures and the survival switch do not change it.
- **Left out:** `HUNTDAT/MENU/` (menu art and text), `HUNTDAT/MOBILE/` (the phone's menus and touch HUD),
  `_MOBILE_CARDS.TXT`, `_HANDS.TXT`, `_GUIDE.TXT`, and everything outside `HUNTDAT`.
- **Balance files are left out.** They are the player's own prices, scores and weapon and animal values, not
  part of a recipe, and Android keeps them beside the game rather than in it. A multiplayer host's values
  have to apply to everyone; MP-8 has to handle that.
- **Species registry:** only its spawn groups (which animal a spawn draws, with what weights) are hashed. The
  registry's files hold names, build notes and lost IDs that differ between builds of one game.
- **Builder differences removed.** `c2-pc recipe build` and `c2-cook --recipe` now apply a recipe's settings
  through one function (`c2_mods::recipe::apply_settings`). `c2-cook` had skipped `[settings.behavior]` and
  `[settings.hands]`; a Wii U install now holds those files too, which the console game does not read.
  `c2-pc` now applies a balance file after the species answers, as `c2-cook` does, so a score set in both
  takes the balance file's.
- **Scripts** are not covered; hash-pinned Lua scripts join the fingerprint once they exist.
- **`AREAn.OBX` / `.RSX` on consoles.** The Wii U applies them as the PC does: its install copies every
  `HUNTDAT` file and it loads areas through `c2_core::load::area`. The roadmap's statement that Wii U packs
  use the `.MAP`'s objects was wrong. The 3DS cooker does pack the `.MAP`'s only. Separately, the Wii U
  renderer holds at most 64 object models per area and stops the app on more, so areas that need the side
  files do not run there. These files are this project's extension; the original engine has no counterpart.

## 2026-12-10 — Multiplayer is in scope

Multiplayer and online features are removed from the spec's non-goals (`DEVELOPMENT.md` §1). Nothing is
implemented yet.

- **Platforms.** The 3DS is left out of multiplayer for now. Its cooker removes scenery on dense maps,
  collision included (`thin_objects`), so it would not share a world with the other platforms. Under
  consideration: a server owner's option that applies the same thinning to everyone, so a 3DS can join.
- **Console engine updates** come only from the PC launcher's self-hosted endpoint, not from the internet.
- **Pairing.** The endpoint pairs with a 4-digit code. Five failed attempts ban the client permanently, until
  the person running the launcher removes the ban. A ban also closes pairing and replaces the code.
- **Android launcher.** Planned: one APK, published with releases, that lists the player's games and starts
  them, gets them from the PC, and can build them on the phone. It has no console or Android build features.

## 2026-12-06 — Android: the phone's menus over a PC base (UI-only APK overlay)

Supersedes "Android takes a PC base, locked to the DHC OS menu" (2026-11-18): a PC base on Android is
no longer limited to the DHC OS terminal. The player's own Android APK can lend it the phone's menus and
touch screen without lending anything else.

- **Overlay.** `c2-pc mobile-ui APK --out DIR` (`mobile_base::build_ui`) writes only `HUNTDAT/MOBILE`:
  atlases that the kept sprites use, the fonts, the compass and `SPRITES.CFG`, and `phone-ui.txt`. The
  per-item sprites (`button_area_*`, `button_dino_*`, `button_weapon_*`, `game_weapon_button_*`) are always
  stripped, so the base's own `MENU/PICS` pictures fill those cells (cut to the honeycomb cell, or
  `WEAPONn.TGA` / `DINOn.TGA` / `CALLn.TGA` in the hunt); an item with no picture gets a blank cell. No
  `MAPS/` (the hunt map falls back to the PC's), no animals, weapons, areas, `GAME.TXT` or icon. Output is
  deterministic (sorted maps, fixed encoders): the same APK gives the same bytes and the same
  `overlay_digest`.
- **Signal and marker.** Phone mode follows `HUNTDAT/MOBILE` being present. `phone-ui.txt` (`c2rs-phone-ui 1`,
  `kind = ui-overlay`, `source-apk = sha256:...`) records provenance and marks the folder as an overlay for
  validation and labels; it is not the gate. The Android launch cue (`c2-android` `launch_args`) is
  `HUNTDAT/MOBILE` (or `from-apk.txt`, as before): `--mobile-menu`; otherwise `--dhc-only`. The DHC OS terminal
  stays a choice in the options of a game with the kit (`--dhc-only` is not passed).
- **Menus.** `Menu` loads the kit when the menu-frame folder is the game's own and either it has no `MENUM.TGA`
  (a game built from the APK, as before) or `--mobile-menu` is given. A PC game with the kit over it and no flag
  keeps the PC menus, and the launcher's "Original menu" choice is untouched (2026-11-05). `instance_rules::apk_base`
  became `phone_kit` (same behaviour: it is set from the loaded kit).
- **Survival.** A game built from the APK still offers it. With the overlay over another game (marker present, no
  `from-apk.txt`) it follows that game's own offer (`--offer-survival`, the instance's `survival` rule); the phone's
  main menu drops its SURVIVE button when it is not offered (it was always drawn before).
- **Recipes.** The overlay is a normal pinned `[[overlays]]` entry (every file's SHA-256). Validation accepts a folder
  with the marker in place of `HUNTDAT/_RES.TXT` (`find_game_root`, `Located::overlay_check`); hashes are still
  checked, and a file the recipe does not list is a difference too, since everything in the folder is merged
  (`--accept-overlay ID` accepts it, as for any overlay). The launcher's labels and the Wii U install name treat a
  folder with the marker and no `from-apk.txt` as a PC game, not the mobile game (`is_phone_game`).
- **Launcher.** The Android tab asks for the APK as an overlay when no layer of the instance has `HUNTDAT/MOBILE`:
  **Select Android APK now** extracts it (`jobs::apk_ui`) under the launcher's `apk-ui/` folder and opens the
  instance's editor with the folder queued to be pinned as an overlay; saving the instance keeps it. Choosing an
  APK or answering a first-run prompt on the device is not part of this. (2026-12-06: a per-session **Build with the
  DHC OS terminal only** button, first added with this, is removed. The Android app still relies on the APK's touch
  controls and custom touch controls are not built, so the launcher does not offer a DHC-OS-only Android build yet;
  with no layer carrying `HUNTDAT/MOBILE` the build stays blocked and only **Select Android APK now** resolves it.
  The app's own `--dhc-only` fallback for a game with no kit is unchanged.)
- **Not done.** The title picture of the mobile game is part of the menu art and shows on the PC game's main menu.
  Retroid hand checks are listed in `testing-needed.md`.

## 2026-12-04 — Survival: direct waves, Classic's hunter and script, an immediate end with a score

Wave animals walked round trees and rocks along ways found for them, inside a fence, and could still
hang on the ravine's walls. Survival's waves now come straight on; the fenced waves are removed, not
optional (`game/survival/tuning.rs`).

- **Direct waves, every kind:** wave animals come hunting, alert for 10,000 s, keep the hunter as their
  target every step and never give up however far. They skip collision checks: `Character::direct_wave`
  makes `look_for_a_way*` and `move_character*` find every way free, so they go straight through trees,
  rocks and steep ground (no fence, no `Flow` ways, no lure). No blood trails. A body lies 4 s, then
  sinks through the shared `predation::water::sink` (its speed; a direct wave's goes below the ground,
  not onto a bed) and is removed at 12 s (`dead_ms`). Spots: 33 random tries in the box for ground within
  200 of the spot's at 164 units round it and clear of big objects, water and no-way flags not looked at;
  the last spot when none is good. `navigation.rs` keeps only what fitting an arena to a map uses.
- **Water animals** (fish, Mosasaurus, Ichthyosaur) are never in a survival roster.
- **Classic** has its own hunter and script (`classic_hunter`, `WaveList::Scripted`): the ravine's spot
  with a set view (yaw -14.8°, 6.6° down), the weapon in hand, no jumping, a field of view 0.72 of the
  usual angle (`Hunt::view_zoom`; the PC frontend uses it, the 3DS and Wii U renderers still take
  `zoom`). Shots spend no shells, spread a quarter as much, do three times the damage, do not sway and
  are stopped only by animals (`trace_shot_world`); a wave animal's health is its own up to 18 instead
  of 3. The script is 20 waves of Chasmosaurus, Allosaurus, Velociraptor, Spinosaurus and Ceratosaurus
  (2 to 8 animals), then the last for ever; the five are found by name in Classic's roster, which holds
  only stock identities (see "Launcher survival setup" below). Modded and Hardcore keep their own hunter,
  shotgun and health cap (3).
- **Ending a survival** is immediate: confirming the exit sets a 1 ms wait, not the 4 s evacuation. The
  recap shows `FINAL SCORE` and `HIGHEST SCORE` (or `NEW HIGH SCORE`). The score is the sum of the kills'
  points as a hunt scores them (`Hunt::survival_score`); the record keeps the best in `best_score`
  (written only once above 0). Consoles pass 0 as the earlier best until their stores read it.
- **No shell row** on the PC HUD in a survival: its ammunition never runs out; the wave box moves up.
- **Launcher survival setup.** The launcher owns survival setup per instance, beside its Survival mode
  switch (Base game > Game modes), through the existing recipe -> `_RULES.TXT` -> game path:
  - Recipe `[settings.rules.survival]` `waves` (`budget` default, `scripted`), `animals` (`both`
    default, `vanilla`, `modded`), `hardcore`; the budget stays `[settings.rules.locks] survival_budget`
    (`Lock::SurvivalBudget`; 0 in the launcher writes no lock). `_RULES.TXT` gets `survival_waves`,
    `survival_animals` and `survival_hardcore` lines; a file or recipe without them is today's game
    (budget waves from every eligible animal, no Hardcore).
  - Animals: Vanilla is `classic_identity`, Modded its complement, Both today's roster; water animals
    never. Classic ignores the setting and the file.
  - Scripted waves read a waves file (`c2_formats::survival_waves`): one wave per line, names
    case-insensitive, `name xN` (at most 64), `;` comments, blank lines ignored; unknown names are
    skipped with a warning, a wave that resolves empty is dropped, the last repeats. Names resolve within
    the survival's roster (eligible, priced animals of the chosen scope); the first match wins. Its
    default is Classic's 20 waves, and Classic resolves that same text within its stock-only roster, so
    `fixed_cast` and the numbered table are gone. One behaviour change: a Classic wave whose five animals
    are all missing is now skipped instead of stalling.
  - The file is `survival-waves.txt` in the instance's saves folder (`c2-pc` `saves_dir`, the id
    hex-encoded), written with the default by **Edit waves** and passed as `--survival-waves FILE` to
    `c2-pc play` and Windows packages (copied in like `--balance`). Android, the 3DS and the Wii U get no
    file: the built-in list. `c2-cook` gets no new option; consoles ignore the new rules lines and keep
    budget waves from every animal, honouring only the budget lock as before.
  - The core keeps `SurvivalOptions::pick(hunt, kind, max_wave)` (the default setup) for the console
    callers, which cannot be built here; the PC calls `pick_with(.., &WaveSetup)`.
  - The budget is no longer an options row (original, mobile and DHC OS menus) nor a `c2rs.cfg` key: the
    hunt takes the lock, else the pack's `survival_start`, else automatic (the floor still applies).
    The recipe editor's Advanced page drops its budget row: the Base game page owns it.
  - **Hardcore mapping.** The instance offers Hardcore (`survival_hardcore`, not a lock: a lock fixes
    and hides). The in-game "Hardcore survival" switch (Game options and the DHC OS options) shows only
    then and is `PcSettings::hardcore_survival`, now default on and stored as
    `hardcore_survival_enabled`; the earlier opt-in key `hardcore_survival` is not read, because old
    files store `0` for every player and would hide what the instance offers. Like every PC setting it
    is shared by all games.
  - Play Vanilla keeps the wave source, animals and budget (survival setup, like the switch) and drops
    Hardcore. `survival_fixed_waves` is removed.
- **Open:** consoles need a play test (direct waves reach them through the shared core). The friend's
  rule for a score (species score x5, x3 very long shot, x2 point blank, plus accuracy x waves) is not
  used.

## 2026-11-28 — Dev capture (RT-D12)

Approved; not implemented. A developer build collects screenshots and frame metrics on PC (Windows and
Linux), Android, 3DS and Wii U.

- **Activation.** The builder writes a marker into the pack or install, under a separate install name;
  the main menu and hunts show it. Chosen over a second set of capture binaries, so that the shipped
  binary is the one measured, and enabled from the launcher's developer options. `autotest.txt` remains
  limited to `autotest` builds.
- **Profile.** A developer profile is prefilled, with unlimited points; its saves stay in that install.
- **Maps.** Maps are picked one at a time, or through **All maps**, which runs each in turn.
- **Failures.** A map that fails to load is skipped. A hunt that is too large has dinosaurs and weapons
  removed until it fits; if that cannot make it fit, the map is skipped. Normal play still never trims
  picks (C6-F3).

## 2026-11-28 — Regression captures run from `c2test` (RT-4, RT-D7)

- **Headless by default.** Original-engine tests run in a headless gamescope session without a
  network, with a private home and runtime folder. Without those tools they are blocked;
  `--visible` is the explicit consent to open a window.
- **Endings.** gamescope's exit status is unusable, so a wrapper script writes the program's own
  status; none is an infrastructure error, retried once.
- **Ownership.** One game copy and Wine prefix per game and session, removed with the session
  (`--keep-work` keeps them). Their Wine servers are stopped first.
- **Verdicts.** A capture passes only when something judged it. Our texture review without a
  baseline is `not-compared`; captures differing from the original are `needs-review`, not `fail`:
  renderers differ, and thresholds are RT-5's to measure.
- **Baselines** are opt-in per test in the private configuration; nothing compares with a published
  baseline unasked. The versioned reference and baseline stores are RT-5.
- **Genesis repeats.** The 2026-11-12 non-identical original tour repeats did not recur: 5 headless
  repeats were identical and equal to the desktop audit (32 of 32). No cause was established; no
  mask is applied.
- **Performance warnings** are read from `comparison.json`: `c2-regress run` exits 0 with them.
- **Wine overrides** (menu builder, .NET and Gecko installers off) are set by the runners
  themselves, so desktop runs get them too. X text settings are merged only inside the headless
  session: the desktop's are left alone.

## 2026-11-28 — `c2-pc regress` draws by the run's clock

- **Defect.** 28 of 30 screenshots differed between identical runs by up to 4 levels per channel
  (RT-1). The renderer took water, sky, wind and scenery animation from the wall clock.
- **Rule.** The render pass sets the render clock from its own frame count (10 ms a frame) before
  each tick. Three runs of the Carnivores 2 tour then gave identical pictures. Play is unchanged.
- **Effect.** Screenshots recorded before this differ slightly from new ones; published baselines
  hold no screenshots. `data/render-repeat` fails when two runs differ.

## 2026-11-28 — Regression runs: store and host runner (RT-3, RT-D4)

- **RT-D4.** Approved. Runs are folders of JSON, logs and pictures with a rebuildable index; no
  database. Records carry a schema version.
- **No new external dependency.** The lock is `std`'s file lock; processes are found through
  `/proc` and signalled with `kill` (`taskkill` on Windows), keeping `unsafe_code = "deny"`.
- **Ctrl-C.** Without a signal-handling crate, Ctrl-C ends `c2test` with the test: the session
  stays partial and names the running test. `c2test cancel` records a cancellation. Recording
  Ctrl-C as one would need such a dependency (`ctrlc`), which is not approved.
- **Process tree.** Children stay in the runner's process group so Ctrl-C reaches them. Each job
  gets an environment variable of its own, which finds daemons that left the tree (Linux).
  `wineserver -k` per prefix arrives with the original-engine adapter (RT-4).
- **One lock per user,** not named locks: tests run one at a time, so nothing yet needs finer
  ones.
- **Retention.** Defaults: the last 10 runs of each test and platform, failures and partial
  sessions for 30 days, pinned and unreadable sessions always. Configurable; `gc` previews unless
  given `--apply`.
- **Retry** is a fixed rule (one, for infrastructure errors), so the catalog has no field for it.
  Per-platform arguments wait for the capture runners that need them (RT-4).
- **Python audit.** It stays. Findings, reviews, coverage states and the linked report need the
  capture runners and reports (RT-4, RT-12) before it can be retired.

## 2026-11-28 — Regression test catalog and `c2test` (RT-2)

- **Catalog.** TOML files in `c2-testkit/catalog/`, read from the checkout, strict about unknown keys
  and names. Scenario entries are generated from the scenario files, one per game section; only the
  games the original engine also runs are declared in the catalog.
- **Asset-gated tests have entries of their own.** Many pass without running when game files are
  missing. Each such group is an entry with its requirements, so it shows as blocked. Tests in the
  crate fail when a test reads a variable no entry sets, or is ignored with no entry that runs it.
- **Fields only with a reader.** Retry, expected outputs, comparison profile and review policy
  arrive with the runner and comparison (RT-3, RT-5), as do retention numbers and per-platform
  arguments in the private configuration.
- **`doctor` only looks.** It runs no test and no emulator and writes nothing. It checks that
  configured files and folders exist, not what a manifest inside them lists. A graphics adapter is
  detected on Linux (render nodes); elsewhere the test is `unchecked`, not `ready`.
- **Records.** Outcome (what happened to the run) and verdict are separate; a pass, warning, review
  or "not compared" needs a completed run; a result's target (host, emulator, hardware) follows from
  its platform.

## 2026-11-28 — Regression test system: structure (RT-D1, D2, D3, D10)

Approved.

- **RT-D1.** A Rust library and `c2test` command line in `pc-ver/crates/c2-testkit`. Growing the
  Python audit has no typed model to share with a GUI. The audit stays until `c2test` reaches parity.
- **RT-D2.** Existing runners become adapters. `c2-regress` stays the PC and original-engine runner;
  cargo, unittest and C tests keep their harnesses, and cargo results come from its text output. The
  testkit depends on the `c2-regress` library, never the reverse.
- **RT-D3.** The GUI is a separate crate, `c2-testlab`, on eframe/egui: a developer tool, not in
  release bundles.
- **RT-D10.** Test definitions are tracked in the repository. Machine paths live in a private
  configuration in the user's configuration folder (`--config` overrides it), which can be imported
  from `regression-audit.toml`.

## 2026-11-28 — Regression records name the binary that ran

- **Defect.** `c2-regress` asked git for the commit when it ran, so a manifest could name a commit
  the binary was not built from.
- **Rule.** The stamp `c2-pc` already carried moved into `c2-regress`'s build script, which `c2-pc`
  links: one source for both. `build` in a manifest is the binary (commit, dirty flag, SHA-256),
  `render_build` the renderer's, `checkout` the checkout at run time. `dirty` now counts untracked
  files, which can be compiled in. Original-engine runs record the hook's hashes and source.
- **Cost.** `c2-regress` and `c2-pc` rebuild when any file of the checkout changes, as `c2-pc` did.

## 2026-11-28 — `c2-pc regress` keeps its player data in the run folder

- **Defect.** Loading the hunt, before the scenario replaces it, imported the game folder's hunter
  saves into an empty user data folder, and took the screenshots' brightness from whatever save was
  there.
- **Rule.** The run's data folder is `<run>/data`, with the import off. Other commands are as before.
  Screenshots made on a machine with a saved hunter may differ from new ones.

## 2026-11-28 — 3DS test scripts: test builds only, read strictly

- **Opt-in build.** `autotest.txt` is read only by a build with the `autotest` feature; other builds
  report that they ignored it. Chosen over a script consumed on use, which still takes over one
  session. Emulator and hardware script runs need the test build, so the tested binary differs from
  the released one by this feature. L+SELECT screenshots and the SELECT, X bench are unchanged.
- **Strict.** Unknown commands were skipped, unknown keys held nothing and unreadable numbers became
  1 or 0, so a mistyped script ran and looked as if it had passed. Any bad line now refuses the
  whole script (`autotest-error.txt`). `shot` and `prof` names are limited to letters, digits, `-`
  and `_`; `tap` must be on the screen.
- The parser is `c2-3ds/src/script.rs`, built into `c2-cook` for its tests.

## 2026-11-28 — One Wine work folder per game in an audit

Each original-engine stage built its own prefix and game copy, about 11 GB of the 2026-11-23 audit.
The stages of one install now share a folder (`c2-regress --work`, the same `--work` for native
textures), and the audit deletes the folders when it ends. A shared copy records its install in
`game-source.json`; the texture runner restores the install's saves in it first, since the gameplay
runner writes its own hunter.

## 2026-11-23 — Advanced DHC OS UI: island lists hide instead of restricting

On the Advanced UI's dinosaur and gun carousels, a map whose `[[settings.dhc.islands]]` lists
`animals` or `weapons` now offers only those; the rest are left off the ring, not listed as
RESTRICTED (`Rules::offers`, used by `Prep::ring`). Before, only another World's exclusives were
hidden, so a per-map restriction left every dinosaur visible with a RESTRICTED line. This follows
the Advanced UI spec ("lists the permitted weapons") and extends "Hidden, not restricted" (2026-11-20)
from World exclusives to island lists. The equipment stage, the original menus, the plain terminal,
the 3DS and the Wii U are unchanged and still show restricted items; the built `_DHC.TXT` is the same.

## 2026-11-22 — Variant manager: source → dinosaur → skins

The launcher's Variant manager (D53) lists the build's species as a hierarchy instead of a flat
list of every entry with its skins: each source mod, then each menu dinosaur, then its skins.
Presentation only; the registry, `[settings.species]` and the preview are unchanged and remain the one
source of truth. Old recipes load and build as before.

- **Hierarchy.** `manager/tree.rs` builds it per frame from the preview's `Review`, the recipe's
  answers and the issue list. A source's dinosaurs are its species; a gendered pair of one source
  (`Troodon (F)` / `Troodon (M)`) is one dinosaur, as the species picker already offers it. A skin's
  source is the prefix of its stable ID; the dinosaur it is listed under is where it spawns. Placing a
  skin across sources shows a "from <mod>" mark and never changes its source.
- **Closed by default.** Sources and dinosaurs are collapsed (egui draws nothing for a closed body);
  a search or a filter opens them. Filters: All, Needs review, Modified. Search covers dinosaurs,
  skins and source names. More than six skins show "Show N more".
- **Add variant** opens a searchable list of every detected skin: unassigned first, then those needing
  review, then those in other dinosaurs ("Move here", with a mark when that empties its dinosaur),
  and those already there last and not selectable. It saves through the Fix logic, so a group is
  merged first and IDs, never names, identify skins.
- **Remove** keeps its old meaning (`entry = "pending"`): the skin stays in its mod and waits under
  Needs review. The last skin of a dinosaur cannot be removed from it.
- **Needs review** (bottom of the page) has one card per skin without a place, with the corrections
  the registry supports. Secret and placement are independent in the recipe (`secret` is kept when
  `entry` changes), so the three actions are radio choices applied with Apply, not exclusive states:
  *Make secret* sets `secret = true` and keeps the skin where the registry puts it (a candidate with
  that mark is no longer listed; a skin taken out of its entry also becomes `own`, so it is not left
  pending); *Separate option* is `own` (a model-only skin asks for the animal to copy, in the Fix
  window); *Move to existing menu entry* is a placement to a searchable species list, the registry's
  suggestion preselected. "More options…" still opens the Fix window for "Do not use".
- **Advanced.** Score, custom rarity, menu identity, secrets, Move, estimates, cross-mod links, the
  registry level and the earlier variant cards are unchanged; they moved under each dinosaur's
  Advanced section and the page's Advanced section.
- **Not done:** controller navigation of the launcher (it is a mouse and keyboard egui window; Tab
  and Enter reach every control).

## 2026-11-22 — The hunter relationship: trust slice (BEHAVIOR phase 5)

Phase 5's trust slice (`docs/BEHAVIOR.md`, "Phase 5 (trust slice) as implemented") is implemented on PC
and Android in `c2_core::dino::trust`. It completes the Field Guide's herding section (spec §13.2,
ADV-FIELD): ACCEPTS HUNTER needed the behavior it describes. The per-species responses to stance,
weapons, sound, scent and history remain for the rest of phase 5.

- **Flat keys.** `hunter_start`, `hunter_eligible`, `hunter_predator_ok`, `hunter_time`, `hunter_reset`
  in `_BEHAVIOR.TXT`, as phase 2 flattened the herd table; the recipe keeps the design's
  `hunter = { ... }` table. One rule, `Hunter::accepts`, decides who takes part for both the engine and
  the Field Guide.
- **`reset` returns to the start level**, not always to wary: a species configured to start trusted
  is never dropped below the level its modder chose by a threat. Aggression is the exception and
  always ends at wary.
- **`decay` loses a quarter of the time per threat action.** The design left "a set rate" open; a
  fixed share is deterministic, needs no extra key, and four threats undo a full build-up.
- **Hostile means halved detection values.** "Flees or charges sooner" is done through the existing
  sense path: a hostile animal notices the hunter at about twice the distance, and its own AI then
  flees or charges as it does. No AI changed.
- **Effects go through `CheckAfraid` only.** A trusted or friendly animal's sight or smell of the
  hunter is not turned into an alarm (and awareness gets no suspicion from it); shots (`MakeNoise`)
  and wounds alarm it exactly as before, as the design requires.
- **Attraction steers wander targets**, as herding does: leaders and lone animals only, within 32
  cells of the hunter. Herd followers keep following their leader, which is how "takes its herd along
  only as far as the herd's own rules allow" is met. The 32-cell limit is also the "danger" rule: after
  a flight an animal settles near a hunter who kept up, and wanders where it is otherwise. No separate
  follow-in-flight state was needed.
- **A call is a threat to every bonded animal.** Calls have no hearing range in the original (the
  answer comes from the map at large), so none is invented here.
- **The Field Guide line sits in HERDING only**, as the spec places it; a species with trust but no
  herd shows no line.
- **Not done:** the 3DS, Wii U and VR (the launcher warns, as for phases 1 and 2); persistence across
  hunts (needs a save format change).

## 2026-11-21 — Weapon hands editor: pieces picked by hand, the player's own file

`c2-pc hands <GAME_DIR|HUNTDAT|dir|file.car>` (`hands_edit.rs`), or an
instance's **Options > Weapon hands...** in the launcher, shows each weapon model with the faces gun-only views hide tinted red; a click on a mesh
piece hides or shows it. This is the editor the 2026-11-17 entry left for later.

- **The player's own file.** Edits go to `hands.txt` in the user data folder
  (`c2_formats::hands::USER_FILE`), the same form as `_HANDS.TXT`. A model the
  player's file names takes its rules from there alone
  (`Hands::with_user`): adding them to the game's would let a mod's `keep piece`
  undo a player's hide. An entry with no rules means "what is recognised"; when
  the edits come back to the game's rules, the entry is removed. The DHC OS
  armoury file and PC VR read both files (VR finds the data folder as `c2-pc`
  does; it doesn't depend on `c2-pc`). Saved on every click: there is nothing
  to lose and no save step to forget.
- **A click turns a piece over** (`hands::toggle_piece`): hidden when any of
  its faces showed, otherwise shown. Earlier rules for that piece are replaced,
  and none is written when the other rules already give the new state, so
  undoing a click leaves no rule behind. A piece partly hidden by bone rules is
  hidden whole.
- **For modders**, each change prints the model's block (with the file as its
  note) ready for a mod's `_HANDS.TXT`. Notes are the path below the folder the
  editor was opened on, so no personal paths are written.
- **Picking** is on the CPU: a ray from the cursor against the posed
  triangles, nearest hit, both sides; the preview (`H`, hidden faces left out)
  picks only what it draws. The animation starts paused on its first frame.
  `--click 'X,Y;...'` clicks on the first frame, for scripts and screenshots.
- **The launcher** opens the editor with Play's own arguments (`play` renamed
  `hands`; `cli::game_dir`, shared with `play`), so it edits the instance's
  combined game, mods' weapons included, with no second way of finding it.
- **Packages carry the player's rules.** An Android or Windows package has
  no copy of the player's data folder, so the launcher writes `hands.txt` into
  the packaged game's `HUNTDAT/_HANDS.TXT`, over the game's own by the same
  rule (`c2-launcher` `hands::bake`). The phone, a standalone headset on the
  Android build, or another PC then hides the same parts. The PC's own build
  folder is not written: the player's file applies there directly, and a
  copy baked in would outlive a later reset. An edit after a package is
  built needs a new build.
- **No skin-colour guess.** It took a wooden stock and missed camouflage
  sleeves in the 2026-11-17 probe. Left out: the editor covers what it was for.
- The editor itself is desktop only (mouse picking).
- **Recipes carry them** (`[[settings.hands]]`, `c2_mods::hands`): rules
  written by the recipe's author, keyed by the `.CAR`'s SHA-256 as
  `[[mods]] files` are, so they fit the recipe rules (no mod content). The
  build puts them over the game's `_HANDS.TXT` (mods' rules < recipe's <
  player's `hands.txt`), so every platform that builds the recipe, and every
  Export, gets them. Lists per rule kind (`drop_pieces = [..]`) rather than
  the file's line syntax, so the recipe editor and TOML readers see fields.
  No schema bump: an older build ignores the key with a warning and only
  loses the hiding. Play Vanilla keeps them (no hunt changes). The recipe
  editor's **Add my weapon hands** copies only the player's entries for
  models the instance uses (its add-ons' listed `.CAR` hashes and its base
  game's `.CAR`s), so a recipe never carries rules for unrelated models.

Tests: `c2_formats::hands::tests` (`written_rules_read_back_the_same`,
`the_players_entry_replaces_the_games`), `c2-core` `hands::tests`
(`turning_a_piece_over_writes_the_least_rules`,
`a_partly_hidden_piece_is_hidden_whole`), `c2-pc` `hands_edit::tests`
(ray hits from both sides, tint keeps alpha), `c2-launcher`
`hands::tests::the_players_rules_go_over_the_packaged_games` and
`app::play::tests::the_hands_editor_opens_the_game_play_would`,
`c2-mods` `hands::tests` (TOML and rules-file round trip, saving keeps
comments, the build's layer over the game's file), `c2-launcher`
`recipe_edit::hands::tests` (only the instance's models are added; the
instance's models from add-ons and game).

## 2026-11-21 — Drivers without vertex-stage storage: map data in textures

- **Cause.** The terrain (three storage bindings), the fog-zone globals and the model light read
  storage buffers in the vertex stage. A reported PC on Linux with an AMD Turks GPU (Terascale 2,
  Mesa r600) exposes zero vertex-stage storage blocks. wgpu's GL backend then fails to build the
  terrain shader ("Too many vertex shader storage blocks (3/0)"), and the default fatal error
  handler aborts the game with exit code 101. The menu builds none of these, so it still runs.
- **Decision.** The PC and Android renderer reads this data from textures with `textureLoad`,
  which every backend allows in the vertex stage, on every GPU (one path, no fallback):
  terrain cells `Rgba32Uint` 1024x1024, waters `Rgba32Float` n x 1, cloud map `R8Uint`
  128x128, `FogsMap` `R8Uint` 512x512, model ground light `Rgba8Uint` 1024x1024
  (`Gpu::data_texture`). `terrain.wgsl` and `model.wgsl` call accessors (`cell_at`,
  `water_at`, `sky_at`, `ground_cell`) that a prelude defines: `terrain_data.wgsl` and
  `model_data.wgsl` on PC, storage-buffer versions in c2-vr's `terrain_vr.wgsl` and
  `model_vr.wgsl`. VR keeps storage buffers, since Vulkan always has them, so its descriptor
  sets are unchanged. The 3DS and Wii U use separate renderers and are not affected.
- **Errors.** `Gpu::guarded` runs a build inside wgpu error scopes (validation and internal) and
  returns the first error, naming the driver. `HuntView::load` and the menu's 3D model viewer
  use it, so a shader or limit a driver lacks fails the hunt with a message, or leaves the
  viewer's panel empty, instead of aborting. The adapter-flag check that refused hunts is gone.
- **GL texture arrays.** wgpu-hal's GL backend picks a texture's GL target from its layer count:
  one layer makes `TEXTURE_2D`, a square with 6k layers a cube map. A 2D array view reads
  neither, so on GL (llvmpipe here, and any driver without Vulkan) those models drew black or
  with another bound texture. `Gpu`'s texture arrays get one unused layer in those cases; the
  model viewers' hand-made second layer is removed.
- **Regression comparison.** 31 offscreen shots (five areas by day, night and with every PC
  view option; hunts plain, modern and under water; a model) from the build before the change
  and after, on Vulkan: identical apart from the sky, which scrolls with wall-clock time and
  differs between runs of one build, and ±1 rounding on a few ground pixels. On wgpu's GL
  backend (llvmpipe), area 2, which has no 6k-layer arrays, matched the old build exactly;
  the other shots now match the Vulkan pictures, where the old build drew broken models.
  `render_shader_tests.rs` parses and validates the PC's world shaders with naga and fails if
  one declares a storage buffer.
- **Minimum requirements.** A GL driver without vertex-stage storage should now run hunts. That
  was not confirmed on the reported hardware at first. Later check: an older quad-core desktop with a
  TeraScale-class mobile GPU held 60 fps on the GL path with water reflections and fog on (render
  distance below the maximum used on newer devices); the README notice is gone.

## 2026-11-20 — The World stage: hologram carousel and colours (ADV-WORLDS UI)

- **Stage.** With Worlds, the Advanced DHC OS preparation (PC and Android) opens on a World stage
  before the map (`c2_core::dhc::prep::Stage::World`). Without Worlds it opens on the map stage,
  as before. Back from the map stage returns to the Worlds; choosing a World limits the map
  carousel to its maps (`Prep::ring`). The loadout record shows the World in its colour, and the
  stage list in the title gains WORLD.
- **Holograms.** Every World is the same projected globe (wireframe, land, orbit ring, projector
  beam), told apart only by its colour and name, so players see character without making art.
  The centred one turns with a slight flicker; the neighbours hold still, as on the dinosaur
  carousel. Drawn as dots like the hologram stand (`prep_world.rs`), no assets.
- **Colours.** `color = "#rrggbb"` on each `[[settings.dhc.map_groups]]` and `other_maps_color`
  under `[settings.dhc]` (the automatic "Other maps" World); either unset is the terminal's green
  (`WORLD_GREEN`, `#5cff9d`). Written as `color` in each `group` section and `other_color` in
  `_DHC.TXT`. The launcher sets them with a colour picker per World, and Default clears one.
- **Hidden, on the carousels.** The dinosaur and gun carousels leave out what the committed map
  hides (another World's exclusives). A highlight left on a hidden item moves to the ring's first.
  The survey panel lists a World's maps with their menu pictures and its exclusives
  (`Rules::exclusives`).
- **Not yet.** The original menus, the plain terminal, the 3DS and the Wii U still show hidden
  items as restricted.

## 2026-11-20 — Map groups ("Worlds"): the recipe schema and exclusivity (ADV-WORLDS data)

- **Schema.** `[[settings.dhc.map_groups]]`, inside the DHC OS terminal rules (`c2_mods::map_group`):
  `name` (the World's name in the menus), `game` (optional: a combined standalone's recipe ID, or
  `base`; its maps join the group), `maps` (area names or map names), `animals` and `weapons`
  (exclusive to the group's maps) and `game_animals` (with `game`: that game's hunt-menu animals are
  exclusive too). Kept under `[settings.dhc]` because spec §14 names the island rules as the
  mechanism and the World stage is part of DHC OS. Play Vanilla drops groups with the rest of the
  DHC rules, and no new top-level section was needed.
- **Hidden, not restricted.** An exclusive animal or weapon is left out of every other map's lists
  altogether. It is not listed as RESTRICTED, so large modpacks don't fill the lists with
  entries that can't be picked. Animals and weapons no group claims stay on every map.
- **Built file.** The build resolves the groups against the game and writes `group NAME` / `map
  STEM` lines and, on each map outside a group, `hide animal` / `hide weapon` lines on that map's
  island (made when the rules have none) in `_DHC.TXT`. A hidden item is never allowed
  (`Island::allows_*`), so every platform that applies island rules (PC, Android, 3DS, Wii U)
  refuses or drops it today, with no per-platform change. Readers before this ignore the new lines.
- **Ungrouped maps.** Maps in no group are listed under an automatic last World, "Other maps"
  (`c2_core::dhc::OTHER_MAPS`; `Rules::groups`). Groups with no map in the game are left out.
- **Conflicts.** A map in two groups stays in the first; an item claimed by two groups is the
  first's; a group left without maps hides nothing (its exclusives would be offered nowhere).
  Validation warns about each, about unknown names, and about `game` naming no standalone of the
  recipe. `game` resolves only in the PC build (`standalone::Built::residents`), because the console
  cook refuses recipes that combine standalones and takes the PC-built game instead.
- **Field Guide.** NATIVE TO and AUTHORISED AREAS already list where island rules allow an item,
  so an exclusive species or weapon now lists its group's maps (ADV-FIELD gating bullet).
- **UI stage.** Done the same day (the World stage entry above).

## 2026-11-20 — Field Guide pictures: modders' own, and menu pictures for the model they show (D56)

- **Modders' pictures.** A mod can ship a picture for any of its models, named like the model in
  its `MENU/PICS/SKINS/` (`DINOS/VELO_ALB.CAR` -> `MENU/PICS/SKINS/VELO_ALB.TGA`). The build
  (`c2-pc`, and `c2-cook` for a game it merges itself) matches each to its model
  (`c2_mods::skin_pictures`): by name, or a merge's renamed `<prefix>_<name>`, the deepest folder
  first, so a combined standalone's pictures go with its own models under `MODS/<id>/`. Each is
  copied to `HUNTDAT/MENU/PICS/SKINS/<model key>.TGA` (`species_reg::picture_path`), where every
  platform reads it. A file that is not a readable TGA is left out with a warning. Chosen over a
  recipe key so a mod's author can ship pictures with the mod; no recipe schema change.
- **Menu pictures.** A hunt menu picture (`DINOn.TGA`) belongs to the model it was drawn for: the
  default variant of that menu species, worked out from the merge's `_RES.TXT` before the recipe's
  placements (`packed::menu_pictures`, `PackedVariant::menu` in `SPECIES.TOML`). It stays with
  that variant when the recipe places it in another species, so an add-on animal turned into a
  skin keeps its own picture. The entry's other skins never borrow it. A slot two species' defaults
  answer to gives its picture to neither. The cooked registry carries it as `menu=<slot>` after a
  `skin` line's name (readers before it ignore the field).
- **Order.** A skin's picture is the modder's, then the menu picture drawn for its model, then one
  drawn from the model (`dhc::book::picture_files`); empty frames are skipped. Species beyond the
  hunt menu (secret, aquatic, ambient) use a modder's picture when there is one. The 3DS cook
  writes the chosen picture to `C2RS/MENU/S/<model key>.TX`, which the guide reads before the drawn
  `R`; the Wii U reads the files when the entry is focused; the PC's skin box tiles use them too.

## 2026-11-20 — Field Guide on the 3DS and Wii U: 2D pictures, skins from their models

- **Where.** A FIELD GUIDE button on the DHC OS title (DHC look only; the classic title is
  unchanged). 3DS: the lists on the bottom screen, the focused file's picture and text on the top
  screen. Wii U: the lists on the GamePad, the file on the TV. Both draw the shared console book
  (`c2_core::dhc::book`): the hunt menu's animals (those the instance hides are left out and found
  like secret ones), the species found beyond them, the unidentified `???` entries, and each area's
  survey.
- **2D only, no 3D specimen view.** To keep the consoles' menus quick, every picture is 2D: the
  animal's menu picture, else one drawn from its model (3DS: the portrait `c2-cook` already renders
  for every cooked model, `C2RS/MENU/R/<model key>.TX`; Wii U: `Image::portrait` from the model file
  when the entry is focused). The skin viewer works the same way: each skin is its own model, so a
  found skin's picture is drawn from its model, and a place not found yet shows `???`. Packs and
  installs gain no data and recipes no setting. One picture is held at a time; the guide is built on
  entering it and dropped on leaving.
- **Filters only.** Kind, status and map as on PC (FG-SEARCH), through `Book::rows`; no text search.
  An unidentified species counts as a dinosaur not found and is never named.
- **Controls.** 3DS: D-pad Up/Down moves, Left/Right pages, A opens the file (Up/Down scroll,
  Left/Right browse, X/Y or the middle button step through the skins), B or L leaves the file and
  then the guide, R switches animals and areas, X/Y/SELECT cycle kind, status and map (L+SELECT stays
  the screenshot), START returns to the title; tabs, filters, rows and the bar take taps. Wii U: the
  same, with L for the map filter; the GamePad's and Pro Controller's X and Y now reach the menu
  (`MENU_X`, `MENU_Y`).
- **Wii U per-screen draw.** `c2_menu_draw` takes the surface (0 the TV, 1 the GamePad); every other
  page draws as before on both. The guide redraws both screens whole on any change. This is the
  per-screen change WIIU-DHC slice 5 needs. The CEMU-01 checkpoints are unchanged.
- **3DS title.** With survival offered the title has seven buttons and takes the layout's two
  columns.

## 2026-11-20 — Field Guide search and filters (FG-SEARCH)

- The animals list can be narrowed by text search (PC and Android) and by three filters on all
  platforms: kind (dinosaurs, aquatic, ambient), status (found, not found) and map. The rules are
  `c2_core::dhc::filter`; the PC index (`terminal::filter`) lists a view of the guide's items and its
  rows are positions in that view, so opening a file and Left/Right browsing follow the filtered
  list. The consoles' Field Guide screens reuse `Filter` without the text search.
- Search matches revealed names only: an unidentified `???` entry is never matched. For the kind
  filter an unidentified species counts as a dinosaur, so a filter cannot tell an unidentified
  aquatic dinosaur from a secret one (its file does not either). Ambient wildlife counts as found.
  The map filter uses the island rules for catalog animals and the reported areas for the rest.
  Areas and weapons take the text search only.
- Keys on the PC index: `/` search, `K` kind, `S` status, `M` map, `X` clear; pointer chips do the
  same. While typing, only the arrows, Enter and Escape are commands.

## 2026-11-20 — Add-on merge: a combined game's characters keep their own menu identity

With add-ons merged over combined standalones, the merge wrote `menuSlot` for every character named
like a hunt-menu entry, across games. Anachronous's area-9 Carnotaurus (a roamer in its own game)
took Genesis's Carnotaurus slot. Picking Genesis's Carnotaurus then also brought Anachronous's to
every map as a target, and it was no longer offered as a roamer. A combined standalone's character
that no add-on changed now keeps its own game's identity; a slot by name is written only when it
agrees. This restores the source's behaviour and matches builds without add-ons. Details:
[SPECIES-VARIANTS.md](SPECIES-VARIANTS.md) §8.11.

## 2026-11-19 — Wii U DHC OS: the 3DS approach, TV and GamePad alike

- **Reskin, not a second menu.** The Wii U keeps its own setup steps (`perf-probe/src/menu.rs`)
  and gains the terminal's palette, square frames, boot log and title layout, as the 3DS did.
  The PC `Terminal` state machine is not ported; the shared model is `c2_core::dhc` data
  (`Catalog`, `Rules`, `boot_log`, the book and survey files), which the Wii U already depends on.
- **Scope: both surfaces.** The TV and the GamePad show the same terminal look; per-surface
  layouts (TV 1280x720, GamePad) come after the look, with the field guide screens. TV-only and
  GamePad-only play stay supported.
- **Switch.** `dhc_terminal` in the Wii U settings, default on as on the 3DS; `dhc_terminal=0`
  keeps the current menus. Play Vanilla and the stock look are unaffected.
- **Gate change.** The 2026-11-16 entry made the port wait on CEMU-01 and memory budgets. The
  look (palette, title, boot) only changes drawing and does not touch the load lifecycle, so it
  proceeds; later slices keep the CEMU-01 checkpoints and measure memory before adding assets.
- **PROFILE** is the existing hunter record page (`Id::Record`): the Wii U keeps one hunter, so there
  is no profiles list. In the terminal title it is the last button, as on the 3DS.
- Supersedes the "Wii U: not changed" line of the 2026-11-16 launcher entry once slice 1 ships.

## 2026-12-03 — Wii U DHC OS setup pages: GamePad lists, TV file

- With the terminal look, the area, animal and weapon pages draw per surface (`Surface`). The GamePad keeps
  the lists and every touch target (rows 48 logical units tall, a 36-unit scroll strip). The TV has no touch
  targets: it shows the focused row's picture and file text large beside a read-only echo of the picks that
  follows the focus (`menu_setup_tv.rs`), and the summary with the earnings factor. The Wii U setup has no
  prices, so there is no budget line. Either screen alone completes the setup on buttons.
- The two layouts share one dirty-rectangle set; a focus or scroll change on these pages redraws the whole
  content band so both surfaces stay in step.

## 2026-11-19 — A one-time launcher notice for recipes made before 0.8.0

- The species registry is on for every instance from 0.8.0 (D40), so recipes made earlier can build
  differently: skins grouped, a few animals no longer on the hunt menu, add-on skins spawning. The
  launcher shows a notice once (`app/update_notice.rs`) saying so and pointing to the Add-ons page's
  species panel; dismissing it records its ID in the settings (`notices_seen`). The changelog carries
  the same warning.

## 2026-11-19 — Species registry: P1-P11 and the decisions behind them (SPECIES-VARIANTS)

The design, findings and real-data results are in [SPECIES-VARIANTS.md](SPECIES-VARIANTS.md); its
decision table (D1-D54) is the full list. In force:

- **Rollout.** One gate per instance, `[settings.species] registry = active | shadow | off` in the
  recipe, **active by default** (no key = active), Play Vanilla included; a build's
  `--species-registry`, `--species-registry-active` or `--no-species-registry` wins when given.
  Shadow writes `HUNTDAT/SPECIES.TOML` and changes nothing else. Active also applies menu identity,
  record identity and the Field Guide's skins (D30, D31, D37, D40). Spawning stays each mod's own, so
  instances without DHC OS get the same skins; only the Field Guide's skin viewer is DHC OS's.
  Console rebuilds use the recipe's level too (D48).
- **Identity.** Species and variants are identified per source by model key (`<source>:<model>`),
  never by display name; nothing is grouped across sources; source names, order, stats, spawn tables
  and ratios are never changed (D3, D14, D24).
- **Menu identity (F5).** `callNo` is not species identity: a huntable whose `callNo` reuses another
  species' slot of its own dialect source without a binding gets `menuSlot = -2` (never picked,
  never a roamer, still spawned by its own rules); anything the registry can't decide keeps today's
  identity (D32, D33).
- **Records (D13, D37).** Kills, scans and deaths are kept under the Field Guide's name for the
  species and, for a species with two or more skins, the variant's registry ID as the skin. Names
  are unique across sources (` (<source>)` on the later one), so unrelated species never share a
  record or a Field Guide file. Older records keep reading.
- **Candidates (D36, D38).** The registry offers what no source declares (same-name characters
  without evidence, unused models) as candidates; the user confirms or rejects them in the
  launcher's Variant manager, stored in the recipe. Confirmations change names in the record and the
  Field Guide; a confirmed model-only skin also spawns (D44).
- **Merge behaviour kept.** A later add-on still replaces an earlier same-name character; the
  Variant manager reports it (D34). Per-game add-on copies use the copy made for the base (D35).
- **Hunt setup.** Its preview, portrait fallback and score line use the slot's default variant.
  Roamers are not re-slotted by species (D39): the menu already shows one entry per name.
- **Trophies (D41).** A registry character's trophy stores its variant's token, marked as a registry
  token, and follows that animal when the instance's characters move. Older trophies take their
  character's token on the first registry load. With the registry off, registry trophies keep their
  index. Rebinds of moved models are recipe answers (`[[settings.species.rebind]]`, `dismiss`); a lost
  ID is carried in `SPECIES.TOML` until answered, and a rebind's old ID becomes an alias for trophies
  and found skins.
- **Manual corrections (D42).** Wherever the registry decides wrong, the user's correction is stored
  in the recipe (`[[settings.species.identity]]`, rebinds, skin confirmations), so a shared recipe
  carries its fixes. The launcher's Variant manager lists the last build's decisions to check and
  correct.
- **Score scaling (D43, P6).** `[[settings.species.score]]` sets a species' score; its skins keep
  the author's ratios (or differences), pins fix one skin. Applied in active builds from the sources'
  values; a recipe using it is written as schema 2 (older builds refuse it), all others stay schema 1.
- **Skins without entries (D44).** A model-only skin gets a copy of its species' default entry and
  spawns as that species' skin, sharing its spawns (equal shares, drawn from a separate skin stream so
  placement is unchanged): by default in a source with one huntable species (an add-on's alternate
  skins), otherwise once confirmed. "Not a skin" opts out.
- **Custom rarity (D45, P7).** `[[settings.species.rarity]]` sets each skin's share of its species'
  spawns, per map if wanted. Every variant keeps its own spawn rules; each spawn redraws its skin on the
  skin stream, so counts and placement stay the mod's. Totals other than 100 refuse the build.
- **Species manager on the Add-ons page (D46, P8).** First "Species and skins", by mod; replaced by
  the Variant manager (D53).
- **Cross-mod links (D47, P9).** `[[settings.species.link]]` joins species of different mods: the
  members leave the hunt menu and stop spawning on their own; the owner's spawns draw from every linked
  skin (seeded equal shares unless weighted). Each skin keeps its stats, score and record.
- **Weights by morph and per map (D49).** Rarity and link weights can name a morph; its sexes share
  its weight in the mod's own split. Links have per-map weights like rarity's. The launcher edits
  per-skin or per-morph weights, maps with their own, and a link's weights.
- **Converting recipe cards (D50).** A `[[variants]]` card converts into a registry link on request
  from the Variant manager (Add-ons page), from the last build that had it: weights, numbered maps and trophy tokens
  carry over; the differences (skin stream, own scores, whole species, record names) are listed
  before anything changes. Never automatic in the recipe. A console cook (`c2-cook`, 3DS and Wii U) converts every card in memory the same way, from a first pass of the recipe's own build, and cooks the links; the recipe file is not changed and a card that can't convert (one species, a member the registry can't place) stops the cook with the reason.
- **Encounter estimates (D51).** `c2-pc mod estimate` simulates a built game's hunts per map, time and
  pick, as a hunt places them (registry groups included), with the loop `c2-parity spawns` uses; the
  launcher's "Estimate encounters" shows each skin's share of simulated hunts, labelled an estimate.
  Finding: the skin stream's fork seeded nearby seeds alike; it now scrambles the seed.
- **Consoles (D48, P11).** One hunt-load runtime on every platform (`c2_core::dino::registry`),
  reading a cooked `HUNTDAT/_SPECIES.TXT` that the PC game makes in memory and `c2-cook` writes into
  3DS packs and Wii U installs. Draws keep only the characters a console loaded; registry trophies
  follow their animal; `menuSlot = -2` animals are never offered as roamers. The Field Guide's skin
  sets are not cooked; recipe variant cards cook as links (D50).
- **Ambient and aquatic animals (D52, P12).** Registry species of their own kind, never given a menu
  identity. In the Field Guide an aquatic dinosaur is found like a secret one and counted on its map
  ("AQUATIC DINOS DISCOVERED: n OF m"); ambients, aquatic and on land, are listed from the start
  (land ambients first needed a sighting or a kill; changed before release so the guide shows the
  maps' wildlife up front); ambients are never counted on a map.
- **Unidentified species in the Field Guide (FG-SECRETS, 2026-11-19).** Every secret or aquatic
  dinosaur not found yet that is reported on at least one area is listed after the species found,
  as `???` (`dhc::guide::Guide::unknown`, `UNKNOWN_NAME`). Its file shows only STATUS UNIDENTIFIED,
  how to identify it, and the areas it is reported on, each a link to that area's survey: no name,
  picture, 3D specimen, notes, figures or skins, and its retrieval log says `???`. A species reported
  on no area (a registry species with no spawns) stays off the guide until found, so no entry is a
  permanent dead end. Finding it (kill, death, binocular sighting) replaces the `???` with its file.
  The map counts are unchanged. The consoles' book lists the same entries with no entry index, so
  their screens cannot draw a picture for one.
- **Variant manager (D53, P13).** The Add-ons page's one view of every hunt-menu entry with its
  skins, the skins with issues (a red mark while any is listed), cross-mod links and the earlier
  variant cards, which keep their behaviour until converted. Each skin's place is
  `[[settings.species.skin]]` (`entry` = a species of any mod or a merge, `own`, `unused`, `pending`;
  `secret`; `like` and `name` for a model's own entry), replacing `confirm`/`reject`, which still
  load and are kept as written. `[[settings.species.merge]]` joins one mod's gendered entries into
  one species, each entry kept as a morph and sex, spawning and menu identity unchanged. A skin
  placed in a species is picked with it unless `[[identity]]` says otherwise (a roaming species keeps
  it roaming); its stats, score and spawn rules stay its own. A model's own entry copies a chosen
  animal's entry, roams, and adds spawns (shown before it is saved; not a classic hunt menu slot).
  `unused` keeps the block in `_RES.TXT` (indices stay) but never picks, spawns or records it, and
  hides a menu entry left with no skin; mod files are never touched. Secret skins have no Field Guide
  place until found. `version` (the section's format) and `reviewed` (the release whose changes the
  user reviewed) are separate from the recipe schema; a recipe not reviewed for 0.8.0 lists the
  registry's changes from its last build (identities, automatic skins, groupings), each answer
  saved. Schema 2 only for what the earlier keys could not say.
- **Preview without a build; earlier confirmations keep their meaning (D54).** `c2-pc recipe preview`
  runs a build's own steps (`prepare_build`, `final_packed`) on the pack in memory and writes only the
  registry (`SPECIES.TOML`, `_RES.TXT`, `PREVIEW.TOML`) into the launcher's cache
  (`previews/recipe-<id>`); standalones are combined in its own folder, removed afterwards. Mod files
  are found by name (`recipe::Match::Presence`), not hashed, and the base's hash list is not checked;
  the status says so, and lists anything that leaves the preview incomplete (unreadable sources,
  mapping mismatches, answers a build refuses), which the launcher shows as incomplete, never as a
  resolved registry. On the mixed Anachronous + Genesis + add-ons recipe its `SPECIES.TOML` and
  `_RES.TXT` are byte-identical to a build's (8 s against 70 s in a debug build, hashing being most of
  a build). The Variant manager runs it on a thread from the recipe as edited, after a change settles,
  with a 5-minute limit and a Refresh button; the last build is shown only if the preview fails.
  An earlier `[[confirm]]` keeps its original meaning (names only, never menu identity): D53's implied
  identity applies to `[[skin]]` only. The Variant manager lists each confirmed animal whose identity
  conversion would change, with what changes (hunt menu, spawning, rarity, grouping, stats, record),
  and offers Keep original behaviour (`legacy_confirm = "kept"`, schema 1) or Convert to the new
  variant system (the recipe file backed up as `*.before-variant-conversion.bak`, keys moved into
  `[[skin]]`). Opening, reading or building never rewrites the keys.
- **Android (P10).** It hosts the PC library, so it has all of the above; the arm64 build passes and
  its touch checks are hand tests.
- **Consoles.** The Field Guide on the 3DS and Wii U: the 2026-11-20 entry.

## 2026-11-18 — Field Guide: the skin box (ADV-FIELD)

- **View skins.** An animal with two or more skin variants (`VARIANTS.TOML` group) gets a VIEW SKINS
  button under its 3D view (keyboard `V`, pad X, click or tap). It opens a box of one tile per skin
  place, in the group's order, in the notes' panel, so the model stays in view. A skin found
  (`Record::figures(..).found()`) is a picture drawn from its model with the fallback portrait
  renderer (`board::model_picture`, two pictures a frame, cached by model file); a skin never found
  is a large question mark with the name `???`. The place count is therefore visible; only the
  name and model of an undiscovered skin stay out of the guide (`Guide::slots`, `SkinSlots`).
- **Controls.** The arrows or D-pad move a focus over the tiles (`SKIN_COLS` = 4 per row, scrolled by
  the wheel or by the focus); the strip under the tiles names the focused skin and what a pick does.
  Enter, A, a click or a tap shows the skin in the file's 3D view; picking the shown one again
  restores the animal's own model. Back, `V`, X or CLOSE closes the box. While open the box is
  modal: the arrows do not browse files, and a swipe does not change the file.
- **Temporary.** The shown skin belongs to the open file (`FileRef::skin`) and is forgotten when the
  file closes or another opens. The hunt setup's carousels build their previews from the species'
  own model and never read it, and a hunt's skin is still chosen by the variant rules only.
- The SKINS FOUND text list and its per-skin figures stay.

## 2026-11-18 — Field Guide: secret species, skin variants, one record step on every platform (ADV-FIELD, second part)

- **One record step.** A finished hunt goes into the hunter's record through
  `c2_core::game::Hunt::take_record` and `HuntRecord::apply` on the PC, Android, 3DS and Wii U. The
  platform supplies only the map's file stem, the area's name and the weapon names. The 3DS and Wii U
  now record deploys, rounds and binocular scans, as the PC does. On the 3DS, a death and a restart
  at the exit prompt now record the hunt (a deploy, its kills and rounds); before, nothing was
  recorded for them. The trophy save is unchanged: a death still saves no trophies. Weapons brought
  come from the hunt's carried weapons (`Weapons::present`), which equal the menu's picks.
- **Skins in the record.** A skin variant's kill is kept under its menu owner's name, with the
  member's id as a new trailing kill field (`skin`). Its death is kept the same way, with
  `killer_skin` as a trailing `deploy` field, and so is its scan. The species' file therefore counts
  every skin's kills. Before this change, a non-owner's kills were kept under the member's own name
  and the owner's file missed them. Kills recorded that way stay under that name. `Variant::skin`
  holds the member id. The PC sets it from `VARIANTS.TOML` (`rule.members[i].id`, in the same order
  as the packed members).
- **Binocular scans.** An animal is scanned when the binoculars identify it (`life_info`, the
  original's `ScanLifeForms`: the name shows in the cross-hairs). The hunt checks this every tick
  while the binoculars are up, at the range `life_info` uses, so on the PC at an extended draw range
  a scan can miss an animal the screen names at the very edge. Each huntable species and skin counts
  once per hunt (`scan<TAB>animal<TAB>skin<TAB>map<TAB>date`). Not counted: the trophy room and
  observer hunts (as for deploys). The check reads no random numbers and changes no simulation
  state.
- **Found.** A species or skin is found once the hunter has killed it, been killed by it or scanned it
  (`Record::found`, `SkinFigures::found`). `c2_core::dhc::guide::Guide::of` works this out from the
  record. Nothing is stored apart from the record. This is not DHC OS phase 4: a found secret species
  is not licensed and never appears in the hunt setup, the carousel or the loadout. It appears in the
  Field Guide only.
- **Secret species in the guide.** The candidates are the species that may turn up on an area
  unpicked (the map rules' `secret` lines, and animals placed without a permit) that the hunt setup
  does not list, including menu animals the rules `hide`. Once found, a species follows the catalog's
  animals in the index, marked `*`, with PERMIT NOT ISSUED, no native areas, and MAY APPEAR ON the
  areas it may turn up on. An area's survey lists it under IDENTIFIED, NOT LICENSED (a link), and the
  survey's TOTAL DINOSAURS UNKNOWN and the map stage's "Undiscovered dinosaurs" no longer count it
  (`Terminal::unknown`). A file opened from the hunt setup browses the setup's list only.
- **Skin viewer.** A species with skin variants lists SKINS FOUND under its records: each skin found
  is a link with its own figures (fatalities, sightings, kills, tranquilized, largest, top score). A
  skin whose name another member shares is labelled by its id as well. Picking a skin shows its
  model in the 3D view (its `VARIANTS.TOML` `file`), and picking it again restores the species' own
  model. Browsing to another file shows that file's own model. Skins never found are not listed.
  `Terminal::links` is now a list of `Link::File` and `Link::Skin`.
- **Advanced-setting gating.** A weapon's RESTRICTIONS section shows only when weapon restrictions
  bar its darts or trophies, and AUTHORISED AREAS only when the island rules limit where it is issued.
  Both settings are advanced recipe settings (`[[settings.weapon_restrictions]]`,
  `[settings.dhc]` islands). A specimen's NATIVE TO already showed only when the island rules or a
  Modder's Edition game's spawn tables restrict it. Those spawn tables are the game's own data, not a
  setting, and they stay. Map-group exclusivity (ADV-WORLDS) is written as island rules, so its
  maps appear in the same list (2026-11-20, map groups entry).
- **Not done: herding.** The spec's herding likes and dislikes need the "likes and dislikes" part of
  Advanced Dinosaur Behavior (`BEHAVIOR.md` phases 1, 2 and 5). It is not implemented, so the Field
  Guide has nothing to show.
- **Compatibility.** Kill lines gain a 12th field and `deploy` lines an 8th. Both are optional on
  read, and records from part one read unchanged. Part one is unreleased, so no released build writes
  the shorter `deploy` lines.

## 2026-11-18 — Android takes a PC base, locked to the DHC OS menu (APK-PC-CHOICES, decided)

(Superseded 2026-12-06 for the menu: a PC base can have the phone's menus through the UI-only APK overlay; the
lock stays for a PC base without it.)

- **Base.** The Android app accepts a game built from the player's PC Carnivores 2 install as well as
  one built from a mobile APK. This replaces the earlier plan to define PC pictures and rules on
  APK-only bases: an APK base keeps the phone menus and nothing is promised beyond its own assets.
- **Menu.** A PC-based game on Android has no phone art, so it always uses the DHC OS menu (the
  Advanced DHC OS UI, which already runs on Android with touch). The original board and the phone pages
  are not offered, and DHC OS cannot be turned off for it. An APK base is unchanged.
- **Implementation.** `c2-android` `launch_args` passes `--mobile-menu` for a game with `from-apk.txt` and
  `--dhc-only` for any other. `--dhc-only` (`instance_rules::set_dhc_only`) fixes `dhc_terminal` and
  `dhc_advanced` on over the player's own values (stored back unchanged, as Always On is), hides both
  options rows, keeps `terminal_look` on through Play Vanilla and "Classic menu", and makes the Classic
  menu outcome do nothing. It is presentation only: no rule, lock or simulation state changes. The
  launcher's `validate_base` takes any game folder with `HUNTDAT`.

## 2026-11-18 — Field Guide: browsing files, its name, and the hunter's tallies (ADV-FIELD, first part)

- **Name.** On PC and Android the terminal's main-menu entry is FIELD GUIDE
  (`Terminal::main_label`), because there it is the specimen database and its files keep the
  hunter's records. Platforms without the database (3DS) keep FIELD MANUAL and the text manual.
- **Browsing.** With a file open, Left and Right step to the previous or next item of the same
  list (areas, animals or weapons), wrapping at the ends. The arrow keys, the D-pad, the pad's
  shoulders (Tab) and a horizontal finger swipe do this. A browsed file shows at once, with no
  retrieval sequence. Its 3D model is read as on opening. The list the first file came from (the
  index, or the setup's tab) follows the browsing, so Back lands on the last file shown. A file
  opened from a link browses its own list, and Back returns to the file that held the link.
- **Touch.** In a file view, a finger swipe that starts on the model turns the model, as before.
  A swipe that starts anywhere else browses. Links open when the finger lifts after a tap, not
  when it touches down, so a swipe that starts on a link does not open it.
- **Tallies in the existing record.** The Field Guide's counts are added to the hunter's record
  (`trophy0N.rec`, `c2_core::record`) as new line kinds. They do not go in a separate progress
  store. `deploy` lines hold one hunt each: map, date, whether the hunter died, the killer's
  species, the animals picked and the weapons brought. `shots` lines hold rounds fired and rounds
  that hit, per weapon per hunt. Kill lines gain two trailing fields, `tranq` and the map's file
  stem. Older records still read: they have no deploys or shots, and their kills are not
  tranquilized and have no map. A build from before this change skips the new lines, and also
  skips the longer kill lines (it reads at most 9 fields, as builds before `scale` read 8). If it
  then rewrites the record after a hunt, those kills are lost. Going back to an older build
  after hunting with this one is not supported.
- **What counts.**
  - Deployed: every regular or hardcore hunt, whether the hunter leaves alive or dies. Survival,
    observer hunts and the trophy room do not count.
  - Died: the death camera ran. A forfeited exit is not a death.
  - Rounds: each trigger pull is one round, whatever its pellets. A hit is a round of which any
    pellet or flying round struck a living animal, counted once per round. A round older than one
    already counted for that weapon is not counted. This can only miss a slow bolt that lands
    after a later bolt has hit.
  - Kills per map: hunting kills only. An older kill with no map stem counts by the area's name.
  - KILLS on a specimen file excludes tranquilized animals, which show as TRANQ.
- **Simulation untouched.** The hunt's tally (`game::Tally`) only counts. It reads no random
  numbers and changes no state the hunt depends on.
- **Not in this part** (TODO ADV-FIELD): skin variants and their viewer, secret species
  identified by kill, death or binocular scan (needs DHC OS phase 4 discovery), herding likes and
  dislikes, and the advanced-setting gating of exclusivity and tranquilizer or trophy
  restrictions (the files show them whenever the island rules or `_RES.TXT` set them). The 3DS
  and Wii U record tranquilized kills but not deploys or shots.
  (All but herding done in the second part, above.)

## 2026-11-17 — 3DS title page: one layout for drawing and taps

- The title buttons are placed by `3ds-ver/c2-3ds/src/menu/title_layout.rs`, used by the classic
  draw, the DHC OS terminal draw and the tap handling, so a tap always resolves against what was
  drawn. Before this, fixed rectangles left a gap when Survival was not offered and placed Profile
  out of its listed order.
- Order: Play, Survival (only when offered), Trophies, Settings, Quit, Profile. One column 200 px
  wide at x 60, 30 px buttons on a 36 px pitch, centred in y 0–216 (the message line at y 224 stays).
  More than six buttons split into two 144 px columns, the left holding the extra one.
- The DHC title's "MAIN MENU" header is removed: the first button's frame overlapped it.
- Trophies stays dimmed on a pack with no `TROPHY` area. Entering it would fail: `load::area_with`
  finds no `HUNTDAT/AREAS/TROPHY.MAP` and the menu returns with that error. Whether such packs get a
  fallback room or a message on tap is open (TODO 3DS-TROPHY-GATE).
- The hunt options label is shortened to "Bounded fleeing (exp)": the full label filled the 240 px
  box with no padding.

## 2026-11-17 — Advanced DHC OS UI: name, platforms, field guide, worlds (proposal, no code yet)

Decisions for the proposed high-end hunt preparation UI (`screenshots/new-vision-dhcos/ADVANCEDDHCOS.md`).
The spec's own names and platform list are superseded where they differ.

- **Name.** "Advanced DHC OS UI" is the settings label and the name used in docs. "DHCOS" and "High-End View
  Mode" are retired. The name "High-end view" stays with the existing graphics option.
- **Platforms.** PC and Android only. The original DHC OS terminal stays on the 3DS and Wii U; neither gets
  the advanced UI. Hardware tests for it are on PC and Android.
- **Visibility.** The "Advanced DHC OS UI" option appears only when DHC OS is enabled. With DHC OS off, the
  player sees no advanced option at all. Enabling DHC OS reveals it in the DHC OS settings, off by default.
  With the option off, PC and Android keep the original DHC OS terminal.
- **Field guide.** The advanced UI's detailed-stats screen is the Field Guide. It is the same screen as the
  hunt manual (spec §4, §6) and the terminal's field manual. It also keeps the per-map, per-dinosaur and
  per-gun metrics, so the name is Field Guide on PC and Android. The field manual's specimen database and 3D
  specimen viewer carry over.
- **Worlds.** A world is a named group of maps, usually one modpack's maps. It is distinct from a map and not
  yet built. A map belongs to one world. A custom world can collect similar maps from different mods. Dinosaurs
  and guns can be made exclusive to the maps they came with, so one game can hold many mods, each segmented.
  Worlds are set up in the c2-launcher instance manager, in `recipe.toml`, or both; the user decides. The
  advanced UI shows worlds as its first stage (spec §3, "worlds"). In code the feature is a **map group**
  (`map_group`), because `world` already names the per-map `_WORLD.TXT` data (`c2_formats::world`, ADV-WORLD).
  The user-facing name stays World. CLAUDE.md "Terminology" holds the rule.
- **Secret species.** Killing one by hand (hunting it) identifies it, as do being killed or eaten by it and a
  binocular identification (spec §3 plus the closing notes).
- **VR.** Not part of this menu for now.
- **Spelling.** "DHC OS", not "DHCOS".

## 2026-11-17 — Advanced DHC OS UI phases A and B: the switch, Always On, shared preparation state, the map carousel (PC, Android)

Phases A and B of `screenshots/new-vision-dhcos/ADVANCEDDHCOS.md` (TODO ADV-A, ADV-B). The original
hunt menu and the DHC OS terminal are unchanged while the option is off.

- **The switch.** Options > DHC OS > "Advanced DHC OS UI" (`dhc_advanced` in `c2rs.cfg`, off by
  default). The row is shown only while the DHC OS terminal is on (`option_scroll::shown` now takes the
  settings), never in Play Vanilla, and is hidden when the instance fixes it. The advanced UI is in use
  only while the terminal's look is (`advanced_ui_look` = `terminal_look` and the switch), so DHC OS off,
  Play Vanilla or "Classic menu" this run all show the menus as before.
- **The options get a DHC OS tab.** In the terminal's look the DHC OS rows (terminal, CRT effects,
  sounds, 3D specimens, Advanced DHC OS UI) move from GAME to a fourth tab, DHC OS (key 4). The spec puts
  the option "in the DHC OS settings", and GAME already ran under the status bar when no instance
  lock hid a row (`tabs_show_every_row_once_inside_the_panel` failed when run alone, at HEAD too). The
  original board and the phone pages keep one GAME list.
- **Always On is not a lock.** The launcher's instance editor shows "Advanced DHC OS UI: Always On" under
  the DHC OS terminal switch, only while that switch is on. It is stored per instance as
  `[settings.rules] advanced_dhc_ui = true` and written to `_RULES.TXT` as its own `advanced_dhc_ui`
  line, not as a `lock` entry: a lock counts as an advanced setting (`advanced_summary`: the DHC OS
  recommendation, Play Vanilla's differences) and the 3DS and Wii U map every lock onto their settings.
  The file is the only channel that reaches Android packages, which take no arguments. In game,
  `instance_rules::apply` sets `dhc_advanced` and nothing else, `unapply` stores the player's own value,
  and the row is hidden. It changes no rule, lock, RNG or simulation state; with DHC OS off it shows
  nothing.
- **Shared preparation state** is `c2_core::dhc::prep::Prep`: the stage (map, dinosaurs, guns,
  equipment; worlds are not built yet) and each stage's carousel scroll, eased onto its highlight the
  short way round (`ring_delta`). Everything else stays the terminal's: a stage's highlight is the
  terminal's focused row of that list, every pick and removal goes through `Terminal::act`, so the
  rules, prices, caps and refusals are the terminal's and the preparation starts the hunts the terminal
  starts (test `the_preparation_starts_what_the_terminal_starts`). Going back to a stage restores its
  highlight and scroll. Entering the hunt setup from the main menu opens the map stage on the committed
  map; returning from a file or an aborted deploy keeps the stage.
- **The map stage** (`menu/terminal/prep.rs`, `prep_draw.rs`, layout after ref1): the loadout record at
  the left (map and equipment in white and green, dinosaurs in blue, guns in white, "Pending" when
  empty), a circular carousel of the areas in the middle, and the highlighted area's survey at the
  right: the original menu picture, name and permit, status, description (four lines), the dinosaurs
  issued there (or ALL REGULAR SPECIES), "Undiscovered dinosaurs on this map: N" (`survey::unknown`,
  as the field manual counts them; names are never shown), the weapons issued there (or ALL WEAPONS)
  and the red USE THIS MAP button. The account is TOTAL POINTS in yellow at the top; POINTS REMAINING
  at the bottom goes from orange to red linearly in the share of the account left (the spec's default
  for the open curve; the share is `prep::points_left`, for the later stages too). Arrows, the wheel (a notch, so the pad's right stick does not spin it) and the
  chevrons browse without committing; a click on a neighbour highlights it; Enter, Space, the pad's A
  or R (Tab), a click on the centred map or the button commits it; Esc, the pad's B or L goes back.
  No V shortcut here: inspection stays in the field manual.
- **Previews are built on first use and kept for the session** (the spec's default; `previews.rs`).
  The centred area is the field manual's relief (`relief.rs`: heights every 8 cells, no objects, never
  the full map geometry), built on a worker thread as the carousel reaches it (the highlight first), then its two
  neighbours, one at a time; up to 12 reliefs are kept while the game runs. Every area the carousel shows is
  drawn in 3D, turning slowly with no input, also while it is browsed quickly; neighbours are cut at the
  panel's edges so only their inner 30% shows, and dimmed. The highlighted area is built first, then the
  visible ones from the centre out. An area still building shows a dark box (the menu picture is already
  in the survey panel); only a map whose relief can't be read keeps its picture in the carousel.
  The previews are always 3D in this UI ("DHC OS 3D specimens" stays the field manual's switch), as
  the UI is itself the opt-in to the heavier look. Nothing is baked by `c2-cook`; nothing is written
  to disk.
- **Stages not built yet.** Until phases D and E, the gun and equipment stages are the terminal's own
  setup tabs. Using a map opens the dinosaur stage; Enter there opens ARMS; Esc from the tabs returns
  to the carousel before (not the main menu); F still deploys from the tabs.
- **Dinosaur stage (phase C) reuses the map carousel** (`prep.rs`, `prep_draw.rs`, `prep_info.rs`): the
  same ring, easing, neighbours and chevrons, over `Stage::Dinos`. `previews.rs` is keyed by list and
  item, so an animal's model is built on first use on the worker thread like a relief (the model file
  read, `specimens::model_path`) and kept (12 in all). The highlighted animal plays its first animation
  and turns; its neighbours are posed once at the first frame and neither move nor cost per frame
  (`Viewer::animate(0)`). The model is the one the pack loads, with its own skin; there is no skin
  choice and no V viewer. Space, the pad's A, a click on the centred animal or the red ADD TO HUNT
  button toggle the pick through the terminal (refusals as on its tab; the button reads REMOVE once
  picked); Enter, R or NEXT go on to the guns. Names are blue, in the carousel, the sheet and the
  record. The sheet shows the menu picture, permit, status and the game's own description (`DINOn.TXM`,
  which already carries the hunt menu's size, weight and diet lines); a species without one gets the
  field manual's classification lines. An animal with no model file keeps its menu picture.
- **Secret species** are not in the terminal's catalog (only animals with a menu entry are), so they
  cannot appear in this carousel until DHC OS phase 4 (discovery) adds them as identified; nothing
  here reads the map data for names. Removing a pick by clicking the record, with its confirmation
  dialog, stays with ADV-F.
- **Buttons, header and input for the carousel stages.** The red action button (USE THIS MAP, ADD TO
  HUNT / REMOVE) and the dinosaur stage's NEXT sit at the right of the bottom bar, at least 44 units
  tall, replacing the hint text there. With "Button hints" on (Options), each button shows its key in
  parentheses under its label (the pad's button while a pad is in use) and the status bar keeps only
  Back; with it off, the status bar lists the keys as before. The stage trail (MAP > DINOSAURS > GUNS >
  EQUIPMENT) sits beside "DINOHUNT CORP // DHC-OS"; the "HUNT PREPARATION" title is gone. Pad: the
  terminal reads the pad as keys, where A is Enter, so on the dinosaur stage `update_prep` reads A
  itself (adds) and ignores that Enter; R (Tab) continues. Touch: a swipe across the carousel browses
  and a tap on an item acts on lifting, so a swipe that starts on the centred item does not use it;
  buttons and chevrons act on touch-down. `--screen terminal-prep-hints` shows the hinted buttons.
- **Gun stage (phase D)** is the dinosaur carousel over `Stage::Guns`: each weapon's model, hands
  removed by the shared mask (`specimens::arm_car`, run on the preview worker with a copy of the
  `_HANDS.TXT` overrides, so an uncertain modded weapon keeps its whole model), turning slowly at
  rest; names white, red ADD TO LOADOUT (REMOVE once picked), NEXT. The sheet shows the menu picture,
  price, status and the weapon's own description, else the armoury file's specification lines.
  A scoped weapon (`optic`) has no model worth showing, as its scope is a picture over the screen, so
  the carousel shows its menu picture in its place (the same fallback as a model that can't be read).
- **Equipment stage (phase E)** has no 3D, so the middle panel is a list of 32-unit rows (a
  press picks the row; Enter, Space or A too), then two buttons for the time of day and the
  tranquilizer (T / Y, Q / Select; the spec leaves them out, but the terminal's tabs had them and
  nothing else in this UI sets them), then the total score multiplier box (ref3): `Terminal::earnings`,
  labelled NORMAL, BONUS or REDUCED SCORE, so it is the multiplier the hunt really applies, not an
  illustration. The right panel is the picture and description. The bar holds BEGIN HUNT (red) and
  the yellow observation probe, which reads "BEGIN OBSERVER MODE" while advanced observer mode is
  off (`pc.advanced_observer`, so a launcher lock follows). `prep::launch` runs the terminal's own
  Deploy with the observer switch set for it, so the terminal's checks decide (a hunt needs animals
  and guns, an observer's needs neither), and a refusal leaves the switch as it was; Enter on this
  stage picks, there being no stage after it. F / F5 / Start and O / X are the buttons' keys.
  The stage's rise from below, like the other slides, is ADV-F.
- `c2-pc play --screen terminal-prep` opens the map stage for screenshots (`--script enter` shows the
  dinosaur stage).

Tests: `c2-core` `dhc::tests::prep` (9: browsing, refusal, back restores highlight and scroll, easing
the short way, add and remove through the terminal, same hunt as the terminal, entering and following,
the points share),
`c2-formats` and `c2-mods` rules (the line round-trips, writes only itself, is no advanced setting),
`c2-pc` `instance_rules` (the lock overrides the toggle and enables nothing else), options layout (the
DHC OS tab, the row only with DHC OS on), `prep_draw` (points colour, panels, neighbours peeking),
`c2-launcher` config (per instance, kept with the other rules).

## 2026-11-17 — Weapon hands: a shared mask, exact rig detection first, overrides by content

Gun-only views (the DHC OS armoury file's model; guns held in VR) leave out
the hunter's arms, which every weapon `.CAR` carries as a first-person
model. The mask is shared (`c2_core::hands`) and never changes the model:
the hunt's first-person weapon and its animations draw the file as read.

- **Exact detection only.** The original hand rig is 23 bones with
  consecutive numbers and vertex counts `29 6 16 1 5 6 11 1 3 3 7 1 1 1 6 1
  2 3 7 2 6 11 3` (`hands::VANILLA_RIG`); a copy is recognised only when all
  23 match exactly, at any first bone (the pistol has two, at 0 and 26).
  A bone with one vertex more or less (gun parts rigged to a hand, a
  remodelled hand) breaks the match and nothing is assumed. A face is
  hidden when all its vertices are on hidden bones.
- **Anything unrecognised is shown whole.** No colour or shape guessing.
  A probe over 842 local weapon models (273 distinct) tried hiding
  skin-coloured mesh pieces: it took a wooden stock with the hands of one
  lever-action, and left another's camouflage sleeves. The heuristic stays
  out of the code until a piece-picking editor can correct it (TODO).
- **Overrides** (`HUNTDAT/_HANDS.TXT`, `c2_formats::hands`; MODDING.md)
  are keyed by `sha256:` of the `.CAR`'s bytes, as recipes key files, so
  mods' same-named models never share rules. Rules: `keep all`, `drop` /
  `keep` `owner` (bones, ranges) and `piece` (connected mesh parts,
  numbered by first face, `hands::pieces`). They are order-free: hidden
  bones are the recognised ones (none after `keep all`) plus dropped less
  kept; a dropped piece hides, a kept piece always shows. Only the game's
  file is read; a per-user file comes with the editor. Two mods shipping
  the file don't merge (the later wins, as for any file).
- **DHC OS armoury file**: the weapon's model is the masked copy
  (`menu/specimens.rs: arm_model`), which also frames the gun alone. The
  digest, the mask's source and the hidden face count are logged.
- **PC VR**: the roster prepares each weapon as a `guns::HeldGun` at load
  (the masked model, the full `Car` for its animations, the grip at the
  rest position of the recognised hand nearest the gun's middle, so the
  pistol's supporting hand is not the grip) and prints which are
  holdable. A gun whose arms aren't recognised or overridden is not
  holdable (its arms would float beside the tracked hands). Nothing is
  drawn yet: guns in the hands are the GAMEPLAN's next step.
- Results on local data: 149 of 842 weapon files (116 one-hand, 33
  two-hand) are recognised, the same set the probe found; no recognised
  model loses all its faces; 0 of the recognised rigs have faces shared
  with the gun. The four original guns with hands show clean in the
  armoury file; the crossbow (no hands) is unchanged. `SNIPER.CAR` is the
  scope overlay, not a gun, so the sniper rifle's file shows that (data
  as shipped).

Tests: `hands::tests` (one hand, the pistol's two, a mod gun reusing the
hands at another bone, broken and partial signatures, one-bone models,
the model unchanged, piece numbering and seams, overrides by content),
`c2_formats::hands::tests`, `c2-vr` `guns::tests` (the pistol's grip
hand, an unrecognised gun made holdable by an override).

## 2026-11-17 — DHC OS: field manual files for areas and weapons (PC, Android)

The field manual's database now has three lists, the hunt setup's areas,
animals and weapons, each with files in the same form as the animals'
(phase 3, below). The 3DS keeps its text manual; the Wii U is unaffected.

- **Index.** Tabs `1 AREAS`, `2 ANIMALS`, `3 ARMOURY` (Left/Right, the
  number keys, a click, the pad's shoulders); each list keeps its own row
  and scroll. The animals' list opens first, as before
  (`Terminal::index_tab`, `dhc::terminal::INDEX_TABS`).
- **Files form a stack** (`Terminal::files`). An area's survey links to the
  animals and weapons its island issues; a weapon's file links to the
  areas that issue it. A link (`specimen::Line::Link`, in
  `Terminal::links` order) opens its file after the retrieval sequence;
  Back closes it and shows the file before at once, with its link still
  focused; Back on the first returns where it was opened (the index or the
  hunt setup). A link to a file already open goes back to it instead of
  opening it twice, and at most 8 files are kept. In a file with links,
  the arrows (D-pad) move between them and Enter (A) opens one; in a file
  without, they scroll as before and Enter closes it.
- **From the hunt setup**, V (the pad's X) opens the focused item's file on
  the AREA, TARGETS and ARMS tabs. The pad's X therefore no longer changes
  the time of day on the AREA and ARMS tabs; it still does on GEAR, and T
  or a click on the time still work everywhere.
- **What a survey says** (`dhc::survey::lines`): permit; times of day when
  the island limits them; LICENSED SPECIMENS and AUTHORISED ARMS, each
  "ALL" when the island restricts none, else the list (links), or "NONE
  AUTHORISED"; "TOTAL DINOSAURS UNKNOWN: n"; hunts completed.
  - *Unknown* animals are those that may turn up on the area but have no
    row in the hunt setup's TARGETS (`survey::unknown`): the instance's
    `secret` animals for the map (`_RULES.TXT`, `X #2` counted as `X`) and
    the animals the game places there without a permit (phase 3's "may
    appear on"), counted once by name, less those the catalog lists.
    Animals the instance hides (`hide`) and roaming add-ons with "All dinos
    huntable" off are not listed, so they count. In the stock game, every
    animal placed without a permit is also on the menu, so the count is 0.
    Phase 4 (discovery) will license them; until then the count is all
    the survey says about them.
- **Hunts completed** are a new record line, `hunt<TAB>map<TAB>date`, by
  the map's file stem (`record::HuntDone`, `Record::hunts_on`), written
  when the hunter leaves a hunt alive (`Outcome::Exited`). Not counted:
  deaths, survival, observer hunts (nothing is hunted) and the trophy room.
  Records from before have no hunt lines and read as 0. A build from
  before this change reading the file skips the lines and drops them if it
  writes the file again. PC and Android write them; the 3DS and Wii U do
  not yet (they have no surveys).
- **What a weapon's file says** (`dhc::armoury::Arm::lines`):
  specifications from `_RES.TXT` as the hunt reads them (`WeaponInfo`):
  rounds, magazine, pellets (when over 1), scope, and "fires below the
  surface" for a Modder's Edition `harpoon`; price; RESTRICTIONS:
  `c2rs_allow_tranq 0` ("darts not permitted") and `c2rs_allow_trophy 0`
  ("kills are not kept"), else NONE; AUTHORISED AREAS from the island
  rules, listed only when some area doesn't issue it; the hunter's kills
  with it and the longest. There is no water-only weapon property in the
  data or the engine (the original holsters every weapon under water; a
  harpoon fires both above and below), so none is shown.
- **3D models** (the existing "DHC OS 3D specimens" option): a weapon's
  `WEAPONS/*.CAR` at rest (no animation). These are first-person models,
  so the hunter's hands and sleeves show with the gun. An area's relief
  (`menu/terminal/relief.rs`): the `.MAP` heights every 8 cells (128
  squares a side), water cells at their surface, heights ×2.5, textured
  with the map screen's overview picture shaded by the day light map,
  standing on a dark plinth. It is cut to the land plus 4 squares of
  shore, as a square, so an island isn't lost in its sea; each square is
  judged by its middle cell because the original maps leave their last row
  and column of cells dry. Objects (trees, rocks) are left out. The model
  is built when the survey opens (the map and RSC are read then) and
  dropped when it closes. Off, a file shows the menu picture, as before.
- **Notes** come from the game's text files (`AREAn.TXT`, `WEAPONn.TXT`,
  `DINOn.TXM`). Their lines were broken for the original menu's panel, so
  a line of 30 or more characters runs on into the next (one paragraph,
  wrapped to the notes panel), except `Name : value` header fields, which
  keep their lines.
- `c2-pc play --script` gains `up`, `down`, `left` and `right` steps for
  screenshots of the lists.

Tests: `dhc::tests::files` (the index's lists, opening from the setup,
links and Back, surveys and armoury files, unknown species), `record`
hunts per map, `menu::terminal::relief` (heights, water, plinth, island
crop), `menu::terminal::file_view` (paragraphs).

## 2026-11-17 — DHC OS phase 3: the field manual is the specimen database (PC, Android)

The terminal's FIELD MANUAL on PC and Android is now the specimen database,
replacing its page of text. Phase 7's 3D viewer is folded in for these two
platforms as an option. The original menus are unchanged; the database is a
terminal screen only.

- **Screens.** The index lists the catalog's animals (the hunt setup's
  TARGETS, in its order) beside the focused one's picture; Enter or a click
  opens its file after a retrieval sequence (`dhc::specimen::RETRIEVE_S`,
  1.4 s; any key or click skips it). A file goes back where it was opened:
  the index, or the hunt setup with its picks kept. The model is
  `c2_core::dhc::terminal` (`Screen::Specimens`, `Screen::Specimen`,
  `Action::Inspect`); `Terminal::specimen_db` turns it on, so the 3DS keeps
  its text manual and the Wii U (no terminal yet) is unaffected.
- **From the hunt setup**: V, or the pad's X, on the TARGETS tab opens the
  focused animal's file. On the other tabs the pad's X still changes the
  time. The pad hint said `[Y] TIME`, but after the PC layout swap X is
  Call, which the menus map to T; the hints now name X for the time and Y
  for observer mode.
- **3D specimens are opt-in** ("DHC OS 3D specimens", `dhc_models` in
  `c2rs.cfg`, off by default) so a slower machine draws nothing more than the
  menu. The model is read when a file opens and dropped when it closes, and
  drawn in the menu's own pass through a viewport after the sprites, under
  the CRT layers (`menu/terminal/viewer.rs`, unlit like the model viewer,
  its first animation playing on a turntable). It uses a long lens (zoom
  2.4) from further back: at the default field of view the near end of a
  long animal looms and it looks off-centre. Off, the file shows the menu
  picture, or the placeholder frame when there is none.
- **What a file says** (`c2_core::dhc::specimen::Specimen::lines`):
  - *Diet*: `_PREDATION.TXT`'s tag, else what the AI implies, through the
    same classification predation uses (`dino::predation::diet`). The menu
    reads the AI from `_RES.TXT`, so an add-on whose AI is remapped by
    identity at load can be classified by its written AI.
  - *Length and weight*: `length` and `mass` over the sizes the hunt gives
    (`scale0` to `scale0 + scaleA`, over 1000; 800 and 600 when missing),
    weight as the trophy plaque works it out (`mass * s * s`), in the
    plaque's units.
  - *Height*: not in the data. Estimated from the model: its height over its
    longer horizontal side (first animation's first frame, vertices used by
    a face only) times the length. Shown as "(EST.)".
  - *Bounty*: the `basescore` the hunt adds (`hunt_scores`), with the
    tranquilizer's ×1.25.
  - *Native to*: the areas whose island rules issue the animal and, in a
    Modder's Edition game, where its spawn tables place it when picked.
    Listed only when that is not every area.
  - *May appear on*: where it turns up without a permit. In the original,
    `PlaceCharacters` (`Characters.cpp`, `dino::place`) makes the first
    four of the main population random among the seven species from the
    first with AI 10, on every map (`specimen::unpermitted`). In a Modder's
    Edition game, its spawn tables read with nothing picked, counting only a
    spawn group or pack that places an animal (`roam_homes`). Otherwise
    "PERMIT HUNTS ONLY".
  - *Hunter records*: from `trophy0N.rec`, which is separate from the
    trophy room, so a removed trophy's kill still counts: kills, the
    largest kill (by size) and the highest-scoring one, each with its
    weapon, area and date.
- **The record keeps each kill's size.** A kill line gains a ninth field,
  the animal's `scale` (`HuntKill::scale`; PC, 3DS and Wii U write it).
  Lines written before have eight fields and still parse; a species whose
  kills have no size says "LARGEST: SIZE NOT RECORDED". Kills are not part
  of the regression state hash, so scenario hashes are unchanged.

Tests: `dhc::tests::specimens` (index, retrieval, opening from the setup,
beeps, native areas, unpermitted species, file lines in both units, records
old and new, height ratio), `record::tests::per_species_records_keep_size_and_read_old_lines`,
`menu::roster::roster_tests::unpicked_spawns_count_only_groups_that_place_animals`,
and the terminal geometry test.

## 2026-11-17 — DHC OS phases 1 and 2: island rules in the original menus, recommendation, beeps, CRT pass, menu parity

Phase 1 (island restrictions) and the rest of phase 2 (PC) of the DHC OS
plan. Supersedes "the hexagon menu does not apply island rules yet" in the
2026-11-13 entry and the Wii U row of the platform table.

- **The original menus apply `_DHC.TXT`'s island rules** (PC, Android, 3DS
  hexagon menu, Wii U), through the same test as the terminal
  (`c2_core::dhc::{island_for, island_allows, island_forbids}`, by name and
  map stem, so a menu that lists items by name needs no catalog). An item
  the area's island does not issue is drawn dimmed, like one the account
  cannot pay for, and its pick is refused with "Not allowed on <area>" (PC)
  or "Not allowed on this island" (3DS, Wii U); a time of day it does not
  offer is not offered (unlit on the PC board, hidden on the 3DS and Wii U,
  refused on the phone pages). Items are dimmed, not hidden, so lists,
  hexagon grids and saves keep their order and indices.
- **Changing the area prunes** the picks the new island does not issue and
  moves the time to one it offers (day first), as the terminal does on
  arrival. Picks kept by "Remember last hunt", the Wii U's saved settings
  or a save edited by hand are pruned when loaded.
- **A forbidden hunt start is refused** in each original menu
  (`can_hunt` / `problem`), whatever put the picks there. An observer
  carries no weapons, so only their animals, gear and time count. A
  survival and the trophy room have no island.
- **Wii U gear names**: the island lists name gear as the PC menu does
  (Camouflage, Radar, Cover Scent, Double Ammo, Night vision, Flashlight);
  the Wii U matches its gear buttons to those names. The Wii U build's
  `settings.dhc` warning now says only the island rules apply there.
- **Recommend once, in the launcher.** A recipe with any advanced setting
  (`advanced_summary` non-empty) recommends the terminal once per instance,
  while it is off: in the review shown when such a recipe is imported, else
  in a prompt before the instance's first Play ("Turn on and play" / "Play
  as it is"). It is never switched on without that click. The game's own
  first launch is not used for it: `c2rs.cfg` is shared by every instance
  and the game has no notion of instances, while the launcher does
  (`Config::dhc_recommended`, by recipe path).
- **UI beeps are synthesized** (`c2_core::dhc::beep`, `no_std`): tick
  (focus moved by keys or pad; hovering is silent), select, back, refuse
  (every refusal, counted by `Terminal::refusals`, so a repeated one beeps
  again) and deploy. A sine with its third harmonic and 4 ms edges; no game
  file. The classification compares the terminal's public state around
  `act` (`Terminal::act_beep`), so `act` is unchanged. On PC the menu had
  no sound output: one is opened on the first beep and closed when a hunt
  starts. "DHC OS sounds" (on by default, `dhc_beeps`) turns them off; the
  GAME tab still fits without scrolling (layout test).
- **CRT layers are a shader pass** (`menu/terminal/crt.rs`,
  `shaders/crt.wgsl`) over the menu's sprites instead of sprite rows:
  scanlines (one canvas row in three, as before), a vignette and noise. The
  options row stays one switch ("DHC OS CRT effects", off by default);
  `dhc_crt_layers` in `c2rs.cfg` picks layers (1 scanlines, 2 vignette,
  4 noise; all by default). No new row: a per-layer choice is rare and the
  GAME tab is full.
- **Menu parity is a `c2-pc` command run by `c2-regress`**, not a hunt
  scenario: the comparison is of menus, which live in `c2-pc`, and a
  scenario file describes a hunt. `c2-pc menu-parity` plays nine cases
  through the terminal's actions and through the original menu's picks on
  one loaded menu and compares the hunts they start (map, time, targets,
  weapons, double ammo, lights, observer, hardcore, accessory bits), the
  last four with island rules made up for one area; both refusing counts as
  agreeing. It writes the hunter's save, so it takes `--data DIR` (a
  process-wide override of the data folder, `save::DATA_DIR`);
  `c2-regress menu-parity` runs it in a fresh run folder. The comparison
  runs with the terminal look on for both sides, because the original
  menu applies an instance's hardcore ruleset to every hunt only without
  the terminal (2026-11-15).

## 2026-11-17 — Bounded fleeing: a lockout before sight or smell starts another flight

- An animal that has fled and still sees or smells the hunter does not start
  another flight until its lockout has run out. The lockout is measured in
  calm time since the flight ended and is re-read from the hunter's movement
  on every tick the animal is calm, so it follows how he responds. On PC, Wii
  U and VR (`Lockout::Soft`), the lockout is:
  - **Running at the animal** (his velocity towards it over 500 units/s; a run
    is 700, a walk 300): none. A new flight starts at once.
  - **Walking at it, or beside it**, or moving slowly: 15 s.
  - **Standing still** (under 30 units/s): 25 s.
  - **Moving away** (over 150 units/s away from it): 45 s.
- On 3DS (`Lockout::Hard`), the lockout is 15 s whatever the hunter does
  (`flee::HARD_LOCK_MS`, the middle of the 10-20 s range, and the soft
  lockout's walking value). The 3DS sets it where it turns bounded fleeing on
  (`c2-3ds` hunt setup). A fixed wait needs no movement tracking and gives
  the 3DS a predictable wait; the two modes differ by a few multiplications
  per calm animal.
- Scope: sight and smell only. Shots and calls keep their own noise lockout
  (`retrigger_lockout`, 4 s by default), so they still alarm at once. The
  first flight of an animal is never held, and a predator chasing another
  animal (predation) is not held either.
- Cost: the hunter's movement is measured once a second for the whole herd
  (one subtraction), and the lockout is a few multiplications per calm animal
  that has fled. A held animal with awareness off skips its sight and smell
  test, which is the most expensive per-animal check, so the soft lockout is
  no heavier than before. With awareness on, the senses are still tested and
  feed awareness; only the alarm waits.
- Off by default and unchanged while bounded fleeing is off: no lockout is
  read, and no hunter movement is measured.
- Replaces the open question in the 2026-11-16 entry above.

## 2026-11-16 — Survival is a launcher switch (off by default); standalone survival on the last area

- **Off unless offered.** Survival is not in the original PC game; the menus now offer it only
  when the game says so. `_RULES.TXT` gains a `survival` line (`c2_formats::rules::Rules::survival`,
  off without it). The PC menu also takes `c2-pc play --offer-survival` (`--survival` is already the
  `c2-pc hunt` debug option), and `c2-cook --offer-survival` writes the line into a 3DS or Wii U
  pack, keeping the instance's other rules. With survival not offered, the mode list is empty, so
  the original menu's Survival button, the DHC OS terminal's `SURVIVAL` entry (PC and 3DS) and the
  Wii U title entry are all hidden.
- **The launcher's switch** is Settings > Game modes > Survival mode (`survival` in
  `launcher.toml`, off by default, for every instance). On, the launcher adds `--offer-survival`
  to Play, to Windows packages' saved arguments and to every `c2-cook` run (3DS and Wii U).
  Console packs must be rebuilt after changing it.
- **APK base: always on.** A game built from the mobile APK (`HUNTDAT/MOBILE`) offers survival
  whatever the switch says: the PC menu checks for the folder (this covers the Android app, which
  takes no arguments), `c2-cook` checks the game folder, and the launcher shows the switch locked
  on.
- **Which map and weapon.** `c2_core::game::survival_area`: Mount Ravan (`AREA5`) when the game
  has the stock animals (the test the menus already use to offer Classic: six or more stock
  identities), else the **last listed area**. `survival_weapon`: the shotgun (by model, then by
  name), else the **third listed weapon**, else the last. The menus used to refuse survival
  ("requires Mount Ravan / the shotgun"). A standalone's own `AREA5` (Genesis Redux, Fallen Kings,
  JPHL) is not Mount Ravan, so the stock-animal test, not the file name, decides. Deviation: a
  standalone that does keep the stock animals but replaces `AREA5` still plays on its `AREA5`, with
  a found arena (below).
- **The arena is fitted to the map** (`Arena::fitted`, in `Hunt::start_survival`, so every platform
  and `c2-cook --check` get it). The ravine is kept when the hunter's cell is standable and at
  least 8 cells of the spawn box are dry, free and reachable inside the survival's fence. Otherwise
  `Arena::find` tries hunter cells from the map's centre outwards (up to 64, on a 24-cell grid),
  and for each, spawn boxes of 17×17 cells at 48, 64 and 80 cells in 16 directions, keeping the box
  with the most reachable ground that also passes the fit test. No arena found: the ravine, as
  before. This was the cause of SURVIVAL-SPAWN: the ravine's coordinates are off the playable land
  on those games' maps, so no wave animal could be placed. `select_variant` was not involved (the
  roster already drops variant members).
- Checked with `c2-cook --check` on packs cooked with `--offer-survival`: vanilla (Mount Ravan, ravine
  kept), Genesis Redux 1.1 and 2.0 and Fallen Kings (AREA8), JPHL (AREA7): every mode's first wave
  comes. Without the flag the check reports "survival: not offered" and passes.
- **Waves route round objects.** On Genesis Redux 1.1 AREA8 Stegosaurus waves jittered among
  trees about 80 cells out (`c2-cook --check`: the nearest approach stayed at 83 cells). The flow
  field that guides wave animals knew water and slope but not objects, so its waypoints led
  through trees and rocks that the animals' own path probe refuses. `Fence::with_objects` (called
  once in `start_survival`) marks the cells `check_place_collision_p` rejects, and `Flow` treats
  them as walls. It is not applied in the arena search, which only needs reachability. After the
  change the same waves close to 17-45 cells within the check's 40 s window; heavy herbivores
  still wander more than the raptors in dense woods (their turning is slow), which is the species'
  own movement.

## 2026-11-16 — Launcher in the DHC OS look (Legacy kept); DHC OS on by default on 3DS; Wii U unchanged

- **Launcher look.** The launcher draws in the DHC OS terminal's palette, monospace text and
  square frames by default. Settings > Look > Legacy restores the earlier olive, rounded look.
  The choice is `look` in `launcher.toml`; a file without it gets DHC OS. The colours are read
  every frame from `theme::*()`, so the switch applies at once. The palette values are copied
  from `c2-pc/src/menu/terminal/palette.rs`, not shared: the launcher does not depend on `c2-pc`.
- **Warnings keep their colour under each look.** The "missing" marker (instance cards and the
  mission list) is `theme::warn()`: yellow in Legacy, the terminal's red under DHC OS, where red
  is also the terminal's colour for what is not available. Accents (labels, buttons, picks) map
  to the phosphor's bright green, so they no longer share yellow with warnings.
- **No scanlines or CRT effects in the launcher.** The terminal's CRT option stays in the game.
- **3DS: DHC OS is on by default** (`dhc_terminal` in the 3DS settings). A saved
  `dhc_terminal = 0` keeps the original menus; a settings file without the key gets the terminal.
- **Wii U: not changed.** The Wii U app (`wiiu-ver/perf-probe`, C) has no DHC OS terminal, so
  there is no switch to default. The port is DHC-OS phase 5 in TODO.md and waits on CEMU-01 and
  the Wii U memory budgets.
- **PC is unchanged**: the terminal stays off by default there, and the instance editor's Menu
  switch still writes the game's `dhc_terminal` key.

## 2026-11-15 — Hardcore hunt is its own DHC OS entry; Survival joins the menu; the knife is experimental

- **Off unless enabled.** `[settings.hunt] enabled` is off by default and set only from the
  launcher's Advanced page ("Offer hardcore hunts"). Nothing in a recipe turns it on by itself.
- **A separate slot.** The DHC OS main menu lists `HUNT SETUP`, then `HARDCORE HUNT` below it,
  so one install plays both. The entry exists only when the recipe's ruleset has a rule on.
  The regular setup never applies the ruleset (no barred gear, no firearm cap, no zones, no
  hesitation). `Loadout::hardcore` and `HuntSetup::hardcore` carry the choice, and
  `Hunt::start_hardcore` runs only when it is set. `--hardcore` does the same from the CLI.
- **The original menu has no second slot**, so with the DHC OS terminal off (or Classic menu) an
  enabled ruleset plays every hunt, as before. `Menu::hardcore_applies` is that one rule.
- **Survival** is a main-menu entry in DHC OS (`MainItem::Survival`, then one row per mode the
  platform offers: Classic where the roster has it, Modded, and Hardcore when its option is on).
  The terminal only hands back the mode (`Outcome::Survival(i)`); the PC starts it as the original
  menu's buttons do.
- **Knife: experimental, deferred.** The knife has no model or sounds and handles roughly. It is
  written to the rules file only when `experimental_knife = true` is set beside the `knife`
  section, whatever else (hardcore rules, Advanced Dinosaur Behavior) is on; the launcher shows
  it as its own marked checkbox, off by default. A `knife` section alone is ignored, and
  `validate` reports it. Recipes written before this change lose the knife until it is switched
  on. Completion is tracked under "Deferred" in [HARDCORE-HUNT.md](HARDCORE-HUNT.md).

Tests: `dhc::tests::{the_extra_entries_are_absent_unless_offered,
the_hardcore_hunt_has_its_own_limits_and_the_regular_one_none,
entering_the_hardcore_hunt_drops_picks_it_bars_and_trims_the_arms,
survival_lists_the_platforms_modes_and_hands_one_back}`,
`c2-mods` `hunt::tests::the_knife_needs_its_own_experimental_switch`,
`validate::tests::a_knife_without_its_experimental_switch_is_reported`.

## 2026-11-15 — Picked roamers are resolved once, in core

`c2-cook --check` reported "not a hunt target" for every picked roaming
add-on in four large dialect packs, and none for a menu animal. The 3DS
`Rules::hunt_with` gave a picked roamer its slot as `callNo` after
`spawn_picked_anywhere` had already written `menuSlot = -1` for it, so
`Hunt::is_target` took the menu-identity branch and returned false. The
authored `radar` flag was never consulted, which is why it made no
difference. PC was correct: it called `mee::pick_roamers`, which sets both
keys. Effects on the 3DS: the map showed the pick as an ordinary animal, and
a map rule's cap on picked animals (`apply_spawn_rules`) did not count it.
Scoring was unaffected: dialect kills are never halved for not being a
target (`trophies.rs`).

- `c2_core::mee::read_hunt` is now the single resolution step for a hunt
  with roamers (`read_picked_anywhere`, then `pick_roamers`). PC
  (`hunt_view/load.rs`) and 3DS (`rules.rs`) both call it. This implements
  the 2026-11-02 rule that selected roamers take their temporary menu slot
  in the resolved tables; no design change.
- On the 3DS a picked roamer now resolves as `Role::Slot(slot)`; unpicked
  roamers stay `Role::Roamer`. Budget, plan and check code already treat a
  roamer's slot bit in `targets` as picked, so no caller changed.
- Slot numbering is unchanged and platform-specific: the 3DS numbers
  roamers from `ROAM_SLOT0` (64) or past the menu's own slots, PC from its
  menu roster. Each platform passes its own `(character, slot)` pairs.
- `c2-cook --check` also places every pick at dusk and night (placement and
  target test only, no 60 s run), because time-bound overwrites can change a
  boss's entry, and reports why a survival brought no wave.
- Regression test: `mee::tests::a_picked_roamer_is_resolved_under_its_slot`
  (synthetic `_RES.TXT`).

## 2026-11-15 — 3DS pictures: larger cells and more pages, not larger textures

Dinosaur and weapon pictures looked too small in large modpacks. Measured:
the cooked textures are not the limit. A menu picture is 128 wide
(RGBA5551, 32 KiB) and a hexagon shows 85 x 74 texels of it; the biggest
cell drawn is 68 px across. In-hunt weapon pictures are 64 x 37 texels,
drawn at most 64 x 37 px. What shrank was the layout: past 40 animals the
grid drew 60 to a page at 30 px across, past 12 gear items 40 px, and six
carried weapons left 19 px pictures under a name line.

- Grid cells never go below radius 24 (48 px across); longer lists take more
  pages (`MIN_CELL_R`, the band tables in `3ds-ver/c2-3ds/src/menu.rs`,
  checked at compile time). Animals: 15 to a page at 64 px, then 28 at 48 px
  (was up to 60). Gear: 12 at 60 px, then 21 at 48 px (was 24 at 40 px).
- With more than four weapons carried, the hunt HUD drops the weapon name
  (as its comment intended) and gives the line to the picture: 35, 27 and
  17 px high for five, six and eight weapons (was 27, 19 and 9).
- `c2-cook` sizes are unchanged. Only the shown page's pictures are loaded,
  so fewer cells per page lowers menu memory (animals: 1.9 MiB peak to
  0.9 MiB). Larger cooked pictures would add memory without showing more
  detail at these sizes.

## 2026-11-13 — Hardcore hunt ruleset

An opt-in recipe section, `[settings.hunt]`, written as `hunt` lines in
`_RULES.TXT`; regular hunts and Hardcore survival are unchanged, and Play
Vanilla leaves it out. Each rule is independent. Implemented on PC; other
platforms skip the lines ([HARDCORE-HUNT.md](HARDCORE-HUNT.md)).

- **Zones**: the player picks the drop-off and pickup spots on a map before
  a hardcore hunt. They must be 48 cells apart (configurable).
- **Extraction**: the called ship takes 5 s to arrive and hovers 30 s; the
  player escapes by being in the zone at any time during the hover. The 30 s
  cooldown starts when the ship leaves.
- **Leaving by the exit prompt forfeits the hunt** (trophies and points
  discarded, as a death). It is reported as `Outcome::Died`, so no frontend
  needs a new case.
- **Knife**: knife kills give no points and no trophy. The knife is built
  in, not a `_RES.TXT` weapon, so saved weapon indices are unchanged.
- **Hesitation**: a carnivore circles the hunter; with the hunter's back
  turned (more than 90 degrees from his view direction) it lunges, or, if
  too big to lunge, makes its normal kill. **When its time is up it attacks
  anyway.** Which species hesitate, lunge or ignore the rule is set per
  species in the Advanced page; unlisted ones go by diet and size.
- **A lunge kills** like the normal attack; only the knife's dodge avoids it.
- **Second predator**: inside the encounter window it attacks at once if its
  menu price is above 300; otherwise it hesitates and attacks when the
  hunter's back is turned to it. "Price above 300 or back turned" is read as
  "or". On the original's prices only the T-Rex (500) is above 300.
- **No AI code is changed.** A circling animal's AI is given a waypoint on a
  circle round the hunter, the mechanism survival's waypoints already use;
  the dodge makes every animal's target a waypoint for 0.6 s. With no
  ruleset, the herd step and the random stream are as before.
- **Not `HuntOptions` or `HuntInput`**: the ruleset lives in `Hunt::hardcore`
  and is driven by methods (`start_hardcore`, `pick_zone`, `call_ship`,
  `dodge`), so the console frontends compile unchanged.
- **Placeholders**: drops and the knife have no model or sound (no game
  asset fits); PC draws them on the HUD.

## 2026-11-12 — Android app icon from the player's own APK

The Android package is always relabelled and signed by the launcher when the
Android SDK's tools are found, named or not (the shared app keeps the `c2rs`
name). The game's launcher icon (`HUNTDAT/MOBILE/ICON.PNG`, the largest
`ic_launcher.png` of the player's mobile APK) is compiled with `aapt2` and linked
into that APK as `@mipmap/ic_launcher`; the manifest refers to it only when the
icon exists. Before this, neither path carried an icon, and the renamed APK was
built from the manifest alone. The icon is game art, so it is made per player
and never committed; the engine's `build-apk.sh` output still has no icon.
Without the SDK, an unnamed instance keeps the engine APK as it is, and a named
one stops with the SDK message.

## 2026-11-12 — Older Modder's Edition rules, water animals, Ice Age regression runs

**Older Modder's Edition rules are read as today's (`c2_mods::legacy`).**
Games and add-on entries written before Modder's Edition 1.0.5 keep their
animals in `oldambients` / `mapambients` sections, name the AI with
`clone`, give each map ambient a spawn group of its own as
`spawninfo { spawnrate spawnmax spawnmin xmin ... }` with `packMin` /
`packMax` / `packDensity` beside it, and list idles as `idleAnim`. Neither
the current Modder's Edition nor our reader takes any of that, so those
animals were never placed: one such standalone placed 4 animals per map
instead of 124-151, and add-on sea animals with `clone = -4` did not spawn.
A layer in `c2_mods::vanilla` (before the default spawn tables) and the
loose add-on reader rewrite them: the sections join `characters` (appended,
so existing character indices and saved trophies keep their meaning),
`clone` becomes `ai` where no `ai` is given, an own `spawninfo` becomes a
`spawngroup` (bounds as its `region`, inside a `packgroup` when the animal
comes in packs), `idleAnim` becomes `fishIdleAnim` for fish and one
`idlegroup` (start 0.03125, end 0.5) for the others.

- **Negative `clone` numbers are inferred, not sourced.** No source or
  manual of those releases is at hand. The entries that use them are fish
  (-3: depths), a Mosasaurus kind (-4: depths and a jump) and brachiosaurs
  that kill (-5, -6), which is today's list from 30 on in order, so -n is
  read as AI 29 + n. -1 and -2 are unseen.
- **`clone` beside `ai` is ignored**, as the current engine does; in the
  older files seen the two are equal.
- **Not converted:** `corpseambients` (AI 6-9 are other animals now) is left
  out; a menu animal's `packMin` / `packMax` stay unused, since its spawn
  links come from the default tables.
- **More animals per map** on such games raises their memory and step cost
  on the consoles; the existing caps (`Herd::cap_placed`) still apply.

**An add-on laid out under `HUNTDAT` with its entry only in a readme is
read as a loose add-on.** Without a `_RES.TXT` or `mod.toml` of its own the
readme is the only thing saying what its models are; read as a folder mod,
its files were copied and the entry dropped.

**Water animals are only put down in water (deviation).** A killed animal of
a `moveForward` group is replaced where its kind can be
(`Characters_AddSecondaryOne`: fish by depth, waders in shallows), which
the port had checked as dry ground only, so fish and waders never came
back. Predation respawn and extra spawns from rules use the same check
(`Herd::spot_blocked`). Deviation: the engine's depth check passes a fish
whose entry has no `mindepth` / `maxdepth` (0 to 0) only on dry ground; ours
never places a fish where there is no water. A missing bound alone is 0, as
in the engine.

**An observer is left alone.** `AnimateFish` attacks only when
`!ObservMode`, and the Giant deer's charge likewise; both were missing, so
dangerous fish hunted and killed an observer. `HunterView::observer`
carries the mode to the AIs, and a kill of an observer is dropped whatever
reached him.

**Water animals on the radar (PC setting, off by default).** "Water animals
on radar" (`radar_water` in `c2rs.cfg`) shows fish and Mosasaurus kinds in
cyan when the radar is on. Not in the original, whose radar shows them only
when their entry says `radar = TRUE`. For finding them when testing.

**`c2-regress` runs a game as play prepares it.** It loaded the folder as
it was, so Carnivores: Ice Age ran Carnivores 2's AIs there and every Ice
Age finding measured the wrong thing. It now builds the same layers as
play (`c2_mods::vanilla`) into a temporary folder of links when any rules
are generated, for the headless run and the render pass; the original
engine still gets the user's folder. Consequences:

- Scenarios name Ice Age's animals by Ice Age's own AI numbers (as the
  original's menu does), which the rewritten rules replace. The layer
  records each as `sourceAi`, and `ai:N` matches that first.
- Recorded clips are the model's (`MeeInfo::anim_index`), not the dialect's
  reading-order phase, so they compare with the original's.
- **The original wins on the Diatryma's kill.** The Modder's Edition's Ice
  Age rules put the body 200 units off, unsynchronized; in `IceAge.exe` it
  lies on the killer. The rule is now `hunterSync` with no offset.
- Result (headless): Woolly rhinoceros 6/7, Yeti 12/7 and Diatryma 7/8, all
  on the killer, as measured in the original; run and death clips of the
  Mammoth, Smilodon, Bear and Woolly rhinoceros match it (1; 4, 5, 5, 5),
  and the Bear's death plays. The earlier "Ice Age kills differ from ours"
  finding (2026-11-08) was the raw-folder load, except the Diatryma.
- Every recorded Ice Age baseline, and the clip numbers in baselines of
  other dialect games, are superseded and need recording again.

## 2026-11-14 — Genesis software reference is the modernized MEE renderer

Comparisons against the shipped Genesis software renderer follow the
modernized MEE source (`SoftTerrain.cpp`, `SoftWater.cpp`), not the vanilla
`RenderSoft.cpp`: the executable has no `ctViewR1`, no 2-cell far ring and no
far terrain fade. Where the two sources disagree for Genesis, the modernized
one wins. A coverage model of its rules agrees with native captures to
0.04–0.23% of pixels.

Reviewed 2026-11-14:

- `software-radius` and `software-projection` remain opt-in diagnostic
  switches for native-parity testing. They reproduce software-renderer
  behaviour and are not enabled by default in the production renderer.
- Shoreline levelling is a candidate for normal rendering, subject to
  cross-game regression testing.
- The software ground/water triangle skip rules are not ported without a
  demonstrated requirement: with the shore levelled they change nothing in a
  depth-tested renderer.
- Per-vertex water levels are deferred until a map provides a test case.
- The modernized OpenGL renderer is kept as the visual reference for a
  "Modern MEE style" option.

Status: validated for the tested Genesis coverage cases; production adoption
pending regression testing. Outstanding validation: GPU regression coverage,
dawn/night captures, vanilla smoke tests, OpenGL initialization, wave
rendering, underwater alpha and object visibility. See
[software coverage rules](GENESIS-VIBRANCE.md).

## 2026-11-11 — Genesis color comparison requires matched scene rendering

Preserve authored colors while investigating the reported Genesis vibrance
difference. Fixed-camera native software/Rust controls validate differences
in sky projection/fade, distance fog and hardware-style object vertex lighting.
Flat neutral terrain light levels agree; disabling only diagnostic object
vertex lighting brings the sampled palm close to software brightness. Keep
that ablation confined to diagnostics: normal play currently follows hardware
lighting, which requires its own native reference before claiming parity.
Do not compensate with global color grading or relax pixel tolerances. See
[controlled evidence and remaining scope](GENESIS-VIBRANCE.md).

## 2026-11-08 — Original-engine driver: (0,0) cursor centring, weapon timings

The upward view in Genesis Redux's original-engine tour had two causes.
At the start, the fork calls `SetCursorPos(0,0)` once (its window has no
size yet) and then reads that back against its real centre: a one-off
mouse jump of half the screen, about 25 degrees up. The hook ignores a
centring on (0,0), which is never a real mouse-look centre; stock C2
runs are unchanged (they pass with the same results). The rest is the
weapons' recoil building up over eight shots, which is the game's own
behaviour. The script now waits for each weapon's draw, fire and
put-away lengths from its model (never less than the old fixed waits),
because the fork's bow ignores a click during its long draw.

## 2026-11-08 — Object indices are 16-bit; area side files

`Map::objects` is `Vec<u16>`: the `.MAP`'s 255 and 254 become `NO_OBJECT`
(0xFFFF) and `LANDING` (0xFFFE) at parse, and back at write; an index past
253 is written as no object. `AREAn.OBX` (u16 grid and object heights)
and `AREAn.RSX` (models after the `.RSC`'s) are applied by every loader
(`c2_formats::obx::apply`: `c2_core::load`, the PC area view, VR), so an
area without them loads exactly as before. Side files rather than a new
`.MAP` version keep the original engines and map editors working on the
same files. `c2-pc area-layers` joins copies of an area; identical models
are shared, since layers made by copying an area repeat its trees. The
3DS cooker still packs only the `.MAP` and `.RSC`. In the original-engine
tour of Genesis Redux, the view's upward tilt is still unexplained (see
REGRESSION.md).

## 2026-11-08 — Original-engine runs for Modder's Edition executables

A Modder's Edition fork's hunt (`v_soft.ren`) takes the stock command line,
so the Wine driver runs one: `din` is built from each character index's
menu slot (`c2_formats::mee::menu_slot`) instead of AI - 10. Its
`config.cfg` overrides the profile's resolution, so the game copy is pinned
to 800x600, exclusive fullscreen, software rendering and no frame limit.
The Wine prefix path is made absolute: a relative `--out` made `wineboot`
fail. The kill scenario still picks by AI only (it reads globals found in
the stock renderers).

## 2026-11-08 — No 128-entry character cap in the Modder's Edition dialect

The Modder's Edition engine holds at most 128 character entries
(`ChInfo[128]`, `DINOINFO_MAX`). A skin is its own entry there (its own
`.car`, weighted by `spawnratio`, made map-specific with `overwrite areaN`),
so a game with several common and rare skins per animal runs out of entries.
Ours reads the entries, spawn groups and overwrites into vectors, and hunt
targets are a 512-bit set. A c2-core test places 200 entries, the last of
them only on area 2 through `overwrite area2`. The menu, trophy room and
draw path have not yet been checked with that many entries on real data.

## 2026-11-08 — Android manifest version follows the workspace; clippy on all features

- **Manifest version.** `android-ver/AndroidManifest.xml` had stayed at 0.4.3
  (versionCode 403) through 0.5.0 and 0.5.1; the launcher's renamed APKs copy it
  and change only the package and label. It now says 0.5.1 / 501, and a
  c2-launcher test fails when `versionName` differs from the workspace version
  or `versionCode` differs from major\*10000 + minor\*100 + patch. Generating
  the version at build time was not done: `build-apk.sh` and the launcher both
  read the file as it is, and a failing test is enough to catch the miss.
- **Clippy with `--all-features`.** CI linted default features only, so code
  behind `hunt-diagnostics` and the `portable-load` host tests was never linted.
  A second clippy step runs with all features. The Wii U sources those tests
  include by `#[path]` are lint-exempted per module, as before, rather than
  edited: they build in their own workspace and toolchain.

## 2026-11-08 — Kill runs in the original engines; Ice Age kills differ from ours
- **The hook reads and writes the original's globals for kill runs.** The
  original places hunt animals 40 or more cells from the hunter, and a
  kill can't be told from pictures. So `c2-regress` finds `MyHealth`,
  `Characters`, `ChCount`, `PlayerX/Y/Z` and `CameraAlpha` by signature
  in the shipped renderer (`src/original/addrs.rs`). `kill.c` releases
  the killer as our kill script does, notices the death and logs the
  poses. Nothing on disk is changed. The tour still reads no memory.
- **Screenshots from the presented frame.** The hook keeps a copy of the
  software renderer's per-frame `BitBlt` and saves that. Screen captures
  were black whenever the monitor slept, so tour runs failed for reasons
  outside the game.
- **Finding: Ice Age's kills are synchronized, and ours are not.** In the
  original Ice Age, `AddDeadBody` gives the body the killer's position,
  heading and scale, and the hunter clip `AI - 7`. The killer plays a
  kill clip of its own: Woolly rhinoceros body 6, killer 7; Yeti 12, 7;
  Diatryma 7, 8, and it stays rather than running on. Our engine plays
  Carnivores 2's kill for them (body clip 0, killer clip 6, the body 150
  units off; the Diatryma gores and runs). The original wins: Ice Age's
  kill path needs porting. The kill-animation checks pass on both, so
  `kill_parity` in the comparison is where this shows. Carnivores 2's T-Rex
  and Allosaurus kills match the original's clip for clip.

## 2026-11-08 — Kill-animation regression scenario
- **A second script, not a second runner.** `kill_animations.toml` sets
  `script = "kills"`; the same `Director`, `Hold`, headless runner, render
  pass, recordings and comparison run it. Kill steps and checks are in
  `c2_core::scenario::kills`.
- **One hunt, every kill.** Each animal is released toward the pinned
  hunter, and after its kill the hunter is revived (`Arrange::Revive`: body
  removed, death camera ended, health restored, killer calmed and pinned
  again). One run per game, with one baseline and one PDF per game.
  Reviving is test-only and never reachable from play.
- **Killers are released, not scripted.** The released animal is set
  hunting, as `c2-pc --die` does, and its own AI makes the kill. This
  covers each AI's real strike path (T-Rex grab, eat, gore, Modder's
  Edition kill types) at the cost of waiting up to 15 s for a T-Rex to
  sniff and roar first.
- **"Body with the killer"** allows a body that stays where it fell. Our
  goring killers (the Chasmosaurus AI, which vanilla Ice Age's Diatryma
  uses) strike and run on. The check fails only when the body moves away
  from both its killer and the spot where it fell.
- **Species by model** (`model:FILE`) for add-on and standalone packs,
  whose character indices change with their mod lists.
- **Weapons**: the kill script fires nothing, so metrics record
  `weapons_to_fire` (0) and the comparison uses it. Older recordings
  without the field fall back to the registry size.

## 2026-11-07 — Game tab overlays only for Carnivores 2 instances; v0.5.1

An instance with no overlays of its own took the old Game tab's overlays when
its game was the Game tab's game or it combined standalones
(`Launcher::recipe_game_with_overlays`). Those overlays are Carnivores 2
releases shipped as changed files (the Modder's Edition). Over a standalone
base, their `_RES.TXT` won and the game ran Carnivores 2's roster with the
standalone's menu pictures. The editor, the recipe page's "use" and Play all
resolve the game through that function, and the first two save the result
into the instance, so the overlays became part of it.

Now only recipes on the `c2-vanilla` base, or with no base named, take the
Game tab's overlays. On any other base, overlays identical to the Game tab's
are treated as copies saved by earlier versions and dropped; any other
overlay is kept as the instance's own. A later change to the Game tab's
overlays would leave an old copy in place; the editor's Base game page lists
it under "Unpinned overlays" with a remove button.

v0.5.1 is a patch release: one fix, no features.

## 2026-11-07 — Regression scenarios as the check for fixes and optimizations; v0.5.0

Changes to gameplay, AI, rendering, loading or performance are validated with
the regression scenario against a baseline from the base commit
(`docs/REGRESSION.md`, "Validating a change"). An optimization or refactor
must leave every checkpoint state hash unchanged; a fix that changes them
lists which and why. `c2-regress compare` does not compare those hashes (an
animal that moves but stays alive passes), so the check is a documented
manual `diff` of `metrics.json` checkpoints for now. The pull request template
asks for these results.

The README's Windows install, PC command line, 3DS settings and build, `.cia`
and Wii U build sections were dropped with the launcher rewrite while seven
links still pointed at them. They are restored, updated for instances and
**Build > Platform**.

The release after v0.4.3 is v0.5.0, not v0.4.4: it adds features (regression
scenarios, instance rules, predation, the Android build), not only fixes.

## 2026-11-03 — Split survival configuration, navigation and wave updates

The 996-line `game/survival.rs` combines mode configuration and species
selection, terrain navigation, wave progression and animal placement. Keep it
as a 29-line facade and extract four private modules under `game/survival/`:
`options` (rosters, mobile/MEE waves and species predicates), `navigation`
(spawn-box fences, flow fields and their existing synthetic tests), `runtime`
(survival state, setup and wave lifecycle), and `spawning` (placement and animal
initialization). Each implementation file stays below 400 lines.

Keep the public `game` re-exports stable. Navigation types and shared helpers
are visible only within survival; `survival_step` remains accessible within
`game` for tick scheduling. Preserve random draws, fallback order, rest timing,
health/ammo behavior, navigation thresholds and feature attributes. Source
comparison confirms all 36 original function bodies match after whitespace
normalization; no gameplay logic or new dependency is introduced.

Validation: workspace Clippy with all targets and warnings denied, formatting,
all-features core rustdoc, the minimal `portable-hunt` build, and all 14 survival
regressions under `no_std` (`portable-load,hunt-diagnostics`) pass. The full
all-features core suite also passes. Asset-dependent integration cases may
return early without local game paths; ignored timing/stress cases and console
hardware remain outside this validation. The existing `sound.rs` unused
`FloatMath` warning is still present in the no_std unit-test harness.

## 2026-11-03 — Split hunt orchestration by responsibility

The 4,596-line `c2-core/src/game.rs` contained weapon definitions and ammo,
frontend events, options/input, hunt state, tick scheduling, firing and bullets,
animal detection, death cameras, audio, view helpers, trophies and exit handling,
plus 1,458 lines of tests. It already delegated chambering, survival and teleporting
to `game/` modules; extend that layout rather than impose menu/entity systems
that this file does not contain.

Keep `game.rs` as a thin facade with private submodules and public re-exports.
Existing `c2_core::game::{Hunt, Weapons, GameEvent, ...}` paths, including
`game::weapon_anim`, remain available to PC, VR and console callers. Split
`impl Hunt` by concern; shared state stays in `state.rs`. Helpers and fields
needed by sibling modules use `pub(super)`, limiting access to `game` rather
than the whole crate. Dependencies are imported explicitly. Tick order,
random-number consumption, gameplay bodies and feature attributes are preserved;
no event-channel or trait-object layer is needed for this mechanical extraction.

| Modules | Responsibility |
|---|---|
| `state`, `options`, `events`, `session` | Hunt ownership/initialization, inputs/tuning, frontend events, pause/exit |
| `weapon_info`, `mee_weapon`, `weapons`, `weapon_actions` | Weapon data, dialect keys, ammo/poses, input and animations |
| `update`, `combat`, `wildlife` | Tick order, shooting/projectiles, hearing/detection and species identity |
| `death`, `audio`, `view`, `trophies` | Death camera, ambience/calls, view queries/map image, scoring/collection/room |
| `tests/*` | The existing hunt regressions by behavior, with shared synthetic fixtures |

New implementation and test files are below 400 lines; `game.rs` is 43 lines.
The pre-existing `survival.rs` implementation is left intact except for explicit
imports; splitting its navigation and wave logic is a separate follow-up.

Feature-matrix validation also exposed stale test fixtures: add the existing
`DinoInfo::runs_as` and overlay `View::masked` fields with their neutral values,
remove an unused integration-test import, and import `alloc` macros/string types
in area/record tests so the no_std library test harness compiles.

Validation: the default-feature workspace Clippy check with all targets and
warnings denied, workspace formatting, core rustdoc, and both core suites
(all features; no defaults with `portable-load,hunt-diagnostics`) pass. Each
suite reports 97 unit tests and 31 integration cases passing, with five ignored.
Source comparison checked all
117 original functions and 17 type/module declarations after normalizing
whitespace and internal visibility. The minimal `portable-hunt` build and
`portable-load,hunt-diagnostics` no_std build also compile. Asset-dependent
integration cases require local environment variables and may return early;
the five ignored tests are stress/timing checks. Console hardware was not re-tested.
All-features Clippy still encounters the existing `prof.rs` diagnostic callback
`type_complexity` warning; no_std unit tests expose an existing unused
`FloatMath` import in `sound.rs` when the std test harness supplies float methods.

## 2026-11-02 — Public roadmap and versioned releases

`docs/ROADMAP.md` is now the canonical public roadmap, linked from the README
and development guide. It supersedes the earlier decision to keep the roadmap
only in an ignored local TODO file. Local investigation notes remain local.

The first tagged source milestone is v0.1.0. Both Rust workspaces and the shared
path-package entries in all lockfiles use 0.1.0 without dependency upgrades.
Every release gets an annotated tag, published notes and a minimal changelog;
`docs/RELEASING.md` records the gate. Build/unit-test evidence is distinguished
from interactive gameplay and hardware testing, especially for Windows, consoles
and VR. No game or mod assets are included in the release.

Newest first. Each entry: what, why, and what it affects.

## 2026-11-02 — Windows instance packaging and optional console UI

The full launcher packages saved instances for Windows using the current host merger
and a supplied x64 PE executable, matching the console builders' prebuilt-binary
workflow. Windows CI builds/tests native MSVC binaries and uploads asset-free engine
artifacts, with a static C runtime. Native gameplay remains unverified until tested
on Windows; Linux checks are not a claim of Windows runtime support.

Exports copy merged files (including dereferencing file symlinks), runtime overrides
and menu art into a staged portable directory. Only marked generated packages can
be replaced, after copying succeeds. No-argument executable startup uses its adjacent
portable config; explicit CLI arguments preserve the caller's working directory.
Per-instance output preferences remain local, outside shareable recipes.

3DS and Wii U visibility settings independently gate tabs, instance build actions
and tool diagnostics in the full launcher. Dedicated builders retain their controls.

## 2026-11-02 — Runtime borrowing and hunter merge review

Weapon fire eligibility borrows dialect settings instead of cloning them on each
trigger-held update. PC HUD notifications borrow existing message text instead of
allocating a copy every frame. Ownership copies needed across mutable shot/hit
processing remain explicit; no shared ownership or new dependencies were added.

Hunter merging rolls back appended animations, sounds and sound mappings when
an add-on exceeds the animation limit. A rejected add-on must not consume slots
or alter subsequent merges. Rollback truncates append-only buffers and restores
the small mapping table rather than cloning the base model. Sound mapping lookup
is bounds checked. A synthetic regression checks byte-for-byte preservation and
successful merging of the next compatible add-on. These are structural allocation
improvements; no frame-time improvement has been measured.

## 2026-11-02 — Follow-up mixed-pack playtest

Resolved hunt tables now record menu identity for every character, including
unslotted roamers. An authored radar flag cannot make a different animal a
selected target. This distinguishes selected targets from blue roaming blips.
A missing `eatAnim` has no eating phase instead of aliasing the first logical
animation; imported Diatryma therefore moves while running. Survival navigation
waypoints cannot trigger predator attack jumps, just as they cannot kill the hunter.

Loose add-ons with incompatible hunter meshes keep a separate, namespaced model
and AI-0 hunter entry, linked with `hunterFile`, as standalone games already do.
This preserves Saurophaganax's supplied 1003-vertex body and local kill indices.
Map selection uses the actual map count instead of the old 32-item bitmask limit.

At the owner's request, crouching suppresses weapon sway in both shot direction
and rendering on all three platforms. The PC mobile-style map no longer draws a
touch teleport button; its keyboard instructions use a small ordinary HUD label.

## 2026-11-02 — Console rebuilds from saved instances

The PC launcher's Wii U tab is always visible. Instances expose explicit PC,
3DS and Wii U actions; console actions resolve the recipe's downloads before
opening the builder. Output folders, packaging and artwork are stored per recipe
path in local launcher settings, keeping machine-specific paths out of shared
recipes. Resolved base folders and overlays are remembered with the instance.

Both console builders use the same recipe-input preparation. Combined recipes
always run `c2-pc recipe build` before cooking instead of reusing a stale merged
folder or falling back to unrelated global add-ons. Wii U artwork preparation
runs after that merge. Builds use the currently installed cooker and console
binary; rebuilding the toolchains remains a separate development step.

Validation: launcher regression tests cover recipe arguments (including spaces,
overlays and explicit mod bindings), combined-game preparation and per-instance
settings persistence. Console hardware validation remains separate.

## 2026-11-02 — Mixed-pack spawning and APK play-test fixes

Global MEE spawn/pack tables now load before characters, regardless of section
order. Previously a trailing global table discarded inline groups and reused
their indices for unrelated populations (Manospondylus replacing selected
Indoraptor, among others). Each group's failed-placement budget is independent;
an impossible region cannot prevent later target groups from being placed.

Selected animals retain their authored selected spawns when active on this map.
Otherwise they join an explicit whole-map target group, sized like the default
MEE hunt (at least one place per selected animal), instead of inferring the
largest resident group. Passive roaming spawns remain. Selected animals always
receive radar visibility. This implements the owner's cross-map hunting rule;
it deliberately overrides source mods' map restrictions for selected targets.
PC hunt-start logs now include selected species, model, slot and placed count.

The permissive script reader recovers at recognized top-level section headers
when a preceding section lacks a closing brace, and emits a warning. The local
Dangergrounds script's unbalanced pack table had swallowed its weapons and
characters; recovery restores 58 animals, its hunter and nine weapons. Nested
conditional blocks still parse normally. Standalone imports also use the same
engine compatibility layers as individually launched games.

`hunterCarryAnim` is preserved at runtime, and synchronized carried bodies
switch to it when the killer leaves its eating phase, following MEE's
`AnimateHuntDead` carry behavior. This fixes the repeated kill clip while
Manospondylus walks away.

Survival's route field rejects locally steep terrain using movement's slope
probes, disallows diagonal corner cutting, and only skips waypoints across
traversable segments. Spawn retries may relax height preference, but never
reachability; a failed spawn box falls back to reachable ring placement instead
of an unchecked final position. These address confirmed routing weaknesses;
full live play remains necessary to assess all terrain/AI combinations.

APK conversion excludes the unused free-to-play shop sprite config: its stale
Ice Age GUI_03 extent incorrectly halved sprite scaling. Dino button sprites
are remapped from original character IDs into the converted roster's order.
The PC More screen now uses the displayed board for both click detection and
hover highlighting.

Nibelungen uses `use_second_lod` with an empty primary terrain grid. Conversion
now reads its 512-square tile/rotation grids, subdivides each tile into four PC
cell textures, and preserves the original atlas indices for water. Other maps
retain their primary grids. Synthetic tests cover all four rotations and
preservation of non-texture flags.

Validation includes focused regressions for the above, workspace tests, strict
Clippy, portable-core compilation, and PC release builds. Local placement
probes checked the reported targets across the combined pack's 36 maps (216
species/map combinations, none missing), plus 15 each in MEE-addons and
C2+APK-addons. These probes use real maps, scripts and model-file existence,
with synthetic animation durations; they do not claim animation/gameplay parity.
Offscreen images confirm Nibelungen's terrain, all Ice Age portraits/indicators,
and More -> Options/Credits. Game assets and probe outputs remain untracked.

## 2026-11-02 — Standalone engine layouts, death cameras and desktop APK HUD

The original Triassic release is an Ice Age-layout executable with a T-Rex
at AI 19, despite using dinosaur names and files. Its Megalosaurus (AI 18)
has the bear's eight clips; its AI 2 is a flyer, not the C2 ground ambient.
A compatibility layer recognizes the joint Lystrosaurus/Peteinosaurus/
Megalosaurus/Gojirasaurus roster and original AI numbers, and skips already
scripted MEE games. It reuses our Ice Age rules through AI 18, adds the
Gojirasaurus T-Rex mapping, hunter clip 12 and camera settings, and preserves
model files, prices and menu order. These layouts were checked against the
locally supplied models; the Gojirasaurus settings match the local MEE
edition. This is an explicit compatibility approximation of the patched
executable, not a claim of exact parity with that unavailable engine source.
Hash verification reads base files before compatibility layers so our own
rewrites do not make a correctly pinned game appear modified.

Dialect loading appends a `hunterinfo` body only when `characters` has no
AI 0, retaining all animal indices. JPHL previously fell back to character
zero (Parasaurolophus) when the hunter died. A death type without `sleepAnim`
now disables sleeping: phase zero cannot stand in for an absent clip. This
intentionally tolerates incomplete older scripts instead of reproducing the
zero-initialized reference engine's running/dead phase alias.

The death camera restores MEE's minimum height at the watched demo point.
Additional framing changes requested after gameplay testing: scripted camera
distance/height grow with animals larger than scale 1; the view yaw faces the
actual watched position while the orbit position eases into place; movement
speed accounts for the orbit radius, since a fixed step cannot catch a large
circle moving at radius/1224 units per millisecond. Regression tests cover
view direction, height, settled radius and scale. Local offscreen rendering
confirmed the JPHL hunter model/clip and Gojirasaurus clip 12. Triassic's
supplied hunter clip 12 itself stays near ground level throughout its 38
frames; synchronization cannot turn it into a carried-body animation.

The reported Dinosaur Hunter session used an unmatched base plus a desktop
MEE overlay (also evidenced by Ice Age save storage and snow in its log).
APK recipe builds now require the recorded APK identity. The recipe page can
find the matching converted base, includes the launcher's `apk-base` folder
in its search, and refuses readiness for a mismatched APK. APK recipes do
not inherit unrelated Game-tab overlays. Explicit recipe overlays remain
supported. A local Dinosaur Hunter APK conversion and recipe build passed;
an Ice Age APK base was rejected before materializing the wrong pack.

On PC, the APK hunt HUD retains a smaller upper-left map compass and a
numeric ammunition count, removing the persistent weapon, binocular and
call touch icons and their backgrounds. When an APK binocular mask is
available, it replaces the PC frame; missing masks retain the PC fallback.
Offscreen images verified the normal HUD and single binocular overlay.
JPHL's reported jitter on nonfatal shots still needs a live reproduction;
we have not changed its reference-engine damage reaction speculatively.

## 2026-11-02 — Reusable animation poses and direct upload staging

The shared core adds `dino::pose::pose_into` and `model::pose_car_into`.
Callers own the output vector and receive a slice borrowing it; subsequent
poses reuse its capacity. Invalid clips clear previous output and return
`None`. Existing APIs that return owned vectors remain available, including
for console backends and collision tracing. Character interpolation and
transforms come from one private iterator used by both output forms.

PC animal rendering keeps one position scratch vector for all successive
animal and pickup-ship poses, rather than one retained vector per character.
`GpuModel::set_pose` expands face vertices directly into
`Queue::write_buffer_with` staging. The write-only view is dropped at the end
of each upload, so the shared position buffer can immediately be reused.
The destination receives byte copies through wgpu's `WriteOnly` API; no
alignment assumption or unsafe cast is needed. This removes our temporary
expanded-vertex vector and its copy into staging. wgpu still allocates its
own staging memory; this is not an allocation-free renderer.

Before refactoring, synthetic known-position tests established interpolation,
phase mapping, morphing, scale and rotation behavior. A temporary differential
audit matched the committed implementation exactly across 756 combinations
of phase mappings, previous/current phases, times and morph durations. Retained
tests cover known positions, front/tail bends, invalid clips, buffer reuse,
frame wrapping and zero playback rate. Upload tests verify face order, UVs,
lights and missing-vertex defaults using an unaligned byte destination, and
an opt-in GPU test successfully reads back the expected bytes:

```sh
cd pc-ver
cargo test -p c2-pc staged_pose_reaches_gpu -- --ignored
cargo run --release -p c2-core --example pose_bench
```

The synthetic CPU benchmark alternates allocating/reused paths after warmup
and reports five-run medians for 5,000 poses. One local release run measured
7.26/7.16 ms at 64 vertices, 58.31/56.54 ms at 512, and 226.54/226.38 ms at
2,048. Buffer reuse alone is approximately equal to slightly faster in this
workload. These are CPU-only timings, not GPU upload timings or frame rates.
PC gameplay and console hardware still need separate validation. Drawing
batches and per-tick event vectors remain profiling candidates.

Validation: workspace tests, all-targets workspace Clippy with warnings denied,
formatting, the core's no_std `portable-load` check, and PC/launcher release
builds pass. The GPU test is ignored by default so CPU-only environments can
run the suite; it was also run explicitly and passed during this follow-up.

## 2026-11-02 — Allocation and ownership review

Reviewed the hunt tick, particle updates, PC animal rendering and menu setup,
and merged-pack roster binding. Keep the existing data layout and safe Rust;
these improvements need no new dependencies or shared mutable ownership.

- Particle landings borrow the ring and burst buffers separately, appending
  rings directly. This removes the temporary landing vector and the repeated
  height query. New rings still age in the same tick and preserve their order.
- Trophy-room collision obstacles and the renderer's CPU instance staging
  buffer retain their allocation between updates (`clear` plus `extend`).
  Contents are rebuilt each time, including after animal removal.
- Menu filtering copies the small, fixed-size `Bits` value before clearing
  hidden selections; it no longer allocates a vector to end an iterator borrow.
- Pack roster binding indexes normalized menu names once. The first duplicate
  still owns the slot, preserving the old linear search's behavior.
- The PC menu's spawn-location helper now uses the common `menu_slot` resolver
  instead of `callNo`, so location hints follow combined-pack selection identity.

A release-mode host microbenchmark of a set-bit-only iterator showed a large
gain for sparse selections but a regression with all 512 slots selected. Keep
the current iterator until representative workload profiling justifies a
tradeoff. No frame-rate improvement is claimed from these local changes.

Further performance work should measure per-animal pose generation and upload
(`dino::pose::pose`, `GpuModel::set_pose`) and the temporary drawing batches in
`Dinos::draw`. These still allocate during rendering. Reusing pose storage
would affect shared APIs and needs animation equivalence tests and PC/console
measurements. Likewise, the hunt tick's temporary event vectors are candidates
only if allocation profiles show material cost; persistent scratch buffers
would add state and borrowing complexity. This review does not certify all
platform backends or establish that the engine has no remaining bottlenecks.

Validation: workspace tests pass with one existing ignored test; all-targets
workspace Clippy with warnings denied, formatting, the core's no_std
`portable-load` check, and PC/launcher release builds pass. Synthetic regressions
cover same-tick ring aging and menu-slot-based spawn hints. GPU rendering and
console hardware have not been exercised in this review.

## 2026-11-02 — Mixed-pack selection slots, survival waypoints and synchronized kills

**A menu slot belongs to a menu entry, independently of character order or AI.**
Pack builds preserve a separate `_MENU.TXT` even when the base used `_RES.TXT`
for its menu. Replacements update the entry in its existing slot; roaming
add-ons do not consume numbered menu pictures or prices. Combined characters
record `menuSlot` (our key), with -1 for an unslotted loose add-on. A source
game's `callNo` can name somebody else's menu slot in the combined pack, so it
cannot establish that add-on's selection identity. Selected roamers receive
their temporary menu slot in the resolved hunt tables. Original-engine
characters in a mixed pack record `nativeAI = TRUE` and keep their fixed
animation layout and original AI; adding Android animals must not reinterpret
the base animals as MEE animations. Mobile imports drop these inherited keys.

Numbered call files can establish an add-on's donor slot when it supplies no
menu picture. Art references and nested call numbers follow a moved slot;
file renames are applied together so one destination cannot be renamed again.
PC menus suppress repeated animal names without compacting slot numbers, clear
hidden selections when the huntable filter changes, and render missing animal
pictures from the resolved model. Existing materialized packs need rebuilding
for the new selection metadata and preserved menu list.

**Survival pathfinding waypoints cannot kill.** While a wave animal's AI is
steered toward a waypoint in place of the player, its contact attack cannot
start an eating animation or emit a hunter kill. This applies to stock and
MEE AIs. The normal attack resumes when pathfinding returns to the player.

**`hunterSync` is implemented.** The reference MEE
`Game/CharacterAnimation/AnimateHuntDead.cpp` synchronizes the body to the
killer during the configured eating phase (or while carrying a corpse),
including position, heading, pitch, roll, scale and animation time. This is
active even though the corresponding block in `AddDeadBody` is commented out.
Ignoring it left the Diabloceratops hunter clip displaced beside the animal.
The death state now retains the killer index, corrected when characters are
removed, and applies that synchronization after animation each tick.

## 2026-11-02 — Recipes edited in the launcher; a loose add-on's `_RES` entry over its menu lines; animals without models left out

**Edit and Clone (owner: "an edit option in the gui and also a clone option").** The Instances list has
Edit and Clone... beside Play/Open. The editor changes what a recipe's own fields hold (name, id,
version, base profile, each entry's credit and download page, how standalones' ambients are combined),
removes entries (with their load-order line and the resolutions they win), moves add-ons in the load
order (the `mods` list kept in the same order), and adds an entry from a folder, pinned off the UI
thread as "Save as instance" pins (`pin_game`, or `load_mod` + `new_recipe` against the recipe's game).
Clone is a save-as: id and name from the new file name, the folders given for the original remembered
for the copy, then opened in the editor. A recipe with patches must stay in its folder (they are found
beside it). The file is written by `Recipe::to_toml`, so only the comment block that opens the file is
kept (that is where every repository recipe has its instructions); a test checks every repository recipe
writes out unchanged. (Superseded 2026-11-13: saving keeps every comment; see "Saving keeps comments".) `[settings]` are not edited here: "Save as instance" takes them from the other tabs.

**A `_RES` entry wins over a `_MENU.TXT` one of the same name.** ARK Yutyrannus, Giganotosaurus 1.0.4
and Carcharodontosaurus V1 ship their `_MENU.TXT` lines (`MENU.txt`, `MENU_ ENTRY.txt`, `MENURES.txt`)
beside the `_RES` entry; the first text read gave the entry, which then had no model and took the
T-Rex's animation keys. Of two blocks with one name, the one with `file` is taken.

**An animal whose model is nowhere is left out.** Tany is made for Carnivores Cordelia: its `_RES.TXT`
is that game's whole file. TROPHY-MOSA's readme entries name another setup's models. Such an entry
(its `file`, or one an `overwrite` gives it, in neither the game nor the add-on, after the near-name
match) would be an animal with no model; it is left out, with a note. The hunter's entry is exempt (its
model is merged, not placed).

**Blank descriptions.** Genesis Redux ships `DINOn.TXM/TXU` with blank lines only. The menus make a
missing or blank description from the `_MENU.TXT` entry: name, then length (m / ft) and weight
(t / lbs) when the entry gives `length` and `mass`.

## 2026-11-02 — Death camera distance; one hunter model; one menu slot per animal

**Death camera.** The original circles every killer at 824 (1424 over a
T-Rex carrying the body). The Modder's Edition replaces this with values
from the killer's entry: `CamBaseLand`/`CamBaseWater` and
`CamYLand`/`CamYWater`, defaulting to 824 and 256, with the water pair used
when the killer stood deeper than its `waterLevel`. We now read and use
them. For killers that give none, we go further than both engines: the
camera stands back by the model's reach times its scale ×1.4, and lifts by
0.6 of it. The factor keeps the original's animals at the original's numbers
(the C2 T-Rex reaches about 1000, so 1401 is under 1424), so only bigger
add-ons move the camera. Without this, a big add-on fills the screen and
hides the body.

**Hunter entries in add-ons.** Some add-ons' `_RES` text includes their own
Hunter entry, naming the hunter model they ship
(`hunter1_gigano_mee.car`), as their readme says to "replace the hunter".
We merge that model's kill animations into the base hunter model rather than
copying it, so the entry keeps the base's `file`. Otherwise the last such
add-on names a model that isn't there, and the hunter's body is never drawn.

**Menu slots.** A menu slot is given only to an entry the menu lists
(`ai >= 10`). A second add-on of the same animal takes the first one's slot:
the merge keeps one entry, the later, in the first's place. Before this, both
cases took a number, and every later animal showed the next one's picture and
text. An add-on with a copy per game (`CARNIVORES (MEE 1.1.1)`,
`ICE AGE (MEE 1.1.1)`) has only the base game's copy read.

## 2026-11-02 — A folder checked for a recipe entry is also read from above its wrapper folders

Recipes pinned from an unpacked download list a standalone's files with the
download's folders in front (`bilewaters here/HUNTDAT/...`,
`Carnivores Enchanted (0.1.3)/Game/HUNTDAT/...`), but the launcher remembers
the game folder itself, so checking that folder found nothing. `check_folder`
now also reads the folder from k levels up, where k is the most of its last
folder names that any listed path starts with (a download can hold several
games, so not every path has to share the prefix). The entry's root is still
the folder as found. The search (`locate`) already had this view, through
the download folder.

APK imports (`c2-pc mobile`) are pinned by hash like any mod, so a recipe
pinned before an importer change no longer matches a fresh import. Such
recipes are re-pinned; the committed ones already match today's importer.

The same view applies to `--mods ID=FOLDER`, which is how the launcher passes
remembered folders to `play` and the builds. A recipe whose base the recipe
page found away from the Game tab (its own `game`) used to lose the Game
tab's overlays. When it combines standalones and lists no `[[overlays]]`, it
now keeps them, since combining needs the Modder's Edition and the page only
looks for the base game. Recipes with a standalone game as their base (no
standalones to combine) still play that game alone.

## 2026-11-01 — Fixes from the owner's play test: phone ground, phone calls, points, memory, forests, survival ways

- **Phone areas' ground tiles are transposed**: the APKs' terrain atlas keeps
  each tile with x and y swapped from the PC's. Checked on every patterned tile
  of both APKs' first areas against the PC games' own (the maps are the same
  cell for cell, rotations too): 62 of 62 (Ice Age) and 57 of 57 (Dinosaur
  Hunter) match only transposed. Untransposed, the edge tiles between snow and
  ice pointed the wrong way: white squares along the edges (3DS, Wii U, PC).
  `mobile_area::tiles` transposes. Games built from an APK need rebuilding.
- **Ice Age APK calls**: its call sets go by character index too, but its
  huntables are #116-#130 (the Dinosaur Hunter's start at #16): `call1`-`call9`
  are the PC Ice Age's own (same lengths, within hundredths of a second) for
  #116-#124 in its AI order. Every Ice Age animal now has a call (and so a call
  button on the consoles).
- **A new hunter's points**: a save under a new hunter's points is lifted to
  them (was: only under the cheapest hunt, which is 0 where some area, animal and
  weapon cost nothing, as in the all-in-one: a hunter at 0 stayed at 0). Points
  are needed, not spent, and kills only add, so a lower score is a save made
  under a lower start. PC and 3DS. The all-in-one recipe starts at 200
  (`[settings.balance] start`). 3DS Settings "Test": unlimited points for
  testing, the save's score untouched.
- **Long ambient loops** (3DS): an area's ambient loop is cut to 45 s by the
  cooker, its first half second cross-faded from what followed the cut. Fallen
  Kings loops ~5 minutes of music (13 MiB) on four areas, so no hunt there fit
  the 22 MiB of video memory ("Too much for this console"); now 8-16 MiB.
  Deviation: the loop is shorter than the game's.
- **Forests denser than the original's** (3DS packs): `c2_core::area::thin_objects`.
  No 48 x 48 cell window of the original's areas holds objects of more than
  36 888 faces; some standalones' reach 3-6 times that (Anachronous 142k,
  Mandibles 223k). Where the square the 3DS draws objects in (twice
  `object_view`) holds more than the original's budget (40 000 faces per 48
  cells, scaled), each tree or plant is kept with the chance budget / density,
  decided by a hash of its cell: the same for every player with that pack, and a
  removed tree is gone (collision too), as the owner asked ("as if half don't
  exist", not invisible). Landing spots and objects without a far sprite
  (buildings, bridges) stay. The original's areas are never thinned. Deviation
  from those games' scenery, on the 3DS only.
- **Ambient cap for dialect games** (3DS): the setting's cap (now 5, owner) also
  applies to a dialect game's spawn tables (`Herd::cap_placed`; packs are never
  split). Anachronous placed ~30 animals besides the picks.
- **"Trees as sprites"** (3DS hunt option, off by default): every object with a
  far sprite is drawn as it, near ones too. "Random ambients" is offered only
  for games with add-ons (the pack's `addons` flag from `c2-cook`).
- **Survival ways**: the straight line is taken only when it is a way (no cell
  on it farther from the hunter than where the animal stands); else the flow
  field's way, now from 3 cells out (was 12, where waves went straight up ravine
  sides). An animal on ground with no way (a slope too steep) is led down to the
  nearest that has one. Ways keep to 80% of the steepest slope an animal can
  climb. A lure is never nearer the hunter than 3 cells (the AIs measure their
  kill distance to it).
- **Wii U art**: the launcher's Wii U tab takes the user's own icon and TV and
  GamePad start screens per install (`c2-wiiu-builder --icon --tv-image
  --drc-image`); those not picked are cut from the menu picture as before.

## 2026-11-01 — The Modder's Edition's weapons: chambered rounds, reloads and racking, harpoons, retrieving, rounds and flashes drawn

A weapon with the dialect's keys now follows the Modder's Edition's ammo model
(`Hunt.cpp`: `ProcessReload`, `ProcessPump`, `ProcessFireMode`, the states in
`DrawPostObjects`; `refillWeapons`), in `c2_core::game::arms`. Weapons without
those keys keep the original's model.

- **Ammo**: rounds are fired from the chamber (`chambered`). After a shot, a
  magazine weapon (`reload = 0`) chambers the next round from the reserve
  unless `mustRack`. A weapon that loads one by one (`reload = N`) holds N and
  is reloaded by hand: a part reload (`rldAnimPart`) when some are left or
  fewer than N remain, else the full one. A magazine weapon's reload swaps in
  the spare magazine (double ammo). Racking (`rckAnim`) throws out what is
  chambered and chambers the next round. `autoReload` and `autoRack` do them on
  their own. `semiAuto` + `fullAuto` + `modAnim` switch the firing mode, and
  full auto starts on. An empty trigger clicks (`CLICKn.WAV`). The
  "no weapon" test counts chambered, reserve and spare. Unlimited survival ammo
  stops taking rounds from the reserve, as the dialect's `SurvivalMode` does.
- **Animations**: ten slots (`weapon_anim`): draw, fire, hide, the full and part
  reloads, rack, mode, and the empty poses (`emptyAnim`, `getEmpAnim`,
  `putEmpAnim`). Draw, fire and hide keep the original order when not given; the
  others are none, as the dialect's -1 (`rldAnimFull` too: ten of the games'
  weapons, all crossbows, bows and one shotgun, leave it out). A dialect weapon plays each animation's
  own sound (`Anifx`), and under water its `*AqSnd` or nothing. So
  `GameEvent::WeaponSound` now carries the model's sound number, which all
  three platforms already played it as. Under water every weapon animation
  runs at half speed. A load-one-by-one weapon with no reload animation at all
  (the dialect would read slot -1) takes its rounds at once.
- **Under water**: a `harpoon` stays out and fires there, with `aqua_prec`
  and `aqua_veloc` (not given: the land number, where the dialect would read
  -1). A round under the surface does `aqua_power` and falls by `aqua_fall`,
  leaves bubbles, and passes through the surface. Crossing it, a round takes the slower speed less its
  fall so far (`ldif`, `fallTotal`). No noise is made under water.
- **Retrieving**: a `retrieve` round that stops in the ground or an object
  lies there and is picked up within 300 units when there is room for it
  (`COLLECTn.WAV`). It goes into the chamber of an empty weapon that chambers by hand, else the reserve.
- **Drawn (PC)**: the round's model in flight and lying there (`bModel`, its
  animation looping, light 210), pointed along its way with its file's +z end in front. The dialect's
  own placement (a pitch in the morph and another in camera space) lines up
  only when the camera looks along the round. The muzzle flash is `MUZZ4.CAR`
  for its animation's length, turned by a random roll, with the view model. The HUD
  shows the chamber picture (`picc`), the chambered rounds, the reserve after
  room for a full load, the spare magazine below, and the round flash
  (`FLASH1..4.TGA`, a step each). During a reload the rounds going in slide
  from the reserve to the chamber over the reload animation (PC HUD; the
  count itself changes when the animation ends, as in the game).
- **Keys**: the dialect gives reload, rack and firing mode to the original's
  Look up, Strafe and Turn right bindings, and they still do their old jobs too. Here they get their own:
  R, F and V on PC (free in the default map), and D-pad Left, D-pad Right and
  the left stick click on a pad. The consoles have no buttons left (the
  owner's layout), so there `HuntOptions::auto_chamber` reloads and racks on
  their own, and the fire-mode switch is a touch control: a **Mode** button
  on the 3DS bottom screen (in the multi ammo switch's place, shown only for a
  gun with two modes) and a tap on the GamePad's weapon strip on Wii U (the
  strip also names the mode). Manual reload and rack buttons are not added.
  Their counters show all the rounds a weapon has. The muzzle
  flash, round models, chamber picture and click/collect sounds are PC only
  for now.
- Checked: `tests/dialect_weapons.rs` (`C2_GAMES_DIR`) loads all 70 weapons of
  the owner's extracted games from their own files, and fires each until it
  is empty, by hand and with `auto_chamber` (140 runs). Plus unit tests for part
  and full reloads, racking and the mode switch, the spare magazine with
  `autoReload`, harpoons under water and picking a bolt up.

## 2026-11-01 — Combined standalones: a hunter of another body is kept as the game's own

When a standalone's hunter model has a different vertex count from the base's,
its kill animations can't be merged into the shared hunter. Before, it was left out, and
its animals' kills played the shared hunter's animations at the standalone's
numbers (JPHL: 924 vertices against 475). Now the combined game keeps it as a second AI 0
character, "Hunter (<game>)", with its files under `MODS/<game>/`. The game's animals carry
`hunterFile = '<that model>'` (our own key), and their kill types keep its own animation
numbers (no remap). `Hunt::kill_hunter` lays the body on the hunter its killer
names (matched by model file, so platform rosters that are subsets still find
it), else on the first. A kill type naming an animation past the hunter's own
falls back to the first death (an original-engine game's kill types are borrowed
from the base's same-AI animals). Checked: JPHL combines with its own 8-animation hunter (its
animals' borrowed numbers 0 and 3 are `Hr_dead1` and `Hr_Kill` on it).
The consoles cook each standalone alone, so only a combined pack carries the extra
model.

## 2026-11-01 — M2 polish: see-through faces at 0x70, object turns checked, the water's shimmer

From the original's source, settling the M2 "known approximations":

- **`sfTransparent` faces** blend at the Direct3D renderer's vertex alpha
  0x70 (112/255) times the texel's alpha, SRCALPHA / INVSRCALPHA
  (`renderd3d.cpp`, `almask`). Its 3dfx path used a constant 0x80; we follow
  Direct3D, which is the renderer the game runs with today. Applies to PC and VR (`model.wgsl`) and the
  3DS (`TRANSPARENT_ALPHA`). The Wii U doesn't blend model faces yet
  (opaque or cut out), and stays that way for now.
- **Object quarter turns**: the original turns an object by
  `fi = CameraAlpha + FI * pi/2` with `x' = x cos + z sin, z' = z cos - x sin`
  (`RenderModelClip`), models z-flipped at load (`*= -2`). It turns collision boxes the same way
  (`Game.cpp`). Ours on PC, VR, the 3DS (`from_rotation_y`), the Wii U
  (`(x, z) -> (z, -x)` for one turn) and `collide::rotated` is the same
  formula, so this is confirmed, with no change.
- **Water light** (`Hunt2.cpp`): each map vertex's light is
  `168 - (int)(24 * sin(-pi/2 + RandomMap / 128 + RealTime / 200))`, with the
  `/ 128` an integer division (9 phases), and it modulates the water texture. So
  the water is darker than our flat 1.0 was (about 0.57 to 0.75) and pulses with a period of about 1.26 s, out of
  step from cell to cell. `c2_core::area::water_light` / `Area::water_phase`. On PC and VR the
  phase rides in the terrain cells' top byte. The 3DS keeps
  `127 sin(theta)` and `127 cos(theta)` in the water vertices' light bytes, and the draw's light
  selector carries `cos t` and `sin t` (the sum of angles), so its static
  buffers shimmer at no cost per frame. On the Wii U, the water vertices mark their
  light `-(phase + 1)` and `terrain.vert` works it out with `uZoom.y` (the time,
  `c2_water_time`). The original's water alpha (by depth and view angle, plus
  `2 * wdelta`) is not taken: ours keeps the water type's transparency.

## 2026-11-01 — Wii U: Ice Age and APK games get installs of their own

The launcher named the Wii U install of the base game `carnivores2` /
"Carnivores 2" whatever the base was, so an Ice Age or APK game would have
landed over a Carnivores 2 install. The base now names it
(`config::base_install`): `carnivores-ice-age` "Carnivores: Ice Age",
`carnivores-ice-age-mobile` "Carnivores: Ice Age (phone)",
`carnivores-dinosaur-hunter` "Carnivores: Dinosaur Hunter", else
`carnivores2`. The add-ons install takes the same name with `-addons` /
" Add-ons". Nothing changes for Carnivores 2 installs that already exist. The Wii U app needs no
change: `c2-cook --target wiiu` writes `_RES.TXT` from the layered files,
so Ice Age's rules reach it already turned into the shared form, as on the 3DS. Checked
headless: the Ice Age APK cooks to a 199 MiB install (5 areas, the trophy room, survival).
Not yet checked in Cemu or on the console.

## 2026-11-01 — Ice Age's APK as a game: its own animals on Ice Age's AIs, the rest from Ice Age donors

A game built from the Ice Age APK had only its 6 animals that aren't in Ice
Age, each run as a Carnivores 2 kind. Its 10 Ice Age animals were left out,
because no PC kind fits them: Brontotherium, boar, wolf, woolly rhino,
Diatryma, giant deer, Smilodon, mammoth, bear and yeti. So classic survival
on its 5th area had none of its stand-ins.

**The APK's Ice Age animals.** The APK's models have the PC Ice Age models'
clips in the same order. That was checked by clip count for all 12 (pig and
archaeopteryx included) and by the PC files' clip names. The hunter's 13
kills match too. So `mobile_base` writes them as Ice Age's own `_RES.TXT`
does, with Ice Age AI numbers 10–19 in Ice Age's menu order. The existing
`ice_age::layer` then runs them on the Modder's Edition's Ice Age AIs,
exactly as with the PC Ice Age.

**The APK's own animals.** On the Ice Age APK, Indricotherium, Hyaenodon,
Doedicurus, Andrewsarchus and Titanis take an Ice Age donor: the second
name in `DONORS` (Brontotherium, Wolf, Brontotherium, Bear, Diatryma). They
keep their clips as they are, with roles marked in the block (`iaDonor`,
`roles`). The layer builds each one's entry from the donor's
(`mobile::make_entry`): the donor's speeds and kill (the hunter's matching
death), with its own animations, numbers and menu slot. Their AI numbers
start at 20, after the Yeti.

**Result.** `c2-cook --check` of the Old 3DS pack passes: 15 menu animals
that place and move on all five areas, and classic survival on area 5 sends
its waves (rhinos, Smilodons, wolves). The Dinosaur Hunter APK's game is
unchanged (its `_RES.TXT` is byte for byte the same). Games built from the
Ice Age APK before this need rebuilding.

## 2026-11-01 — The phone's pictures and rules on any game: `--phone-pictures`, PC or phone rules

The owner wants the consoles' hunt screen layout to stay as it is: the
3DS's picker and its ammo counter, nothing over the top screen or the TV.
Only the pictures change, to the phone's.

**c2-cook `--phone-game DIR --phone-pictures weapons,animals,scope`.**
`DIR` is a game built from the APK. Its pictures replace the game's in the
merged game, so the 3DS pack and the Wii U install both get them:
- `MENU/PICS/WEAPONn.TGA` and `DINOn.TGA`, wherever both games have the
  model. They're matched by model file, because the names differ
  ("Moshops" vs "Moschops").
- `CALLn.TGA`, made from the middle square of the animal's picture, since
  the phone has no call icons.
- The scope mask, `HUNTDAT/MOBILE/SCOPE.RGBA`: the phone's `optic_sight`
  (the left half, which is drawn mirrored), at 180x240.

`VIEWFINDER.PNG` is the photo mode's frame, not the scope, and the white
"placeholder" in the old TODO note was a misreading.

How each console draws the scope:
- **3DS:** the mask is cooked as `C2RS/SCOPE.TX`, with a one-bit alpha cut
  at 32, so the faint cross-hairs (alpha about 70) survive. It's drawn as
  tall as the top screen, mirrored, with black beyond.
- **Wii U:** four new overlay quads: the mask's two halves, and black sides.
  `OVERLAY_QUADS` goes from 9 to 13.
- **Both:** the weapon model isn't drawn under the mask, as on the PC's
  phone layout, and the PC-style cross-hairs give way to the mask's own.

**The launcher.**
- **Picture choices** are on the 3DS and Wii U tabs: weapons, animals and
  scope, each Auto (phone), Phone or PC. Auto takes the phone's whenever a
  game built from an APK exists. That game is the recipe's or the Game
  tab's own if it was built from an APK, else one built before: Ice Age's
  for an Ice Age game, otherwise Dinosaur Hunter's.
- **Bullets:** the consoles keep their ammo counter, so `bullets` isn't
  offered there.
- **"PC or phone rules"** is on the Balance tab: shotguns, scores and
  prices, and animals' health. Auto is the PC's. On a game built from the
  APK, the rules are already the phone's. Otherwise a choice of Phone takes
  the APK import's values (`Balance::phone_tuning`) under the player's own
  edits (`Balance::with`), written to `balance-tuned.toml` and passed as
  `--balance`. That covers PC play, the 3DS and the Wii U.
- **Not yet possible:** "PC" on a game built from the APK alone, because
  there are no PC values to take. The phone's shotgun is its values only:
  how its pellets behave isn't modelled.

## 2026-11-01 — Recipes are whole instances: `[settings]`, the launcher's Instances tab

The owner wants the launcher to work like a Minecraft instance manager such
as Prism: each recipe is a game you can rebuild after an update without
redoing the setup. A recipe can now carry `[settings]`:
- `menu`, `survival`, `three_ds_target`, `ice_age_title`;
- `balance` (prices and scores, as the balance editor's file);
- `[settings.pictures]` (`scope`, `weapons`, `bullets`, `animals`) and
  `[settings.tuning]` (`shotgun`, `scoring`, `animals`), each `auto`, `pc`
  or `mobile`.

Unset values leave the launcher's choice alone, and a recipe with no
choices writes no `[settings]`, so the existing recipes are unchanged.

The owner's rule for `auto` tuning (`Recipe::mobile_rules`): the phone's
shotgun, scoring and animal values are used only on an APK base with no PC
game beside it, meaning no overlay (the Modder's Edition) and no
standalone. Everywhere else the PC's are used. Add-ons over an APK base
don't change this, since they bring no PC rules of their own. For `auto`
pictures, the game uses the phone's where the game has them.

The pictures and tuning choices are stored and kept through saves, but
nothing reads them yet. They take effect with the phone's hunt pictures on
the 3DS and Wii U, and with the phone's rules.

Instances are every recipe under `recipes/`, any folder deep
(`c2_mods::recipe::find_recipes`, `.toml` files with a `[recipe]` table, so
`bases/` is passed over). The owner's own go in
`recipes/instances/testing/` (gitignored), and the rest are the shared ones.
A recipe in a subfolder finds `recipes/bases/` by looking upward.

The launcher:
- opens on the Instances tab.
- Play looks for the downloads: first the folders the recipe was last given
  (`remembered` in `launcher.toml`), then the search folders (Settings;
  default `source/`, `source/mods/`, `addons/` and `mods/` beside
  `recipes/`). It plays straight away if everything is found. Otherwise the
  recipe page stays up with a "Missing" list: each download's id, author and
  download page as a link, plus "Copy the links".
- "Save as instance" saves to `recipes/` by default. It saves the recipe in
  use with the current choices, or the setup from the other tabs (base
  matched to a `bases/` profile, add-ons, overlays and standalones pinned
  from their hashes).

## 2026-11-01 — Wii U: ground reads stay inside their atlas tile at every mip level

The owner saw a faint grid over part of the ground on the Wii U, like
cracks between the textures. The terrain atlas packs its 128-texel tiles
edge to edge, and a cell's UVs sit 0.9465 texels inside its tile. That
covers the bilinear half-texel at level 0, but the inset halves at each mip
level (2026-10-30), so from level 2 the four reads at a cell's edge take
up to ~40% of the neighbouring tile (another texture, or an empty one).
Mid-distance and far ground showed every cell edge.

`terrain_opaque.frag` (terrain and water, the only users of the terrain
atlas) now picks the level itself by the GL rule (log2 of rho, nearest of
the 5 levels), clamps the read to half a texel inside the tile at that
level, and samples it with `textureLod` at the same level. Near ground is
unchanged: the clamp only takes effect where the GPU already read a smaller
level. It costs a few ALU instructions a pixel. The pixels are still tested
before shading (early Z), so hidden ground costs nothing. Scenery and
animals (256-texel cells, the cut-out shader) are unchanged.

## 2026-11-01 — 3DS: the phone's 76-cell range unless "3DS friendly"; frustum-culled, coarse far ground

**Gameplay range (owner's call).** With "3DS friendly" off (the default),
a 3DS hunt's `view_r` is the phone's fixed 76 cells (`MOBILE_VIEW_R`, from
`Game::Process`), so animals notice, chase and give up as on the phone. On,
it stays as before: 42 cells (the PC's lowest view-range option) and 60%
noticing, since a far animal on the 400x240 screen is a few pixels to aim
at. The setup carries `friendly` instead of `notice_k`. The hunt's
`render_r` is now the pack's drawn `view`, so shots carry and animals out
of sight are re-placed past what is drawn. The map's view circle and dots
follow `view_r`, as `DrawHMap` follows `ctViewR`.

**Drawing farther.** The chunk test was a radius plus "not behind the
camera", which kept over half the disc. Each chunk now has a box (ground and
water heights, its objects' tops and reach, worked out at load) tested
against the frustum's four sides, which keeps about a quarter. Past a
pack's new `detail` radius, chunks are built a quad per 2x2 cells, as the
original's far ground (`RenderGround` / `ProcessMap2` past `ctViewR1`: the
cell's texture and direction over the quad, never the reversed diagonal),
with skirts down to the lowest full-detail corner along each side to cover
the cracks. A chunk not built yet at its detail is drawn at the other one if
cached. The phone builds its quadtree on a worker thread; here chunks are
still built on the main thread, a coarse one costing a quarter of the
per-frame budget. **Deviation:** `ProcessMap2` uses the far texture layer
(`TMap2`); the 3DS frees that layer to save memory (`hunt::trim`), so the
near one is stretched instead.

Cooker profiles: New 3DS `view` 76, `detail` 42; Old 3DS `view` 56,
`detail` 34 (the full-detail radii are the old view distances, so up close
nothing changes; the Old 3DS's 56 is a guess until measured). The memory
estimate for chunk buffers is now the disc the renderer keeps (chunks whose
middle is within `view` + 16) with coarse chunks at 3/8, not the full
square. Packs from before have no `detail` and draw exactly as before.
Copies of the culling run on the PC count ground vertices a frame: 46k at 42
cells before, ~39k at 76 now looking level, 6k looking down. Not measured:
sprites (objects past `SPRITE_CELLS` go out to the drawn view, now farther)
and the frame rate on hardware.

## 2026-11-01 — APK games' home-menu art; survival waves never give up (the mobile Survive mode)

**Home-menu art for a game built from the player's APK.** Such a game has
no `MENU/MENUM.TGA`, so `cia::game_art` / `wiiu_art` (3DS icon and banner,
Wii U icon and splash screens) fall back to the phone game's own: the icon
is its launcher icon (the largest `res/*/ic_launcher.png`, kept by
`mobile_base` as `MOBILE/ICON.PNG`), the banner and splash screens its main
menu (`menu_main_background`) with its logo (`menu_main_logo`) over the top
left, as on the phone. All made on the player's machine from their APK.

**Survival waves never give up the chase.** Read from the user's
`libdinHunter.so`: `Menu::OnArcadeButtonAction` calls
`StartPlayingTheGame(false, true)`, which stores the second argument in a
global flag. Every carnivore's AI (`AI_Velociraptor`, `AI_Allosaurus`, ...)
and `AI_Chasmosaurus` read it. With the flag set, a hunting animal's target
is the hunter whatever the distance; without it, the PC's give-up rule with
a fixed range (12 160 units, `ctViewR` 76 x 160 for the raptor). Ours scaled
the give-up distance by `view_r`; the 3DS's is 42 cells, so a raptor gave
up past ~26 cells and an Allosaurus past ~21, while a wave spawns ~29 cells
out (`spawn_wave_animal`): it turned away at once, survival re-aimed it,
and so on. The classic carnivore AI (`dino/carnivore.rs`) now skips the
give-up for a wave animal (`c.wave > 0`), as the modded AI and the
herbivores already did. Hunts are unchanged.

**The phone's view range** is fixed at 76 cells (`Game::Process` passes
19 456 units to `Camera::CalculateFrustum`; fog per time of day is a
fraction of it, `day_fog_start` etc. in the `.rst`). It draws that far with
a terrain quadtree (`Terrain::CalculateQuadTree`, a bounding sphere and
lowest height per block, culled against the frustum) prepared on a worker
thread. `CharactersManager::Navigations_Process` is empty: the phone has
no navigation mesh; pathing is the original's `LookForAWay` /
`CheckPossiblePath`. Its noticing (`AI_CheckAfraid`) also uses a fixed
distance (9 760 units a step) rather than `ctViewR`.

## 2026-11-01 — Recipes: `--mods` repeatable and `ID=FOLDER`; APK and standalone bases; the launcher's recipe page

`--mods` (`c2-pc recipe verify|build`, `play --recipe`, `c2-cook`) now takes
several folders, and a value `ID=FOLDER` (only when no such path exists)
is the folder of entry `ID` alone (`recipe::mods_arg`): the launcher gives
each entry the folder the player picked, so nothing else is searched or
hashed. A recipe with nothing to find needs no `--mods`.

A base profile (`recipes/bases/*.toml`) may name its game's `credit` and
`url` (a standalone game as the base: `anachronous`, `jphl`,
`carnivores-triassic`, `triassic-mee`, each recipe of its own), or an `apk`
hash: the game `mobile_base::build` makes records its APK's
`sha256:` in `from-apk.txt`, and verify compares that (an APK base has no
file list: the folder is ours, rebuilt per release). `c2-cook --recipe`
refuses a recipe with standalones (build it with `c2-pc recipe build`
first) and puts the recipe's own `[[overlays]]` over the game.

The launcher's recipe page (Add-ons tab; drop a `.toml` or open one) lists
the entries with credit, download link and a folder each. A folder is
checked against the entry's hashes in a thread (`recipe::check_folder`);
dropping folders, or "Look in a downloads folder", runs the usual matcher
for the entries still to find. Only the listed files are taken. The game
is the Game tab's (with its overlays) or the recipe's own (a standalone
game, or built from the player's APK on the page); a base mismatch is a
warning as in `verify`. In use, play, the 3DS build (`<id>.c2pk` in place
of the add-ons and standalone packs) and the Wii U build go by it.

The 3DS batch of 2026-11-01 uses P.Rex's "my last carnivores update"
(ModDB) for Carnivores Triassic and Mandibles; Triassic MEE moved to an
install of its own; c2-android and ice-age-android became `c2-apk` and
`ice-age-apk` (the APK as the base game).

## 2026-11-01 — APK base: the phone's trophy room gets stands of its own (`TROPHY.SPOT`)

The PC places trophies on a fixed ring (`Area::set_trophy_mode`, cells
66..87) and starts the hunter at its door (76, 70). The phone's room is
elsewhere: a walled pit (its `.rst` bounds, cells 131..178) with a raised
block in the middle, so our trophies stood outside it on the plain. Where
the phone stands its trophies is in its code, not its data; until the
owner's screenshot of it, ours: the conversion writes `TROPHY.SPOT` beside
the map (our text: `start X Z`, then 24 `stand X Z` in the ring's order,
six a side four cells in from the walls, facing in as the ring does; the
hunter on the south walk facing the middle). `c2_core::load` reads it in
trophy mode (`Area::set_trophy_spots`, `Area::trophy_start`), so the PC, the
3DS (the cooker packs the file; `c2-cook --check`: 24 of 24 stands in
cells 135..174) and the Wii U all use it; a dialect game's own start still
comes first. Without the file nothing changes. `c2-pc hunt --fill` fills
the stands in memory for screenshots. The hunter starts at the south end
of the west walk, looking north along the west row (he starts facing
north). The PC's area loader reads its files itself, so it reads `.SPOT`
(and `.SNOW`) beside the map as `c2_core::load` does.

**Snow (the Ice Age APK).** Each area's `snow_density` (0.04 to 1 in its
`.rst`) becomes `AREAn.SNOW` (`density D`); the engine snows as Ice Age's
(the Modder's Edition's flakes) at D times its density, on every platform
(the 3DS and Wii U at their own flake caps). The Ice Age APK's stereo
sounds (IMA ADPCM and PCM) are now decoded and mixed to mono: the
conversion had stopped on one.

## 2026-11-01 — APK base: the launcher builds the game from the player's APK

The game tab has "Use my APK as the game..." (and an APK dropped on the
window with no game set, or on the game tab, does the same): the launcher
runs `c2_mods::mobile_base::build` into the data folder
(`apk-base/<apk name>/`, rebuilt clean each time) and makes it the base
game, which the PC game, the 3DS builder and the Wii U installer then use
as any other. The game tab calls it "the mobile game, built from your APK"
(a `HUNTDAT/MOBILE` folder). The conversion also writes the APK's Survive mode
(`mobile-survival.txt`) beside `HUNTDAT`; the game offers it (SURVIVE on
the main menu) when no `--mobile-survival` is given. Its area number is the
APK's own, which an APK-built game shares (Mount Ravan, area 5).

## 2026-11-01 — APK base: the options as the phone's list, in three tabs

From the owner's options screenshots (a game built from the APK, PC): the
phone's single list (labels at the left, values centred at the right,
sliders as dots between brackets with a red-framed knob, BACK, "[RESET TO
DEFAULTS]") on the options picture. Ours has some 30 settings to the
phone's 11, so they keep the PC's grouping as tabs (GAME, CONTROLS, VIDEO);
CONTROLS' 20 rows (mouse and keys) in two columns. RESET TO DEFAULTS puts
back a new hunter's values for the tab shown only (its keys too), saved
with the rest on BACK. The PC original's options are unchanged.

## 2026-11-01 — APK base: the hunt screen as the owner's phone screenshots; pick keys tap or hold

From the owner's in-hunt screenshots, for a game built from the APK (PC):

- **Controls.** The call and the weapon at the top right, the compass
  ("AREA MAP") and the binoculars at the top left, each side on the kit's
  translucent back (`game_buttons_back`); a "menu" tab at the top (Esc).
  The phone's compass is a 3D model (`compas.3dn`); ours is its face
  (`compas.crt`, the black around it cleared from the edges by the
  conversion) seen flat, a drawn needle where the hunter looks.
- **Binoculars.** The sight is the goggles' ends: set at the screen's sides,
  its inner edge stretched to the middle, as the phone's.
- **Map.** The phone's painted maps (`textures/maps/areaN_{dawn,day,night}_map`,
  grid and letters painted in) are kept as `MOBILE/MAPS/AREAn_TIME.PNG`; the
  map sits on a dark panel titled "AREA MAP" and the area's name, a pale
  circle round the hunter, the hunted animals yellow, RELOCATE under it
  when teleporting is on (Enter, as before: the mouse only moves the
  marker).
- **Esc menu.** The phone's hexagons along the top: RESTART, RESUME (in the
  phone's OPTIONS place: no options mid-hunt yet) and ESCAPE!, each with its
  key; HELP left out.
- **Pickers.** Weapons and calls in the phone's hexagons near the top, the
  one taken ringed yellow; a changed call shows its animal's hexagon.
- **Tap or hold (owner, all PC games).** The mouse looks, so the pick keys
  do both: a tap of the weapon key takes the next carried weapon (its
  hexagon flashes in the phone's look), a tap of the call key changes the
  call as the original's; holding either for 0.35 s pauses the hunt on its
  picker (wheel, arrows or 1-9 move) and letting go takes the one ringed.
  The 3DS and Wii U keep the original's switching on their second screens
  (owner).

## 2026-11-01 — APK base: the menus laid out as the owner's phone screenshots

The owner sent four screenshots of the phone game (main menu, maps,
weapons, dinosaurs). A game built from the APK now follows them:

- **Wide screens.** The phone's pictures fill the window (cropped, centred);
  the 800 x 600 board stays in the middle, darkening around it when a
  question is open. The PC's own menus keep their 4:3 frame.
- **Main menu.** The phone's logo and four buttons (HUNT, SURVIVE when a
  survival is offered, TROPHY, MORE). The PC's other buttons (statistics,
  options, credits, quit) and the hunter's name and points move to MORE;
  Esc goes back.
- **Hunt setup.** The honeycomb at the left (corner-up cells, the longer
  rows last: 2-2-3 maps and weapons, 4-4-5-5 animals; more rows when a game
  has more), the empty cells all over the background; at the right the
  item's name in the red FieryTurk face, its cost, and the files' own
  lines in Officina (whose small size has the ratings' pips); two rows of
  toggles with lamp and picture; BACK, "Your Account", NEXT/HUNT along the
  bottom. NEXT stays dim until an animal is picked, as the phone's. No
  prices on the cells (the phone shows the cost by the name).
- **Area texts.** The Dinosaur Hunter APK carries Ice Age's strings too;
  the conversion read them over the game's own, so the areas had Ice Age's
  names. Ice Age's strings are read only for Ice Age.
- **Kill notice and plaque** are on the phone's panels (`game_stats_window`,
  `trophy_info_window`).

## 2026-10-31 — APK base: each new animal its own slot; the hunt's missing pieces

**Slots.** The original's rules hunt, call and place by AI number, and the
menu's slot is a huntable's place in `_RES.TXT` (`MenuData::from_res`); the
two agree while the k-th huntable has AI 10 + k. The APK's nine new animals
shared their kind's AI, so on every platform a pick of one hunted its donor
(the 3DS loaded them together, `c2-cook --check` placed none). They now take
the next AI numbers after the PC's nine, 19 to 27, in `_RES.TXT` order (the
PC's nine first), as a patched exe's extra slots (Triassic's Gojirasaurus is
AI 19), so slot, call and placement are theirs. What they run is given by a
key of ours, `runsAs = <PC AI>` (kept in `CharacterDef::extra`, read into
`DinoInfo::runs_as`), which `stock_ai` takes before inferring one from the
clips: inferred, three of the nine stood still and the raptors ran as the
Allosaurus. The PC's original placement cycles targets over AIs 10..30
(was 10..20). Original data is unchanged: its huntables are AI 10..18 in
order. This supersedes "new animals take their donor's AI" (animals entry
below) for the AI number; the clips are still arranged in the donor's order.

**Missing pieces.** The conversion now writes the hunter's death cries
(`HUM_DIE1-4`), both footstep sets (`STEPS/HWALKn`, `FOOTWn`), the menu
sounds (`MENUGO`, `MENUMOV`; the phone's menu music as `MENUAMB`), a
`DOUBLE.NFO` of our words, and the hunter's own sound (its model is a
character's but its sound is in `sounds/hunter`). The phone game has no
water-ring model: `WCIRCLE2.CAR` is ours, procedural (a 16-segment band
growing from 24 to 128 units over two seconds, as the original's ring; our
texture). No sun or moon model either: none drawn, as on the phone. The kit
hunt screen shows the rounds left beside the weapon button and, without call
pictures, the picked call's animal on the notification bar; the loading
screen is the phone's picture and logo. `c2-pc play --screen loading` shows it.

## 2026-10-31 — APK base: the hunt screen from the phone's kit

An APK-built game has none of the PC's hunt pictures (`MAPFRAME.TGA`,
`BINOCUL.3DF`, `PAUSE.TGA`, `EXIT.TGA`), and its sniper has no scope model
(its texture is a white placeholder). With `MOBILE/` present, c2-pc draws
the phone's instead (`hunt_kit.rs`): the binocular and scope masks (the kit
keeps half of each; drawn mirrored, screen-tall, their outer edge stretched
to the sides of a wide screen; the weapon model is not drawn while scoped,
the mask's cross being the aim), the map large (three quarters of the
screen's height) in the kit's borders with its player marker and the mobile
radar look, the round weapon / call / binocular buttons down the right as
indicators (the mouse is captured, so they are not clicked), messages on the
notification bar, and the pause and leave questions on the pop-up panel
(also a quarter, mirrored four ways) in the game's lettering. Positions are
by eye until the owner's phone screenshots. A PC game folder has no
`MOBILE/` and is drawn as before. `c2-pc hunt` gained `--pause`, `--exit`
and `--message TEXT` for screenshots.

## 2026-10-31 — APK base: the PC menus drawn from the phone's interface kit

When the game folder has `MOBILE/` (an APK-built game) and no PC menu art
(`MENUM.TGA` missing, `MENU_ART` unset), c2-pc composes its menu boards from
the kit's sprites instead: the hunt background, wooden planks for buttons,
the hexagon cells, selector ring and lamps of the hunt setup, its sliders.
Each board keeps the PC's regions (the original's hit-map rectangles, so
keys, clicks and the menu code stay unchanged); a lit button is the same
plank drawn brighter. Words are drawn with the phone's own fonts (BMFont
`.fnt`/`.fnthd`: Lithos Pro for headings, the body fonts for text,
`c2_formats::bmfont`), exported by the conversion with their atlases. The
waiver and credits pages are our own text: the mobile game has no
equivalent. Positions follow the PC layout until the owner's phone
screenshots let us match the mobile screens.

The conversion's TGA reader now keeps full 8-bit alpha (types 2 and 10, 24
and 32 bpp; a picture whose alpha is all zero counts as opaque); the kit's
atlases lost their soft edges with the top-bit-only alpha. Some sprite
configs give half pixels (`tc_x = 238.5`), so sprite rectangles are floats;
an atlas's scale is the largest power of two fitting both its width and its
height (width alone picked 4x on the sparse `gui_04`).

## 2026-10-31 — APK base: menu files, and the phone game's interface kept

Owner: a game built only from an APK should look as close to the mobile game
as possible. So the conversion keeps the phone interface's art for the
frontends to draw their menus with, instead of us drawing PC-style frames:
`HUNTDAT/MOBILE/*.PNG` (the atlases, alpha kept) and `MOBILE/SPRITES.CFG`
(every `ui/sprites_*.cfg` sprite, the other game's menu left out, rectangles
scaled to the atlases' own pixels: the APK's atlases are a power of two
larger than the configs' layout; `c2_formats::mobile_ui`).
- Also written, for every frontend: `MENU/TXT` (areas, animals, weapons,
  times, observer, accessories from `localizations/strings.csv`, `%d` filled
  from the balance table), `MENU/PICS` (animals from `Help/*.png` by name,
  else drawn from the model; areas and weapons from the menu's hexagon and
  weapon sprites), `SOUNDFX/CALLS` and the underwater sound.
- The APK's `callN` sets go by character index (`call1` is index 16's):
  checked on the four whose calls are named. Weapon sprites 1-6 are the
  PC's six in order, 7 the photo camera, 8 the revolver.
- Positions of the phone layouts live in the game's code; matched by eye
  (owner's screenshots asked for).

## 2026-10-31 — APK base: animals, weapons and `_RES.TXT` from the game's code

The mobile games keep no `_RES.TXT`: `CharactersManager::CharacterInfo_Init`
calls `CharacterInfo_SetDefaultParams_DH` (`_IA` in Ice Age) and
`CharacterInfo_SetDefaultWeaponsParams` per character index, each a `switch`
filling a 5768-byte `CharacterInfo` with constants, a localization key
(`STR_T_REX`) and balance-table values (`DINO_T_REX_HEALTH`, found by
`strcmp`). `c2_formats::mobile_chars` runs those functions on a small AArch64
interpreter (calls stood in for by their PLT names) and reads the stores;
`Game::LoadCharacters` gives each index's files.
- **Field layout**, matched against the PC's values for the shared animals:
  0x1630 health, 0x1634 mass, 0x1638 length, 0x163c radius, 0x1640 score,
  0x1644 smell, 0x1648 hear, 0x164c look, 0x1650 shipdelta, 0x1654/0x1658
  scale0/scaleA over 1000; weapons 0x1664 power, 0x1668 prec, 0x166c trace,
  0x1670 loud, 0x1674 rate, 0x1678 shots, 0x167c reload (magazine), 0x1680
  aim field of view (the sniper's 30: `optic`).
- Index i runs the PC's AI i - 6 (7 Moschops: 1 ... 24 T-Rex: 18); those
  animals' mobile models are the PC's clip for clip.
- **A plain `_RES.TXT`, not a Modder's Edition one**: each new animal runs as
  its kind's PC AI (the add-on import's donors: Troodon as the Velociraptor)
  with its clips reordered into that AI's numbering; one whose death slot
  wouldn't hold a falling clip is left out. Names from
  `localizations/strings.csv`; prices, health and score from the balance
  table (mobile values, not the PC's).
- The mobile sniper's texture is an 8x8 white placeholder (the phone draws
  its scope in the interface): the PC scope picture is still to make.

## 2026-10-31 — APKs as base games: rebuilt as a PC game folder

The user's own APK (Dinosaur Hunter or Ice Age for Android) becomes a base
game by rebuilding its pieces as a PC `HUNTDAT` folder
(`c2_mods::mobile_base`, `c2-pc mobile-base APK --out DIR`), locally, from
the user's file. Every frontend (PC, the 3DS cook, the Wii U installer)
then reads it as it reads a PC install, so nothing downstream forks. First
step: the areas.
- **`.man`** (from the game's loader, `Terrain::Load` and
  `FilesManagerAndroid::ReadCompressed`): raw 1024x1024 height, three
  light maps, flags' low byte; a raw 512x512 mobile-only grid; then
  run-length grids (`u32` bytes, `(value, run)` pairs): texture, a
  mobile-only 512x512, objects, object heights, water, fog, ambient zones.
  Dinosaur Hunter's areas 1-3 are the PC's layer for layer (object heights
  93%). No second texture or flags' high byte: the PC leaves both unused.
- **`.rst`** (text) into the `.RSC`: the terrain atlas's tiles (64 px)
  scaled to the PC's 128; objects from `models/objects/*.3dn` (the PC's
  model plus a bone count and a sprite name; the model's own name is its
  texture's, as objects share them), bounds and shadow lines halved (the PC
  stores half), collision and lighting keys as the PC's flags; sprites
  from the 128-px atlas cells; the sky plane blended over the sky colour;
  fog colours as the PC's `0x00BBGGRR`; volumes from 0-1 to 0-255.
- The mobile games blend by alpha where the PC keys colour 0 on flagged
  faces: faces over see-through texels get the PC's see-through flags, and
  32-bit TGAs keep alpha (unless it is all clear) — this also reaches the
  mobile animals import.
- The mobile trophy room is its own map (an open field), not the PC's room;
  Ice Age's area 2 reuses Dinosaur Hunter's area 6 terrain with its own
  look. Both kept as the APK has them.

## 2026-10-31 — Trophy room start; Triassic's "-ERROR-" area kept

- **Trophy room start.** Both Modder's Edition engines start the hunter at
  the original's door (76, 70): the modernized fork hard-codes it, and ME
  1.2 reads `trophyPlayerX` / `trophyPlayerY` from `common {}` (every
  shipped `_RES.TXT` says 76 / 70). So our start was already the ME's. We
  now read those two keys too (`mee::Tables::trophy_start`, PC / 3DS /
  Wii U), so a game that moves them is followed; without them, 76, 70.
- **Triassic's 8th area is called "-ERROR-" on purpose.** Its
  `AREA8.TXT` reads "-ERROR- / Error 4052: This data file is missing or
  corrupted.", with a blank picture and, in the MEE version, a "Rank:" line
  that decodes (letters as numbers) to "FLEE WHILE YOU CAN"; the readme
  calls it the mystery 8th map. It's the author's, so the menus show it as
  written.

## 2026-10-31 — "All dinos huntable"; Wii U map dots and teleport button

Owner's requests after the console test.
- **"All dinos huntable"** (PC Options > Game, 3DS Settings, Wii U
  Settings), **off by default**. Off: a modded game's roaming add-ons
  (huntable AI, no menu slot: Suchomimus, Manospondylus) aren't listed, so
  they are met where their makers put them; on: listed after the menu's
  animals and hunted by their own slots, as before. This changes the
  default: until now roamers were always listed.
- **Consoles: roamers not picked now come on their own maps.** The 3DS and
  Wii U loaded a roamer only when picked (memory), so off would have hidden
  them entirely. A hunt now also loads the unpicked roamers whose tables
  spawn them on its map: on the 3DS as far as the pack's memory figures
  allow after the picks (`Setup::native_roamers`; the menu's memory check
  leaves them out, so they never block a hunt), on the Wii U before the
  ambient animals while model slots last. Not in survivals or the trophy
  room. The PC loads every character, so it already did this.
- **Wii U menu order**: roamers come after the menu's animals (by price
  within each), as on PC, so the list shrinks from the end when the setting
  is off. A saved pick by position may move once.
- **Wii U GamePad map dots**: on a whole-area view (zoomed out, or the TV
  map alone) an animal is a disc 9 texels across on an 11-texel dark rim
  (about 4 and 5 GamePad pixels; it was 3 texels, about 1.5 pixels, on
  green ground). Zoomed in they stay 3x3 texels (about 6 pixels).
- **Wii U teleport confirm**, as the 3DS: a tap on the map marks the spot
  with a yellow ring and shows a TELEPORT button under the map's middle;
  tapping it starts the 5 s countdown, a tap elsewhere on the map moves the
  spot. Switching the GamePad to the game view or restarting drops it.

## 2026-10-31 — Owner's console test: Gojirasaurus, the ME trophy room, the 3DS trophy room, a Mandibles stall

- **An AI the original engine lacks runs as the one its clips fit.**
  Carnivores Triassic's Gojirasaurus is AI 19, a slot its patched exe added;
  we ran unknown AIs as nothing, so it stood still, never fell when shot,
  and its body still killed the hunter. Its model has the T-Rex's ten clips
  in the T-Rex's order (run, walk, roar, swim, two looks, two smells, death,
  kill), so the patched exe's AI must have been a T-Rex one. Now an AI
  number outside 0-6 / 10-18 in original rules (`Species::stock_ai`) runs as
  the original huntable AI whose layout its model has: as many clips or
  more, a clip named as a death at that AI's death index, a hunter's first
  if `danger`, an exact clip count first; none fits: it stands, as before.
  `info.ai` stays its identity (menu slot, call, radar, placement): the
  character's `ai` is what it runs as, and calls and the target bit read the
  species' number. Dialect species (`mee::tune`) are unaffected: the
  dialect has AIs past 18 of its own. Played alone on PC, 3DS and Wii U;
  the combined game already converted it (`standalone::to_dialect`).
- **Empty menu pictures are drawn from the model.** Triassic's `DINO10.TGA`
  is an empty frame (the original shows a blank too). A picture whose middle
  half is one flat colour (`portrait::blank_picture`; 655 animal pictures in
  the owner's mods: real ones vary there by 12 levels or more, empty ones by
  1) is replaced by the model's portrait, as roamers' are: the Wii U menu
  and the 3DS cook (`C2RS/MENU/DINOn.TX`). Deviation from the original, for
  a picture its author never made.
- **The Modder's Edition trophy room uses the map's landing cells.** The
  dialect's `tropPos` indexes the map's own `OMap == 254` cells: the engine
  dropped the original's fixed 24-stand ring in trophy mode
  (`Resources.cpp`, the ring commented out). We loaded the ring for every
  trophy room, so `tropPos` picked ring cells: trophies stood in the
  original room's 66-87 square, a corner of the ME's bigger room (20 cells,
  52-102 x 64-114), on its paths. `Area::marked_landings` keeps the map's
  cells; dialect spots stand on them (the ring if a room has none). Original
  games keep the ring.
- **3DS trophy room fits the memory.** It loaded a model for every species
  on display; with add-ons that is up to 24 big animals, past what the menu
  allows any hunt, and it crashed on every modded pack. Species now load by
  stand while the pack's `cost.` / `heap.` figures fit (as the menu checks a
  hunt); a trophy whose species doesn't fit isn't shown (kept in the save).
  `place_trophies` skips species without a model, as `spawn` does.
  `c2-cook --check` now opens the trophy room too (every stand filled).
  Not yet tested on hardware.
- **Wii U: a scenery window too big for the buffer shrinks.** In a dense
  Mandibles jungle the 149x149-cell window passed the 1,048,576-vertex
  buffer; the app then streamed every visible object each frame (~120 ms a
  frame, ~7 s while crossing it; the owner's "lag spike"). Now the window
  keeps the nearest whole rings that fit 7/8 of the buffer (room for the
  crossings' new objects) and grows back once the whole window fits; a
  window that fits is taken whole, as before. The far rings it drops are
  in the fog.
- Both Wii U golden-hash tests (`wiiu_static_scene`, the resident scenery's
  visible streams) fail on the committed code as well: stale goldens since
  a lighting change, not this work; left for a separate update.

## 2026-10-30 — Wii U: world atlases back to RGBA8; roamers' menu pictures from their models

- **RGBA8 again.** The owner's first console run of the installs (red-high
  R5G5B5A1, `fb289f7`): the world "hella pixelated", animals' skin with
  pixel-sized holes, the gun not drawn. That is what the console reading
  another bit order does: the low colour bits land in the high ones (texel
  noise), and alpha comes from a colour bit, so the cut-out shader drops
  dark texels (most of a dino's skin, all of the dark-grey gun). The low-red
  order before it was also wrong on the console ("as if inverted"), and
  Cemu showed both differently from the console, so the right order is not
  known without a hardware test pattern. The atlases go back to RGBA8 with
  their mip levels, as in `carnivores-mipmaps-v1`, which the owner saw
  right on the console at near 60 fps. The 16-bit packer and its test are
  removed; 720p (L3) and the opaque terrain shader stay.
- **Roamers' pictures.** A roaming add-on (Manospondylus, Suchomimus,
  Anatotitan, Agathaumas in `c2-mee-addons`) has no menu slot, so no
  `DINOn.TGA`, and the Wii U menu showed none. The app now draws one from
  the model when the install opens (`c2_formats::portrait`, the 3DS cook's
  renderer; 357x208 like the originals, on the menu's panel colour), so
  installs stay the original files.

## 2026-10-30 — Wii U: any game as an install; one Wii U Menu entry per game

The Wii U read a fixed base-game roster (15 species, 6 weapons, five areas)
from flat files in `wiiu/apps/carnivores-probe/`. It now reads a game the way
the PC does, so add-ons, the Modder's Edition and standalones work:

- **Installs.** `c2-cook --target wiiu` writes the merged game (base,
  overlays, add-ons, recipe, balance) in the original formats, nothing
  converted: the `HUNTDAT` tree with upper-case names, `FILES.TXT` (the
  app's index; the SD card is read through `c2-vfs` by it) and `INFO.TXT`
  (game name, areas, snowy areas, roaming add-ons, survivals: what the 3DS
  pack's info says). The app (`src/install.rs`) builds its menus from the
  rules the 3DS port uses (Rules / Role / Roam / Pick: vanilla `_RES.TXT`
  and the Modder's Edition dialect alike), so rosters of any size: up to 24
  animals, 12 areas, 8 weapons (a 2x4 GamePad grid), paged calls. c2-core's
  `load` and `mee` modules build `no_std` (feature `portable-load`) for it.
- **One entry per game.** Each install is `wiiu/apps/<name>/` with its own
  `<name>.wuhb`, whose `/vol/content/install.txt` names the folder; the art
  (icon, TV and GamePad boot images) is cut from the game's menu picture as
  the 3DS `.cia` does. Saves and logs stay in each install's folder. An
  `.rpx` can't carry `install.txt`, so it reads the default
  `carnivores-probe`. Built with `c2-wiiu-builder --install NAME --title T
  --sd DIR -- <c2-cook game args>` or the launcher's Wii U tab.
  `stage_assets.py` (the old flat layout) is gone.
- **`c2-formats` at opt-level 1 on the Wii U.** At opt-level 2 or 3 the
  Modder's Edition rules spun forever in Cemu, inside `mee::trophy_spot`
  (the reverse key lookups of a `tropinfo` block; the emulated CPU thread
  at 100%, no panic, no allocation failure). Statically the generated code
  looked right and the host runs it fine, so it is either an LLVM PowerPC
  miscompile or a Cemu recompiler bug; not known which, so the workaround
  goes to hardware too. The crate is load-time parsing; the frame's hot
  code (c2-core, the app) stays at opt-level 3. Revisit with a newer
  nightly or a hardware test of an opt-level 3 build.

## 2026-10-30 — Wii U: the scope zooms; leaving from the menu with HOME

- **Scope.** The original multiplies `CameraW` / `CameraH` by 3 in optic mode
  (`Hunt2.cpp`), and `RenderNearModel` draws the gun with the same camera,
  so the world *and* the sniper's scope frame are magnified. The Wii U drew
  both at 1x: the frame showed as a small square over an unzoomed view. Now
  `Hunt::zoom()` scales the world in the vertex shader (`uZoom`, fog modes
  below 0 only, after the fog distance, so fog and the CPU culling are as
  before; the culling stays wider than the zoomed view, never narrower) and
  the view model on the CPU, widened from 4:3 to 16:9 as the PC does. The
  cross-hairs (`DrawOpticCross`, at the gun's last vertex) are two overlay
  quads, shown by the PC's rule (near the middle of the view).
- **HOME from the menu.** The owner's hang (2026-10-30 log: foreground
  release, EXITING, then nothing): after the loop, the menu waited for the
  GPU with `GX2DrawDone` although WHB's release callback had waited already
  and the system owned the GPU; that wait never returns. The menu now skips
  it when exiting, as the hunt's cleanup already did, and logs its cleanup.

## 2026-10-30 — Wii U: 720p TV world, opaque terrain shader, 16-bit atlases, 32-byte vertices

Four GPU savings for thick jungle, after the mip levels:

- **720p TV world.** The TV's world (sky to gun) is drawn at 1280x720, 2.25x
  fewer pixels, then scaled up (bilinear) onto WHB's 1080p TV buffer; the HUD,
  the overlay and the performance text go on top at 1080p, so text stays
  sharp. The 720p colour and depth buffers live in the memory of WHB's 1080p
  TV depth buffer (fast MEM1, 8.3 MiB, unused once the world is done: the 2D
  layers draw without depth), so no allocation of our own has to follow WHB
  across a foreground release. Only when the TV buffer is taller than 720
  (a 720p or 480p TV draws as before). L3 draws at the TV's own resolution
  for an A/B (overlay line 6, 5th letter S / N; capture `tv_world`).
- **Opaque shader for terrain and water.** `discard` in a pixel shader makes
  the GPU shade before testing depth. Terrain and water never cut out (the
  terrain texels are all opaque; water's flag is 0), so they draw with
  `terrain_opaque.frag`, the same shader without the discard; its
  `DB_SHADER_CONTROL` is 0x10 (early Z) where the cut-out one is 0x50 (kill).
  Same pixels, same draw order.
- **R5G5B5A1 atlases** (reverted the same day, see above). The three tiled world atlases are 16-bit. The
  original's textures are RGB555 widened to 8 bits (`rgb555_to_rgba8`), so
  level 0 comes back exactly; alpha keeps the 0.5 cut. The mip levels are
  still averaged in RGBA8 and then rounded to 5 bits, and so are the Wii U's
  dawn warmth and night vision (the original's `BrightenTexture` also works
  on 16-bit texels). Sky, map, HUD and menus stay RGBA8 (small or CPU-drawn).
- **32-byte vertices.** The fog (colour, and the mode in w) was a third
  16-byte stream with the same value in every vertex of a draw; it is now a
  vertex-shader uniform set per draw, and the seven fog buffers are gone.

Capture schema 11 (`tv_world`, `tv_target=` in the header). The first build
packed red in the low bits and alpha on top (`FMT_1_5_5_5`); on the console
the colours came out scrambled ("as if inverted", owner, 2026-10-30).
`GX2_SURFACE_FORMAT_UNORM_R5_G5_B5_A1` is OpenGL's `5_5_5_1` (red in the top
five bits, alpha the lowest; Cemu maps it so), the low-red order being
`A1_B5_G5_R5`: the texels are now packed red high, alpha low.

## 2026-10-30 — Wii U: mip levels for the world's atlases

The Wii U is GPU-bound in thick jungle (43-50 ms frames, ~29 ms of it waiting
for the GPU, at 1920x1080). Its three world atlases (terrain, scenery,
animals and guns) were 2048-wide RGBA8 with one level, so distant trees and
ground read scattered texels from main memory for every pixel. They now carry
five levels (to 128 wide), built on the CPU at load and checked by reading
every level back (on a mismatch, the linear atlas is drawn as before). The
sampler reads bilinear from the nearest level, the same four reads per pixel.

This follows the original: `MIPMAP = TRUE` by default (`Game.cpp`), and the
D3D renderer swaps to half-size textures beyond 10 cells for the ground and
12 for models (`renderd3d.cpp`). The GPU picks the level per pixel instead
of per triangle at a fixed distance. Cut-out texels (leaves) average their
colour over opaque texels only and keep the 0.5 alpha cut, so the distance
shows no black fringes; very distant foliage may thin a little.

The linear atlases (40 MiB) are freed once the tiled ones pass. R3 turns the
levels off in a hunt for a same-session comparison (overlay M / F; capture
`tiled_atlases` 2 / 1, schema 10).

## 2026-10-30 — Wii U: warmer dawn, the PC's map on R, map settings, button hints (Wii U and 3DS)

Dawn on the Wii U is tinted warmer than the original's slot-0 light map: the
world texels and fog are scaled by (282, 266, 210)/256 (`DAWN_TINT` in
`lib.rs`), as the owner found the dawn too pale on a TV. This is a Wii U-only
look; the PC and 3DS draw the original's dawn unchanged.

R now draws the PC's map over the TV view (`MAPFRAME.TGA` with the area's
overview at (11, 23), centred, at twice the original's size on 1080 lines)
instead of switching the TV to the GamePad's full-screen map. Settings gain
the PC and 3DS options: "Map look" (the original's green dotted range and red
hunter, or the mobile game's yellow frame, line and view cone; mobile is the
default as before) and "Teleport" (off by default). With teleport on, a tap
on the GamePad map starts the core's teleport (5 s, then a minute's
cooldown) straight away; the 3DS asks for a confirm tap because its map is
small, the GamePad's is not. A button on the GamePad map zooms out to the
whole area and back.

"Button hints" (off by default) shows the controls along the bottom of the
view as the PC's hint bar does: on the Wii U in the overlay, on the 3DS on
the top screen (two lines, following the crouch-button setting). They hide
over a notice, a question, the pause, the map and the binoculars' readout.

## 2026-10-30 — Wii U: trophies, kill notice, survival, trophy room, exit prompt

The Wii U had no way to leave a hunt but HOME, so nothing could be kept. Now
+ is the original's Esc (the exit prompt; the residency diagnostic it was
went, as the owner pressed it looking for a pause and got 7 fps) and D-pad
Right the pause, the owner's layout: A leaves, B stays, Y restarts unsaved.
Leaving writes `trophy00.sav` in the original format, with its character
numbers (the hunter first; this port keeps him last, so +1 on save and -1 on
load) and the original weapon numbers (the hunt keeps carried slots;
converted when the trophy is taken), so a save moves between PC, 3DS and Wii
U. Kills go to `trophy00.rec` (`c2_core::record`, now built without std, as
is `profile`) on leaving or dying, as the PC does. The kill notice and plaque
are the PC's (its layout and text, `TROPHY_G.TGA`), drawn by Rust into a
small texture as the menus are and alpha-blended by the GPU. Survival uses
the core's (`SurvivalOptions::pick`, at most 8 a wave); the trophy room the
core's `place_trophies` with every species already loaded.

## 2026-10-30 — Time of day: slot 0 is dawn, slot 1 is day (all platforms)

`TimeOfDay` numbered `Day = 0, Dusk = 1`, and the menus map Dawn to `Dusk`
(entry "Menu mapping" below), so Dawn loaded slot 1 and Day slot 0. The
original says slot 0 is dawn: `Game.cpp` gives `OptDayNight` 0 the low sun
(`Sun3dPos.y` 2048, shadow 0.7) and 1 the high one (4048, 0.5); the menu's
`DAY1.NFO` is "Hunting time: Dawn"; in all five areas light map 0 averages
~150 against ~225 for map 1, and sky 0 is the warm one; the mobile
`survivalDTM` and our dialect mappings (`hunt_view.rs`, `rules.rs`) already
number dusk 0, day 1. The owner noticed on the Wii U that Dawn looked like
the normal game. Now `Dusk = 0, Day = 1` (the name "dusk" kept; the menus say
Dawn), with `sun_pos` following. Every lookup goes through `time as usize`,
so PC, 3DS, VR and Wii U all change; the 3DS packs' `SKY0..2.TX` are by slot
and need no recook. Supersedes "day, dusk, night" in FORMATS.md.

## 2026-10-30 — Wii U: the view model gets its own depth slice

The gun was drawn with depth off and clip-space z = 0, so its triangles
painted over each other in file order: the double-barrel's shells showed
through the stock while firing (all guns but the crossbow) and the pistol's
arm showed through the hand. As on the 3DS (`C3D_DepthMap(-0.02, 0.98)`), the
world is now drawn into depth 0.02..1 and the gun into 0..0.02 (by viewport),
with its own depth test and writes; its vertices get real depth over
1..4096 camera units (`hunt_setup::GUN_NEAR`/`GUN_FAR`). A host test checks
every frame of every weapon animation fits (the farthest vertex is 589 units
ahead; parts behind the camera are clipped as before).

## 2026-10-30 — Wii U: HD menus drawn in Rust; every hunt option

The owner found the Wii U menu low quality: a 512x256 texture (the 3DS's
size), a 5x7 font and point sampling. Asked to choose, they kept the 3DS
design (hexagon grids, time icons, gear) over recreating the original
800x600 screens as the PC does, and asked for every option the core has.

- The menus moved from C to Rust (`wiiu-ver/perf-probe/src/menu.rs`, drawing
  in `src/ui.rs`), so the host tests can drive and render them. C passes
  buttons and touches and shows two textures: 1920x1080 (TV) and 854x480
  (GamePad), drawn from one 1280x720 layout, redrawn only on change. Scaled
  pictures are cached; the TV redraw is ~4 ms on the PC (from 22).
- Text uses the console's system font (`OSGetSharedData`, read at runtime,
  nothing bundled), rasterized with `ab_glyph`; without it (an emulator
  without system fonts), the 8x8 `font8x8` font, smoothed.
- New: dawn/day/night (night: the night sky and light map, and night vision
  on the world's atlases), camouflage, cover scent, double ammo,
  tranquilizer, observer mode (no weapons), run speed, ambient animals,
  metric/US descriptions, and Exit. The original descriptions
  (`MENU/TXT`) and EQUIP1-4 joined the install (143 files).
- The picks and settings persist in `settings.txt` beside the app.
- The two-second blue/magenta display check before the menu is gone (the
  hardware review called it temporary); the display re-enable calls stay.

## 2026-10-30 — Wii U: resident terrain and water; scenery updated per crossing

The resident-scenery capture (`wiiu-ver/perf-probe/hardware-logs/2026-10-30-resident-scenery-results.md`)
showed turning frames bound by CPU-projected terrain (~13 ms) and water
(~4 ms), and every cell crossing rebuilding ~190k scenery vertices (~106 ms
frames). With residency on (PLUS):

- Terrain and water are written in world space once into the existing
  148x148-cell buffers and projected by the shader, like scenery. Slots are
  toroidal (cell mod 148), so a crossing rewrites only the entering row or
  column; 4x4-cell blocks are culled with a sphere around everything they
  hold and drawn as merged ranges. That draws ~17% more terrain triangles
  than per-cell culling (all off-screen), and a host test checks every
  triangle the CPU path drew is still drawn, on all five maps.
- Fog mode -4 (world space, terrain fog start 11366.4) was added to
  `terrain.vert`; -3 (CPU-projected) remains for the PLUS bypass.
- A crossing now writes only the scenery objects that entered the window,
  into the gaps left by objects that went out of it (exact size first: the
  models repeat), and drops the ones that left. Scenery is no longer
  strictly in the original near-first order between rebuilds. Blending is
  off, so only equal-depth ties can differ; objects are kept sorted by
  buffer position so visible neighbours still merge into one draw.
- The scenery buffers grew from 524,288 to 1,048,576 vertices (48 MiB with
  fog, from 24). The second capture showed a full rebuild every ~13 s in
  Manya Jungle, and measuring every cell showed a third of AREA4's windows
  (up to 742,053 vertices) and parts of AREA1, 2 and 5 never fitted, so
  they used the old per-frame path. Now every window fits; a host test runs
  6,400 jungle crossings with one rebuild.

## 2026-10-29 — The README for GitHub; the roadmap kept locally

Before publishing (owner's request), `README.md` became the public page:
why the project exists, each platform's state, and how to install the PC,
3DS and Wii U versions from the command line or the launcher. The design
spec that was README §1-§6 and §8 moved, with its numbering, to
`docs/DEVELOPMENT.md`, so "§N" references elsewhere point there (older
entries below that say "README §N" mean the same sections). The roadmap,
milestone status and known issues (README §7 and Status) moved to
`TODO.md`, which is gitignored: it's the owner's working list.
`DEVELOPMENT.md` §7 keeps a table of milestone names, since code comments
cite them ("M13").

Also: CI installs the ALSA and udev headers (kira and gilrs need them on
Linux), and `c2-parity` gained the `teleport` hunt option it was missing.

## 2026-10-29 — PC VR: the hunt setup on the panel; the panel drawn on the CPU

HUNT on the VR main menu now opens the PC's hunt setup screen
(`MENU2.TGA`, its lit version, `M2_MAP.RAW`) with the game's own area and
animal names, prices, pictures (`PICS`) and texts (`TXT`: areas, animals,
`DAY1-3.NFO`, `OBSERVE.NFO`), laid out as `c2-pc menu.rs` lays them out.
Offered: the area, the animals (several), dawn / day / night, observer
mode, BACK and HUNT. Weapons and equipment (marked "Not in VR yet"), fog
and the tranquilizer are dimmed, not hidden, so the screen stays the
PC's. Hunts cost nothing: VR has no account yet. A hunt starts at one of
the area's landing spots; an observer's hunt places the original's random
mix (as `c2-pc launch_hunt`), otherwise the picked animals are the targets
and can kill you, which returns you to the camp menu after the original's
12 seconds.

This needs text, so the panel's picture is now drawn on the CPU (`canvas.rs`)
at twice the menu's 800 x 600, with the PC's proportional 8x8 font
(`font8x8`, as `c2-pc hud.rs`), and uploaded only when it changes; the
shader just shows it with the pointer dot. That replaces the main menu's
one-shader drawing (entry below); a canvas is simpler than a text pipeline
and costs nothing while the menu is still.

The pad moves a gold focus box: up and down a list go row by row (it
scrolls); otherwise the nearest thing in line with the focus that way
(sharing its rows, or its columns), else the nearest within 45 degrees;
nothing further off, so BACK's left is nothing rather than DAWN. A or +
takes, B goes back. Checked off the headset by drawing the canvas from the
real game data to pictures and stepping the focus through every item.

## 2026-10-29 — PC VR: animals, in an observer's hunt

HUNT in the headset now runs `c2_core::game::Hunt`, the PC's own
simulation, ticked every 10 ms as `c2-pc hunt_view.rs` does, with the
hunter put where the head is each tick (and `alpha` from the head's
heading; no controls, the sticks move the head). As a first step it is an
observer's hunt (`-observ`): animals are placed, roam and feed, but ignore
the hunter, and there are no weapons or calls, so the AI and drawing can be
judged before shooting comes in. With no hunt setup screen in VR yet,
every huntable species is a target (placed as the original places
targets), at the default density.

Characters are drawn by the PC's `model.wgsl` (`animals.rs`, sharing the
objects' pipelines and set): each frame every character in view range is
posed (`dino::pose`, as `c2-pc dinos.rs`), its faces expanded into one
per-frame vertex buffer, one instance each, a texture layer per `.CAR`.
Ticks and 120 Hz frames don't line up, so each character is drawn between
its place before and after the last tick (the PC does this for its camera
only); poses aren't blended. The trophy room is still empty (trophies need
the player's save), and the ship isn't drawn.

## 2026-10-29 — PC VR: trusting the floor less; a recenter button

On the first menu run Monado's PS VR2 put the standing owner's head 0.86 m
above its floor, which passed the old 0.6 m check, so the world was too
high ("like how it was before"). A floor under 1.2 m below the head is now
taken as wrong (the head as standing eye height); the game is played at
standing height anyway. The pad's right stick click recentres any time
(standing height from the head, and the menu in front again): `c2_pad`
gains a VR-only `Recenter` action. The panel was raised twice at the
owner's word: its middle is 0.25 m above the eyes (it was 0.15 m below).

## 2026-10-29 — PC VR: the main menu on a panel in the camp

The owner's design: you start in a corner of the first area, the abandoned
military camp, with the PC main menu standing where you face at launch;
point with a controller or use the D-pad, a yellow box on the pick, A to
take it. The camp is AREA1's man-made cluster around cell (645, 292): the
satellite dish (objects 22-24), the bunker and huts (25-31). The head is put
at (645.5, 302.7), looking north to them.

The panel draws the game's own screen (`MENUM.TGA`, `MENUM_ON.TGA`,
`MAIN_MAP.RAW`) in one shader, not by re-running `c2-pc`'s wgpu menu: the
pictures are an sRGB texture array (so no colour conversion), the hit map an
integer texture, and the pick (lit, gold box), the dimmed items and the
pointer are push constants. Only what works in VR is offered (Hunt, Trophy,
Quit); the rest are dimmed rather than hidden, so the screen is the PC's.
The name and account plaques are empty (no text drawing in VR yet).

It stands in the tracking space, not the world, and walking and turning are
off while it shows, so it can't be walked away from. It's drawn last with
no depth test, so camp objects never cut it. Controllers point with their
aim pose and select with the trigger; the gamepad's D-pad up / down (crouch
/ next call in the hunt) and the left stick step through the items, A or +
takes one.

Scenes can now hand over to another (`Scene::next`: stay, quit, load): the
frame loop waits for its frames, frees the old scene's targets and the
scene, and builds the new one on the same swapchain. HUNT stays in the camp
scene (the panel goes, the sticks walk); TROPHY loads `TROPHY.MAP` (start
cell (76, 70) as on PC), and leaving it loads the menu again. `-` quits only
in the menu (`Scene::handles_back`); elsewhere it and `+` go back to it.

## 2026-10-29 — PC gamepad: menu pointer, button hints, the teleport map
- Menus: a drawn pointer (`c2-pc pad_cursor.rs`; Wayland lets no program
  move the system one) fed to the menus as the mouse, so every screen
  takes it unchanged; A clicks (held: held), B is Escape, + is Enter; the
  mouse hides it. "A Select  B Back" shows bottom right meanwhile.
- Hints follow the device used last (pad or keys/mouse). The exit prompt
  (A leave / Y restart / B resume; keys Y / R / N), pause and the teleport
  map always show theirs; Options > Controls "Button hints" (off by
  default, the original's look) adds map, binoculars, switch gun, jump,
  crouch, from the player's bindings for the keys.
- Teleport map: D-pad 64 cells/s (the owner found 40 slightly slow), right
  stick up to 160 (curved), ZR marks, A goes; meanwhile the D-pad and A
  don't crouch, change call or jump.

## 2026-10-29 — Gamepads: a `c2-pad` crate (gilrs) for PC and VR
The owner asked for native gamepad support on PC and in VR. `gilrs` is the
README's named choice; a small shared crate (`c2-pad`, a layout change)
reads every pad as the game's actions so `c2-pc` and `c2-vr` agree.
- Layout: the Wii U plan's, so the console-style frontends match. Face
  buttons by position, Nintendo style (A right = jump, B bottom = run, X
  top = call, Y left = next weapon).
- PC hunt: the left stick walks past a third of the way (the hunt's
  movement is key-like; speed is the run toggle), the right stick adds to
  the mouse look (900 px/s full over, squared for fine aim, scaled by the
  mouse sensitivity), D-pad up toggles crouch; with the exit prompt up, A
  is yes and B no. Menus and the weapon pick screen still need the mouse:
  they point and click, and Wayland lets no program move the pointer (a
  drawn pad cursor would be next).
- VR: the left stick walks, the right stick snap-turns, − quits.
- Pads `gilrs`'s database lacks get their raw codes guessed; `c2-pad`
  carries SDL-format lines for such pads (the owner's PowerA Nano: the
  database's PowerA Core line under the Nano's id, checked against its
  evdev events) and gilrs reads `SDL_GAMECONTROLLERCONFIG` for more.
  `cargo run -p c2-pad --example pad-events` / `pad-state` show what a pad
  sends and what the game reads.
- `c2-pc` sets `HuntOptions::distant_ai` off (the Wii U's staggered far AI;
  the field came with the Wii U work and left the PC build broken).

## 2026-10-29 — PC VR terrain: the PC's WGSL through naga; scale; gamma
- `c2-vr`'s area scene compiles `c2-pc/src/shaders/common.wgsl` +
  `terrain.wgsl` (read with `include_str!` across the crates) to SPIR-V with
  `naga` 30 (the version wgpu already uses; `wgsl-in`, `spv-out`), at start,
  so the terrain is drawn by one shader on PC and in VR. Descriptor sets
  follow the WGSL groups. Its own fragment entry (`shaders/terrain_vr.wgsl`)
  is `fs` plus an sRGB decode: the PC renders in gamma space into a
  non-sRGB surface, the headset's images are sRGB.
- Scale: `UNITS_PER_M` = `HEAD_STAND` (220) / 1.7 m, so a standing player
  sees from the hunter's eye height; the tracking floor sits on the ground
  under the head (eased).
- Each scene implements `c2_vr::scene::Scene` (render pass, per-eye targets,
  recording); `xr` keeps the session and frame loop.

## 2026-10-29 — PC VR: OpenXR with raw Vulkan (`openxr`, `ash`), unsafe in one module
The owner approved the `openxr` crate. `c2-vr` draws with Vulkan through
`ash` 0.38 (already in the lock through wgpu), not wgpu: OpenXR's
`XR_KHR_vulkan_enable2` has the runtime create the Vulkan instance and
device, which wgpu 30 can't adopt without its `hal` layer; for a first
scene raw Vulkan is less code and less risk. Revisit when the game's
renderer comes to VR (share `c2-pc`'s wgpu renderer via `wgpu-hal`
interop, or port it).
- `openxr` with its default `loaded` feature: the loader is opened at run
  time, so `c2-vr` starts without one installed and says so.
- `unsafe_code` is denied workspace-wide; `c2_vr::xr` allows it (FFI handles
  between OpenXR and Vulkan). Nothing else in the crate uses it.
- Each eye is drawn into its own swapchain layer (two render passes) rather
  than multiview, so no multiview feature is needed; the test scene is one
  fragment shader tracing each pixel's ray (no vertex buffers, no depth),
  its eye pose and tangents in push constants (96 bytes).
- Shaders are GLSL in `crates/c2-vr/shaders/`, compiled with `glslc` and the
  `.spv` committed (our own code), so building needs no shader compiler.
  Recompile both after editing: `glslc fullscreen.vert -o fullscreen.vert.spv`,
  `glslc -O test_scene.frag -o test_scene.frag.spv`.
- Tracking space: stage (floor at 0) where the runtime has it, else local
  with the floor 1.6 m below the start. Controllers: grip poses and a quit
  button suggested for the simple, Index (B), Touch, Vive and WMR profiles.

## 2026-10-29 — PC VR first draft: `c2-vr` in pc-ver, PLAY IN VR in the launcher
The owner chose to keep PC VR inside `pc-ver/` (`crates/c2-vr`, its plan
moved from `pcvr-ver/gameplan.md` to `crates/c2-vr/GAMEPLAN.md`) rather than
a workspace of its own. It is a separate binary from `c2-pc` so the flat
game never links OpenXR or needs a headset. The launcher's Play tab has
PLAY IN VR beside PLAY; it runs `c2-vr play` with exactly `c2-pc play`'s
arguments (unknown options ignored), so the game and mod workflow stay the
same in either mode.
- No new dependencies yet (README §8 asks first): the active runtime is
  found as the OpenXR loader finds it (`XR_RUNTIME_JSON`, XDG config dirs,
  `/etc`; the registry on Windows via `reg`), reading the manifest's name and
  library. The loader stays the final word once `openxr` is added.
- Until the renderer exists `c2-vr play` stops after its checks with a
  plain message, and the launcher runs it as a waited-for step (not
  launched) so its findings land in the log.

## 2026-10-29 — Launcher: a Wii U builder (base game only, the rest placeholders)
`c2-launcher --bin c2-wiiu-builder` (and a "Wii U" tab in the full launcher,
off until Settings > "Show the Wii U section") sets up a Wii U install the
way the 3DS builder does: same game folder, overlays, add-ons and standalones
tabs. It lives in `c2-launcher` beside the 3DS builder rather than under
`wiiu-ver/`, since it is the same app (one `Mode` more); the Wii U app itself
stays in `wiiu-ver/`.
- What it builds today is what the Wii U app reads: the original game's
  files as they are (no cooked pack, no balance), flattened into the fixed SD
  folder `wiiu/apps/carnivores-probe/` (`main.c`). The launcher can output
  `carnivores-probe.rpx` for Homebrew Launcher or package that RPX as
  `carnivores-probe.wuhb` for Aroma using devkitPro's `wuhbtool` from
  `wut-tools`. The game files remain beside the executable because the
  current runtime reads them from that SD folder. The file list
  (`c2_launcher::wiiu::assets`, 143
  files) mirrors `wiiu-ver/perf-probe/stage_assets.py`; change both together.
  (Superseded 2026-10-30: installs cooked by `c2-cook --target wiiu`.)
  Files are found in any case. A base that isn't plain Carnivores 2 (Ice Age,
  a Modder's Edition style game) is refused for now.
- Add-ons, overlays, standalones, Ice Age, APK imports and balance show as
  greyed "not on the Wii U yet" lines; the lists the user sets up are
  kept, so the build can use them once the port reads them. The install name
  is fixed until the app reads its folder from where it was started.
- The Wii U builder has no Balance tab (nothing would apply it).

## 2026-10-24 — PC: one kill notice
After a trophy kill the PC showed the original's plaque (`TROPHY_G.TGA`)
and the kill box added in M10 (after the 3DS's). The box now shows only
when there is no plaque (tranquilized, or no trophy for that animal).

## 2026-10-24 — The mobile game's radar and teleporting (options)
- **Mobile radar** (PC Options > Video, 3DS Settings "Mobile map"): the map
  gets a yellow frame, its view range circle in yellow, and inside it a
  yellow slice for what the hunter sees (the camera's width: 77 degrees on
  PC, 90 on the 3DS's top screen), its edge rounded along the circle; no
  heading tick.
- **Teleport** (PC Options > Video, 3DS Settings): pick a spot on the map,
  shown as a circle, then confirm, as the mobile game asks (PC: with the map
  open the mouse moves a marker, a click puts the circle, Enter confirms;
  3DS: tap the map, then Confirm; its zoom moves to a corner button). After
  5 s (a countdown on
  screen) the hunter stands on the nearest dry, reachable cell; then a
  minute's cooldown. Not in a survival (its waves come one way) or the
  trophy room. Core: `game/teleport.rs`.

## 2026-10-24 — Owner's requests: survival, profiles, map edges, PC map heading
- **Survival**: unlimited ammunition in every kind (was custom and modded
  only); wave animals start at 3 health at most (`WAVE_HEALTH`): the
  original's shotgun is 6 pellets of 1, so a solid blast or two glancing
  ones kill; a rifle still kills at once.
- **3DS menu**: a survival's top screen says "Survival" and lists no gear;
  "Hunter" is "Profile". The new-profile keyboard's OK never lit: ctru-rs's
  `set_max_text_len` also sets fixed-length validation, so a name had to be
  exactly 20 letters; now any non-blank name up to 20.
- **Map edges**: the hunter is held to cells 36..980 (`CheckCollision`);
  animals walked, spawned and aimed out to cells 4..1018, out of his reach
  behind that invisible wall. They now keep to the same box
  (`collide::WALK_CELLS`), a deviation from the original.
- **Survival fence** (classic and modded, the ones with a spawn box): wave
  animals keep to the ground between the box and the hunter, the cells
  reachable from him without climbing more than 4 height steps above the
  highest point of the lowest way to the box (minimax over the map's
  heights, 40 cells round both). On Mount Ravan that is the ravine floor:
  they can't run up its walls, the way on is straight at the hunter. One
  stepping off is put back and pointed on; the way-finding and spawn spots
  keep to it. "Ours" (spawning round the hunter) has none.
- **PC map heading**: Options > Game "Map: where you look" (off by default):
  the 3DS map's tick on the PC map.

## 2026-10-24 — Menu animals marked by `overwrite charN`
One game marks its menu animals not with `callNo` (it writes `callNo = -5 1`,
which the engine reads as -5: answers no call) but by an `overwrite charN`
block that gives the picked animal its radar mark and target spawns; its
models are set per map (`overwrite areaN { file }`, `blank.car` elsewhere).
Combined, those blocks are tied to the game's own maps, so the animal picked
on another game's map didn't come and the radar showed nothing (PC and 3DS).
- `c2_formats::mee::menu_slot`: `callNo` when 0 or more, else (huntable
  AIs only) the slot of its `overwrite charN`. The 3DS's roles, the cooker's
  figures, the roaming add-on lists and the picked-anywhere rule use it.
- `c2_core::mee::read_picked_anywhere`: a picked animal joining another map's
  targets gets `radar = TRUE` too, and a placeholder model (`blank.car`)
  becomes the first of its maps' models.
- The 3DS roaming add-on list in the pack (`roam.N`) is the cooker's, so
  the menu opens without resolving every map.

## 2026-10-23 — The owner's 3DS hardware test: fixes; one pack for a combined game
- **Gyro aim** (stealth crouch): 1:1 with the console was too twitchy. Now a
  2.5 °/s deadzone (hand tremor) and a setting, *Gyro aim* 25/40/60/100 %
  (default 40 %).
- **A dialect ambient's `callNo`** is 0 when not given, as the engine reads
  it, so every ambient counted as the first menu animal (green on the radar
  whenever that one was hunted). `Hunt::call_bit` is `None` for a dialect
  animal outside the huntable AIs (10-29); `radar = TRUE` still marks one.
- **Dialect scopes**: `optic` is the zoom (`atof`, `CameraW *= Optic`), not
  on/off with the original's 3x; `cross` (default off) draws the cross-hairs,
  also without a scope; `unzoom` drops zoom and cross while drawing, hiding,
  reloading. Original data keeps 3x and its cross.
- **Survival spawn spots**: a box made for the mobile maps takes in the PC
  maps' mountain sides. Spots with a walkable way to the hunter (the waves'
  flow field, where it reaches) within 1536 units of his height are tried
  first; then the old rules.
- **Every 3DS survival goes through the hunt options** (run speed, ambients),
  as the owner asked; classic and modded used to start from the title.
- **A whole combined game as one 3DS pack** (the owner's "all of them"):
  an ambient whose tables spawn it only on other maps (a combined game ties
  each game's ambients to its own maps) isn't loaded, and the cooker's per-map
  figures count only that map's (from about 46 to 23 MiB heap a map); menu
  picks, targets and carried weapons are `Bits` (the menu stopped at 64
  animals, targets at slot 117, weapons at 32); roamers take slots after the
  menu's own; the grids page (< > on the bar, D-Pad) and pictures load for the
  page shown (21 MiB of them in all).
- **PC roaming add-ons are pickable**: a dialect game's roamers are listed
  after its menu animals and hunt by those slots (`c2_core::mee::roamers`,
  `pick_roamers`), as on the 3DS.
- **Combining**: map files in a folder under `AREAS/` (a maker's spare copies)
  are not the game's maps; one standalone's backup replaced its real map.
- Menu: the settings file and save are written only when changed.

## 2026-10-23 — Fixes from the first 3DS baseline run
- **Doubled slashes in paths** (`ANIMALS/X//Y/m.car`, written so by one
  standalone): Windows reads them as one, so the VFS key drops empty and
  `.` parts (`c2_vfs::key`). Those models were left out of 3DS packs (the
  pack check reported them on every hunt).
- **A dialect game without spawn tables, played alone** (one standalone
  uses the dialect's animation keys but its own engine's placement): no
  animal came. `c2_mods::vanilla` adds a layer (`standalone::spawn_layer`)
  with the Modder's Edition's three default spawn groups (ambients, random
  roster, picked), each ambient in the first, each huntable in the second
  and, picked, the third (`overwrite charN`, its menu slot as `callNo`).
  Entries with their own spawn blocks are left as they are.

## 2026-10-23 — `.cia` art from the game's own menu picture
- Owner's request: when no icon or banner is picked, they are made from a
  game's main menu picture (`MENU/MENUM.TGA`) on the player's machine, at
  build time; nothing is kept in the project. The banner (256x128) is its
  top band at 2:1 below the name / account bar (the logo and the menu's
  dinosaur); the icon (48x48) a square round the dinosaur (centre at 70%
  across, 45% down; every menu checked has it there). Box-filtered down.
- Which game: the 3DS tab's "from" choice: the base game (default), any
  standalone in the list, or plain placeholders. A picked file still wins.
- Tried and dropped: the last animal's menu picture as the icon (one game's
  is a camouflage pattern) and the middle band as the banner (cut the logo).

## 2026-10-23 — M16: standalones in the launcher
- **PC**: the Add-ons tab lists standalone games (a folder each, as
  extracted; on / off); Play passes the enabled ones as `--standalone`, so
  they are combined beside the base (the overlays and add-ons as before).
- **3DS** (owner: one pack per standalone): the builder cooks
  `<game>.c2pk` from each enabled standalone's game folder ("A pack per
  standalone game" in the 3DS tab, on by default), beside the original and
  add-ons packs; the app's pack chooser picks one at start, each with its
  own save. Checked: an original-engine standalone cooks and passes
  `c2-cook --check`.

## 2026-10-23 — M16: standalone recipes
- A recipe lists `[[overlays]]` (releases copied over the base game, the
  Modder's Edition) and `[[standalones]]` like mods: id, credit, URL, folder
  hint and the hash of every data file, by path in the game's folder (the
  one holding `HUNTDAT`). `[combine] ambients` says how they combine;
  `[[mods]]` are add-ons over the combined game (read against it, with the
  recipe's resolutions and patches).
- Games are found under `--mods` by folder name or id, else by matching
  hashes, their game folder up to five folders down (downloads nest it).
  A recipe listing overlays uses them instead of `--overlay`; that also
  answers add-on recipes needing the Modder's Edition.
- Only the pinned files are checked; the combining reads the game folder
  as it is (a standalone's files are its whole game).
- Checked: a recipe of the Modder's Edition, three standalones (one for the
  original engine, one five folders down) and two add-ons, verified and
  built from a folder of downloads under other names.

## 2026-10-23 — M16: standalone games combined (`c2_mods::standalone`)
- **Owner's choice**: the combining is public, generic code (users drop
  their own standalones in); no standalone is named in public files. The
  3DS keeps one pack per standalone; the PC combines them all.
- **How** (`build`): the base is the game with the Modder's Edition over it
  (its `_MENU.TXT` is required). Each standalone gets the next area numbers,
  huntable and weapon slots (menu pictures, texts, calls renumbered;
  `_MENU.TXT` extended), its files under `HUNTDAT/MODS/<game>/` (weapons as
  `WEAPONS/<game>_<file>`), its characters appended with `areaN` / `charN`
  conditions, `callNo` / `fearCall`, spawn and pack table numbers and
  `hunterAnim` (merged hunter) moved. **Tied**: a game's animals spawn on its
  own maps only (the base's on the base's); `--ambients random` lets
  ambients roam every map. Same-name animals get " (<game>)"; a weapon the
  game already has (same name and model) is shared.
- **Fixes on real data**: models a condition switches to per area
  (`overwrite areaN { file = ... }`) are moved too (they pointed nowhere);
  a menu listing more areas than the game has maps keeps those it has.
- **Original-engine standalones** (`to_dialect`), and dialect-looking ones
  without spawn tables: that engine fixes each AI's animation order, gait
  and placement, so each animal takes the base's same-AI animal's animation
  and movement keys (unless it has its own) and its spawn blocks, its
  "picked" condition moved to the animal's own slot (only the spawn part: the
  donor's score or radar there are its own); the base's spawn and pack
  tables come along. The original's brachiosaur (AI 6; the dialect's 6 is
  the pig) takes the base's brachiosaur. An AI the base doesn't have (a
  patched engine's extra slot, 19) takes a hunter's kind if `danger`ous,
  else a grazer's, with roles from its model's animation names
  (`run`, `wlk`, `die`, `slp`, `idle`, `jmp`, `swim`, `eat`, `roar`...);
  its own health, mass, score and senses stay.
- `c2-pc combine GAME... --base --overlay [--mod] [--ambients] --out`;
  `c2-pc play BASE --overlay ME --standalone DIR...` builds it in the data
  dir (`packs/combined-...`); add-ons over it are kept to the base's maps,
  then the balance file.
- Checked: the owner's 13 standalones (6 dialect, 7 original-engine or
  similar) combine in under a second into 86 areas, 130 huntables and 101
  weapons; `c2-parity mee-sim` places and runs animals on each game's areas.
  Open: a hunter model with another body (one game's) keeps its kills
  unmerged.
- **Past 118 huntables**: picked slots (`mee::Hunt::picked`) and hunt
  targets (`HuntOptions::targets`, the no-call bonus, placement) are a
  512-bit set (`c2_formats::bits::Bits`) instead of a `u128` (slot + 10
  left 118); `MAX_CALL` follows. The 3DS keeps its 64-animal menu and
  converts at the boundary; weapons stay a `u128` (128). Stray entries
  without a name in an original-engine game are left out.

## 2026-10-23 — M9: the wary flyer; the AI families done
- **Survey**: every dialect `_RES.TXT` here (game folders, add-ons, the
  APK imports) uses AI 0-6, 10-27 and 30-35, all ported already. None uses
  28 (Titan), 29 (Micro), 36 (wary flyer), 8 (poacher) or 9 (dog).
- **Wary flyer** (`AnimateWaryDimor`, 36; manual 1.2: "Wary Flyer AI",
  needs `hearK` / `lookK` / `smellK`): the flyer of `mee_flyer` plus
  alarm. Alarmed by `CheckAfraid` (a sniffer: state 2), its pack, or the
  hunter within 812 (5-10 s); it flies straight away weaving
  (`tGAIncrement` 2), scared 15-20 s while he is within 2048, calm past
  4096 unless its pack is alarmed (then a target 4048 off). Its
  `alarmCall` sound plays once on alarm, then instead of its usual calls
  while alarmed. Placed like the other flyers (at `minalt`).
- **Not ported**: Titan is in the upstream source (`AnimateTitan`) but
  marked unfinished and not in the manual; Micro's AI is commented out
  upstream (its animals stand still there). Both keep the interim
  original AI (Ceratosaurus, Velociraptor) so a mod using them still plays.
- Checked: a synthetic wary flyer (spooked, calls, flies off, calms);
  `c2-parity mee-sim` over the Modder's Edition and the five other dialect
  game folders we have: no failures, slowest step 0.71 ms.

## 2026-10-23 — Survival modes: classic, modded; ours benched
- **Owner's choice**: the survivals offered are the mobile game's classic
  (from the Carnivores 2 APK; on Ice Age with its stand-ins) and a dialect
  game's own ("modded"). Ours (and its hardcore / custom kinds) is benched:
  the code stays, nothing offers it unless `--survival-modes` names `ours`.
  A game with neither (plain C2, no APK import) has no survival button.
- **One button**: SURVIVAL on the PC main menu and the 3DS title; with more
  than one mode, a chooser (PC over the menu, 3DS on the bottom screen).
  `--survival-modes classic,modded` (`c2-pc`, `c2-cook`'s `INFO.TXT`); the
  launcher's two checkboxes (older saved choices still read: `Ours` meant
  no classic).
- **Modded** (the Modder's Edition's `-survival`; the modernized fork's
  `ScriptParser` for `common {}`): `survivalArea` (1-based), `survivalWeapon`
  (one-based there; an index here), `survivalDTM` (0 dusk, 1 day, 2 night);
  the area's `areatable` entry gives `survivalPlayerX/Y/A` and the spawn box
  `survivalDinoXMin/XMax/YMin/YMax` (cells). The roster is the characters
  with `survivalIndex` in its order; a later entry with the same index takes
  it over (`SurvivalIndex[n] = TotalC`). Deviation: the engine counts every
  `survivalIndex` line (`SurvivalIndexCh++`), so a repeated index made it
  reach past the roster into type 0 (the hunter); we count the roster.
- **Waves** (`PlaceCharactersSurvival`): wave `n` has `2^n`; the `k`-th
  costs `3^k`; the dearest that fits first, as often as it fits. Worked out
  to the engine's limit of 26 (then the 26th again), capped at our wave size
  (the dearest kept). From the box (`spawn_in_box`), the hunter at the spot
  facing `survivalPlayerA`, unlimited ammunition, the next wave 2 s after
  one falls (`WaveNoteTime`). 3DS: only roster animals the pack loaded.
- Checked: a dialect game's pack (`c2-cook --check`): a roster of five
  (an Allosaurus first, a T-Rex last); five waves growing as the rule says,
  each coming to the hunter.

## 2026-10-23 — M9: the dialect's weapons
- **Scope**: the keys the dialect games here use (counted over every
  `_RES.TXT` we have): `land_veloc`, `land_fall`, `recoil`, `shake`,
  `fullAuto`, `canRun`, `cannotMortal`, `radar`/`radR/G/B`/`radTime`, the
  animation slots (`getAnim`, `shtAnim`, `putAnim`, `rldAnimFull`).
  `game::MeeWeapon`, present when a weapon has any of them; plain C2
  weapons are unchanged.
- **Bullets** (`AddBullet`, `AnimateBullets`, `AnimateBullet`): a round
  flies `64 * veloc` units per 17 ms, its fall speed growing by
  `land_fall` a step; each tick traces the stretch it covers; gone on a hit
  or past the view range. Scaled by the tick (the engine steps per frame).
  A weapon without `land_veloc` keeps the original's instant trace (the
  engine's would never move). Fix: `land_fall` was read as the original's
  whole-number crossbow flag (0.6 -> 0), so the dialect crossbow didn't drop.
- **Recoil**: the view kicks `-recoil/100` rad up and up to half that
  sideways, moving each 17 ms and easing 0.005 rad a step (the dialect's
  camera code). **Shake**: the sway starts at `shake * 4` when drawn.
- **Firing**: a dialect weapon fires once per pull unless `fullAuto`
  (`alreadyFired` / `FiringMode`); the original's keep firing while held.
- **Running** (`Hunt2.cpp`: `RunMode && Weapon.state == 0`): only with the
  weapon away, as the original; we let the hunter run with it drawn before
  (undocumented). The dialect's `canRun` weapons allow it.
- **Trackers**: an animal hit by a `radar` weapon shows on the map (PC and
  3DS), radar or not, in the weapon's colour, for `radTime` ms (0: for good).
- **Animation slots**: the model animation for draw / fire / hide / reload;
  the sound stays the slot's own (the dialect plays the animation's
  `Anifx`; every dialect weapon here numbers them 0-3, so the same).
- Not yet: muzzle flash, bullets drawn in flight (`bModel`), chambered
  rounds and part reloads (`rldAnimPart`, `picc`; one game's double shotgun),
  underwater stats, harpoons, retrieving arrows, held breath.
- **Weather** in the dialect is the area table's snow, done with M14.

## 2026-10-23 — M2 polish: far sprites, `RandomMap`, ground light
- **Far sprites** (`_RenderObject`, `RenderBMPModel`, `LoadBMPModel`): past
  `ctViewRM` = 24 cells (3D distance) an object but an `ofNOBMP` one is its
  RSC 128x128 sprite on an upright quad over the model's x / y extent,
  turned to the camera, light `mlight - 16` (ground-lit: 112). The
  original's top-edge start (`mxy` from vertex 0's x) is kept.
  `c2_core::model::sprite_mesh` makes it a plain mesh (texel 0 see-through),
  so the PC draws it as a model. PC: on by default, option "Far sprites"
  (`far_sprites` in `c2rs.cfg`), `c2-pc area --models` to compare. 3DS: the
  cooker packs each sprite at the model textures' sharpness (`SPRn.TX`,
  64x64 n3ds, 32x32 o3ds); the app draws them out to the ground's view
  (objects used to stop at 28 / 24 cells), batched per object kind on the
  CPU; packs without sprites draw as before.
- **`RandomMap`**: `rand() * 1024 / RAND_MAX` per run in the original; ours
  is the MS generator from seed 1, fixed. Objects lit by the light map lose
  `RandomMap >> 5` (0..31).
- **Ground light** (`CalcModelGroundLight`, `GetLandLt2`): the PC object
  shader reads the light map (a storage buffer) under each vertex, bilinear
  between every other cell. The 3DS (no texture reads in the vertex shader;
  per-placement buffers would cost Old 3DS video memory, for at most ~600
  objects an area) takes `GetLandLt2` under the object for the whole model.
- Checked: PC shots of AREA1 with sprites and with `--models` match in
  place and size; AREA3 (607 ground-lit objects) renders; the 3DS hunt runs
  at 60 fps in Azahar on an o3ds pack.
- Seen, not changed: the original's water light shimmers per cell
  (`168 - wdelta * 24`, `wdelta` from `RandomMap` and time); ours is flat.

## 2026-10-23 — Classic survival on Ice Age, in place of its Arcade
- **Owner's choice**: Ice Age's own mobile Arcade isn't ported. The Ice Age
  game has our survival, and the Dinosaur Hunter's classic survival when
  that APK has been imported (`mobile-survival.txt`), "for now".
- **Stand-ins** (`mobile_arcade::STAND_INS`, `Survive::for_game`): an
  animal of the mode the game lacks becomes an Ice Age one alike in role:
  Allosaurus the Smilodon, Velociraptor the Wolf, Spinosaurus the Bear,
  Ceratosaurus the Diatryma, Chasmosaurus the Wooly rhinoceros. A game with
  the originals (C2, the combined game) is unchanged.
- **Where**: the 5th area, as the mobile mode uses Mount Ravan's slot. The
  box and the hunter's spot are Mount Ravan's, so with stand-ins the hunter
  keeps the normal start and the waves come round him as in our survival;
  the waves, their sizes and the timing stay the mobile game's.
- `c2-cook --check` now plays the first five classic waves of a pack that
  has the mode (hunter kept alive; each wave felled once it has come).

## 2026-10-23 — M15: numbered mobile animation sets by their clips
- **Bugs found**: numbered sets were given roles by count. 11 clips took the
  Dinosaur Hunter's order (death 6th), and other counts played as the
  donor's when the donor had as many. Both wrong in shipped imports: Ice
  Age's Andrewsarchus, Doedicurus, Hyaenodon and Titanis (death 5th) growled
  with their death and died into the sleep pose; the Pachycephalosaurus on
  a plain C2 donor idled with its death. Old imports must be made again.
- **Two layouts**: the Dinosaur Hunter's 11, and the PC one, which Ice
  Age's mobile animals keep (its Bear, Wolf, Mammoth... match the PC models
  clip for clip, frame counts and speeds): walk, run, idles, death, sleep,
  extras (jump, trophy poses).
- **Roles from motion** (`mobile::roles`): the death is the one clip whose
  vertices end below 80% of their starting mean height (exactly one per
  animal in both APKs); 11 clips with it 6th keep the Dinosaur Hunter's
  order; else walk / run are the first two (the slower cycle walks), the
  clips before the death idle, the one after it sleeps if it lies as the
  death ends, and the extra lifting the body highest (over 1.2x) jumps
  (Wolf's and Smilodon's known jumps are picked). No falling clip, or
  several: not imported. Named sets and the tables are checked the same
  way (their death must fall).
- **Known PC layouts** (`PC_SETS`): the Diatryma is Ice Age's `Diatr.car`
  and the Pachycephalosaurus the Modder's Edition's `PACH.CAR`, clip for
  clip; their slide and trophy pose get no role. Only role orders are kept,
  read from the PC files' animation names.
- **Donors on an Ice Age base**: after each Carnivores 2 kind, an Ice Age
  one (raptors the Wolf, Carnotaurus the Smilodon, Gigantoraptor the
  Diatryma, Pachycephalosaurus the Wooly rhinoceros...); they all became the
  Brontotherium before. The Diatryma takes the Velociraptor's kind on C2.
- **The PC games' own animals** in the APKs (C2's `allo`, `tirex`...; Ice
  Age's `bear`, `wolf`...) aren't imported: they come from the PC files
  (with roles found, Ice Age bases got `Rapt73` and `Tirex1e`). The Diatryma
  is the exception, for players without the Ice Age import; a game with one
  skips it by name.
- Checked: both APKs on C2 + ME and on Ice Age; a pack with all 18 imports
  hunts each on every area (`c2-cook --check`); the Indricothere and
  Diatryma render in the viewer.

## 2026-10-23 — Recipes for loose add-ons
- A loose add-on in a recipe is marked `loose = true`; its `files` are paths
  from the add-on's folder (not from a `HUNTDAT` parent) and cover what the
  loose reader used: placed files, the hunter model, and only the text files
  an entry was read from (a readme without one changes nothing, and pinning
  it would make an edited readme a mismatch).
- Building, the add-on is read by the same loose reader, limited to the
  pinned files (`loose::read_only`), so a stray text with another entry in
  someone's download can't add an animal. Placement depends on the base
  too; a Modder's Edition recipe needs the same `--overlay`.
- `locate` matches loose recipe mods only against loose folders, and
  `HUNTDAT` ones only against `HUNTDAT` folders.
- Checked: the owner's 14 add-ons (on the Modder's Edition) as a recipe
  build the same game as `mod build`, every file identical.

## 2026-10-23 — All-in test; engine options file; Ice Age + Android on Ice Age
- **All in** (C2 + ME + 14 add-ons + both APK imports + the Ice Age import):
  builds with 3 conflicts, all understood: the Dilophosaurus add-on and the
  mobile import's (now: ids that clash are told apart instead of refused,
  and mobile imports load first so the PC add-on wins — PC is the default
  where both exist); `Edmonto.car` from Anatotitan and SkinPack (the skin
  pack's, as meant). The 3DS pack hunts every animal on all 10 areas;
  Majungasaurus still shares the Ankylosaurus's slot (its own `callNo`).
- **3DS menu: up to 64 animals** (was 32; the all-in game has 34): animal
  masks are 64-bit; past 40 a 10-column grid of smaller hexagons.
- **Engine options** (launcher Settings: Export / Import options): one TOML
  with the balance file (its prices, scores and the PC-or-mobile choices,
  which are balance edits), the survival choice, the menu style, the PC
  game's `c2rs.cfg`, the 3DS target and title art; no paths, no game data;
  what a file leaves out stays.
- **Add-ons on a dialect base without `_MENU.TXT`** find "slot n" by the
  menu's order (the n-th animal with AI 10+), not AI 9 + n (the original
  game's rule, kept for it): Ice Age rewritten in the dialect numbers its
  AIs otherwise, so the APK's animals on an Ice Age base became roamers.
  On Ice Age they take fitting donors (Andrewsarchus the Bear's, Doedicurus
  the Brontotherium's, Hyaenodon the Wolf's, Titanis the Diatryma's).

## 2026-10-23 — M14: the combined game (Ice Age beside Carnivores 2)
- **An import, like the APK one** (`c2_mods::ice_age::import`, `c2-pc iceage`,
  launcher "Import Ice Age..."): from the player's Ice Age folder, add-ons
  for their Carnivores 2 + Modder's Edition game (the entries are dialect;
  a plain C2 base is refused as for mobile animals):
  - one per animal: model, entry, menu picture and texts, call icon and
    sounds, and Ice Age's `HUNTER1.CAR` as `hunter_ice_age.car`. The hunter
    merge (`crate::hunter`) appends its kill animations to the game's hunter
    (same 475-vertex body) and moves each entry's `hunterAnim` (the wolf's 5
    becomes `Hr_wolf` wherever it lands). Each entry is presented as made for
    one of the base's menu slots (Ice Age's slot modulo the base count) so it
    is added in a slot of its own (`SlotAdd`) rather than left in a slot
    past the base's that another takes (the Yeti, Ice Age's tenth, collided
    with the Bear); its own `price` keeps Ice Age's.
  - "Ice Age areas": its maps as `AREAn` after the base's last (6–10 on C2)
    with `.c2map` descriptors (name, price, picture, text) — numbered, not
    named, so the 3DS cook (which packs `AREAn` only) takes them too.
- **Snow there**: the dialect gives snow by area number (its `areatable`),
  which an add-on can't extend in place, so the `.c2map` carries
  `snow = TRUE` (ours; the Modder's Edition ignores unknown keys). PC reads
  it for the map; `c2-cook` lists such areas in `INFO.TXT` (`snow = ...`)
  for the 3DS.
- Ice Age's ambient animals (pig, archaeopteryx) are imported too, spawning
  only on Ice Age's areas (`addition area6 area7 … { spawninfo }`; C2's maps
  keep their own ambients).
- Conditions on picked slots (`overwrite charN`) were checked for slots
  0–31 only: in an all-in game (35+ menu animals) a picked animal past
  slot 31 didn't get its "picked" spawn group or radar. Now 0–117.
- Checked: the combined pack (C2 + ME + the import) hunts all 19 menu
  animals on all 10 areas (`c2-cook --check`, Old 3DS budget).

## 2026-10-23 — M14: Carnivores: Ice Age as a base game
- **How**: Ice Age's engine is C2's with its own animals' AIs (its `_RES.TXT`
  `ai` 10–19 are Brontotherium … Yeti, 1 the pig, 2 the archaeopteryx). We
  have no Ice Age source; the Modder's Edition re-implemented those AIs
  (its AI numbers 20–27, ported here in M9), and ships `_RES ICE AGE.TXT`
  to run Ice Age in its engine. So an Ice Age folder plays as a dialect
  game: `c2_mods::ice_age` rewrites its `_RES.TXT` (a layer over the
  player's files, in `c2_mods::vanilla`, so PC, cook and launcher alike):
  per Ice Age AI the dialect AI, animation indices into Ice Age's own
  models, speeds, idles, deaths, kills (Ice Age's `HUNTER1.CAR` has the kill
  animations), spawn groups, and snow in every area. The per-AI values are
  written out as ours after the Modder's Edition's file (credited there);
  the animals' own numbers (health, mass, scores, senses), the weapons and
  the prices stay the player's file's.
- **Differences from that file**: Ice Age's own models (its Diatryma has no
  swim animation, the ME's `diatr_s.car` adds one; its weapons are Ice
  Age's, not the ME's re-made ones); no trophy-room spots (Ice Age's room
  places trophies as the original); no halved score for non-targets (as
  every dialect game here, owner's rule); the Yeti is not hidden (`hide`).
  Diatryma runs as the dialect's spinosaur and the Yeti as its bear, as in
  the ME (Ice Age's own AIs for them are unknown).
- **Snow** (the ME's `areatable snow{}`, `AnimateElements` / `RespawnSnow`):
  up to `dens` flakes in a 12-cell box round the hunter, falling at `vSpd`,
  drifting with the wind and a sway, lying ~2 s while fading; PC draws them
  as the ME does (soft dots), the 3DS at most 300 as small depth-tested
  diamonds.
- **Saves**: Ice Age's hunters are its own (PC: `ice-age/` in the data dir;
  the 3DS keeps a save per pack already).
- PC: `c2-pc play ICE_AGE_DIR` builds a combined game folder (named after
  it) even without add-ons; the launcher names the base "Carnivores: Ice
  Age".

## 2026-10-23 — M13: survival as the owner wants it
- **Ours**: the only screen is the gun pick (PC: the setup screen with only
  the weapons list, the kind switch in the bottom bar; 3DS: the gear screen,
  the kind in place of Tranq / Observe). The area and time of day are random;
  the waves are random **dangerous** animals: the original's hunters and its
  Chasmosaurus, or in a dialect game a carnivore AI or any huntable with an
  attack (`aggress` > 0); the T-Rex only as custom's. Wave animals never back
  off (`Character::wave` stops the dialect's flee rule and makes the
  Chasmosaurus charge). PC: every dangerous animal of the game can come; 3DS:
  up to three at random that fit in memory (plus hardcore's / custom's).
- **Classic** (the mobile one): no screen; straight in on Mount Ravan with
  the shotgun (the weapon named "Shotgun", else the first with "shotgun").
- Entry: PC main menu SURVIVAL / CLASSIC SURVIVAL (our text under the
  original's buttons); 3DS title SURVIVAL / CLASSIC (one button if only one
  is offered). The launcher's choice says which.

## 2026-10-23 — M13: the mobile game's Survive mode, from the player's APK
- **What it is** (read from `libdinHunter.so`, `c2_formats::mobile_arcade`):
  `Game::ArcadeGameGenerateWave` is a switch over 19 waves (then one for
  every later wave) of 2–8 animals of types 19–23, which
  `CharacterInfo_SetDefaultParams_DH` names Allosaurus, Chasmosaurus,
  Velociraptor, Spinosaurus, Ceratosaurus; they appear at random good spots
  in a ±2000×±3000 box; the next wave comes 2 s after the last one falls (the
  first after 0.5 s); `Menu::StartPlayingTheGame` loads `area5`.
- **No separate map**: the mobile `area5.man`'s heights are byte for byte the
  PC `AREA5.MAP`'s (Mount Ravan), so the mode is played on the player's own
  PC area. The mobile map is the PC one transposed (PC x = mobile −z, PC z =
  mobile x; from `Player::placeHunter`'s height lookup, checked in game).
  The APK is needed only for these rules; the import writes them to
  `mobile-survival.txt` beside the add-ons (the player's machine only, as
  the tuning values) for the Carnivores 2 APK. Ice Age's APK has its own
  Arcade on an Ice Age map: with M14.
- **Ours on top**: health and ammunition come back between waves as in our
  survival (not checked in the mobile code); waves are capped as ours (12 PC,
  6 3DS; the mobile game sends up to 8).
- **Wave Chasmosaurs come all the way** (our Chasmosaurus AI only charges
  within 16 cells and otherwise backs off; wave 1 is two of them).
- **Ways to the hunter** (both survivals): the AIs only steer round what is
  just ahead, so the mobile box's animals stuck on the ridge above the
  hunter's gully. Survival keeps a breadth-first map of walkable cells (no
  water, no steeper than `CheckPlaceCollision`) over 192×192 cells round the
  hunter, renewed when he moves 3 cells; a wave animal more than 12 cells off
  is told he is 8 cells along its way (`Character::lure`). Closer, as before.
- **Choice** (launcher, PC and 3DS alike): Ours / Mobile / Both. Both: the
  PC setup switch and the 3DS options page include "Survival: mobile"; Mobile
  only: it's the only survival. A mobile survival goes to Mount Ravan
  whatever area is picked; on the 3DS its five animals load as extras (they
  fit an Old 3DS with a weapon). `c2-pc --mobile-survival FILE
  --survival-modes ..`; `c2-cook` the same (pack `C2RS/SURVIVE.TXT`,
  `INFO.TXT survival =`).

## 2026-10-23 — M13: survival
- **Waves** (`c2_core::game::Survival`): the map's own hunting animals go
  (plant-eaters stay as scenery); after a 3 s start, each wave is 2 + n
  hunting animals (at most 12 on PC, 6 on the 3DS), placed on land in a ring
  of about 20–40 cells around the hunter, already after him. A wave animal
  that calms down takes up the hunt again; the dead go when the next wave
  comes, after a 4 s rest that brings health and ammunition back. It ends
  when the hunter dies (or leaves).
- **Who comes**: the hunting animals picked (PC: none picked means every
  hunting animal but the T-Rex). Survival is free (no points spent) and
  gives no trophies, score or ship; kills and the best wave go in the
  hunter's record (also on death, unlike a hunt's trophies).
- **Hardcore** adds 1–3 mods' animals (by name: not one of the original's
  hunters; the game's own if there are none) to every wave. On the 3DS
  they're rolled on the options page and listed on the top screen before
  starting (they need loading, so they must fit in memory); on PC they come
  from every hunting animal the game has. **Custom**: unlimited ammunition,
  and the T-Rex joins every wave from 15. "Choose any weapon" is how
  survival is anyway (free).
- PC: the switch is our text in the setup screen's empty bottom bar
  (Hunt / Survival / Hardcore / Custom), `--survival` for `c2-pc hunt`. 3DS:
  a SURVIVAL title button; the same steps, the kind on the options page.

## 2026-10-23 — M12: records, trophy room, hunters
- **The record** (`c2_core::record`) is a text file beside each save
  (`trophy0N.rec`): one line per kill (mode, animal, score, range, weapon,
  area, date) and the best survival wave. The original's save has no room;
  statistics (longest shot, best kill, kills per mode) are worked out from
  it. Kills go in when a hunt is left alive (as its trophies are saved).
- **Trophies' area and lock** use the save's `reserved` ints (the original
  never reads them), so saves stay the original's format.
- **Trophy room**: move = the next free stand that way (`[` `]` on PC, L/R
  on the 3DS; in a dialect game, its spots); remove and lock are asked first
  (Y/N on PC, A/B on the 3DS); a locked trophy can't be removed. "Remove
  unlocked trophies" (PC options, 3DS settings) takes a second click / tap.
- **3DS hunters**: `trophy0N[-pack].sav`, N 0..=5 as the PC numbers them; the
  last one played is in `settings.txt`; a new one's name comes from the
  system keyboard (`swkbd`).

## 2026-10-22 — M9: the Modder's Edition trophy room
The dialect's trophy room (`CharacterSpawn.cpp`, `Ship.cpp`): every
`tropinfo` (in a `trophytable` group, or in a character, in file order) is
a spot: a landing point of the trophy room's map (`tropPos`), offsets plus
offsets per `scaleA` the trophy is bigger than `scale0`, facing (degrees),
a pose (`tropAnim`, a model animation: Majungasaurus' 9 and 10 are past its
logical phases) and which characters it takes (its own; `tropgroup = n`
joins group n's). Trophy slot n stands on spot n; a kill takes the first
free spot made for its animal, none: no trophy (as the engine). We had
placed them on the original's fixed stands, onto the room's paths.
- Our save keeps 24 trophies (the original's format); the engine keeps 128
  (`TrophyRoom2`). Spots past 24 aren't used yet.
- Trophies saved before (by the original's stands) stand on the first free
  spot made for them, the save unchanged (removing still works by slot).
- **Deviation**: an animal no spot is made for (add-ons written without
  `tropinfo`, the mobile imports) takes any free spot instead of getting no
  trophy, posed as it stands (another animal's `tropAnim` would be wrong).

## 2026-10-22 — Menu styles and the experimental mobile layout
- **PC menu styles** (owner): Original, Mod, Ice Age. `c2-pc play
  --menu-art GAME_DIR` takes the menu frames, their hit maps, slider and
  loading picture from another game's `HUNTDAT/MENU` (Ice Age's boards
  have the same names and button regions); the pictures and texts stay
  the game's. Mod is the game's own (no flag).
- **3DS**: Carnivores 2 or Ice Age title art (`c2-cook --menu-art`); the
  rest of the 3DS menu is our own.
- **Experimental mobile layout** (`--mobile-menu`, launcher "Experimental
  mobile layout"): the hunt setup as three pages of hexagons (maps,
  animals, weapons; cheapest first) like the 3DS menu, with gritty green
  buttons and a red lamp for dawn / day / night / observer and tranquilizer
  / radar / cover scent / camouflage. All art is generated (no mobile
  artwork): pictures under a hexagon-shaped frame of the background colour
  and a tinted rim, so cells must not overlap (columns a cell apart, every
  other one half a row down). A quick first version.
- Menu test scripts work before the first frame (the canvas at 1:1).

## 2026-10-22 — Owner's mobile + Ice Age test: fixes
- **Mobile animals racing across the map**: an entry without `jumpAnim`
  gets jump = animation phase 0 (the run), so the jumping AIs (raptors,
  Allosaurus: Titanis, Andrewsarchus, Dilophosaurus...) ran without stop.
  The import now uses the animal's attack lunge as its jump; headless,
  they move like the native animals (a Dilophosaurus ~2,500 units a minute,
  was ~95,000).
- **Both APKs have the revolver**: an import skips what an import beside it
  already made (two add-ons named the same can't load together).
- **3DS calls without a sound** (add-ons and imports with no call): no
  button, ZR doesn't call them, and the hunt starts on a call that sounds.
- **Crouch button** (3DS setting; the Old 3DS has no ZL): ZL, Hold L (a tap
  jumps), or D-Pad Up cycling walk / run / crouch; the default follows the
  console (`APT_CheckNew3DS`). Stealth crouch toggles with each.

## 2026-10-22 — M11: hunt options, 3DS friendly, stealth crouch, random ambients
- **Hunt options** is a 3DS menu step after Gear (HUNT moves there): run
  speed and ambient animals move from Settings, with the new options;
  stored in `settings.txt` as before.
- **3DS friendly** (off by default): `HuntOptions::notice_k` = 0.6 divides
  into `CheckAfraid`'s distance term, so sight and smell notice the hunter
  at 60% of the distance, for every animal (vanilla, the dialect's AIs,
  add-ons, mobile imports). Gunshots are unchanged (they already scale with
  the view distance).
- **Stealth crouch** (off by default): ZL toggles crouch instead of being
  held; while crouched the gyroscope adds to the look (raw x the system's
  degrees/s factor, as look units of 0.0025 rad, the core's mouse step),
  `k_look` doubles (half as visible; smell still finds you: the original
  game has no footstep noise, so "half as loud" is the shot's reach,
  halved). Gyro direction is a guess until tried on hardware.
- **Random ambients** (modded games): 4 ambient species picked from the
  hunt's seed are loaded; the rest aren't, and the spawn tables skip
  animals without a model (M8).

## 2026-10-22 — M15: mobile animals, values and the PC-or-mobile choice
- **Formats**: the mobile games split a `.CAR` into `.cat` (text), `.3dn`
  (mesh: PC vertices; faces with packed 16-bit texel UVs), `.ani` (the
  `.CAR` animation block), textures (`.pkm` ETC1, `.crt` raw RGBA, 32-bit
  `.tga`; up to 512 wide, UVs stay in 256 units) and IMA ADPCM WAVs. Shared
  animals are byte-identical meshes to the PC ones.
- **Tuning values are compiled code**, not data: `BalanceManager_
  SetDefaultValues*` stores `{key[32], double}` entries. We follow its
  AArch64 (adrp/add for the key, movz/movk/movn/orr/fmov + str at 0x20 for
  the value) in the user's own APK at import time; nothing extracted is
  kept in the repo. Only the free-to-play set has values (Classic/IA empty);
  its prices/scores are on a bigger scale, converted by the median PC/mobile
  ratio over the animals both games have.
- **Import = loose add-ons** (one folder per new animal or weapon, as
  community add-ons ship): an entry from a same-kind PC donor (AI, senses,
  kill setup, its slot block moved to the new slot) with the animal's own
  animation roles (named, or the shared 11-animation order), mobile health
  and score; its own `price` key now sets a new slot's price for any loose
  add-on. Menu art from `Help/` or drawn from the model; calls from the
  `callN` set containing its call/growl, else its own call sound.
- **Not imported**: animals the game has (by model file or by name), people
  (poacher), PC-style numbered animation sets whose donor differs in count.
- **See-through textures**: faces mostly on alpha-0 texels (the mobile
  engine adds a muzzle flash's colour) become colour-keyed and
  double-sided; dim alpha-0 texels black.
- **PC or mobile** (owner's rule): PC by default. The import writes
  `mobile-values.toml` (mobile values for the game's own entries, PC
  scale); the launcher's Balance tab lists each entry that differs with
  PC / Mobile, and all PC / all mobile; mobile choices are balance edits.
- `png` (already in the build via eframe) decodes the Help pictures.

## 2026-10-22 — Fixes from the owner's mobile + add-ons test
- **3DS trophy room**: loads only the species with a trophy on display
  (and the hunter); it loaded every species, out of memory with add-ons.
- **Call icons**: an add-on slot with call sounds but no `CALLn.TGA`
  gets the middle of its menu picture as the icon (`c2-cook`).
- **3DS hunt menu**: animals sorted by price (cheapest first; ties keep
  the game's order), not game, then mobile, then add-ons.
- **Mobile import** keeps the donor's `overwrite charN` block when the
  animal gets a slot: building moves it to the new slot, so it has the
  radar flag and the picked spawn group like the PC animals.
- **Combined game folders** with a long add-on list are named by its
  start, the count and a hash (Linux limits names to 255 bytes).
- The 3DS run-speed setting already applies to every AI, modded too.

## 2026-10-22 — M10: `.cia` builds
- **Tools are the user's downloads**: makerom (Project_CTR) and
  bannertool, found like our own tools (tools folder, beside the launcher,
  the source tree's top folder); never committed (`.gitignore`). The GUI and
  both READMEs (this repo's and `3ds-ver/`, which becomes the 3DS repo)
  link their GitHub release pages.
- **One title per install name**: title ID `00040000` + FNV-1a of the
  name into `F0000`-`FEFFF` + `00`, so several installs sit side by side.
  The app finds its SD folder from `romfs:/name.txt` (written into the
  title's RomFS by the builder) when it has no start path, as an installed
  title has none.
- **RSF**: the common homebrew application spec (SD access only, the usual
  services and calls); `SystemModeExt` 124MB for New 3DS builds, Legacy for
  Old. `makerom -exefslogo` for older firmware.
- **Art is the owner's** (icon 48x48, banner 256x128 PNG, banner sound);
  plain olive placeholders, made by the launcher, until set.

## 2026-10-22 — M10: balance files and the balance editor
- **A balance file** (`c2_mods::balance`, TOML) lists prices and scores by
  entry name (a repeated name is "Name #2"), so it survives add-ons being
  reordered and is skipped where a name is missing. Only changed values
  are kept.
- **Applied as a layer of rewritten text files**: `_MENU.TXT` (or
  `_RES.TXT`) for prices, where the menus read them (a `prices` line wins
  over the entry's `price`, as `MenuData` reads them; `.c2map` areas in
  their file); `_RES.TXT` `basescore` for scores, in the entry and in any
  `overwrite`/`addition` block that sets one. Every reader (PC menus and
  hunt, `c2-cook`, the 3DS) sees ordinary data. `c2-pc play --balance` builds a
  combined game even with no add-ons (`packs/base`).
- **Roaming add-ons** (huntable AI, no menu entry or `callNo`) are listed
  with a score only; their 3DS price stays the donor's.
- **The launcher reads the game's values itself** (`c2-mods` linked into
  `c2-launcher`, off the UI thread), so the 3DS-only builder needs no
  `c2-pc`. Edits go to `balance.toml` in the data folder and are passed on
  to play and to the 3DS add-ons pack (the original-game pack when there
  are no add-ons; otherwise it stays stock).

## 2026-10-22 — No borrowed calls for roamers; the dialect never halves a score
Owner's calls after playing the roamers on hardware:
- **Roamers have no call**, as in the Modder's Edition: it loads calls
  only per menu slot (`CharacterLoader.cpp`: `call%d.tga`,
  `call%d_a.wav` for slots 1-10), and these add-ons set no `callNo` and
  ship no call files. The borrowed donor call (entry below) is gone; the
  roamer keeps its slot (target, loading) but the slot can't be called
  (`Setup::callable`). The donor now only sets the price.
- **+10% score** for such a kill (`HuntOptions::no_call_bonus`), as for
  night. Menu: a blue rim in the grid; on the top screen the name in blue
  and, under the time of day, "No calls supplied, proceed with caution"
  (+10% score) while one is picked (the bottom bar's middle shows the points
  left). Hunt map: blue with a gold rim.
- **Non-target kills keep their full score in dialect games** (PC and
  3DS). Both the upstream source (`Game.cpp`) and the modernized fork
  (`EngineInit.cpp: SubmitDinoScore`) comment out the original's halving.
  Original-data hunts still halve, as retail does.

## 2026-10-22 — Roaming add-ons are hunt targets on the 3DS
A picked roaming add-on (huntable AI, no menu slot) spawned but scored half,
had no call and no menu picture. Its `callNo` also defaulted to 0, so it
answered the first menu animal's call.
- **Its own call slot**: the menu numbers roamers from slot 64
  (`rules::ROAM_SLOT0`, in `_RES.TXT` order); picked, the slot's target bit
  is set and `Rules::hunt_with` writes it as the roamer's `callNo`. From
  there it is an ordinary menu animal: a target (full score, green on the
  radar), answers that call, loads and spawns as picked.
- **Donor**: the first menu animal with the same `ai`. The roamer borrows
  its call sound and icon (loaded at hunt start, `Setup::call_of`; nothing
  extra in the pack) and its price, now that it scores in full (it was
  free while it scored half). With no donor it has no call button.
- **Menu picture**: `c2-cook` draws one from the model (rest pose, side
  view turned 30 degrees, textured and shaded, software rasterizer in
  `portrait.rs`) as `C2RS/MENU/R/<model>.TX`. Older packs still work, with
  the name in place of a picture.
- `c2-cook --check` now reports a picked animal that isn't a hunt target.

## 2026-10-22 — Original-game add-ons move like the animal they replace
A raptor add-on written for the original game (speeds as `runspeed` etc.,
another engine's keys and units) stood still in a Modder's Edition game:
that engine reads `runspd` / `wlkspd` / `swmspd` / `jmpspd` only. Besides
the animation keys (entry below), such an entry now drops those foreign
speed keys and takes the donor's movement keys it lacks (speeds, kill
distance, swimming, water level, weave, camera), as the original engine
gives every animal of an AI the same gait. `c2-cook --check` reports a
dialect animal that can't move.

The 3DS offers roaming add-ons (huntable AIs 10-29 with no menu slot) in
its picker; brachiosaur-like and fish AIs (30 and up) without a slot are
ambient wanderers: not listed and not loaded there (`Role::Off`, a couple
of MiB each).

## 2026-10-22 — M10: the launchers
- **egui / eframe** (owner's pick) with `rfd` for file pickers, in a new crate
  `c2-launcher` with two binaries: `c2-launcher` (PC play; on first start it
  asks whether to show the 3DS section) and `c2-3ds-builder` (the 3DS side
  only), as the owner asked. Themed with the game menus' colours (dark
  olive panels, pale green text, gold, sand); no original artwork.
- **They run the existing programs** (`c2-pc play ...`, `c2-cook ...`) rather
  than linking the game: the launcher stays small, and what it does is what
  the documented command lines do. Tools are looked up in a chosen folder,
  beside the launcher, then in this tree's build folders.
- Settings in `launcher.toml` in the game's data folder. Add-on archives are
  unpacked there (`addons/<name>/`): `.zip` by the launcher (names leaving
  the folder are skipped), `.rar` / `.7z` with `7z`, `unrar` or `bsdtar`.
- **3DS installs by name**: the builder writes `3ds/<name>/<name>.3dsx` with
  `c2rs.c2pk` and/or `modded.c2pk`, and the app now keeps packs, saves and
  settings in the folder it was started from (`sdmc:/3ds/c2rs` if it can't
  tell), so differently named installs don't share anything.

## 2026-10-22 — Picked animals come on any map
Owner's rule: only ambient animals keep to their maps; anything picked can
be hunted anywhere. The dialect spawns an animal only where its tables say
(combined games: its own game's maps; roaming add-ons: theirs), so
`c2_core::mee::spawn_picked_anywhere` adds each picked character (by menu
slot; on the 3DS also picked roamers) to the map's target group, the spawn
group that map's own menu animals use, unless it is already in it; its own
spawns stay. Ambient animals (AI under 10) follow their tables as before,
and the modpack's random-ambients setting still applies. This replaces the
"not on this map" dimming (PC) and the roamer lock (3DS) of the entry below;
the menus still say where each animal is native to.

## 2026-10-22 — Owner's first add-on pack test: fixes
- **Original-game add-ons in a Modder's Edition game had no animations.**
  That engine numbers animations only from an entry's `runAnim`,
  `deathtype` and so on; the original fixes each AI's order instead, so an
  entry written for it (a raptor add-on) stood frozen and didn't die
  properly. When such an entry joins a dialect game, `c2-mods` now copies
  the animation keys and blocks of the slot it was made for, or of an animal
  with its AI (same order). `c2-cook --check` reports a dialect animal
  without them.
- **CheckAfraid on the 3DS every other tick** (`HuntOptions::afraid_every`,
  25 times a second, as the original did once a frame at 25 fps): with a
  pack of alarmed raptors its look traces took 14-40 ms a tick on the Old
  3DS. The PC keeps every tick.
- **Where animals live.** In a combined game an animal from one game
  spawns on that game's maps only, so picking it for another map spawned
  none of it (and a "mystery" add-on that joins the base game's spawns
  took every place: what looked like it replacing other animals). The PC
  menu now says where each lives and dims the ones not on the chosen map;
  the 3DS menu lists each roaming add-on's areas and won't pick one for a
  map it doesn't roam.
- **3DS map**: animals not picked but huntable are blue (picked: green),
  as on PC.
- **Night +10% score** (owner's request; PC and 3DS), with the
  tranquilizer's +25%; the PC kill notice says so.
- 3DS gear screen: the message line sits above the Tranq / Observe buttons.

## 2026-10-19 — M8: add-ons on the 3DS (a second pack)
Owner's plan: the 3DS gets the vanilla pack plus one pack of vanilla and
add-ons, as the PC plays them (over the Modder's Edition).
- **Packs**: the app lists every `.c2pk` in `sdmc:/3ds/c2rs/` and asks
  which one when there are several. `c2rs.c2pk` keeps `trophy00.sav`;
  another pack keeps `trophy00-<name>.sav`, since its trophies are other
  animals. Pack layout 4 (cook both again).
- **Cooking**: `c2-cook --overlay DIR` (as `c2-pc play --overlay`). Models
  are cooked by file (`C2RS/M/<FILE>.TX`, sounds `C2RS/SND/M/<FILE>/k`),
  not by character number, because the Modder's Edition can give a
  character another model per area. Calls and their icons go by menu slot
  (`CALLn`, call id n + 9; in the original the slot is AI - 10, so vanilla
  is unchanged). `_MENU.TXT` is packed.
- **Per hunt on the 3DS** (`c2-3ds/src/rules.rs`): the rules are resolved
  for the area, time and picks as on PC (`c2_core::mee::read`, `tune`,
  `place_mee`). Each character has a role: the hunter; ambient animals
  (AI under 10), loaded unless turned off; menu animals (with a `callNo`),
  loaded when picked; and the rest ("roamers": add-ons with no menu slot,
  brachiosaurs, fish), loaded only when picked. Roamers are listed after the
  menu animals with a blue rim, cost nothing, count toward the three
  animals, and spawn where their tables put them but aren't targets. Not
  picked, nothing of theirs loads and they don't spawn: memory.
- **Spawning with animals missing**: dialect spawn groups now skip packs
  whose leader has no model, so their share goes to the loaded ones (before,
  those rolls were lost, and a picked roamer sharing a group with unloaded
  animals rarely came). Everything loaded, as on PC, nothing changes;
  data with broken models (placeholder `blank.car`) now spawns its other
  animals in their place.
- **Memory**: `c2-cook` records each model's and weapon's main memory
  (`heap.*`, about its cooked file) besides video memory (`cost.*`), and
  each area's loading peak with the hunter and ambient animals. The 3DS menu
  adds up the real picks against both budgets. The cooker fails only if the
  base hunt can't fit, and says when the three costliest picks wouldn't.
- **Thinned animations**: on Old 3DS a character's animations are kept
  under 2 MiB (6 MiB New 3DS) by dropping every other frame, length kept;
  the engine blends between frames. Several add-ons needed it (one was
  12 MiB of animation).
- `c2-cook --check PACK` loads a pack with the 3DS's own `rules.rs` and plays
  30 s with each animal in each area, reporting missing files and how many
  spawned.

## 2026-10-19 — 3DS: at most 3 animals and 3 weapons; no Double Ammo
Owner's call, for Old 3DS memory: the 3DS hunt menu takes at most three
animals and three weapons (`MAX_PICKS`); a fourth tap says so. The
original's Double Ammo accessory is gone from the 3DS gear; the 3DS's
extra-ammo refills take its slot and its picture (`EQUIP4`). The PC is
unchanged.

## 2026-10-19 — Blood and death-animation settings (PC and 3DS)
Both on by default, as in the original (owner's request).
- **Blood** off: a hit on an animal throws no blood spray, and wounded
  animals leave no trail (`HuntOptions::blood`).
- **Death animation** off: once the hunter is killed the screen is black
  and the leave / restart prompt shows at once instead of after the 6 s
  death camera (`HuntOptions::death_anim`, `Hunt::show_exit`). Sounds still
  play; the hunt still ends on its own 12 s into the death camera's
  circling, as with it on.
- PC: Options → game panel, kept in `c2rs.cfg` (`blood`,
  `death_animation`). 3DS: Settings screen, kept in `settings.txt`.

## 2026-10-19 — 3DS: 20 ms ticks, full LTO, restart
- Owner's Old 3DS readout with ambients on: 41 fps, sim 11.3 ms, of which
  the animals about 2.8 ms a tick. On PC each animal costs about 1.5 µs a
  tick, ambients as much as huntables; an Old 3DS (268 MHz ARM11, no L2) is
  60-90x slower at this, so nothing is broken, it's just 100 updates a
  second of ~25 animals.
- The 3DS steps the game every 20 ms instead of 10. The original runs one
  update per frame with any `TimeDt` and the port keeps that scaling, so
  play is the same (checked with `tick-bench` at 20 ms: same hits, kill and
  pickup), at half the cost. Still a fixed step, so runs stay reproducible.
  The PC keeps 10 ms.
- 3DS release builds use full LTO with one codegen unit.
- Y or X at the leave prompt, or once dead, restarts the hunt with the
  same setup; like dying, the hunt isn't saved (the PC's `R`).

## 2026-10-19 — 3DS slow ticks, round two: flush-to-zero
- The report's "sim 93 ms at 40 fps" is consistent: the pause screen freezes
  the ms averages but keeps measuring fps, so the hunt really ran near
  10 fps just before pausing, with ticks of about 9 ms.
- `tick-bench` now draws the first weapon, wounds and kills the
  Stegosaurus with real shots (hit reactions, blood trail), and counts
  subnormal floats in the state. On PC: no tick above 0.6 ms, no
  subnormals.
- The 3DS start-up code never sets FPSCR, and on the ARM11 every operation
  on a denormal goes to slow support code (a PC pays almost nothing). The
  app now sets flush-to-zero and default-NaN ("RunFast") at start, leaving
  rounding alone. The pause screen's tick line ends `fp boot/now`
  (FPSCR >> 22): 3 or f in the second means flush-to-zero is on; the first
  shows whether the system already had it on.

## 2026-10-19 — Kill notice, two-colour radar, weapon-pick screen (PC)
- **Kill notice** (PC, not in the original): for 6 s after a kill a box in
  the bottom right shows the animal, the points scored, the range (metres or
  feet, as the options say) and whether it was tranquilized.
  `GameEvent::Scored` now carries `range` and `tranq`.
- **Radar colours**: animals picked for the hunt are green, as before; other
  huntable animals that spawn anyway (spawn tables, add-ons) are blue.
  Ambients, flyers and fish stay hidden. `Hunt::is_huntable`: AI 10 and up,
  or MEE AI 10–29.
- **Weapons past slot 32 had no ammo**: `Weapons::new`/`resupply` still
  stopped at 32 from the old 32-bit mask, so in big packs those weapons
  started empty and wouldn't draw. Now 128, like the mask.
- **Weapon-pick screen** (PC only): `Q` (or `G` when `Q` is bound) pauses
  the hunt and lists the carried weapons with their ammo; arrows/`W`/`S`/wheel
  or `1`–`9`, `Enter` takes, `Esc` or the key again closes. The number keys
  only reach the first six weapons, which isn't enough with add-ons. Picking
  the weapon already in hand keeps it out.

## 2026-10-19 — PC render distance and fog
- **Render distance** (Options → Video, PC only, kept in `c2rs.cfg` in the
  data folder since the original save has no room): from the original
  view range (default, slider at 0) up to 384 cells. Past the original
  range, fog only softens the last 15% instead of the original's 40%.
- **Fog** (the setup screen's empty box beside the times of day, any time
  of day): hunt at the original view range and fog whatever the render
  distance says.
- Gameplay keeps the original view range for detection, aggression and
  noise. Two things follow what is drawn (`HuntOptions::render_r`): where
  an animal out of sight is re-placed (just beyond the drawn distance, so
  it isn't seen appearing) and how far a shot carries (what you see you
  can hit). With fog on, or on the 3DS, both equal the original.

## 2026-10-19 — Radar by slot; points in the menu
- The map's radar blips (PC and 3DS) use `Hunt::is_target`, which now
  knows the dialect: an animal marked `radar` when picked, else picked by
  its `callNo` slot. The old test (AI bit) missed most Modder's Edition and
  combined-game animals.
- The hunt menu's info panel adds "Score when killed: N" for each huntable
  (the tranquilized figure was dropped 2026-11-18; an animal on no map's
  spawn list reads "Normally unlicensed"): its `_RES.TXT` `basescore` as when picked
  (the games' own descriptions differ). The tranquilizer already scores
  x1.25 (`Game.cpp`, as the original), with no trophy.
- Base scores are decimals for dialect species (`basescore = 7.5`, the
  engine's `atof`); the original's stay whole (`atoi`).

## 2026-10-19 — Calls by menu slot; up to 118 huntable slots
- **Calls** are numbered `10 + menu slot` (the original's AI number, so the
  original game is unchanged) and play `CALL{slot+1}_A/B/C.WAV`. Dialect
  species follow the engine's `MakeCall`: an animal answers the call of
  its `callNo` slot (0 when not given, as the engine), hears it within
  `view * 400 * 2 * hearK`, and flees calls in its `fearCall` list (not
  flyers or the old brachiosaur). The original game's species still answer
  by AI. An add-on given a slot of its own gets `callNo` for it.
- Call sounds and icons load for the picked slots only (as the engine:
  with add-ons there can be a hundred).
- **Areas past 10**: a map's area is the whole number in its name
  (`AREA23` is 23; the engine reads one digit, any `area1x` being the
  tenth) and `areaN` conditions match whole numbers (`area0` still means
  10), so large combined games keep their areas apart.
- **128-bit target and weapon masks** (`HuntOptions::targets`,
  `mee::Hunt::picked`, `Weapons::new`'s carried set, the PC menu's picks):
  up to 118 huntable slots and 128 weapons, for large combined games. The
  3DS still picks from 32 bits.

## 2026-10-19 — M4: loose add-ons, hunter merging, base overlays
Real add-ons turned out to be loose files plus instructions, not
`HUNTDAT`-shaped folders; most are for the Modder's Edition (MEE).
- **Loose add-ons** (`c2_mods::loose`) are placed by rules standing in for
  the instructions (docs/MODDING.md): files by name and kind, entries
  pulled from text files, a slot takeover inferred from `DINOn` / `WEAPONn`
  menu files, variant folders chosen by the base. Fix-ups a person would
  make are made and reported (a misnamed model, a plain entry keeping the
  replaced slot's MEE spawn tables). A no-entry add-on (skin pack) only
  adds files, so it can't silently replace call sounds.
- **Hunter models are merged** (`c2_mods::hunter`): every add-on hunter
  checked so far is the base hunter (same body, same first animations)
  plus its kill animations. Extras are appended once (identical ones
  shared) and each add-on's `hunterAnim` remapped, instead of the last
  add-on's hunter winning and breaking the others' kills. Texture: the
  base's (some add-on hunters are reskins). A different body is left out
  with a warning.
- **Base overlays** (`--overlay DIR`, repeatable): the MEE release ships
  only changed files; it is layered over the game as part of the *base*
  (its `_RES.TXT` replaces the original's), and add-ons diff against that.
- Recipes don't cover loose add-ons yet (no hash pinning for them).
- A loose add-on's model always goes to `HUNTDAT/<name>`, where its entry
  looks; matching a game file by name is for menu pictures and sounds, and
  never a file another game keeps in its own folder (`HUNTDAT/MODS/...`).
- **Add, don't replace** (owner's call): an add-on made for a menu slot
  gets a new slot alongside the original (handed out at build time in
  load order; menu files renumbered, `overwrite charN` conditions and
  `callNo` / `pic` moved, `_MENU.TXT` extended, price copied). Animals on
  the original game's data still take the slot over: its engine places by
  AI number. Slot conditions past `char9` match by whole number (the
  engine's substring test would let `char1` match `char10`); the PC hunt
  passes up to 22 picked slots (it masked them to 10), and the menu lists
  scroll.

## 2026-10-19 — 3DS: slow-tick report; catch-up capped, tick timings
Owner's Old 3DS report: after a Stegosaurus came into view (and was
killed) the frame rate fell to 40 with "sim" at 93 ms. That is about 12
fixed 10 ms ticks per frame at about 8 ms each, against well under 1 ms
normally: one tick got slower, and the catch-up loop (up to 25 ticks per
frame) multiplied it. The same scene on PC (`c2-parity tick-bench`: hunter
beside a Stegosaurus, the kill, the ship's pickup) never exceeds 0.12 ms
a tick, so the cause is not found yet.
- The 3DS runs at most 4 ticks a frame (`MAX_TICKS`); below 25 fps the
  game slows down instead of spiralling. Deviation from the PC build,
  which keeps catching up.
- `Hunt::prof` times the tick's parts when given a clock; the 3DS pause
  screen shows ticks last frame and per part mean / worst ms (`p` player,
  `w` weapon, `d` dinos, `e` events, `f` effects, `a` CheckAfraid, `s`
  ship), to find the slow part on hardware.

## 2026-10-19 — Jumping needs a fresh press
The original jumps whenever the jump key is down and the hunter is not
rising (`Hunt2.cpp: ProcessPlayerMovement`, `YSpeed == 0`), and walking
onto higher ground zeroes `YSpeed` as a landing. Holding jump therefore
relaunches the hunter every frame on a slope: on PC and 3DS you could
climb mountains in the air (owner's report). Deviation, at the owner's
request: a jump needs the key released and pressed again
(`Player::jump_held`). Holding it still keeps a swimmer afloat.

## 2026-10-19 — M9: the dialect's shared AI (`AnimateHuntable`)
- **Source**: ported from the upstream Modder's Edition release the mods
  target (`Characters.cpp: AnimateHuntable`, `AnimateDeadCommon`,
  `SetNewTargetPlaceRegion`, `ReplaceCharacterForward`, `MakeNoise`,
  `CheckAfraid`; `Resources.cpp: ReadCharacterLine`, the `AIInfo` table;
  `Game.cpp: registerDamage`), not the modernized fork's redesigned
  awareness. Read and cited only (the upstream code has no licence).
- **Who runs it**: dialect species with AI 10-17 and 19-27 (the original's
  herbivores and hunters, Pachycephalosaurus, the Ice Age animals). The
  others still run their interim family (previous entry). Original data
  never reaches this code: the original's AIs are unchanged.
- **Logical phases**: a dialect species' phase is a position in its
  `animIndex` table (`AddAnim`), mapped to a model animation for timing,
  sounds and posing (`Species::anims`, `pose::pose(c, car, anims)`). A
  missing key leaves its phase at 0, as in the original. We number from the
  *resolved* block, so an `overwrite` replaces an entry in place instead of
  appending a new phase; only a species missing a key *and* overwriting the
  first listed one could differ.
- **Awareness**: `awareHunter`, `heardShot`, `damaged`, packs (shared alarm
  and attack, leader following, a dead leader replaced), kill types (eat
  animation, body offset, `dontloop`, silent kills), death types, idle
  groups, weaving, the region-aware target picking and the forward respawn
  only for `moveForward` groups (resetting the animal, as the original).
  For dialect species `MakeNoise` reaches `2 * hearK` times as far,
  `CheckAfraid` asks the AI table which animals look (and keeps renewing
  alarmed ones), and neither restarts an alarm already running.
- **T-Rex** (`AnimateTRex`, dialect AI 18): never flees; once it notices
  the hunter (2: seen or heard, 3: smelt) it turns, plays a `lookAnim` /
  `smellAnim` (else its roar), roars, then chases; obstacles only steer it
  while calm unless `TRexObjCollide`. Unlike the original's, it does not
  carry the hunter's body (the dialect disabled that), and `MakeNoise` only
  wakes a calm one. Roars are picked per animal at reset.
- **Ambients** (`AnimateClassicAmbient`, dialect AI 1, 2, 5, 6): bolt
  from a hunter within 812 units, zig-zag away, settle beyond 4096; idle
  groups, packs, swimming, `dash`. A killed animal of a `moveForward` spawn
  group is replaced in its group's regions (`Characters_AddSecondaryOne`;
  any species, as the dialect does). Dialect animals always leave blood
  trails (the original exempts its AI 6, the brachiosaur; the dialect's 6
  is the pig).
- **Flyers** (`AnimateDimor`, dialect AI 3, 4): flap up toward
  `1.5 * maxalt`, glide down from `maxalt`, flap again below `minalt`,
  follow packs, call now and then; a forward respawn starts at `minalt`.
  Shot, they fall (`AnimateIcthDead`: the death type's `fallAnim`, a
  splash on water, then `dieAnim` or a water death).
- **Brachiosaurs** (`AnimateBrahiOld` 30, `AnimateBrahi` 34 / 35): wade
  (or, 35, walk) between spots 200-400 deep (`SetNewTargetPlace_Brahi`),
  idle in groups, follow packs, and move without obstacle checks (the
  original's call is commented out). 34 / 35 with `aggress` charge an
  aware hunter in water no deeper than 550, kill within `killdist`,
  otherwise flee; deeper than 550 they head back. Kept: the dangerous
  wader's path test also runs the common land check 64 further on (a
  missing `else` upstream), and turning while alarmed scales by
  `runrotatespeed`, which the manual makes required (0 freezes the turn).
- **Fish and Mosasaurus** (`AnimateFish`, `AnimateDeadFish`, 32 / 33):
  swim at a depth between `spcDepth / 2` from surface and bottom, in water
  `mindepth`-`maxdepth` deep, pitching toward a target depth; `DangerFish`
  hunt a hunter standing in water within `view * aggress` (jumpers leap
  at one near the surface), others swim off; idles (`lookAnim` /
  `fishIdleAnim`) near the surface; dead ones sink. Kept: the target
  range is 5024 for both (a `switch` without `break`); the depth retry
  compares an `int` pitch difference; `spcdm` is an `int`, so 0 while
  idling. Not done: leap spray particles (`partCnt`), and the vertical
  bend `bdepth` (computed upstream, never drawn). Shots are not heard by
  them (`Aquatic`). Their target picking can retry 3024 times: watch on
  Old 3DS.
- **Ichthyornis** (`AnimateIcth`, 31): walks the shore and swims (land
  and water idle groups, shaking itself dry every eighth walk cycle),
  takes off when the hunter comes within 1050 (or after a minute on the
  ground), flies up, glides down and lands. Kept: `waterNear` ignores its
  position and tests map cell (0, 0); `swimmingAnim` is true whenever the
  species lists a `shakeWAnim` (an index tested as a flag). Deviation:
  `ProcessPrevPhase` runs once per step, not once per `goto TBEGIN`.
- **Not ported** (no game folder we have uses them): Titan (28) and Micro
  (29) still run as the interim Ceratosaurus / Velociraptor; the wary
  Dimorphodon (36) is not placed; poacher (8) and hunting dog (9) are
  multiplayer-only upstream.
- **Kept quirks**: clearing the water flag clears all of `StateF`; the
  herbivore turn tests `State` (not `StateF`) for water; `morphTime`
  defaults to 1 (the manual; the released code leaves it 0, which would
  never finish a blend).
- **Deviations**: `goto TBEGIN` repeats at most 16 times per step (the
  original could loop forever on a bad target); a pack forms only when its
  leader was actually placed; the evacuation ship's `DShipPickup` and
  survival mode are not modelled yet; roar and water-death animations are
  not rolled at reset (their AIs are not ported).
- **Checked**: synthetic tests (fleeing, a wolf's kill type, defensive
  animals, idle groups, packs, death types, phase numbering), and
  `c2-parity mee-sim` over every dialect game folder we have: no
  non-finite positions, slowest step under 0.5 ms with 147 animals.

## 2026-10-19 — M9: dialect hunts on PC (menus, spawning; interim AIs)
- **Menu**: `_MENU.TXT` / `.c2map` lists (`c2_formats::menu_txt`); a
  huntable's menu slot, not its AI, is what a hunt passes on.
- **Resolution**: `c2_formats::mee::resolve` / `Tables::read` apply a
  hunt's `overwrite` / `addition` blocks with the engine's substring rules
  (so `area10` also matches area 1, and in the trophy room every block
  applies, as in `ReadCharacters`). The area number comes from the map name
  the way the engine reads its launch path (`area_of`).
- **Placement**: `Herd::place_mee` follows the modernized fork's
  `PlaceCharacters` / `spawnMapAmbient` (pack types, ratio picking in turn
  or at random, regions, avoid areas, the 40-cell distance, water depths,
  the density option), capped at the engine's 256 characters. Deviation:
  the engine halts past 256; we stop placing.
- **Targets**: `Hunt::is_target` uses a species' `radar` flag when the data
  sets it, else the chosen-AI bits (scoring halves non-targets).
- **Interim AIs** (until step 4 implements the families): the dialect's
  AIs run as the closest original one (`c2_core::mee::family`: Ice Age
  grazers as Parasaurolophus/Stegosaurus/Ankylosaurus, wolf and Micro as
  Velociraptor, Smilodon and bear as Allosaurus, Titan as Ceratosaurus,
  Ichthyornis as Pteranodon, the brachiosaur variants as the brachiosaur);
  fish, Mosasaurus, poacher and dog are not placed. Per-species animation
  slots and speeds (`runAnim`, `runspd`, `deathtype`, the first
  `idlegroup`) override the family's (`dino::Tuning`).
- **Weapons**: the renamed keys (`land_power`, `land_prec`, `land_fall`,
  `pic1`) are read as the original ones; the dialect's extra weapon
  features are not implemented yet.

## 2026-10-19 — Modder's Edition Engine data in scope (M9)
Owner's decision. Many full-game mods are made for the community Modder's
Edition Engine (MEE) rather than the original executable; they need its
`_RES.TXT` dialect and features. They are now supported in the public
crates as a dialect of the game data, reimplemented in Rust:
- Reference only, never committed, under gitignored `source/`: the
  upstream engine (`Carnivores-CPE`, branch `Map-Amb-Demo-2`, no licence
  file, so read and cite only, like the original source) with its
  *Modders Edition 1.2 Manual*, and the MIT "Modernized" fork. Code
  comments cite their file / function as they do for the original.
- No game or mod data in fixtures; tests stay synthetic.
- The vanilla path stays as the original: the dialect only applies to
  data that uses it.

## 2026-10-18 — Reading more modded game folders
Found by scanning a batch of mods (all game folders now parse):
- `_RES.TXT`: a `{ ... }` block outside any section is kept as an unnamed
  section and ignored by `to_data`, instead of failing. The original's
  `LoadResourcesScript` only looks for lines containing `weapons` /
  `characters` and skips everything else, so this matches it. Modded
  engines put their own tables there.
- `.CAR`: bytes after the `Anifx` table (some modding tools leave a few)
  are kept in `Car::trailing`, so rewrites are byte-identical.
- PC file lookup: a `_RES.TXT` file name may be a relative path with
  either slash (`MODELS\x.car`); each part is matched ignoring case, as
  on Windows.
- Many full-game mods target community-modified engines whose `_RES.TXT`
  is a different dialect (spawn / area / trophy tables, per-area and
  per-time `overwrite` sections, new AI kinds, new weapon keys). They
  load and render; their menus, spawning and AIs need that dialect
  implemented, which is not done yet.

## 2026-10-18 — M7: 3DS settings: animal run speed, ambient animals
Owner's request, because the game handles awkwardly with 3DS controls
and 10+ ambient animals nearby caused lag spikes on Old 3DS:
- `HuntOptions::dino_run_k` / `Ctx::run_k` multiplies the running gait's
  speed of carnivores, herbivores, small animals and the T-Rex (not walking,
  swimming or flying), so species keep their relative speeds. The 3DS
  setting is 50–100% in 5% steps; the PC passes 1.
- `PlaceOptions::max_ambient` caps the small ambient animals (`None` on PC
  = the original count). The 3DS uses 4, or 0 with ambient animals off,
  which also leaves their models and sounds unloaded (brachiosaurs and
  flyers included).
- Settings live in `settings.txt`, not the save, which keeps the
  original's format.

## 2026-10-18 — M7: kill notice, radar on the 3DS map
- `GameEvent::Scored { ctype, score }` when a kill adds to the account
  (with the tranquilizer too, which keeps no trophy). The 3DS shows the
  species and points for 4 s in the top screen's bottom right (owner's
  idea; the original shows nothing until the trophy plaque). The PC
  ignores the event.
- Radar: the 3DS map shows the hunted species everywhere, as the
  original's radar blips do; without it, only animals in view range (the
  owner's always-on map).

## 2026-10-18 — M7: title screen, extra ammo, longer Old 3DS view
- **Title screen** (owner): Play / Trophies / Quit over the original's
  `MENUM.TGA` (its painted buttons covered by the hunter's record). The
  trophy room left the area grid for its own button.
- **Extra ammo gear** (owner's idea, not in the original): x1 10 points,
  1 refill, kills score x0.95; x2 50, 2 refills, x0.95; x3 150, 3 refills,
  no penalty. A refill is `Weapons::resupply` (every carried weapon back to
  its starting ammo); the penalty is `HuntOptions::score_factor` (1.0 on
  PC, so nothing changes there).
- **Old 3DS view distance 26 -> 34 cells, objects 18 -> 24**: the owner's
  Old 3DS ran 60 fps with ~8 ms of CPU work per frame (sim 1.5, world 2.3,
  2D 4.4, waiting 11.4). More if the next measurement allows.
- Screenshots (L+SELECT, test script) now save both screens
  (`<name>.tga`, `<name>_b.tga`).

## 2026-10-18 — M7: one pack for the whole game, and the 3DS menu
- **Packs hold the whole game** (pack version 3): every area (plus the
  trophy room), animal and weapon. The menu picks, and a hunt loads only its
  area, the hunter, the ambient animals (always placed, as in the
  original), the targets and the carried weapons
  (`load::species_with` / `weapons_with`). Vanilla o3ds: 136 MiB on the SD
  card.
- **Night vision on the GPU** (a texture-combiner stage) instead of in
  the cooker, so one set of textures serves every time of day.
- **Linear memory 20 → 24 MiB.** With every ambient animal's sounds, a
  hunt needs 12–17.5 MiB; the heap still fits the 23 MiB loading peak.
  The cooker writes each piece's cost and the menu refuses a hunt that
  doesn't fit ("Too much for this console") instead of risking a crash.
- **Menu (owner's design, after the mobile game)**: touch steps on the
  bottom screen (area hexagons + sun/sunset/moon; animal hexagons; weapon
  and gear hexagons with Tranquilizer / Observer), a summary on the top.
  Prices, points and what is saved follow the PC menu (`Menu.cpp`). One
  hunter for now (`trophy00.sav`, named "Hunter"); name entry and more
  hunters come later.
- Dying goes back to the menu without saving, as from the PC menu.

## 2026-10-18 — M7: 3DS buttons
Owner's request, for the Old 3DS / 2DS, which have no C-Stick: the face
buttons look (X/B up/down, Y/A turn) and the D-Pad does what they did:
down next weapon, left binoculars, right show/hide weapon. Then (owner):
L jumps and D-Pad up toggles running. A/B still answer the leave prompt.

## 2026-10-18 — M7: 3DS sound
- `c2_core::sound` now holds what used to be the PC's `play_sounds` and
  `lr_gains`: which `SoundId` an event plays (`commands`) and
  `CalcLRVolumes`. Both front ends map ids to their own samples.
- Packs carry sounds as raw 16-bit mono at 22050 Hz (`C2RS/SND/*.PCM`,
  names in `c2-cook`'s `Cooker::car` / `wav` calls). They take the samples
  out of the slimmed `.CAR`/`.RSC`. They load into linear memory, which
  went from 16 to 20 MiB. The o3ds heap budget went from 40 to 38 MiB, the
  linear budget from 12 to 16 MiB. The vanilla test pack needs 7 MiB for
  sounds.
- No DSP firmware means no sound and a message, not an error.

## 2026-10-18 — M7: 3DS bottom screen
The owner's design: a **touch weapon picker on the left, the map in the
middle, a call picker on the right**, replacing the PC's number keys,
change-call key and Tab map. The map is always on, which the original
isn't. It shows **the animals in view range** (huntable ones bright),
whatever the radar option says. That's a deviation the owner asked for. In
the original, blips need the radar. Tapping the selected call calls; a
touch that moves more than 6 px is a look drag, so the Old 3DS can still
look by touch. The font is font8x8 (as on PC), cooked into the pack.
Pictures are the game's own `MENU/PICS/WEAPONn` / `CALLn`, resized by the
cooker.

## 2026-10-18 — M6: Old 3DS memory (first hardware test)
The first build crashed with an out-of-memory fatal error on the owner's Old
3DS and Old 2DS while loading. The emulator didn't catch it, since it gives
3DSX apps 96 MiB on either model. On hardware an Old 3DS app has 64 MiB,
libctru reserved 32 MiB of it as linear (GPU) memory, and loading the area
needed over 30 MiB of heap.
- **Linear heap 16 MiB** (`__ctru_linear_heap_size` in `c2-3ds`). The GPU
  data is 5–7 MiB, so the Old 3DS heap goes from ~30 to ~47 MiB.
- **Packs carry slimmed `.RSC`/`.CAR` files** (pack version 2): no terrain or
  model textures, which are in the `.TX` files, and no sound samples. Sounds
  stay as empty entries so indices hold; M7 will cook sound separately.
  The `.MAP` stays whole (fixed layout), but the 3DS parses it with
  `map::parse_lean`, keeping one light map and no `texture2`. The area loads
  first, while the heap is still empty. Packs went from 31 to 17–18 MiB.
- **The cooker measures instead of estimating**: it repeats the 3DS load
  steps under a counting allocator and checks the peak against the target
  (o3ds 40 MiB, n3ds 96 MiB), and checks the GPU total against 12 MiB.
  Vanilla AREA1 + 2 animals + 2 weapons peaks at 23 MiB.
- Running out of memory now prints a message and waits for START (nightly
  `alloc_error_hook`) instead of the system crash screen and reboot.
- Side effect, unchanged from before: the effects code's terrain colours
  (`texture_mid_color`) see no textures on the 3DS, which already happened
  after `trim()`.

## 2026-10-18 — M6: cooker and first 3DS build
- **Layout**: `3ds-ver/` is one nightly workspace holding `c2-cook` (host
  tool) and `c2-3ds`, as the README tree says; `default-members` is the cooker.
  rust3ds crates come from git (not on crates.io), pinned by `Cargo.lock`.
- **Pack = original files + GPU textures.** The 3DS runs the same `c2-core`,
  which needs the `.MAP`/`.RSC`/`.CAR` data anyway, so the pack carries them
  unchanged plus textures pre-tiled for the PICA200 (RGB565 terrain atlas,
  RGBA5551 models, scaled per profile). After loading, the 3DS frees what
  only the PC uses (≈ heap 16.6 MiB in use for the default pack). (Since
  the hardware test above, the pack's `.RSC`/`.CAR` are slimmed.)
- **Partial species sets**: the pack keeps the full `_RES.TXT` (character and
  weapon indices drive placement and AI) but only the chosen `.CAR`s.
  `Herd::spawn` now skips a species with no animations instead of placing an
  invisible animal; with every `.CAR` present nothing changes.
- **Gameplay view range on 3DS** is 42 cells (`ctViewR` at the original's
  lowest view option); only drawing distance depends on the profile.
- **Fog in the vertex shader**: the GPU's fog table is indexed by depth-buffer
  values, which at ~10 000 units of view put the whole fog ramp into one
  table entry. The shader computes distance fog like the PC, and a second
  combiner stage mixes in the fog colour.
- **Texture orientation** (found in the emulator): with our tiling (bottom
  image row first), the hardware's `t` equals the image's `v` directly.
- `unsafe` is allowed in `c2-3ds` only (citro3d is a C API).
- The test-script hook (`autotest.txt`) and L+SELECT screenshots exist so
  builds can be checked in an emulator and bug reports can carry pictures.

## 2026-10-18 — Zip mods
Owner approved the `zip` crate (9.0.5, deflate only via pure-Rust zlib-rs;
no bzip2/lzma/zstd/AES, which old Carnivores mods don't use). It sits behind
`c2-vfs`'s `zip` feature, so the 3DS build doesn't carry it. zip 9 needs Rust
1.88, so the workspace MSRV went 1.85 → 1.88. A zip's `HUNTDAT` may be at the
top or one folder down, like a mod folder; a zip's `mod.toml` is read from
beside `HUNTDAT`. Files from a zip are copied (not linked) into a built pack.
`recipe verify` looks at `.zip` files in `--mods` as well as folders, and a
zip's name without `.zip` counts as its folder name.

## 2026-10-18 — M5: recipes

**A recipe pins exactly the files it uses** (`sha256:` per file) and the
build takes only those from each mod, so the same recipe produces the same
game for everyone, whatever else their download contains. `recipe new`
pins a mod's changed files plus its `_RES.TXT` when that changes anything.

**Finding mods:** `folder` hint, then a folder whose name slugs to the id,
then the folder with the most hash matches. Download folder names vary;
hashes don't.

**Base check only warns.** `recipes/bases/c2-vanilla.toml` holds the SHA-256
of the owner's 192 vanilla `HUNTDAT` files (hashes, no content). Other
releases of the game will differ in places; mods still apply.

**Schema additions** (README §6 updated): optional `folder` per mod, and
`[[resolve]] entry = "section:name"` for `_RES.TXT` conflicts (the README
only had file paths). Patches are unified diffs, matched without `\r` and
allowed to drift from their header line; they must live inside the recipe
folder. Our own small applier, not a crate (≈100 lines, tested).

**Dependency:** `sha2` (RustCrypto) for SHA-256.

## 2026-10-18 — M4: mod system

**Combined games are materialised, not read through the VFS at run time.**
`c2-mods` layers vanilla and the mods in a `c2-vfs` VFS (provenance, merge
report), then writes the result as a folder of symlinks (hard links or copies
where symlinks fail) plus generated files (the merged `_RES.TXT`) in the data
dir. The engine keeps loading from a plain game folder, the folder is easy to
inspect, and the 3DS cooker (M6) can start from the same VFS. A folder is only
ever replaced if it carries our `.c2rs-pack` marker.

**Only `HUNTDAT/` counts as mod data**, minus logs/backups and map-editor
side files. Files byte-identical to vanilla are dropped, which turns
"full copy of the game" mods into their real changes.

**`_RES.TXT` is merged by entry**: blocks matched by `name`; a renamed block
in a slot vanilla no longer has by name replaces that slot (slots matter to
saves and the menu); otherwise appended. `prices` by key + occurrence.
Conflicting changes: later mod wins, reported. Identical changes from two mods
are not conflicts.

**Manifest extensions:** `[res]` gains `adds_weapons` / `modifies_weapons`
(README §5 updated). `[files]` empty means detect.

**Dependencies:** `serde` + `toml` for `mod.toml` (the format the spec
names). Zip support is not in yet: it needs the `zip` crate (with its
deflate dependencies), which per §8 waits for the owner's OK.

## 2026-10-18 — M3: menus and the trophy room

**The menus are reconstructed.** The released source is only the game; the
original menu was a separate front end that started it with command-line
arguments (`prj= din= wep= dtm= -double -observ`, see `Game.cpp`). We rebuild
the screens from the shipped art: each picture, its `*_ON.TGA` lit version and
its `*_MAP.RAW` hit map (`docs/FORMATS.md`). Player registration, the waiver,
deleting a player, main menu, statistics, hunt setup, options, credits and the
quit prompt all follow the pictures. List layout, fonts (the 8x8 font, scaled)
and wording of the statistics are our own.

**Prices are a budget, not a payment.** `_RES.TXT` `prices` gives `start`
(a new hunter's score) and a price per area, dinosaur, weapon and accessory.
The account shows the score and what is left after the current choices; a
choice that would go below zero is refused. Nothing is deducted: hunting a
5-point Parasaurolophus with a 10-point licence could never pay off otherwise,
and the shipped saves (scores 104/114) fit this reading. Observer mode is free
and needs no targets or weapons. No rank locks.

**Menu mapping.** Dawn/Day/Night = `TimeOfDay::Dusk/Day/Night` (the code
calls the first time "dusk", the menu "dawn"); dinosaur *n* = AI `9 + n`;
equipment = Camouflage, Radar, Cover Scent, Double Ammo (`EQUIP1-4`, the
`.NFO` texts). Camouflage, radar, scent and tranquilizer are kept in the save
as the game does (`CamoMode` etc.); other choices start fresh each visit.
Info texts are re-flowed to the panel width.

**Players.** Each registered hunter is a `trophy0N.sav` (N = 0..9) in our
data dir; on first run every `trophy0N.sav` in the game folder is copied
there (the game folder is never written). Key bindings, mouse sensitivity,
reverse mouse, units, aggressiveness, density, sensitivity and view range come
from the save and can be changed in Options; `ctViewR = 42 + OptViewR/8*2`.
Options the port doesn't use (resolution, textures, fog, shadows,
renderer, sound device) are kept in the file but not shown.

**Trophy room** is the original's `TrophyMode` (`TROPHY.MAP`): trophies stand
on the landing ring in their first animation frame, the hunter collides with
them, a plaque shows when 2.5 cells in front of one, `R` removes it, `Esc`
saves and leaves at once; no weapons, calls, map or AI. **Deviation:** the
original's exit path adds `Last` to `Total` again when leaving the room
(stats inflate on every visit); we leave the stats untouched. After a kill
in a hunt the plaque (`TROPHY_G.TGA`) shows for 20 s, as in the original.

**Menu logic lives in `c2-pc` for now** (README §4 puts the menus' state
machine in `c2-core`). It is tied to the PC art and mouse; the parts the 3DS
needs (budget, choices, player list) move to `c2-core` in M6/M7, when a
second front end shows what is actually shared.

**Brightness** is `BrightenTexture` done in the shader: each 5-bit channel
times `(OptBrightness + 128) / 256`, floored and capped, plus the same factor
on the sky/fog colour. **Pause** is `VK_PAUSE`, and `P` unless a binding uses
it (many keyboards have no Pause key). **Health recovery** (`MyHealth +=
TimeDt * 4` while alive and not paused) was missing until now; without it
drowning was 1.5x too fast.

**Death returns to the menu** (discarding the hunt's trophies, as the
original's `LoadTrophy` on exit does) when started from the menu; `c2-pc hunt`
still restarts.

## 2026-10-18 — Field of view, binoculars, scope, HUD text

**FOV matches the original:** `CameraW = VideoCX * 1.25` with its 4:3
correction gives a vertical half-angle tangent of 0.6 (61.9 degrees); the
binoculars (1.5x-3x) and scope (3x) divide it. On screens wider than 4:3 the
binocular and scope frames are stretched horizontally to cover the view (they
were drawn for 4:3); the zoom itself is unchanged.

**HUD text** uses the public-domain 8x8 font from the `font8x8` crate (MIT);
the original used Windows GDI fonts, which the game data doesn't include.
Units follow the save's `OptSys` (imperial when set).

## 2026-10-18 — Audio

**kira 0.12** (owner's choice), default features off except `cpal` (we only
play raw PCM; no file decoders needed). We don't use kira's spatial model:
the original's mixer (`Audio.cpp`) gives each voice left/right gains from
`CalcLRVolumes` (falloff `1224/(1224+d)` past 512 units, fading out between
6000 and 10000, its own pan law) and positioned voices stay where they were
emitted. We compute those gains and map them exactly onto kira's volume and
constant-power panning, re-panning every frame. 16-voice limit (extra sounds
dropped), ambience crossfades over ~0.74 s, as the original's 16 x 1024-sample
ramp. The jump and water in/out sounds are never loaded in the released
source, so they stay silent. Ambience zones and random sounds are game logic
in `c2-core`.

## 2026-10-18 — M3: weapons, detection, death

`c2-core::game::Hunt` holds a whole hunt (player, herd, weapons, wind,
health) so every frontend runs identical logic. Ported: `ProcessShoot`,
`MakeShot` (incl. the crossbow's three falling segments), `TraceShot`
(ground, water, objects, posed characters; `sfMortal` faces kill outright),
`MakeNoise`, `CheckAfraid` (sight with `TraceLook` and cover, smell with
wind), the weapon state machine from `DrawPostObjects`, `AddDeadBody`,
`AnimateHuntDead` and `ProcessDemoMovement` (death camera).

Quirks kept: `TraceModel` rotates objects by eighth turns (`(FMap>>2)&7`)
though they render in quarter turns; `ObjectsOnLook` carries over between
animals as the original's global does.

Deviations: weapon animation advances in the simulation tick (the original
advances it while drawing). Key bindings default to the owner's saved
`KeyMap` (W/S/A/D, LMB fire, E weapon, Shift run toggle, X crouch, Space
jump). The loadout menu doesn't exist yet, so every weapon is carried.

## 2026-10-18 — M3: dinosaur AI

All 15 `Animate*` routines from `Characters.cpp` are ported, plus
`PlaceCharacters`, `ReplaceCharacterForward`, `CreateChMorphedModel` and the
death animations. Where routines are copies with different constants they share
one parameterized function (`herbivore`: Par/Anky/Steg/Chasmo, `carnivore`:
Allo/Velo/Spino/Cerato, `small`: Mosh/Dimet/Gall); the parameter tables list
the original's constants and phase numbers per species.

**`MoveCharacter` runs its body.** In the released source its first line is
`return;`, so no dinosaur would ever move — clearly a debugging leftover, as
every dinosaur walks in the retail game. We port the body as written below it.

**Kept original quirks** (they affect behaviour subtly but faithfully):
- `StateF &= (!csONWATER)` (logical not) clears the whole field, not one bit.
- Herbivores test `State & csONWATER` (never set) instead of `StateF`.
- `PlaceCharacters` lifts Dimetrodon (not Dimorphodon) by 2048 at spawn.
- Raw phase-index comparisons (`_Phase <= 2`) differ in meaning per species.
- T-Rex and Ceratosaurus only spawn when chosen as hunt targets.

`AnimatePac` (Pachycephalosaurus) is not dispatched by `AnimateCharacters`;
it's a Carnivores 1 leftover and isn't ported.

The AI uses an exact port of MSVC's `rand()` (same LCG), so random decisions
come from the same kind of sequence as the original's.

`c2-parity dinos <AREA.MAP> [seconds]` places and runs the herd headlessly.
`c2-pc hunt ... --sim MS,AI,DIST,AFTER --shot x.png` renders a chosen animal.

## 2026-10-18 — M3: hunter movement

**Fixed 10 ms simulation tick** instead of the original's variable `TimeDt`.
The movement code is a direct port (it already scales by `TimeDt` and
sub-steps collision every 16 ms), so behaviour is the same at any frame rate,
and a fixed step makes runs reproducible for the planned logic-parity harness.
Rendering interpolates the eye position between ticks.

**Functions that read the global `PlayerY` take it as a parameter**
(`land_qh`, `land_ceil_h`, `check_collision`) so they can serve dinosaurs too.

`c2-parity walk <AREA.MAP> [seconds]` runs the hunter headlessly over real
terrain and prints the path: a quick regression check for movement/collision.

## 2026-10-18 — M2 viewer

**Stack: `winit` 0.30 + `wgpu` 30** (owner's choice), plus `glam` (maths),
`bytemuck`, `pollster`. Versions picked at least two weeks old. No image crate:
screenshots use a ~60-line stored-deflate PNG writer.

**Colour maths stay in the original's space.** The original lights
(`D3DTBLEND_MODULATE` with a grey vertex colour) and fogs raw 16-bit colour
values. We use non-sRGB textures and surfaces so `texel * light` gives the same
numbers. The owner's saves use `OptBrightness = 128`, which makes
`BrightenTexture` a no-op, so it's skipped for now.

**Terrain is generated in the vertex shader** from a per-cell storage buffer
(height, light, water, texture, flags) instead of building meshes on the CPU.
Each cell is 6 vertices; triangulation follows `fmReverse`, and the 4
`TDirection` UV tables in `DrawTPlane` reduce to rotating the corner, which
is how the shader does it. The PC draws a square window around the camera;
the 3DS will need cooked meshes instead (M6).

**Load-time fixups live in `c2-core::area`** (`CreateTMap` hardware path,
`GetLandH`, `GetObjectH`, landing list, trophy ring), so the cooker can reuse them.

**Sky, sun and lighting** follow `RenderSkyPlane`, `RenderSun`, `CalcLights`
and the cloud-shadow code in `Hunt2.cpp`. Night is rendered as the original
does it: `BrightenTexture` maps every texel to `(G/8, G, G/8)`, i.e. night
vision. The sun/moon is drawn additively (the original's black quad corners
are invisible in-game).

**Known approximations** (to check against the retail game): (`sfTransparent`
and object turns: settled 2026-11-01); sun is not
occluded by terrain (`SkyTraceK` = 1). (`RandomMap`, per-vertex ground light
and distant sprites: done, 2026-10-23.)

## 2026-10-17 — TGA/WAV: read the header instead of assuming it

The original TGA loader assumes 16-bit uncompressed bottom-up and ignores the
header; the WAV loader assumes 16-bit mono 22050 Hz and ignores `fmt `. For
every vanilla file our output is identical to the original's (checked by
`c2-parity scan`). For files in other encodings (seen in some mods: 24/32-bit,
RLE and ID-field TGAs, a stereo 16 kHz WAV) we decode correctly instead of
reproducing the original's garbage, and report the format so the cooker can
convert it. This only changes behaviour for files the original misread.

## 2026-10-17 — Add-on scope; MIT license

**The public build targets add-on mods**: small, data-only mods that layer
on vanilla and merge cleanly. Whole-game total conversions are out of scope.

**License: MIT** (`LICENSE`, `license = "MIT"` in the workspace). Covers our
code only; game and mod data are excluded.

## 2026-10-17 — M0/M1 kickoff

**Repository layout differs from README §3 (owner's request).**
- `pc-ver/` is the Cargo workspace for all shared crates plus the PC backend.
- `3ds-ver/` will hold the 3DS backend as its own workspace (nightly toolchain,
  `armv6k-nintendo-3ds` target) that depends on `../pc-ver/crates/*` by path.
  A separate workspace keeps the nightly pin and devkitPro requirements from
  leaking into the stable PC build.
- `source/` (gitignored) replaces `reference/`:
  - `source/c2-original/` — the user's Carnivores 2 **install** (README called
    this `reference/game/`).
  - `source/c2-source/` — original C++ source (README's
    `reference/c2-original/`), cloned from
    `github.com/videogamepreservation/carnivores2` (mirror of the 2013 Assembla release).
  - `source/mods/` — mod installs.

**ReShade is out of scope.** The user's install includes ReShade
(`reshade-shaders/`, `dxgi.dll/.ini`, `d3d9.dll/.ini`, `opengl32.dll/.ini`).
These are third-party post-processing wrappers, not game data; they are
ignored by every tool and will not be ported to PC or 3DS.

**The released C++ source is not the retail 1.0.4 build.** It has no menu
code (`Interface.cpp` is a fragment) and never reads the `prices` section that
every `_RES.TXT` contains. Where the source is missing, behaviour will be
matched against the retail `carn2.exe` by observation, and noted here.

**`_RES.TXT` keys are matched exactly, not by substring.** The original uses
`strstr(line, "ai")` etc., so any line containing the substring sets the field
— e.g. a character named `'Maiasaura'` would have `ai` reset to 0. We match
whole keys, plus the aliases the substring rule actually made work in shipped
data (`hearK`, `lookK`). Verified: `c2-parity` carries a faithful `strstr`
copy of the original reader and diffs every typed field; no `_RES.TXT` we
have produces any difference, and none would trigger the original's halt. Unknown keys are preserved (`extra`) so mod data survives merge/write.

**Parsers return on-disk values; transforms live in the engine.** Vertex
`*2`/z-flip, `BrightenTexture`, face re-sorting, `TraceC = trace - 1`, and
`_RES.TXT` defaults are applied by `c2-core`, not `c2-formats`. This is what
makes byte-exact round-tripping possible, which the cooker and mod merger need.

**Counts are bounded by input size, not engine limits.** The original has
fixed arrays (1024 vertices/faces, 256 objects, 64 animations…). We reject a
count only if the remaining bytes can't possibly hold it, so mods that exceed
the old limits still load and no malformed file can trigger a huge allocation.

**Synthetic fixtures are generated inside the tests** (`c2-formats/tests/`)
rather than by a separate tool in `tools/`. Same guarantee (no real game data
in the repo), less machinery. A standalone generator can be added if the
parity shim needs files on disk.

**Format parity is checked by byte-exact round-trip instead of a C++ JSON
shim (for now).** Building the original requires MSVC 6-era DirectX/Glide
SDKs. Parse-then-write reproducing every real file byte-for-byte, with the
parser consuming the whole file, is a strong check of the layouts. A shim that
compiles just the loader functions with modern GCC remains an option if a
field's *meaning* (rather than layout) needs confirming.

**License:** superseded — MIT, see the entry above.


### 2026-11-02 — PC secret population and mobile trophy room

PC Options adds “Total number of secret dinos on map” (0–255, default 10),
stored as `secret_dinos` in `c2rs.cfg`. Normal hunts cap unselected huntable
animals after placement, including dialect packs; retained packs get valid
leader/member indices. Zero removes all unselected animals, including ambient
animals, so only selected species remain. Survival waves keep their own roster.

The APK room's generated stands now follow the six-cell floor markings rather
than interpolation between arbitrary margins; their two-cell tiles are centred
on cell boundaries. Old generated `.SPOT` files migrate on load. Mobile trophy
movement wraps between the first and last stand of the closed room. The PC
mobile kill notice and post-kill plaque use smaller sizing; trophy-room plaque
sizing is retained. Visual confirmation in gameplay is still required.

### 2026-11-02 — Bound untrusted archive output and preserve generated installs

The security pass prompted by the local QC review implements ZIP decoded-byte
limits, extraction budgets, path validation in both ZIP VFS and pack output,
and metadata-name validation in mobile/Ice Age import. External RAR/7z extraction
is disabled because its actual expanded output could not be bounded. Generated
launcher installs use staged publication, restore the previous install when
publication fails, and retain/report recovery paths when restoration or cleanup
fails. A busy guard covers jobs and pending completion; PC game launch retains
its job until exit to protect its input folders. Dependency traversal is iterative
with stable ordering, and area-name parsing rejects invalid/overflowed numbers.

VR scope reviewed here: `gpu.rs::Buffer::write`, its mapped size field and raw
buffer/image destruction signatures; `animals.rs` capacity/destruction callers.
Out-of-range writes no longer perform pointer arithmetic. Capacity is read-only,
and destruction APIs explicitly require unsafe caller obligations. A synthetic
allocation test checks bounds without a Vulkan device. This is not a completed
VR ownership audit: constructor-failure cleanup and device/session/resource
lifetimes across scene replacement, session loss and exit still need review and
runtime diagnostics. No headset validation is claimed.

Policy, recovery instructions, validation commands and remaining limits are in
[SECURITY-HARDENING.md](SECURITY-HARDENING.md). Changes preserve gameplay rules;
cosmetic refactors and performance experiments from the review remain separate.

## 2026-11-02 — One launcher job owner

The launcher owns configuration, presentation data, and a single `jobs::Handle`.
Mobile/Ice Age importing, APK-base rebuilding, archive extraction, instance
pinning, recipe verification, recipe-editor pinning, and balance reads run through
that handle. Each worker extraction was validated separately before proceeding.
Tab rendering and build-step construction live in focused `app/` modules;
`app.rs` coordinates navigation and dispatches typed completion results.

A handle stays busy while its worker runs **and until its result is consumed**.
All entry points refuse to replace it, including dropped files. Recipe checks
are batched into one job instead of spawning independent row/base/scan workers.
Completion errors and worker panics release the handle on polling and clear
presentation loading states, allowing another operation. Configuration controls
are disabled during work; tab navigation and the log remain available. Running
the PC game continues to hold the handle until exit, protecting its inputs.

Regression tests exercise overlap rejection, results consumed once, failure and
panic recovery, staged rebuild preservation, recipe verification, editor pinning,
and balance reads. A headless egui test draws every tab without game data. These
checks do not establish native Windows, headset, or console hardware behavior.

## 2026-11-03 — Audit fixes follow parser and address-space boundaries

Reject excessive `_RES.TXT` nesting at parsing, so downstream recursive walkers
only receive bounded trees from files. Do not silently prune or clone a deep
subtree at a recursion limit: cloning would recurse again, and pruning loses
mod data. Serialisation instead uses an explicit stack, preserves out-of-range
sub-block positions at the end, and avoids cloning section bodies.

Bound mobile ELF instruction scans by the file-backed bytes at their virtual
address. Clamping virtual addresses to the file length can silently omit valid
code when section addresses differ from offsets. Validate PKM padding and the
whole encoded payload before output allocation, rather than just estimating
pixel counts from available blocks.

The pinned ZIP dependency already implements CP437 fallback; retain it and test
its behavior instead of maintaining another mapping table. Check tiling's
programmer preconditions in every build, so release cooking has the same clear
failure mode as debug cooking. No gameplay rules change. See
[the audit follow-up](SECURITY-HARDENING.md#2026-11-03-audit-follow-up) for scope,
CI coverage and the distinction between synthetic tests and owner-data parity.

## 2026-11-03 — Select the 3DS CI toolchain explicitly

The formats portability job requires nightly Cargo for its build-std invocation.
Set toolchain: nightly explicitly when using the shared pinned rust-toolchain
action revision. Dependabot can replace a nightly-branch action pin with a
stable-default revision; a trailing nightly comment does not select a channel.
Keep rust-src installed and retain the real 3DS target build as the CI gate.

## 2026-11-03 — Opt-in dynamic time on PC and experimental Wii U

The owner requested a 30-minute day-to-night transition and a 30-minute return.
Use a deterministic 60-minute visual cycle, starting at the selected time;
Dawn is the rising transition, and the same authored assets supply dusk.
Smooth weights interpolate the three authored states. The clock advances by
simulation time, preserving pause behavior, and restarts with the hunt.
Trophy rooms and existing settings default to fixed time. No 3DS or VR option
is added. Spawn conditions retain the selected starting time.

PC keeps the three sky/light maps on the GPU, blends the night-vision tint,
and updates object lighting as the clock moves. Extract the celestial
renderer into `render/sky.rs` rather than expanding the main renderer further.
PC game options now have a bounded scroll viewport shared by drawing and hit
testing, with fractional wheel accumulation and clickable arrows. Reset in
the mobile-style menu includes hidden options.

Wii U keeps cached terrain/scenery geometry: shader grading blends warmth,
night vision and average authored map brightness, while the shadow pattern
stays at the starting time. Refresh only the 256x256 sky texture once per
played second, after the existing GPU synchronization. This deliberately
approximate path is labelled experimental; hardware performance is unverified.
See [Dynamic time](DYNAMIC_TIME.md) for timing and user-facing limitations.


## 2026-11-03 — Dynamic hunts use optional night equipment and current-time scoring

The owner requested a darker, optional long-hunt mode. In dynamic-time hunts,
night vision (150 points) and a flashlight (15 points) are selected through the
existing equipment/loadout budget. They start off and toggle independently:
N/L on PC, right/left stick clicks on Wii U. Fixed-time hunts retain automatic
night vision; 3DS exposes none of the new options. The Wii U stick-click debug
controls remain available in fixed-time hunts.

Dynamic hunts award 20% extra between the dusk and dawn clock stops; this
replaces, rather than stacks with, the fixed Night selection's 10%. Include
the awarded percentage in the score event so kill notices cannot change as
the clock moves. Spawn tables remain selected at hunt start. The flashlight
is a soft camera-facing cone with distance falloff; it does not render shadows.

Shorten the PC option label to "Dynamic time" to avoid its On/Off value.
PC map navigation uses a bounded viewport shared by the map image, markers,
and teleport picking. Wheel zoom anchors at the pointer, right-drag pans and
Home restores the full map. Keep the original map frame fixed and crop marker
geometry/UVs at the viewport edges. Rendering is extracted into hunt_view/map.rs.

PC map zoom and panning are opt-in through "Map zoom / pan" in Video options.
Persist the setting in c2rs.cfg and default missing entries to off. Disabling
it keeps the full map and hides navigation hints/pointer, except the pointer
needed for independently enabled teleport selection. Both PC menu styles share
the setting; console controls are unchanged.

### Extended Night Hunts (optional)

Dynamic time of day, toggleable night vision with point costs, and flashlight gear with a 20% score bonus for night hunts. Off by default; the game plays as the original when disabled.

PC dynamic-time hunts add procedural stars to the existing sky pass. Use
camera-relative direction with a seamless upper-hemisphere projection, so
stars stay fixed while walking rather than scrolling with the cloud texture.
Fade with the night blend and toward the horizon; stars emit light independently
of ground ambient darkening, while retaining night-vision grading. No game
assets or extra textures are needed. Classic skies and console renderers remain
unchanged. GPU pixel tests cover night visibility, daytime/classic absence,
twilight fading and stability under camera translation.

Dynamic-time night scoring checks active night vision at the scoring tick: it
cancels the +20% night bonus while switched on. Carrying inactive goggles or
using only the flashlight keeps eligibility. PC and Wii U supply the active
state to shared scoring before each simulation tick; the scored event retains
the actual awarded percentage. Classic night scoring remains +10%.


### Survival population and spawn boundaries (2026-11-03)

Survival clears all ordinary map wildlife, including herbivores and ambients,
and disables ordinary kill replacements. Only the wave roster populates a
survival hunt. Classic/mobile and MEE waves with a designated spawn box must
stay inside that box. The navigation field covers the fenced corridor including
the box, rather than rejecting spawns beyond the former 96-cell search radius.
After random placement attempts, check cell centres in
it instead of falling back to a ring around the hunter. If no animal can be
placed, report the blocked spawn and retry the same wave after its rest.
Existing modes without a designated box retain their wave placement rules.
Player movement remains enabled, including classic survival, by owner request:
it allows sidestepping carnivores while hill pathfinding remains imperfect.


### Recipe collections and instance hunters (2026-11-03)

A pinned loose add-on collection is loaded as separate child add-ons before
assigning menu slots. Each child retains only recipe-pinned files; recipe load
order and winner declarations still address the collection. This prevents
several Android imports' donor-slot pictures and calls overwriting each other
or the base animals.

PC recipe launches keep hunters and records under `c2rs/instances/<encoded recipe ID>`.
Portable Windows instance builds preserve that ID through `--save-instance`.
Instance hunters start empty instead of importing source-folder trophies.
Direct launches retain the existing shared saves (including Ice Age's separate
shared profile). Existing saves are neither moved nor deleted; cloning an
instance must give it a distinct recipe ID to keep progress separate.

### Experimental PC flashlight beam

(Superseded 2026-11-05: the beam is now switched in the hunt with K, see
"Multi ammo, advanced observer, in-game beam" below.) PC Game options could
select a narrower flashlight cone with twice the reach (40 cells instead of 20). The existing broad beam remains the default. This
changes illumination only: equipment cost, the L toggle, fog and render-distance
limits, and night scoring remain unchanged. It uses the existing surface-light
shader without an additional rendering pass; consoles retain their current beam.

### Points-based survival rewrite (2026-11-03)

The menus now offer Classic and Modded, independently of APK survival files or
MEE `survivalIndex`/arena declarations. Classic uses stock C2 or Ice Age animal
identities (exact name and root model path); it is hidden when fewer than six
stock identities remain, so standalone packs and namespaced imported animals
are not mistaken for the base game. Replacements retaining a stock name and
path remain that stock identity; this is identity detection, not an asset hash
or authenticity check. Modded includes every eligible loaded species.

An animal costs its configured hunt-menu price, including numbered `prices.dino`
overrides from `_MENU.TXT` (or `_RES.TXT` when there is no menu file). Roaming
add-ons inherit the same-AI donor price used by the hunt menu (zero when an
explicit roaming add-on has no donor). Negative or missing prices do not qualify; a configured zero price stays free and is bounded by the
wave cap. Kill scores do not set wave prices.

By default, starting budget B is max(10, 2 × cheapest eligible animal's price),
computed separately for the selected mode's loaded roster. Round n receives
floor(B × 1.1^(n−1)); rounding happens after compounding. Players can override B
with **Survival starting budget** in PC Game options (Automatic or 10-point
steps through 2550), or `survival_budget` in `c2rs.cfg` for other integer values.
Packs can set `survival_start` in the menu script's `prices` section on all
platforms; zero/absent means automatic. A nonzero PC setting overrides the pack
value. Any configured value below the automatic B is raised to it (see "Survival starting
budget floor", 2026-11-20).

Random affordable choices repeat until nothing fits or the platform wave cap
is reached; unused points do not carry over. This budget never reads or spends
the hunter's saved points. For example, prices 50 and 100 give B=100 and round 7
has 177 points. Very late budgets saturate at u32::MAX. Existing platform
population and model-memory limits still apply;
the 3DS loads as many candidate species as its memory check permits.

Missing models, non-attacking AIs, dialect attacks with zero kill distance or
zero running speed, and invalid costs do not qualify. A hunt with no eligible
animal reports an error rather than starting an empty survival.
Movement, health/ammo replenishment, capped wave health, no hunting trophies or
score rewards, and removal of ordinary wildlife remain unchanged. Legacy wave
readers remain internally for compatibility tests; Hardcore/Custom/APK-specific
choices are no longer exposed by the game menus.

### Survival arena correction (2026-11-03)

The points rewrite initially used random maps and circular spawns. That was an
implementation error: Classic/Modded select rosters within the mobile game's
survival mode, not a different arena mode. Both now launch directly from the
mode chooser into Mount Ravan (AREA5), daylight, with only the shotgun and no
equipment. The APK is not required: placement uses the known PC-coordinate
hunter spot and approach box. Budget waves use the existing fenced ravine
navigation and boxed spawn retry, never the circular fallback. The hunter faces
the approach; movement stays enabled. No animal/map/weapon setup pages intervene.
Packs must provide the survival map and shotgun; missing assets produce an error.
Testing an arbitrary first wave on another map did not validate this behavior.

### Survival: only Classic and Modded; stock entries in dialect packs (2026-11-05)

Owner playtest: an Ultimate modpack instance (Modder's Edition over the base,
plus standalones) could not start Classic. Cause: the Reborn standalone's stock
replacements (`allo.car`, `velo2.car`, ...) are original-engine entries
(`runspeed`, `kradius`, no animation keys). With the Modder's Edition as a base
layer the merger treated the base as dialect and did not mark them `nativeAI`,
so they loaded as dialect animals with no gait, speed or kill distance: survival
rejected them all (and they could not move in ordinary hunts either). Fixes:
the merger now marks any entry with an original AI (1-18) and no animation
layout `nativeAI` whenever the merged rules are dialect, and the loader applies
the same rule to packs already built. The Modder's Edition's own entries always
carry animations (only its Hunter, AI 0, has none), so they are unaffected.

Every survival variant not based on the mobile game's is removed: the game
offers Classic and Modded only (mobile Survive files, the dialect's own
`survivalIndex` waves, Hardcore/Custom and the ring spawn are gone, in the
shared code, PC, 3DS, the cook's check and the launcher). Both launch straight
from the chooser into the Mount Ravan ravine with the shotgun. `--survival-modes`
and `--mobile-survival` are still read by `c2-pc` and `c2-cook` and ignored, so
older launch lines keep working. The launcher's survival checkboxes are gone.

### Android (APK) mode: phone menus only, one light at a time, paged animals (2026-11-05)

Owner playtest (PC and Steam Deck, an instance built from the Dinosaur Hunter
APK):

- **Menus.** A game built from an APK has no PC menu frames. Choosing the
  "Original" menu passed the APK folder itself as `--menu-art`, the menu then
  skipped the phone layout and drew empty PC boards (the black screen). `c2-pc`
  now uses the phone's menus whenever the `--menu-art` folder has no frames, and
  the launcher plays such a game (on its own, no standalones) with the Android
  menus only, without changing the Menu choice other instances use. The
  "Experimental mobile layout" choice is gone from the launcher: without the
  APK's pictures (calls, binoculars, map, menu icons) it was not the phone game;
  "Android" is offered only when the base is built from an APK. `--mobile-menu`
  still works from the command line.
- **Night vision / flashlight.** Bought on the gear page (dynamic time), they
  could only be switched with N / L, so a pad or a touch screen could not use
  them. Now: the pad's right stick click (VR's recenter, unused in PC hunts)
  steps off → flashlight → night vision, skipping what was not bought; the
  Android hunt screen shows two round yellow buttons, "nv" and "light", that a
  touch (new: `WindowEvent::Touch`, since the hunt's captured pointer gives
  clicks no place) or a free pointer's click switches. Only one light is on at
  a time, as the owner asked: switching one on turns the other off and greys
  its button. A tap on a button does not also fire. The Wii U keeps its own
  stick clicks.
- **Animals page.** With more than 20 animals (modded rosters) the honeycomb
  used to add rows and shrink every picture. It now keeps the phone's size, 20
  a page (four rows of five), with back / on arrows beside the account and the
  page number under it (also Page Up / Page Down).
- **Scrolling.** The Steam Deck needed its back buttons mapped to the mouse
  wheel for the options list. The pad's right stick and D-pad up / down now
  scroll lists in every menu, and dragging the Android options list scrolls it.
- **Dawn at night** (same report) did not reproduce: the APK's areas carry the
  PC's three light maps in the PC's order (identical averages to the original
  `AREA1.MAP`/`AREA2.MAP`), and Dawn picked in the Android menu renders as dawn
  with dynamic time on (the owner's setting), from the command line and through
  the menu. Left open for the owner to retest.

### Multi ammo, advanced observer, in-game beam (2026-11-05)

Owner requests; none of these is in the original, and all are off by default.

- **Flashlight beam.** The "Narrow flashlight" Game option is gone; K switches
  wide / narrow in a dynamic-time hunt with the flashlight bought, and the
  last choice is kept in `c2rs.cfg` (`narrow_flashlight`, the key the option
  used). Consoles keep their one beam.
- **Multi ammo** (a setting on PC, 3DS and Wii U). With it on, picking the
  tranquilizer asks Half or Full. Full is the original's tranquilizer (the
  hunt option). Half is per round: each carried weapon's rounds (spare
  magazines counted) are split, the odd one lethal, and the hunt starts with
  lethal rounds loaded. The other kind waits aside (`Weapons::stash`); the
  swap control exchanges them whole (chambered rounds too, and a dialect
  weapon chambers its new reserve at once, so the swap is seamless). A shot
  using up the loaded kind loads the other. Each hit marks the animal with
  the round's kind (`Character::darted`, the last hit counts); a darted kill
  sleeps and scores as the tranquilizer's (+25%, no trophy, no ship). Extra
  ammo refills give both kinds half again. Survival drops the split. Controls:
  PC T; 3DS a Switch button under the map with "lethal" / "tranq" under its
  label; Wii U D-pad Left (the vsync probe toggle when multi ammo is not in
  use). HUD: PC two rows, "lethal:" and "tranq:", the loaded one bright; 3DS
  weapon cards `L7 T7`; Wii U the GamePad's ammo line (`+LETHAL:7 TRANQ:7`;
  its HUD texture shows two text rows, the second is the kills).
- **Advanced observer mode** (a setting; with Observer picked). Teleports by
  the map whatever the Teleport setting says, arriving at once with no
  cooldown. Flying moves where the camera looks, jump rises and crouch sinks,
  over the ground and under 8192 units above it, no collision. Time stop runs
  only the camera, map, binoculars, teleports and leaving: no animals,
  effects, clock or day cycle (`real_time` is held, which freezes the dynamic
  cycle), unlike Pause which also freezes the camera. Controls: PC F / T;
  3DS Fly and Stop buttons in the (empty) weapon column; Wii U D-pad Left /
  Y. HuntChoice (Wii U, shared with C) grows to 112 bytes.

### Launcher: pick parts, more menus, Instances layout, Steam Deck fit (2026-11-05)

Owner requests from the launcher backlog.

- **Pick parts** (per standalone, Add-ons tab). `c2_mods::standalone::Skip`
  lists a game's areas, huntables and weapons to leave out (numbers from 1
  in that game's menu order); `Options::skip` holds one per game. The rest
  closes up: area, slot and weapon numbers (and the renumbered menu, call
  and area files) are given in order to what is kept, so the combined menu
  has no holes. Left-out huntables' characters (matched by their menu
  name) are not added. In the kept characters and the spawn / pack tables,
  `areaN` / `charN` words naming something left out are removed from
  condition headers, and a condition left naming none of a kind it named
  is dropped (it could no longer hold); `callNo` / `fearCall` / `dontFear`
  entries pointing at a left-out slot go. Files of left-out parts that
  carry no number (models) are still copied under `MODS/<game>/`, unused.
  Passed as `c2-pc --skip N=area2,dino1,weapon3`, saved as the
  standalone's `skip` in a recipe (and by "Save as instance"). PC only: the
  3DS and Wii U take each standalone whole, as its own pack. Checked on
  Carnivores Triassic beside the Modder's Edition: leaving out one area,
  two huntables and one weapon gives 12 areas, 17 huntables, 13 weapons
  and two fewer characters.
- **Menu choice** (Play tab). New `MenuStyle::Game` with
  `Config::menu_game`: a standalone's own menu frames (`--menu-art` its
  game root); in a recipe `menu = "game:<standalone id>"`. With an APK base
  beside standalones, "Android" is offered (`--mobile-menu`) in place of
  Original / Mod: the APK folder has no PC frames and the combined game
  takes no standalone's `MENUM.TGA`, so those two drew the phone's menus
  anyway. An APK base on its own still plays with the phone's menus only.
  The Windows build uses the same arguments as Play.
- **Stop using** is on the Instances page (a line at the top naming the
  recipe in use, and on its row), so a test recipe is unloaded in one
  click; the Add-ons tab keeps the on/off box and Edit.
- **Steam Deck.** The owner's report: as a non-Steam game the launcher was
  zoomed in and the instances' Play buttons could not be reached, also
  with `WINIT_X11_SCALE_FACTOR=1.0` and the game resolution set. The
  instances grid was wider than the 900-point window (one row: name, path,
  base, status, then four action buttons), with no horizontal scroll. Now
  each instance is a card whose actions wrap below its name, Play first;
  the tabs row wraps too; scroll bars are solid, 12 points wide and always
  shown. A Settings "Interface size" (default Auto) shrinks the UI (down
  to 50%, never above the system's) until an 880x600-point page fits the
  window; fixed sizes 60-150% are offered. Under Steam's game mode or Big
  Picture (`SteamGamepadUI`, `SteamTenfoot`, `GAMESCOPE_WAYLAND_DISPLAY`,
  or `SteamDeck=1` with `SteamAppId`) the window opens full screen;
  `C2_LAUNCHER_FULLSCREEN=1` asks for that anywhere. Needs the owner's
  retest on the Deck.

### Launcher: Auto interface size jitter on the Steam Deck (2026-11-05)

Owner retest (fresh install, no launch option): in game mode the launcher
jittered between the zoomed-in menu and the fitted, full-screen one, so it
could not be used; Desktop Mode was fine. Cause: Auto turned the window's
size in points into pixels with this pass's `pixels_per_point`, but egui
measures that size before the pass at the old zoom and applies a new zoom
only at the start of the next pass. One pass after each change the two
disagree, so the fit came out as the square of the right zoom, then right
again, forever. Desktop Mode never shrinks (the 900x640 window fits), so it
never started. Now the size is converted with the zoom it was measured at
(the last pass's, kept in egui's memory). Needs the owner's retest.

Follow-up the same day: that build never showed its window, on the Deck
(Steam, both modes) or anywhere. It read `ctx.zoom_factor()` inside
`ctx.data_mut`, which holds egui's context lock, so the first frame
deadlocked. Auto now measures with egui's `viewport_rect` instead, which is
in the current pass's points (egui rescales it on the pass a new zoom takes
effect), times the current `pixels_per_point`: no stored state, no lock.
`inner_rect` also turned out to be missing under X11 here, so the old Auto
did nothing there. Checked on the desktop: windowed, frames draw and a
636x345 window settles at 0.575 in one step; full screen at 2560x1440 stays
at 1.0.

### Instance editor: balance, standalone parts, the base game's parts (2026-11-05)

Owner request: editing an instance should set its starting points and
each map's, animal's and weapon's price and score, and leave out maps,
animals and weapons of its standalone games, as the Balance and Add-ons
tabs do.

- The balance is the recipe's `[settings.balance]`, edited with the
  Balance tab's table, over values read from the instance's own game
  (its standalones combined with their parts left out, its add-ons over
  that). Entries whose folder the launcher hasn't been given yet are left
  out of that reading.
- A standalone entry's parts are its `skip` (as before).
- An instance whose **base** is a standalone game (Anachronous, JPHL...)
  had nothing to pick: `skip` only applied to games combined beside a
  base. New: `[recipe.skip]`, applied as a layer of rewritten files over
  the built game (`c2_mods::standalone::leave_out`), like a balance
  file. The left-out parts' blocks and `prices` lines go from `_RES.TXT`
  and `_MENU.TXT`, what is kept is renumbered (conditions, `callNo`,
  map, menu and call files) as the combiner does, and conditions naming
  only left-out parts go. Used by `c2-pc` recipe builds and `c2-cook`
  (so the 3DS and Wii U packs too). Ignored when standalones are combined
  beside the base: their numbering would no longer be the base's alone.
  Left-out parts' own higher-numbered files stay in the pack, unread.
  (Superseded 2026-11-06: "Leaving out the base game's parts", below.)

### A standalone that is on is not also an add-on (2026-11-05)

Owner's test: Genesis Redux as the base, JPHL beside it with a few
animals and weapons picked. With one menu choice the hunt showed JPHL's
menu screens and all of its animals; with another it was right. The menu
choice was not the cause: it only swaps the frame pictures, and the
command line gave the same, correct lists with "Mod", "Original" and
JPHL's own menu. The launcher's build folders showed the failing run had
built `combined-jphl-special-edition+jphl-special-edition`: the same JPHL
folder was also an enabled add-on, which merges all of JPHL (its menu
pictures too) over the combined game. A folder of add-ons holding it
(`addons-extracted/`) does the same once expanded. Now
`Config::enabled_addons` leaves out any add-on whose game is an enabled
standalone (compared by game root, resolved on disk), and the Add-ons
list marks such rows. Not changed: the owner's idea of blocking the
"Mod" menu for Modder's Edition bases (it shows the base's own screens
correctly); "Android" was already offered only on a base built from an
APK.

### An instance's game is its game folder; why BUILD is greyed out (2026-11-05)

Owner's report: the 3DS and Wii U builds stayed greyed out for some
instances (jphl, and others) with every option picked, and said nothing
("set the game folder first" on the Wii U page, with the Game tab set).
Cause: an instance's game was kept as given, the folder picked on its
recipe page or the search folder its base was found under (`source/`,
`addons-extracted/jphl-se`). Play and `recipe verify` search a few
folders down for the game and worked; the build pages looked for
`HUNTDAT` in that folder itself. Now the recipe page keeps the game
folder found in what is picked or found (`config::game_root`, as
`c2-pc` finds it), and on start the launcher corrects the instances it
remembers (once; stored). The BUILD buttons on the 3DS and Wii U pages
list what keeps them greyed out (no game, no SD card, nothing ticked).

Found while checking: the launcher still could not make JPHL Special
Edition's pack. `c2-cook` refused the whole pack when any area's base
(the area, the hunter and every ambient animal placed there) was over
the budget: JPHL's AREA4-6 are (22.3-25.7 MiB of 22 linear; AREA1-3 and
7 fit). It had been built by hand with `--force` (its recipe said so)
and plays on the owner's Old 3DS, because the console checks each hunt
as picked (the ambient animals it actually places, the picks) and
refuses one that doesn't fit ("Too much for this console") instead of
loading it. The cook's figure is the worst case. Now `c2-cook` writes
the pack and names the areas that may be refused; it fails only when
no area fits (`--force` still overrides that). The shrinking it does
was all there and runs as before (Old 3DS textures, thinned animations,
thinned trees and plants).

## 2026-11-05 — Second tagged release is v0.4.0

The owner chose v0.4.0 for the release after v0.1.0, skipping 0.2 and 0.3. Nothing
was published under those numbers. The changelog and notes say so, so the gap does
not look like missing history. Both workspaces and the shared path-package entries
in all three lockfiles move to 0.4.0 with no dependency upgrades, following
`docs/RELEASING.md`.

## 2026-11-05 — Launcher: instances first, and launch protection

Owner's report (PC and Steam Deck): an instance made for a standalone game
(Anachronous) played the Android game. The instance had switched off, the
base game on the Game tab was changed to the APK game, and the instance
kept no game of its own: `RecipeUse::game` was `None` ("the Game tab's"),
so it followed the new game. A base that didn't match the recipe's hashes
was only a warning for desktop bases, so it played anyway. The editor
showed the right base id from the recipe, the Game tab the wrong folder.

Fixes:

- The recipe page keeps the game it checked as the instance's own when the
  instance is used (`recipe_page::Page::game`), so later changes elsewhere
  never move it.
- Launch protection: Play and the builds go on only when the game matches
  the base the recipe names (its hash list), for desktop bases as well as
  APK ones. **Use this game anyway** lets a different version of the same
  game through on purpose (never for an APK base). This differs from
  `c2-pc recipe verify`, which still only warns.
- The editor checks the chosen folder against the base profiles
  (`instances::match_base`, off the UI thread) and says which game it is.

The owner also asked for the launcher to be reorganised around instances
(no global game and add-on setup to get out of step with them):

- Home: Instances (a box each: Play, Build, Options) and Settings only.
  Options (also on right click): Edit, Clone, Fix missing, Delete; Play in
  VR moved here from the removed Play tab.
- Build asks for the platform, then shows only its page with Cancel. The
  "Show the 3DS/Wii U section" settings and the first-launch question are
  gone (`show_3ds` and `show_wiiu` stay in the config file, unused, so old
  configs load).
- Edit: Base game, Add-ons and Balance pages over one instance, with Save,
  Save and exit, Discard changes and Cancel. The instance edited is the one
  in use while editing, so the menu and rule choices shown are its own.
- Fix missing checks the folders the instance was given, then searches the
  mod and add-on folders (the old "search folders" setting) for its base
  game and anything still missing.
- New instance and Clone ask for a name in the window (no file dialog,
  which is awkward in Steam's game mode). The old Game and Add-ons setup
  can still be turned into an instance once ("Instance from the old
  setup").
- Instances from before that kept no game open with none chosen in the
  editor, rather than the launcher's current game: that was the bug.
- Archives can't be dropped on the editor (pins need folders); unpack them
  first. The search for downloads still reads `.zip` files.

Follow-up, same day (owner's report: Play, Build and Options did nothing,
even after a rebuild; boxes cut off):

- Each box laid a click area over its own contents after drawing them, and
  egui gives a click to the widget added last, so the box took every click.
  The boxes are now cells of a grid sized to the window (as many columns as
  fit, all the same size); each cell's area is laid down first and its
  buttons over it. A headless test clicks across a box (Play, Build, right
  click) and fails with the old order.
- Settings no longer exports or imports engine options (the `options`
  module is removed; the 2026-10-23 "engine options file" entry above is
  superseded). Sharing is per instance: **Export…** in Options writes the
  recipe with its patches and its base game's hash list (`bases/`), and
  **Import recipe…** copies one in under a free name. Both copy only
  credits, links and hashes.
- Each box shows its base game, add-on count, a yellow count of what is
  missing (no folder, or the folder is gone; not hash-checked, Play does
  that) and the time played from the launcher (`playtime` in the launcher
  config, per recipe path; measured while `c2-pc` runs), or "Unplayed".

Second follow-up, same day (owner's report: every instance played as
JPHL; the editor showed the right game and Anachronous's animals):

- The instance's game was right. The **Original** menu style passed
  `--menu-art` the old Game tab's folder (`Config::base`), which the owner
  had last set to JPHL, so every instance showed JPHL's menu frames, hit
  maps and slider. Original now takes the retail game from an instance
  whose recipe base is `c2-vanilla` (the edited/in-use one first); with
  none, the game's own menus are shown.
- No other path lends an instance the old Game tab's game any more: an
  instance without a game of its own has none (`recipe_game`), Play
  refuses it, the 3DS/Wii U pages show it as a blocker, and the recipe
  page looks for its base in the candidates (standalones, the mod and
  add-on folders, built APK games) instead of checking the old game.
  `Config::base`, `overlays`, `addons` and `standalones` remain only for
  "Instance from the old setup".


## 2026-11-05 — Third tagged release is v0.4.3

The owner chose v0.4.3 for the launcher release after v0.4.0, skipping 0.4.1 and
0.4.2; nothing was published under those numbers, and the changelog and notes say so.
Both workspaces and our own packages in all three lockfiles move to 0.4.3 (outside
crates that happen to be at 0.4.0 are untouched), with no dependency upgrades,
following `docs/RELEASING.md`.


## 2026-11-06 — PC VR: guns in the hands, vanilla only

The owner's design for VR hunts (full list in `pc-ver/crates/c2-vr/GAMEPLAN.md`,
"Hands-on hunting"): guns float in the tracked hand with no arms, the right
grip held equips, the right trigger fires, the off-hand trigger opens a map
held in that hand, long guns need the off hand on the barrel to fire, and the
sights snap to the eye. No recoil, sway or reloading in VR for now; a
head-aimed gun when there are no controllers.

- **Arms are skipped, not edited.** Each vanilla weapon `.CAR` keeps its
  hands and sleeves as separate mesh pieces with their own bones, so VR
  leaves those pieces out at load and uses the old hand's position as the
  grip point. The game's files are untouched.
- **Vanilla guns only.** Two-handed support, sight lines and grip points need
  per-gun knowledge that modded models don't carry and can't be guessed
  safely. Modded guns stay out of VR hunts until a per-gun VR config can be
  dropped in beside a mod.
- **The flat game is unchanged.** The VR shot comes from the muzzle through an
  optional aim given to `c2-core`; with none, the eye ray and the original's
  recoil apply as before.
- **Which button is the support hand's:** the off hand's trigger is the map,
  so supporting a long gun uses the off hand's grip (the controller's other
  trigger).

## 2026-11-06 — Android app: the PC frontend, APK bases only, 8 picks

M19's first build (`android-ver/`). The owner's rules: the Android version
needs a game built from the player's own mobile APK (Dinosaur Hunter or Ice
Age) as its base, so it can use that game's touch menus and buttons; modded
means that base plus add-ons (no standalones); at most 8 animals and 8
weapons per hunt, because more is too hectic on a phone for now.

- **Same frontend, not a new port.** `c2-pc` is now a library plus its
  binary (`cli.rs` holds the command line), and `android-ver/c2-android` is a
  `cdylib` with `android_main` that runs `c2-pc play`. wgpu, winit and kira
  (AAudio) all target Android, so nothing is duplicated. It is a separate
  workspace like `3ds-ver/`, so PC builds never compile it.
- **No game data in the APK** (§2). The app reads `game/` and `addons/` from
  its folder on the phone; `game/` must carry `from-apk.txt`, or the app
  stops with a message in `c2rs.log`. Saves go under that folder too
  (`XDG_DATA_HOME` is set there, since Android has no home).
- **The cap is a general flag**, `--max-picks N` on `c2-pc play`; Android
  passes 8. Unset on PC, so PC behaviour is unchanged. It counts animals and
  weapons separately and refuses only new picks.
- **Android lifecycle:** the window surface is dropped when the app is paused
  and remade from the kept adapter on resume (`Gpu::window_target`), in the
  colour format the pipelines were built for. If the GPU refuses wgpu's
  default limits, the device is requested with the adapter's own.
- **Touch, for now:** the first finger acts as the mouse. That works for the
  menus, but the hunt still needs the mobile game's own controls (stick,
  fire, weapon buttons). Back maps to Escape.
- **One run per process** (found on the first device run, 2026-11-06): Android
  can start the activity again in a process that already ran it; winit allows
  one event loop per process and `tracing` one global logger. The app logs
  once per process and exits the process when the game ends. Launch problems
  (no `game/`, not APK-built) are shown on screen (`c2_pc::notice`), and the
  soft keyboard opens while a scene takes text (`Scene::wants_text`: the
  hunter registration).
- **Android's own event loop** (2026-11-06, after the owner's first hunts on
  a Retroid Pocket 5): winit's Android layer gives pad buttons as unnamed
  keys and turns analog sticks into touches (the left stick only), and
  `gilrs` has no Android backend. The app now runs its loop on
  `android-activity` itself (`c2-pc/src/app_android.rs`; the PC keeps winit
  in `app_desktop.rs`) and feeds pads into `c2-pad`, which has its own
  positional buttons now (gilrs only off Android). Android's A is the bottom
  button.
- **The phone's hunt buttons, only while touching.** An APK game's hunt shows
  the mobile game's own buttons (its `GUI` sprites) while the last input was
  a touch, and hides them when a pad or a key is used, as controller-friendly
  phone games do. The PC never shows them unless a touchscreen is used. The
  buttons act as a virtual pad (`Scene::before_update`), so the hunt reads
  them as pad actions and taps no longer fire. The layout follows the owner's
  screenshots of the mobile game: compass (map) top left, binoculars under it
  replaced by fire while a weapon is in hand, stick bottom left, call top
  right and the weapon in use under it; a tap calls or draws / holsters,
  holding opens the hexagon picker (slide, let go; off the hexagons cancels).
  The "menu" tab opens the hunt menu, whose hexagons take taps; the phone's
  in-hunt Options are left out (options stay in the main menu, owner). Ours:
  the stick pushed all the way runs; no jump or crouch buttons yet.
- **The light buttons are touch buttons too** (owner, 2026-11-06): the nv /
  light discs show only while touching, like the rest, placed under the
  weapon button. With a pad or the keys they hide (N, L and the pad's right
  stick click switch the lights). Before, they showed whatever the input
  and jumped to a new place when a touch began, so a tap there hit the call.
- **Packaging without Gradle:** `build-apk.sh` uses only the NDK and SDK
  build-tools (aapt2, zipalign, apksigner), with native libraries stored
  uncompressed and 16 KiB aligned.

### Leaving out the base game's parts, beside add-ons and standalones (2026-11-06)

Request: choose which of the base game's maps, animals and weapons an
instance keeps, so modded content can supplement or replace them; in the
recipe and on the instance editor's Base game page.

- `[recipe.skip]` (above, 2026-11-05) now applies whatever is combined:
  the `leave_out` layer goes over the finished game in `c2-pc recipe
  build` (so Play), after the standalones are combined and the add-ons
  merged. The base's parts come first in a combined game (`standalone::
  build` appends each game's areas, slots and weapons after the base's),
  so the base's numbers 1..N are the same there as in the base alone, and
  everything after moves up by as many as were left out. Checked on
  Carnivores 2 + the Modder's Edition, Carnivores Triassic beside it and
  one add-on: leaving out area 1, the second animal and the first weapon
  gives 12 of 13 areas, 18 of 19 huntables, 13 of 14 weapons; Triassic's
  maps and the add-on's `area`/`char` conditions moved down by one.
- Left-out animals are matched by name. The combiner renames a
  standalone's or add-on's animal that shares a base animal's name
  (`Name (Game)`, `Name (add-on)`), so only the base's own goes.
- The picker reads the base as it is built: the game with its overlays
  (`standalone::base_parts`, over `vanilla(bases)`), so a Modder's Edition
  base lists the Modder's Edition's roster, not the stock `_RES.TXT`.
  Before, it read only the first folder.
- Leaving out every area of the whole game is refused at build time (the
  hunt menu would have nothing to pick). Leaving out all of the base's
  animals or weapons is allowed, with a note in the editor, since add-ons
  or standalones may bring their own.
- Consoles: `c2-cook --recipe` already applied `[recipe.skip]` to the
  base + add-ons pack. A recipe with standalones is built with `c2-pc
  recipe build` first, so its output carries the leave-out too.
- Not done: putting a modded animal into the left-out one's slot (it is
  added after the kept ones). Menu order is the only visible difference.

### Experimental Advanced tab in the instance editor (2026-11-06)

A place for instance options still being tried out, kept out of the
regular pages. It is a fourth editor tab after Balance, shown only when
`Config::show_advanced` is on (Settings > Experimental; off by default,
saved in the launcher's config, not in recipes). Opening a hidden tab
falls back to Base game. It holds no options yet.

### Hardcore survival (2026-11-06)

Request: a hidden survival mode, like Modded but locked behind an in-game
setting ("Enable hardcore survival mode", off by default since it is not
in the original), played at endless dynamic-cycle night with the radar
and the flashlight.

- `SurvivalKind::Hardcore`: Modded's roster and budget (`roster` already
  takes everything but Classic's stock filter). `SurvivalKind::ALL` stays
  Classic and Modded, the always-offered pair, so the Wii U's index
  mapping and `c2-cook`'s pack checks are unchanged.
- The darkness is the dynamic cycle's night (ambient light at 12%, stars,
  the night fade colours) whatever the "Dynamic time" setting says:
  `DayCycle::endless_night()` starts at the night stop and is held, so
  time played never moves it. Restart keeps it held and the flashlight on.
- The kit: the flashlight is carried and starts on (L toggles it, K the
  beam, as in any dynamic-time hunt); the radar is on whatever the save's
  gear; the shotgun, as in every survival. The rifle was tried first and
  dropped the same day: its power (4) is over the wave health cap (3), so
  every hit is a kill, which made the mode too easy. Unlimited ammunition
  as in every survival.
- PC only for now (`PcSettings::hardcore_survival`, `c2rs.cfg`). The 3DS
  and Wii U menus don't offer it; the 3DS menu's description match takes
  it with Modded so it compiles.
- HUD: the flashlight's "L: Flashlight On/Off" label (an early testing
  aid) is gone; the beam shows whether it is on. The survival's wave box
  sits under the weapon's rounds (top left) instead of over them, at the
  lowest the rounds have reached since that weapon was drawn, so it
  doesn't move up as shells are fired (`hunt_view/survival_hud.rs`).
- Checked with `c2-pc hunt AREA5.MAP --survival hardcore --sim` screenshots
  on the stock game: night held, flashlight cone lit, wave 1 bought; an
  idle hunter was killed by a Velociraptor within 30 s.

## 2026-11-06 — "Map puts the gun away" (setting, on by default on PC)

The original opens the map only with the weapon put away (`MapMode` is
refused while a weapon is out), so a hunter with a gun drawn has to put it
away first. The owner asked for the map button to do that itself, on PC as
on the phone: with **Map puts the gun away** on (`map_holsters` in
`c2rs.cfg`; `HuntOptions::map_holsters` in `c2-core`), the map pressed with a
weapon out puts it away and the map opens once it is. Pressing the map again
while it waits, or taking a weapon out, cancels it. Map to gun needed no
change: taking a weapon out already closes the map. Off in `c2-core` by
default, so the 3DS, the Wii U and the parity harness keep the original's
rule until they offer the setting.

## 2026-11-06 — PC "Foliage distance" slider replaces "Far sprites"

The original switches an object from its model to its far sprite at
`ctViewRM` cells (`Game.cpp`: 24). A debug key in the original moves it
from 4 to 60 cells (`Hunt2.cpp: ChangeViewR`). The PC had only an on/off
switch: sprites at 24 cells, or models all the way. Video options now have a
**Foliage distance** slider (`model_distance` in `c2rs.cfg`, 0..=255). Every
map object counts as foliage: trees, bushes and rocks are all RSC objects, and
the game has no separate class for plants.
- 0 is the original's 24 cells (the default).
- In between, the slider runs linearly from 24 cells to the hunt's render
  distance (`PcSettings::model_cells`).
- 255 means models all the way, no sprites.

An old `far_sprites = 0` reads as 255, so a saved "off" keeps its look. The
slider has no lower setting than the original's; the PC has no need to cut
below it. The 3DS's separate `object_view` cull (objects past it as sprites
or not drawn) stays 3DS-only; the PC never used it.

## 2026-11-06 — PC "High-end view" (off by default; experimental on Android)

A Video option for strong hardware, `high_end_view` in `c2rs.cfg`. Off, the
hunt draws as before (screenshots of the default and the old maximum match
the previous build's, apart from the animated clouds). On:
- **Render distance** reaches 1024 cells (`HIGH_END_RENDER_CELLS`), the
  whole map from anywhere on it, instead of 384.
- **The ground in detail levels** (`render/terrain.rs: window`,
  `shaders/terrain.wgsl: lod_cell`). Within 128 cells (`LOD_FINE_CELLS`)
  every cell is drawn, as the original does. Each level out is a square
  ring twice as wide, made of cells twice as large: at 1024 cells, 4 levels,
  about 1.6 M vertices against 3.5 M for the old 384-cell window at full
  detail. The levels are centred on the coarsest grid (8 cells), so the
  full-detail square moves in 8-cell steps. Where two levels meet, the finer
  level's in-between edge vertices take the mean of their neighbours along
  the edge, so there are no gaps. A larger cell stretches its top-left
  cell's texture over itself. Water uses the same levels.
- **Objects fade from model to sprite** over 4 cells (`FADE_CELLS`) instead
  of switching outright, with a 4x4 ordered dither (`Instance::dither`), so
  no sorting is needed. The original's own crossfade is commented out in
  `Render3DFX.cpp: _RenderObject` (its `GlassL` band at `ctViewRM`), so this
  is not original behaviour and stays behind the option.
- **The animals keep the 384-cell rules.** `ReplaceCharacterForward` places
  an animal past `render_r` and `small.rs`/`huntable.rs` move it there once it
  is 20 cells farther. With `render_r` at 1024, every spot would be off the
  map, so animals would never be moved ahead of the hunter. The hunt's
  `render_r` is capped at `MAX_RENDER_CELLS`; only the drawing goes
  farther.
- The depth buffer is 32-bit float with standard Z and a near plane of
  16: at 1024 cells the depth step at the far edge is about two cells, so
  far shorelines may flicker. Reverse Z would fix this if it shows.
- Android shows it as "High-end view (experimental)": the same code, but
  phones vary far more than PCs.

Viewer: `c2-pc area MAP --view 1024 --high-end --foliage CELLS`.


## 2026-11-06 — Observer mode places the picked animals and keeps the radar

Observer mode used to drop the picked animals and the accessories at launch
(PC `menu.rs: launch_hunt` and `save_equipment`, 3DS `menu.rs: setup` and
`store_equipment`, `hunt.rs: load`, VR `menus.rs`). The hunt then placed the
original's random mix of the first huntables, the radar was off, and nothing
the player picked was placed or shown on the map. The menus still let the
player pick animals and accessories for free in observer mode, so the picks
looked like they were being used.

The original game takes `din=` (`TargetDino`) and `-observ` separately
(`Game.cpp`), so an observer's hunt with picked animals places those animals
and colours them on the radar like any other hunt. Observer mode now keeps the
picked animals as targets and saves the accessories as picked; it still carries
no weapons. With no animals picked, the hunt still places the random mix. The
Wii U setup already worked this way. The 3DS summary lists the animals under
"Observer: just watch". This replaces the observer line in "PC VR: the hunt
setup on the panel" (2026-10-29).


## 2026-11-06 — Predation: carnivores hunt herbivores (an opt-in setting)

Not in the original game, where every animal reacts only to the hunter. An
advanced instance setting, off unless a recipe's `[settings.predation]`
turns it on (`docs/MODDING.md`). The launcher writes it into the built game
as `HUNTDAT/_PREDATION.TXT`, so PC, Android, VR, 3DS and Wii U read the same
file; survival and the trophy room leave it off. PC is the tested platform;
the launcher labels the others experimental.

How it works (`c2-core/src/dino/predation*`):
- **No new AI per family.** Each step, an animal with a goal is shown a
  different "hunter" (as survival's `lure` does): its prey, a point far
  beyond what it flees, or, for AIs that run from the hunter, the target
  mirrored through the animal so it runs toward it. The original's and the
  Modder's Edition's AIs then chase, flee and kill as they do the hunter.
  A `KillHunter` from a steered animal is taken back and becomes the kill of
  its target, which plays its own death; the predator then eats for 12 s
  and rests 30 s. (Replaced by an explicit target: "Predation phase 2:
  explicit AI targets" above.)
- **Kill clips are for the hunter only.** The step that "kills the hunter"
  switches the AI to its hunter-kill clip; for a kill of another animal the
  pose from before that step is put back and the clip picked separately:
  - Carnivores eat with the ground-feeding clip the Velociraptor and
    Allosaurus kill the hunter with: the original AIs' `eat` clip, or a
    dialect kill type with `hunterAnim = 0` (HUNT_EAT) that is not
    `hunterSync` or `carryCorpse`. Kills staged around the hunter's body
    (the T-Rex lift; add-ons such as Suchomimus, Sigilmassosaurus,
    Carcharodontosaurus, Manospondylus) are skipped; a species with only
    those sniffs at the body (T-Rex `SMEL`, the dialect's first
    `smellAnim`).
  - Herbivores gore and run on, as the original's Chasmosaurus does with
    the hunter: no kill clip and no eating, even where a dialect herbivore
    has a kill type.
- **Chases stay in range.** Raptor-family AIs give up on a hunter past
  `ctViewR * 128`, and animals sense each other farther than that, so a
  chasing AI is shown a point at most 10 cells along the way.
- **Triceratops** (the original's defensive AI charges within
  `256 * 16 + OptAgres / 8` and runs beyond) is steered by distance: shown
  the target when near, the mirrored point when far.
- **Senses** follow `CheckAfraid` without its look traces (too costly for
  every pair, especially on the 3DS); the distance is doubled instead, for
  the cover they would find. A running animal can also be heard. Goals are
  re-picked every 300 ms. Measured on stock Area 1 (25 animals): 0.04 ms per
  step on PC.
- **Hunter first** (the default): a carnivore that has noticed the hunter
  drops its prey. `CheckAfraid` now also checks a stock carnivore chasing
  prey (it skipped any animal already alarmed), only marking it aware; and
  `MakeNoise` marks stock animals aware too (read by nothing else).
- **Roles** come from the AI unless tagged: the original's raptor, Allosaurus,
  Spinosaurus, Ceratosaurus and T-Rex AIs and the dialect's carnivore AIs are
  carnivores, other huntables herbivores; flyers, fish, ambients and
  brachiosaurs take no part.
- **No trophy**: kills are recorded only from the hunter's shots, so a body
  left by a predator scores nothing. The face-off between carnivores within
  10% of each other has the cheaper one run off; no roar clip is played yet,
  since the original's carnivores other than T-Rex have none.


## 2026-11-06 — Predation review fixes (phase 1) and observer accessories

Four isolated fixes from the predation code review, each with a regression
test that fails without it (`dino/predation/tests/regressions.rs`,
`game/tests/session.rs`):

- **Feeding ends when alarmed.** A kill leaves the predator calm (state 0,
  unaware), so `predation::step::feeding` now stops the meal when the state
  is set or the hunter is noticed: a shot (`Hunt::damage`), a heard shot
  (`make_noise`) or `CheckAfraid`. Before, the 12 s meal skipped the AI
  entirely and a feeding animal was a free kill.
- **Equal prices never fight.** Carnivore fights and `Rules::outranks` used
  `cb <= ca * 0.9`, true for 0 vs 0, so unpriced carnivores (roaming
  add-ons, ambient carnivores) hunted each other and each outranked the
  other. The comparison now also requires `cb < ca`, matching the doc and
  the launcher tooltip.
- **Prey stops fleeing a predator that has lost interest.** Prey kept
  `Goal::Flee` while the predator lived within 8192 units, and steering
  renewed its fear each step. How close a predator must be to scare
  (`menace` in `predation/run.rs`) now depends on what it is doing: any
  distance when after this animal, 4096 when ready to hunt, 1024 when
  eating, resting or chasing another animal; fleeing stops at twice that
  (at most 8192). A herd can graze near a predator that is eating.
- **Observer hunts drop the saved accessories.** Since observer mode keeps
  the saved accessories (entry above: the radar), the hunt applied camo,
  scent and the tranquilizer to an observer too. `HuntOptions::for_hunt`,
  called by `Hunt::new`, clears those three (and half tranq) in observer
  mode on every platform; the radar stays and the save keeps the loadout.

`c2-parity predation`, 600 s, same seed: Area 1 10 -> 11 kills, Area 3
4 -> 4; step cost unchanged (0.035-0.042 ms average).


## 2026-11-06 — Predation phase 2: explicit AI targets

Predation used to steer an AI by overwriting `ctx.hunter` with the prey,
then undoing part of it afterwards: removing the `KillHunter` event,
restoring the pose, and swapping `aware_hunter`/`heard_shot` back. The rest
leaked. Pack alarm and attack flags raised by a member chasing prey made its
packmates charge the real hunter. Sounds were filtered by distance to the
prey rather than to the player. A pack member fleeing a predator alarmed
the others, who then fled from the hunter's position.

Now (`c2-core/src/dino/mod.rs: Target`, `herd.rs: target_of`):
- `Ctx::hunter` is always the player: sounds and re-placement use it.
  `Ctx::target` is what the AI chases or flees, of kind `Hunter`,
  `Waypoint` (survival's `lure`), `Animal(n)` (a predation hunt or charge)
  or `Place` (a body to scavenge, or a point beyond what it flees). It
  carries what the animal knows of it (`aware`, `heard_shot`); for the
  player these are `aware_hunter`/`heard_shot`, so the AIs read them from
  the target.
- Every AI's kill goes through `Ctx::strike`: a `KillHunter` event for the
  player, `Ctx::struck` for an animal target, nothing for a waypoint or a
  place (replacing the `lure.is_none()` checks). The hunter-kill clip (and
  its slowdown) is played only on the player, so no pose restore is needed.
  The herd hands `struck` to `Predators::finish`, which counts it only on
  the animal the AI was steered at.
- Pack flags are written only when the target is the player or a waypoint
  (`Target::alarms_pack`); otherwise the AI gets a copy of the pack, so it
  still reads the pack's state but its writes are dropped. A pack member
  fleeing a predator passes its `Flee` goal to packmates with no goal of
  their own (`Predators::flee_as_packs`), so the pack runs from the
  predator.
- Still in place: `CheckAfraid`'s case for stock carnivores chasing prey.
  Steering still alarms an animal (`state`, `afraid_time`), which would
  otherwise stop `CheckAfraid` from looking at it for the player.

Tests (`dino/predation/tests/targets.rs`), stock and dialect AIs: a far
chase makes no sound for the player, a dialect kill strikes the prey with no
hunter kill or kill clip, a hunting pack member raises no pack flag, and a
dialect herd flees the predator, not the hunter. Each one fails with its
part of the change reverted. `c2-parity predation`, 600 s: Area 1 10 kills,
Area 3 5 (phase 1: 11 and 4); no hunter kills; step cost unchanged.


## 2026-11-06 — Standalones beside the mobile base on Android

Request: try a standalone modded game in the Android app, with the game
built from the Dinosaur Hunter APK as its base. Until now Android took the
APK base plus add-ons only.

- **The combiner takes an APK-built base.** `standalone::build` needed a
  `_MENU.TXT` (the Modder's Edition's), which an APK-built base has not.
  Such a base lists its areas, prices and roster in `_RES.TXT`, which the
  game already reads as its menu when there is no `_MENU.TXT`
  (`menu_txt`). The combiner now does the same: with no `_MENU.TXT` and
  areas in `_RES.TXT`, that serves as the base menu and the combined menu is
  written as a new `_MENU.TXT`. A base with neither still asks for the
  Modder's Edition.
- **Combined on the PC, not on the phone.** `play --standalone` rebuilds
  the combined game at each start; that is fine on PC but not for a
  500 MB game on a phone. So the app keeps one `game/` folder, and
  `c2-pc combine` makes it. The combined game keeps the base's
  `from-apk.txt` and `mobile-survival.txt` (the app requires the first;
  the 3DS cook takes the second), so no change to the app's launch rules.
- **Checked** with Carnivores Anachronous beside Dinosaur Hunter: 12 areas
  (the base's 7, then Anachronous's 5), 28 huntables, 15 weapons. On PC
  with the app's arguments (`--mobile-menu --max-picks 8`) the three hunt
  setup pages list all of them (animals paged, 1 / 2), and a simulated
  hunt on area 8 renders with the phone's buttons. On the Retroid Pocket 5
  the app starts on the combined game and lists the Anachronous animals.
- **Known gap:** the standalone's areas, animals and weapons show as names
  in the hexagons; the phone menu draws only pictures of the mobile game's
  kind. Long names are cut off.

## 2026-11-06 — Android rendering performance (GPU-bound on a Retroid Pocket 5)

Hunts on the Retroid Pocket 5 (Adreno 650, 1920x1080) stayed playable only
with the view sliders at their lowest. Measured on the device with the new
frame log (`c2rs.log`, every 5 s), the limit was the GPU: the game thread
is about a quarter busy. Changes, with their effect on the Retroid:

- **Frustum culling** (`render/frustum.rs`), all platforms. The ground and
  water are drawn as 16x16-cell chunks, instanced, and only the chunks the
  camera can see are sent; water only where a chunk has water. Object
  chunks and animals outside the view are skipped too (animals are not
  posed either: the pose only feeds the GPU). The picture is unchanged
  (PC screenshots byte-identical before and after). Area view at 200
  cells: 20 -> 45 fps.
- **Ground levels past 128 cells always on Android**, independent of
  High-end view (`area_view.rs`, `GROUND_LEVELS_ALWAYS`). Full detail out
  there cost the most and shows little; within 128 cells, which includes
  the original's whole view range (42-104), the ground is as before. The
  PC keeps this behind High-end view. Area view at 300 cells: 43 -> 60 fps.
- **Mip levels for the ground's and models' textures, Android only**
  (`mips.rs`, `gpu::WORLD_MIPS`). The original builds them too
  (`MIPMAP = TRUE`; `CreateMipMapMT` halves the textures and the D3D
  renderer switches to the half-size one past 10 cells for the ground and
  12 for models). The levels use the original's rule: a block's coverage
  is its top-left texel's, its colour the average with clear texels
  counted as the top-left one, so far foliage stays as dense. The GPU
  picks a level per pixel (nearest level) rather than per object by
  distance. Not on the PC yet, to keep its look unchanged; offering it
  there would follow the original. Hunt at the owner's settings: about
  47 -> 53 fps.
- **Object chunks drawn nearest first**, all platforms. Sprites and leaves
  discard, so the GPU can't reject hidden pixels before shading them
  unless something nearer already wrote depth. Only the draw order
  changes; on PC 7 pixels of 921,600 differed across 7 views (equal-depth
  overlaps). Hunt at render distance 255, sprites from 24 cells: 42 -> 60
  fps on the run measured.
- **Less CPU per frame.** Dynamic time lit every object each frame with
  map lookups; the light is now split into the parts that never change
  (`ObjectLight`, stored per object at load) and one blend per frame, the
  same formula and results. Instances go straight into the upload buffer
  (one copy instead of two), and the per-model lists are reused between
  frames. On this driver the frame waits in `present` for the GPU, so CPU
  and GPU time add up and CPU savings count.
- **Resolution option, Android only** (Video options, 50-100% per side,
  `render_scale` in `c2rs.cfg`). The swapchain is made smaller and the
  phone scales it up; touches are scaled to match. Not in the original.
  It helps less than expected (a hunt gains 5-8 fps at 50%): pixel fill is
  not the main cost.

Overall: a hunt at the owner's settings went from about 47 to 54-58 fps,
at the highest render distance from about 40 to 45-55 depending on the
landing spot; the map viewer holds 60 fps at every render distance on the
five stock areas.

Tried and not kept: Mailbox present mode (slightly slower) and a swapchain
latency of 1 or 3 (no repeatable change).

Still open: the ground's vertex work is the remaining cost (on a heavy
landing, skipping the ground alone reaches 60 fps). Each cell computes six
unshared vertices; options are fewer full-detail cells on Android or
sharing vertices, which needs the per-cell texture and rotation moved to
the fragment shader.

Measuring: `files/args.txt` in the app's folder (one argument per line)
replaces the launch arguments, e.g. `area`, a map path, `--view`, `384`;
`c2-pc hunt --seed N` gives the same landing and animals each run (random
hunts vary by about 15%). The APK is `profileable` from the shell, so
`simpleperf record --app io.github.c2rs` samples it.

## 2026-11-06 — Android: one app per named instance

Android keys an app by its package name, and the app's files folder
(`Android/data/<package>/files/`) follows it, so a second instance used to
replace the first. The launcher's Android tab now takes a name per instance
(`InstanceBuilds::android_name`). Empty keeps the shared `io.github.c2rs`;
a name gives `io.github.c2rs.<segment>`, the segment being the name
lower-cased, letters and digits kept, every other run turned into one `_`,
leading digits dropped (a package segment starts with a letter).

How the APK is renamed: the manifest (`android-ver/AndroidManifest.xml`,
included in the launcher) has its `package` and `android:label` replaced,
`aapt2 link` builds a fresh APK from it, the engine library is copied in
from `c2rs.apk` as a raw zip entry (still stored, so Android maps it from
the APK), then `zipalign -P 16 4` and `apksigner` with the debug key, the
same steps as `build-apk.sh`. Patching the binary manifest inside the APK
was the alternative; it still needs re-signing, so the SDK is required
either way, and re-linking from the source manifest is simpler to keep
right. The native code takes its files folder from the activity, so
nothing in the engine knows the package.

The same debug key signs every variant, so updates install over each
other. Renaming an instance later makes another app; the old one stays
until uninstalled.


## 2026-11-07 — Predation phase 3: one scan per animal

`Predators::think` (every 300 ms) walked the herd up to five times per
animal: the first animal charging it, then `nearest()` for predator, rival,
prey and body, each pair with a square root in `senses()`. Now
`predation/scan.rs` (`Scan::new`) makes one pass per animal. It notes the
first charger and checks each pair's relations once. Only the kinds the
animal's goal can turn to are considered (`Wants`: charging only for
defensive herbivores, prey only for carnivores not busy with the player,
bodies only for scavengers). The nearest per kind is chosen by squared
distance, and an animal clearly beyond the senses' reach (`kr > 3`, with a
1% margin on the squared distance) is dropped before the square root.
`senses()` itself is unchanged and still decides at the boundary. Ties keep
the earlier animal, as `min_by` did, so goals are bit-identical.
`c2-parity predation` kill logs and end-state digests match the previous
build on Areas 1–5, both priorities, at the stock population and at 20, 40
and 60 animals.

The cost is measured by `predation/bench.rs` (`fill`, `gather`, `measure`),
shared by `c2-parity predation --count`, `android-ver/bench-predation.sh`
and the 3DS (SELECT then X in a hunt, or the `animals` / `prof` / `bench`
script commands, written to `bench.txt`). On a desktop PC, a 60-animal
`think()` went from 27 µs mean / 48 µs worst to 15 / 26, about 10% of a herd
step. Console figures are still to be measured; see
`docs/PREDATION-PERF.md`.

Still O(n²): a spatial grid would cut it further, but at 60 animals the
pass is a small part of the step, so it waits for console numbers that
call for it.


## 2026-11-07 — Instance rules: `_RULES.TXT`

The Advanced tab's times of day, locked settings and spawn rules are one
recipe section, `[settings.rules]` (`c2_mods::rules`), written into the
built game as `HUNTDAT/_RULES.TXT` (`c2_formats::rules`), as predation is.
Every platform reads the same file, so a rule is never implemented per
backend twice.

- Areas are keyed by map name (`area3`, a `.c2map`'s project) in the file
  and by area title in the recipe. The build resolves titles against the
  built game (`balance::area_maps`), after the base game's parts are left
  out and add-ons are numbered, so renumbering never points a rule at the
  wrong area. Animals are matched by name; `X #2` is the second one so
  named, as the balance editor lists them.
- Spawn rules run once placement is done (`Hunt::apply_spawn_rules`). The
  picked animals are capped per area (`cap_population`, whole packs kept).
  Then each secret animal is placed as the original's main population is
  (`PlaceCharacters`: anywhere within ±500 cells of the centre, at least 40
  from the hunter, `check_place_collision_p`). On PC this happens after the
  "secret dinos" cap, so a rule's animals always come.
- `hide NAME` was added beyond the request's list. Leaving a huntable out
  of the base game removes its character, so it could no longer spawn as a
  secret. The "herbivores to pick, carnivores to track" instance needs
  animals that are in the game but not in the menu.
- Locks are applied when settings load and undone when they are stored.
  `c2rs.cfg` (PC) and the 3DS settings file are shared by every game, so a
  locked value must not replace the player's own. The Wii U's settings
  file belongs to its app (one pack), so its locks are applied to the
  choice directly.
- The settings rows a lock hides are matched by label (PC), button (3DS)
  or row id (Wii U). Only the eight listed settings can be locked.
- The base game's parts picker moved from the Base game page to Advanced,
  as asked: the Advanced tab gathers what a modpack maker configures, and
  stays hidden by default. Existing `[recipe.skip]` lists still apply with
  the tab hidden.
- Ammo is the weapon's `shots` (`WeapInfo.Shots`, `Resources.cpp`), already
  kept by the balance file. The Balance tab now shows it in the weapons'
  third column, which was empty.


## 2026-11-07 — Gameplay regression scenarios (`c2-regress`)

- The script lives in `c2_core::scenario` (no I/O, `portable-hunt`), so the
  3DS and Wii U apps can later run the same stages. The CLI, recordings and
  reports are a new crate, `c2-regress`, rather than more subcommands in
  `c2-parity`, whose `main.rs` is near the file-size limit.
- Rendering reuses `HuntView` through `c2-pc regress` (a child module,
  `hunt_view/regress.rs`) instead of a second renderer. It swaps in the
  scenario's hunt, built from the same species and weapons, and drives
  `HuntView::step` one tick per frame. Headless and rendered checkpoint
  hashes match.
- Test mode pins positions between ticks (`Hold`) instead of adding a
  gameplay option. Normal play is unchanged, and AI, animation and sound
  logic still run. Shots go straight ahead with every animal at least 4°
  off that line (checked at set-up), so nothing is hurt.
- Carnivores 1 is reported unsupported: it is a non-goal (§1) with no
  loader. Carnivores 2 has no Triceratops, so the scenario uses
  Chasmosaurus with T-Rex, Allosaurus and Stegosaurus.
- The original has no change-gun or change-call screen. The original's
  call switch shows an icon for 2048 ms, and that icon is the core's
  "call icon" stage. The pickers are PC additions and are checked in the
  render pass only; headless reports them unsupported.
- The PDF writer is ours (~200 lines): images go in as their PNG zlib
  stream with `/Predictor 15`, so it needs no PDF or compression crate.
  `serde_json` was added (with `itoa` and `zmij`): five JSON outputs and
  reading them back for comparisons.
- No video recording: it would need an encoder dependency.
- Fixed while verifying: a test in `render/frustum.rs` used glam's
  deprecated `Mat4::look_to_rh`, which failed `clippy -D warnings`; it now
  calls `glam::camera::rh::view::look_to_mat4`.
- Reference baselines are published from the vanilla games: this engine on
  the retail Carnivores 2 and Ice Age data (the original executables cannot
  be scripted). Only scores go in the repository (manifest, metrics,
  events). Screenshots are renders of the game's art and stay local, as do
  logs and machine names. `publish` checks every file the run read against
  `recipes/bases/*.toml`.
- Performance in a published baseline is reference only: contributors'
  machines differ, so it never warns. State hashes are compared but can
  differ across OS or CPU architecture from floating-point maths alone.
- `recipes/bases/ice-age.toml`: the `_RES.TXT` hash was updated to the
  installed file (dated 2000-10-19), confirmed as the vanilla one; the other
  242 files already matched.
- Original-engine baselines go through the shipped executables under Wine
  with an injected hook (`c2-regress/original/`), not a rebuild of the
  released source: Ice Age's source was never released, and the shipped
  C2 is a later build than that source. The hook is C (a 32-bit Windows
  DLL and launcher, built with clang/lld against Wine's headers), because
  the Rust toolchain here has no 32-bit Windows target installed.
- The original's hunt is started directly (`v_soft.ren` with the menu's
  command line), not through its menus: the menus only write the choices
  and start that program. The software renderer is used because it does
  not depend on the GPU or driver. Checks come from screenshots (ammo
  display, open/closed frames) until the shipped builds' memory layout is
  worked out.

## 2026-11-07 — Wind indicator, compass, setup-list rows

Found by comparing the original engine's regression screenshots with ours.

- **Wind and compass** (`c2-pc/src/hunt_view/gauges.rs`), from `Hunt2.cpp`
  after the binoculars: `WIND.CAR` posed at `Wind.speed * 50` ms of its
  first animation and turned by `CameraAlpha - Wind.alpha`, at
  `(-10, -37, -96)`; `COMPAS.3DF` turned by `CameraAlpha`, at
  `(8, -38, -96)`; light 192. The original moves the projection centre to
  `(W/5, H - 10H/23)` and `(W - W/5, same)` while keeping the camera scale;
  we keep our projection and shift each vertex in camera space so it lands
  at the same screen point at the same depth. Skipped with binoculars or
  scope (`BINMODE || OPTICMODE`), in the trophy room, during the death
  camera (`DemoPoint.DemoTime`), and while Caps Lock is toggled on
  (`KeyboardState[VK_CAPITAL] & 1`); our Caps Lock press toggles a flag,
  since the window system does not report the lock state. Games built from
  the APK keep the phone kit's compass and wind (see the APK hunt HUD
  entry) and do not get these.
- **Hunt-setup rows**: 16 px (`MenuHunt[..].Rect.top + 16 * i`, clicks
  `(y - top) / 16`, Modder's Edition `Menu.cpp`), was 19 px. Text still
  starts at y 382; the click test now measures from that row top. The VR
  menu, which copies these boxes, uses the same rows (10 instead of 8).

## 2026-11-07 — APK-built bases in the regression scenario

- The Android games run as the scenario's `c2-apk` and `ice-age-apk` on
  the folder `c2-pc mobile-base` builds. Species and the weapon count were
  checked against the rebuilt `_RES.TXT`: the four animals of each game
  keep their PC AI numbers, and both tables add a seventh weapon
  (Revolver). Scenario `version` stays 1: the C2 and Ice Age runs are
  unchanged, and the comparison keys on the version, not the file's hash.
- Hash lists for the rebuilt folders are kept apart from the launcher's
  (`pc-ver/crates/c2-regress/hash-lists/`, not `recipes/bases/`). The
  launcher's APK bases record only the APK hash (`BaseInfo::apk`, `files`
  empty), and `check_base` would flag every `mobile-base` change as a
  modified game if they listed files. The rebuild was checked to be
  byte-identical across two builds, which is what makes a file list of it
  meaningful. The lists also carry the APK's hash.
- `Game::load` adds every `HUNTDAT/MOBILE/` file to the run's content
  hashes: the render pass draws them, and only APK-built folders have
  that directory, so the PC content hashes are unchanged.
- `c2-pc recipe base` now hashes `pack::vanilla_files`, not
  `pack::vanilla`. The latter adds compatibility layers (Ice Age's
  rewritten rules), and `check_base` already compared against
  `vanilla_files`. Regenerating `c2-vanilla.toml` and `ice-age.toml` with
  the fix gives the same hashes. The APK-built Ice Age folder triggers the
  rewrite, so its `_RES.TXT` was the one file affected.
- `c2-regress publish` names the hash list by its path from the
  repository root (was: its last three path components), and refuses a
  list outside the repository, because the published-baselines test has to
  find it.

## 2026-11-07 — Regression scenario version 2: Ice Age on area 4

- Ice Age and `ice-age-apk` run on `AREA4`: from its first landing, at
  yaw 0 and 20 cells, all four animals stand on open ground in view. On
  `AREA2` terrain hid some of them. Carnivores 2 and `c2-apk` stay on
  `AREA2`.
- A changed area changes what a run does, so `version` is now 2 and all
  four published baselines were re-run (x5, identical) and re-published.
  The scenario id stays `vanilla_map2_four_dinos`, so recording and
  baseline paths do not move.
- The original Ice Age under Wine also passes every stage on area 4 (the
  runner takes the area from the scenario).

## 2026-11-07 — Modder's Edition data in the regression runner

- The runner resolves a Modder's Edition `_RES.TXT` the way the PC hunt
  does (`HuntView::load`): `c2_core::mee::read_picked_anywhere` for the
  scenario's area, by day, with no menu slots picked, then
  `c2_core::mee::tune` on the species. The render pass already loaded the
  dialect through `HuntView`, so both passes see the same characters and
  their checkpoint hashes match. Stock data is read as before.
- Such games repeat names and AI numbers, so their species are locked by
  character index. `c2-regress species --game DIR --area AREA` lists the
  characters as the runner loads them (index, AI after tuning, model,
  name).
- Set-up refuses an animal whose model is `blank.car`. Dialect games give
  an animal that placeholder on maps it does not live on; placed, it
  would pass every check while invisible.
- Game sections may override `[view] landing` and `yaw_deg`, like
  `anchor_distance`, for areas whose first landing hides the animals.
- The scenario stays at version 2: the new keys are optional, and the
  Carnivores 2, Ice Age and both APK runs are unchanged (checkpoint state
  hashes identical to the published baselines).
- Fallen Kings stays `planned` in the public scenario until it has a
  reference baseline; its runs are kept local.

## 2026-11-07 — A predation meal ends on the walk clip

- In the original engines a carnivore's eating clip only follows killing
  the hunter, and the hunt ends there, so the stock carnivore AI
  (`carnivore.rs`) and the dialect AI (`huntable.rs`) never leave it: both
  skip their chase/wander body and phase selection while it plays.
- Predation reuses that clip for a meal. When the meal finished, or a shot
  or noise cut it short, the animal was left on it and stood eating for
  the rest of the hunt (confirmed in play with an Allosaurus).
- `predation::step::feeding` now ends every meal by switching to the
  species' walk clip (`run::resume_phase`), only if the eating clip is
  still the current one. The Rex is left alone: it eats with its sniff
  clip, which its AI leaves by itself.
- Regression test: `a_finished_meal_hands_the_carnivore_back_to_its_ai`
  (Velociraptor, Allosaurus, Rex).
- Fed carnivores now hunt again after their 30 s rest, so predation can
  empty a map of herbivores faster than before; see the open population
  and corpse policy item from the same audit.

## 2026-11-07 — Regression baselines are tied to the scenario text and to agreeing repeats

- The four published baselines recorded a scenario file hash that matched no
  committed text of `vanilla_map2_four_dinos.toml` (same id, version 2):
  they were recorded from an uncommitted draft. The comparison checked id and
  version only, so nothing noticed.
- The functional comparison now also requires the same `scenario.file_sha256`.
  Any edit to a scenario file, comments included, needs a version bump and new
  baselines, as `docs/REGRESSION.md` already asked.
- Repeats that reach a checkpoint with different state now fail the run, on
  both engines. A single run still passes with determinism "unavailable", so
  quick local runs keep working.
- `publish` refuses a run unless `determinism.identical` is true (so at least
  two repeats) and its scenario hash matches the file in this checkout.
- The baselines were re-recorded from the committed text with `--repeat 3`.
  Their checkpoint state hashes are identical to the old ones, so the draft
  differed only in text that does not change the run. The scenario stays at
  version 2.

## 2026-11-07 — A dead animal settles no predation goal

- Predation re-picks goals every 300 ms (`THINK_MS`) but settles them on
  every AI step. An animal shot dead in between kept its hunt or scavenge
  goal and, within reach of its target, still killed it or ate from it.
- `Predators::settle` now drops the goal of a dead actor before anything
  else. Picking goals less often stays as it is (it keeps the scans cheap).

## 2026-11-07 — Launch protection fails closed; "Use this game anyway" is kept

Source audit findings L1 and L2 (v0.5.0).

- A recipe that names a base whose hash list is missing, malformed or lists
  nothing used to show "not checked" or "ok (0 files)" and play. It now
  blocks Play and the builds, with no override: the fix is to restore
  `recipes/bases/<id>.toml`, or to remove `base` from the recipe, which means
  any game. `c2_mods::recipe::read_base` is the strict loader; `load_base`
  stays lenient for callers that only read a base's details (APK, file count).
  A list with neither files nor `apk` is a parse error, since `Base` is
  `#[serde(default)]` and a misspelt `[files]` table parsed as empty.
- `c2-pc play --recipe`, `recipe build` and `recipe verify` now fail on a
  base mismatch instead of printing and going on. `--accept-base` lets a
  differing (non-APK) game through; it never covers a missing or broken list
  or a game not built from the recipe's APK. This replaces the 2026-11-05 note
  that `recipe verify` only warns.
- The launcher runs c2-pc for Play, Android and combined console builds, so
  it passes `--accept-base` when the player ticked **Use this game anyway**.
  The choice is saved per instance (`Config::accepted_bases`: instance ->
  game folder) and applies only while the instance uses that folder; a
  different folder is checked afresh, and a game that matches clears it. It
  lives apart from `RecipeUse` because several paths rebuild that from
  scratch (the editor, Fix missing, cloning).
- c2-cook (3DS, Wii U) takes the game as given and does not check base
  hashes; the launcher's recipe page is the check before those builds.

## 2026-11-07 — Predation: an animal's kill comes back out of sight

Source audit finding P3 (v0.5.0).

- With predation on, the population only went down: nothing respawns, in
  the original or here. Once P1 was fixed (fed carnivores hunt again),
  `c2-parity predation` on stock areas, 1800 s, hunter away: Area 1 17 of
  25 animals dead, Area 3 9 of 21, most later kills carnivore on carnivore.
- Options considered: a prey-density brake (carnivores stop hunting below a
  share of the placed population), sparing the hunt's targets, and
  respawning. Chosen: respawning, so predation keeps going for the whole
  hunt and the hunter keeps finding animals.
- A body killed by an animal lies 60 s (`run::BODY_MS`) for scavengers.
  Then, once it is beyond the hunter's render distance, the character is
  reset in its own slot as a new animal of the same species
  (`predation/respawn.rs`, `Herd::respawn_kills`): same index, spawn group
  and pack, so no goal, pack leader or ship task needs renumbering, and the
  population can't grow. The spot is out of render distance and found as a
  hunt places animals: the original's main-population rule (within 500
  cells of the map centre, at least 40 from the hunter), or the dialect's
  spawn-group regions (`mee_spot`). No spot found: retried a second later.
- Carnivore victims come back too (carnivore fights stay on when enabled).
- Unchanged corpse policy: a predator's kill fires no `GameEvent::Killed`,
  calls no ship and scores nothing (2026-11-06 "No trophy"). The hunter's
  own kills never come back.
- Tests: `dino/predation/tests/respawn.rs` (comes back out of sight after
  the body time; stays while the hunter can see it; hunter kills stay); the
  first fails without the change. `c2-parity predation` and
  `bench::measure` now count each death of a slot.
- After: 1800 s, same seed: Area 1 38 kills, 25 of 25 alive; Area 3 16
  kills, 21 of 21 alive. Step cost 0.05 ms average.

## 2026-11-08 — Regression comparison: missing visual checks, opt-in state equality, guarded publish

Source audit findings R4, R5, R6 (v0.5.0).

- R5: a visual check that compared no pictures counted as passed, with the
  same exit code. Now `compare` returns a `VisualCheck` (passed, failed, or
  not run with a reason). Not run where it could have run (the baseline or
  the candidate has no screenshots: `--no-render`, or no `c2-pc`) exits 5
  instead of 0. Not run by design (a published baseline, which carries no
  screenshots; the original engine against ours) is noted and exits 0, so
  `--baseline published` keeps its 0. A candidate without screenshots
  against a baseline with them used to fail as missing files; it is now
  exit 5 with that reason. `--no-render` with a non-published `--baseline`
  warns at the start.
- R4: checkpoint state equality stays informational by default. The hashes
  depend on float results, so they only match between runs on the same
  platform, and a deliberate behaviour change differs on purpose. Opt-in
  `--same-state` (run and compare) fails on any difference; the differing
  checkpoints are listed in `comparison.json` either way. It replaces the
  manual `jq` diff in the steps (kept as an alternative).
- R6: `publish` already refused failed, injected, non-reproducible and
  other-scenario-text runs (2026-11-07). It now refuses to overwrite a
  baseline already in the folder without `--replace`, and lists the
  changes against it (scenario, content, build, results, determinism,
  checkpoint state) in both cases. No interactive prompt: the tool must
  stay scriptable, and git shows the file diff before commit.
- Tests: `compare::tests::a_visual_check_that_never_ran_is_not_a_pass`,
  `differing_state_fails_only_when_required`,
  `publish::tests::an_existing_baseline_is_replaced_only_on_request_with_its_changes`.

## 2026-11-08 — Scenario hash ignores line endings

The Windows workflow failed `published_baselines_are_complete_and_vanilla`:
the runner checks text out with CRLF, so the scenario file's SHA-256 no
longer matched the hash recorded in the published baselines.
`ScenarioFile::parse` now hashes the text with CRLF turned into LF. An LF
file keeps its old hash, so no baseline needs re-publishing, and a
Windows clone records and compares the same hash as Linux. Chosen over a
`.gitattributes` rule because a scenario saved by a Windows editor would
still have changed the hash.
- Test: `scenario_file::tests::the_hash_ignores_crlf_line_endings`; the
  published-baselines test also passes in an `autocrlf=true` checkout.

## 2026-11-11 — Binocular identification follows the active draw distance

`Hunt2.cpp::ScanLifeForms` limits identification to `ctViewR * 256`, the
original draw radius. The rewrite retained `HuntOptions::view_r` for this
query while the PC/Android renderer gained a separate extended radius.
At the default 74 cells this stopped identification at 296 m, even with
visible animals farther away (256 world units per cell, 64 per metre).
The legacy view slider maps to 42–104 cells (168–416 m); the extended
render slider reaches 384 cells (1,536 m), or 1,024 cells (4,096 m) with
high-end view. Original fog mode restricts rendering to the legacy range.

Binoculars now default to `max(render_r, view_r)`. PC/Android pass the
active `AreaView::radius` explicitly: high-end rendering may exceed the
384-cell simulation cap used for animal replacement. AI detection,
aggression, spawning and shot range are unchanged. This deliberately
extends identification along with configured rendering, preserving the
original range when using original rendering settings.

Identification retains the original camera-to-animal 3D distance,
inclusive far boundary, 512-unit minimum forward depth, aim tolerance,
nearest living target and terrain line-of-sight check. Rendering culls
animal origins by horizontal distance and frustum; fog ends at the draw
radius, while projection clipping is at 1.5 times that radius. Binocular
range uses the draw radius, not the projection margin or fog-start point.
The existing line-of-sight query does not reject scenery objects; this
change does not alter that behavior. Zoom changes magnification, not range.

Synthetic regressions in `game/tests/view.rs` cover the original and
extended boundaries, the 300 m report, both zoom endpoints, the high-end
radius override, near/behind-camera limits, selection and terrain occlusion.

## 2026-11-11 — Limit binocular range and tighten identification aim

Gameplay feedback after extending identification reported overly broad selection
and apparent identification behind mountains. Superseding the unrestricted range
and original aim tolerance above, identification now stops at the smaller of the
active render radius and 1,000 m (64,000 world units). High-end rendering does not
raise this cap.

The original 0.15 angular tolerance admitted targets roughly 150 m off-axis at
1 km. Use `(abs(camera_x) + abs(camera_y)) * binocular_power / forward_depth <=
0.05` instead: a narrower screen-space tolerance that tightens with zoom. Aim and
terrain visibility now both use the animal's position plus 220 units times its
scale vertically; previously aim used the origin while visibility used a fixed
220-unit offset. Range is measured to that identification point. The HUD retains
its existing player-to-animal distance measurement.

The existing terrain trace was not changed: synthetic 900 m diagonal mountain
occlusion passes with both terrain triangle orientations and both zoom endpoints.
The reported gameplay mountain case has not been reproduced; do not treat these
tests as visual acceptance. Seven binocular regressions cover range boundaries,
zoom-sensitive horizontal/vertical aim, nearest living selection and occlusion.


## Model texture cutouts apply per face (2026-11-11)

The PC renderer separates solid, cutout (`sfOpacity`), and blended
(`sfTransparent`) model faces. Solid faces ignore texture alpha; cutout faces
retain the existing alpha threshold and depth writes. Blended and additive
behavior is unchanged. This also applies to the Android frontend using this
renderer; console renderers are not changed here.

`Resources.cpp: GenerateAlphaFlags` constructs one zero-key alpha mask for a
whole model when any face requests cutouts. That does not make every face a
cutout: `renderd3d.cpp: d3dFlushBuffer` draws the solid batch before enabling
color-key/alpha testing for the flagged batch. Applying the mask to every
solid face incorrectly removed dark pixels from Genesis 2.0 Dilophosaurus
heads and crests. Preserve the source texture and face flags instead of
rewriting black pixels or changing the model's winding.

The synthetic GPU regression `shared_texture_key_only_cuts_flagged_faces`
checks solid black and cutout black faces sharing one texture; it fails with
the previous shader and passes with the split batches. Local matched original
captures confirm restored crest coverage. Full-image pixel parity remains
unresolved (filtering/rasterization differences are not waived). Gameplay
verification confirmed the Dilophosaurus face fix on 2026-11-11, completing
acceptance for the reported defect. Private evidence stays ignored.

## 2026-11-12 — Master regression report: one page, results and review kept apart

`tools/regression_audit.py` writes one `report.html` per audit: an overview
with a coverage matrix, a findings list, and filterable, paged galleries for
gameplay comparisons, matched original/Rust screenshots and the compact and
full Rust sweeps. The page is a static file plus a generated `report-data.js`,
so it opens from disk without a server or dependencies and never loads
thousands of pictures at once.

- **Coverage is not a verdict.** Each game, scenario and engine is completed,
  failed, invalid (no captures), missing, blocked or unsupported. A game with
  no native adapter is unsupported; no other game's pictures stand in for it.
  A checkpoint captured by one engine only is unpaired, not a comparison.
- **No invented percentages.** Changed-pixel fractions appear only for valid,
  pose-matched captures, with the native review's unchanged threshold.
  Gameplay pictures state that no pixel metric exists. An invalid capture has
  no score.
- **Findings restate results.** Derived findings come from recorded commands,
  stages, parity checks and statistics. Tracked investigations are declared in
  the private configuration (`[[finding]]`) and their evidence pictures are
  copied into the audit, because a linked repair audit had already been removed
  from disk when this was written.
- **Review is human and separate.** Statuses and notes live in `reviews.json`,
  never in capture results, and default to pending. A review is tied to a
  fingerprint of the result it judged; when the result changes, the status
  returns to pending and the notes are kept. `--serve` saves reviews through a
  loopback-only server that can write that one file.

The native tour captures `_ready`/`_fire`/`_after` per weapon while the Rust
runner captures `_fire` only. The report shows the others as original-only.
Adding the Rust checkpoints changes the scenario's checkpoint list, so it
needs a scenario version bump and new baselines and is left for the pending
baseline approval.

Three reported runner weaknesses were confirmed in the source and fixed:

- A native run whose executable lacks the `timeGetTime`, `PeekMessageA` or
  `BitBlt` import was logged as `NOT FOUND` and continued untimed, unscripted
  or uncaptured. It now fails as an infrastructure error. `GetAsyncKeyState`
  and `CreateProcessA` stay optional: supported executables lack them.
- `c2-regress` ignored unknown flags and flags without a value, so a mistyped
  `--repeat` ran once. Both are now usage errors (exit code 2).
- Run directories are named to the second; two runs of one game within a
  second shared a directory. A taken name now gets a numeric suffix.

Confirmed and left unchanged: comparing a Rust run with an original baseline
lists every checkpoint as a state difference, because the original has no
state hashes. It never fails the comparison unless `--same-state` is given,
which is documented as same-platform only. The state hash covers the hunter's
pose, the weapon, each animal and the random stream, not effects or the ship;
extending it would invalidate every recorded hash and belongs with the
baseline approval.


## 2026-11-12 — Variant weights are percentages that must total 100

- The `weight` of a variant member is its percentage of spawns. On every map
  that has a distribution (the default one, and each map with an override or
  a limit), the eligible members must total 100. `c2_mods::variants::check_totals`
  enforces this when the recipe is prepared, so a build fails with the group and
  distribution named. Totals are not normalized silently.
- Spawning still normalizes the eligible weights, as before, so a valid recipe
  spawns exactly at its percentages. Map overrides and limits resolve through
  one function (`variants::weight_on`), shared by the runtime, the build check
  and the editor.
- Reason: a mod creator needs the chance printed in the recipe to be the chance
  in the hunt. The earlier "weights need not add to 100" rule hid mistakes.
- Compatibility: the variant feature is not yet in a release, and the repository's
  only variant fixture was rewritten to a valid split. A recipe whose
  distributions don't total 100 now fails with a message rather than building.
- The launcher's Variant manager edits these percentages directly, and its
  parent and variant dropdowns use the catalog read from the instance (base game
  and add-ons). Standalone games are not offered as variant sources yet
  (superseded by "Variant members from standalone games" below).

## 2026-11-12 — Variant members from standalone games

- A variant member's `source` may name a standalone the recipe combines. Its
  `character` and map stems are the standalone's own; the build maps them to
  the combined game through `standalone::Built::residents`.
- A standalone non-owner is taken off the menu during the combine
  (`standalone::Options::unlisted`), using the renumbering already used for
  left-out huntables. Removing a slot after the combine would need a second
  renumbering pass over pictures, calls, prices and `charN` conditions. The
  character is renamed to the group's private name, so it never matches a
  menu entry. References to the removed slot are dropped, as with Pick parts.
- Base-game members (`source = "base"`) now resolve to the base's own
  character. Before this change, `preserve` only matched add-ons, so a `base`
  member offered by the Variant manager failed to build. A base animal can
  only be a menu owner, because base slots are not renumbered.
- Refused at build time: a member or map the standalone's Pick parts leave
  out, and a base-game non-owner. The fixture is
  `c2-mods/tests/standalone_variants.rs`.
- The launcher's catalog lists each standalone's kept huntables and maps, and
  the Balance read applies the same unlisting, so its rows match the build.


## 2026-11-12 — README is the overview; play and build detail lives in docs

- The README keeps the project summary, feature list, status, screenshots, a short
  quick start, and links for everything else. The launcher guide, PC command line,
  controls, PC options and survival rules moved to [docs/PLAYING.md](PLAYING.md). The
  Wii U build commands moved to `wiiu-ver/perf-probe/README.md`; the Windows install
  steps stay in [WINDOWS.md](WINDOWS.md). Links that pointed at removed README anchors
  now point at their new locations.
- Platform comparison images are all 960x540 (the 3DS capture is cropped top and
  bottom to 16:9), and the grid uses fixed-width cells, so the tiles match on GitHub.
  The Wii U tile is labelled "demo", matching the status table, not "Coming Soon".
- The night screenshot is the area viewer at night (`c2-pc area --night`), which shows
  the renderer's night-vision tint. An unequipped dynamic-time hunt at midnight is
  nearly black and was not used.


## 2026-11-12 — CI audit: cargo-deny policy, narrow advisory exceptions, MSRV job

- `pc-ver/deny.toml` runs cargo-deny 0.20.2 (`advisories licenses bans sources`)
  in the new **Audit** workflow, daily and on push/PR. Advisories are checked as
  `unmaintained = "all"` and `unsound = "all"`, not only for the workspace.
- Four unmaintained crates reach the tree through the eframe launcher stack:
  `ttf-parser` (RUSTSEC-2026-0192, via sctk-adwaita), and `zbus_names`,
  `zvariant`, `zvariant_derive` (RUSTSEC-2026-0371, -0370, -0372; zbus/atspi
  accessibility). Each has a per-ID ignore with a reason. No workspace crate uses
  them directly. The unmaintained count is four for the current lockfile, not the
  six noted in the earlier audit; the difference was not reproduced.
- Not ignored: RUSTSEC-2026-0486 (unsound `rustix` xattr buffer handling). Fixed by
  updating the lockfile to rustix 1.1.6 (`cargo update -p rustix@1.1.5 --precise
  1.1.6`); no other package changed version. All four cargo-deny checks pass.
- Licences: `epaint_default_fonts` bundles OFL-1.1 and Ubuntu-font-1.0 font assets.
  Both are allowed for that crate only.
- The Parity workflow is renamed to state that it runs synthetic suites, not
  original-asset parity, and writes the same scope note to the run summary.
- MSRV: raised from 1.88 to **1.95** (`pc-ver/Cargo.toml`, the `msrv` CI job,
  CONTRIBUTING). The locked set did not build on 1.88: eframe/egui/epaint 0.37 need
  1.95, ordered-float 5.5 needs 1.90, uuid 1.28 needs 1.89. Pinning the GUI stack
  back was rejected: it would hold the launcher on old egui for no platform gain.
  1.95 is compatible with every target: the PC, Windows and Android builds use
  stable (1.98 at the time of writing), the 3DS workspace uses a nightly newer than
  1.95, and the 3DS, Wii U and Android workspaces declare no `rust-version` of
  their own. Verified with `cargo +1.95 check --locked --workspace --all-targets
  --all-features`.
- Exceptions re-verified against `cargo tree`: all four unmaintained crates are
  present (ttf-parser via winit/sctk-adwaita; zbus_names, zvariant, zvariant_derive
  via accesskit_unix/atspi), and no exception is unused. The
  `epaint_default_fonts` exception covers exactly OFL-1.1 and Ubuntu-font-1.0, the
  only crate carrying them. Two yanked crates (async-executor, clipboard-win) are
  reported as warnings only; they are transitive and have no advisory.
- `windows.yml` gains a top-level `permissions: contents: read`; the redundant
  job-level block on `msrv` is removed.
- Dependabot: a weekly cargo entry for `/pc-ver` groups the eframe, egui, winit,
  wgpu and naga families into one `gui-graphics` update.
- Declined for now: CodeQL (Rust coverage and the repository's security-scanning
  settings were not verified here) and 3DS/Wii U cross-build CI (see
  SECURITY-HARDENING.md).

## 2026-11-12 — 3DS trophy room: memory-planned 2D fallback

- A fixed "more than five species" threshold does not address the limit. The
  trophy room loads each displayed animal's model, texture, animations and
  sounds, so the cost follows the animals' size (a few large add-ons outweigh
  many small ones), not the species count. Eight small animals fit where four
  large ones do not.
- `c2_core::game::trophy_room::plan` sums the cooker's per-model figures
  (`cost.m:*`, `heap.m:*`) plus the area and hunter against the pack's linear and
  heap budgets. If every displayed species fits, the room is unchanged (3D
  statues). If not, or if a model was not cooked, no animal model is loaded and
  the room is the low-memory room. Previously the loader silently dropped the
  species that did not fit.
- Low-memory room: each stand is an upright card turned to the visitor with a
  portrait above a plate of the trophy's name, score, weight and length.
  Portraits are the cooker's `C2RS/MENU/R/{model}.TX` pictures (now drawn for
  every model, not only roaming add-ons), so each is the exact model and skin of
  the species the trophy was saved under; a skin variant is its own species with
  its own picture. A species without a picture shows the plate only. Stands are
  still placed as characters (`Herd::portrait_stands`), so walking, plaques,
  remove, lock and move work as in the 3D room.
- Entering the low-memory room shows a one-time notice until A, START or a tap.
- Trophy records, scoring and the save format are untouched. Packs cooked
  before this change have no portraits, so a room that needs the fallback shows
  plates only until the pack is re-cooked.

## 2026-11-12 — Tour checkpoints match the original's; state hash version 2

- The tour (`vanilla_map2_four_dinos` version 3, `standalone_map2_four_dinos`
  version 2) now checkpoints each weapon `_ready`, `_fire` and `_after`, and
  each screen `_open` and `_closed`: the names the original-engine script
  already captured. Every tour checkpoint therefore pairs across the two
  engines; the original's `metrics.json` lists all of them. Screens the
  headless run does not have (the PC pickers) still checkpoint only in the
  render pass.
- `state_hash` gained the hunter's health and death, the open screens and the
  call, each animal's alarm and target timers, shots in flight, the ship and
  the effects (bursts, blood, water rings, snow). Its coverage is numbered
  (`c2_core::scenario::STATE_HASH_VERSION`, 2) and written to `metrics.json`;
  a run without the field is version 1.
- Checkpoint state is reported as not comparable, with the reason, when either
  run is the original engine's (it records no hashes) or the two runs' hash
  versions differ. Before, each such checkpoint was listed as a difference.
  `--same-state` fails in that case: nothing showed the state to be the same.
- Kill and behaviour scenarios keep their versions. Their scripts are
  unchanged; local baselines recorded before this change show state as not
  comparable until recorded again.
- A prepared game (Ice Age: rules generated as play generates them) could not
  be published, since the generated `_RES.TXT` is not the release's file. The
  manifest now also records the game folder's own hash for such a file
  (`source_sha256`), and the vanilla check uses it. The content hash still
  covers what the run read.
- The four published baselines were recorded again (five repeats, identical)
  and replaced. They await maintainer approval before commit.
- Genesis Redux joined the kill scenario for our engine. The original-engine
  kill hook does not support its executable (see REGRESSION.md, Limitations).

## 3DS pack: call-sound accounting and area sound caps (2026-11-12)

- Call sounds and pictures (`K{id}_{v}`, `CALL{id}.TX`) are cooked in their
  own `call{id}` scope. They were counted under whichever model was cooked
  last (`cost.m:VELO2`, 15.4 MiB in a 22-area pack), so a hunt picking that
  model was over-charged and every other hunt under-counted its calls.
  `Setup::load_kb` adds `cost.call{id}` for each target. Packs cooked before
  this still carry the figure under a model; they need a recook.
- An area's random sounds and ambient loops are fitted to
  `Profile::area_sound_kb` (4 MiB, both targets) by `c2-cook/src/area_sounds.rs`:
  loops get at most half (45 s down to 8 s each), randoms get the rest (4 s
  each at most, down to 0.5 s, with a 0.1 s fade-out when cut). An area under
  its share is unchanged. Measured on the 22-area stress pack: AREA13's
  linear figure fell from 15.1 MiB of sound alone to 6.9 MiB for the whole area.
  De-duplicating identical PCM and a lower sample rate for randoms are not done
  (the engine plays every clip at the pack's one rate).
- `c2-cook --no-sound` writes a pack without any sound (`sound = 0` in
  INFO.TXT); the app then starts without audio and does not load the DSP.
  It exists to measure what sound costs in memory and frame time.

## 2026-11-12 — Underwater fog and tint (PC, Android)

- While `player.underwater`, the fog and clear colour become the mean colour of
  the camera cell's water texture (`CalcMidColor` scaled by the brightness
  option), as the original sets `FogsList[127].fogRGB` from `WaterList[w].fogRGB`.
  A full-screen rectangle of that colour at 50% alpha is drawn under the HUD
  (`RenderFSRect(0x80000000 + CurFogColor)`, Render3DFX.cpp:652). Alpha 0x80 is
  read as half strength; it is not checked against Glide hardware.
- Fog distance underwater is 0 to 35% of the view distance. The original keeps
  the density in its fog table slot 127; that value is not reproduced.
- The 3DS and VR have their own fog paths and are not changed. Water alpha,
  resurfacing drops and reflections are separate, later phases.
- The effect sits behind "Pretty underwater view" under the video options (PC and
  Android lists), on by default because it is what the original's 3dfx path does.
  The Android APK's base game looks better underwater than the PC base game; that
  difference in the vanilla renderers is left alone.
- A white breath bar shows while underwater (always, not tied to the toggle). The
  original drowns by draining health (`MyHealth -= TimeDt * 12`), so the bar is
  the health left; it fades out below 25% of full health.


## 2026-11-12 — Water transparency is a depth coefficient (PC)

- The RSC water `transp` value is not a final alpha. Following `Hunt2.cpp`
  (hardware path), each water vertex's alpha is
  `((wlevel - HMap) * 2 + 4) * transp + dist / 256 + wdelta * 2`, clamped at 0,
  multiplied by `6 / (down + 0.1)` (`down`: downward component of the unit
  camera-to-ground-vertex direction) and capped at 255.
- Previously `transp.clamp(0, 1)` was the alpha. Genesis AREA2 has
  `transp = 0.001`, so its sea was invisible and the player saw and walked on
  the seabed. Records with `transp >= 1` were opaque before and stay mostly
  opaque now; shallow water near the camera becomes clearer, as in the original.
- Not reproduced: the opaque rings beyond `ctViewR1 + 2` (Rust has no
  `ctViewR1`; the formula already saturates well inside that range at normal
  eye heights) and the underwater formula. While the camera is below a water's
  level, that water keeps the previous clamped alpha. Water distance fog is unchanged.
- The software renderer draws water opaque; this follows the hardware path the
  PC renderer already uses. Not validated against a native hardware capture.
- The VR (`c2-vr/src/terrain.rs`) and 3DS (`c2-3ds/src/world.rs`) water still
  clamp `transp` and are not changed.

## 2026-11-13 — Bounded fleeing (opt-in departure from the original)

- The original aims a frightened animal at a point 2048 units straight away
  from the hunter with no check that the point is playable, and re-arms its
  fear timer every frame while the hunter is within 6000 units, on every call
  or danger sound and on every heard shot. Animals run off the map's edge or
  pile against it, and repeated noises keep them afraid indefinitely.
- With the player's **Bounded fleeing** option on, `c2-core/src/dino/flee.rs`
  changes only the flee branch of the stock herbivore, small-animal and
  dialect hunting AIs (`herbivore.rs`, `small.rs`, `huntable.rs`):
  - The target is the first clear heading found among +-0, 20, 40 ... 180
    degrees around "directly away" (side chosen by the seeded RNG), tried
    over 2048, 1024 and 512 units. A heading is clear when every 256-unit
    sample passes `check_place_collision_p` (map edge, water, `NO_WAY`,
    slope, big objects) and the spawn group's prohibited areas, and its end is
    4 cells inside the playable square and no nearer the hunter. A cornered
    animal takes the candidate that gains most distance, or stays put.
    Sampling the headings is the slide along a wall.
  - A flight records its origin and clock and ends (the existing calm path) at
    its distance or duration cap. A hunter that is aware of the animal, within
    6000 units and has closed over the last second extends it by at most the
    chase extension; the flight then ends regardless.
  - A flight re-aims every 400 ms, and after a stall (`no_way_cnt` over 4),
    when it rejects the blocked heading. Four stalls end the flight.
  - `Character::scare` replaces the noise and shot sites: ignored during the
    lockout, otherwise `afraid_time = max(afraid_time, ticks)`. The 8000 ms
    proximity refresh only continues while the hunter is pursuing.
- Not changed: carnivores that chase (their retreat uses the stock carnivore
  AI, which this does not touch), fish, flyers, brachiosaurs and the dialect's
  ambient AIs, which use their own placement helpers.
- Limits (cells, seconds) come from `HUNTDAT/_FLEE.TXT`, written from a
  recipe's `[settings.flee]` (global and per animal), else built-in defaults:
  24 cells, 20 s, 10 s chase extension, 4 s noise lockout. They are inert
  unless the player turns the option on; **default off**, so the original's
  behaviour (and every baseline hash) is unchanged. The launcher shows what the
  original does per animal beside each field; `c2-formats/src/flee.rs`
  holds that table and a `c2-core` test checks it against the AI code.
- The option is experimental on 3DS (a setup-menu row) and Wii U (its hunt is
  not playable yet, so its row lands with the Wii U hunt menu; host tests cover
  the engine). VR has no options menu yet and keeps the original's fleeing.

## 2026-11-13 — Play Vanilla: a classic session of an instance

An instance can be played without its enhanced rules (Play Vanilla). The
field-by-field treatment is in [RECIPE-SETTINGS.md](RECIPE-SETTINGS.md).

- **Game-defining parts stay; enhanced rules go.** The classic build keeps
  the files, balance, weapon restrictions, `[recipe.skip]`, menu, pictures,
  tuning, variants, and the `times` and `hidden` rules. It leaves out
  predation, custom flee limits, spawn rules (per-area huntable caps,
  secrets) and instance locks. The classic session reads the defaults for the
  opt-in player settings (teleport, advanced observer, multi ammo, bounded
  fleeing, all huntable, water radar, hardcore survival, dynamic time, map
  zoom) and keeps the player's comfort and display settings.
- **Dynamic time counts as enhanced.** It adds night vision and a flashlight
  as equipment, so it changes play, not only the look.
- **Nothing is written.** The recipe file, `c2rs.cfg` and the enhanced pack
  are unchanged by a classic session. Player settings are overridden in
  memory, the way instance locks already are; no new lock keys are added to
  the `_RULES.TXT` format.
- **Separate pack folder.** The classic pack is `packs/recipe-<slug>.classic`.
  The pack cache (`c2_mods::pack::materialize`) replaces a folder whose
  inputs changed, so one shared folder would rebuild the enhanced pack on
  each switch and could remove files from under a running game.
- **Shared saves.** The save instance stays the recipe ID. Score, rank and
  trophies mean the same in both sessions, because balance and weapon
  restrictions stay applied and the animal and weapon order is unchanged. No
  unlock or licence state exists yet; adding one requires revisiting this.
- **Recipe schema version.** `[recipe] schema` is an integer for the recipe
  file format (missing means 1; a higher one than the build knows is an
  error naming both). `[recipe] version` remains the author's free text and
  is never compared.
- **Validation warns, never blocks.** `c2_mods::validate` reports values out
  of range, names the built game lacks and features the target platform
  lacks, each with its key path. Builds already clamp and skip those, so a
  warning changes nothing; refusing them would break recipes that work.
  Unknown keys inside `[settings.flee]` and its animals are reported too:
  the limits are read through plain structs (`serde(from)`) and only
  written flattened, since a table with flattened fields drops unknown keys
  without reporting them.
- **Imported recipes are reviewed, not rewritten.** The launcher lists an
  imported recipe's advanced sections with Remove and, where built-in values
  exist (predation, flee limits), Restore defaults. Only those two buttons
  write the recipe; they save it as the editor does, comments kept.
- **Saving keeps comments.** `Recipe::save` merges the written-out recipe
  into the file's `toml_edit` document: unchanged keys keep their text,
  changed values keep their comments, removed keys and tables take theirs,
  arrays of tables are matched by position, and keys the merge would add
  only to restate a default are left out. If the result ever reads back
  differently from the recipe, the plain form is written. Keys the build
  does not read are dropped on save, as before; a test saves every
  repository recipe unchanged and checks it byte for byte.
- **Separate standalone folder too.** A classic build's combined standalones
  go to `recipe-<slug>.classic.games`, not the enhanced `.games` folder,
  because `standalone::build` rewrites its output folder on every build.
- PC first. Console Play Vanilla is planned separately and needs hardware.


## 2026-11-13 — Advanced Dinosaur Behavior and AI (the setting's name and scope)

The launcher's predation panel becomes **Advanced Dinosaur Behavior and AI**,
the umbrella for every animal behavior beyond the original game. Predation
("Carnivores hunt herbivores") is its first, implemented part; the planned
parts (archetypes, capabilities, senses, needs and migration, herds with
juveniles and circle defense, friend/foe lists, auto mode, player trust)
are specified in `docs/BEHAVIOR.md`.

- **The recipe key stays `[settings.predation]`.** Renaming it would break
  every recipe that uses it for a label change. New parts get their own
  `[settings.behavior]` section and `HUNTDAT/_BEHAVIOR.TXT` side file;
  `_PREDATION.TXT` is unchanged.
- **Steer the original AIs, don't replace them.** As predation does, new
  behavior gives the existing AIs a target or a point to reach or flee, so
  clips, speeds and kills stay each species' own.
- **Explicit values win over archetype defaults, which win over auto
  mode's guesses.** Auto mode never enables player trust and never makes a
  herbivore a predator; trust is off per species by default and needs a
  second explicit opt-in for carnivores.
- Play Vanilla leaves the whole setting out, as it does predation today.
- **Two kinds of relationship.** Animal-to-animal `friends` only decide who
  herds together and who flees from or defends against danger together.
  The hunter relationship (`hunter`: wary, trusted, friendly) is separate,
  so a mod can make animals that like the hunter's company: trusted and
  friendly animals are drawn to him, and on danger they keep with him only
  if he follows them, otherwise they run without him. Killing a trusted or
  friendly animal scores as any other kill.


## 2026-11-13 — DHC OS terminal: rules file, shared model, PC first

An optional in-universe terminal (DinoHunt Corp) stands in for the main menu
and hunt setup. It is opt-in per player (options, `dhc_terminal` in
`c2rs.cfg`, off by default); recipes give it rules through `[settings.dhc]`.

- **Own side file, not `_RULES.TXT` keys.** `[settings.dhc]` becomes
  `HUNTDAT/_DHC.TXT` (`c2_formats::dhc`, line format like `_PREDATION.TXT`,
  `no_std`). The terminal's rules (discovery, licence costs, island
  allow-lists) are menu rules; `_RULES.TXT` keeps the spawn side (`hide`,
  `secret`, area caps), which the terminal does not duplicate. Absent or
  `enabled = false`: no file, byte-identical builds.
- **Islands are named as the balance editor names areas** in the recipe and
  written by map name (`AREA1`), as `[settings.rules]` does. An empty list
  allows everything of its kind; all three times is no restriction.
- **Licences spend the original score points** (`Save::score`), default 200,
  per-animal overrides win. No second currency. Discovery and licensing are
  parsed and validated now and implemented in a later phase; progress will
  live in a separate versioned side file beside `trophy0N.sav`, which is
  never extended.
- **Shared model in `c2-core::dhc`** (`no_std` + `alloc`): the catalog (what
  the platform's menu loaded, by its own indices), the rules resolver, and
  the terminal's screens and actions as pure state. Time moves only through
  `Terminal::step`, so actions and steps replay identically. It produces a
  platform-neutral `Loadout` rather than the PC's `HuntSetup`, which lives
  in `c2-pc` and holds PC-only settings; each platform maps the loadout to
  its own hunt start.
- **The terminal applies the original menu's limits too** (instance times of
  day, `--max-picks`, the hardcore ruleset's firearm cap and barred gear),
  and the PC hands its loadout to the original menu's `launch_hunt`, whose
  checks still apply. The terminal cannot start a hunt the original menu
  would refuse.
- **The PC view is `c2-pc/src/menu/terminal/`**, not a separate `c2-pc/src/dhc/`:
  it reuses the menu's loaded columns (names, prices, `PICS` pictures,
  `.TXM`/`.NFO` texts), its account and its hunt start, so it is a menu
  screen. Pictures are the game's; there is no ASCII art and no hard-coded
  data.
- **One switch, two places.** The launcher's Menu panel (instance editor >
  Base game) reads and writes the same `dhc_terminal` key in the game's
  `c2rs.cfg` as the in-game option, touching no other line, instead of a
  launcher setting passed as a flag that could disagree with it. It applies
  to every instance, as the game's settings file does.
- **Play Vanilla never shows it**: the classic recipe drops `[settings.dhc]`,
  the options rows are hidden, and the menu checks `classic::on()`.
- **The hunter list, waiver and delete prompt take the terminal's look**
  when it is on (they come before sign-in, so `terminal_style` does not need
  a hunter). They share their save handling with the original screens
  (`register.rs`: `submit_name`, `accept_waiver`, `delete_picked`); only
  drawing and keys differ. The waiver text is ours (the original's is a
  picture). The main menu gains CHANGE HUNTER (`Outcome::Hunters`).
- **The boot log plays once per run**, before the hunter list when that is
  the first screen, and any key skips it. CRT scanlines
  are a separate option, off by default for readability.
- **Kill-score multipliers shown in the budget** are the original's
  (`Game.cpp`, `AddScore`: tranquilizer ×1.25, radar ×0.70, cover scent
  ×0.80, camouflage ×0.85).
- **3DS: pages, not tabs** (`c2-3ds/src/menu/terminal.rs`,
  `terminal_draw.rs`). The 3DS hunt setup already walks Area, Animals, Gear
  and the hunt options with Back and Next, so the terminal keeps those steps
  as pages: the bottom screen lists the step's items, the top screen shows
  the focused one (picture, description, budget, earnings, memory). L and R
  are Back and Next (L acts on release unless SELECT was pressed, so
  L+SELECT screenshots keep working). Picks, prices, the three-pick limit,
  memory, roaming add-ons, extra ammo and the hunt start stay the 3DS menu's
  own; `c2_core::dhc::Rules` supplies the island filter and
  `terminal::boot_log` the boot log, so the 3DS does not use the shared
  `Terminal` state machine, whose catalog has no room for the 3DS-only
  rows. Reduced effects as planned: no scanlines, flicker or noise. Only the
  focused item's picture is loaded (the grid loads a page of them). The
  title, Settings, Hunter, hunt options and Survival keep their look for
  now; the hexagon menu does not apply island rules yet.
- **Options and prompts follow the look.** With the terminal on, the PC
  options screen draws its rows in GAME / VIDEO / CONTROLS panels (same
  rows, rectangles and handling as the original screen; the board's hit
  regions are off, Back is the status bar's), the quit prompt and the
  hunt's exit prompt are terminal panels with the same keys, and on the
  3DS the settings screen takes the terminal's colours (one `Look` for both
  schemes, no second layout) and the hunt's exit prompt is a terminal
  panel. The palette is shared: `c2-pc/src/menu/terminal/palette.rs`,
  `c2-3ds/src/dhc_look.rs`.
- **The terminal overrides the phone (APK) menus** (2026-11-14). With an
  APK-built base the switch used to do nothing: `terminal_style` required no
  phone kit, so the launcher's DHC OS checkbox lost to the Android menu
  style. Now the switch wins over every menu style, Android included; the
  options screen takes the terminal's panels instead of the phone's pages.
  The hunt keeps the phone's touch prompts (exit and pause are touch
  hexagons there; the terminal's exit panel has keys only).
- **The terminal's options are three tabs** (2026-11-14): GAME, VIDEO and
  CONTROLS (`1`-`3`, Tab, or a click), in the hunt setup's tab style,
  instead of three panels copied from the original's board, where GAME
  scrolled and VIDEO's last rows were cut off. GAME and VIDEO are one
  full-width column with values and sliders aligned on the right (20-unit
  rows, so GAME's 20 rows fit without scrolling); CONTROLS has the keys
  left and the mouse right. Same rows and handling as the original screen
  (`option_rows`, `key_rows`); the original look keeps its board.

## 2026-11-14 — World zones: recipe section, side file and coordinates

`[settings.world]` holds zones, player starts and extraction points for the
planned spawn, flee and mission settings. This first part is data only: no
hunt reads it yet.

- **The recipe is the only source.** Zones are written and shared in
  `recipe.toml`; the build derives `HUNTDAT/_WORLD.TXT`
  (`c2_formats::world`, a line format like `_FLEE.TXT`, `no_std`) because
  packs on the consoles and Android never see the recipe. No new `_RES.TXT`
  keys. The file is written only when the section is on and has entries, so
  other builds are byte-identical.
- **Coordinates are map cells as floats** (world units / 256), `[x, z]`: the
  unit of the Modder's Edition `region{}` rectangles and of `_FLEE.TXT`.
  Never picture pixels, so an editor's zoom or radar resolution cannot change
  what a recipe means. The recipe holds them as 64-bit floats so they are
  written as short decimals; the side file and the engine use 32-bit.
- **Shapes** are a circle (centre and radius; an editor derives the radius
  from a rim point) or a simple polygon of 3 to 64 vertices in either
  winding. Self-intersecting and zero-area polygons are rejected rather than
  given an even-odd meaning. The geometry (`c2_formats::zone`) is plain
  arithmetic in `c2-formats`, so every platform answers "is this point in
  the zone" the same way.
- **Areas by name in the recipe, by map in the file.** A recipe names an area
  as the balance editor lists it; the build writes the map's name (`area3`,
  a `.c2map`'s stem), one `area` section per map. Unlike `[settings.dhc]`,
  the recipe does not also accept the map's name: the validator knows only
  the names, and would warn about an entry the build accepts.
- **A zone is one plain table**, not an enum tagged by `shape`: serde's
  tagged enums drop unknown keys without reporting them (the reason
  `[settings.flee]` is read through plain structs).
- **Ids** are single words (letters, digits, `-`, `_`), unique per kind
  across the recipe, since later settings refer to them without naming the
  area. A start and an extraction point may share an id.
- **Unusable entries are left out and warned about**, like names the game
  lacks elsewhere; a recipe still loads and builds. Entries outside the map
  are kept with a warning.
- **`min_extraction_gap`** is a fraction of the map's side, so it keeps its
  meaning if maps of other sizes arrive. The validator warns when an area
  with both starts and extraction points has no pair that far apart.
- **Play Vanilla drops the section** (`classic::Advanced::World`).
- **No engine loader yet.** `c2-core` gains its reader with the first part
  that uses zones, rather than loading data nothing consumes.

## 2026-11-14 — Launcher map editor for world zones

The recipe editor's Advanced page draws `[settings.world]` on an area's
overview picture (`c2-launcher/src/recipe_edit/world.rs`, `world_map.rs`,
`world_edit.rs`).

- **The overview picture moved to `c2-formats`** (`c2_formats::overview`,
  from `Hunt::map_image`, which now calls it). It is `GenerateMapImage`
  unchanged and needs the `.MAP` and the `.RSC`'s textures and waters, not
  the `.MAP` alone. The launcher draws the hunt's own map without depending
  on `c2-core`. The engine's load-time rule "texture `0xffff` is texture 1"
  is applied inside it, so the picture from the raw files equals the hunt's
  (tested in `c2-core`).
- **The picture is read from the instance's game as the editor builds it**
  (the job that reads prices and scores, `jobs/balance.rs`), not from a pack
  built earlier: the editor has no such pack, and the recipe being edited
  may differ from the last build. One background read at a time, as the
  other panels do; entries can be edited while it runs or if it fails.
- **Edits are in cells.** The picture's place on screen converts pointer
  positions to cells and back (`world_edit::View`); nothing is stored in
  pixels, so the picture's size does not change a recipe. Positions are kept
  on the map and rounded to a tenth of a cell (the picture is 4 cells per
  pixel, so finer values are not meaningful by hand).
- **A drag begins where the button went down**, not where the toolkit
  recognises it as a drag a few points later; a circle's centre is the press
  position.
- **The polygon tool's Finish/Cancel row is always shown** while the tool is
  chosen: a row appearing after the first click moved the map under the
  pointer and misplaced the next corner (found by the headless UI test).
- **Polygons are outlined, not filled**: the toolkit fills convex shapes
  only. An unusable zone is drawn red and explained in the list.
- The editor writes only the recipe. A zone's `area` is the name the balance
  editor lists, which is what the build resolves.
- **Polygon editing in the Select tool** (`world_edit::hit`): a press takes,
  in order, a square within reach, an edge of the selected polygon, then the
  polygon it is inside (the selected one first, else the last drawn; a
  circle drawn over an unselected polygon is in the way).
  - A drag from inside moves the polygon whole. Each frame's position is
    computed from the corners at the press plus the pointer's travel, so
    rounding to a tenth of a cell does not accumulate. The travel is limited
    as one so the shape is kept at the map's edges; a polygon typed partly
    off the map is not squeezed back, it only moves further in.
  - A drag from an edge adds a corner at the nearest point of that edge and
    carries it. Only the selected polygon's edges do this, and a plain click
    adds nothing, so corners are not added by accident.
  - A right-click on a corner removes it, down to 3. Select drags are by the
    primary button only.
  - A polygon whose edges cross still has an inside for this purpose
    (even-odd), so one dragged into a tangle can be moved and repaired.

## 2026-11-14 — Missions: recipe data, side file and editor

Missions (ADV-WORLD phase 9, decided 2026-11-13 as fixed challenges rather
than scripts) get their recipe section, side-file lines and launcher editor
before any game plays them, as world zones did.

- **`[[settings.world.missions]]`, not a top-level `[missions]`.** A mission
  is made of the section's player starts and extraction points, is built into
  the same `_WORLD.TXT` and is dropped by Play Vanilla with it. The top-level
  name stays reserved.
- **Several entries and exits.** A mission lists the starts it may begin at
  and the extraction points it may end at (`entries`, `exits`), not one of
  each: the hunter is given a choice of where to come in and where to get
  out. This replaces the single `entry`/`exit` of the 2026-11-13 plan.
- **The lists are the loadout.** `animals`, `weapons` and `equipment` are
  what the mission has; an empty equipment list is none carried. Unlike a DHC
  island's lists, an empty list is not "everything".
- **Kills are `{ name, count }`**; a requirement without a name counts any of
  the mission's animals, which covers both "kill N" and "kill these".
- **Side file.** A `mission <id>` line inside an area starts a mission; its
  own lines (`title`, `time`, `entry`, `exit`, `animal`, `weapon`,
  `equipment`, `kill`, `limit`, `requires`) follow until the next entry, with
  names as the rest of the line, as `_DHC.TXT` writes an island. Engines that
  predate missions skip the lines. The build resolves entries and exits
  against the area's own points and leaves out a mission that has none, so a
  game never reads a mission it cannot start or end.
- **Missions are offered from the DHC OS terminal only** (for now). The
  original menus have no place for a mission list. The terminal is the
  player's own switch, which a recipe cannot see, so the launcher's mission
  editor warns when it is off, and the validator warns for platforms without
  a terminal (Wii U, VR).
- **Not done:** the terminal's mission list, playing a mission (fixed
  extraction through the hardcore hunt's ship, locked picks, the time limit),
  mission records and unlock state. The validator's checks that need a map
  (dry ground, reachability, ammunition against the kill count) wait for
  those.

The same change adds the two Advanced panels the recipe format had and the
launcher lacked: `[settings.dhc]` (`recipe_edit/dhc.rs`) and
`[[settings.weapon_restrictions]]` (`recipe_edit/weapons.rs`). Both keep an
entry only while it sets something, so opening and closing the panel does not
change a recipe.

## 2026-11-14 — 3DS memory plan: priorities, per-animal cost, pack 5

The 3DS loaded animal models all-or-nothing (every ambient species, every
pick, the instance's secret animals unconditionally) and checked memory once,
pass or fail. A combined game's base alone was over the Old 3DS budget on 15
of 22 areas of the stress instance. The hunt is now planned from the cooker's
figures (`3ds-ver/c2-3ds/src/budget.rs`, host tests in `c2-cook`).

- **Priority order.** The area, hunter, weapons and calls; one animal of
  each pick; one secret animal; the picks up to the hunt's population; the
  other secrets; ambient animals; aquatic animals; then the picks' limits
  with what is left. A hunt is refused only when the first two do not fit,
  and the menu names the costliest pick to drop.
- **A pick is a menu slot.** A game can give one slot several characters
  (a standalone's skin variants, each a model of its own; two dozen for
  one slot in the stress instance). One of them is the pick's floor: the
  first that fits in the rules' order (the ones the map's tables place
  first), or each slot's cheapest when that would leave a later pick
  without room. The other characters load one at a time with what is left
  after ambient and aquatic animals. Before this, picking such a slot
  loaded every character and no hunt with it fitted.
- **Secrets.** A secret animal never costs a pick its place, but one comes
  before the picks' second animals, so a hunt with room for it has one. The
  instance's `secret` rules are tried before the map's own unpicked roamers.
  The new `secret_dinos` setting (10 by default, as on PC; `lock
  secret_dinos` fixes it) bounds the map's own; at 0 none come. As on PC it
  does not bound the instance's `secret` rules, which memory alone limits.
  The 3DS says that memory can allow fewer when the count is changed.
- **Population aim.** The picks aim for the original's most
  (`PlaceCharacters`: 8 + density / 30 + 5) shared between them, for
  Modder's Edition tables too, whose own counts are not known before
  placement. The plan gives limits per species; the game's own rules still
  decide how many are placed under them.
- **Ambient animals** are loaded a species at a time, each with an animal,
  up to the setting's five; all their animals are priced as the costliest
  loaded species', since placement shares them out. The original's
  brachiosaurs (three, placed apart from the small animals) are planned
  after them.
- **Per-animal cost.** Linear: the animal's vertex buffer, 24 bytes a face
  corner, from the cooker (`inst.m:{model}`); it was not counted before, so
  the plan is stricter than the old check with many animals. Main memory:
  `INST_HEAP_KB = 4` KiB an animal, a conservative constant that has not
  been measured on hardware. A pack without a model's figure is charged
  96 KiB linear.
- **Area heap.** `heapbase.AREAn` is the measured loading peak with the
  hunter alone; ambient models are then charged their `heap.m:*` on top.
  On the original game the peak is the map's own load (24.0 MiB with or
  without ambient models), so the plan errs high by the ambient models'
  2 MiB.
- **Pack version 5.** INFO.TXT gains `heapbase.*`, `ambients.*`, `inst.*`
  and `water.*`. The app reads packs 4 and 5; a pack without the figures, a
  survival and the trophy room load as before the plan.
- **Limits live on the herd** (`Herd::caps`, `None` on every other
  platform) rather than in `PlaceOptions`: `spawn` refuses a species at its
  limit, so later spawns keep to the plan too. With no caps the placement
  is unchanged (core test).
- **Aquatic animals** (Modder's Edition AI 30-34 without a slot; the land
  brachiosaur stays unloaded) are lowest priority, at most two of a species
  and four in all, cheapest species first, on areas the cooker marks as
  having water. `c2_core::game::AquaticRoam` removes the ones the map's
  tables placed and puts each in the closest water of its kind at least
  200 m (64 units a metre) from the hunter; one more than 400 m away is put
  back the same way once a second, unless the closest water is no nearer
  than where it is. This follow-the-hunter rule is not in the original; it
  is off unless a frontend calls `Hunt::roam_aquatics` (the 3DS only).
- **Repeated area sounds** are packed once, with `.SAME` files for the
  other slots, and share linear memory on the console.
- **Not done:** the map passes (a smaller object view, vertex buffers, chunk
  textures) need frame times from hardware; no CPU-based population limit
  was added (none existed).


## 2026-11-14 — High-end view: coarse water and the levels' reach (AUDIT-V1/V2/V3)

Three reported defects in the PC ground levels (`render/terrain.rs`,
`shaders/terrain.wgsl`; high-end view, and Android past 128 cells), each
reproduced with fixed-camera, fixed-clock `c2-pc area --shot` captures on
the vanilla areas before any change.

- **V2, coarse water — fixed.** `vs_water` applied `ProcessMapW`'s rule
  (all four corners water cells) at every level. A level's corners are 2, 4
  or 8 map cells apart, so a river or pond narrower than that, and the
  shoreline belt, lost its water while the coarse ground still dipped to
  the bed: bare bed showed where full detail has water. On the processed
  vanilla maps the 8-cell level dropped 6–24% of the full-detail water
  quads (AREA3 24%). A coarser cell now also takes dry corners whose drawn
  ground (`ground_height`, with the levels' edge averaging) is above the
  water: that ground hides the water by depth, as the bank does at full
  detail. Dropped quads fall to 0.1–1.5%. Full detail keeps the original
  rule; its captures are pixel-identical. Test:
  `render::water_tests::narrow_water_survives_coarse_levels` (GPU).
- **V3, levels past the radius — fixed.** The levels were drawn out to the
  coarsest level's edge (`LOD_FINE_CELLS << (levels - 1)`): 512 cells for
  a 300-cell radius, against the full-detail window's square of `radius`
  cells. The far plane (1.5 × radius) clipped the excess, which was fully
  fogged. Chunks (`window_chunks`) and cells (`lod_cell`) now stop at the
  first cell past `radius` from the camera's cell, along each axis: 13–35%
  fewer ground cells submitted for radii 129–600, none fewer at 1024. In
  four of five A/B views the image is pixel-identical; in the fifth,
  terrain beyond the radius had drawn as a flat fog-coloured patch over the
  sky (up to 9 levels per channel), now sky as in the full-detail path. Test:
  `render::terrain::tests::levels_stop_at_the_radius_and_still_cover_it`.
- **V1, far-shore z-fighting — not reproduced; no change.** The 2026-11-06
  entry predicted far-shore flicker from the 32-bit standard-Z depth buffer
  (near plane 16). Raising the near plane to 256 or 512 changes 3–207 pixels
  of 1280×720 per view: one-pixel shifts where water meets ground, and
  overlapping sprites. Moving the camera by one unit changes the same number
  of pixels at either near plane. No band of alternating water and ground
  appeared, at 1024 cells (high, grazing and coast views) or at 384. Water
  sits at least one height step (64 units) from the ground, except where a
  corner's height equals the level (0–99 quads per vanilla map; at any
  distance, and in the original too). That gap is wider than the depth step
  anywhere on the map. Reverse Z stays unneeded until a capture shows it.

`c2-vr` mirrors the terrain `Params` (now 48 bytes, one level); its test
reads the size from the shader. Before this change it left the level count
at 0, and it still draws without the per-chunk instance buffer the shader
has read since the Android ground levels, so its ground is probably not
drawn. That was found while reading, not checked in a headset, and is left
for a separate change (made on 2026-11-29: "PC VR: feed the terrain its
chunks").

## 2026-11-14 — Modern graphics: animated waves (`modern_waves`)

The looks of the modernized Modder's Edition Engine become PC options, one
switch each in `c2rs.cfg`, under a "Modern graphics" heading in Options >
Video. They are off by default and change the picture only, so the vanilla
baselines and hunt rules are untouched, and they work on any game (vanilla,
a Modder's Edition base or overlay). They are display settings: Play
Vanilla keeps the player's values, as it does for high-end view
(`RECIPE-SETTINGS.md`). The 3DS and Wii U do not get them. Its source is read
as reference only, like the original's.

**Animated waves** is the first. That engine (`Effects.cpp`:
`PreCashGroundModel`) moves each open-water vertex by three sines per axis:
amplitudes 14.58, 8.10 and 5.00 units sideways, 0.8 of that in height,
`t = RealTime / 200 * 0.5`, the second and third phased by `RandomMap` at
the vertex and at (x + 7, y + 11). `vs_water` (`shaders/terrain.wgsl`:
`wave_offset`) does the same per vertex on the GPU; `cells[i].w`, unused
until now, carries the two `RandomMap` values.

- Only vertices of open-water cells (`fmWater`) move, as there. The bank
  vertices of the water's quads stay put, so the shoreline does not open.
- Only the drawn position moves. The water's light, alpha, fog and texture
  coordinates are the flat water's, so the original shimmer is unchanged.
- That engine fills a 32x32 table once per frame and reads it by
  `[y & 31][x & 31]`; the swell repeats with a phase seam every 32 cells.
  Here the map position is not wrapped, so there is no seam.
- That engine stops the waves at `ctViewR - 4` cells, in its fog. Our render
  distance reaches past the fog, so the waves fade to nothing over the 8
  cells before the last 4 of the full-detail window. The coarser levels of
  high-end view are drawn flat: their vertices are 2 to 8 cells apart, and
  the fade leaves no step where the levels meet.
- The hunter's underwater state is the game's (`Player::underwater`), not
  the drawn surface's: swimming, a crest can pass over the eye and show the
  surface from below for a moment. Accepted, as that engine does.

`TerrainParams` takes the switch in one of its two padding words (still 48
bytes); `c2-vr` writes zeros there and draws flat water. Viewer:
`c2-pc area MAP --waves`.

The board's Video panel holds nine rows and had twelve: Pretty underwater
view, Classic texture filter and Bounded fleeing could not be reached on
the original-style options screen (the terminal and phone-style screens
showed them). The panel now scrolls like the Game panel (`option_scroll`).

Tests: `render::water_tests::waves_move_open_water_only_when_on` (GPU: off
is stable, on moves the water, all-bank water is identical on or off),
`settings::tests::modern_graphics_are_opt_in_and_round_trip`,
`option_scroll::tests::every_video_option_is_reachable_on_the_board`.

While testing the depth tint: the terrain's chunks were culled by a box
up to their highest ground (`render/terrain.rs: Blocks`), and the water was
drawn from the chunks that survived. Water lies above its bed, so a chunk
whose ground was all below the view lost its surface: over deep water, the
nearest few cells of the camera's own chunk. The box now reaches the water's
level (plus the waves' crest). Test:
`render::water_tests::depth_tint_absorbs_the_ground_not_the_surface` (its
last assertion).

## 2026-11-14 — Modern graphics: water depth tint (`modern_water_tint`)

The second switch. Under water, the original fades the scene into the water
texture's mean colour and washes the screen with it at half strength
(pretty underwater view). The modernized Modder's Edition darkens that
colour with the camera's depth, absorbing the colour's weaker channels
faster (`Core/WaterColor.h: ModulateWaterColorByDepth`): per channel
`exp(-d * k)`, `k = 0.40 + 2.20 * (1 - channel / max)`. `d`
(`Controls.cpp: CameraWaterDepthFactor`) is the eye's depth below the
surface over the larger of 1024 units and the water's depth there, 0..1.
`c2-pc/src/water_tint.rs` holds the same math. With the switch on:

- the underwater fog colour is the mean colour at that depth;
- the screen's wash is that colour at `0.44 + 0.30 * d`
  (`GLRenderer.cpp: DrawUnderwaterOverlay`) instead of 0.5;
- the ground is multiplied by what the water lets through, never below
  0.01 (`terrain.frag`): `Globals.water` in `common.wgsl`, read by the
  ground's own fragment entry `fs_ground`. The water's surface and the
  models are not, as there.

The base colour stays our texture mean (`Area::water_mean_rgb`, the
original's `CalcMidColor`). The switch also works with pretty underwater
view off: on, it is the underwater view. That engine's other underwater
changes (fog density by depth, a vertical fog gradient, a dimmer sun) are
not ported; the fog's reach is unchanged.

`Globals` grows by one `vec4` (now 240 bytes). `c2-vr` has its own fragment
entries and does not read it.

Tests: `water_tint::tests` (the surface is untinted, brown stays brown and
blue blue, shallow water never reaches full depth),
`render::water_tests::depth_tint_absorbs_the_ground_not_the_surface` (GPU).

## 2026-11-14 — Modern graphics: sun and moon glow (`modern_sky_glow`)

The third switch, from that engine's `sky.frag`, added to the cloud plane
in `shaders/sky.wgsl` (`sky_glow`); the original's additive sun and moon are
drawn over it as before.

- The sky is darkened towards the zenith: 1 at the horizon, 0.92 overhead.
- By day, a warm band along the horizon: `(1, 0.85, 0.6) * exp(-y^2 * 20) *
  0.15`, `y` the view direction's height.
- A halo around the sun (strength 0.18, warm white to cool white) and the
  moon (0.10, blue-white), a Gaussian of the distance from the body.

Differences from that engine:

- Its halos are 80 (sun) and 110 (moon) pixels wide around the body's place
  on the screen, at any resolution. Here they are angles around the body's
  direction, 0.089 and 0.122 rad: those pixels at a 1080-line screen and
  our field of view. The halo keeps its size at any resolution and grows
  with the binoculars, and the shader needs no screen position: `Globals`
  takes the sun's and the moon's directions (`sun`, `moon`; now 272 bytes).
- Its sun visibility (`SkyTraceK`) is taken as 1, as for our sun: nothing
  is traced in front of it. The ground and objects are drawn over the sky
  and hide the halo.
- Its sky fog (a screen-space estimate) is our sky's own fade to the fog
  colour at the horizon: the band and halos fade with it.
- With dynamic time the sun's terms scale by the day's weight and the
  moon's by the night's, as the two bodies do.
- The halos are added as light, like the dynamic-time stars: night-vision
  grading applies, the night's ambient dimming does not.
- Its pocket fog and camera-in-fog blends on the sky belong to local fog
  volumes, which are not drawn (below).

Viewer: `c2-pc area MAP --sky-glow`. Test:
`render::time_tests::sky_glow_lights_the_sky_around_the_sun_and_moon` (GPU:
off, the sun's place changes nothing; on, the halo is at the sun by day and
at the moon by night, and the zenith is darker).

**Fog sun scatter is not ported yet.** That engine's fourth look adds a warm
glow, `pow(dot(view, sun), 8)`, to its local fog volumes
(`terrain.frag`: `vFog`). The PC renderer has only the distance fog: the
map's fog zones (`FogsMap`, the RSC's fog list; the original's
`CalcFogLevel_Gradient` in `renderd3d.cpp`) are parsed and not drawn. The
glow has nothing to light until they are. Drawing them is original
behaviour, on by default, and changes the picture of every map that has
fog zones, so it is its own change with its own baselines; the scatter
switch follows it. The sun's direction it needs is in `Globals` now.


## 2026-11-15 — The surface from under the water (PC, original rule)

`Hunt2.cpp`'s hardware path gives the water its own alpha while `UNDERWATER`:
`160 - dist * 160 / 220 / ctViewR`, at least 10, of 255. `water_alpha`
(`shaders/terrain.wgsl`) now does the same, with the drawn radius as
`ctViewR`. Until now the RSC coefficient was the alpha from below: Genesis
AREA2's sea (0.001) had no surface seen from under it, and vanilla water
(coefficients of 1 and over) was a lid. From below the surface is now a veil,
63% nearby, thinning to nothing at 86% of the view distance.

This is original behaviour and is not behind an option. It closes the
"underwater formula" left open on 2026-11-12. Still not reproduced: the
opaque rings from `ctViewR1 + 2`. The formula is from source; no native
hardware capture has validated it. `c2-vr` shares `vs_water` and takes the
rule with it; the 3DS water is unchanged.

Test: `render::water_tests::the_surface_from_below_is_a_veil_at_any_coefficient`
(GPU).

## 2026-11-15 — Modern graphics: water reflections (`modern_reflections`)

Not in the original, nor in the modernized Modder's Edition: ours. Off by
default, under Options > Video > Modern graphics, on PC and Android. It
draws the world a second time, so it is meant for faster machines and
phones.

**The mirror.** Before the frame's pass, the area is drawn mirrored in the
water's plane into a target half the frame's size
(`render/reflection.rs`, `AreaView::draw_reflection`): the sky, the ground,
the objects and, in a hunt, the animals and the ship. Not the hunter's own
things (effects, rounds, gauges, the weapon in hand). The view matrix is the
camera's times the reflection in `y = level`; the projection's near plane is
swung onto the water (Lengyel's oblique near plane, 8 units under the
surface), so nothing under the water is mirrored and no shader needs a clip
test. A point of the water has the same place in both pictures, so the
water's shader reads the mirror at its own pixel.

- `Scene::prepare` is new: a scene draws the passes its frame reads back
  there. The mirror pass is its own encoder and submission, because both
  passes write the same buffers (globals, the terrain's window, instances,
  poses) and a write only takes effect at a submission.
- One water level is mirrored per frame: the water over the camera's cell,
  else the level that fills most of the view (`TerrainRenderer::main_water`:
  each 16-cell block of water weighted by the cube of its distance). Water
  at another level reflects the fog's colour only.
- No mirror is drawn with the camera under water, lower than 4 units over
  it, or with no water within the view distance.
- The mirror keeps the frame's view distance and object ranges. Its cost is
  about that of the frame's ground and objects again, at a quarter of the
  pixels.

**The surface** (`shaders/terrain.wgsl: fs_water`). The mirror is laid over
the water's own colour by Fresnel's rule (Schlick: 2% looking straight
down, everything at a grazing view), read through a small ripple that calms
with distance. With the option on, the water's own colour covers at most 70%
of what is under it (`SEE_THROUGH`), where the original's alpha closes
completely within a few cells: the bed, fish and swimming animals stay in
sight near the camera, and the mirror takes over further out. With the
option off, `fs_water` returns what `fs` did; the baselines are unchanged.

`Globals` takes `reflect` (level, on, one over the frame's size; now 288
bytes). The water's pipeline has a third bind group, the mirror's; `c2-vr`
compiles its own fragment entry and does not use it.

Viewer: `c2-pc area MAP --reflections`. Tests:
`render::reflection::tests` (the mirror's matrices),
`render::terrain::tests::the_mirrored_water_is_the_one_about_the_camera`,
`render::water_tests::reflections_mirror_what_stands_over_the_water` (GPU:
a cliff shows in the water under it, the bed is not mirrored, off is the
old picture).

## 2026-11-15 — Modern graphics: underwater effects (`modern_underwater`)

Ours as well, off by default, on PC and Android; cheap, so separate from the
reflections.

- **Blue water.** The underwater fog and wash take the water texture's mean
  colour, which is grey or murky green on many maps: at a short view
  distance the view ends in a grey wall. With the option on, that colour is
  moved 80% of the way to a sea blue of the same brightness
  (`water_tint::blued`). The depth tint, if on, darkens the result. The
  option also works with Pretty underwater view off.
- **Drops (disabled; future release).** The drops are a proof of concept to
  refine later: `render::DROPLETS_ENABLED` is `false`, so nothing is drawn.
  The description below records the current prototype. After at least 0.4 s under water, surfacing leaves 16 drops
  near the left, right and top edges of the screen for 3.5 s: they slide
  down, leave a trail and dry, over a film that drains in the first 0.7 s
  (`render/droplets.rs`, `shaders/droplets.wgsl`). They are shaded lenses
  drawn over the world and under the HUD; nothing is refracted, which
  would need the frame in a texture. Shorter dips leave none, because a
  swimmer crosses the game's underwater line repeatedly.

`c2-pc hunt` takes `--dive MS` (0: under the nearest deep water; otherwise
the screen as MS after surfacing) and `--modern` (every Modern graphics
option on for the run), for screenshots.

Tests: `water_tint::tests::blued_water_is_blue_whatever_it_was`,
`render::droplets::tests`.

## 2026-11-15 — Trophy rooms in combined games (BROKEN-TROPHY)

Reported on all platforms with a combined game (standalones plus add-ons):
no trophies in the room whatever was killed; on Android a bare area outside
the room; on the 3DS an empty low-memory room. One cause each:

- **One add-on's spots were the whole room.** An add-on in the Modder's
  Edition dialect brings `tropinfo` spots for its own animals; any dialect
  in `_RES.TXT` turns the game's trophy room over to spots
  (`Herd::trophy_spots`), and a kill took a spot made for its animal, else
  any free spot. With two spots (one add-on's Giganotosaurus) the room held
  two trophies, and no later kill was recorded. Now an animal without a
  spot of its own takes a plain stand past the spots (save slots
  `spots..24`), and a plain stand is one of the room's landing cells
  (the map's marks, else the original's ring) that no spot uses, facing the
  room's middle. Spots made for an animal stay free for it. A room has as
  many plain stands as it has free landing cells: a trophy past them stays
  in the save, unshown. In a dialect game whose animals all have spots,
  nothing changes. Two trophies never share a spot (an older save's
  trophy in another animal's spot keeps it only while that animal's
  trophy doesn't need it).
- **A layout outlived its map.** The APK conversion writes the phone
  room's stands and start as `TROPHY.SPOT`; an add-on replacing
  `TROPHY.MAP` left it in place, so the hunter started 60 cells from the
  new room. The file now names its map (`map <hex>`,
  `c2_formats::map::height_mark` of the height grid as written) and
  `Area::set_trophy_spots` ignores it on any other map. An older file
  without the line is ignored on a map with landing cells of its own (the
  phone room has none). The check is in the engine rather than the merge,
  so every path (packs, Android, the 3DS cooker) gets it.
- **No marks read as one mark.** `create_tmap`'s fallback landing
  (256, 256) was also stored as the map's own marks, so a dialect room on
  an unmarked map lost every trophy past its first spot. `marked_landings`
  is now empty for an unmarked map, and spots use the ring there, as the
  comment already said.

Existing saves keep their trophies. Kills that were not recorded can't be
recovered. Android needs a rebuilt APK (the engine ships in it); the stale
`TROPHY.SPOT` is ignored once the APK is rebuilt, with no pack change.

Tests: `game::tests::trophies::one_add_ons_spots_do_not_cap_the_room`,
`game::tests::trophies::dialect_trophies_take_a_spot_made_for_them`,
`area::tests::a_layout_is_used_only_on_the_map_it_was_made_for`,
`mobile_base::tests::trophy_room_stands_inside_its_walls`.

## 2026-11-15 — Esc calls the ship at the pickup zone

In a hardcore hunt with extraction, Esc while standing inside the pickup zone
calls the ship (`Hunt::escape_calls_ship`, shared by every frontend) instead of
opening the exit prompt. Outside the zone Esc still opens the prompt, which
forfeits the hunt. **G** remains a second way to call the ship from anywhere.
Inside the zone with the ship already called, hovering, cooling down or busy,
Esc shows the reason rather than the forfeit prompt, so a stray press there
cannot forfeit. The original has no call key; this is part of the hardcore
ruleset only.

Test: `game::tests::hardcore::escape_in_the_zone_calls_the_ship_and_outside_it_forfeits`.

## 2026-11-15 — Far-animal stagger covers dialect animals; 3DS enables it

`HuntOptions::distant_ai` (bool, four-way, stock animals only) became
`distant_every` (ticks per step; 1 = off). Calm animals beyond view range now
step once every `distant_every` ticks with the skipped time carried over,
for stock and dialect (MEE) species alike, so TC and add-on animals save the
same work as stock ones. A member of a pack whose alert or attack flag was
raised last tick is never deferred, since those flags last a single tick.

Defaults: PC 1 (off), Wii U 4, New 3DS 4, Old 3DS 8. The Old 3DS value trades
far-animal update rate for frame time; far animals are out of view, and any
alert, wound, lure or approach inside view range returns them to full rate.

Test: `distant_ai_bounds_pending_time_and_resumes_immediately` (Wii U, stride 4).

## 2026-11-15 — DHC OS terminal: full-width layout and gamepad navigation

The terminal no longer sits in the original menu's 800x600 box. `terminal/geom.rs`
computes the content's left edge and width from the window's width in canvas
units; panels anchor to the left and right edges and the two-panel screens
(hunt setup, hunter records, options) split the width. Heights keep their
design values, and a window narrower than 4:3 keeps the original layout
(`Geom` tests cover 4:3, wide and narrow).

While the terminal look is on, the menus' pad pointer is replaced by key
synthesis (`PadCursor::navigate`): D-pad or left stick = arrows (repeating),
A = Enter, B = Escape, Start = F5 (deploy), R/L = Tab / Shift+Tab (tabs in
the hunt setup and options), Y/X/Select = time / observer / tranquilizer.
The key hints name the pad's buttons while it was the last input.

Pending: on-device check on Android and a physical pad (regression tests only).

## 2026-11-15 — VR: constructor cleanup guard; session loss ends the run

`c2-vr` keeps its explicit `destroy(&Gpu)` methods (no `Drop` on GPU objects:
destruction needs the device and an idle GPU, which only the frame loop knows).
Constructors instead record each Vulkan object in a `gpu::Cleanup` guard as it
is made; the guard destroys them newest-first if the constructor returns early
and is disarmed with `keep()` on success. A guard that is never kept holds
temporaries (shader modules, staging buffers). `Cleanup::new` is `unsafe`: the
caller promises the objects belong to the device and are unused when it drops.

Frame fences are reset only immediately before the submit that signals them,
and frame-loop teardown waits with `device_wait_idle`, so no error path can
leave a fence that teardown waits on forever.

Session loss (`LOSS_PENDING`, `InstanceLossPending`) ends the run instead of
recreating the session; reconnecting is out of scope for the draft. Details:
`docs/SECURITY-HARDENING.md` (2026-11-15 VR audit).

## 2026-11-16 — Local fog volumes (PC); modern graphics: sun through fog (`modern_fog_glow`)

**Fog zones (original behaviour, always on).** The PC renderer drew only the
distance fog; the map's fog zones (`FogsMap`) and the `.RSC` fog list were
parsed and unused. All five vanilla areas have zones (AREA5's zone 2 is the
poisonous volcanic gas), so vanilla screenshots change.

- `c2_core::fog`: `fill_floor` is `Resources.cpp: LoadMap`'s rule (with the
  first zone's top above 1, zone-less entries with any of their 3x3 heights
  below it join zone 1), run in `Area::new` before `create_tmap` as the
  original runs it before `CreateTMap`. `Zones::level` is `Hunt2.cpp:
  CalcFogLevel` above water and `Zones::camera_zone` is `CameraFogI` /
  `CAMERAINFOG`; both are the reference for the shader.
- `shaders/fog_zones.wgsl` evaluates the same formula per vertex: the map in
  a storage buffer and the list in a uniform, both on the globals' bind group
  (bindings 1 and 2), so every pipeline built on `Globals` can use it. The
  ground is fogged per map vertex, except the ground of water cells
  (`PreCashGroundModel`); objects, sprites and animals per vertex, capped at
  250 of 255 as `vFogT`. The original takes one point per model plus a height
  gradient (`CalcFogLevel_Gradient`); per vertex gives the same result for a
  model inside one zone and a smoother edge for one that spans two. The water
  surface, its rings and the weapon have no zone fog. Zone fog is applied
  before the distance fade, as the Direct3D vertex fog precedes the alpha
  fade.
- Colours are `0x00BBGGRR` (the Direct3D build swaps the file's value into a
  `D3DCOLOR`); the `Fog::rgb` doc comment said `0x00RRGGBB` and is corrected.
  Each vertex takes its own zone's colour, where the original's single
  `CurFogColor` is whichever zone it evaluated last. At night the colour keeps
  only its green (`fogRGB &= 0x00FF00` with `OptDayNight` 2), blended by the
  night-vision weight so dynamic time follows it.
- The original enables the zones only when a zone cell is near the view
  (`FogFound`); here they are on whenever the map has a zone the list defines.
  Under water they are off: the original routes the underwater fog through
  the same function as zone 127, which the port draws as its own distance fog
  (2026-11-12). Poisonous zones (`Mortal`: damage while the camera is in
  them) are not implemented; that is gameplay, not rendering.
- VR compiles `terrain.wgsl` and `model.wgsl` with its own descriptor sets,
  so it gets no-op `zone_fog`/`zone_fogged`/`zone_glow` from its own shader
  files; the headset draws no zone fog yet. The 3DS draws none either.

**Sun through fog (`modern_fog_glow`, off by default).** The modernized
Modder's Edition's forward scatter (`terrain.frag`, `GLTerrain.cpp`):
`(1, 0.85, 0.5) * pow(max(dot(view, sun), 0), 8) * 0.25 * fog amount`, added
on the ground after the zone colour. Theirs scales by the sun's visibility on
screen (`SunLight / 140`); here by daylight (one minus the night weight).
Options > Video > Modern graphics > Sun through fog; `c2-pc area --fog-glow`.

**Compared and not ported.**
- MEE's night (60% grey and half brightness on the world, sky untouched) is
  their look without night vision. It does not match ours: fixed-time nights
  keep the original's automatic night vision, and dynamic-time nights without
  it darken the world to 12% (2026-11-03), without desaturation. Left as is;
  a desaturation-only option remains possible.
- Wading ripples (`GLWater.cpp: RenderWCircles`) are MEE's port of the
  original's water rings, which `c2_core::effects` already spawns (wading,
  swimming, shots, falls).
- MEE's underwater fog (density by depth, vertical gradient) refines the
  original's own underwater fog, which is `CalcFogLevel` with zone 127 (top
  at the water level, `Transp` 460, `FLimit` 200). The fog-zone path can now
  draw that; switching the underwater fog to it is a separate change.

Tests: `c2_core::fog::tests` (fill rule, levels, camera zone, colour order);
GPU, ignored by default: `render::fog_tests::*` (ground fogged by the
reference amount, a zone missing from the list draws nothing, the glow only
towards the sun and only in fog).

## 2026-11-16 — Spawn ecosystems (ADV-WORLD phase 2)

`[settings.world.ecosystem]` is built into `_WORLD.TXT` as `eco` lines after
each zone plus `max_animals` / `species_max` (`c2_formats::ecosystem`); no new
file and no `_RES.TXT` key. `c2_core::dino::eco` resolves it per hunt for the
map and the loaded species; `Herd::eco` is `None` without rules, and then no
code path or random draw differs from before.

- **Steering, not trimming.** The rules are one more test in the existing
  spot searches (`Herd::place`, `mee_spot`, `add_secondary_in`,
  `add_secondary_one`, `place_extra`, predation's respawn), and a cap check
  in `Herd::spawn`. Nothing is removed after placement.
- **Overlapping zones** must each accept the spot (order does not matter).
- **Weights** are relative densities by rejection: a spot is kept with
  probability `weight / largest weight any zone gives that species` (at least
  1, so ground outside every zone counts as 1). This needs no change to how
  the original picks species or positions. Range 0-10.
- **Caps count living animals.** A body would otherwise block the
  replacement of the animal it was. Variants count under their owner.
- **Bounded tries.** Ecosystem refusals in `Herd::place` are counted per
  animal (512) and do not use the original's shared 10240-try budget, so a
  species allowed nowhere is left out without ending the placement of the
  animals after it. The other paths keep their own existing bounds; a failed
  replacement is simply not made (retry scheduling is phase 4).
- **Containment** is applied around each AI step in `Herd::step_scheduled`
  rather than inside the AIs: a calm animal's new wander target outside its
  home zone is pulled to the zone's edge (soft: 3 times in 4; from outside
  the zone, to a point inside it); hard zones also undo the part of a step
  that crosses the edge, sliding along it. The AIs recompute chase and flee
  targets every step, so only the position clamp can hold those. The home
  zone is the first containing zone at the spot where the animal was placed.
- **`ReplaceCharacterForward`** counts as a spawn: a jump of more than 8
  cells in one step is checked like a new spot and undone when refused (or
  when it would leave a hard zone).
- **The `no_spawn` tag** on a zone makes a no-spawn zone while the ecosystem
  is on; other tags still have no meaning.
- **Scope.** PC and Android. The 3DS, Wii U and VR place their herds in their
  own setup code and do not load the rules yet; the validator warns. Flee
  targets do not avoid zones yet (phase 5), and time-of-day overrides and the
  configurable hunter distance are phases 3 and 4.

## 2026-11-16 — Original underwater fog, night looks, APK fog list

**APK-built bases dropped the first fog zone.** `mobile_area::fog_list`
skipped the `.rst`'s `fog_id 0` as "no fog", but it is the PC's zone 1
(AREA1: grey, altitude 0); the map's zone numbers are the PC's. Every zone
took the next one's fog, and a first zone with an altitude then filled all
low ground (`c2_core::fog::fill_floor`): the APK-built AREA1 lakeside sat in
thick fog, with the unfogged ground of the shore's water cells showing as a
dark band, and the APK-built AREA5's low ground took the poisonous zone.
Fixed; bases built from an APK before this must be rebuilt
(`c2-pc mobile-base`). Test: `fog_id_zero_is_the_first_zone`.

**Original underwater fog (`original_underwater_fog`, off by default).**
Under water the original fogs through `CalcFogLevel` with every point in zone
127 (`Game.cpp: InitGame`: Transp 460, FLimit 200; `Hunt2.cpp`: colour and
top from the camera's water each frame), so the fog grows with both ends'
depth and the distance; the distance fade keeps its normal range. With the
option on, `FogFrame::underwater` writes that fog into slot 0 of the zone
list (no map zone uses it) and `fog_zones.wgsl` puts every point and the
camera in it; the ground of water cells is fogged too (`PreCashGroundModel`
fogs it when `UNDERWATER`), the water surface is not. The colour is the
port's underwater colour (the water texture's mean, as `WaterList.fogRGB`,
with the tint options applied); the option alone also turns it and the
screen wash on. Off, the port's fog (0 to 35% of the view) is unchanged.
Reference: `c2_core::fog::underwater_level`.

**Night looks, apart from dynamic time.** Dynamic time used to darken the
night (ambient 1 - 0.88 x the night weight, world and clear colour) whenever
night vision was off. That is now **Pitch black night** (`pitch_black_night`,
on by default so dynamic hunts look as before), and **Desaturated night**
(`desaturated_night`, off; the modernized Modder's Edition's night without
night vision: 60% towards grey and half bright on the world, sky untouched,
`terrain.frag`/`model.frag`) joins it under Modern graphics, applied in
`common.wgsl: fogged` before the distance fade so the far ground still meets
the sky (theirs after). Both act on `AreaView::bare_night`: the night's weight
with night vision off, 0 in the area viewer.

**Night vision in fixed-time Night hunts** is free, starts on and can be
switched off (N, the pad's right stick click, the nv button), so the looks
can be seen there; dynamic time keeps night vision and the flashlight as
bought gear. Fixed-time scoring does not read it (+10% for the Night
selection). A hardcore ruleset's `no_night_vision` still removes only the
bought goggles, as before (fixed nights had automatic night vision anyway).

Tests: `render::fog_tests::original_underwater_fog_takes_the_waters_colour_by_depth`,
`desaturated_night_greys_and_halves_the_world` (GPU, ignored by default),
`c2_core::fog::tests::underwater_fog_thickens_with_depth_and_distance`,
`settings::tests::pitch_black_night_is_on_by_default_and_round_trips`.

## 2026-11-16 — Ecosystem: time of day, spawn safety, flee zones (ADV-WORLD phases 3-5)

- **Time-of-day overrides (phase 3).** The main rule is the base for every
  time; `dawn`, `day` and `night` override per key (`at <time> ...` lines in
  `_WORLD.TXT`), merged as `Option`s so a missing key is never read as 0. The
  proposal's `base = "day"` key was dropped: with the main section as the
  base there is nothing for it to select. An override cannot unset a cap; a
  high number serves. Containment and `avoid` are not overridable, because
  an animal's home zone is fixed where it was placed. `c2_core::dino::eco`
  resolves one table per time at load; `State::time` picks it, set from the
  area's time and, with dynamic time, each tick from `DayCycle::period` (the
  time whose light weighs most). Only placement reads it, so lowering a cap
  never despawns.
- **Spawn safety (phase 4).** The five hardcoded "40 cells from the hunter"
  tests are now `Herd::hunter_clear(kind, species, spot, hunter)`: without an
  ecosystem the original expression, with one the rules' distance for the
  kind (initial, respawn, extra) or the species' own if larger. The metric
  stays the original's x plus z. "Not in view" is a 60 degree cone within
  the render distance from the hunter's last known pose, for replacements
  only; the proposal's frustum and line-of-sight test was not needed to keep
  animals from appearing in front of the player and would have cost a trace
  per candidate spot. Hardcore's move of dangerous animals to 30 cells is a
  ruleset of its own and is unchanged. Failed replacements (no room or no
  spot) wait in `State::deferred` (16 at most) and are retried every 5 s
  from `Hunt::tick`; without an ecosystem they are dropped as before.
- **Flee and zones (phase 5).** `flee::pick_target_kept` takes the
  ecosystem's zones beside the spawn group's avoided regions: a flight's
  path may not enter an `avoid` zone the animal is not already in, nor leave
  its hard home zone. `Ctx::eco` carries the rules (an `Arc`, set by the
  herd each step). `avoid` is a new zone flag, since no existing rule meant
  "do not go there"; it also pulls calm wander targets out. It is not a
  wall: chases and straight walks past it may cross. FLEE-BOUNDS' own
  remainder (Wii U and VR toggles, bounded flight for the stock carnivores'
  retreat and the dialect's fish, flyer, brachiosaur and ambient AIs, the
  `behaviour` scenario subject, which needs game data) is not part of this
  change and stays listed under FLEE-BOUNDS.

## 2026-11-16 — Bounded fleeing: the remaining AIs, Wii U, VR, a scenario stage

- **Every AI that runs straight away from the hunter is covered.** The stock
  carnivores' retreat (the hunter beyond their give-up distance), and the
  dialect's shy fish, wary flyers, brachiosaurs and ambient animals now go
  through `flee::step` when the option is on. Each passes a
  `flee::Habitat`: its spawn group and a `Medium`, which is the placement
  check that AI already uses for new targets (`Land`, `Wet` for animals
  that wade, `Water` with the fish's depth band, `Wading` and `Shore` for
  the two brachiosaurs, `Air`). A flight therefore never aims a fish at
  land or a land animal at deep water. The stock brachiosaur and the
  Ichthyornis never run away from the hunter in the original (they pick a
  random target), so they are unchanged. With the option off none of these
  draws from the RNG or changes a target.
- **What ends such a flight.** A carnivore's retreat already runs on its
  own timer; a flight that reaches its limits ends it early. A flyer or an
  ambient animal calms when its flight is over, unless the hunter is close
  enough to startle it again. A fish stays alarmed while the hunter is in
  its reach, as before; only its heading is bounded.
- **Wii U:** a Settings row, "Bounded fleeing (experimental)", saved as
  `bounded_flee`; the hunt loads `_FLEE.TXT` or the defaults. The page's
  rows are 37 apart instead of 40 to fit thirteen.
- **VR:** `c2-vr play GAME --bounded-flee`. VR has no settings screen, and
  the launcher's Play in VR passes `c2-pc play`'s arguments, so the option
  is a command-line flag until VR has one.
- **Scenario stage.** The behaviour script gains optional bounded-flight
  stages (`[behaviours.flee]`, `flee_NN_<name>`): bounded fleeing is turned
  on with the default limits, the animal alarmed, and its first flight
  judged (`clear_of_edge`, `flight_ends`, `flight_bounded`). Ours only: the
  original run skips them. `scenarios/flee_bounds.toml` runs it by the east
  edge of JPHL Special Edition's area 1.
- **Finding, not changed:** the limits bound one flight. An animal that
  still sees or smells the hunter when its flight ends is alarmed again by
  `check_afraid` in the same tick and starts another, so on open ground
  with the hunter in view it keeps moving off in 24-cell legs. Each leg is
  edge-aware, which fixes the reported pile-up. Sight and smell now wait out
  a lockout (decided 2026-11-17, above).

## 2026-11-16 — Awareness: states between calm and alarmed (ADV-WORLD phase 6)

- **Where it lives.** The proposal's awareness and crouch-stealth feature is
  BEHAVIOR.md's lost-target search and cautious investigation, so it is the
  first part of `[settings.behavior]` and `HUNTDAT/_BEHAVIOR.TXT` rather
  than a section of its own. BEHAVIOR's phase 1 (archetypes, senses) has
  not started; it extends this file and section.
- **States on `Character::aware`:** unaware, suspicious, investigating,
  pursuing, searching (`c2_core::dino::aware`). The AIs are not changed.
  `Hunt::check_afraid` computes the original's detection value as before
  (now in `Hunt::notice`, the same arithmetic) and hands it to
  `Rules::sense`; `Herd::step` gives a predator that has lost the hunter a
  `Waypoint` target, which every AI already chases without striking.
  Investigation sets a calm animal's wander target and nothing else.
- **Suspicion** is a band above the alarm threshold: a detection value from
  1 up to `suspicion` percent of it. The original has no such band.
- **Crouch.** The original already ignores the crouch for a stock animal
  that is alarmed, because it stops checking it at all; that is locked by
  `crouching_does_not_cancel_an_alarm`. With awareness an alarmed predator
  is checked again each tick with the hunter taken as standing and the
  stealth-crouch factor left out, so crouching cannot make it lose him.
  Losing him takes cover or distance.
- **Timers:** 8 s without sensing the hunter, or arriving, turns pursuit of
  the last-known place into a search; the search time is per species
  (default 20 s). The search's points are a fixed pattern (the golden angle,
  rings 3 to 10 cells), a new one every 3 s, offset by the animal's index.
  Nothing draws from the random stream, so runs repeat and a hunt without
  the setting keeps its state hashes.
- **Who takes part:** the stock herbivores and carnivores and the dialect's
  hunting AIs and T-Rex. Only carnivores pursue and search; a herbivore's
  alarm is the original's. A survival wave's animals are excluded: they
  must always find the hunter.
- **Not done:** vegetation concealment beyond the original's (objects on
  the line of sight already raise the value); suspicion from sounds; the
  3DS, Wii U and VR; a scenario (the headless runner does not load the
  file). An alarmed dialect animal still has its fear renewed by the
  original check, with the crouch counted, as before.

## 2026-11-17 — Poisonous fog (original behaviour, always on)

`Hunt2.cpp`: while the camera is inside a fog zone whose `TFogEntity.Mortal`
is set (below the zone's top, and not under water, where the camera's zone
is the non-mortal 127), health is capped at 100000 and drains `TimeDt * 64`;
at zero the hunter dies as `HUNT_EAT` (the scream plays). With the
4-per-ms recovery that is about 1.7 s from entering at full health. Among
the vanilla areas only AREA5's zone 2, the volcanic gas, is mortal.

- `Hunt::poison_fog` (`game/update.rs`) runs after drowning in the tick, as
  the original checks it after `UNDERWATER`. It uses
  `c2_core::fog::Zones::camera_zone` with the player's eye and the new
  `Zones::is_mortal`.
- Gameplay, so it does not depend on Options > Video drawing the fog zones.
  It is in `c2-core`, so the 3DS, Wii U and VR hunts get it too, although
  the 3DS does not yet draw the zones it now kills in.
- Tests: `poisonous_fog_drains_health_and_kills` (the drain to the tick, a
  harmless zone, a mortal zone below the eye);
  `original_area5_volcanic_gas_is_the_mortal_zone` (with
  `C2_ORIGINAL_HUNTDAT`: AREA5 zone 2 is the only mortal zone in AREA1-5
  and is on the map). No regression scenario hunts on AREA5, so the
  existing baselines are not affected.

## 2026-11-17 — Advanced binoculars (new gear, PC)

Equipment that is not in the original: looking through the binoculars, each
living huntable animal is outlined, green while it is not after the hunter
and red once it is. Kills score ×0.60, applied like the original's accessory
factors (`AddScore`) and in the DHC terminal's earnings.

- **Hostile** (`Hunt::hostile`, `game/binoculars.rs`): the species attacks
  the hunter (`survival::dangerous`: the original's carnivores and the
  charging Chasmosaurus; a dialect carnivore or any huntable with
  `aggress`), its `State` is non-zero with the `csONWATER` bit masked off,
  and its predation goal is `None` (a predator chasing, fleeing or
  scavenging among animals is not after the hunter). An observer is never
  hunted. Herbivores that flee stay green.
- **Who is outlined** (`Hunt::binocular_outline`): only with the gear and
  the binoculars up, only living huntable animals (`is_huntable`); ambients,
  flyers and fish are left plain.
- **Rendering** (`render/outline.rs`, `model.wgsl: vs_outline`): before the
  animals, each outlined model is drawn eight times in a flat colour,
  shifted 0.5% of the frame height in eight directions, depth-tested against
  the world but not written; the model then covers the middle. No normals,
  stencil or extra render target are needed, the rim keeps its width at any
  distance or zoom, and it is unlit and unfogged so it shows at night and
  in haze. It does not show through terrain or objects. Blended faces leave
  no rim; cutout faces alpha-test. Water reflections draw no outlines.
- **Menu:** gear item 6 (`equip` bit 64), 40 points, listed with or without
  dynamic time; not kept in the save (as the lights). Observers may carry it
  (it acts on the view only). `c2-pc hunt --advanced-binoculars` turns it on without
  the menu.
- **Desktop-exclusive for now:** Android neither lists nor applies it
  (`menu.rs: OFFERS_ADVANCED_BINOCULARS`, a `cfg!(target_os = "android")`
  switch); no 3DS, Wii U or VR version is planned.
- **Phone-style setup pages** (`--mobile-menu`, APK builds on desktop): a
  "Binoculars+" button after the lights. The page's button order lives in
  one place (`mobile.rs: Menu::gear_buttons`, used for the labels, clicks
  and the info panel). The plain layout's column takes seven; the APK-art
  grid keeps its four- and six-button places and goes to four rows of 34
  for seven (`kit_gear_rects`); the card strip splits into two rows past
  six (`card_controls`).

## 2026-11-17 — Scuba gear (new gear, PC)

Equipment that is not in the original: the hunter dives and swims faster,
sees farther under water and drowns half as fast; kills score 15% less. Hidden
unless the instance offers it.

- **Speed** (`player.rs: SCUBA_DIVE_SPEED`, `SCUBA_SWIM_SPEED`): under water
  the top speed is 0.5 units/ms instead of 0.3 (the crouched walk the
  original caps divers at, since `HeadY` is forced down under water);
  swimming at the surface (jump held in deep water) 0.4 instead of 0.25.
  Acceleration is unchanged, and walking (0.3) and running (0.7) on land
  are untouched, so running stays the fastest way to move. The hunt copies
  the option onto `Player::scuba` each tick, so teleports and respawns
  keep it.
- **View** (`fog.rs: SCUBA_VIEW_K` = 2): the underwater fog lies twice as
  far away. The PC's fog reaches full strength at 0.70 of the view
  distance instead of 0.35 (`area_view.rs: UNDERWATER_FOG_END`, scaled by
  `AreaView::scuba`); with Original underwater fog on, its `Transp`
  doubles (460 to 920 in `underwater_level` and the shader's zone 127),
  which puts any given fog strength at exactly twice the distance. The
  half-strength water wash over the screen stays, as do the slowed weapon
  animations.
- **Oxygen tank** (`game/scuba.rs: drown_rate`): drowning takes twice as
  long. Health regains 4 a millisecond at all times (`ProcessSyncro`), under
  water too, and drowning takes 12, so the original nets 8 a millisecond (16
  s from full health). Halving the 12 would net 2 (four times as long), so
  the tank takes 8 instead: a net 4, 32 s. The breath bar follows health and
  needs no change.
- **Underwater fog follows the hunt's view range** (changes the look without
  the gear too): the modern underwater fog's end was 0.35 of the *drawn*
  distance, so a long render distance (up to 1024 cells with High-end
  view) pushed it out to hundreds of cells and left the water nearly
  clear, with nothing for the gear to improve. It is now 0.35 of the hunt's
  `view_r` (`area_view.rs: underwater_fog_end`, `AreaView::underwater_cells`),
  never past what is drawn. At the default render distance (drawn =
  `view_r`) nothing changes; the area viewer keeps the drawn distance.
- **Scoring:** kills score ×0.85 (`SCUBA_SCORE`), applied like the
  original's accessory factors (`AddScore`) and in the DHC terminal's
  earnings (`earnings_factor`, "scuba gear").
- **Offered per instance, hidden by default:** the recipe's
  `[settings.rules] scuba_gear = true` (launcher: the instance's Advanced
  page, "Extra equipment") writes a `scuba` line into `_RULES.TXT`
  (`c2_formats::rules::Rules::scuba`); without it the gear page does not
  list it and a stale pick is dropped (`menu.rs: scuba_offered`). Play
  Vanilla leaves it out (`classic.rs: Advanced::ScubaGear`), and an
  imported recipe's review lists it among the advanced sections. Consoles
  ignore the line for now.
- **Menu:** gear item 7 (`equip` bit 128), 30 points, listed with or without
  dynamic time, after the advanced binoculars (`menu.rs: gear_extras`, also
  the phone pages' `gear_buttons`). Not kept in the save (as the lights) and
  not offered in survival. Observers may carry it. Android lists it too
  (it needs no renderer feature Android lacks). `c2-pc hunt --scuba`
  turns it on without the menu or the rule (testing).
- **Phone-style setup pages:** "Scuba gear" button. With eight buttons the
  plain layout's side column closes up (`mobile.rs: side`) to stay above
  the back and next buttons; the APK-art grid uses its four rows of 34 and
  the card strip two rows of four.
- **Not yet:** no 3DS, Wii U or VR menu entry (their `HuntOptions` leave it
  off).

## Launcher: survival is per instance, colours of the DHC look

- **Survival:** the switch is the instance's, not the launcher's. It is the
  recipe's `[settings] offer_survival` (off unless set), edited on the
  instance editor's Base game page and taken in or written out with the
  other settings (`Config::apply` / `Config::settings`), so an instance
  never inherits another's choice. The old global `survival` key in the
  launcher's config is ignored; an instance that had it on needs the box
  ticked once. (`settings.survival` is a retired recipe key some old
  recipes still carry, so the new key has another name.)
- **Look:** instance boxes have a yellow border and a yellow Play button in
  both looks (`theme::yellow`); folder and file paths are white
  (`theme::path`) so they stand apart from the green text.

## 2026-11-18 — SIZE-VELO: JPHL Velociraptor size is correct
- **Report:** the JPHL Velociraptor spawned too large; the suspected cause
  was the interim mapping of 28 (Titan) and 29 (Micro).
- **Finding:** not related. JPHL uses neither number (its Velociraptor is
  AI/clone 16, Titanoceratops 16, Microceratus 5), and spawn size does not
  depend on the AI: `(Scale0 + rRand(ScaleA)) / 1000` (MEE
  `Characters.cpp`, our `dino/character.rs`), with `Scale0` defaulting to
  800 (`InitGameInfo`). The JPHL block (`scaleA = 400`, no `scale0`) spawns
  at 0.8-1.2 in both engines. Its `raptor.car` is shorter than the stock
  `VELO2.CAR` (about 100 vs 153 units), which the `jphl` recipe also
  includes, so a large raptor there is likely the stock one.
- **Upstream 28/29, corrected:** MEE 1.2 does call `AnimateTitan` (dead:
  `AnimateIcthDead`); only the modernized fork comments it out. Micro is
  commented out in both. The interim mapping (Ceratosaurus, Velociraptor)
  stays; no `_RES.TXT` we have uses either number.
- Checked: the reported size looked correct in a playtest after the
  2026-11-17 changes.

## Survival routes round objects only while the spawn box stays reachable

Since 2026-11-16 the survival fence marks cells under trees and rocks as
solid so wave routes go round them. On AREA5 (Mount Ravan) the forested
ravine is walled off that way: 985 of the fence's 2795 cells are solid, the
hunter reaches 745 cells instead of 2088, none in the spawn box, and every
spawn spot was refused as unreachable. The message "Survival spawn blocked;
retrying" repeated forever, on PC and Android alike.

`start_survival` now keeps the object-aware fence only if the spawn box is
still reachable from the hunter (`Arena::reached_from`, the check
`Arena::fits` uses). Otherwise it routes by terrain alone, as before
2026-11-16, and logs a warning. Wave animals with no route head straight for
the hunter (`Flow::lure` returns nothing). `spawn_in_box` also logs the
counts of spots refused (water, fence, unreachable, height, collision) when
it places nothing. Regression test:
`survival_wave_spawns_on_every_original_map` (needs `C2_ORIGINAL_HUNTDAT`).

## Advanced DHC OS UI: borderless panels, hologram stand, sliding stages

- Panels (carousel, record, survey, bottom bar, equipment) have no outline
  and share one fill, so the stages read as one surface. The dark box behind
  a 3D model is gone; the model turns on the panel itself. The carousel
  heading shows only the count, and the centred item has no frame (the stand
  below it brightens once the carousel rests on it).
- Each dinosaur and gun stands on a hologram stand (`prep_stand.rs`): a
  scanline disc, two rims, light shafts and a ring that swells and fades. Maps
  have none (a relief is not a figure). Drawn as rectangles, under the model.
- Stage changes slide (spec §9): `Prep` keeps a continuous stage position
  (`stage_offset`, eased like the carousels). The loadout record stays; the
  carousel content slides left as the next comes in from the right; the survey
  goes up and fades, then the next comes down (each only shows in the half of
  the slide nearest its own stage); the equipment list rises from below. Text is
  cut at its panel's edge per glyph, 3D models by the carousel's clip. The
  armoury's models go dark and are dropped as the equipment list rises over
  them (3D is drawn after the sprites).
- Screenshot scripts take `wait:MS` to let time pass, for mid-slide frames.

## Shared keys for same-named items (`c2_mods::item_keys`)

The balance editor numbers duplicate names ("Revolver", "Revolver #2") but
`weapon_rules::push` matched the raw `_RES.TXT` name and required exactly one
hit, so any numbered restriction failed the recipe merge. Both now resolve
through `item_keys::resolve`: the Nth entry of a shared name is `Name #N`
(`_RES.TXT` order), and a generated number skips any `Name #k` that already
exists as a raw name. A restriction affects exactly one weapon. Keys of
uniquely named items are unchanged, so existing recipes load as before.

## 2026-11-18 — Multi ammo's Half / Full tranq question in the terminal's style
- Opened from the DHC OS terminal, the question is drawn in the terminal's
  phosphor panel and buttons (`draw_term_tranq_ask`); the classic hunt menu
  keeps its own panel. Same keys (H / F, 1 / 2, Esc), same stored answer.

## 2026-11-18 — Disk growth: developer caches and player storage are handled separately
- Developers: build output is the large consumer (`pc-ver/target` is hundreds of GiB over time).
  Dev builds use `debug = "line-tables-only"`, and `cargo sweep --time 14` is the documented
  cleanup (`docs/DEVELOPMENT.md`, Build artifacts and disk use). The launcher does not manage Cargo caches.
- Players: the launcher can leave data behind. `publish.rs` renames the previous install to a
  `previous` backup and deletes it after a successful swap; on a failed swap or failed cleanup the
  backup and the transaction folder stay ("retained for inspection on restart") and nothing removes
  them later. `windows.rs` leaves `.c2rs-*-old-*` the same way after a failed run. Instances and builds
  live in launcher-owned folders and show no size. Leftover frequency is unmeasured; the code paths
  suggest it is rare (failed or interrupted updates).
- Planned launcher work (in `TODO.md`): a storage view with per-instance and per-build sizes, and a
  "Clean up leftovers" action limited to the known backup patterns, confirmed first. The existing rule
  in `publish.rs` stays: the launcher never deletes a user-selected game folder.
- Implemented: Settings → Storage (`c2-launcher/src/storage.rs`, `app/storage.rs`). Removal accepts only
  real (non-symlink) directories named `.c2rs-install-*` or `.c2rs-{Windows,Android}[-old]-<digits>`, and
  re-checks the name at removal time. The scan runs on a thread. Per-instance size is shown as the
  configured build output folders; build outputs shared by several instances are not split.

- **Predation: Custom priority (PRED-CUSTOM, 2026-11-20).** `[settings.predation] priority = "custom"` makes
  the priority per animal: `[[settings.predation.animals]] prefers_hunter = true` acts as `hunter`
  (no hunting or scavenging while after the player), an untagged animal as `prey` (hunts what it senses,
  and goes back to the player when nothing is near). `_PREDATION.TXT` gains `priority custom` and
  `prefers_hunter <name>`; older readers read `custom` as `hunter` and skip the new key. It is a preference:
  a tagged carnivore whose straight line to the player is blocked (`check_place_collision`, 64-unit steps,
  at most 48 samples) is not held by him and hunts near prey. Prey out of reach is not checked, as under `prey`.
  Launcher: a third "Carnivores go for" option and a "Priority target: hunter" column in the Animals grid.

## 2026-11-19 — Wii U: the old flat `carnivores-probe` install is retired

The per-title `.wuhb` installs replace the flat `wiiu/apps/carnivores-probe/` layout. Validated in play:
frame time averages 16-18 ms on vanilla and stays near 22 ms at worst on the heavier modded instances.
Saves and trophies from the flat install are not migrated (start fresh); an archived copy of the original
flat files is kept outside the repository. The `--rpx` build still reads `wiiu/apps/carnivores-probe/`
by design, and that path in the README remains correct.

## 2026-11-20 — Survival starting budget floor; a failed Wii U load returns to the title

**Survival starting budget floor.** A configured survival starting budget (the PC option, the pack's
`survival_start`, or a recipe's `lock survival_budget`) is never below the automatic budget, max(10,
2 × cheapest eligible price); a lower value is raised to it (`SurvivalOptions::initial_budget`, shared by
PC, 3DS and Wii U). The automatic budget is the minimum, so the first wave always has an animal it can
afford. Higher values still apply. This replaces the earlier rule that a configured budget too small for any
animal stops the survival with an error: a Wii U install whose recipe locked 50 points against a Classic
roster whose cheapest attacker costs 150 offered Survival and then failed to load (-24). A survival with no
eligible animal at all still reports an error.

**A failed Wii U hunt load returns to the title.** `c2_hunt_load` puts the reason and the status code on the
title's notice ("The hunt could not start: ... (-24)"; `hunt_setup::load_error_text`), and `run_session`
releases the graphics and the SD client and returns `HUNT_MAIN_MENU`, so the menu comes back with the
hunter's picks. Before, the app stopped on a console screen until HOME. The `end_load:` and `hunt init:`
checkpoints keep their order; a HOME exit during the load is handled as before.


## 2026-11-20 — Android ground vertex cost: measured, parked (ANDROID-TERRAIN)

The 2026-11-06 Android performance entry left the ground's vertex work open (six unshared vertices per
cell; options: a smaller full-detail radius on Android, or shared vertices with the per-cell texture and
rotation moved to the fragment shader). It is parked: the Retroid Pocket 5 now holds 60 fps a little above
medium render distance, and only the highest settings fall below it, which is acceptable for that hardware.

**Measuring tool.** `c2-pc area <AREA.MAP> --bench FRAMES [--size WxH]` (also `hunt`; `src/bench.rs`)
renders the scene offscreen, waits for each frame, and prints and logs the median, mean and best frame
time with the ground drawn and with it skipped (`render::terrain::GroundProbe`, a switch only the bench
sets). A tiny `--size` (for example `64x36`) leaves the vertex work and removes most of the pixel work, so
the two sizes separate the ground's vertex and fragment shares. On Android it runs from `files/args.txt`
and writes to `c2rs.log`.

**Desktop result.** On a desktop GPU the ground is a small share of the frame: at 128 cells, about
0.04 ms of a 0.19 ms frame at 1280x720 and 0.01 ms at 64x36; full detail out to 1024 cells adds about
0.03 ms. Desktop numbers do not carry over to a tiled phone GPU, where the vertex shader runs in both the
binning and the rendering passes, so any later work starts with the bench on the device.

**If it is reopened.** Prefer precomputing each visible chunk's 17x17 shared vertices (height, light with
cloud shadow, zone fog) in a compute pass and having `vs_ground` read them: it cuts the full per-vertex work
about 5x, keeps the six-vertex draw, the `fmReverse` triangulation and the fragment shader unchanged, and
leaves VR's `vs_ground` alone. An indexed shared-vertex mesh needs a per-chunk index buffer (triangulation
varies per cell) and per-pixel cell lookups with explicit texture gradients, a larger change. A smaller
Android detail radius is the cheapest knob but would coarsen ground inside the original's view range.


## 2026-11-20 — Creature behavior: archetypes, senses, friends and foes (BEHAVIOR phase 1)

Phase 1 of Advanced Dinosaur Behavior and AI (`docs/BEHAVIOR.md`) is implemented on PC and Android.

- **One section, two switches.** `[settings.behavior] enabled` turns creature behavior on;
  `[settings.behavior.awareness] enabled` keeps switching awareness alone, so recipes written for
  awareness load unchanged. The file gains `behavior 1`; awareness-only files are written exactly as
  before. Per-animal values of both parts share `[[settings.behavior.animals]]`; the older
  `[[settings.behavior.awareness.animals]]` rows still load (a serde `from` conversion) and are saved in
  the shared list.
- **Archetypes are data in `c2_formats::behavior::archetype`**, not in `c2-core`, because the launcher
  (which does not link the core) shows them and the guess. An archetype is only a capability set; it
  never changes diet or AI. Capabilities with an engine today: `investigate` and `search` (awareness),
  `scavenge` and `defend` (predation's tags). The other names in the design parse, round-trip and warn
  "not implemented yet" in validation, so recipes written for later phases keep loading.
- **Resolution.** Explicit switch, then a predation tag (`scavenger`, `defensive`; tags can only say
  yes), then the archetype, then the original behavior. `apex` follows the design table literally: no
  retreat and no lost-target search, so an apex T-Rex with awareness calms where it lost the hunter.
- **Senses** divide the original's detection values by the multiplier (percent in the file, float in the
  recipe) and treat anything past a range cap as unsensed; hearing scales and caps `MakeNoise`'s reach.
  The original's `kr > 3` cut-off and the clamp of an alarming value to `kr` stay, so a keener sense
  never reaches beyond the original's maximum range and below the alarm threshold the value is the
  original's. The same factors apply to predation's animal-to-animal check. With the part off or an
  animal unset, every factor is exactly 1 and every cap infinite (the vanilla tests compare values).
- **Friends and foes fold into predation's relation table** (`Rules::with_behavior`). A friend is
  ignored; a foe is hunted by a carnivore, charged by a defensive herbivore, and fled from by other
  herbivores (new `Rel::Flees`; the scan treats it like being hunted). One-sided, as the design says.
  An animal cannot be its own foe. Lists or archetype scavengers alone turn predation's run on with no
  food chain (`Predation` absent: only the lists apply), so listing one foe does not switch on the whole
  chain. Friends herding, sharing alarms and fleeing together wait for phase 2.
- **The food-chain rule moved to `c2_formats::predation::relation`** so the engine and the recipe check
  share it. Validation reports friends one of which hunts the other on the chain, using the game's AI
  numbers and prices (`Names::animal_facts`); a friend-and-foe pair is treated as a friend.
- **Auto mode's guess** (`Archetype::guess`, from the AI number and a predation herbivore tag) is shown
  beside each animal in the launcher with a "use it" button. The engine never applies it in phase 1. It
  never guesses a predator for a herbivore AI or tag.
- **Unknown lines** in `_BEHAVIOR.TXT` are skipped as before; `Behavior::parse_report` lists them and
  the PC logs them at hunt start.
- **Not done:** the 3DS, Wii U and VR (validation warns); price- and size-based guesses (phase 6).

## 2026-11-20 — Herds, juveniles, circle defense and coordinated pursuit (BEHAVIOR phase 2)

Phase 2 of Advanced Dinosaur Behavior and AI (`docs/BEHAVIOR.md`, "Phase 2 as implemented") is
implemented on PC and Android in `c2_core::dino::herding`. It also unblocks the Field Guide's herding
line (spec §13.2, ADV-FIELD).

- **Membership comes from the friend list.** The design draft had both `herd.with` and `friends`, and
  its Relationships section already says friends herd together. Keeping one list avoids two places that
  must agree: cross-species herds need a mutual friend listing and `herd` on both species. One-sided
  listings share alarms only, which keeps "a listing applies only to the side that lists it".
- **Flat keys instead of the `herd` table.** `juveniles = [...]` and `juvenile_scale = N` per animal
  (file: `juvenile <name>`, `juvenile_scale N`, 10 to 99 percent of the largest size); circle defense is
  the existing `circle` capability, not a `defense = "circle"` key. Phase 1's recipes load unchanged.
- **No placement change.** Herds form as herd-kin animals come within 16 cells; a lone member walks to
  the nearest kin within 48 cells. Placing herd members together at spawn would change the original's
  placement draws, a larger deviation than steering wander targets.
- **Steered, not replaced.** As with predation and awareness, herding sets wander targets, alarms and
  predation goals; no AI function changed. Followers' targets are pulled near the leader's at the
  300 ms think, on a rotating offset so a follower that reaches its point gets a new one rather than
  oscillating against the AI's own retarget.
- **Shared alarms are passed on once.** Only an alarm an animal sensed itself is shared; otherwise two
  herdmates re-alarm each other indefinitely as each calms (found in review; regression test
  `a_shared_alarm_is_not_passed_back`).
- **Circle defense walks.** The original herbivores have no guard clip and no hold state: a calm one
  that reaches its target picks a new random one, and an alarmed one always runs. Ring members are
  therefore held calm and walked round the ring on a waypoint ahead of them (beyond the AI's 456-unit
  retarget distance). The ring breaks at 11 cells, outside the 4-cell distance at which the original's
  herbivores bolt from the hunter on their own, so the AI never fights the hold.
- **Coordinated pursuit** exempts packmates from predation's one-predator-per-prey contest
  (`Predators::set_allies`) and aims each at a point turned off the straight line until 4 cells out.
  A carnivore takes up a herdmate's attack on the hunter only with `coordinate`.
- **Field Guide:** `Behavior::herd_of` (format level, since the PC menus read files, not a hunt) mirrors
  the engine's kin rule apart from the herbivore-only rule for juveniles. Names the hunter has not
  identified are masked as `???` (FG-SECRETS). The "accepts the hunter when quiet" half waits for the
  hunter relationship (phase 5).
- **Not done:** the 3DS, Wii U and VR (validation warns, as for phase 1).

## 2026-11-20 — Map editor: spawn locks per zone, fixed start and exit, mission map

The map editor edits more than shapes now; each addition keeps its data in the recipe and its file in
`_WORLD.TXT`.

- **Zone spawn locks reuse the ecosystem rule.** Selecting a zone shows the same rule the Spawn ecosystem
  panel edits (`ZoneRule`: no spawn, cap, containment, allow list, weights), not a second store. Setting a
  rule that does something turns the ecosystem and the world section on; it is never half-enabled.
- **A map offers only the animals it allows.** `map_group::animals_on` leaves out animals exclusive to a
  World whose maps do not include the area, so a zone's allow list, the ecosystem panel and a mission's
  animals cannot contradict the Worlds. It sees only what the recipe lists (`maps`, `animals`); a group's
  `game` and `game_animals` are resolved at build time and are not applied in the editors.
- **Fixed start and exit are per-area rules**, `[[settings.world.areas]]` (`fixed_start = "<start id>"`,
  `fixed_exit = true`), written as `fixed_start <id>` and a bare `fixed_exit` after the `area` line. They
  serve community maps built as courses. A start that is not drawn, or `fixed_exit` without an extraction
  point, is left out of the file and warned about; deleting the point in the editor frees the rule.
  Hunts do not read them yet (no engine loader, as for starts and extractions generally).
- **The mission map is a second view of the same points.** A mission still names its entries and exits by
  id; the map picks them by click and can add a start or extraction point (which then also exists on the
  map editor). It has its own picture slot; one picture is read at a time so an arriving picture has one
  owner, and pictures are shown each frame whether or not their section is open.


## 2026-11-23 — Island lists tell same-named items apart

The recipe keys items that share a name by occurrence (`Rifle`, `Rifle #2`; see `item_keys`), but the island lists in `_DHC.TXT` were matched by plain name, so `Rifle` allowed both rifles and `Rifle #2` matched nothing. Menus now match entry `i` of its list by its unique key (`Island::allows_*_at`, `c2_core::dhc::island_allows_at`); `item_keys` moved to `c2-formats` (re-exported by `c2-mods`). The PC menus, the Advanced DHC OS UI and the 3DS terminal use it; the Wii U probe still matches by name.

## 2026-11-23 — Candidate detection: repeated slashes, placeholders, missing areas

- **Repeated `/` in `file =` is compared as one.** Windows reads `A//B` as `A/B`, and 95 of Fallen Kings' 174 `file` values use it. The used-model check against the disk list compares `disk_key` (`model_key` with repeated `/` collapsed). IDs, answers and trophy tokens keep the key as written, so existing answers stay valid.
- **Loose models that are not animals are not offered.** `hunters/` models and `blank.car` placeholders are left out of the model-only candidates.
- **A skin that can only spawn on areas the game lacks is not a probable.** Every link of the character sits under `overwrite areaN` with N outside the game's areas (`facts::only_on_missing_areas`). Zero spawn eligibility alone is not used: real animals show 0/21. A character without links is not inert.
- Fallen Kings candidates: 152 → 58 (paths) → 53 (assets): 9 probable, 44 model-only, all models no character references.

## 2026-11-23 — Category menu entries are source-declared identity

A source can name hunt-menu entries after classes ("Large Carnivores") and let animals join one through `overwrite charN { radar = TRUE }` with `callNo = -5`; `c2_formats::mee::menu_slot` already reads this. The registry bound by name only, so those animals were `UnboundSlot` ("could not decide").

- `Char::category` holds the engine's reading for a character with no `menuSlot` or `callNo` of its own. A roaming species whose members all declare the same slot, and where no menu species binds that slot, gets `SpeciesEntry::category` (`PackedSpecies::category`, optional in saved data).
- Identity resolves it as `Selectable { slot }` with no write: the source's own binding is kept. It is identity only. Species stay per animal; a category is not a species, and nothing is grouped by it.
- Existing `[[identity]]` answers are never rewritten. `Resolution::choose` adds a note when an answer departs from a slot the source itself declares ("differs from the game's own"); the answer is still applied.
- Fallen Kings, `recipe preview`: unresolved menu identities 64 → 6 (two Hadrosaurus and two Baryonyx blocks that change per context, two animals no registry source has); 60 selectable, 23 roaming.

## 2026-11-23 — Picker labels and orphaned answers

- **Picker labels** (`manager/picker.rs`): the base game is labelled "base game"; species of one source that share a label are told apart by their default model (`Proceratosaurus (Fallen Kings, tartaurus)`), then by `#n` if still equal. Labels only: IDs and answers are unchanged.
- **Answers for a removed source** (`species/orphans.rs`): "not in the game" notes are collapsed to one per source ("N answers kept for <source>, not in this recipe"); a lone note stays as written. The answers are kept in the recipe.

## 2026-11-23 — Placement cautions (VM-ANSWERS)

`c2_mods::species::cautions` works out, from the last build's review, what to tell the user about a placement. It explains and never forbids, except a repeat.

- **Another source** (target or template from a different source than the skin) and **another animal in the same source** (a variant moved to a species of a different name; sexes of one name are not different): shown with both sides named. Intended mixes stay possible. A model-only skin has no species of its own, so nothing is guessed from its file name.
- **Repeat:** a species that already uses the model (a variant, or a listed model, compared by `disk_key`, so `A//b.car` equals `A/b.car`) blocks a new placement in the Fix window (Apply disabled) and in the Add window (no button). A template (`like`) may use the model.
- **"Do not use"** states that it writes `menuSlot = -2`: never picked, never spawned, and that leaving a skin unanswered is how to decide later.
- **Saved answers** are never changed. `cautions::existing` lists those that would raise a caution under "Answers to check" in the manager.
- **Builds are unchanged.** A saved repeat answer for a model a species already uses no longer finds a model-only candidate since VM-PATHS (the model counts as used), so the build reports "not in the game" for it and ignores it; a variant already in its target is a no-op. No saved recipe fails to build.

## 2026-11-23 — Identity overrides are shown in the preview and the manager

The comparison in `Resolution::choose` (an answer against the slot the source itself declares) is the only one; it now also sets `Resolved::declared`. That reaches `SPECIES.TOML` as `declared` on the variant (optional; older files read as none), the review, a preview warning, and "Answers to check" with menu names. A matching answer sets nothing. The answer is applied as saved and never removed. Preview and manager only read.
- **One warning.** `Resolution::choose` keeps the single comparison and records `declared`, but no longer pushes its own note; the registry (`final_packed`) reports it once, with menu names. A build logs it once, as an info note with the other registry notes.
- **Category names.** A category slot has no species to name it, so `SPECIES.TOML` also keeps `declared_name` (the menu entry's name; optional, additive). The recipe schema is unchanged.

## 2026-11-23 — Eligibility of category animals

`"N/21 picked"` counted a variant's spawn tables with its species' *menu* slot picked, so a category animal (no species slot; its slot declared by `radar` marks) always showed 0/21. `Eligibility::cells` now takes `slot.or(category)`: the same slot `c2_formats::mee::menu_slot` gives it (radar mark, else the lowest `charN` condition). Animals stay separate species with their own links and conditions.

- **Reporting only.** It changes `VariantEntry::eligible`, shown by `c2-pc mod species`; no spawn, identity, ID or recipe changes. `discover` reads only the source, so recipe answers (a roaming override) do not enter it; effective eligibility under answers is not computed anywhere yet.
- **Measured** (`c2-pc mod species`, Fallen Kings Beta 3.35, 111 variants with spawn tables): variants at 0/21 picked 111 → 51; 58 at 21/21, one at 4/21 and one at 2/21 (map-restricted). Creosaurus (two skins): 0/21 → 21/21 picked, 21/21 unpicked as before. Genesis Redux Beta 1.1 (no category): report byte-identical.
- **Limits.** 51 variants still show 0/21 picked: no declared slot, or no live link when picked. The score contexts (`ScoreFacts::picked`) still use the species slot only. Blocks that change per area or `charN` (VM-CONTEXT) are read at top level, so their numbers are for the top-level animal.

## 2026-11-23 — Picked score and report wording for category animals

- `ScoreFacts::picked` and the eligibility cells share one slot (`pick = species slot or category`, `species.rs`). Fallen Kings: `, picked N` score lines 0 → 60; Creosaurus now reads `score 80 (unpicked 80, picked 80)`. Genesis Redux Beta 1.1: the 50 variants with a pick context are identical. Display only: `scores.rs` still rescales from the source's base score and the game reads its own tables.
- The report now says "source spawn tables" and gives a picked count only where a slot picks the species ("with menu slot N picked"); otherwise "(no menu slot picks it)". 51 of 111 Fallen Kings variants have no pick context.
- The earlier split of those 51 was wrong in prose (the two Baryonyx were counted twice). Exclusive by character index: 9 charN-conditioned (#17, #18, #38, #45, #46, #48, #96, #98, #106), 17 ambient/aquatic, 5 inert huntables, 20 huntable roamers live without a pick (details in SPECIES-VARIANTS §8.27).
- Follow-ups recorded, not implemented: VM-CATEGORY-GROUPING, VM-CATEGORY-DOWNSTREAM, VM-CATEGORY-WILD (TODO.md).


## 2026-11-23 — Variant manager review states and grouping

Presentation only; no registry, recipe or identity change, no answer rewritten.
- **States.** A model no entry uses is optional (source-faithful to leave) and is listed apart, uncounted by the "!" and the tree's review flag; probable skins, taken-out skins, own entries without a template and lost IDs still need a decision. An `unused` answer is a user exclusion: not listed, only counted.
- **One cause, one row.** `dedupe_models` folds a model-only candidate into a probable skin that names the same file (same source, case and `/` collapsed); `groups` puts candidates for one species, a source's unused models and skins moved into one species under one line. Grouping never answers for its members, and suggestions stay advisory (no filename, rig or `tropgroup` association is applied).
- **Not done.** The deferred/unresolved answer needs a recipe schema change and waits for approval (proposal in TODO.md).


## 2026-11-23 — Category identity in combined builds (VM-CATEGORY-MERGE)

- **Root cause.** `PackedSpecies::category` holds the slot the source's `radar` marks declare, in the source's numbering. `identity::resolve` compared it with the combined block's slot (`today_of`). The standalone combine renumbers `charN` (`standalone.rs`, `Moves`), so every category animal of a combined source read "bound to none" (Fallen Kings after the base game: 66 unresolved, 60 of them false). Reporting only: unresolved keeps today's identity and nothing was written.
- **Fix, in the registry's resolution, not in the combine.** `identity::category_slots` maps each source category slot to the combined slot its own members read today (their marks, renumbered by the combine). Per source, so overlapping source slots, reordered sources and removed menu entries translate independently. No fixed offset. See "Safeguards" below for the rules a mapping must meet; the registry, `SpeciesId`/`VariantId`, the recipe schema, spawning and eligibility are unchanged. Eligibility and `ScoreFacts::picked` describe the source as authored and keep its own numbering.
- **Measured** (`c2-pc recipe preview`, throwaway recipes in a scratch directory, game and mod files and saved recipes hashed before and after: unchanged): Fallen Kings alone 6 unresolved; base + Fallen Kings 66 → 6; base + Fallen Kings + Genesis Redux 2.0, either order, 6 (Genesis' 21 Troodon/Stegosaurus-type changes as before). The six are the same in each: two Hadrosaurus and two Baryonyx blocks that change per context, and two animals no registry source has.
- **Tests** (`species/identity/tests.rs`, `category_a`–`category_f`, synthetic): standalone baseline; base + category mod; two category mods with overlapping source slots and a removed menu entry, reordered; override reporting against the combined slot (`declared`); Genesis beside a category mod; inputs untouched. B–E fail on the previous code.
- **Limits.** Per-variant bindings (VM-CATEGORY-GROUPING) and context animals (VM-CONTEXT) are not addressed.

### Safeguards (adversarial review follow-up)

- **Unanimity, not majority.** A source slot is mapped only when every variant of every category species declaring it reads the same combined slot. One disagreeing member (or one that reads no slot) leaves the whole slot unmapped, so a tie or a single wrong block never decides.
- **One destination.** If two source slots of a source read the same combined slot, neither is mapped (checked before the name test).
- **Same menu name.** The combined menu entry at the destination must have the source's own name for the slot (`Registry::unbound_menu`, compared as `variants::canonical`). The combine keeps menu names (`standalone/game.rs` `add_menu` copies the block), changing one only when it equals a character name already in the game (`renames`); then the check fails and the slot stays unresolved, never guessed. Source names inside one source are unique (`discover` rejects duplicates), so name equality cannot pair two entries of one source.
- **Unmapped means unresolved** (`UnboundSlot`, today's identity kept, nothing written).
- **Tests added.** `species/identity/tests.rs`, `category_safeguard_*`: disagreement, 2-2 tie, 3-1 split, duplicate destination, renamed/short/spaced menu names, placement into a category species takes the merged slot (and keeps its own identity when the target is unresolved), source registry unchanged when combined. `tests/category_combine.rs`: the real `standalone::build` combine of two category games beside a base, in both orders, with overlapping source slots; every animal keeps its class, nothing is written, none unresolved.
- **Measured again** (same throwaway recipes; game, mod and recipe files hashed before and after: unchanged): Fallen Kings alone, base + Fallen Kings, and base + Fallen Kings + Genesis in both orders each give the same six unresolved (two Hadrosaurus, two Baryonyx, Juravenator and Thalassocnus with no registry source); no newly unresolved identity.
- **Not touched:** `radar = FALSE` handling, out-of-range `charN`, VM-CONTEXT.
- **Remaining limit.** Eligibility/picked reporting needs no change: the registry is read from each source alone. The new test checks that equality, not a combined-game simulation.

## 2026-11-23 — Packed variants follow the combiner's own indices (VM-PACK-INDEX, D57)

- **Defect.** `packed::pack` placed a variant by searching the combined `_RES.TXT` for the first unclaimed block with its model whose name starts with its own, visiting variants in registry species order. Same-name, same-model twins (an ambient and a huntable of one model) were handed each other's blocks: in a base + Fallen Kings build Juravenator #1/#6 and Thalassocnus #50/#51 were packed onto each other's block (`SPECIES.TOML` indices 16/21 and 65/66 swapped). `check` copied the block's name and file into the variant, so it could not see it. Recorded kills, trophy tokens and identity followed the wrong animal; #6 and #51 reported no registry source.
- **Fix.** Provenance, not a better search. `standalone::Placed::indices` holds (source `characters` index, combined index) for each character the combine places (`standalone/game.rs` `add_res`; `to_dialect` returns each written block's own index, since it drops nameless and unmatched blocks). `prepare_build` stores it on `Registry::combined`; `species_cli::packed_for` follows it through the add-on merge to the written game (`addon::follow`) and packs with `Mapping::Combined`. The block there must have the variant's model (under the source's prefix) and, for a dialect source, its top-level AI; a mismatch or a block already claimed leaves the variant out with a note. Names are not compared (a recipe may rename).
- **Single source and the base.** `Mapping::Prefix` now walks variants in source-character order, from after the last block taken, requires the model and AI, and prefers a name match; twins keep their own blocks without provenance (review path, base).
- **Validation.** `packed::check_sources` (used by `write_packed` and the preview) adds, from each source's own registry: the source character, model and AI of every non-add-on variant, and that no combined character is two variants'. Add-on sources are placed by the merge, which may change their blocks, and keep the plain check.
- **Compatibility.** `SpeciesId`/`VariantId` unchanged (they come from the registry); `SPECIES.TOML` fields and `VERSION` unchanged, recipes, source assets, answers and spawning unchanged; no stored record or trophy is reinterpreted (development data filed under the ambient's ID stays as written). The combined `_RES.TXT` of a Fallen Kings build is byte-identical to before.
- **Measured** (`c2-pc recipe preview`, base + Fallen Kings, throwaway recipe, every variant compared with the source's own `_RES.TXT` by source index: model under the prefix and AI): 4 of 111 variants moved, 0 mismatches after (4 before). Juravenator #1 21→16, #6 16→21; Thalassocnus #50 66→65, #51 65→66. Base + Fallen Kings + Genesis Redux 2.0, either order: Fallen Kings 0 mismatches, Genesis 0; Genesis alone byte-identical. Unresolved identities fall from six to four: Hadrosaurus ×2 and Baryonyx ×2 (blocks that change per context, VM-CONTEXT).
- **Tests.** `species/mapping_tests.rs` (twins in source order; two combined sources with identical names and models in reversed order; wrong block left out; swapped index flagged by `check_sources` and not by `check`; a combined character claimed twice; IDs unchanged), `tests/combine_provenance.rs` (the real combine), `standalone/dialect.rs` `origin_tests`.
- **Not touched.** Context animals, radar, recipe schema, the Variant manager's presentation, existing saved answers.

## 2026-11-24 — Provenance hardening, P0.1 (VM-PACK-INDEX follow-up, D58)

- **Gaps closed.** (1) `check_sources` proved identity only by model and AI, so a swap of two same-name, same-model, same-AI twins (Fallen Kings' Creosaurus) passed it. It now also requires a source's characters to keep their order in the combined game: source character `a < b` must sit at combined `at(a) < at(b)`; skipped characters are gaps. Add-on (merge-placed) sources are exempt, since a replacement keeps the replaced character's place. (2) The base used `Mapping::Prefix(None)` and could take a same-model, same-AI twin by search. It is now mapped by its own indices: the combiner's `Built::base.indices` when standalones are combined (set on the base registry in `mods_cli`), else `packed::base_indices` (source `c` is combined `c`; add-ons replace in place, standalones follow), carried to the written game by `addon::follow`. `Mapping::Combined` checks the add-on claim first, so a base character an add-on replaced is left out as "already another's", never reported as a wrong block. (3) A source with no registry among those given, or two registries with one ID, was skipped silently; it is now listed in `Check::unverified` and logged as a warning (the preview adds it to its warnings). Not a failure: every build path packs from the registries it passes, no caller gates on `mismatches`, and the preview only counts them as a problem. (4) `standalone/game.rs` (`origin.get(at).unwrap_or(at)`) and `dialect.rs` (`named.get(k).unwrap_or(k)`) gave a character its own position for its source's when provenance was short. `Game` is now refused (`ModError::Standalone`) unless `origin` has one entry per character, `to_dialect` asserts the same invariant, and both index directly. A source with no combiner provenance other than the base is packed by prefix and order with a note.
- **Not changed.** Add-on merge semantics, `VERSION`, ID formats, spawning, the combined `_RES.TXT`.
- **Measured** (`c2-pc recipe preview`, base + Modder's Edition overlay): Fallen Kings alone, Genesis Redux 2.0 alone, both orders: 0 mismatches, nothing unverified; `_RES.TXT` and `SPECIES.TOML` byte-identical to the build before P0.1; against the build before P0, the only index/name differences are Juravenator #1/#6 and Thalassocnus #50/#51 (`category` lines in that diff come from other commits). Source order holds for every source (base 15, Fallen Kings 111, Genesis 122 variants).
- **Found, not fixed.** (a) An add-on whose `_RES.TXT` is a whole copy of the base, laid over a combined build, replaces the combined game's characters by position (synthetic test; real-data not yet checked): provenance leaves the overwritten animal out instead of mismapping it. (b) #78 Basilophosaurus is missing from combined games' registry (top-level AI 0, huntable in some map contexts); see TODO.
- **Tests.** `species/mapping_tests.rs` (identical twins swapped fail the order only; replaced base character), `tests/provenance_pipeline.rs` (the real combine: twins in both standalone orders, base twins, skipped stray, missing registry, add-ons replacing and appending, two add-ons on one character, a whole-copy add-on).

## 2026-11-24 — Record guard for context animals, P4 (VM-CONTEXT A1, D59)

- **Problem.** A character's block can become another animal in a context (a different canonical name, or an ambient that is huntable on one map). The registry named every kill, scan and death message after the block's base animal, so the context animal was filed under the base species, and the Field Guide credited a species the hunter had not met.
- **Rule.** `registry::apply` withholds a character's registry `record_as` when the hunt's resolved animal differs from the block's base: another canonical name (case and quotes ignored), or another broad AI class (1–9 and 30–34 wild, 10–29 huntable). A different AI number in the same class, and a model-only change, are not a context change. The record then names the resolved animal (`Species::record_guarded`, `Hunt::record_name`), with no skin. Trophy token and `trophy_id`, skin groups and selection, scores, extraction, AI and spawning are untouched, so the host's trophies stay rollback-safe. No contextual species IDs.
- **Data.** The base (`name`, `ai` of the block's top-level keys) is read from the written game's `_RES.TXT` by one function, `Registry::set_bases` (`c2-formats`), after the combine, add-on merges and recipe transformations and ignoring conditional blocks. The PC game runs it at hunt load (`species_play::cooked_registry`); `c2-cook` runs it when it cooks `_SPECIES.TXT`, which gains two optional trailing `char` fields (`<base name> <base ai>`). No `SPECIES.TOML` field is added (`PackedVariant.ai` was removed before release); `VERSION` unchanged. No `_RES.TXT` beside the pack, or a character with no block or no name there, means no base and no guard.
- **Shared core.** The guard is in `c2-core`, so PC, 3DS and Wii U get it from the cooked registry they already read. The 3DS app (`cargo 3ds build --release -p c2-3ds`, with devkitARM on `PATH`) and the Wii U probe's Rust library build with it; the Wii U C link (Docker devkitPPC image) was not run.
- **Tests.** `dino::registry` (name change, ambient→huntable, name-only change, same class different AI number, case/quotes, no base, name-only base), `game::tests::hunt_record` (record, scan and killer under the resolved name; the base species is not found in the Field Guide; an unguarded registry animal still records under the registry name), `species_reg` (`char` line with and without a base).
- **Not done.** Context animals with their own records and Field Guide files (P6); #78 Basilophosaurus (VM-BASILO-78) and ADDON-FULLRES remain separate.
- **Validation pass (same day).** The base is each block's top-level identity in the written `_RES.TXT` at the character's own index (`species_guard_tests`: a combine in which the standalone's Raptor is renamed; no context guards nothing, so a rename is no context change; on area 1 the base Raptor, renamed and reclassed by its own `overwrite`, is guarded and the standalone's model-only context is not; an add-on that renames the host's block moves the base with it at the same index; no `_RES.TXT` gives no base and no guard).
- **Compatibility, measured** (the previous commit's readers built from `git archive HEAD`, fed files from the new code): a `SPECIES.TOML` written by the new code (the combine fixture, and the repository's hand-made file) reads in the older `Packed::parse`; the new reader reads older files unchanged and writes them back without any new key. A newly cooked `_SPECIES.TXT` reads in the older reader (extra `char` fields ignored); an older `_SPECIES.TXT` without them reads in the new reader and guards nothing. The first revision of P4 stored the AI in `SPECIES.TOML` and was rejected by the older reader (`unknown field 'ai'`); that is why the base moved to `_RES.TXT`.
- **Routes.** PC and console cook share `Registry::set_bases` and the fixture `c2-pc/src/species_play/fixture_{species.toml,res.txt}`; the PC test and `c2-cook`'s `the_cooked_registry_carries_the_written_games_base_identity` expect the same four bases.
- **More tests.** A guarded kill's trophy keeps the host's token and registry mark; `remap_trophies` (PC) finds it on the loaded species and `remap_room` (consoles) follows the animal to a moved index, never hiding it; the guard changes nothing but `record_as`/`record_guarded` (debug-compared with and without a base, skin group included); a model-only change keeps its registry name; the Field Guide credits the context animal only.
- **Limits.** The base is read from the pack's `_RES.TXT` when the hunt loads; a pack whose `_RES.TXT` was edited after the build without regenerating `SPECIES.TOML` is already refused by `check`. The guard needs both halves (name, then AI class) only when the `_RES.TXT` gives them. Context animals still get no records or Field Guide files of their own (P6).

## 2026-11-24 — Authored radar presentation, P1 (RADAR-AUTHORED, D60)

- **Original behaviour** (`source/mee-upstream-src` `Resources.cpp:3855-3927`, `RenderSoft.cpp:3187-3205`): `radar` is radar visibility only. A character is drawn when its resolved `radar` is `TRUE` (or a tracker hit), in `radR/G/B` (a missing channel is 0), as a "?" (`DrawBoxMystery`) when `Mystery = TRUE`; a tracker's colour replaces the character's. Picking applies the `charN` blocks and nothing else. The original has no green "picked" or blue "huntable" dot; those are this rewrite's.
- **Data flow.** `Tables::read` resolves the `overwrite` blocks for the hunt's map, time and picks, and `mee::tuning` reads the resolved block into `Tuning`: `radar: Option<bool>` (missing and `FALSE` stay distinct), new `radar_rgb: Option<[u8;3]>` and `mystery`. Fallen Kings' marks sit inside `overwrite areaN` blocks (Prognathodon area 4, Mother Tartaurus area 7) and `overwrite charN` blocks (Callovosaurus `char5`: `radar = FALSE` next to a green colour), so the flag depends on the hunt.
- **Defect fixed.** `spawn_picked_anywhere` appended `radar = TRUE` to every picked animal's block; the last entry wins, so an authored `FALSE` was overwritten and the flag no longer reflected the data. It had no effect on drawing (`is_target` returns on `menuSlot` first), so the push is removed. Picking now never writes `radar`.
- **One classifier.** `c2_core::game::radar` (`classify`, `Hunt::radar_dot`, `MYSTERY_PIXELS`) is used by the PC map, the 3DS bottom screen, and the Wii U overlay map and radar blips; none reads the flags itself. Precedence, first match wins: tracker hit (tracker colour, no "?", as before); picked animal (green, or the author's colour and "?" when `radar = TRUE` with a colour); authored `radar = TRUE` (its colour, "?" with `Mystery`; shown for aquatic and ambient kinds too); unmarked huntable (blue); swimmer with the water setting (cyan). `radar = TRUE` without any `radR/G/B` uses the kind's colour (the original would draw black).
- **Behaviour changes** (parity with the original): authored marks on unpicked animals show their colour instead of blue; Fallen Kings' aquatic bosses (Proteosaurus, Prognathodon) appear; picked animals with an authored colour (Lusotitan blue, Eustreptospondylus orange "?") show it instead of green; "?" is drawn. Unmarked huntables stay blue; original Carnivores 2 data (no radar keys) is unchanged.
- **Open decision, not changed.** An explicit `radar = FALSE` hides the animal in the original (Bilewaters Hornet, Fallen Kings Callovosaurus picked). Here a picked animal stays green and an unpicked huntable blue, as before. `RadarPolicy::authored_false_hides` carries the switch (tested both ways); flipping `RadarPolicy::CURRENT` needs approval because it changes what a pick shows (supersedes the 2026-11-02 rule only if approved). The P2 setting builds on the same classifier.
- **Limits.** The Wii U radar blips are discs blitted by the C side, so a "?" is drawn by the overlay map only; blips carry the authored colour. 3DS and Wii U "?" scale is a code-derived guess pending a hardware look.
- **Compatibility.** No format, save or recipe change; `Tuning` is runtime-only. Packs need no rebuild.
- **Tests.** `game::radar::tests` (boss colour and "?", aquatic without the setting, unmarked huntable, picked and authored pick, explicit `FALSE` vs missing under both policies, tracker over all, glyph), `game::tests::wildlife::the_radar_dot_follows_pick_authored_mark_and_tracker`, `tests/radar_authored.rs` (synthetic map/time/pick resolution, original data without radar keys, and Fallen Kings' real `_RES.TXT` via `C2_FALLEN_KINGS_RES`: Mother Tartaurus area 7 purple without "?", Prognathodon area 4 purple "?", Callovosaurus with slot 5 `FALSE` + green); `mee::tests` adjusted: picking keeps the authored flag. PC and console parity is structural (one function); the front ends only choose pixels.

## 2026-11-24 — Secret dinos on radar, P2 (RADAR-SECRET, D61)

- **Setting.** "Secret dinos on radar", default **on**, on PC (`secret_radar` in `c2rs.cfg`, options row), 3DS (settings tab 2, "Secret radar") and Wii U (settings page). Recipe key `[settings.rules.locks] secret_radar = true|false`, written as `lock secret_radar N` in `_RULES.TXT`, edited in the launcher's Advanced tab ("Secret dinos on radar"; locking starts at off). It reuses the lock pipeline (`Lock::SecretRadar`, `Locks::field`, each platform's `instance_rules` / `lock_of` / `apply_locks`): a locked row is hidden in game, the player's own value is kept in the settings file. There is no separate "authored default": the player's default is on, and a lock fixes either value. Older recipes and rules files lack the key and play as before (on); older builds ignore the line.
- **Behaviour** (`c2_core::game::radar::RadarPolicy`, `HuntOptions::secret_radar`; PC, 3DS and Wii U all go through `Hunt::radar_dot`). On: unmarked huntables blue as before; authored `radar = TRUE` keeps its colour and "?"; a picked animal marked `radar = FALSE` is **blue** (was green in P1) so it reads apart from normal targets. Off: the original's visibility: authored `FALSE` hidden even when picked, unmarked unpicked huntables hidden, picked animals without a flag green, authored `TRUE` unchanged, tracker hits unchanged, water setting unchanged. This closes the open decision of D60 (`RadarPolicy::CURRENT` is gone; approved by the owner).
- **Not touched.** Spawning, AI, eligibility, species identity, scoring, trophies, Field Guide, records, species IDs. A Play Vanilla (classic) session does not force the setting; it keeps the player's or the lock's value.
- **Tests.** `game::radar::tests` (both modes: roamer, authored-`FALSE` pick, authored `TRUE` colour and "?", aquatic with and without the water setting, tracker precedence, default on), `game::tests::wildlife` (`Hunt::radar_dot` through `opts.secret_radar`), `tests/radar_authored.rs` (Fallen Kings Callovosaurus and Bilewaters' huntable Hornet from the real `_RES.TXT`, via `C2_FALLEN_KINGS_RES` / `C2_BILEWATERS_RES`), `c2-formats` `rules` (lock round trip, older file), `c2-mods` `rules` (recipe key to file, absent key, recipe round trip), `c2-pc` `instance_rules` (default on, older settings file, lock overrides and stores the player's own, row mapping). The 3DS and Wii U front ends have no host tests; they compile against the same core and the platform builds were checked.

Follow-up (lock persistence): a lock is applied in memory only, on every
platform, and the settings file keeps the player's own value, so a recipe
without the lock shows it again. PC and 3DS already stored it that way
(`unapply`); the Wii U probe wrote the locked value, for all locks, and now
writes the value its settings file had (`hunt_setup::unlock`; `lock_field`
is the one lock-to-field map `apply_locks` also uses). PC has end-to-end
tests (rules file, settings, lock, `HuntOptions`, radar dot, and locked to
unlocked recipe). The Wii U probe is a `no_std` staticlib whose
`hunt_setup` module depends on the install and the C side, so it has no
host test; extracting the pure mapping would need `HuntChoice` moved out
of it and was not done. That path stays a hardware check.

## 2026-11-25 — Context characters kept in standalone combines (VM-BASILO-78, D62)

- **Defect.** `add_res` (`standalone/game.rs`) carried only characters whose top-level `ai` is non-zero. The filter exists to leave the game's hunter behind (the combined game has its own), but it also dropped any other AI 0 character a condition turns into an animal. Fallen Kings #78 Basilophosaurus (`blank.car`, `ai = 0`, `overwrite area2 area3 time0 time1 { file = ...; ai = 18; ... }`, `overwrite char6 { radar ... }`) was the only case among the local games (every other AI 0 block is the game's hunter, or has no condition setting `ai`). Other classes were not affected: a top-level ambient or huntable block was always carried, whatever its conditions set, so ambient→huntable and huntable→ambient context characters were already kept.
- **Fix.** `standalone::carried`: a character is carried when its `ai` is non-zero, or when it is not the game's hunter (the first AI 0 character) and one of its `overwrite`/`addition` conditions sets a non-zero `ai`. No name or index is special-cased. The block is copied unchanged (conditions, radar keys, spawn entries), renamed on a clash like any other character, its slot and area conditions renumbered by the existing `Moves`, and its source index recorded in the provenance (`Placed::indices`), so P0/P0.1 validation holds.
- **Not a menu entry.** Menu entries come from `_MENU.TXT` (or the game's AI ≥ 10 characters when it has none); `add_menu` is untouched, so a context-only character gets no hunt-menu row and no price line. Registry identity is unchanged: the top-level AI 0 still keeps it out of `discover`, so no `SpeciesId`/`VariantId` is made for it and records stay under the P4 guard. Giving it a registry presence is P6 (contextual species IDs), not done.
- **Real data** (Fallen Kings used alone is not combined, so it does not pass through this code; its 113 source characters include #78 as AI 0 with 4 conditions. Base + the games, `tests/real_context_characters.rs`; SPECIES.TOML from `pack` + `check_sources`):

| Case | Source chars | Placed (before → after) | Left out (after) | Combined chars (before → after) | #78 | Pack notes / mismatches / unverified |
|---|---|---|---|---|---|---|
| base + FK | 113 | 111 → 112 | #0 | 127 → 128 | combined 93, 4 conditions | 0 / 0 / 0 |
| base + Genesis Redux | 67 | 66 (unchanged) | #0 | 82 (unchanged) | no AI 0 context character | 0 / 0 / 0 |
| base + FK + GR | 113 + 67 | FK 112, GR 66 | #0 each | 193 → 194 | combined 93 | 0 / 0 / 0 |
| base + GR + FK | 67 + 113 | GR 66, FK 112 | #0 each | 193 → 194 | combined 159 | 0 / 0 / 0 |

  Diff against the build before the change: `_RES.TXT` is a pure insertion of Basilophosaurus's 96 lines, nothing removed or edited. `SPECIES.TOML` differs only by `index = N` becoming `N + 1` for packed variants placed after the insertion (34 lines in base + FK and in base + GR + FK, 100 in base + FK + GR where Genesis Redux follows; the smallest shifted index is 93, resp. 159). No other character was added; every game's only other left-out block is its hunter. Basilophosaurus carries the combiner's clash suffix ("Basilophosaurus (Carnivores Fallen Kings beta 3.3)"): an existing rename, left as is.
- **Not changed.** AI, scores, radar, mystery, spawn conditions, `SPECIES.TOML` schema, ID formats, the dhc-os recipes. `Ambients::Random` treats a carried AI 0 block as ambient for tying (it is `ai < 10`); its conditions name their areas, so nothing moves, but an unconditional spawn on such a block would not be tied to its game's maps (none exists locally).
- **Also AI 0 and left alone:** `spawn_layer` (`standalone/dialect.rs`) skips AI 0 for games that have a dialect but no spawn tables, so a context character there would get no default spawn group; no local game is affected (FK has tables).
- **Tests.** `tests/context_characters.rs` (the real combine, both orders): AI 0 with a huntable condition carried, ambient with a huntable condition and huntable with an ambient condition kept as authored, hunter and condition-less or AI-preserving AI 0 blocks left out, source order and provenance, slot conditions renumbered (`char0` → the game's combined slot), radar keys intact, no menu entry, plain game unchanged. `tests/real_context_characters.rs` (skips without the local `source/` assets): the table above, `check_sources` mismatches asserted empty. Verified to fail without the fix.
- **ADDON-FULLRES, read-only findings (not fixed).** (1) Mechanism: an add-on is diffed against the *combined* game by name, then by position (`res_merge`), and `add_on_sources` turns a `Modify` into an `Add` only when it has no `was` (name matched) and sits at or past `base_chars`. A renamed block at an unmatched position carries `was: Some(...)`, so it replaces that combined slot. (2) Real data: `Map Ambient Demo 2` (a Modder's Edition add-on with a full 25-character `_RES.TXT`) laid over base + Fallen Kings replaces combined characters #18–#24 (Nesodactylus, Gnathosaurus, Hypsilophodon, Juravenator (FK), Gigantosaurus, Proceratosaurus, Proceratosaurus (FK)) by Pachycephalosaurus, Triceratops, Climatius, Parexus, Pink Parexus, Mosasaurus, Ichthyornis, and appends two. `C2_GIGANTSPINO`, `Classic Trophy Room`, `Tany` change no positions. (3) Provenance does detect it: `pack` notes the overwritten animal and leaves it out (`provenance_pipeline.rs`, last test; `check_sources` has no mismatch). (4) A context character is exposed in the same way when an add-on's character list is long enough to reach its combined index (#78 sits at combined 93 with base + FK; no local add-on has more than 25 characters, so none does). (5) Needs its own task: the merge should key by name (or refuse a positional replace past `base_chars`), as the "different animal" branch already does for same-named blocks. Reproduce: `build` base + FK, `load_mod` of `Map Ambient Demo 2` against the combined folder, `add_on_sources`, compare character names before and after (the probe used for this was not kept).

## ADDON-FULLRES: add-ons are base-relative; a renamed block past the base is appended

- **Root cause.** `res_merge::diff` compares an add-on's `_RES.TXT` with the *combined* game by name, then by position. An add-on made for the base game (Map Ambient Demo 2 carries a full 25-character copy) has blocks that match no combined name at slots the combiner gave to a standalone (base + Fallen Kings: #18–#24). Those became `Modify { was: Some(..) }` and replaced the standalone's characters. `add_on_sources` already turned a name-matched `Modify` at or past `base_chars` into an `Add`, but not a renamed one.
- **Semantics (existing, now explicit).** Add-ons are written against the base game, and the combined game's first `base_chars` characters are the base's, unchanged and in order. So an index below `base_chars` is a base slot and a positional replacement there is intentional (unchanged). An index at or past `base_chars` can never refer to the add-on's own source slot, whether the name matched (renamed `(add-on)`, as before) or not (appended under its own name, new). Source identity needs no new mechanism or recipe field: base-relative indices coincide with combined indices, and provenance is untouched.
- **Not decided by name/count.** Nothing keys on names, models or AI. A full copy's length only matters through `base_chars`. A standalone character can no longer be replaced by an add-on positionally; add-ons that intend to change one must match it by name (the `was: None` path, which appends as a different animal). No local add-on relies on the old behaviour.
- **Context characters.** Fallen Kings #78 (combined 93) is likewise unreachable by an add-on's positional blocks.
- **Real data** (`tests/real_addon_fullres.rs`, skipped without local assets): Map Ambient Demo 2 over base (16 → 25), base + FK (128 → 137), base + GR (82 → 91), base + FK + GR and base + GR + FK (194 → 203). 0 slots at or past `base_chars` changed in any case; 9 characters appended each time (before: 7 replaced and 2 appended in base + FK). Base + FK + GR in both orders behaves identically.
- **Separate, not changed.** Weapons and other sections: `Modify` indexes into the combined game's weapon list. (Corrected by C2: the combine *does* append each standalone's new weapons after the base's, so the same positional overwrite existed for weapons; Map Ambient Demo 2's Speargun replaced Fallen Kings' Camo Pistol. See "C2" below.)
- **Tests.** `provenance_pipeline.rs`: a base-copy add-on keeps both standalone animals and appends its own (provenance placements equal the combine's); `full_copy_add_ons_replace_base_slots_only` (unchanged copy, renamed base slot replaced, renamed standalone slots appended, two standalones).

## ADDON-IDENTITY: distinct add-on blocks stay distinct, restrictions follow indices

- **Findings (C3).** `res_merge::merge` keyed an addition by `+name`, so two additions of one add-on that shared a name (Anachronous's two `Noasaurus`, `Allkaruen`, `Tupandactylus`, ...) landed in one slot with no conflict report (the conflict check ignores a mod's own changes). Over base + Fallen Kings whole-game add-ons lost blocks: Genesis Redux 53 intended, 14 appended; Bilewaters 21/14; Anachronous 46/28; cclassic 37/29; triassic-mee 18/15. `species::addon::replay` repeated the same by-name rule, so provenance agreed with the loss.
- **Findings (C4).** `add_on_sources` collected the *names* of added characters and applied the area tie to every merged block with such a name, restricting the base game's own namesake (Velociraptor, Ceratosaurus in Map Ambient Demo 2). Names also keyed `menu_slots`, `loose_additions` and `SharedName`, so a duplicate name confused those readers.
- **Invariants.**
  1. A source block is identified by its source and position in that add-on's `_RES.TXT`; its name is a label, never a key.
  2. `merge` identifies an addition by `(section, name, n)`, the n-th addition of that name within a mod. Two mods' n-th `Bob` meet (later wins; differing blocks are a conflict, as before); one mod's two `Bob`s never do.
  3. `Merged::placed` records the block index each addition or modification landed at. Provenance (`replay`) reads it, so it cannot differ from the merged game, and nothing is recomputed from names.
  4. Restrictions (`tie`) target `placed` indices of the add-ons' additions, never names.
  5. No character disappears silently: every addition is appended; a same-slot collision between mods is a reported conflict.
- **Names.** Readers still look characters up by name, so `add_on_sources` gives each added character a name unused by the combined game, by the add-on's own replacements of base slots and by its earlier additions: `Name`, else `Name (add-on)`, `Name (add-on 2)`, ... in the add-on's block order. The result depends only on that add-on and the game, not on the other add-ons or load order. The source's name is kept in `ModSource::renamed` (new id, source name) and a build note. No new species or variant id format; `(add-on)` was already the suffix for a same-named block.
- **Not done.** Cross-add-on identity stays by name (two add-ons adding the same `Foo (add-on)` meet and report a conflict). `loose_additions` in `pack.rs` remains name-based; it is safe on this path because add-on names are unique against the game. C1, C2, C5 and P6 are separate.
- **Tests.** `res_merge` (same-named additions of one mod; placement record); `provenance_pipeline::same_named_add_on_blocks_stay_distinct_and_restrictions_follow_indices` (four same-named blocks, unique names, base namesakes untouched, ties on additions only, provenance indices); `real_addon_fullres` (Map Ambient Demo 2 appends 9 under distinct names; Anachronous 46/46, Genesis Redux 53/53, cclassic 37/37, triassic-mee 18/18 over base + Fallen Kings).
- **ADDON-IDENTITY follow-up tests.** `four_hornets_with_different_conditions_all_survive` (four same-named, same-model, same-AI blocks with different conditions: all appended in source order as `Hornet`, `(add-on)`, `(add-on 2)`, `(add-on 3)`; authored `area` lists kept verbatim, an area-less condition and a bare spawn tied once, no repeated area words; base blocks' conditions unchanged; provenance indices consecutive; two add-ons differing on one `Hornet` report a conflict). `real_addon_fullres` now also checks that, for Map Ambient Demo 2, the tie leaves every pre-existing slot's conditions as merged and both Velociraptor and both Ceratosaurus blocks remain. Appending never shifts earlier indices, so `callNo`/`overwrite charN` references and `follow` remappings are unaffected.

### ADDON-IDENTITY validation (real data, base + Fallen Kings unless noted)

`tests/real_addon_identity_probe.rs` (skipped without local assets; `C2_PROBE_REPORT_ONLY=1` prints without asserting, `C2_PROBE_DUMP=<dir>` writes each written `_RES.TXT`). Before (`454f2b5`) / after:

| Add-on | Intended | Surviving | Appended blocks reusing a name | Base/standalone slots restricted |
|---|---|---|---|---|
| Bilewaters (whole game) | 21 | 14 / 21 | 1 / 0 | 3 / 0 |
| Genesis Redux (whole game) | 53 | 14 / 53 | 3 / 0 | 10 / 0 |
| Anachronous (whole game) | 46 | 28 / 46 | 4 / 0 | 2 / 0 |
| Map Ambient Demo 2 | 9 | 9 / 9 | 2 / 0 | 2 / 0 |
| Map Ambient Demo 2 over base + Modder's Edition overlay + FK | 9 | 9 / 9 | 2 / 0 | 2 / 0 |

- Every appended index maps to a source character (provenance has no errors or out-of-range indices); no standalone slot's content changes (the build's `nativeAI`/`menuSlot` bookkeeping aside); conflicts 0.
- Written `_RES.TXT`, old vs new: only the `characters` section differs. For Map Ambient Demo 2 the difference is exactly the renames, the base Velociraptor/Ceratosaurus no longer carrying the add-on's area tie, and the renamed copies no longer claiming the base's `menuSlot`.
- **Dependency reported, not changed.** A renamed copy no longer matches the base's menu entry by name, so it gets no `menuSlot` (as the earlier `(add-on)` renames already did). Selecting it as an alternative of that menu entry is a menu question (C1).
- **Not supported, only preserved.** Bilewaters, Genesis Redux and Anachronous are standalone games; as add-ons they replace base slots 0-15 and append the rest, with their own menu, weapons, spawn/pack/trophy tables unreconciled. Preserving their characters does not make a total conversion a supported add-on.
- No `SPECIES.TOML` was generated by the probe; registry packing is covered by the `provenance_pipeline` tests (placements equal the combine's, `check_sources` clean).
- Open and separate: C1 (menu replacement), C2 (weapon replacement), C5 (nested spawn/pack/trophy remapping, nameless `areatable` additions), C6.

## C1: an add-on's `_MENU.TXT` is merged by its changes, not laid over the menu

- **Defect.** An add-on's `_MENU.TXT` was an ordinary replaced file, so the top layer's copy became the menu (`pack::build_with`, `vfs.resolve(MENU_TXT)` after the add-on layers). Over a combined game a whole-copy menu (Map Ambient Demo 2: the Modder's Edition menu plus a "Speargun") removed every standalone licence, map and weapon from the hunt menu: base + Fallen Kings went from 17 huntable entries, 12 maps and 15 weapons to 9/5/7, base + Genesis Redux from 18/13/14 to 9/5/7, base + both from 26/20/23 to 9/5/7. The characters stayed in `_RES.TXT`, unreachable.
- **Rule.** A menu file's presence is not an intent to replace the menu. `pack::take_menus` takes each mod's `_MENU.TXT` out of its layer; `menu_merge::plan` compares it with the *base game's own* menu (`BuildOptions::menu_baseline`, from `Built::base_menu` when standalones are combined; else the bases' menu), position by position as the engine reads it (huntable slot = position among `ai >= 10` blocks, weapon n = n-th block, `prices` lines by key and occurrence). The combined menu starts with that baseline in the same positions, so:
  - a changed base entry, price, `start`/`acces` line or accessory multiplier is applied at the same position, after checking that the combined menu still holds the base's entry there;
  - an added huntable or map is appended only when it lands on its own number (base-only games, or a slot still free); an added weapon only when the add-on's `_RES.TXT` adds that weapon as a new block at the same position. Otherwise it is reported and left out: the add-on's characters (`callNo`, `charN`), map files (`AREAn`) or weapon files (`WEAPONn.TGA`) would point at another source's slot, and renumbering a full-copy add-on is not done here;
  - entries the copy lacks are kept (removing one would shift every later slot and `charN` condition), and an edit that looks like a reordering (an edited entry carries another base entry's name) is reported and not applied.
  Entries are compared by the keys the add-on's entry gives (a menu file lists fewer than a `_RES.TXT` block), numbers by value, and never by `ai` (in a menu file it is a slot label, 10, 11, ...; a `_RES.TXT` menu holds the animal's own AI). Every decision not to apply something is a build note.
- **Character bindings.** An add-on character (not a loose one, which `assign_slots` numbers) whose own `callNo`/radar slot is a licence of another source in the merged menu gets `menuSlot = -1` and a note, instead of answering that licence. Its `charN` conditions are not rewritten (no local add-on has one). Loose add-ons' slots are numbered after the add-ons' menu additions.
- **Found and fixed on the way.** (1) The "replacement follows its menu entry" step replaced every menu entry with the old name; it now changes one: a weapon at its own position, a huntable at the first entry of that name (the base's). (2) When the menu is read from `_RES.TXT` (a base without `_MENU.TXT`), that step could make an ambient a huntable (Map Ambient Demo 2's Brachiosaurus, AI 9 → 34) and shift every base slot by one; a followed entry now keeps its own `ai` when its huntable class would change. Both were masked before because the add-on's whole menu replaced the menu.
- **Weapons and C2 (superseded by "C2" below; the weapon rows of the table are pre-C2).** The add-on's `_RES.TXT` weapons are still diffed against the combined game by name, then position, so its Speargun replaces the combined weapon at its source position (Fallen Kings' Camo Pistol, Genesis Redux's Rifle: combined weapon 7 in both), and its `WEAPON7.TGA`/`.TXT` and `BULLET6.TGA` cover that weapon's files. The menu follows the `_RES.TXT` block there (menu weapon n stays `_RES.TXT` weapon n) and says why the copy's own Speargun entry was not appended. Correcting that is C2; C1 does not change weapon merging, and a preserved weapon menu entry is no proof that its weapon is right. Map Ambient Demo 2 over a combined game is not fully playable until C2 and C5.
- **Compatibility.** No format, recipe, `SPECIES.TOML`, ID or save change. The game stores no licence (prices are a requirement at hunt setup); saves hold trophies by character index and registry token, and "remember last hunt" by name. The menu merge never moves a character (`a_menu_file_never_moves_a_character`). Builds over a combined game now list more entries than the broken 9/5/7 menus did; a remembered hunt keeps every pick whose name still exists. Base-only builds are unchanged (Map Ambient Demo 2 over base or base + ME: 9 huntables, 5 maps, 7 weapons, Speargun at 80). The launcher preview and `c2-cook` use the same build, so they show the merged menu; the species registry reads each source's own files and is unchanged (the add-on provenance step reads the merged menu, which now still has the standalones' names).
- **Real data** (`tests/real_menu_merge.rs`, skipped without local assets; Map Ambient Demo 2, compared with the same pipeline without it):

| Configuration | Huntables | Maps | Weapons | Applied / notes |
|---|---|---|---|---|
| base | 9 → 9 | 5 → 5 | 6 → 7 | Speargun added at 80 |
| base + ME overlay | 9 → 9 | 5 → 5 | 6 → 7 | Speargun added at 80 |
| base + FK | 17 → 17 | 12 → 12 | 15 → 15 | nothing applied; Speargun not added (C2); weapon 7 Camo Pistol → Speargun via `_RES.TXT` (C2) |
| base + ME + FK | 17 → 17 | 12 → 12 | 15 → 15 | as base + FK |
| base + GR | 18 → 18 | 13 → 13 | 14 → 14 | weapon 7 Rifle → Speargun via `_RES.TXT` (C2) |
| base + FK + GR | 26 → 26 | 20 → 20 | 23 → 23 | as base + FK |
| base + GR + FK | 26 → 26 | 20 → 20 | 23 → 23 | as base + GR |

  Every licence keeps its slot, name and price; map prices are identical; Fallen Kings' eight classes map one source slot to one combined slot carrying the class's name (slots 9-16, or 18-25 after Genesis Redux) with and without the add-on; Proceratosaurus #10 resolves to Lusotitan under its class on its map and #78 Basilophosaurus to AI 18 on map 2, unchanged. The only slot-membership change is the add-on's own second Velociraptor and Ceratosaurus (`callNo` 5 and 7, renamed `(add-on)` by ADDON-IDENTITY) answering the base's Velociraptor and Ceratosaurus licences, as in their own game. Before the fix the same probe gave 9/5/7 in every combined case.
- **Tests.** `menu_merge_tests.rs` (unchanged copy with fewer keys and other number spellings; base edits and prices at their positions, `_RES.TXT`-shaped entries keep their keys and AI; additions on their own number, reported over a combined game, weapon needs a `_RES.TXT` addition; removals kept, reorder not applied, in-place rename applied; a base entry another layer changed is left). `tests/menu_merge.rs` (the real combine and add-on merge: base-only copy; a grouped-licence game with a conditional animal, picked by class, map and another class; both standalone orders with two same-named licences; an intentional base change; an added licence on its own slot or reported, its character not bound to the standalone's licence; removals and reorders; the menu file never moves a character). Six of its seven fail on the previous code (the base-only case passes on both).
- **Open:** C2 (weapon resources), C5 (nested table remapping), C6, P6 (contextual species IDs). Renumbering a full-copy add-on's added licence, map or weapon (its characters and files) is not done; such an addition is reported.

## C2: add-on weapons are read against the base game's, appended past it, and their files follow

- **Defect.** `res_merge::diff` compared an add-on's `_RES.TXT` weapons with the *combined* game by name, then position. The combine appends each standalone's new weapons after the base's, so an add-on made for the base game hit a standalone's weapon at its own position: Map Ambient Demo 2's Speargun (its weapon 7) became `Modify #6` and replaced Fallen Kings' Camo Pistol (Genesis Redux's Rifle in base + GR), and its `MENU/PICS/WEAPON7.tga` and `MENU/TXT/WEAPON7.TXT` were laid over that weapon's picture and text. The C1 menu kept "Camo Pistol" at weapon 7 while the block there was the Speargun. `add_on_sources` already converted characters past `base_chars` (ADDON-FULLRES); weapons had no such boundary.
- **Identities (from the engines' readers).** `_RES.TXT` weapon `k` (from 0) is what a hunt loads, and `_MENU.TXT`'s `k`-th `weapons` block and `k`-th `weapon` price pick it; `MENU/PICS/WEAPON<k+1>.TGA` and `MENU/TXT/WEAPON<k+1>.TXT` are that entry's picture and text (`c2-pc` `menu/load.rs`, `c2-cook`). Every other weapon resource is named by the block, not numbered: `file` (model, animations; `*Snd` keys index sounds inside that model), `pic`/`pic1` (the ammunition icon, `BFName`; `BULLET6` is a name), `picc` (chamber icon), `bModel` (projectile) — MEE `Resources.cpp` `ReadWeapons`/`LoadResources`; `gunshot` is a multiplayer sound under `MULTIPLAYER/GUNSHOTS`. Ammunition counts and reload (`shots`, `reload`, `autoReload`, `retrieve`) are keys of the block. So WEAPON7, BULLET6, `_RES.TXT` weapon 6 and menu weapon 7 are not one number: only the menu files are positional.
- **Boundary.** `Built::base_weapons` (the base's `_RES.TXT` weapon count) is passed as `BuildOptions::base_weapons`; without standalones it defaults to all of the bases' weapons. No recipe or schema field.
- **Rule (`weapon_merge.rs`, called from `pack::build_with`, so base-only builds and `c2-cook` use it too).**
  1. `bound`: each add-on's weapons are re-read from its own `_RES.TXT` and diffed against the first `base_weapons` of the merged game only (`res_merge::block_changes`, the same name-then-position rule, now also returning each block's own index). A base weapon's name, or a renamed block in a base position, changes that base weapon as before; every other block is an `Add`, appended, never a replacement of a standalone's weapon, whatever its name. The own `_RES.TXT` is used only when every earlier weapon change is one of its blocks; otherwise (loose add-ons) a `Modify` past the base becomes an `Add` with its own index unknown. Add-ons with no weapon changes are not re-read.
  2. `placements`: the merge is run once ahead (same changes, recipe entry winners applied) to learn where each addition lands, matched to the add-on's own index by block (`ModSource::weapon_own`). Two add-ons' additions of one name are one weapon (existing `(section, name, n)` key; later wins, reported as a conflict).
  3. `place_files`: the add-on's `MENU/*/WEAPON<n>.*` files past the base go to the number of its weapon `n - 1` in the merged game (`ModSource::moved`; the layer serves them under the new path), or are left out with a note when it adds no weapon `n - 1`: they would show over another source's weapon. Files at or below the base are unchanged (base replacements keep their pictures). Loose add-ons keep `assign_slots`'s numbering.
  4. C1 (minimal extension): `menu_merge::plan` takes `weapon_at(id, own index)` instead of a name test. An added menu weapon is appended at its block's merged position when that is the menu's next one; a second add-on's entry for the same addition edits the first's (entry and price); anything else is reported, not listed under another weapon's number. Huntable and map additions are unchanged.
  5. `check` (after the merge): each add-on weapon whose `file`/`pic`/`pic1`/`picc`/`bModel` is in neither the game nor an add-on, and each added weapon whose menu entry is not that weapon, is a build note.
- **Names.** Weapons are not renamed. Combined games already hold same-named weapons (Genesis Redux's Rifle beside the base's); recipe weapon rules address them as `Name #2`, and an addition comes after every existing weapon, so no `#n` moves. Identity is never decided by name, model or combined position.
- **Collisions.** A standalone's weapon files are under its slug (`<slug>_bullet6.tga`, `standalone::weapon_file`), so an add-on's named weapon files can only meet the base's (its intended replacements, as before) or another add-on's (already listed by `Pack::file_conflicts`). The positional menu files are the only cross-source collision, and step 3 removes it.
- **Real data** (`tests/real_weapon_merge.rs`, skipped without local assets; Map Ambient Demo 2 unless noted; "base" = the original game, as in the C1 probe):

| Configuration | `_RES`/menu weapons | Standalone weapons byte-identical | Appended | Menu files |
|---|---|---|---|---|
| base | 6 → 7 | — | Speargun #7, 80 | WEAPON7 stays |
| base + FK | 15 → 15 (no add-on) | 9/9 | — | — |
| base + FK | 15 → 16 | 9/9 | Speargun #16, 80 | WEAPON7 → WEAPON16 |
| base + GR | 14 → 15 | 8/8 | Speargun #15, 80 | WEAPON7 → WEAPON15 |
| base + FK + GR, base + GR + FK | 23 → 24 | 17/17 | Speargun #24, 80 | WEAPON7 → WEAPON24 |
| base + ME overlay + FK | 15 → 16 | 9/9 | Speargun #16, 80 | WEAPON7 → WEAPON16 |

  Fallen Kings' Camo Pistol and Genesis Redux's Rifle are unchanged blocks at their positions, with their own pictures, prices and slug-prefixed `bullet6.tga`. The Speargun's `file`, `pic1 = bullet6.tga`, `picc`, `bModel = harpoon2.car`, `shots`, `reload` and `harpoon` are the add-on's, and its four weapon files and moved picture and text are byte-identical to the add-on's. Huntables, maps and their prices are unchanged; base + FK keeps C1's 17 / 12 and has 16 weapons (the Speargun, from the add-on's own menu entry and price). With the overlay the add-on changes base X-Bow only (an intended base edit). Without the overlay Map Ambient Demo 2 (an ME add-on) changes all six base weapons to ME definitions whose models the original game lacks; `check` now reports each missing file. Classic Trophy Room (base + ME + FK): no weapon change. C2_GIGANTSPINO and Tany (loose): the loose reader applies GIGANTSPINO's older weapon table as base edits (`shots` 16 → 8, ...) and appends a Revolver with no model, and appends Tany's four weapons with no files; none is on the menu, standalone weapons are untouched, and every missing file is reported. That loose behaviour predates C2 and is a separate follow-up.
- **PC end-to-end.** `c2-pc combine` (Fallen Kings over the original game with the Modder's Edition overlay, `--mod` Map Ambient Demo 2) writes Camo Pistol as weapon 7 and Speargun as weapon 16 in both `_RES.TXT` and `_MENU.TXT`, `WEAPON16.tga` and the four Speargun files byte-identical to the add-on's, `WEAPON7.TGA` Fallen Kings'. An offscreen hunt (`c2-pc hunt ... --weapon 16 --shot`) draws the Speargun model with 6 shots; `--weapon 7` the Camo Pistol with its own 16. Not a play test.
- **Compatibility.** No format, recipe schema, ID or save change; characters never move. Combined builds with such an add-on now have the standalone's weapon back at its position and the addition at the end, so a saved "remember last hunt" (by name) finds both. Base-only builds with one add-on are unchanged; two add-ons that each add a weapon at the same own number now get distinct numbers and pictures (before, the second's menu files covered the first's). Recipe weapon rules keep their targets (additions come last). Weapon viewers and hand-mesh exclusions read the built game; nothing caches weapon indices across builds. Console installs get the same result: for an instance that combines standalones, the launcher's 3DS and Wii U builds (`console::RecipeInput`) first run `c2-pc recipe build` (combine, then `add_on_sources`) and cook that folder with `--game`; `c2-cook` refuses only a recipe that would combine standalones itself. A base-plus-add-ons instance is cooked through `build_with` directly. Standalones cooked on their own involve no add-on weapon merge.
- **Tests.** `weapon_merge_tests.rs` (addition past the base, base edits and replacements in place, a standalone's name is still an addition, loose fallback, menu-file moves and drops, missing-file and menu checks); `menu_merge_tests.rs` (weapon placed at its merged position, past the next one reported, two add-ons share one addition's entry); `tests/weapon_merge.rs` (real combine: unchanged copy, base-only, Fallen Kings and Genesis Redux shapes, two standalones in both orders, base replacement, two replacements conflict, two additions, same-named and same-model weapons, missing files, unlisted weapon, stray menu file, recipe weapon rules; 10 of 13 fail with `bound`/`place_files` disabled); `tests/menu_merge.rs` updated (it encoded the Camo Pistol replacement); `tests/real_weapon_merge.rs`.
- **Not done.** C5 (nested spawn/pack/trophy tables) is separate; no weapon data depends on those tables. Renumbering an add-on's added licence or map (C1) is unchanged. A loose add-on's bundled whole `_RES.TXT` weapon table is still read as base-weapon edits.


## C5-A: an add-on's spawn, pack and trophy groups are kept, and its links follow them

- **Defect.** `spawntable { spawngroup }`, `packtable { packgroup }` and `trophytable { trophygroup }` are nameless nested blocks (`Section::subs`), numbered by position. `res_merge::diff` reads blocks and entries, so an add-on's groups were dropped while its characters kept their numbers (`spawninfo.spawngroup`, `packinfo.group`, `tropgroup`, the spawn links inside a pack group, and the same under `overwrite`/`addition` conditions). A number that was in range was another source's group: Map Ambient Demo 2's two Velociraptor pack links read Fallen Kings' (or Genesis Redux's) pack group 0 over a combined game, and dangled over the base with the Modder's Edition (which has no pack table).
- **Baseline (report-only pass, no data mutated; `pc-ver/(testing)/c5-base/baseline-summary.txt`).** Links of the add-ons' characters, original game as base:

| Add-on over | Spawn | Pack | Trophy |
|---|---|---|---|
| Map Ambient Demo 2, original game | 22 dangling | 2 dangling | 4 dangling |
| Map Ambient Demo 2, + Modder's Edition | valid | 2 dangling | 4 dangling |
| Map Ambient Demo 2, + ME + Fallen Kings or Genesis Redux (either order with both) | valid | 2 pointing at the standalone's pack group 0 | 4 dangling |
| Classic Trophy Room, + ME (alone or + FK) | valid | valid | 9 dangling |
| Triassic MEE, + ME (alone or + FK) | 3 pointing at base group 0 (a changed base group, not carried) | none | 22 dangling |
| Triassic MEE, original game | 22 dangling | none | 22 dangling |

  The combined standalones' own `tropgroup` links (Fallen Kings 93, Genesis Redux 56) are dangling in every case: their trophy tables are not carried (C5-B), unchanged by this work.
- **Rule (`table_merge.rs`, called from `pack::build_with`, so base-only builds, `add_on_sources` and `c2-cook` all use it).** An add-on is written against the base game: its group `j` of a kind is the base's `j` where the base has one. `BuildOptions::tables` (`Layout`, from `Built::layout`; the whole game's when there are no standalones) gives the base's group counts, so, per add-on and kind, read from its own `_RES.TXT`:
  1. a group equal to the base's keeps its index;
  2. a group that differs replaces the base's, whole (an intended change; Triassic MEE's spawn group 0). Two add-ons changing one group differently are a reported conflict (`spawntable #0`, in `Merged::conflicts`), the later wins; identical changes are not;
  3. a group past the base's is appended after every group the combine and earlier add-ons made, never deduplicated (two add-ons' group 0 of a table the base lacks are two groups), with an explicit own-index to combined-index map;
  4. the add-on's character changes (`Add`/`Modify`, context-only AI-0 characters included) are translated through the maps: `spawninfo.spawngroup`, `packinfo.group`, `tropgroup`, at any depth (conditional overrides, inline pack groups), and a pack group's own spawn links. A link to a group its own game does not have is omitted (the engine ignores it as well) and reported as dangling; it never lands on the combined game's group of that number. An add-on whose `_RES.TXT` has no table of a kind reads its numbers as the base's.
  Conditional headers (`overwrite char2 area1`), `callNo`, `fearCall`, `dontFear`, `charN`, `menuSlot` and old `spawninfo` blocks that are groups of their own are never touched. The walk is `table_merge::rewrite`, the same recursion shape as `standalone::Moves`; a standalone's offsets are still `Moves`'. Add-ons without a `_RES.TXT` of their own (loose, imported) are not translated and their characters are reported as ambiguous.
- **Minimum structural prerequisite (superseded by "C5-D and C5-B" below: the reserved empty groups are gone).** The combine does not carry a standalone's trophy table, so its `tropgroup n` already meant "no group" in the combined game (n beyond the base's). Appending an add-on's trophy groups there would have made those links silently resolve to the add-on's groups. When an add-on appends trophy groups, empty `trophygroup` blocks (no spot, as a missing group) hold the numbers up to the highest `tropgroup` a combined character carries (Fallen Kings: 60), before the add-on's. C5-B can replace them with the standalones' real groups; spawn and pack groups need no padding (the combine offsets them). Not done: restoring standalone trophy tables (C5-B), `areatable` (C5-C), field-level merging of a group, P6.
- **Check (`Plan::check`, build notes and `Pack::tables`).** Every group link of the merged characters is classified: valid (an add-on's link resolves to a group of the same content as the one its own game's number names, nested links compared by what they reach; a base or standalone character's link lands in its own source's range), dangling (no such group, omitted, or an empty reserved group), cross-source (a group exists but is another source's; a base group an add-on intentionally changed is not), ambiguous (no provenance: not an add-on read from its own file, not in the base or a combined game). Never "valid because in range". One build note per source, kind and class with examples; nothing is mutated by it.
- **Real data** (`tests/real_table_merge.rs`, skipped without local assets; `pc-ver/(testing)/c5-after/`): Map Ambient Demo 2, Classic Trophy Room and Triassic MEE over the original game, + Modder's Edition, + Fallen Kings, + Genesis Redux (single, both orders), and Classic Trophy Room + Triassic MEE in both orders: 0 dangling, 0 cross-source links from any add-on (before: see the baseline). Map Ambient Demo 2's Velociraptor pack group is its own definition in all four combinations; Triassic's changed base spawn groups equal its own; no standalone character reaches a different spawn or pack group (content-compared) in any case; the only non-valid links left are the standalones' unrestored `tropgroup` (93 Fallen Kings, 56 Genesis Redux), as before. Over base + ME + Fallen Kings, Map Ambient Demo 2 appends 1 pack group (11 → 12) and 2 trophy groups after 60 empty; the original game gets its 3 spawn, 1 pack and 2 trophy groups. `c2-cook` cooks the combined game (`--target n3ds`, Fallen Kings + Map Ambient Demo 2) without error; no emulator or hardware run.
- **Compatibility.** No recipe, `SPECIES.TOML`, save or format change. Trophy saves record characters by index and registry token, not group; character indices do not move. Combined games with such an add-on carry more (empty) trophy groups; a base-only build with no add-on tables is byte-identical. Add-ons whose own game lacks a group their characters link to lose that link (it was dangling, or aliasing another source's group).
- **Tests.** `tests/table_merge.rs` (real combine and add-on pipeline, synthetic games; assertions read the group a link resolves to: base-only new pack group with nested spawn link; full copy with unchanged groups; modified base spawn group; two add-ons on one group, both orders, and identical changes; two different trophy group 0 over a base without a trophy table; appended character on a new and on an unchanged group; conditional override on an appended group, header untouched; context-only AI-0 character; link to a group its game lacks, with a standalone's group at that number; two standalones in both orders; standalones keep their groups; 7 of 11 fail with the merge disabled), `tests/real_table_merge.rs`.

## C5-D and C5-B: a new trophy table is read before the characters; standalones' trophy tables are carried

- **C5-D defect.** `mee::Tables::read` (the engine's order) binds `tropgroup = n` only to trophy groups already read when the character is reached; spawn and pack tables are read first wherever they stand, trophy tables are not. When the base had no `trophytable`, `append_groups` made the section after `characters`, so an add-on's character got a valid number and no spot. Fix: a trophy table that does not exist is made ahead of the first `characters` section (`table_merge::append_groups`; `standalone::game::trophy_section_mut` for the combine). An existing table keeps its place, and there is one section of the kind; spawn and pack ordering is unchanged. `Tables::read` is not changed. The regressions read the written file through `Tables::read` (the earlier `View`-based assertions could not see this).
- **C5-B defect.** The combine appended each standalone's spawn and pack groups but not its trophy groups, and left its `tropgroup` numbers as written. Fallen Kings' 93 and Genesis Redux's 56 linked characters therefore read "no group" (or, with an add-on's groups appended, another source's).
- **Rule.** Each standalone's trophy groups are appended whole, in order, after the base's and the earlier standalones' (base, standalone A, standalone B, add-ons). The numbers that name them move by the groups before the game, through `standalone::Moves` (`tropgroups`), at any depth (top level and `overwrite`/`addition` blocks). Inline `tropinfo` is untouched. A `tropgroup` the game's own table does not answer (negative or past its last group) is left out of the combined character, not moved onto the next source's group, and the combine report says how many. `Placed::groups` and `GameLayout::groups` now hold the trophy range, so `Layout::owner` names a standalone's trophy group and an add-on can no longer claim one; the C5-A empty reservation (`Plan::pad`) is deleted. Trophy group 0 stays the first group of the table: the standalone's own group 0 is the base's number plus the groups before it (the base has none in the original game and the Modder's Edition, so the first standalone's group 0 is group 0).
- **Index migration.** C5-A reserved empty groups up to Fallen Kings' highest link (60), then put the add-on's groups there. Now the add-on's first group follows the standalones' real groups (Fallen Kings: 63, so an add-on's trophy group is 63 rather than 61). Generated games are rebuilt by the launcher, and nothing stores group numbers (saves hold characters and registry tokens), so no migration is needed. Spot numbering in the trophy room is table spots first, then each character's inline spots (`Tables::read`): saved trophies are kept by slot where the spot at that slot fits their animal, else they take the first free spot made for it, so the added spots move older slots without losing a trophy (`place_trophy_spots`).
- **Real data** (`tests/real_table_merge.rs`, `real_standalone_trophy_groups_are_preserved`, skipped without local assets). Fallen Kings: 63 groups, 110 spots in them, 90 characters linking; Genesis Redux Beta 1.1: 1 group of 24 spots, 56 characters. Alone and in both combination orders (Modder's Edition overlay): combined trophy groups 63, 1 and 64; every authored group spot is present (110 and 24) and each character binds the same spot positions as in its own game (`Tables::read`, 163 and 1344 character-spot bindings); 0 dangling, 0 cross-source, 0 ambiguous trophy links. Map Ambient Demo 2, Classic Trophy Room and Triassic MEE over base, base + Fallen Kings and base + Fallen Kings + Genesis Redux: every add-on character with spots has them as in its own game (`real_add_on_trophy_spots_are_what_the_engine_binds`); Classic Trophy Room's and Map Ambient Demo 2's groups stay separate, source-owned groups after the standalones'.
- **Position collisions (reported, not changed).** A `tropPos` is a landing cell of the trophy room, and spots sharing one are normal inside one game (Fallen Kings' 63 groups use cells 0 to 19, many groups per cell, one animal each). Genesis Redux's one group uses cells 0 to 23. With both, 20 cells are used by groups of both sources, and all 24 cells have a group spot. The placement code (`Herd::place_trophy_spots`) puts each saved trophy at its spot's cell plus offsets; it does not move a trophy that shares a cell with another's, so two trophies of different sources can stand overlapped when both are saved, and an animal with no spot of its own takes a "stand": a landing cell no spot uses. On a room with 24 landing cells all used by some spot, an animal made by a source with no `tropinfo` finds no stand and is not shown. Unchanged by this work apart from the added sources (Genesis Redux alone already used all 24 cells); not resolved. A policy (spreading, or stands beside used cells) is a layout decision for the trophy room and is not made here.
- **Platforms.** Combining goes through `c2-pc` for every target; the 3DS and Wii U cookers read the same `_RES.TXT` with the same `mee::Tables::read`. A combined Fallen Kings + Genesis Redux game cooks with `c2-cook --target n3ds` and `--target wiiu`, and the Wii U install's `_RES.TXT` is byte-identical to the PC game's (64 trophy groups, trophy table before characters). No device or emulator run.
- **Build diagnostic.** An add-on's intended replacement of a base group is now a build note: `<id> replaces the base game's <kind>group <j> (source index <j>, destination index <j>)`.
- **Open.** C5-C (nameless `areatable` additions; done below) and C6 are separate; P6 not begun. The trophy-room presentation questions above.

## C5-C: area table blocks follow their areas

- **How the engine reads it.** `areatable` holds nameless blocks and `mee::Tables::read` takes the block at the hunt's area number minus one (trees, `snow{}`, the survival spot). Nothing else in a block names its map, so position is its whole identity, and the table is not keyed like spawn, pack and trophy groups (which `table_merge` maps by group index). With several `areatable` sections the last one read wins.
- **Defects confirmed at HEAD** (probe over base + Modder's Edition (ME) + each real game):
  1. A standalone's `areatable` was never carried. Fallen Kings' snow (source areas 6 and 7, 10000 and 2500 flakes) was absent from every combined game, and its areas 6-7 are combined 11-12 (or 19-20 behind Genesis Redux).
  2. Every nameless addition of an add-on shared the merge key `areatable/+`, so an add-on's second and later new blocks overwrote the first. Triassic MEE's nine blocks (blocks 5-8 are its maps 6-9, with snow on 6 and 7) became one: blocks 5-8 collapsed into the last (its survival spot), both snow blocks lost.
  3. A nameless block that differed from the combined game only in a nested `snow{}` was not noticed (a block compares by entries), and every nameless block at an existing position was emitted as a modification even when identical.
  4. Over a combined game, an add-on's block for its own map 6+ was written onto the standalone's area at that position (Triassic's survival spot onto Fallen Kings' first area).
- **Rules (`area_merge.rs`, `res_merge.rs`).**
  - A standalone's block for its own area `n` is written at the combined index of the area it became (`Placed::areas`, the existing map mapping: no second identity system). The base's blocks stay where they are (padded with empty blocks, which the engine reads as no data, when its table is short or absent). An area its game has no block for gets an empty block. A block for an area the game does not list or have a map for (Fallen Kings' eighth, which its own menu does not list) is left out and the report says so. Blocks are copied as authored, trees and survival values included.
  - A game without any area block adds no table.
  - An add-on's nameless additions are distinct blocks, appended in order, each its own merge key by occurrence (the n-th of each add-on is the same addition, so two add-ons meet there and the conflict is reported).
  - A nameless block equal to the game's own at its position (entries and nested blocks) is not a change; a block differing only in `snow{}` is.
  - Over a combined game, an add-on's blocks for its own areas past the base's are left out with a build note (they would dress another game's map); changes to the base's own areas apply. Over the base alone every block is the add-on's own and is appended as before.
  - Nothing is guessed: no mapping by name, no renumbering of an add-on's blocks (C1's rule for added maps).
- **Not changed.** Spawn, pack and trophy groups, menus and map selection, characters and their `area` conditions (their numbers are already renumbered by the combine), the species registry, recipes, saves and `SPECIES.TOML`. No runtime change: PC, 3DS and Wii U read the table with the same parser.
- **Triassic MEE over the base alone** now keeps all nine blocks (before: five modified and one collapsed). Its blocks 0-4 are empty by authorship (no trees) and apply to the base's maps as its other edits do; over a combined game they still apply to the base's areas, its blocks 5-8 are reported and left out.
- **Real data** (`tests/real_area_table.rs`, skipped without local assets; base + ME with each game's own `Tables::read` for every kept area compared with the combined area's): Fallen Kings, Genesis Redux, both orders, plus Map Ambient Demo 2, Classic Trophy Room and Triassic MEE as add-ons. Every kept standalone area reads the same snow and survival spot as in its own game (Fallen Kings: areas 6 and 7 snow, at combined 11-12 alone and with Genesis Redux after it, 19-20 with it first; Genesis Redux: its fifth area's survival spot at combined 10 alone or first, 17 behind Fallen Kings; its areas 6-8 have no block of their own) and the base's areas read the ME's. Map Ambient Demo 2 and Classic Trophy Room are full copies and change nothing. Fallen Kings' source area 8 block (survival spot, two snow blocks) is not carried: the game's menu lists seven areas, so it cannot be hunted in its own game either. The merged tables are 12 blocks (base + Fallen Kings), 13 (Genesis Redux), 20 (both).
- **Tests.** `tests/area_table.rs` (synthetic: one standalone; no table anywhere; two standalones in both orders; short table and an unlisted block; full-copy add-on; snow-only edit, two add-ons on one area and on two; the add-on's own maps over the base alone, one and two add-ons; blocks past the base over a combined game; groups, menu and characters unchanged), seven of nine fail on the previous code (the other two are invariants). `tests/real_area_table.rs`.
- **Platforms.** A combined base + ME + Fallen Kings + Genesis Redux + Map Ambient Demo 2 game built with `c2-pc combine`; `c2-cook --target n3ds --areas 11` produced a pack holding the snow entries, and `--target wiiu` an install whose `_RES.TXT` is byte-identical to the PC one. The snow was not rendered on any platform.
- **Compatibility.** Combined games gain blocks; no existing index moves (the base's stay, standalones' follow their areas). The snow now reaches combined games where the dialect's runtime already draws it for the area's number (PC; the 3DS draws at most 300 flakes). Saves hold no area table data. A preserved setting the runtime ignores is not a finding of this change (`tree` lists are carried and not read here).
- **Open.** C6 and P6; hardware and rendered-snow checks (testing-needed.md); renumbering an add-on's own maps over a combined game (reported, not applied).


## C6 remediation: D1 HuntChoice ABI and D3 conditions that name nothing

### D1: the Wii U `HuntChoice` mirror

- **Root cause.** `secret_radar` was added to the Rust `HuntChoice` (after `all_huntable`) and not to `hunt_choice.h`. Every later field (`dynamic_time`, `night_vision`, `flashlight`, `multi_ammo`, `half_tranq`, `free_observer`, `bounded_flee`) was read four bytes early by the C menu; the struct is 120 bytes either way, so nothing else noticed. The C-only test had hand-written offsets that were never compared with Rust.
- **Fix.** The header declares `secret_radar` between `all_huntable` and `dynamic_time` (`multi_ammo` at 104, `bounded_flee` at 116).
- **Layout checks on both sides.** `hunt_setup.rs` asserts every field's offset, the size (120) and alignment (8) at compile time (a host `cargo check --release --lib` runs in CI, `wiiu-host-tests`); `tests/hunt_choice_test.c` asserts the same table for every field; `c2-core`'s `wiiu_menu` test parses `hunt_choice.h` and compares each field's name, order and offset with the real Rust layout. A field added to one side only fails one of the three.
- **Other FFI structures.** `HudState`, `Snapshot`, `RadarBlip` and `DrawRange` / `SceneryRange` match their C mirrors in field order and size. The three C mirrors in `main.c` are not in headers, so they have no C-side test; they have not drifted.

### D3: area and character words that the game has nothing for

- **How the engine reads a header.** `overwrite` / `addition` blocks apply when every kind of word in the header holds: `areaN` names the hunt's map, `charN` a picked slot, `timeN` the time. The original reads `areaN` and `charN` as substrings of one digit (`area44` holds on area 4; `area10` is `area0`); `mee::applies` reads whole numbers, because combined games have more than nine. A trophy-room load (no area) applies every condition.
- **What Fallen Kings has.** Its prices list 7 areas; `AREA8.MAP` is present but not listed. `area8` (Plioplatecarpus and Callovosaurus trophy models), `area9` (the Proceratosaurus family's `spawnmax = 0`, trophy models of Juravenator, Prognathodon and others) and `area44` (Rhomaelosaurus trophy models) name no hunt map: they only ever hold where every condition applies, the trophy room. They read as reserved names for trophy-room overrides, not typos of listed areas; `area44` could be a typo for `area4` (the original's substring read would make it hold on area 4), which the repository's whole-number read has never done, so it is kept inactive and flagged.
- **Defect.** `Moves` left a word `Numbers::area` / `Numbers::slot` could not translate as written. In a combined game `area9` named the ninth combined area, another game's map: Proceratosaurus' spawns went to zero there and trophy models replaced live animals. The same held for `charN` past a game's huntables. Scan of every extracted standalone: only Fallen Kings (`area8`, `area9`, `area44`) and C2DE Beta (`area3` to `area6` over 2 listed areas) have such words; no stray `charN`.
- **Policy.** A word with nothing to translate to is rewritten to `area_unmappedN` / `char_unmappedN` (digits as written). No number, so no hunt matches it; the block, its keys and its place stay whole, so the trophy room applies it as in the source. Not dropped: dropping would lose the trophy-room override and, where blocks follow each other, could change which wins. A header that names several areas keeps its translated words (`area2 area9` becomes `area3 area_unmapped9`). Left-out areas and slots (user choice) keep the earlier rule: their words go and a block left with none of a kind is dropped. Each case is a line in the build report, with the words as written. Out of scope and unchanged: `callNo`, `fearCall` and `dontFear` values that name a slot past the game's own (not seen in any extracted game; they still pass through untranslated).
- **Tests.** `tests/condition_areas.rs` (synthetic, CI): a game with a valid area, an unlisted-but-present map, `area9`, `area44`, an invalid `char9`, a mixed `area2 area9` and `char0 char7`, beside a second game with eight areas, in both orders and alone; behaviour is judged with `mee::applies` against the source's own on every combined area, and the trophy room keeps all blocks. They fail on the old code. `tests/real_condition_areas.rs` (local assets): base + Fallen Kings + Genesis Redux in both orders, 2240 character-area pairs each equal Fallen Kings' own behaviour; before, Juravenator's trophy model held on combined area 9. The scan test prints the stray words per extracted game.
- **Open.** D4 (menu weapon names and free-weapon policy) is separate. D2 is below. Diagnostics for conditions that name a missing model file are reported for the hunter only (D2); characters' own conditions are not yet.

### D2: a hunter whose model changes with the hunt

- **How the engine reads it.** An animal's `killtype` names the hunter animation by number (`hunterAnim`, `hunterCarryAnim`); the number indexes the hunter model the hunt resolves to. The hunter is an ordinary character, so `overwrite` / `addition` blocks on it can give it another `file` by map, time or pick. Fallen Kings does: `hunterfkpart1.car` on its maps 1 to 3, `part2` on 4, `part3` on 5, `part6` on 6, `part5` on 7 (`part4` is unreferenced; `area4 area5` then `area5` resolve to `part3` on 5, the later block winning). The six models have the same 475 vertices and the same animation numbers mean different animations: index 5 is `acropcarry` in `part1` and `gigant_stomp` in `part2`, `part3` and others. The animation data differ per map, so an animal's number is right only on the maps whose model the author made it for; the source plays what its model has there, including nothing past the model's last animation.
- **Defect.** The combiner merged a game's top-level hunter model into the shared hunter and moved every animal's kill numbers by that one model's map. The per-map `file` blocks of the hunter were dropped with the hunter block. In the combined game every Fallen Kings kill therefore played the animation `part1` has at the mapped number, on maps where its own game plays another model's (the audit's `gigant_stomp` playing `acropcarry`, `Smok_kill` playing `proteo_stomach_carry`, and so on). The same shape exists in Triassic MEE (`hunter2.car` on its maps 7 and 8) and Dangergrounds (a model per map, an add-on-style game not combined here); Triassic's kill numbers happen to select equal data in both models.
- **Measured on the real games** (`tests/real_hunter_models.rs`, every animal with a kill type, every listed map, time 0 to 2, both kill numbers, compared on resolved animation data against the game's own `_RES.TXT` and models, a model a game lacks being the base install's): before, Fallen Kings alone 538 of 1772 uses differ (180 distinct animal/map/kind uses over 143 animal-map pairs and 44 animals), in every combination with Genesis Redux, Triassic MEE and the Modder's Edition overlay. The audit's 110 of 498 counts animation names on one time of day; this counts data and the missing case. After: 0 of 17940 over every configuration listed in the test.
- **Policy.** A standalone whose hunter has a condition that gives it a `file` keeps its hunter whole (`standalone::game::model_varies`): the hunter is carried as its own AI 0 character `Hunter (<game>)` with its files in the game's folder, its conditions moved like every other (`Moves::block`: areas to the combined numbers, unmapped words made inert as D3, slots, times kept), and its animals' kill numbers are not moved. Each of the game's animals names that hunter (`hunterFile`, the existing key for a hunter of another body) and carries one block per hunter condition that sets a model, under the same header and in the same order, setting `hunterFile` to the same file. The engine matches an animal's hunter by the model the hunt gives it (`death.rs`), and the hunter and the animal resolve the same headers on the same hunt, so the animal always names the hunter the hunt has. The run time needed no change; no key, recipe, registry or save format is new. A game whose hunter has one model, or has a compatible body, is merged as before. The Incompatible-body path (`hunter.rs`) now also moves its hunter's conditions, which it left as written.
- **Not changed.** Base maps and other games' maps keep their own hunter; the shared hunter no longer holds a varying game's animations. A varying game's animal hunted on another game's map plays the model its top-level `file` names, as it did when merged. The base's and plain games' kill numbers are moved exactly as before; Genesis Redux's (its own model is the base's) is unchanged. An animation number past the selected model's last stays unplayed (`kill_hunter`'s first-death fallback), as in the source; nothing is borrowed from another model. A condition on a time or a pick works the same way (tested).
- **Diagnostics.** A hunter model a game names, top-level or in a condition, that the game does not ship is a line in the build report; the character still names it. Other characters' missing models are not yet reported (TODO).
- **Memory.** Per hunt the engine loads each AI 0 character's model for the hunt: the base's 0.67 MB hunter and the game's own for the hunt's map. Before, the shared hunter was the base's plus `part1`'s animations (about 8 MB) on every map. After: the base's plus the map's model (`part1` 7.6 MB on maps 1 to 3, `part2` 7.9, `part3` 6.8, `part6` 5.2, `part5` 4.6, source `.CAR` bytes). On maps outside the game the model is its top-level one, so the figure is the same as before (about +0.1 MB); on maps 6 and 7 it is lower. Cooked 3DS sizes are in `testing-needed.md`. No other model is loaded for a hunt.
- **Tests.** `tests/hunter_models.rs` (synthetic, CI): per-map models with the same animation names and different data, both orders beside a plain game, a missing animation, unmapped condition words, a time condition, a missing file, character and menu provenance; judged by `common::hunter::kill` on the animation data; six fail on the code before D2, and removing the animals' `hunterFile` blocks or the hunter's condition translation fails four and five. `tests/real_hunter_models.rs` (local assets, prints `SKIPPED` without them).
- **Open.** Matching the hunter by model file means two hunters sharing a file are not told apart (none seen). A model number a game's own models lack is unplayed in the source and stays so.


## C6-R1: CI hardening, regression coverage and missing-resource diagnostics

Verification after D1 to D3. No gameplay behaviour changes; the build reports more.

### Baseline at `d60cf19`

- **`pc-ver` suite and Clippy.** `cargo test --locked --workspace --all-features` ran 1273 tests: one failed. `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --all --check` were clean.
- **The failure was a stale real-data test, not a product defect.** `real_condition_areas::fallen_kings_stray_conditions_hold_on_no_other_map` (D3) counted every `overwrite` block the combined game has and the source lacks as a stray condition. D2 adds `overwrite areaN { hunterFile = ... }` blocks on purpose (the animals name the hunter their map uses), so the test failed at HEAD on every machine that has the assets, and public CI cannot see it. The helper now ignores an `overwrite` that carries only `hunterFile` and has no sub-blocks; the D3 assertions are otherwise unchanged. This is why skipped real-data tests were not accepted as evidence.
- **The Wii U warning.** `wiiu-ver/perf-probe/src/menu.rs:1340` was `if last { white } else if i == 0 { white } else { text }`; now `if last || i == 0 { white } else { text }`. Same colours on the same lines, so no behaviour test is needed. The lint is fixed, not suppressed.
- **Not fixed: the rest of the Wii U library's lints.** `wiiu-ver/perf-probe` is its own crate, outside the `pc-ver` workspace and outside CI Clippy. `cargo clippy --release --lib` there reports about 90 other findings (72 `not_unsafe_ptr_arg_deref` on the `extern "C"` entry points, `too_many_arguments`, index loops). They are the FFI surface the C side calls and are not touched here; CI now denies only `if_same_then_else` on that crate so the fixed pattern cannot return.

### Real-data tests report their skips

- A `real_*` test that finds no assets used to print a line and return, which cargo counts as passed. They now call `tests/real_data::skip(reason)`: a `C2-REAL-SKIP <test>: <reason>` line, and a failure when `C2_REQUIRE_REAL_DATA` is set.
- `tools/real_data_report.py [--require]` runs every `real_*` binary and prints `real-data tests: N total, E executed, S skipped`, naming the skipped. CI runs it without `--require` and writes the counts to the job summary. With the local assets: 21 total, 21 executed, 0 skipped (17 existing tests, plus the 4 added here in `real_resource_check` and `real_hunter_memory`; the audit's figure of 14 did not match this count). Three sites that skip one case of several (`continue` inside a loop over optional add-ons in `real_addon_identity_probe` and `real_menu_merge`) are not counted and print their own `skipped` line.
- No asset enters the repository; no public CI step depends on a private archive.

### Coverage audit and fault injection

Each required check already has a synthetic test that runs in CI; none was duplicated. Each was checked by injecting a one-line defect into a disposable `git worktree` (never the active tree) and running the test binary:

| Defect injected | Detected by |
|---|---|
| unmapped conditional `areaN` kept as a live number (D3) | `condition_areas`: 3 tests |
| hunter's per-map `file` no longer followed by the animals (D2) | `hunter_models`: 4 tests |
| twins of one name and model: combined index off by one | `combine_provenance`: the twins test |
| trophy table written after the characters | `table_merge`: `two_addons_introducing_different_group_zero_stay_apart` |
| area-table block one position late | `area_table`: 6 tests |
| weapon-menu reordering no longer detected | `menu_merge`: `missing_and_reordered_entries_are_reported_not_applied` |
| pack group ownership shifted | `table_merge`: `standalones_keep_their_own_groups_after_an_addon_appends` |
| trophy group ownership shifted | `table_merge_trophy`: 8 tests |
| kill-animation check disabled (new validator) | `resource_check`: 3 tests |
| `secret_radar` offset 88 to 92 in Rust (D1) | compile-time assert in `hunt_setup.rs` |
| `secret_radar` and `dynamic_time` swapped in `hunt_choice.h` (D1) | `_Static_assert` in `hunt_choice_test.c` |

"Correct hunter file name, wrong animation data" is covered by `hunter_models::the_models_differ_by_data_not_by_name` (compared on animation data, as D2 does); no separate fault was injected for it.

### Missing-resource diagnostics (`c2_mods::resource_check`)

- **What it checks**, on the finished game (sources combined, add-ons and overlays layered, `Vfs` index lookups, no directory scans): every `file` of every character and weapon block, including those inside `overwrite` / `addition` blocks at any depth (characters under `HUNTDAT/`, weapons under `HUNTDAT/WEAPONS/`; either separator, any case, a source prefix such as `MODS/<game>/` is part of the path); and every `hunterAnim` / `hunterCarryAnim` against the animation table of the hunter model the hunt resolves to (the animal's `hunterFile` matched to a hunter's resolved `file`, else the first AI 0 character), read from the model, never from names. Hunt contexts: every area, every time of day, the animal's own menu slot picked. Findings are de-duplicated and sorted, so output is deterministic.
- **Severities.** Required: the model of a placed character (a spawn link, a menu slot or AI 0) or a weapon, top level; the engine then never places the species or has no view model. Conditional: the model is named only under a condition, or a kill past the table only on some maps. Optional: a character nothing places, or a reference under a condition the combine made inert (`area_unmappedN`, D3). Unverified: an empty or escaping path, or a model that exists but does not parse. Never fatal: the engine skips what it cannot load, so the build logs Required and Conditional findings as warnings and the rest as info (`c2-pc` `mods_cli`, after recipe validation); nothing is repaired or substituted.
- **Not checked:** pictures and sounds (`pic`, `.TGA`, `.WAV`), models named by files other than `_RES.TXT`, and which animals exist on which map (a Conditional animation finding may name an animal that never spawns there).
- **Cost.** 0.4 to 0.5 s on the largest combination tested (Fallen Kings, Genesis Redux, Triassic MEE, 28 areas); about 50 ms on a small one. Models are parsed only for hunters.
- **Tests.** `tests/resource_check.rs` (12, synthetic, CI): complete game, missing character model, conditional-only model, source prefix / separator / case aliases, missing weapon model, unplaced character, escaping path, a kill past the hunter's table with matching names, a map's own hunter judged on that map only, `hunterFile` selection, one finding for a missing hunter, determinism. `tests/real_resource_check.rs` (3, local assets).
- **Real games.** Fallen Kings alone and combined with Genesis Redux, in both orders: no Required finding; the combine neither adds nor hides a finding of the game's own, and both orders agree. Genuine findings in Fallen Kings' own data, reported and not modified: six animals (#49 `? (Carnivores Fallen Kings beta 3.3)`, Alpha Tanycolagreus, Cetiosauriscus, Fasolasuchus, Iguanosaurus, Tanycolagreus) have `hunterAnim` 23 to 30 on maps whose hunters (`hunterfkpart2`, `3`, `5`, `6`) have 23 or 27 animations; the source plays nothing there either (D2's 17,940 uses compare equal). A model `ANIMALS/1PRIMARKIA//2TE/blank.car` that FK does not ship, under a condition D3 made inert (Optional). Triassic MEE alone, and Genesis Redux in the combination: none. Map Ambient Demo 2 over base + Fallen Kings without the Modder's Edition overlay: 15 Required findings, including the hunter (`hunter1_brach_mosa12.car`, with the base character models and four weapons the overlay supplies); with the overlay: none of those.

### D2 memory follow-up (report only; nothing changed)

- **What loads.** The 3DS plan counts every AI 0 character's model in a hunt's fixed linear memory (`budget.rs` `fixed`; `rules.rs` gives every AI 0 character `Role::Hunter`), the model that hunt resolves. D2 makes a varying game's hunter a character of its own, so a combined game has one hunter per varying game.
- **Measured** (`tests/real_hunter_memory.rs`, source `.CAR` bytes, with the Modder's Edition overlay; cooked sizes need a cook run): Fallen Kings over the base, 12 maps: three hunter models loaded, 8.5 MiB on maps 1 to 8 (5.65 to 8.80 MiB on 9 to 12). On the base's own maps 1 to 5 only the base hunter (1.12 MiB) is referenced by an animal that spawns there: 7.4 MiB loaded and unreferenced; on Fallen Kings' maps 6 to 12 1.25 MiB. With Genesis Redux and Triassic MEE (28 maps): four models, 10.0 MiB, 8.5 to 8.9 MiB unreferenced on the 21 maps outside Fallen Kings' (maps 1 to 5 and 13 to 28), 2.75 MiB on maps 6 to 12. The figures are an upper bound on what a hunt wastes: a hunt picks a few animals, the test counts every animal that spawns there.
- **Why D2's own cost is small.** Before D2 the shared hunter held the varying game's first model's animations (about 8 MB) on every map; D2 loads the map's model instead, on its maps lower, elsewhere the same (+0.1 MB). The 0.2 to 0.3 MiB is that difference. The waste above predates D2.
- **Can unused hunters be left out?** In principle yes, per hunt: a hunter model is needed when a picked animal's resolved `hunterFile` names it, and the first AI 0 character is the fallback for any animal that names none. Not changed here: the trophy room also loads every `Role::Hunter` (`hunt.rs`) and has not been checked for needing it, and `hunterFile` matching by model file does not tell two hunters that share a file apart (D2, Open).
- **For a separate task:** make `Role::Hunter` loading per pick (`budget.rs` `fixed`, `hunt.rs` species filter, trophy room); regression tests: picking a varying game's animal on a base map still loads its hunter; picking only base animals loads one hunter; an animal naming no hunter uses the first; a combined game with two hunters sharing a file; the real-data table in `real_hunter_memory` as the target; on hardware, measure free linear memory per map.

### Platforms

PC, 3DS and Wii U builds read the same combined `Vfs`; the validator only reads it. `cargo test -p c2-cook` (39) passes. The 3DS and Wii U packages were not rebuilt or run on devices; see `testing-needed.md` "C6-R1".

### Still open (separate entries in `TODO.md`)

D4 weapon menu naming and the free extra weapon; Old 3DS hunter-memory optimization; console runtime and hardware validation; P6 contextual species identities; trophy-room positioning conflicts.

## C6-R2: hunter models per hunt on the 3DS

**Scope.** `3ds-ver/c2-3ds` (`rules.rs`, `budget.rs`). PC and Wii U load paths, the cooked pack format, `INFO.TXT` and the cooker's figures are unchanged.

### What the figures actually were

- **Source bytes are not memory.** The 7.4 to 8.9 MiB of C6-R1 are source `.CAR` bytes. The cooker (`C2COOK_DEBUG=1`, Fallen Kings over the base, Old 3DS target) cooks each hunter's animations down (`hunterfkpart1.car` 6.9 to 1.8 MiB, `part5` 4.0 to 1.0 MiB) and reports per hunter model: linear memory 227 KiB (sounds 219, textures 8), main memory 1.0 to 2.4 MiB.
- **Linear memory** (what the plan spent on every AI 0 character in `fixed`): about 0.22 MiB per hunter, so 0.7 to 0.9 MiB for the three or four hunters of a combined game. That is what this change can return.
- **Main memory.** `heapbase.AREAn` (`area_heap_bare`) is the area's loading peak, and measured the same (24576 KiB) with one hunter and with all of them on every map of both combinations: the hunters' animations are loaded after the area's peak and stay under it. The plan never charged a hunter's main memory, and still does not (`take` charges a hunter's linear memory only). Whether the unloaded hunters free real main memory on a device is not measured; charging `heap.m:` for them was tried and reduced the dinosaur counts on heap-bound maps by about half, so it was not kept. A main-memory figure for hunters needs a device measurement first.
- **Loaded versus resident.** All hunter models were loaded (`Role::Hunter`: `species_with` keeps the `.CAR`), so the unused ones were resident, not only estimated. They are no longer loaded when no animal of the hunt needs them.

### The loading policy

A hunt (`plan`, planned packs with `hunting` true) loads:

1. **The first AI 0 character, always.** `c2_core::game::death::kill_hunter` takes it for a death with no killer (drowning, falling) and for any killer that names no loadable hunter, and `.unwrap_or(0)` follows it. Dropping it would change which model a non-animal death shows.
2. **For each animal the hunt loads** (picks, variants, secrets, ambient, aquatic, brachiosaurs), the hunter its kills play on: `HuntRules::hunter_of`. That repeats the game's rule: the first AI 0 character whose model file equals the animal's resolved `hunterFile` (trimmed, quotes removed, compared without case), else the first AI 0 character. The animal's `hunterFile` is read from the hunt's resolved tables, so the area and time overrides (D2, D3) are already applied. Of two hunters with one file, the first is the one the game finds, so it is the one loaded.

The cost is charged in `Spend::take` when the animal is loaded, so a hunt that needs a second hunter pays for it before the pick's floor is decided, and a hunt the memory refuses reports the hunters of its cheapest picks only. The hunters of a combined game with one AI 0 character, and a pack without tables (no `hunterFile` to read), load exactly the first, as the game uses it.

Provenance: `hunter_of` works on characters (indices into the hunt's `_RES.TXT`), not on file names alone. The file name is only the join the game itself uses for `hunterFile`; two characters sharing a file are told apart by index, and D2's grouped-category licences, character provenance and animation tables are not read or changed.

### Not changed, on purpose

- **A hunt without the plan** (survival, a pack without the figures, `hunting` false) loads every hunter as before.
- **The trophy room** loads every hunter and the species on display (`hunt.rs`, `trophy_room`). It plays no kill (`kill_hunter` runs only in a hunt), so it probably needs none or one, but that is not verified and its models are not reduced here. Separate task: a trophy-room policy, with the room's sound and animation use checked first.
- **The cooker's area figures** (`area_heap`, `heapbase`, the "over the budget" warning) still count every hunter present on a map. They are conservative.
- **Deduplicating identical hunter meshes and merging animation tables** were evaluated and not pursued: the hunters of a game differ by animation data (D2), a shared mesh would need a new runtime/cooked layout, and the saving per hunter is 0.22 MiB of linear memory.

### Results (Old 3DS target, `c2-cook --plan`, same packs before and after)

The packs: the base with Fallen Kings (12 maps, 559.6 MiB cooked) and with Fallen Kings, Genesis Redux and Triassic MEE (28 maps, 1139.3 MiB cooked); cooked sizes are the same before and after. Each map is planned for one pick (the costliest) and for the three costliest picks. The figures are the plan's, not a device's.

| Metric | Before | After | Difference |
|---|---|---|---|
| Hunter linear memory per hunter model | 227 KiB | 227 KiB | none |
| Hunter models loaded, base animals only | all (3 or 4) | 1 | -2 or -3 (by the tests, `hunter_tests.rs`; real packs not instrumented) |
| Estimated linear memory, one pick, base + Fallen Kings, all 12 maps (spare) | | | 0.0 MiB (the pick names a hunter the map loads anyway) |
| Estimated linear memory, one pick, four games, 28 maps (spare) | | | +0.17 MiB mean, +0.3 MiB at most; 21 maps gain, 0 lose |
| Available creature picks (cap), one pick, four games, 28 maps | plan's totals | +52 in all | +2.5 per gaining map; none lose |
| Available creature picks (cap), one pick, base + Fallen Kings, 12 maps | plan's totals | -10 in all | 3 maps lose 2 to 4 |
| Available creature picks (cap), three costliest picks, four games, 28 maps | plan's totals | +26 in all | 8 maps gain, 18 lose (up to 3 of 44) |
| Estimated heap | unchanged | unchanged | none (not charged, see above) |
| Cooked package size | 559.6 / 1139.3 MiB | same | none |
| Animation mismatches | 0 | 0 | the resolver is the game's own (`hunter_of` tests); D2's 17,940 comparisons are in `tests/real_hunter_models.rs` and were not re-run through the plan |
| Measured allocations, free memory, frame rate | unverified | unverified | needs an Old 3DS |

The creature-pick decreases on heap-bound maps were first explained as a slot's first character fitting where its cheapest had been used; that explanation was not supported (see C6-R3A). A model key shared by a hunter and an animal was accounted differently depending on which loaded it first; on the packs tested it does not occur in any plan (C6-R3A). The cause of the C6-R2 capacity swings is therefore not established. The figures above are estimates of the plan, not measurements.

### Regression coverage

`c2-3ds/src/hunter_tests.rs` (synthetic, in `c2-cook`'s test run, 10): one required hunter; none beyond the first; two named hunters; an unresolved name; names in another case and quotes; two characters with one file; the same animal naming another hunter by map or time; a pack without tables; a refused hunt; a hunt without the plan; exact linear figures for one, two, and two-sharing-one hunters (`fits` flips at the byte); and a check of every loaded animal's hunter against a copy of `kill_hunter`'s rule. With `hunters_for` made to return every hunter (the old behaviour) eight of the ten fail.

### Not covered / unsupported

- Context-only AI 0 characters beyond what `hunterFile` names, and any other use of a hunter model that is not a kill, are assumed absent: the only reader of the hunter species in `c2-core` is `kill_hunter`.
- The cooker's heap base is taken with every hunter present; a hunter whose main memory matters is not charged per hunt (see above).
- A hunt on a pack cooked before this change plans the same way (the figures it reads are unchanged); no re-cook is needed.

## C6-R3A: a model key shared by a hunter and an animal

**Scope.** `3ds-ver/c2-3ds/src/budget.rs`, `hunter_tests.rs`, and a `C2COOK_DETAIL` mode in `c2-cook --plan`. Selection priorities, the hunter policy of C6-R2 (first hunter, per-animal hunters, `hunterFile` resolution, D2/D3), atomic candidate rejection and the resource limits are unchanged.

### Cause

`Spend` tracked loaded model keys in one list. A key's main memory was charged only when the key was not in that list, and a hunter's key joined the list with linear memory charged and main memory not. So an animal whose model key equals a hunter's (e.g. a `BLANK` model used by an AI 0 character and an animal variant) paid its model's main memory only if the animal got there before the hunter: the first hunter's key (in the list from the start), or a key a hunter had brought, made the animal's model free of main memory. The accounting depended on which character introduced the key. A second defect of the same kind: an animal whose own `hunterFile` resolved to its own model key was charged that model's linear memory twice, and a refused hunt reported a key shared by a hunter and a pick twice in linear memory.

### Invariant

- **Linear memory** of a model key is charged once, when any character first loads it.
- **Main memory** of a model key is charged once, when an animal first loads it, whether or not a hunter already had the key. A hunter alone is never charged main memory (unchanged from C6-R2).

Accounting is therefore the same in any order of introduction, and no resource is charged twice.

### What this does not establish

- The area's `heapbase` figure is the area's loading peak, measured equal with one hunter and with all (C6-R2). That is a peak during area loading, not proof that hunters hold no resident main memory afterwards. Hunters' resident main memory is unknown and remains uncharged; no speculative charge was added.
- Whether a model shared by a hunter and an animal occupies main memory once or twice on a device is unknown. The policy charges the animal's model once, as an animal's model; this is an estimate.
- All figures are the plan's estimates (`c2-cook --plan`, `pack_info`), not hardware measurements.

### Results (Old 3DS target, same inputs before and after)

Packs: Fallen Kings + Genesis Redux (`d2-fkgr.c2pk`) and Fallen Kings + Genesis Redux + MAD2 (`c6/cook-fkgrmad-o3ds.c2pk`). The original C6-R2 packs were not available as such; these are the packs in the local testing directory.

Every area, every single pick and every pair of picks (39,125 and 39,188 plans): loaded hunter sets, creature limits, fit, and linear and main memory used are identical before and after (`C2COOK_DETAIL=1`). The FK + GR plans load the first hunter alone in 480 plans and a second hunter in 38,644; the MAD2 plans load the first alone. No plan loads an animal on a hunter's model key, so the corrected case does not arise on these packs and there is no change in creature capacity or memory. Characters sharing a key with a hunter exist on the maps (the `BLANK` key on the FK maps) but only as unloaded variants. Selections near a budget edge keep their sensitivity: a few KiB of main memory moves a pick's limit by one animal, as before. The earlier capacity swings of C6-R2 are not reproduced by this change and not explained by it; they stay unattributed.

### Regression coverage

`hunter_tests.rs`, 7 new tests: an animal on the first hunter's key pays its model's main memory; a key costs the same whichever character loaded it first (exact byte limits in linear and main memory); an animal naming its own model as hunter pays it once; a main-memory-constrained hunt places exactly what the shared key leaves; planning is deterministic; a rejected candidate leaves the plan state unchanged; a refused hunt counts a shared key once. With the previous `budget.rs` five of them fail. `a_pack_without_tables_keeps_every_hunter` is renamed `a_pack_without_tables_loads_only_the_first_hunter`.

## D4: weapon menu fidelity and unlisted weapons

**Scope.** `c2-mods`: `standalone/game.rs` (`Combined::weapons`, `add_menu`, `finish_weapons`), `standalone.rs`, `pack::build_with` (`split_unlisted_weapons`). Recipe and save formats, weapon definitions, ammunition, firing behaviour, hunter, character, trophy and radar code are unchanged.

### Defect (C6 audit)

Two behaviours of the standalone combine were not source behaviour:

1. A standalone weapon's combined menu entry was built from its **`_RES.TXT` block's** `name` (plus `power`, `prec`, `loud`, `rate`), not from the game's own `_MENU.TXT` block. A game whose menu names a weapon differently showed the definition name: Genesis Redux's menu 'OU Shotgun' appeared as 'Shotgun', Fallen Kings' 'Tactical Rifle' and 'Tactical Shotgun' as 'Tac Rifle' and 'Tac Shotgun'.
2. Every `_RES.TXT` weapon of a standalone became a menu entry, priced by `_MENU.TXT`'s `weapon` line at the same index, or **0 when the menu has none**. Fallen Kings' `_RES.TXT` defines nine weapons and its menu lists eight; DP12 Pitbull became a selectable, free 15th weapon of base + Fallen Kings.

Neither was authored intent: both come from the combiner reading `_RES.TXT` where the engine reads `_MENU.TXT`.

### Source semantics

- **Definition, menu entry, resources are three things.** A weapon *definition* is a `_RES.TXT` `weapons` block. A *menu entry* is the k-th `weapons` block and k-th `weapon` price of `_MENU.TXT`, paired by position with the k-th definition (`MENU/PICS/WEAPON<k+1>.TGA` and `MENU/TXT/WEAPON<k+1>.TXT` are that entry's picture and text). *Resources* (`file`, `pic`/`pic1`, `picc`, `bModel`, sounds) are named by the definition and have no menu number.
- **Display name, price, order, stats** are the menu block's and price lines'; the definition's `name` is internal (recipe rules, `Name #n`, reports).
- **A definition past the menu's list** is defined and loaded with the game, never offered, and is not marked locked by anything in the source. The engines (original, MEE, `c2-core`) only offer menu entries; Fallen Kings ships its DP12 Pitbull exactly so. Whether the author meant it as unfinished, retired or locked is not recorded, so none of these is assumed.
- **Other references to an unlisted weapon** are not established either way: no weapon key appears in Fallen Kings' character sections, but the definition is kept in full so any reference by name or `Name #n` (recipe rules) still resolves. A remembered hunt stores weapon picks by menu name, so an unlisted weapon is never in one.

### Rule

- A standalone's weapon is **listed** when its `_RES.TXT` index is below its own menu's weapon count. A listed weapon gets the menu block its game wrote (name, `power`, `prec`, `loud`, `rate`) and the game's price at that index, and its numbered menu files follow it as before.
- An **unlisted** weapon (index at or past the menu's count) gets no menu entry, no price and no `WEAPONn` menu files; its definition, with its model, ammunition, chamber and projectile files under the game's prefix, is kept. Shared-weapon detection (same name and model) applies to unlisted weapons too.
- **Order.** The engines pair the menu's k-th weapon with the k-th definition, so unlisted definitions are written after every listed one: the combine appends them at the end (`Combined::finish_weapons`), and `build_with` takes the combined game's trailing unlisted definitions (those past its `_MENU.TXT`'s list) out of the add-on merge and appends them again after it. An add-on's added weapon (Map Ambient Demo 2's Speargun) therefore lands at the menu's next number, ahead of the unlisted definitions, and C1's rule that a menu addition must be the menu's next entry is satisfied. Before D4 an unlisted definition in the middle of the list would have made every later menu entry name the wrong weapon.
- **Matching** is positional and by source-local index, never by display name.
- `c2-pc recipe`: no recipe key lists a weapon, offers an unlisted one or restricts the selection. `weapon_rules` (`allow_tranq`, `allow_trophy` by definition name) and `[recipe.skip] weapon` (removes a weapon) are unchanged and still reach an unlisted definition by name. **Not added:** a way to expose an unlisted weapon from a recipe. A future `[recipe.weapons]` key would have to say which definition (`Name` / `Name #n`), its menu name, price and picture, and where it goes; D4 does not create that format.

### Intentional deviations

- The merge report lists each unlisted weapon ("defined but not on its menu: kept with its files, not offered") and "In all" counts the unlisted separately.
- An unlisted weapon's own `MENU/PICS/WEAPONn.TGA` and `MENU/TXT/WEAPONn.TXT` (Fallen Kings' `WEAPON9`) are not copied, because their number belongs to no combined menu entry. A recipe that later exposes the weapon supplies them.
- Add-on `_RES.TXT` changes read against the base game's own weapons (C2) cannot modify an unlisted weapon by position. One of the same name would be added as a new weapon. No local add-on does this.

### Results (real games: base = original game + Modder's Edition, as in C1/C2)

| Weapon (source) | Before | After |
|---|---|---|
| Genesis Redux OU Shotgun | menu 'Shotgun' | menu 'OU Shotgun' at the price of its own menu line (100); `_RES` name 'Shotgun' |
| Fallen Kings Tactical Rifle, Tactical Shotgun | 'Tac Rifle', 'Tac Shotgun' | 'Tactical Rifle', 'Tactical Shotgun' |
| Fallen Kings DP12 Pitbull | menu weapon 15 at price 0 | defined (last `_RES` weapon, model/ammunition/projectile intact), not offered |
| Map Ambient Demo 2 Speargun | menu weapon 16 (base + FK), 24 (base + FK + GR), price 80 | menu weapon 15 (base + FK) or 23 (base + FK + GR, either order), price 80, its model, `BULLET6`, `harpoon2` and numbered picture and text; `_RES` position before the unlisted tail |
| Fallen Kings Camo Pistol | distinct | distinct from the Speargun, its own `BULLET6` icon, picture and text |
| Genesis Redux Rifle | distinct | distinct from the base's Rifle and every other weapon |

Menu weapon counts: base + FK 15 → 14 (+1 defined, unlisted); base + GR 14 → 14; base + FK + GR (both orders) 23 → 22 (+1 unlisted); each with Map Ambient Demo 2 +1. Every listed weapon's definition, model, price, picture and text were checked by `tests/real_weapon_merge.rs`, which is updated for the new layout (the menu's authored names; an add-on's weapon at the menu's next number; unlisted definitions byte-identical at the end).

### Audit of the other local games (Phase 8)

Menu names differ from definition names in Anachronous (six), Triassic MEE (two), Dangergrounds (three), Enchanted (five) as well; all now keep their menu names. The only game whose menu lists fewer weapons than its definitions is Fallen Kings (the JPHL Wii U probe copy lists four fewer; its main copy is consistent). Enchanted's "Survive Mode" copy lists six menu weapons for one definition; the combine adds the definitions it has and invents no entries. No duplicated entries or zero prices from missing menu metadata were found otherwise; no entry points at another weapon's definition once the order rule above applies.

### Compatibility

No recipe, save, `SPECIES.TOML`, ID or pack format change. A build that exposed DP12 now lists one weapon fewer: a remembered hunt keeps every pick whose name still exists. The console cookers read the combined game as before (`c2-pc recipe build` → `c2-cook`; the combine and its menu are shared by PC, 3DS and Wii U). The unlisted definition is read like Fallen Kings' own, where `_RES.TXT` already has one more weapon than the menu. Cooking succeeds; running combined games on the console is hardware-pending (`testing-needed.md`).

### Tests

`c2-mods` `tests/weapon_menu.rs` (7, synthetic; six fail on the pre-D4 code): authored names and prices; an unlisted weapon's definition, model, ammunition and report line, and no picture shown over another weapon; both standalone orders (same-named Rifles, each menu weapon with its own definition, price, picture and text, unlisted last); an add-on weapon at the menu's next number before the unlisted tail; no menu pictures or texts; an unlisted weapon whose model is missing; a recipe weapon restriction on an unlisted weapon. Updated: `real_weapon_merge.rs`, `real_menu_merge.rs`.

## C6-F1: release corrections

Corrections from the final C6 audit. No recipe, save, pack or registry format changes; no gameplay changes on the PC or 3DS.

### Wii U weapon menu

- **Defect.** `wiiu-ver/perf-probe/src/install.rs` listed `_RES.TXT`'s weapon definitions and used the menu only for their names, so a definition past `_MENU.TXT`'s list was offered under its definition name (D4's unlisted weapon). The eight-weapon cap hid it wherever at least eight weapons are listed. It also fed the survival weapon pick, which goes by name: an unlisted "Shotgun" could be chosen.
- **Rule.** The Wii U offers menu entries, in menu order, as the PC and the 3DS do: the k-th is `_RES.TXT`'s k-th definition, with `WEAPONk` picture and text, and the console's cap of eight is applied to that list. An empty menu name falls back to the definition's name, as before. `hunt_setup::load` carries offered weapons only, whatever bits the choice holds; unlisted definitions stay in the hunt's rules.
- **Menu entry without a definition.** The Wii U does not offer it (as before this change): nothing can be carried for it, and picking only it would fail the hunt load. The PC and 3DS menus list such an entry; the standalone combine writes none (D4).
- **Prices.** The Wii U setup shows and charges no weapon prices (unchanged). The authored prices are in `Install::rules.menu`, at the same positions.
- **Tests.** `c2-mods` `tests/wiiu_weapon_menu.rs` runs the console's `install.rs` and `hunt_setup.rs` over synthetic games, single and through the real combine and add-on merge (fixtures now shared in `tests/weapon_fixtures/`): each offered weapon alone and all together carry the model at that position; four of its five tests fail on the previous code (the fifth holds the definition-less entry behaviour). `c2-core` `wiiu_menu` `saved_picks_never_reach_a_weapon_the_menu_does_not_list` also fails on it. `c2-mods` now has `c2-core` (`portable-load`) and `libm` as dev-dependencies for this.

### Resource diagnostics: mixed condition headers

- **Defect.** `resource_check` made any finding under a header containing `_unmapped` Optional. The engine needs one matching word of each kind a header names (`mee::applies`), so `overwrite area2 area_unmapped9` applies on area 2 and its missing model matters there. It also judged only the innermost header, so a block inside an inert one was reported Conditional.
- **Rule.** A finding under conditions is Optional only when an `_unmapped` word is involved and no hunt (area, time, every slot picked) meets all the enclosing headers at once, as `mee::applies` reads them. Otherwise it is Conditional. Headers without inert words are classified as before, including ones no listed area meets: the checker does not downgrade on area counts. Nothing is suppressed, the stored headers (D3) and the finding's `condition` (innermost header) are unchanged, and the order stays deterministic.
- **Trophy room.** The trophy room applies every block, inert ones included. A model missing only there is still Optional, as before; the severity says nothing about the room.
- **Tests.** `tests/resource_check.rs`: valid-only, inert-only, mixed, multiple kinds, nested headers, weapons, ordering; four of the five new tests fail on the previous code.

### Wii U Clippy step in CI

- **Defect.** The step C6-R1 added (`clippy ... -- -D clippy::if_same_then_else`) could not pass: `not_unsafe_ptr_arg_deref` is deny by default and reports the 72 `extern "C"` findings C6-R1 left in place, so the job stopped before its portable C tests. Reproduced on an unmodified copy of the previous commit.
- **Fix.** The step allows that one lint (`-A clippy::not_unsafe_ptr_arg_deref`). `if_same_then_else` and every other deny-level lint still fail it; the FFI functions are unchanged.

### Real-data reporting

- **Defect.** A test with several cases skipped some with its own message and counted as executed: `real_hunter_models` (Triassic MEE), `real_addon_identity_probe` (each add-on and overlay), `real_menu_merge` (overlay cases), `real_weapon_merge` (other add-ons), `real_addon_fullres` (whole-game add-ons, which also passed over a present add-on that failed to load). Some tests did not check for the base game and failed, not skipped, without it. The condition-word scan passed with no game to scan. CI piped the report to `tee` without `pipefail`, so its exit code was lost.
- **Rule.** `real_data::Cases` counts the cases of a test: a missing one prints `C2-REAL-PARTIAL`, and none run is a skip. Under `C2_REQUIRE_REAL_DATA` both fail the test, after the available cases have been checked. A present add-on that fails to load fails the test. `tools/real_data_report.py` runs each test on its own and reports executed in full, partial, skipped and failed; failures always exit non-zero, `--require` refuses partial and skipped, and it drops `C2_PROBE_REPORT_ONLY` and `C2_CTX_BASELINE`, which turn checks off.
- **Counts.** The total is still one per test; a partial test is not split or removed.
- **Not covered.** The condition-word scan asserts only that each game parses. Asset-gated tests outside `c2-mods` `real_*` (see `DEVELOPMENT.md`) are not counted.
- **Tests.** `tools/test_real_data_report.py` (CI) over synthetic runs. The reporter was also run over disposable trees with no assets and with partial sets (none failed; `--require` refused them).

### Found during verification, not changed

Both predate these corrections (reported on a combined base + Modder's Edition + Fallen Kings + Genesis Redux + Map Ambient Demo 2 game) and are corrected in C6-F2 and C6-F3.

- **Weapon conditions are not renumbered.** The standalone combine moves `areaN` / `charN` headers on characters (D3) but not on weapon blocks. Fallen Kings' per-map weapon models (`overwrite area4` to `area7`) keep their numbers while its maps become 6 to 12: its alternative models load on the base's maps 4 and 5 and on its own first two maps, and its fourth to seventh maps load the default. Seen in Wii U host hunts of the cooked install; the combined `_RES.TXT` is the one every platform reads.
- **Wii U model slots.** Every character of a picked menu class is loaded. Four of the largest class picks, with eight weapons, load 72 models against the actor atlas's 63; `c2_actor_atlas` then fails and `main.c` stops the app (`OSFatal`). Host load only, not run on a console. `c2-core` `wiiu_install::installs_open_and_hunt`, which picks everything, fails on such an install for this reason.

## C6-F2: weapon conditions in combined games

**Scope.** `c2-mods` (the standalone combine, `[recipe.skip]` of base parts, the add-on weapon merge). No recipe, save, pack or registry format change; the runtime reads weapon conditions as before.

### Defect

The combine renumbered the `areaN` / `charN` words of characters, hunters and tables (D3) but copied weapon blocks with only their file names changed. Their words then named other games' maps: Fallen Kings' `overwrite area4` to `area7` weapon models (its eight listed weapons) loaded on the base's maps 4 and 5 and its own first two maps, and its fourth to seventh maps got the defaults. Triassic MEE's `area7` / `area8` models were misplaced the same way. Measured by `tests/real_weapon_conditions.rs` before the change: 2,316 of 12,441 weapon / map / time / pick contexts differ from the source.

### Rule

- A standalone's weapons, listed and unlisted, get the same treatment as its characters: words of left-out areas and slots are dropped (a block left with none of a kind goes), the rest are renumbered at any depth, and a word the game has nothing for is made inert (`area_unmappedN`), reported with the characters'.
- `[recipe.skip]` of base parts renumbers the kept base weapons' words.
- The base's own weapons keep their numbers when standalones follow; a word past the base's maps or huntables is made inert and reported. No local base has one.
- An add-on's weapon (added or changed) over standalones: a word naming a map past the base's is made inert and reported (the area table's rule, C5-C). Over the base alone it stays as written. Its `charN` words are not changed, like its characters'.
- **Sharing.** A weapon with an earlier one's name and model is shared only if it has no condition of its own, and the earlier one has none, or comes from another source and has only conditions that name maps (which never hold on this game's). Otherwise it keeps its own definition and menu entry, after the earlier one, so `Name #n` numbers do not move. Before, the later game's conditions were lost, and an earlier time or pick condition applied to it. No local combination has such a pair (menus and weapon counts are unchanged on every one built).

### Results (real games)

Old and new builds of the same sources differ only in weapon condition headers of `_RES.TXT` (31 lines with Fallen Kings, 40 with Fallen Kings and Triassic MEE; Genesis Redux alone is byte-identical; reports and the pack key follow). Parity: 0 of 12,441 contexts differ. The PC render of the Camo Pistol shows Fallen Kings' fourth-map model on its own map (combined 9) and the default on the base's map 4; the old build showed them the other way round. Wii U host hunts of the cooked install load each map's resolved model.

### Tests

`c2-mods` `tests/weapon_conditions.rs` (7, synthetic, CI; all fail on the previous code), `tests/real_weapon_conditions.rs` (local assets, in the real-data report). The header helpers moved to `standalone/conditions.rs`.

### Found, not changed: the 3DS pack holds one model per weapon

`c2-cook`'s 3DS target cooks each weapon's top-level model, with its texture (`C2RS/WPN<i>.TX`) and sounds stored by weapon number. A model that only a condition names is not in the pack, so on those maps the 3DS has the weapon without its view model. This holds for Fallen Kings alone as well as combined (4 maps, 8 weapons), before and after this change; the combined pack now misses them on the right maps. The Wii U install and the PC have every model. Correcting it needs per-model weapon entries in the cooked pack, a 3DS loader and memory-plan change, and hardware validation.

## C6-F3: Wii U model capacity

**Scope.** `wiiu-ver/perf-probe` (`hunt_setup.rs`, `menu.rs`).

### Defect

The actor atlas holds 63 models. The loader trimmed ambient animals, roamers and secret animals to fit but never the picks, and a menu class loads every character behind it. A hunt needing more reached `c2_actor_atlas`, which fails, and `main.c` calls `OSFatal`.

### Rule

- What a hunt cannot do without is counted before loading: carried weapons, the muzzle flash, and each hunter, picked animal and displayed trophy whose model file is present (ambient animals still give way).
- Over 63, the hunt is refused. The menu says "Too many animals for one hunt: pick fewer" on the animals page and does not start; `hunt_setup::load` returns -25 as a backstop, which the title explains. Picks are never trimmed: a hunt with fewer species than chosen would be a different hunt.
- A survival loads every class, so on a large enough game it is refused ("Too many animals in this game for survival"). It could not start before either. Loading only a survival's roster would make it available; not done.
- A model file that exists but cannot be read is counted, so such a game can be refused one slot early.

On the cooked combined game above, 8 or 9 of the 24 menu entries (in menu order) fit with eight weapons on each of the 12 offered maps.

### Tests

`c2-mods` `tests/wiiu_capacity.rs` (6, synthetic: exact boundary, two classes, weapons and muzzle flash, ambient animals, a missing model, survival; four fail on the previous loader, two guard against false refusals) and `c2-core` `wiiu_menu` `a_pick_too_big_for_a_hunt_is_refused_on_the_menu` (fails on the previous menu). `wiiu_install::installs_open_and_hunt` now expects the refusal and hunts the most that fit. Not run on a console or Cemu.


## C6-F4: 3DS weapon models by hunt

**Scope.** `c2-cook` (`pack_weapons.rs`, `--check`, `--plan`), `c2-3ds` (pack reading, hunt load, sound, view model, memory plan), `c2-core` `load::weapons_from`, `c2-formats` (`mee::reachable`, `cooked::write_pack_sharing`). No change to saves, recipes, `_RES.TXT`, the weapon menu, PC or Wii U. Corrects the finding under C6-F2.

### Cause

The cooker read a Modder's Edition `_RES.TXT` once (area 1, day, every slot picked) and cooked only the file each weapon named there, with its texture, sounds and figures under the weapon's number. The app resolves the same `_RES.TXT` for the hunt being loaded, so where a weapon's block names another file it asked for a model the pack did not have. The weapon then had no view model, no sounds, and animation lengths of zero (`WeaponAnims::default`), and the hunt was charged for the other model. Fallen Kings (8 weapons, its maps 4 to 7), Triassic MEE (times of day and maps 7 and 8) and Dangergrounds (maps 2 to 6) do this, alone or combined.

### Source semantics (local games)

Weapon blocks condition their model on the area and the time of day only. None uses a pick (`charN`; synthetic tests cover it). A model file carries mesh, texture, animations and sounds, so those change together. A weapon's menu name, picture and text go by its number and do not change.

| Game | Weapons with another model | Condition and file |
|---|---|---|
| Fallen Kings | Camo Pistol, Flechette Gun, Revolver Rifle, Tac Rifle, Scout Rifle, Tac Shotgun, VENOM, Blunderbuss | areas 4, 5, 6, 7 take `…pt2`, `…pt3`, `…pt6`, `…pt5`; VENOM takes `pt2` on both 4 and 5 |
| Triassic MEE | all eight | dawn `red/…` (six weapons), night `white/…` (those six and G-LAR), areas 7 and 8 `central…` (all eight; written after the time blocks, so it wins there) |
| Dangergrounds | all nine | per-weapon files on areas 2 to 6, several shared between a weapon's areas |
| Original game, Genesis Redux, Map Ambient Demo 2 | none | |

Combined area numbers follow C6-F2: after the original game's five maps, Fallen Kings' 4th to 7th are 9 to 12 (17 to 20 after Genesis Redux), and Triassic MEE's 7th and 8th are 12 and 13 (19 and 20 after Fallen Kings).

One condition changes firing without a model: Triassic MEE's FN-FAL sets `optic`, `recoil`, `land_power` and `land_veloc` on area 9, which its menu does not list (inert in a combined game, D3). The app's resolver applies such values per hunt as before.

### Options

- **A model per area, chosen at cook time.** Rejected: conditions also name times of day and picked animals, so area copies miss cases and repeat the rest.
- **A table in the pack from (area, time, weapon) to a model.** Rejected: picks would still need resolving, and it duplicates what the app's resolver already answers, with the chance of disagreeing with it.
- **Each distinct model packed once, found by the file name the rules give** (chosen). The app already resolves the rules per hunt with the code PC uses, so no condition is stored or re-implemented. This is how animal models work.

### Rule

- A weapon's own entries are unchanged. Every other file its block can name on a packed area at any time of day, with every slot picked (`mee::reachable`; picking more only makes more blocks apply), goes in once as `C2RS/WALT<n>` with its texture, sounds and `cost.walt<n>` / `heap.walt<n>` (docs/FORMATS.md).
- A block for a map the pack lacks, or for a word made inert (`area_unmappedN`, D3), names nothing.
- A file the game lacks is not packed and nothing stands in for it: that hunt has the weapon without a view model, as on PC. The cooker prints the PC build's missing-model findings for weapons.
- A hunt loads, and the memory plan charges, one model per carried weapon: the one its rules name. Other models are never loaded.
- Entries of other models that match an earlier entry byte for byte are stored once (`write_pack_sharing`); packs without other models are written as before.

### Compatibility

`pack` stays 5: the change only adds entries and `INFO.TXT` lines.

| | Pack from before | Pack with other models |
|---|---|---|
| App from before | unchanged | plays as the older pack did (it reads weapons by number; the other models are under names it never asks for) |
| This app | read as before; those maps still lack the view model until recooked | every model |

Games whose weapons keep one model cook to the same bytes as before.

### Memory (Old 3DS)

Resident weapon memory is one model per carried weapon, as before, and the loading sequence is unchanged. On every local game the other models' linear and main figures equal their weapon's own, so no hunt plan changed. A model that differs in size is charged as it is; a hunt that then does not fit is refused by the plan (`budget_tests`). Not counted by the plan, as for every entry: the pack index, which grew by up to 324 entries on these games.

### Results (real games, Old and New 3DS targets)

Eighteen games, built from local installs (`tests/real_weapon_models.rs`): Fallen Kings, Triassic MEE and Dangergrounds alone; the original game with each; Fallen Kings with Genesis Redux or Triassic MEE in both orders; Triassic MEE as an add-on over Fallen Kings; Fallen Kings and Genesis Redux in both orders with the Modder's Edition overlay, and with Map Ambient Demo 2 added both with and without that overlay; and an 89-area combined install. Add-ons are merged over the combined games as `c2-pc recipe build` does it. For every area, time and pick (none, slot 0, all) and every weapon, the model, texture and sounds the app selects were compared with those cooked from the file the rules name.

- 254,754 contexts in 36 packs. 2,880 name a file the game lacks, all in the two Map Ambient Demo 2 games without the overlay (the add-on points four of the original weapons at the overlay's models). Of the other 251,874, 22,770 differed before (all no model) and none after.
- Pack growth: 0.2 to 1.0 MiB where only Fallen Kings has other models (they differ by skin, so their meshes and sounds are stored once), 7.9 to 18.2 MiB with Triassic MEE or Dangergrounds.
- Every entry and `INFO.TXT` line of the older cooker's pack is unchanged. `--plan` output is identical, including the Old 3DS hunts it refused before.
- The costliest single weapon model takes 676 KiB linear and 2.3 MiB main memory on the Old 3DS target, 700 KiB and 4.3 MiB on the New.
- The original game, with the Modder's Edition overlay, and Genesis Redux alone cook byte for byte as before. So do Wii U installs (the original game, and combined with Genesis Redux and Fallen Kings).

The comparison reads each pack's own `_RES.TXT`; that a combined game's rules name what each source's name is C6-F2's test.

### Tests

`c2-cook` `tests/weapon_models.rs` (7, synthetic, CI: through the cooker binary, read with the app's `rules.rs` and `pack_info.rs`; six fail with the older cooker, the seventh asserts single-model games are unchanged), `budget_tests` (the charge at the budget boundary), `c2-formats` (resolver coverage, shared entries).

### Found, not changed: an add-on merged over an already combined folder

Passing Map Ambient Demo 2 to `c2-cook --mod` over a folder that `c2-pc recipe build` had combined replaces the combined game's 7th weapon with its Speargun: without the combine's record, the add-on's weapon number is read as that game's. A recipe listing the add-on appends it. The character form of this is under ADDON-FULLRES. Such a merge is refused since C6-F5.

### Not established

Nothing has run on a console or emulator: view models, sounds and animation on the affected maps are unverified there.

## C6-F5: add-ons are not merged over a built game; 3DS pack compatibility

**Scope.** The shared add-on merge in `c2-mods` (used by `c2-cook`, `c2-pc` and the launcher) and the cooker's usage text. No recipe, save, pack or registry format change.

### Cause

An add-on is read against the base game it was made for: `_RES.TXT` entries by name, then position, and menu files by number. The combine passes that base's boundaries to the merge (`Built`, through `add_on_sources`: weapons, characters, menu, areas, tables). A written folder does not hold them. `c2-cook --mod`, `c2-pc mod build` and `play --mod`, and a recipe without standalones merged straight over whatever folder they were given:

- Over a combined game (base and Fallen Kings, real files), Map Ambient Demo 2's Speargun replaced Fallen Kings' Camo Pistol as weapon 7. The cooker wrote the pack and exited successfully.
- Over a folder built with one add-on (synthetic), a second add-on's weapon replaced the first's. Given together over the base game, both are appended.

The launcher does neither: with standalones it runs `c2-pc recipe build` and cooks that folder without add-ons, and otherwise passes all add-ons together over the base and overlays.

### Options

- **Make the direct merge keep identities.** Rejected: it needs a record the folder does not hold, so a new stored format and a second path for the combine's add-on rules.
- **Refuse, naming the supported route** (chosen).

### Rule

- A base folder is a built game when an animal's model is under `MODS/` (a combined game; an add-on's own hunter model there has `ai` 0 and does not count), or its `MERGE_REPORT.md` lists add-ons in the load order. Each base and overlay folder is read on its own, so an overlay cannot hide one.
- Merging add-ons over a built game is refused (`ModError::CombinedBase`), before anything is written. This includes a built game used as the base of a further combine that then adds add-ons.
- Unchanged: the combine's own add-on merge, add-ons over a base game and its overlays, a built game without add-ons given, a folder built from a recipe with no add-ons, and `--overlay`. An overlay is a raw copy: its files, `_RES.TXT` included, replace the game's by design, and it is not guarded.
- Recognition is by content. A folder assembled by hand with neither mark is merged as before; so is a built folder whose report was removed and which has no `MODS/` animal. A combined game passed around as a game of its own now takes add-ons only through a rebuild.

### 3DS pack compatibility (C6-F4 entries)

The pack version stays 5. Checked with the reader sources (`pack_info.rs`, `rules.rs`, the shared loader and file index) built from `v0.7.1`, from the `v0.8.0` tag and from this tree, over packs of base and Fallen Kings and of base and Triassic MEE cooked by this tree, by the cooker before C6-F4 and by `v0.7.1`. For every weapon of every area, time and pick (1,620 and 1,638 contexts) they compared model, texture, sounds, animation timings and memory figures, and the sound entries a sound load lists:

| App | Pack | Result |
|---|---|---|
| `v0.7.1`, `v0.8.0` | with other models | identical to the same app reading either older pack |
| this | older (either cooker) | identical to the old readers |
| this | with other models | only the contexts without a model before (288 and 573) change: each now has one |

The app's `sound.rs` and `world.rs` have no host build. By reading them: both released and current sound loads list only names without a folder (plus the area's), so `C2RS/SND/WALT{n}/` is never listed, and a weapon whose model or texture cannot be read is not drawn. `v0.7.0` uses the same pack version and was not run. Damaged and unexpected entries are covered by `tests/weapon_models.rs`: a missing or invalid alternate gives no model and fails `--check`; unparsable or huge `weapon_*` lines are ignored; no pack number indexes an array.

### Memory (Old 3DS)

Opening a pack, measured on a 64-bit PC (the 3DS is 32-bit, so its figures are lower; not measured there):

| Game | Entries | File table and `INFO.TXT`, added | Peak while opening, added |
|---|---|---|---|
| base and Fallen Kings | 2,705 + 198 | 61 KiB (0.95 to 1.01 MiB) | 51 KiB |
| base and Triassic MEE | 1,826 + 126 | 38 KiB | 34 KiB |

About 310 bytes an entry, so at most about 100 KiB for the largest case (324 entries). The memory plan does not count the file index of any pack; the Old 3DS plan budgets 34 MiB of about 39 MiB of heap. Lookups are binary searches. Entries with identical bytes are stored once: base and Fallen Kings' other models name 29.4 MiB and store 0.24 MiB, Triassic MEE's 28.5 MiB and 16.7 MiB. A hunt still loads and is charged one model per carried weapon. In every local game the other models' figures equal their weapon's own, so a dearer model is covered by `budget_tests` only.

### Results on the integrated tree

`tests/real_weapon_models.rs`, 18 games for both targets: 36 packs, 256,356 contexts, 2,880 naming files the game lacks (reported by the cooker), 22,770 differing before C6-F4 and 0 after; no older entry or `INFO.TXT` line changed; `--plan` output identical, refusals included. The large combined game here is a newer local build (89 areas, 97 weapons) than C6-F4's. In the 28 packs of combined games checked, `_RES.TXT` and `_MENU.TXT` are byte-identical to the built folder's.

`--check` with the final cooker, eight of these games for both targets (16 packs, each byte-identical to the parity run's): 12 pass. The four failures are files the games lack, not weapon models:

- Base, Fallen Kings, Genesis Redux and Map Ambient Demo 2 without the Modder's Edition overlay: 1,000 hunts miss hunter and animal models that only the overlay ships, and four weapon models are reported absent. With the overlay the game passes.
- The 89-map game (51,798 weapon hunts): one hunt misses an animal model that Fallen Kings' own `_RES.TXT` names (`ANIMALS/1PRIMARKIA//2TE/blank.car`) and does not ship.

### Tests

`c2-mods` `tests/combined_base.rs` (9, synthetic; the refusals fail without the check) and `combined_base` unit tests; `c2-cook` `tests/combined_input.rs` (4, through the cooker binary; the refusal fails with the previous cooker). `tests/loose.rs`' roamer test now passes the combine's record.

### Not established

Nothing has run on a console or emulator.

## 0.8.4 release: tag, changelog and save notice

- **Tag.** The first published release is `v0.8.4`. The local `v0.8.0` tag (on the 0.8.0 draft commit, never pushed) is not moved. The `v0.8.4` tag goes on the final commit, after the hardware checks in `testing-needed.md` pass and the owner approves the release.
- **Scope.** The 0.8.0 draft's changelog section and the work merged after it (the C-series add-on merges, the D-series Wii U and hunter-model fixes, the radar and species fixes) are one `0.8.4` section. `docs/releases/v0.8.0.md` stays as the draft's notes.
- **Versions.** The PC, 3DS and Android workspaces are 0.8.4. The Android workspace had stayed at 0.5.3; its manifest is `versionName` 0.8.4, `versionCode` 804.
- **Save notice.** The launcher keeps a list of one-time notices (`app/update_notice.rs`). The 0.8.4 notice asks for a save backup before upgrading or rebuilding a modpack; says older trophies can still load but are not guaranteed to show as before, since one made before the registry takes its animal from its old index until its first registry load (SPECIES-VARIANTS D41; a reordered instance keeps that index reading); and says a trophy hidden for a missing skin is not deleted (its registry token is kept). Storage cleanup removes only install and backup folders. The game does not check the age of a save, so this notice is the only warning; a version check would be a new feature.
- **Save formats.** The release adds no save field. The trophy format is the 0.8.0 draft's (character index and registry token), and the C5 notes record no save format change.
- **Gitleaks.** The history scan reports one `generic-api-key` match: `pc-ver/crates/c2-core/src/game/weapon_info.rs` at commit `165657b`, a test fixture's field name (the identifier `c2rs_allow_trophy`), not a credential. No allowlist is added. If it becomes disruptive, use a rule scoped to that file and finding, not a broad exception.
- **Not established.** The hidden-trophy path and the save notice on a console, and a combined game's trophies after a rebuild, have only automated checks. Older trophies' identities are not guaranteed: see the save notice.

## Wii U: model texture cutouts apply per face (2026-11-27)

- **Defect.** Seen on a console: the animals that had texture holes on the PC
  before the per-face fix (2026-11-11) had them on the Wii U. The renderer set
  the cutout attribute (`vCutout`, `terrain.frag`) to 1 for every vertex of
  every model, so black texels were discarded on solid faces too.
- **Rule.** The PC's, from `renderd3d.cpp: d3dFlushBuffer`: only `sfOpacity` and
  `sfTransparent` faces are alpha-tested (`PreparedFace::is_cutout`). The Wii U
  writes the attribute per face for animals, weapons, the muzzle flash and both
  scenery paths. The shaders, textures and draw calls are unchanged. The muzzle
  flash model's faces carry `sfOpacity`, so its black stays see-through.
- **Unchanged.** `sfTransparent` faces are still cut out, not blended, on the
  Wii U. Atlas mips still average colour over keyed-in texels only.
- **Other platforms.** The 3DS and PC VR had the same fault: see the next two
  entries.
- **Tests.** `wiiu_resident_scenery::only_flagged_faces_are_cut_out`. The
  original-map scenery goldens were re-captured: with the cutout attribute
  forced back to 1 the previous hashes match, so no position, UV, light or
  vertex count changed.

## 3DS: model texture cutouts apply per face (2026-11-27)

- **Defect.** Found by code inspection after the Wii U report: `Blend::Cutout`
  alpha-tested every opaque model face, so solid faces had holes at black
  texels.
- **Rule.** As the PC and Wii U. Each model's faces are sorted once at load into
  solid, cutout and blended passes (`PreparedModel::sort_by_pass`, order kept
  within a pass), and `Gpu::draw_faces` turns the alpha test off for the solid
  range. Animals, scenery (including animated), weapons, binoculars, the ship
  and the water ring use it. Far sprites, terrain and 2D drawing are unchanged.
- **Sun and moon** stay alpha-tested whole (`Model::all_keyed`). They are added
  to the sky, have no flagged faces, and the test trims their downscaled edges.
- **Binoculars** have solid and see-through faces; the solid ones now draw
  black texels. Their see-through faces are still cut out, not blended.
- **Packs.** No cooker change: RGBA5551 keeps the colour of a keyed texel, so
  existing packs draw correctly with the new app. Downscaled texels average
  only the opaque sources, so a solid black patch's border can be a little
  lighter than on the PC.
- **Cost.** A model with both solid and cutout faces takes one more draw call.
  In the original's five areas, up to about 195 scenery instances within the
  24-cell model distance are such models, before view culling. Not measured on
  hardware.
- **Tests.** `model::tests::faces_sort_into_draw_passes`; the app builds. The
  GPU state itself has no host test.

## PC VR: model texture cutouts apply per face (2026-11-27)

- **Defect.** Found by code inspection after the Wii U report:
  `fs_opaque_vr` discarded keyed texels on every opaque model face.
- **Rule.** As the other renderers. Scenery and characters draw three passes:
  solid (`fs_opaque_vr`, no discard), cutout (`fs_cutout_vr`) and blended.
  Faces are ordered by `c2_core::model::sort_faces_by_pass`. The sun has its
  own pipeline and is unchanged. VR does not draw held guns yet.
- **Tests.** `animals::tests::only_flagged_faces_are_cut_out` renders solid,
  cutout and see-through faces off screen on a Vulkan GPU (`--ignored`) and
  fails with the previous shader. Scenery shares the pipelines and pass spans
  but has no render test of its own. Not checked in a headset; the Vulkan
  validation layer was not installed.

## Dialect wildlife counts as a trophy only with a score or a spot (2026-11-29)

- **Defect.** A kill counted as a hunting success for `AI >= 10`
  (`combat.rs`, `trophies.rs`). The Modder's Edition numbers its water
  animals, waders and wary flyer 30–36, so every one of them took a trophy
  stand, called the ship and raised the success count.
- **Source.** The engine's `registerDamage` counts any kill only for an animal
  with a `basescore` or a trophy spot (`tropgroup`, `tropinfo`).
- **Rule.** A ported dialect species with AI 30 or more counts only with one of
  the two (`Hunt::counts_as_trophy`, `Tuning::trophy_spot`). Without both it is
  wildlife: no score or stand, met by the Field Guide where it lists it. A recipe
  card member takes its menu animal's score and spot.
- **Data.** In the local mods' scripts about half of the distinct AI 30–36
  animals have neither; the others keep counting, as their authors set them up.
- **Not changed.** Huntables (AI 10–29) count with or without a score or spot,
  and ambients below 10 never count; the source goes by the score and spot for
  both. The original engine's games are unaffected.

## 2026-11-29 — Recipe paths are checked at load; import and export stay inside their folder (RV-S1)

- **Finding, reproduced with synthetic data on Linux.** The launcher's recipe copy (Import and Export)
  joined `[[patches]] patch` to both folders unchecked, so `..` created files outside the destination. The
  base hash list was named from the list's own `id`, which could write a `.toml` anywhere. Links were
  followed, in the shared folder (copying an outside file in) and in the destination. Export onto the same
  file under another spelling truncated it, and a failed copy left a listed, partial recipe.
- **Load.** `base` must be one safe file name and each `patch` a safe relative path to a file
  (`c2-mods/src/recipe/paths.rs`, over `c2_vfs::is_safe_relative_path`). `prepare` uses the same rule.
  The launcher no longer offers a local base list whose `id` breaks it.
- **Copy** (`c2-launcher/src/instances/copy.rs`). A patch must resolve inside the shared folder. Patches and
  the base list are only created (`create_new`), each folder on the way checked to be inside the
  destination. The recipe is written last: Import creates it, Export replaces it whole, as the settings
  files are (RV-S7), so exporting onto itself keeps its content. A failure removes what the copy made.
- **Behaviour changes.** A recipe with an unsafe path no longer loads, and so is not listed. An existing
  patch with other content fails the copy instead of being silently used. A linked patch leading out of the
  source folder, a link in a patch's place and a linked destination folder leading outside fail it, also on
  Export. The base list is named by `recipe.base`. `a\b.patch` means `a/b.patch` on Linux too.
- **Residual.** A local program could swap a folder for a link between its check and the file's creation.
  Closing that needs per-component `openat` without link following; not done for a copy the player starts.
  The path rules limit where a patch goes, not its name: inside the destination a recipe can still add any
  new file.

## Instance locks on blood and the death animation (2026-11-29)

- **Need.** An instance has to be able to keep blood and the death animation
  off permanently, for example in a game a child plays.
- **Format.** Two switches in the existing lock mechanism: `blood` and
  `death_animation` under `[settings.rules.locks]`, `lock blood 0` and
  `lock death_animation 0` in `_RULES.TXT`. True, false or unlocked, as the
  other switches. No recipe schema change.
- **Play Vanilla** keeps these two and drops every other lock
  (`Lock::CONTENT`): a classic session must not bypass them. Neither marks a
  recipe as enhanced.
- **Application.** As every lock, in memory over the player's settings, with
  the row hidden. The PC and 3DS also apply the two to each hunt's options
  from the game's rules (`HuntOptions::apply_content_locks`), so a start that
  skips the menu (`c2-pc hunt`) or a mode with its own options obeys them. The
  Wii U applies them to the choice in every mode, not only regular hunts.
- **Death animation** means the hunter's death camera, which shows the kill
  animation. Dinosaurs' kills and meals among themselves are not affected.
- **VR** reads these two locks only, from the `--recipe` it is started with
  and from a built game's `_RULES.TXT` (the recipe's value wins); it builds no
  pack. An unreadable recipe stops the start rather than playing without a
  lock. VR has no death prompt, so with the animation locked off the view goes
  black and the main menu comes up at once.
- **Limits.** Not tamper protection. Builds without the keys ignore them; an
  older launcher loads such a recipe with "unknown key" warnings and drops the
  keys on any save (verified against the previous recipe code). A schema bump
  would make older builds refuse the recipe instead; it was not made.

## Field Guide classes set by hand (2026-11-29)

- **Problem.** The guide reads an animal's class from its AI and score (D52), so a
  wading Brachiosaurus (AI 30 or 34) with a score is filed as aquatic and a
  swimmer worth no points as ambient wildlife. The data is read correctly.
- **Decision.** The recipe may set the class per species,
  `[[settings.species.class]]`: `aquatic`, `water_ambient` or `ambient`
  (`SPECIES-VARIANTS.md` D63, §8.32). The automatic rule is unchanged. It affects
  the guide's heading, filter, unlock and map count only; the trophy rule
  (`Hunt::counts_as_trophy`), AI, spawns, score, records and species IDs do not
  read it.
- **A file of its own.** An active build writes the answers to
  `HUNTDAT/_GUIDE.TXT`. A field in `SPECIES.TOML` was rejected: its readers
  refuse unknown fields (`deny_unknown_fields`), so an older PC or Android app
  would play such a game without the registry, recording kills under other
  names, and an older cooker or launcher would report the file unreadable. A
  cosmetic setting must not do that. `SPECIES.TOML` is byte-identical with or
  without an answer.
- **One answer for every platform.** The PC game and `c2-cook` set the file's
  classes on the cooked registry; `_SPECIES.TXT` carries each as a trailing
  `guide=` field on the species' `char` lines, past the eight fields the parser
  of `cb6d763` reads, so older console apps ignore it.
- **No stale file.** A recipe build removes an earlier `_GUIDE.TXT` (also one a
  source game brought) before writing its own, and notes the answers in the
  build report, which is part of the pack key, so a build without them replaces
  the folder.
- **Compatibility.** Without an answer, recipes and builds are unchanged. Older
  apps show the automatic classes. An older launcher drops the recipe table on
  save, after warning of an unknown key on load. A missing file is silent; an
  unreadable one is a warning. The recipe stays schema 1, as for secret marks:
  it changes no gameplay.
- **Play Vanilla** keeps it, as it keeps `[settings.species]` (D40).
- **Names.** A classed species is one entry under its record name, covering all
  its characters, so one kept under a find can always be found. A species named
  by the map rules as a secret animal stays secret.

## Locked recipes are schema 3 (2026-11-29)

- **Why.** A launcher from before the blood and death animation locks loads a
  locked recipe with warnings and drops both keys on its next save. For a lock
  a parent relies on, refusing the recipe is the safer failure.
- **Rule.** A recipe with either lock, on or off, needs schema 3
  (`Recipe::needed_schema`). Older builds refuse it, naming both numbers. This
  replaces "No recipe schema change" in the locks entry above.
- **Save fix.** `to_toml_over` compared the merged text with the recipe's
  schema as loaded, so a raised schema was dropped from a file with no
  `schema` line, and the comments of a file with an older line were lost. It
  now compares with the schema the recipe needs.
- **Limit.** A hand-edited recipe left at an older schema is still opened and
  stripped by an older launcher; `RECIPE-SETTINGS.md` says to set 3.


## 2026-11-29 — PC VR: upload what the PC's shaders declare

`c2-vr` compiles the PC's shaders, but its copies of the data they read had
fallen behind. Found by code reading and fixed:

- `Globals` was 192 bytes against 288 in `common.wgsl`, so the shaders read
  past the buffer. Ambient light (`misc.w`) was also written 0, which draws
  every `texel` black.
- `model.wgsl`'s ground light and `terrain.wgsl`'s cells held one time of day
  in the older, smaller layouts. Both now carry the PC's records: one word per
  cell with dawn, day and night light, and four words per terrain cell.
- `VIn.dither` and `SunIn.layer`/`alpha` had no vertex attributes.

`Globals` takes the values a PC hunt writes with its optional effects off:
the hunt's time as `daylight`, brightness and ambient 1, no stars,
flashlight, night looks, water tint, sky glow or reflections. The Rust sides
sit in `c2-vr/src/shader_data.rs` (instance layouts beside their pipelines);
tests compare them with the shaders as naga parses them, and an ignored GPU
test draws the sky and a ground-lit object off screen at each time of day.

The ground was not fed its chunk instances by this change (see "PC VR: feed
the terrain its chunks" below).
Nothing here has been seen in a headset.

## 2026-11-29 — PC survival picks among the menu's weapons (D4 follow-up)

- **Defect.** The PC chose the survival weapon among every `_RES.TXT` definition
  (`hunt_view/load.rs`), the 3DS and Wii U among menu entries. With no shotgun found earlier, the
  fallback (third, else last) could be a definition past `_MENU.TXT`'s list, and so could an
  unlisted weapon with the shotgun's model or name.
- **Rule.** The candidates are the menu's entries that have a definition: the k-th is definition k,
  so the chosen number is the one ammunition, models, HUD pictures and the hunt already use (PC and
  Android; VR has no weapons). `survival_weapon` is unchanged.
- **Names.** An entry goes by its menu name, as on the consoles; an empty one by the definition's
  name. A game whose menu calls definition k something else is therefore matched by the menu.
- **No weapon list.** A menu with no weapons to read leaves every definition, as before. A game
  without `_MENU.TXT` lists every `_RES.TXT` weapon (`menu_data`).
- **Remaining difference.** The PC still looks for `shotgun.car` among the listed weapons before any
  name. The consoles pass no model file, so where the menu renames the shotgun (Anachronous'
  "Sighted Shotgun") they take the third listed weapon and the PC takes the shotgun. The 3DS also
  counts menu entries that have no definition. Neither console path is changed here.
- **Tests.** `c2-pc` `survival_weapon_tests` (7, synthetic); three fail on the previous choice.

## Predation: a swimming carnivore does not feed (2026-11-29)

- **Problem.** A carnivore that killed while swimming started its eating clip
  (`feed`), which replaces the AI: it stood in the water at the height it
  happened to have, without gravity, for the whole 12 s meal. Scavenging did
  the same.
- **Original.** The carnivores never eat on water: `AnimateRaptor`,
  `AnimateVelo`, `AnimateSpin` and `AnimateCera` set the eating phase only
  without `csONWATER` and play nothing in water. `AnimateTRex` sets `REX_EAT`
  (`Tx_kill`) either way and keeps the swim height. The Modder's Edition Engine
  (`AnimateHuntable`, `AnimateTRex`) plays no kill type on water.
- **Decision** (`dino/predation/water.rs`). Swimming (flagged on water, or in
  water deeper than the AI swims in), a carnivore has no meal. It plays one
  bite clip at its swimming height, in place of the AI, then swims; a shot, a
  noise or noticing the hunter ends it. Without such a clip it just goes on.
  The hunting rest is unchanged.
- **Bite clips**, read from the model: names containing `bite` or `chomp`,
  else `attack`, `att` or `atk` (not horn, tail, claw, arm or kick), whose
  lowest point never rises by more than half the first frame's height. Higher
  ones are leaps; the matching clips in the models checked rise by at most
  0.4 or by at least 1.0. The stock `Rap_jmp5`, `Vel_jmp5` and `So_jump` are
  leaps and not named attacks. The T-Rex also uses its kill clip: stock, clip 9
  when named a kill (as the original does on water); dialect, a listed
  `Tx_kill`, the same clip, although that engine plays none on water. A dialect
  species plays only clips its entry lists. Other hunter-staged `kill` clips
  and ground `eat` clips are not bites.
- **Bodies.** One a swimming carnivore kills over water sinks at about 2 m/s
  (the death animations would put it on the bed at once) and is not scavenged;
  respawn is unchanged. Herbivores' charges, shot animals and land kills are
  as before. No random numbers are drawn.
- **Accepted for now.** The stock Allosaurus, Velociraptor, Spinosaurus and
  Ceratosaurus have no such clip and show no bite; showing one is a later task.

## 2026-11-29 — PC VR: feed the terrain its chunks

- **Defect, confirmed.** Since the Android ground levels (2026-11-06, in
  releases from v0.5.0), `vs_ground` and `vs_water` read the chunk to draw
  from an instance attribute (`@location(0)`). `c2-vr` declared no vertex
  input, which Vulkan does not allow for such a shader, and drew the whole
  window as one instance. Drawn off screen on a desktop GPU, neither ground
  nor water appeared.
- **Fix** (`c2-vr/src/terrain_chunks.rs`). One level (`levels` 1): the 100
  chunks of 16x16 cells that cover the 148-cell window, one instance each,
  written per frame in flight. They are bound before the ground and again
  before the water, since objects and animals bind vertex buffers of their
  own.
- **No culling.** The shader drops cells outside the window or the map, and
  water vertices where there is no water. The PC's chunk window and frustum
  culling are private to `c2-pc`; VR does not use its levels, and sharing
  the culling is not part of this fix.
- **Tests.** Without a GPU: both entry points' inputs against VR's instance
  attribute, the chunk shape against `lod_cell`'s divisors, and the window
  covered once per cell. `the_ground_and_water_reach_both_eyes` (ignored,
  needs a Vulkan GPU) draws `TerrainScene` off screen into both eyes; it
  failed before the fix.
- **Open.** Not seen in a headset, and no validation layer run. VR still
  clamps a water's `transp` to 0..1, which the PC and `Hunt2.cpp` do not
  (2026-11-12 entry), so water with a larger value would draw clearer than
  on PC; left for a separate change.

## 2026-11-29 — The base hash list is checked against the game alone (BASE-HASH)

- **Defect.** `c2-pc recipe verify`, `recipe build` and `play --recipe` checked the recipe's base list
  against the game with its `--overlay` folders copied over it. The Modder's Edition 1.1.1 replaces four
  files the `c2-vanilla` list holds (`HUNTDAT/AREAS/TROPHY.MAP`, `HUNTDAT/AREAS/TROPHY.RSC`,
  `HUNTDAT/WEAPONS/BULLET2.TGA` and `HUNTDAT/_RES.TXT`), so an unmodified game was refused. The mismatch
  was only a warning until launch protection (2026-11-07) made it stop. The launcher's recipe page checked
  the game folder alone and passed, then `c2-pc` refused the overlays the launcher gave it.
- **Rule.** A base list describes the base game's folder. All three callers of `check_base` compare it
  with that folder alone; every `--overlay` folder must still hold game data. The same game is now refused
  when it differs even if an overlay holds the listed files. A game with the overlay copied into its own
  folder still differs.
- **Overlays.** An overlay is hash-checked only when the recipe pins it in `[[overlays]]`. One given on
  the command line, or taken from the launcher's settings, is not checked. Before this change such an
  overlay failed the base check if it changed a listed file, whichever release it was.
- **`recipe base`** refuses `--overlay`: a list holding an overlay's files would never match.
- **Not changed.** The hash lists, the list format and `--accept-base`. `c2-cook` checked no base here; see "The console
  cooker checks a recipe's base game" below.
- **Tests.** `c2-pc` `mods_cli` (4 new) and the launcher's `the_base_is_checked_without_its_overlays`,
  synthetic.

## 2026-11-29 — Ceilings on buffers sized by file headers and text (RV-S2)

- **Finding, reproduced with synthetic data.** Where a header or a text value set a buffer's size, a few
  bytes could ask for gigabytes and abort the program, and products of two header fields wrapped a 32-bit
  `usize` (3DS, Wii U; release builds do not check overflow). Confirmed at: the phone TGA reader's pixel
  buffer; a picture resampled to a 256-column model texture (a 1 x 65535 picture asks for 8 GB), for
  characters and for area objects; an area atlas's tile count; sprite rectangles; and the cooker's
  resampled sound (a rate of 1 Hz makes each sample 22050).
- **`wav.rs` is not an allocation site.** The parser only reports the sample rate, and its PCM is bounded by
  the file; the buffer sized from the rate is the cooker's. The parser does keep any rate. Its chunk walk
  had a different fault: on a 32-bit target a chunk length near 4 GiB wrapped to no advance, so a release
  build looped for ever. Fixed.
- **Also found and fixed:** the plain TGA reader's run-length pixels (up to 65535 x 65535 from the input's
  length) and its 32-bit byte count; the CRT byte count on 32 bits; the object, ambient and random-sound
  lists of an area; the same sprite cut in the PC phone menus, the scope mask and the home-menu art, and the
  logo scaled there.
- **Rule** (`c2-formats/src/limits.rs`). Multiply with `bounded` and a named ceiling, and reserve no more
  than the input can supply. Counts the input already bounds (`Reader::count_of`) need no ceiling.

| Ceiling | Value | Why this value | Largest seen locally |
| --- | --- | --- | --- |
| Picture pixels (TGA, CRT, PNG) | 8192 x 8192 | One constant with the PNG reader's | 2048 x 2048 |
| The same, for a 3DS or Wii U | 4096 x 4096 | Half on each side: less memory | 2048 x 2048 |
| Model texture rows (phone import) | 4096 | A 1:16 picture | 256 |
| Area atlas tiles | 1024 | `Hunt.h: Textures[1024]` | 256 |
| Area objects, ambients, random sounds | 256 each | `Hunt.h: MObjects`, `Ambient`, `RandSound` | 40 |
| One converted sound | 64 MiB | 25 minutes at 22050 Hz mono | 7.6 MiB |

  The local data: loose and zipped game and add-on files, the TGA, PNG and WAV members of the RAR archives,
  both phone packages and the games built from them. No TGA or PNG in it, game file or not, is over 4096 on
  a side.
- **3DS and Wii U.** `CONSOLE_MAX_IMAGE_PIXELS`, counted in pixels as the default is. Console code asks for
  it by name (`tga::parse_console`, `mobile::decode_png_console`, `skin_pictures::layer_console`); neither
  the build target nor the pointer width selects it, so every other platform keeps the default. A target
  `cfg` would miss the PC tools that prepare console data, and a Cargo feature would lower the PC's ceiling
  under `--all-features`. `clippy.toml` in `3ds-ver` and `wiiu-ver/perf-probe` forbids the default readers
  there.
- **Where the console ceiling applies.** The Wii U app's pictures; `c2-cook`, every target (menu pictures,
  Field Guide skin pictures, the scope mask's PNG); the 3DS and Wii U home-menu art made by the launcher and
  the console builders (TGA and phone PNG). The 3DS app decodes no picture files: its cooked textures are at
  most 1024 a side.
- **Where it does not.** `c2-cook --target wiiu` copies game files undecoded, so a larger picture reaches
  the card and the app leaves it out. The phone-package import builds one game folder for every platform and
  keeps the default; the cooker and the Wii U app then apply theirs to what they read. A larger picture is
  treated as an unreadable one: left blank or out, and reported only for skin pictures.
- **Behaviour.** A file past a ceiling is an error, as other bad counts are; the cooker leaves such a sound
  out and says so. A sprite wider or taller than its atlas, or past its right edge, is not drawn (before, it
  could read into the next row); rows past the bottom still repeat the last one. A home-menu logo taller
  than the picture is left out.
- **Residual.** A ceiling stops absurd requests, not every large one: a console can still run out of memory
  on a file within it, and totals over many files are not capped. Release overflow checks and fuzzing of
  `c2-formats`, also proposed by the review, are not enabled.

## 2026-11-29 — The console cooker checks a recipe's base game

- **Gap.** `c2-cook --recipe` cooked any game over a recipe that names a base; only the launcher's recipe
  page, earlier in the day or the week, stood between a wrong or since-edited folder and a console pack.
- **Rule.** `c2-cook --recipe` checks `--game` alone, before any overlay, and refuses a different game, a
  missing or broken hash list, and a game not built from the recipe's APK. `--accept-base` lets a differing
  (non-APK) game through, as for `c2-pc`. This replaces the 2026-11-07 note that the cooker takes the game as
  given.
- **One verdict.** `c2_mods::recipe::check_game`, `GameCheck::refusal` and `unreadable_base` serve `c2-pc`,
  the cooker and the launcher's recipe page, which each had their own copy or none.
- **Launcher.** A 3DS or Wii U build that hands the recipe to the cooker adds `--accept-base` when the
  instance's game was accepted. An older cooker rejects the flag, so the tools go together.
- **Not covered.** `--game` without `--recipe`, which names no base, including a combined game (checked when
  `c2-pc recipe build` made it). Only listed files are hashed (RV-S5).
- **Tests.** `c2-cook` `base_check` (5, synthetic) and the launcher's console input test.


## 2026-11-30 — A pinned overlay that differs can be accepted (OVERLAY-ACCEPT)

- **Gap.** A pinned overlay (`[[overlays]]`) with missing or different files was always refused, while a
  differing base game could be accepted. Another release of an overlay, or an edited copy, had no way
  through. Needed before tracked recipes pin overlays; none does yet.
- **Flag.** `--accept-overlay ID`, repeatable: `c2-pc recipe verify`, `build` and `preview`, `play` and
  `hands` with `--recipe`, and `c2-cook --recipe`. It is separate from `--accept-base`, and neither covers
  the other. Add-ons and standalone games stay strictly checked.
- **Per overlay.** One flag per entry `id`, so accepting one overlay never passes another that changes
  later. A single flag for every overlay was the alternative.
- **What may be accepted.** Only the folder given for that entry (`--mods ID=FOLDER`, which the launcher
  always passes), holding at least one listed file and `HUNTDAT/_RES.TXT`. A folder found by searching
  `--mods DOWNLOADS` is not accepted: the search settles on whichever folder holds the most listed files,
  which can be the base game or another mod. A folder that was not found or holds no game is never
  accepted. Unless a folder matches, the one named for the entry is judged before any search find.
- **Effect.** The whole folder is copied over the game, as a matching one is. A listed file it lacks stays
  as the base has it, or is absent. Only listed files are compared (RV-S5).
- **One verdict.** `c2_mods::recipe::Located::overlay_check` and `overlay_roots` serve `c2-pc`, the cooker
  and the launcher's recipe page; the first two list the files that differ or are missing.
- **Launcher.** The recipe page lists those files above **Use this folder anyway**. The choice is saved as
  the accepted base is, apart from the recipe (`Config::accepted_overlays`: instance -> overlay id ->
  folder). Another folder is checked afresh; using the instance with a matching folder, or deleting it,
  clears the choice. A downloads search, **Fix missing** included, does not replace an accepted folder.
  The flag goes to Play, Play Vanilla, the weapon hands editor, the species preview and the Android,
  Windows, 3DS and Wii U steps. The Windows step did not pass `--accept-base` then; it does since
  2026-11-30.
- **VR.** `c2-vr` loads only `--overlay` folders, never a recipe's pinned overlays; it passes over the flag.
  Unchanged here; see "PC VR loads a recipe's pinned overlays" below.
- **Tools go together.** An older `c2-pc` ignores the flag and refuses the overlay; an older `c2-cook`
  rejects the argument.
- **Tests.** Synthetic: `c2-mods` `tests/overlay_accept.rs`, `c2-pc` `overlay_accept_tests`, `c2-cook`
  `tests/overlay_accept.rs`, the launcher's `recipe_page` and `operation_tests` overlay modules, and its
  console, preview and VR argument tests.

## 2026-11-30 — PC VR: the water's depth coefficient is not clamped

- **Defect.** `c2-vr` uploaded the RSC water `transp` clamped to 0..1, the rule the PC dropped on
  2026-11-12. The headset draws water with the PC's own `terrain.wgsl: water_alpha`, so a value above 1
  was cut to 1 and that water drew clearer than on PC.
- **Reference.** `Resources.cpp` reads the water records as stored and `Hunt2.cpp`
  (`PreCashGroundModel`) multiplies `(wlevel - HMap) * 2 + 4` by `transp` with no limit on the value;
  only the resulting alpha is held to 0..255.
- **Rule.** VR uploads `transp.max(0.0)`, as the PC does. The shaders needed no change. A negative value,
  which the original would use as it is, still counts as 0 in both.
- **Affected data.** Values above 1 are common. In Carnivores 2 itself it is 2, on water 5 of `AREA2`,
  water 3 of `AREA4` and water 3 of `AREA5`; mods go up to 512. No map checked has a negative value. Only
  the surface seen from above was affected: from below it does not use the value.
- **3DS (open).** `c2-3ds` still draws each water type with one alpha, `transp` clamped to 0..1 and held
  in a byte, whatever the depth, distance and view angle: below 1 that is a fixed see-through water
  (0.001 cannot be seen), and from 1 up it is opaque where PC leaves shallows near the camera clear.
  Removing the clamp changes nothing, as the byte saturates. A fix has to work out those terms per water
  vertex, in the water's vertex shader, and keep the alpha apart from the fog amount that the vertex
  colour's alpha carries now. The pack already holds the RSC value, so its format would not change.
- **Test.** `c2-vr` `terrain_draw_tests::a_water_coefficient_above_one_is_not_clamped` (needs a Vulkan
  GPU): shallow water at 8 hides its bed, at 1 shows it. Not checked in a headset.

## 2026-11-30 — PC VR loads a recipe's pinned overlays (VR-OVERLAYS)

- **Defect, reproduced with synthetic data.** `c2-vr play` took overlays from `--overlay` only. The launcher
  gives it PC Play's arguments, which leave out `--overlay` for a recipe that pins its overlays, so such a
  recipe would run in VR with no overlay. No tracked recipe pins one yet.
- **Rule.** `c2-vr play --recipe` reads the folders `c2-pc play` builds from: the game, then, for a recipe
  pinning overlays, those in the recipe's order in place of any `--overlay` folder, found by `--mods`,
  checked by hash and accepted with `--accept-overlay`, with the same refusals. It stops before looking for a
  VR runtime. Without pinned overlays the `--overlay` folders are loaded as before, and `--mods` is not
  required whatever else the recipe lists. With `--standalone`, `c2-pc` combines without reading the recipe,
  so VR leaves the recipe's overlays aside too.
- **Shared.** `c2_mods::recipe::recipe_folders` (the layering), `Located::report` (the lines printed about an
  entry) and `MODS_REQUIRED`. `c2-pc` uses all three, with no change in what it accepts or prints. The cooker
  still layers its own folders, by the same `overlay_roots` verdict.
- **Arguments.** `c2-vr` took every option it did not know to have a value, so flags such as `--accept-base`,
  `--classic` and `--offer-survival` swallowed the next argument. As in `c2-pc`, only listed options take one
  now. `c2_vr::play` holds the list of `c2-pc play`'s: a new option with a value must be added there.
- **Not in VR.** No base check: the recipe's base list is never read, any game folder loads and
  `--accept-base` does nothing. Add-ons (`--mod`, `[[mods]]`) and standalone games (`--standalone`,
  `[[standalones]]`) are not loaded. No pack is built and none of `c2_mods::vanilla`'s compatibility layers
  applied: the folders are read as they are. The game and `--overlay` folders must hold `HUNTDAT` directly,
  where `c2-pc` also takes a folder with one such folder in it.
- **Tests.** Synthetic: `c2-vr` `play_tests`, `c2-mods` `tests/overlay_accept.rs` (2 new) and the launcher's
  `operation_tests/overlay.rs` (Play in VR's arguments). Not run in a headset.

## 2026-11-30 — `Name #2` counts in the game's menu order in every menu

- **Meaning.** `Name #2` is the second entry of that name in the game's menu order: the menu's own entries
  (`_MENU.TXT`, else `_RES.TXT`), then the entries added after them (roaming add-ons, in `_RES.TXT` order).
  The balance file, recipe weapon rules and the PC original menu already count this way (`item_keys`,
  2026-11-23).
- **Fault.** The key was counted over whatever list a menu passed in. The PC terminal and Advanced DHC OS UI
  catalog and the 3DS and Wii U animal lists are sorted by price, and the terminal and Field Guide lists leave
  entries out, so an island list, a World's exclusive or a dimmed item could name another entry there.
- **One mechanism.** A key is made from the whole menu-order list before it is sorted, filtered or truncated,
  and the entry carries it: `c2_core::dhc::Item::key`, set by `Item::of_menu` and read through `Catalog::key`
  by every rule query (`Rules`, the field manual's areas, surveys and armoury). An item without a key takes it
  from its place, for lists already in menu order. The Wii U's own lists carry the same key
  (`install::Animal::key`).
- **Roaming add-ons.** The 3DS and Wii U judged a roamer's `hide` rule by its name alone. They now count it
  after the menu's animals and every earlier roamer, listed or not, as the PC does, and its island key counts
  the same way. This changes only a listed roamer with an earlier namesake: one whose name differs in letter
  case or spacing, or one whose earlier namesake is a roamer that console does not offer. `Raptor` no longer
  names it; `Raptor #2` does.
- **Unchanged.** Display order, prices, saved picks, survival choices, hunt rules and the file formats. Games
  without same-named entries behave as before. Secret animals (`_RULES.TXT`) and `_WORLD.TXT` names still count
  over every `_RES.TXT` character, the same on every platform; the PC menus still list only the first animal of
  a name.
- **Tests.** Synthetic: `c2-core` `dhc::tests::keys` (price order unlike menu order, an unlisted entry ahead of
  a duplicate), `tests/wiiu_menu_hidden/same_name.rs`, and `c2-pc` `menu::terminal::catalog`. The 3DS menu has
  no host tests; it uses the shared constructor and was build-checked.

## 2026-11-30 — A menu entry the recipe empties leaves the hunt menu (D53)

- **Defect, reproduced with real and synthetic data.** Moving a dinosaur's only skin to another species gave
  its character the new menu slot but left the old entry listed, although the Variant manager says the entry
  leaves the hunt menu. Picking it alone still applied its slot conditions to an animal that now counts as
  another pick. Only entries whose skins were all left out (`entry = "unused"`) were hidden.
- **Rule.** After the recipe's species answers (placements, identity corrections and left-out skins), a menu
  slot that had an animal one of them took away, and that now picks none, is hidden by its entry's key
  (`Name #2` for the second of that name). An animal moved in keeps the entry. A slot the registry empties by
  its own rules is left as it was. `identity::Resolution::emptied_menu_names` replaces the left-out-only rule.
- **One change for left-out skins.** An entry whose own species is left out now stays listed if another
  animal was moved into it.
- **Not changed.** The entry stays in `_MENU.TXT`, so menu slot numbers and saves are unaffected; spawn
  conditions naming the hidden slot remain and can no longer be picked. Mod files are not touched.
- **Tests.** Synthetic: `c2-mods` `species::placement::tests` and `c2-pc` `species_menu_tests`. Not checked in
  a menu.

## 2026-11-30 — Launcher first-run fixes

- **No game is not another game.** **Use this game anyway** is offered, and an earlier acceptance applies,
  only to a game that was compared with the recipe's base and differs. No game folder, a folder without
  `HUNTDAT` (neither in it nor in a single folder inside it), a missing or broken hash list and a check
  that failed are never accepted. A recipe with no base needs `HUNTDAT` too. A game built from an APK is
  still recognised by its marker. `c2-pc` and `c2-cook` are unchanged.
- **Fix missing** reports missing downloads, no game, a base that can't be checked and a differing base,
  together where several apply. It reports success only when all were found and checked; an accepted game
  counts.
- **First start.** Every current upgrade notice counts as seen when the data folder holds no
  `launcher.toml` or `balance.toml` (or a set-aside copy) and no `trophy0N.sav` (the shared saves, the Ice
  Age profile's or an instance's). Saves made by `c2-pc` alone count as an earlier player, because the
  saves notice is about them; the game's `c2rs.cfg` alone does not. The marks are written with the
  launcher's next save, so a first start that saves nothing is judged again at the next one.
- **Cancel after + New or Clone** removes the file and what the launcher kept for it, only while the
  instance has never been saved and its file still holds what was written. **Save** and **Save and exit**
  keep it; **Discard changes** and a failed save leave it never saved. Closing the window is not **Cancel**:
  the file stays. Neither action writes over an existing file.
- **Game settings file.** The DHC OS terminal switch writes `c2rs.cfg` only after reading it, or when there
  is none. A file that can't be read is left as it is and the launcher says so.
- **DHC OS terminal checkbox.** Behaviour and defaults unchanged (2026-11-13, "One switch, two places"); its
  text now says that it applies at once, for every instance.
- **Android texts** state what the build accepts since 2026-11-18 (a PC base or one built from an APK). The
  check is unchanged.
- **Broken strings.** `c2-launcher` `source_strings` fails on a string literal with five or more spaces
  inside a line, the mark of a line break without `\`. Raw strings are not scanned; columns laid out on
  purpose use fewer spaces.
- **Tests.** Synthetic and headless: `c2-launcher` `operation_tests/first_run`, `recipe_page` and
  `source_strings`, and `c2-android`'s notice. Not checked by hand in a window or on a device.

## 2026-11-30 — A death cancels the evacuation

- **Defect, reproduced.** A hunter killed during the 4 s evacuation countdown kept counting down, so the hunt
  ended when the countdown did and cut the death short. The original's `AddDeadBody` clears `ExitTime`
  ("Transportation cancelled.").
- **Rule.** The death cancels the countdown, then runs as any other: the prompt after 6 s, the hunt ending at
  12 s. Shared simulation, so it applies on every platform and look. The original's message is not shown.
- **Tests.** Synthetic: `c2-core` `game::tests::session::death_cancels_the_evacuation`.

## 2026-11-30 — A full trophy room keeps locked stands

- **Defect, reproduced.** In a room without a spot table and no free stand among the first 23, a kill
  overwrote the 24th stand even when it was locked. Locks are an addition; the original always overwrites
  the 24th.
- **Rule.** The first free stand among the 23 is taken as before. A full room overwrites the last unlocked
  stand, which is the 24th unless it is locked. With all 24 locked the kill scores and keeps no trophy. A room
  with nothing locked behaves as the original. Shared simulation, so every platform has it.
- **Tests.** Synthetic: `c2-core` `game::tests::trophies::a_full_room_overwrites_the_last_unlocked_stand`.

## 2026-11-30 — A hunt is finished once, and a PC restart records it

- **PC restart.** Restart, alive or dead, now records the hunt given up (deployment, shots, kills and scans; a
  death if the hunter was dead), as the 3DS and Wii U do. It saves no points or trophies: only a hunt the
  player escapes from keeps those. Before, PC and Android recorded nothing, so a restart erased a death. In
  every look.
- **Once.** The core takes a hunt's record once (`Hunt::take_record`). What cannot be written stays queued and
  is tried again at the next save and when the hunt closes; nothing written is written again.
- **Tests.** Synthetic, headless: `c2-pc` `hunt_view::flow::tests`, which also pins the classic death and leave
  flow (the prompt at 6 s, the menu at 12 s, the keys, what is saved).

## 2026-11-30 — DHC OS hunt screens: field menu and end-of-hunt recap

PC and Android, with the DHC OS look on (APK-built games too). With it off, the pause, the leave prompt, death
and the end of a hunt are the original's, with its timing.

- **Defects in the terminal's exit panel, reproduced.** **Resume** could not close it after a death; the pad's
  D-pad did not move its focus; the pad's **A** on **Resume** also answered "leave", so a dead hunter went
  straight to the menu; a tap was ignored where the hunt owns the pointer (Android); a desktop click captured
  the pointer again before the panel read it. Its first row read "Leave and save" over a death. The panel is
  gone.
- **Departures from the original.** The death recap waits for an answer: the menu no longer arrives by itself at
  12 s. A hunt left alive shows a recap before the menu. Both are presentation: what is saved and when the hunt
  ends are unchanged, and the countdown, shown here, is the original's (`1 + ExitTime / 1000`).
- **Pause.** The field menu is the pause. Opened by Escape or Select the hunt runs on under it, as under the
  prompt; opened by Pause or Start it is frozen. While it is open the hunter takes no input. A death closes it.
- **Questions.** Restart and a hardcore forfeit ask, with **Keep hunting** focused. Leave does not: the menu is
  the question and the countdown follows.
- **Recaps.** "Hunt Successful!" (also with no kills, which it says), "You Died!", "Hunt Forfeited" and
  "Survival Ended"; none for an observer or the trophy room. Death keeps no points or trophies, as before. The
  hunt is finished and saved before the recap shows, so **Try again** is a restart after a save: it keeps
  everything and changes no rule, price or random number. Kills carry the tags TRANQ and NOT TARGET; a skin is
  named only when its ID is a name, never a path.
- **Failed save.** Shown with the file and the system's reason: **Save again**, or leave (restart) without
  saving, asked twice. Nothing written is written twice. With DHC OS off a failed save is logged, as before,
  and tried once more when the hunt closes.
- **Input.** A screen takes answers 600 ms after it opens and once every button and finger is up. A tap or click
  acts on release over the button it began on. With touch, a game without the phone's buttons shows a MENU tab.
- **Death line.** "connection failed, vitals offline" blinks once a second between full and half brightness,
  whatever the CRT effects setting; the title says the same without it.
- **Not paused on suspend.** A hunt in progress is not saved when the app is suspended: that would change when
  points are banked.
- **Core.** The state, words and timing are `c2_core::dhc::hunt_end` and the summary `Hunt::finish`, for the
  consoles to draw later; their screens are unchanged.
- **Tests.** Synthetic, headless: `c2-core` `game::tests::{summary, hunt_screens}`, `c2-pc`
  `hunt_view::{flow::tests, screens::tests}`. Not checked by hand with a pad, a touch screen or a window.

## 2026-11-30 — The original leave prompt answers taps

- **Defect.** An APK-built game has hexagon buttons; any other game on a touch screen had the leave prompt
  (Android's Back opens it) with no way to answer it.
- **Change.** A tap on the "Leave", "Restart" or "Resume" entry of the hint bar under the prompt, or just below
  it, answers as the key does. Nothing is drawn differently, and keys and pads are unchanged.
- **Tests.** Synthetic, headless: `c2-pc` `hunt_view::flow::tests`. Not checked on a touch screen.

## 2026-11-30 — Advanced DHC OS UI: BEGIN HUNT at the far right

On the equipment stage the two bottom-bar buttons change places on PC and Android: **BEGIN HUNT** is at the far
right and the observer button left of it. Sizes, keys and pad buttons are unchanged.

## 2026-11-30 — The deploy log files permits instead of debiting the account

The DHC OS deploy sequence printed "ACCOUNT DEBITED: N PTS", but nothing is taken: prices only limit what may be
picked, and the score is only ever added to. With **Try again** repeating hunts, the line now reads
"PERMITS FILED: N PTS".

## 2026-11-30 — DHC OS menus: controller, touch and small screens (PC, Android)

The terminal is not in the original, so nothing here departs from the original's behaviour. The Wii U
settings screen is the controller model (every row focusable, left and right change a value, a help line,
B saves); the 3DS and Wii U menus are unchanged.

- **One focus.** A pad gets no pointer in the terminal, so every control has a key route. A focused row
  or button is filled, framed and marked `>`: never told by colour alone. The pointer moves the same
  focus.
- **Act on release.** One recogniser follows the first finger or the left mouse button. A press acts when
  it lifts inside what it came down on, having moved at most 12 canvas units; further, it is a drag, which
  scrolls lists. A press does not outlive its page or popup. Screens that any press skips (boot log,
  deploy, file retrieval) still act as it goes down, as do the original menus.
- **Sliders** react on their track only (as tall as the row). A pad or the keys step a twentieth of the
  range; the secret animal count steps by 1 up to 20 and coarser above (its default of 10 stays
  reachable), the survival budget in twentieths of its 2550 points.
- **Safe answers.** Delete, log off and trophy removal focus the answer that changes nothing; the waiver
  keeps Accept. Enter or A on the log off prompt therefore stays, where it quit before.
- **Key binding.** A finger or a controller button is never the key bound. This is shared code: in the
  original and phone-style options a controller's pointer press no longer binds the left mouse button,
  and a new touch cancels the waiting binding. The mouse still binds there as before.
- **Controls tab.** A pad player sees the fixed pad layout; key bindings need a keyboard.
- **Names.** Controller input opens an on-screen keyboard for a hunter's name and the Field Guide search
  (also a finger on the name field of a PC touch screen). Android keeps its system keyboard for touch,
  and hides it while ours shows.
- **Compact sizes**: rows and tabs 56 canvas units, main buttons 72, text at least 18, a 140 by 56 BACK
  button. Android uses them when the canvas is under 700 dp tall (phones and 7-inch class handhelds; not
  most tablets), judged by the reported density, an unknown density counting as a phone. The PC has
  **DHC OS large menu text** (`dhc_large_menu`, default off; older settings files load unchanged). GAME
  splits into HUNT and GAME and tabs show eight rows. Rows are still below 48 dp on the smallest phones
  (56 units of 600 is about 34 dp where the screen is 360 dp tall): the 800 by 600 canvas limits them.
- **Advanced UI.** Its stages keep their sizes; compact adds the large BACK button at the top left and
  drops the title and hunter name behind it. A finger removes a loadout row by holding it for half a
  second, as its 16-unit rows are too close together for a tap; the mouse still clicks.
- **Suspend.** The terminal's options are also saved when the app is paused or closed on that screen. The
  original options screen still saves on leaving only.
- **Not covered:** the hunt's prompts and end screens, the trophy room's keyboard-only actions, screen
  cutouts, and on-device legibility.
- **Tests.** `c2-pc` `menu::settings_tests` drive a real menu with pad buttons, fingers and keys over a
  synthetic game (ignored: they need a GPU adapter); layout, focus steps, the recogniser and the on-screen
  keyboard have unit tests. Not checked on a device or with a physical controller.

## 2026-11-30 — The original pause hint says what Escape does

PC and Android, with DHC OS off. The hint under the pause read "Esc Exit menu" (pad: "Select Exit menu"), but
Escape, Select and Android's Back only resume a paused hunt, as in the original; only the trophy room is left
from its pause. The hint now says so: "P / Esc Resume" ("Pause / Esc" when P is bound), "Start / Select Resume",
the old two entries in the trophy room, and after a touch "Tap Resume" (the phone's buttons) or "Back Resume"
(Android without them). Keys and behaviour are unchanged. Tests: `c2-pc` `hunt_view::prompts` and
`hunt_view::flow::tests`.

## 2026-11-30 — The original death prompt's "no" leaves for the menu

PC and Android, with DHC OS off.

- **Defect.** Over a dead hunter the leave prompt's **Resume** (**N**, the pad's **B**, a tap) closed nothing:
  the prompt stayed until the menu came 12 s after the death. The original does the same (`Hunt2.cpp` raises the
  prompt again every frame after 6 s and quits at 12 s), so this is a departure from it.
- **Where the words are.** `EXIT.TGA` is the game's art ("Exit area? Press Y/N, R to restart" in the original
  game's) and is not touched. The engine draws the hint bar under it and, in an APK-built game without that
  picture, the labels on the phone's hexagons; those are what name Resume.
- **Change.** Over a dead hunter that answer ends the hunt at once, as the end at 12 s would: the death recorded
  once, no points or trophies. It reads **Main menu** (hexagon **MENU**); in a hunt started without a menu,
  where a death starts a new hunt, **New hunt** (**AGAIN**). By **N**, the pad's **B**, a tap or a mouse click:
  the pointer is now shown over this prompt (not while a pad is in use) and clicks answer it as taps do. Beside
  `EXIT.TGA` in an APK-built game the hint bar answers taps too. Escape and Select still only show or hide the
  prompt, and the return at 12 s stays. Alive, the prompt looks and behaves as before.
- **The art.** The original picture still says "Press Y/N": **N** leaves for the menu as **Y** does there.
- **Tests.** Synthetic, headless: `c2-pc` `hunt_view::flow::tests`; through the view on a real game:
  `hunt_view::view_tests` (ignored). Not checked by hand.

## 2026-11-30 — A failed save outside DHC OS: kept for the run, with a corner notice

PC and Android.

- **Before.** With DHC OS off a failed save was only logged; since this release it was also tried once more as
  the hunt closed, after which it was dropped.
- **Kept.** A finished hunt's writes now wait in a queue that lasts the whole run (`c2-pc` `save::pending`),
  not in the hunt: they are tried again at the next save, every 5 s, when the app is suspended and when it
  closes. Until written, the hunter's save and record read as if they were, so the menu and a new hunt show and
  build on what was earned and no older save is written over it. A change a menu saves replaces the waiting save;
  deleting the hunter forgets it. A file that fails holds back later writes to it, so lines stay in order.
- **Notice.** "Save failed - still trying" in the bottom left corner, drawn by the app over whatever is shown:
  the hunt, or the menu after the hunt has closed to it. It takes no input, holds nothing up and goes when the
  write succeeds. A hunt started from the command line that closes the game has no screen left: it is in the
  terminal and the log.
- **Detail.** Each new failure is printed to stderr (the launcher keeps lines that say "error") and logged, with
  the path and the system's reason, as is a later success; if the last try as the game closes fails, both say the
  game is closing with the hunt not saved.
- **Limit.** The queue is in memory: a game killed, or closed while the write still fails, loses what is waiting.
  It is said, not prevented.
- **DHC OS** keeps its failed-save screen; its hunt's writes are the screen's to retry or give up, and show no
  corner notice. A save left waiting by the original screens still shows the notice if DHC OS is turned on.
- **Tests.** Synthetic, headless: `c2-pc` `save::pending` and `hunt_view::flow::tests`; over the real menu:
  `hunt_view::view_tests` (ignored). Not checked by hand or on Android.

## 2026-11-30 — Console DHC OS hunt screens: shared pieces and the 3DS

The 3DS has the field menu, countdown and recaps of "DHC OS hunt screens" while DHC OS is on (the default).
With it off, the pause, leave prompt, death timing and end of a hunt are as before.

- **Shared.** `c2_core::dhc::hunt_end::console` runs a console hunt's screens: input, finishing once, the
  save written before the record, a failed write shown and held, and what follows. Its rules are the PC's
  (`c2-pc` `hunt_view::flow`), which PC and Android keep using; neither of their behaviours changed.
- **Controls.** As the PC pad: D-Pad or Circle Pad moves, A chooses, B goes back, Y retries on the recap only
  (it turns the hunter in the field). START is the live menu's button and closes it; SELECT pauses and resumes.
  A held button or touch is not the hunt's until released. The live menu always offers **Pause**: the console
  always has a touch screen, so the rows never move under a finger.
- **Touch.** A tap acts on release over the button it began on; the recap's list drags. Touch opens the paused
  menu with the **Pause** button; the trophy room has a **Leave** button.
- **Death.** The recap comes after the death camera's 6 s, at once with the death animation off, or on A,
  START or a tap. A dead hunter's camera cannot be paused.
- **A and B on the death prompt.** Confirmed: the 3DS read them only while `exit_prompt` was set, and the
  prompt a death raises by itself does not set it. Y and X restarted; otherwise the hunt returned to the menu
  at 12 s. DHC OS replaces that prompt. With DHC OS off it is unchanged, and now pinned by a test.
- **Safe writes, in every look.** The saves and records were rewritten in place. The new bytes now go to
  `.new` beside the file, the old file is renamed to `.old`, the new one takes its name, and `.old` is removed
  (`c2_core::save_file`; the SD card's rename does not replace a file). A write cut short between the renames
  is finished at the next start or read. A save that is there but does not parse, or a record that can't be
  read, is not overwritten: the write fails and says so. Formats and names are unchanged.
- **Test script.** `cam` pauses without showing the field menu. A script that left a hunt with START then A
  now resumes it under DHC OS; set DHC OS off, or choose **Leave hunt**.
- **Tests.** Synthetic, host: `c2-core` `game::tests::console_end` and `save_file`, `c2-cook`
  `tests/hunt_end_3ds.rs` (the layout of every screen, and the original prompt's rules). The app's wiring,
  drawing calls and SD writes are build-checked only. Not run on a console or an emulator.

## 2026-11-30 — Console DHC OS hunt screens: the Wii U

The Wii U has the same screens while DHC OS is on, through the shared console pieces above. With it off, the
exit prompt, the death page after 12 s, restart and leaving are as before.

- **Drawing.** `debrief.rs` draws one panel into the hunt overlay's 1024x1024 texture, which both displays
  show; while it is open the GamePad shows the world instead of its map, as during death playback. The
  blinking line is drawn twice, bright and dim, and blinking only changes which strip is shown. The countdown
  takes the prompt's place, moved to the top.
- **Controls.** As the 3DS, with + for START and D-pad Right, today's pause, for SELECT. In the field menu
  D-pad Right does not move the focus. The GamePad map gains a **MENU** button (DHC OS only) so the menu opens
  by touch; in the trophy room it opens the frozen menu, as + there leaves at once.
- **Rust and C.** Under DHC OS `c2_hunt_dead` and `c2_hunt_outcome` answer 0, so main.c's death page and
  leave path don't run; `c2_hunt_screens` runs the screens after the ticks and says when to restart or leave.
  Rust finishes and saves the hunt.
- **Survival.** A survival left alive writes the record and no save, as the Wii U did before.
- **Saves, in every look.** The save and record are read and written from Rust through
  `c2_core::save_file`, with four SD primitives in main.c (`FSRename` and `FSRemove` are new there), and each
  write is flushed. A file that couldn't be read at start is not written over. The 256 KB limit on what was
  written is gone. With DHC OS off a failed write is logged, as before.
- **Tests.** Synthetic, host: `c2-core` `tests/wiiu_debrief.rs` (screens, layout, files, and the look off) and
  `tests/hunt_screen_test.c` (the MENU button). `main.c`, `hunt_end_ffi.rs`, `sd_disk.rs` and `lib.rs`'s
  gating are not host-tested; the Rust is checked and linted, and `main.c` was not compiled. Not run on a
  console or an emulator.

## 2026-11-30 — Consoles with DHC OS off: failed saves and the dead hunter's prompt

3DS and Wii U. PC and Android behave as before.

- **Failed save, before.** The 3DS ignored a record that couldn't be written and said "save failed" once on the
  title; the Wii U logged it and its title still said the hunt was saved.
- **Shared queue.** PC and Android's queue moved to `c2_core::save_queue` (`c2-pc` `save::pending` is its files
  and reporting; its tests are unchanged). The 3DS holds it for the run (`save_queue::console`): hunts' ends and
  the menu's changes that fail wait in order, read as written (a waiting hunter keeps its slot), and are tried
  again every 5 s. DHC OS hunts keep their failed-save screen; their writes go after anything still waiting for the
  same file, so an older save never lands on a newer one.
- **Wii U.** Its menu already holds the whole save and record, so what failed stays there
  (`menu::profile`): marked, tried again from the frame calls main.c already makes, and written whole, which
  carries it along with any later save.
- **Notice.** "Save failed - still trying": 3DS top screen bottom left, above the hint bar; Wii U bottom left
  over the hunt (a fourteenth overlay region; at most thirteen show, so `menu.h`'s buffers are unchanged) and top
  right on the menus, where the buttons are along the bottom. The title says "not saved yet" until the write
  succeeds. The file and reason go to the 3DS's `save.log` and debug output, and to OSReport on the Wii U.
- **3DS death prompt, departure from the original.** The app read A and B only for a prompt asked for with START.
  Over a dead hunter both now confirm, ending the hunt at once as the end at 12 s would (the death recorded once,
  nothing banked): **A = yes**, **B = main menu**. A bottom-screen **MAIN MENU** button over the map does the
  same, shown only then; the 3DS prompt had no touch answer. The prompt alive, the prompt's timing, Y / X and the
  return at 12 s are unchanged.
- **Wii U death.** No change: it raises no prompt over a dead hunter, and its death screen already offers
  **Restart hunt** and **Main menu** by buttons and touch. B does nothing there, as before.
- **Pause hints.** Checked on both consoles: each names what its buttons do, so nothing changed.
- **Tests.** Synthetic, host: `c2-core` `save_queue` and `tests/wiiu_debrief.rs` (`saves`), `c2-cook`
  `tests/hunt_end_3ds.rs`. The 3DS wiring and drawing and the Wii U's `lib.rs` and `hunt_end_ffi.rs` calls are
  build-checked only; `main.c` is unchanged. Not run on a console or an emulator.

## 2026-11-30 — Wii U survival recap wording

The Wii U writes a survival's kills and wave to the record and no save (as before DHC OS's screens), but the
shared recap ended in **SAVED**. A console's `Store` now says whether it writes a survival's save
(`keeps_survival`); where it doesn't, the last line reads **RECORD ONLY: NO SAVE**, which also holds for a survival
that left nothing to record. PC, Android and the 3DS write the save and still say **SAVED**. What is saved is
unchanged. Tests: `c2-core` `tests/wiiu_debrief.rs` (`saves`) and `game::tests::console_end`.

## 2026-11-30 — Recovery copies of a hunt that can't be saved

All platforms, both looks. Nothing here is in the original.

- **Before.** A hunt whose last write failed as the game closed was dropped.
- **When.** As the PC and Android game closes; on Android also at suspend, since the system may end a suspended app
  without a further word; as the 3DS app closes; and on the Wii U before every release of the SD card, since the
  app may close from there. Only what is still unwritten after one more try is copied, and the same data once.
- **Where, in order.** A folder that doesn't share the saves' folder, then a last resort.
  PC: the per-user state folder (`$XDG_STATE_HOME`, `%LOCALAPPDATA%`, the home folder on macOS), reachable and
  kept across restarts; then `c2rs-recovery-USER` in the temporary folder, often another file system but possibly
  emptied. A folder there must be this user's own and not a link, and files are only created new. A run with its
  own data folder (`menu-parity`, `regress`) keeps copies inside it.
  Android: `files/c2rs-recovery`, beside the saves' folder but reachable over USB; then the app's private storage,
  another mount, whose copies the next start moves to the first folder, as a player can't reach them otherwise.
  Consoles: `c2rs-recovery/APP/` at the card's root, which rebuilding or damaging the app's folder doesn't touch;
  then `recovery/` in the app's folder. Both are on the same card and can fail together.
- **Files.** `NNNN-trophy0N.sav` and `.rec` as they would have been (the record read from where it is, with the
  waiting lines added), `NNNN.txt` naming the hunter, score, record counts and where each belongs, and
  `index.txt`. A record that can't be read yields only the waiting lines, named `.rec.lines-only`, without a zero
  `best_wave` line so they can be added by hand. A save that can't be read is noted in the text.
- **Never over another file.** A number is used only when nothing has any of its names; each file goes through
  `save_file::replace`. Each folder keeps the 10 newest complete copies by its index; only a complete new copy
  removes the oldest, never the newest. Without a readable index nothing is removed.
- **Honesty.** A copy is reported only when all its files were written; otherwise the next folder is tried, and the
  reasons are reported (a partial copy's files are left where they are).
- **No automatic restore**: an older copy must never replace newer progress. The manual steps are in
  `docs/PLAYING.md`.
- **"Leave without saving"** keeps its meaning: the player was told twice, so the hunt is discarded and not copied.
  Closing the game while the failed-save screen is still open is not that choice and is copied. A copy Android
  made at a suspend before the choice stays, unused unless the player restores it. A deleted hunter's waiting
  writes are dropped without a copy.
- **Not covered:** a crash, a forced close, power loss and the 3DS out-of-memory exit, which may not allocate. A
  menu change that fails on PC or Android with no hunt waiting is only logged, as before.
- **Memory.** Nothing is held for it beyond what already waits; writing a copy reads the record once and builds
  each file in memory, as a save does.
- **Tests.** Synthetic, host: `c2-core` `save_queue::recovery` and `tests/wiiu_debrief.rs` (`saves`), `c2-pc`
  `save::pending` and `save::recovery`, `c2-android`. The 3DS wiring is build-checked only. On the Wii U,
  `main.c`'s `card:` paths, folder creation (`c2_sd_mkdir`), app folder name, log routing and the call before an
  SD release without a hunt were not compiled. Not run on a console, an emulator or a device.

## 2026-11-30 — The death prompt without a menu has one entry

PC and Android, DHC OS off, a hunt started without a menu (`c2-pc hunt`). Over a dead hunter **Y** (leave), **R**
(restart) and **N** all start a new hunt, recording the death once, yet the bar read **Leave**, **Restart** and
**New hunt**. It now has the one entry "Y / R / N New hunt" ("A / Y / B" with a pad; Enter also answers, as
before); an APK-built game's phone menu shows one **AGAIN** hexagon in the middle place with the same keys, and a
tap or click on the entry answers it. No key does anything new. `EXIT.TGA` is the game's art and is unchanged.
The prompt alive, and over a death with a menu to go to, is as before. Tests: `c2-pc` `hunt_view::flow::tests`;
through the view on a real game: `hunt_view::view_tests` (ignored).

PC and Android, a game built from the player's APK. The hunt's top-middle "menu" tab was drawn with the compact
keyboard/pad HUD (compass, ammo count), so it showed on PC and under a controller. It is a touch button: it now
draws only while `Touch::on` (the last input a touch, nothing over the hunt), the state the other touch buttons
(stick, fire, call, weapon, lights) already use, so a key, the mouse wheel or a pad hides it and a touch brings it
back. Its hit area was already gated the same way. No new state; the compass and ammo count stay. Check:
`testing-needed.md` "APK menu tab hides" (the drawing needs a GPU and the player's APK, so there is no headless test).

## 2026-12-03 — Rifle sway option and hold breath

The original PC game sways the rifle (`wpnDAlpha`, `wpnDBeta`); the Android game has none. A game built from the
Android APK (the phone's `HUNTDAT/MOBILE` kit) therefore has the aim steady by default, and its options offer a
**Rifle sway** switch (`PcSettings::rifle_sway`, off by default, stored in `c2rs.cfg` like the other PC settings).
The row is hidden in every other game, which keeps the original's sway: `instance_rules::apk_base` (set when the menus
load the kit) drives the hiding the way the locks and DHC-only rows are hidden, so it is absent from the original
menus, the DHC OS tabs and the phone layout alike. A hunt applies `instance_rules::sways(kit, settings)` to
`HuntOptions::rifle_sway` (default true in `c2-core`, so the consoles and the parity tools are unchanged). Off, both
the view model and the shot direction are steady, as crouching already made them.

**Hold breath** is new (not in either original): `c2_core::game::breath`, a 3 s reserve that drains while the
button is held and refills at half speed (6 s from empty). Running dry leaves the hunter winded: no holding until
1.5 s has refilled, so it cannot be held for ever. While held, sway is zero for the view and the shot. It does nothing
(and drains nothing) while sway is off. Left Ctrl holds it on PC, except while Ctrl is the Strafe binding and a turn
key is down (that is a side-step; the save file's key map is the original's format and gets no new binding). On the
pad, a click of the right stick holds it. That click already cycled the purchased lights, so while the aim sways a
tap (under 0.3 s) still cycles them, on release, and a longer press is the breath; with sway off the click cycles on
press as before. The hint bar shows the entry (and "R stick tap: Lights") only while the aim sways. No touch button:
sway is off by default in the APK game and the touch layout has no free place for a held button.

## 2026-12-03 — APK hunt HUD: ammo as pictures or a count, top left

In a game built from the Android APK the hunt HUD drew the bullet pictures and the compass's "AREA MAP" caption
over each other, and a numeric count at the upper right. The caption is removed from the HUD (the map screen keeps
its title). The ammunition is now one choice, `PcSettings::ammo_count` (`ammo_count` in `c2rs.cfg`, off by
default, options row "Ammo as count (6/6)", shown only in an APK base like Rifle sway): bullet pictures or the
count, both at the top left, with the compass moved below them. Other games are unchanged. The right mouse button
now also draws or holsters the weapon in the hunt (as E does) unless Mouse2 is bound to an action or the map is open.

## 2026-12-03 — First-run leftovers

- **Unreadable `c2rs.cfg`.** A settings file that exists but cannot be read as text (not found is a normal first
  run) is copied to `c2rs.cfg.unreadable` before the next save writes over it. If the copy fails, the save is
  skipped and logged, so the file is never destroyed. An earlier `.unreadable` copy is not replaced.
- **DHC OS hint.** A failed write of the terminal switch no longer marks the instance as asked (it is asked at the
  next Play) and the game is not started over the error message.
- **Closing the window removes a never-saved instance**, as Cancel does (same checks: only when the file is still
  as written). Decided by the maintainer.
- **Android survival.** The Android app takes no arguments, so the Survival switch travels as an empty
  `files/offer-survival` marker written by the launcher's package and pushed by Install over adb; `c2-android`
  turns it into `--offer-survival`. A game built from an APK already offers survival.
- **Greyed build buttons** (Windows, Android) say why underneath: a task running, no saved instance in use, or no
  output folder. The Android page shows nothing else for a missing instance.

## 2026-12-03 — Hyaenodon drew black: stale import, loud failure

- **Cause.** The Ice Age APK names the Hyaenodon's texture after the model's internal name
  (`hyaenodon_model.tga`), not the file stem (`hyaenodon.3dn`). Before the internal-name fallback in
  `c2_formats::mobile::car_from_in`, the converter found no texture and wrote a `.CAR` with an empty one, which
  draws black. The current converter reads the APK correctly (the 32-bit, bottom-left-origin TGA decodes upright
  and the model renders textured); the black model came from `.CAR`s converted earlier and kept in a recipe's
  `ice-age` add-on files (pinned by hash), so every game built from that add-on showed it.
- **Guard.** `car_from_in` now fails for a character with no texture under either name instead of writing a
  black model. Weapons and misc models are unchanged (some have no texture of their own).
- **Repair.** A stale add-on is not patched; it is rebuilt from the APK (`c2-pc mobile`) and its recipe hashes
  updated.

## 2026-12-03 — Radar dots set in the Variant manager

- **Problem.** An alternate skin whose own `_RES.TXT` entry carries `radar = TRUE` and a colour (Anachronous: purple)
  shows that dot on the map and radar, and nothing in the recipe could change it.
- **Answer.** `[[settings.species.radar]]` (`id` = a skin's variant ID or a species ID; `dot` = `"none"` or
  `"#rrggbb"`, absent: the game's own; `always` = true) is set in the Variant manager: a "Radar dot" picker (Same as
  the game's, Custom colour, No dot) on every skin row, and an "Always show on radar" box per dinosaur. An active
  build writes the answers into the built `_RES.TXT` as `radarDotR/G/B`, `radarHide = TRUE` and
  `radarAlways = TRUE` (`c2_mods::species::radar`); the original engine ignores them. The authored `radar` mark is
  never rewritten, because on a roaming animal it also names a hunt-menu category.
- **Rules** (`c2_core::game::radar::classify`). No dot beats every other rule, a tracker's included, whatever the
  radar or "Secret dinos on radar" settings say. A dot colour replaces the colour of any dot except a tracker's.
  Always adds a dot (the authored colour, else the secret blue) where no rule gives one, and the map draws it without
  the radar equipment; a dead animal never shows. Always on a species marks all its skins; a skin set to No dot stays
  hidden. No dot over a tracker is intended: the original game had hidden dinosaurs that never appear on the radar,
  and this option returns that to players.
- **Limits.** Only skins with an entry of their own in the built game can differ from their dinosaur; a model-only
  skin spawns as its dinosaur's entry and shares its dot. The Add window does not ask: a skin is set on its row after
  it is added. Only the PC map reads the new keys so far; the 3DS and Wii U maps do not draw radar dots yet.

## 2026-12-03 — Repository identity, community files and deferred hardening (RV-REPO-META, RV-COMMUNITY, RV-S2)

**Repository identity (RV-REPO-META).**
- The repository is to be named `C2RS-Hunter-Engine`; the short name is **C2RS** ("Carnivores 2, Rust"). A bare
  `c2rs` is taken by unrelated projects, so the long form carries the identity and the short form stays the
  name of the code: `c2-` crates, `c2rs` config folder, `io.github.c2rs` package ID. Neither name was in use on
  GitHub or crates.io when checked. The repository name and the Rust package names need not match.
- The README subtitle reads "Carnivores 2, rebuilt in Rust", and a sentence maps the names. The README states the
  Claude and ChatGPT contribution plainly; the name does not hide it.
- The banner uses a relative path. The license file is plain MIT, so GitHub detects it; the scope statement (the
  license covers only this repository's code; the game and mods belong to their owners) sits in the README Legal
  section.
- The repository description, the `reverse-enginnering` topic typo and the topic set are GitHub settings, changed
  by the maintainer.

**Community files (RV-COMMUNITY).**
- A Feature Request form and `ISSUE_TEMPLATE/config.yml` (blank issues off; Discussions and private security
  reports linked). The form sends bugs back to the Bug Report form.
- `SECURITY.md` names `cargo deny`, which is what CI runs. The Code of Conduct states a 7-day acknowledgement.
- `CODEOWNERS` is removed: there is one maintainer, and the file only matters with a `main` ruleset and a second
  reviewer. Add it back with the second reviewer. The wiki stays off: `docs/` is the one source of documentation.

**Deferred (RV-S2 follow-ups). Reopen only with the evidence named.**
- Release `overflow-checks` stays off. PC measurement: about 3% more CPU time, binary +1.4%. The consoles are
  CPU-bound and were not measured. Needs: an arithmetic audit, hardware play, and a recheck of the Wii U
  `c2-formats` `opt-level = 1` workaround.
- A CI fuzz job for `c2-formats` is not added: it needs a new crate, `libfuzzer-sys` and a nightly toolchain with
  `cargo-fuzz` in CI. The next step is cheaper: seeded random-input tests on stable (fixed seeds, malformed input,
  a regression test for every failure found). They do not replace coverage-guided fuzzing; revisit it once they
  stop finding failures.
- Done: the 3DS cooker prints a line for a menu picture it cannot use (over the console ceiling, unsupported
  TGA type). Not done: a warning from `c2-cook --target wiiu`, which copies files undecoded, and any change to the
  4096 x 4096 ceiling. Whether a console can hold that size is unmeasured; needs hardware memory figures.

## 2026-12-03 — A damaged save blocks writing until the player decides

Context: `save_file::store_save` never replaces a file that is not a readable save, so a damaged
`trophy0N.sav` made every later write fail and wait in the save queue, with only the "Save failed - still
trying" notice, while the menu showed a fresh "Hunter".

Decision: a damaged save may block saving, but never silently. Before the menu opens, the 3DS shows a
warning (`c2_core::save_file::damaged`, host-tested): A starts a delete, a second A confirms it (B keeps the
file), B exits the app with the file untouched so it can be copied off the card. Deleting also removes
the `.new` and `.old` leftovers beside it; the hunter's `.rec` is kept. Nothing writes over the file in any
path. START counts as B. The check covers the hunter in `settings.hunter` at start; other slots that
cannot be read are not listed, and their slot counts as taken. Test scripts that press START and A only meet
the screen with a damaged save.

Wii U: the menu keeps the hunter's whole files in memory and copies an unreadable save into
`recovery/` instead of writing over it (`an_unreadable_save_is_copied_with_a_warning`). The shared
`Prompt` is available there; wiring a screen is left to the Wii U menu work so as not to collide with it.
Touch buttons on the 3DS screen are not added (A and B only).

## 2026-12-03 — Recipe format reference and the defects found writing it

`docs/RECIPES.md` is the reference for the recipe file format: keys, which tool applies which setting, names
and IDs, errors and a complete example. `MODDING.md` keeps each feature's behaviour and links to it. A test
(`c2-mods/tests/docs_recipes.rs`) loads every recipe example in it and fails on a parse error or an unknown key.

Corrections applied from the review: `verify` checks the base game and hashes only; overlays and standalones
are used whole; the launcher, not `c2-pc` or `c2-cook`, applies `[settings.balance]`, `menu`, `offer_survival`,
`pictures` and `tuning`; `c2-cook --recipe` dropped weapon restrictions and species answers (fixed in the next entry); a weapon name that
matches more than one weapon picks the first (`#2` names the second) and only an unknown name stops the build;
blood and death animation locks need schema 3 (older builds refuse the recipe); secret dinos per map is locked
on the 3DS; flee limits are read on every platform that has the option; hand rules do not reach consoles.

Code changes: the validator no longer warns that `priority = "custom"` falls back to hunter, and no longer
warns that Wii U and VR ignore flee limits (both read them when the player turns bounded fleeing on).
`c2-pc recipe ... --balance` is refused instead of ignored.

Open when this entry was written and settled in the next entry: `recipe verify` passed recipes that `build` refuses;
the launcher hid a recipe that failed to load; `c2-cook --recipe` ignored restrictions and species answers; silent
no-op entries (empty `files`, duplicate ids, map groups without `enabled`) passed.

## 2026-12-03 — Recipe defects settled: verify, the launcher list, c2-cook, silent no-ops

The four defects left open by the entry above are decided and fixed.

- **`recipe verify` refuses what `build` refuses.** After the base, hash and overlay checks it calls the same
  `prepare_build` the build does, in memory (standalones are combined into a scratch folder that is removed),
  and the same `refuse_wrong_answers` check of rarity and links. An unknown `load_order` id, a missing patch
  file, a weapon restriction naming no weapon and a failing combine now stop `verify` with the build's own
  message. It also prints the load warnings (unknown keys). Cost: `verify` takes as long as the merge.
- **The launcher still hides a recipe that fails to load, and now says so.** The home screen lists each one in
  red above the grid: its path under the recipes folder and the load error.
- **`c2-cook --recipe` applies weapon restrictions and species answers**, for recipes without standalones
  (those still go through `c2-pc recipe build`). The species build steps (registries, add-on sources, identity,
  score, radar, skin and link answers, the registry file) moved from `c2-pc` to `c2_mods::species::pipeline`
  so both tools run one implementation; `c2-pc`'s `species_cli` re-exports it. The cooker writes the registry
  as a layer over the merged game (`registry_layer`) for its existing cooked-registry step, honouring the
  recipe's `[settings.species] registry` (active by default) and refusing the same wrong rarity and links.
  Cooking from a base game that cannot be read as a registry source warns and leaves the answers out, as
  `c2-pc` does. `c2_mods` gained a `tracing` dependency for the moved code.
- **Silent no-ops are not silent.** An entry (add-on, overlay or standalone) with no `id`, with an `id` used by
  another entry (case ignored, across the three kinds) or with an empty `files` map makes the recipe fail to
  load (`Recipe::check_entries`); the entry did nothing before, so a recipe that loaded was hiding a mistake.
  `[[settings.dhc.map_groups]]` without `[settings.dhc] enabled = true` is a warning from `validate`
  (`settings.dhc.enabled`). Bundled recipes were checked: none has an empty entry or a repeated id.
- **Mod-folder advice, and Choose from list (2026-12-03).** Fix missing's message, the Settings panel and the
  recipe check page now say the same thing: unpack each download into its own folder inside one mods folder
  and add that folder under Settings (Mod and add-on folders). The check page's missing panel has **Add a mod
  folder...** (appends to the same list through `Config::add_search_dir`, saves, and searches at once) and
  lists the folders searched. The Settings panel says "No folders yet." when the list is empty. Each entry list
  in the editor has **Choose from list...**: every entry of every other instance that has a remembered folder
  that still exists, grouped by content (hash set with common wrapper folders removed, kind and `loose`), so
  the same download under two ids is one row. A row is addable only after its folder has been hashed against
  the entry's files in this session (one worker job per distinct folder and file list, shown progressively;
  nothing stored on disk; **Check again** clears the results). Adding copies `id`, `files`, `loose`, folder
  hint, author and link (the most common non-empty value) and the folder, which goes only into the launcher's
  remembered folders; `skip`, load order choices, resolutions, variants and settings are not copied. Add-ons
  from an instance with another base or other overlays, or with no base, are pinned again against this
  instance's game (open question 2: pin again), keeping `id`, author and link. Rows already here (same content
  under any id), under an id with other files, or using a folder another entry here uses are greyed with the
  reason. Not done: re-hashing at **Add** time (Play and Build keep their own hash checks), the author or link
  conflict choice on the row (the hover says the instances disagree), the "listed against <base>" label, and
  phase C. Android and Windows control names: the texts were already corrected (Reading B); the Android error
  label is guarded by the first-run operation test.

## 2026-12-03 — DHC OS menus: what is left after the controller and touch work

PC and Android. Follows the 2026-11-30 entry on controller, touch and small screens.

- **Trophy room actions** are reachable without a keyboard. The hint line is now a row of buttons, each
  at least 11% of the screen's height tall: move left and right, remove, lock, and Yes and No while a
  question is up. Taps and (with the pointer free) clicks press them. The pad uses the D-pad to move, X to
  remove, Y to lock, and A and B to answer; Select and Escape still leave as before. The keys are unchanged.
  The labels name the keys, or the pad's buttons after a pad was used.
- **Compact list rows grow on a narrow phone.** The setup, index and hunter lists use rows up to 72 canvas
  units tall (never under 56) where 56 units would be under 48 dp, judged by the reported density (an
  unknown density keeps 56). Fewer rows then show; the lists scroll as before. The options keep 56, since
  their tabs are laid out for eight rows. The canvas stays 600 units tall, so a phone under about 360 dp
  tall still cannot reach 48 dp on every control (tabs, chips and buttons stay 56 or 72 units).
- **Advanced UI, compact.** Beside the large BACK button, the carousel's chevrons are 56 by 72 units
  (26 by 52 otherwise), and the stage trail's targets are 56 units tall. Its other sizes are unchanged.
- **Text overlaps.** In the plain setup at the 4:3 size the earnings figure ran into the tranquilizer
  label, and the observer label into DEPLOY (measured with the font's widths; a test now guards it). The
  earnings now follow the budget meter, which is shorter, and the time, tranquilizer and observer boxes
  are re-spaced to hold their labels and stop short of DEPLOY. The Advanced title was measured: the stage
  trail never overlaps the hunter's name, which is hidden when the trail reaches it (a 4:3 window with
  the World stage always hides it).
- **Compact threshold stays 700 dp.** Phones and 7-inch handhelds (a canvas under 700 dp tall) get the compact
  sizes; 10-inch tablets, about 800 dp, do not. The existing "DHC OS large menu text" option is now also
  shown on Android and forces the compact sizes there (default off, the screen decides). There is no launcher
  override: the option is the override.
- **Suspend.** The original options screen is also saved when the app is suspended or closed on it, as the
  terminal's already were. A hunt in progress is still not saved (2026-11-30, open question 17).
- **Not covered:** display cutouts (the content has a 16-unit margin and no inset handling), CRT legibility
  and the compact skin box need a device.

## 2026-12-03 — All skins of a dinosaur in one radar colour

Follows "Radar dots set in the Variant manager" above.

- **Answer.** `[[settings.species.radar]]` takes `same_color = true` on a species ID (absent or false: off, so
  recipes written before load and play unchanged). It is set by the Variant manager's "All skins have same radar
  colour" box on each dinosaur, beside "Always show on radar"; a gendered pair writes it on both species. Like the
  other radar answers it is presentation only and keeps schema 1: an older build warns about the unknown key and
  its launcher drops it on save. On a skin's variant ID it does nothing and the build notes it.
- **Build.** An active build writes `radarColorOf = N` into every other skin's `_RES.TXT` entry, `N` being the
  built game's character index of the species' default skin (`c2_mods::species::radar`). Character indices are
  already what the registry file (`SPECIES.TOML`, the cooked `_SPECIES.TXT`) relies on, and nothing after the
  species answers reorders characters. The original engine ignores the key.
- **Runtime** (`c2_core::game::radar::in_species_colour`, through `Hunt::radar_dot`, so the PC, Android, 3DS and
  Wii U maps share it). The skin's own data still decides whether it shows and its "?"; the colour and kind come
  from classifying the same animal with the default skin's resolved tuning, so the default's authored colour, its
  own recipe dot colour, or its kind's colour (green picked, blue secret) is drawn. Resolving at hunt load, not at
  build, keeps per-map, per-time and per-pick colours (`overwrite` blocks) correct. A tracker hit keeps its colour,
  "No dot" on a skin still hides it, and where the default would show no dot the skin drops its own colour for its
  kind's. A per-skin custom colour on another skin is overridden (the build notes it; the launcher greys that
  picker); a custom colour on the default skin becomes the whole dinosaur's.
- **Chosen without a decision needed.** Only the colour is shared, as asked; visibility and the "?" stay per skin,
  since they change what the player can find, not how it looks. Revisit if the "?" should follow too.
- **Limits.** As with the other radar keys, only games read through the Modder's Edition dialect (`mee::tune`)
  read it; skins of the original dialect carry no radar colours. Model-only skins given an entry are copies of the
  default entry, so they already share its authored colour, but not a recipe dot colour set on the default (the
  copies are made before the radar answers; unchanged by this entry).
- **Tests.** `game::radar::tests` (`in_species_colour`: visibility, "?", picked, default colour, hidden, tracker,
  own dot overridden), `game::tests::wildlife` (through `Hunt::radar_dot`, self and missing references ignored),
  `tests/radar_authored.rs` (the key reaches `Tuning`), `c2-mods` `species::radar::tests` (key written on the other
  skins only, once on a rebuild, note for a skin ID and for an overridden skin colour, settings and recipe round
  trip, schema 1, older entries default off), the launcher's radar picker test, and `docs_recipes.rs` over the new
  example in `docs/RECIPES.md`.

## 2026-12-04 — "Show secret dinosaurs on radar": default off

- **What existed.** D61's "Secret dinos on radar" (`secret_radar`; `RadarPolicy`, `HuntOptions::secret_radar`, the lock `Lock::SecretRadar`, rows on PC, 3DS and Wii U) already hid exactly the blue dots when off, default on. It is reused; nothing was added beside it.
- **Change.** The player-facing label is "Show secret dinosaurs on radar" (3DS keeps the short "Secret dinos radar" row; the `secret_radar` key and `Lock::SecretRadar` keep their names). The default is **off** everywhere: `HuntOptions`, `RadarPolicy::default()`, `PcSettings` (so Android), the 3DS settings and the Wii U `HuntChoice`. A settings file written by an earlier build stores `secret_radar = 1` explicitly and keeps it; files without the key, and new installs, are off. A recipe lock still fixes either value, and the launcher's lock starts at off as before.
- **What a blue dot is.** Blue is the default colour of `RadarKind::Secret`: a huntable animal that is not picked and that nothing marks, plus a picked animal marked `radar = FALSE` (drawn blue so it reads apart from targets). Only that kind is suppressed when the setting is off. Green (picked), tracker colours, authored `radar = TRUE` (with its colour and "?"), the water setting, a species' `radarAlways` dot and a recipe dot colour are decided by their own rules and show in both modes. A dot colour only recolours a dot that exists, so it does not bring back a suppressed blue dot.
- **All skins in one colour.** The skin shows per its own rules; its colour comes from the default skin's dot (`in_species_colour`). With the setting off, a default skin that would be blue has no dot, so a marked skin keeps its own visibility and "?" but draws the kind's default colour instead of the blue it would have borrowed; a skin nothing marks is hidden like its default.
- **Tests.** `radar::tests::the_setting_defaults_off_and_blue_dots_follow_it`, `game::tests::wildlife` (default off, blue only when on, picked and tracked unaffected; the existing radar tests set it on explicitly), `c2-pc` `instance_rules` (default off, older file, round trip both values, lock). 3DS and Wii U compile against the same core.
- **Follow-up.** The Wii U C menu and 3DS rows keep their wording; their on-device text and default need a hardware check.

## 2026-12-04 — Weapon hands: the instance's rules outrank the player's file

Replaces the order of 2026-11-21 (mods < recipe < player's `hands.txt`) with **mods' rules < the player's
global `hands.txt` < the instance's rules** (`[[settings.hands]]`). The hands editor moves into the launcher
(LAUNCHER-HANDS) and writes the instance's choices to the recipe, so what the instance's author set must win
on every machine; the global file stays the player's default for models no instance names.

- **The build marks the instance's entries.** `c2_mods::hands::push` writes them into the built `_HANDS.TXT`
  with a `scope instance` line under the `model` line (`c2_formats::hands::Model::instance`,
  `Hands::with_instance`). Older readers skip the unknown line. `Hands::with_user` leaves a marked entry as it
  is and replaces only the unmarked (mods') ones, so the readers needed no new logic: `c2-pc` (`menu/specimens`
  `hands_under`), `c2-vr` (`guns::overrides`) and the launcher's `hands::bake` (Android and Windows packages)
  all go through it. A package therefore keeps the instance's entries and still gains the player's for other
  models. Tests: `c2_formats::hands` (`the_instances_entry_is_marked_and_outranks_the_players`), `c2-mods`
  `hands`, one test in each reader.
- **The editor's own state.** The editor shows the game's mod rules, the global file and the instance's
  entries separately (see the weapon list in `c2_mods::hands_list`); `hands.txt` is never changed by it. The
  `c2-pc hands` command still edits `hands.txt`; for a model the instance names it says so and its edit has
  no effect in that instance.
- **Weapon matching.** The weapon list (`c2_mods::hands_list`) takes each menu weapon's `_RES.TXT` definition
  through `MenuData::weapon_defs`, the code `c2-pc`'s specimens now call as well, so a gun in the editor is
  the gun `c2-pc` shows and its model hash is the one the rules are looked up by.

### The editor in the launcher (LAUNCHER-HANDS)

- **One page, no second window.** The launcher's **Open editor...** / **Edit** / Options > Weapon hands...
  open `recipe_edit/hands_view.rs` over `hands_session.rs` (state, tested without a window). The 3D view is
  `c2_formats::portrait::render_view`, software, at most 900 pixels a side and redrawn only when the camera,
  the rules or the hovered piece change; its per-pixel face id is the pick, so no second picking path. Speed is
  unmeasured on large models. `c2-pc hands` stays, and edits `hands.txt`; the launcher's old Destination that
  started it is gone.
- **Writing.** **Use this one** writes the gun's whole rule set to the recipe draft, or removes the entry when
  it equals the game's own rules (the mods'); nothing is written for an untouched gun with no entry. Guns are
  keyed by the model file's hash, so guns sharing a file change together. Closing with changes not used asks;
  Save and exit with such changes says they were left out. Importing while changes are unused is refused.
- **Import.** `hands_import` plans an import (added, replaced, same, not in this instance) and applies it on
  Apply; with the game's weapons not yet read nothing is left out, and the Advanced list marks entries the game
  lacks once they are. A companion `<recipe stem>.hands.txt` is offered on **Import recipe...**. Files are read
  to `hands::MAX_BYTES` / `MAX_RULES`, which every reader of `_HANDS.TXT` now applies.

### Menu art instead of the model in DHC (`menu art`)

- **Where the engine decides.** The DHC OS armoury shows a scoped gun (`optic` in `_RES.TXT`: a scope overlay
  picture over the screen) by its menu picture, not its model (`Specimens::arms[k].scope`, read by
  `prep_previews` and `flat_weapon`). The new rule reuses that path: `Specimens::menu_art(k)` is true for a
  scoped gun or one whose rules say `menu art`, and both callers use it. The OPTICS fact still follows `optic`.
- **A rule, not a setting.** `menu art` is a `Rule::MenuArt` line in `_HANDS.TXT` (`menu_art = true` in
  `[[settings.hands]]`), so it takes the same road as the hand rules: the same precedence (mods < global
  `hands.txt` < instance), the `scope instance` mark, `Hands::write`, Undo, Reset, Use this one, the gun's
  status, import and export. It hides no face (`HandMask` ignores it). "Leave the engine default" is the
  rule's absence: the box can force the picture on, not force a scoped gun's model on. A selection equal to
  the mod rules writes no entry, as before.
- **Readers.** `c2-pc` looks the rule up by the model file's hash when it reads the game
  (`wants_menu_art`). `c2-vr` holds guns and has no menu picture, so it reads and ignores the rule; the
  launcher's package bake carries it through the generic file write. Tests: `c2_formats::hands`
  (`menu_art_is_a_rule_that_hides_nothing`), `c2-pc` `menu_art_follows_the_rules_by_the_files_hash`, the
  launcher session's `menu_art_is_a_rule_with_undo_reset_and_use`.

### Weapon hands editor: one Save; menu art in the armoury file (supersedes the Use this one / Next gun / Done flow)

- **Save replaces the button flow.** Moving between guns is done by the list and keys, so the **Use this one** /
  **Next gun** / **Done** button and Enter-moves-on are gone. One **Save** at the bottom right writes every
  changed gun to the recipe draft (`Session::save_all`); it is the primary button only while `Session::dirty`,
  dim otherwise, and Enter presses it only then. Entries equal to the game's own rules are removed, as before.
  Status reads "changed, not saved"; Close and Save-and-exit warn about unsaved guns.
- **Menu art, root cause.** The rule was written and read correctly (recipe, built `_HANDS.TXT`, hash lookup),
  but only the armoury carousel honoured it. Opening a weapon's file (`update_file_view`) built the 3D
  schematic from `Specimens::arm_model` regardless, so the model still showed. `arm_model` now returns none for
  a gun the rules give menu art, and the file shows the picture. Scoped guns keep opening their schematic as
  before. Tests: `c2-pc` `a_menu_art_entry_in_the_recipe_turns_the_armoury_file_to_the_picture`, the session's
  `menu_art_reaches_the_built_hands_file_and_what_c2_pc_reads`. The list tags such guns `[menu art]`.


### Wii U: menu Quit uses the HOME exit path; weapon sfTransparent faces are blended

- **Quit.** The menu's Quit called `SYSLaunchMenu()` mid-session. The session then shut WHB graphics down (which
  never unregisters its ProcUI release callback) and polled the console, so the system's RELEASE_FOREGROUND could
  run `GX2DrawDone` after `GX2Shutdown`. That mechanism is a hypothesis: hardware logs after the change show Quit
  from the title still needs a forced shutdown, so it was at most one contributor. Quit now calls
  `lifecycle_request_exit()` (sets `lifecycle_exiting`, `lifecycle_self_exit`), resources are freed, and `main`
  ends with `lifecycle_final_exit()` (below). Host test and a source guard keep `SYSLaunchMenu(` out of `main.c`.
- **Final exit (supersedes the tail of the entry above; unverified on hardware).** Exit has not been verified on
  any path. The persisted logs end before the tail (FS client removal, SD unmount, `ProcUIClearCallbacks`,
  `ProcUIShutdown`, `WHBProcShutdown`, return from `main`), so the hang is somewhere there. libwhb only relaunches
  HBL when the title id is HBL or Mii Maker (`sFromHBL`); under any other title (a .wuhb launched from the Wii U
  menu may be one) the home menu is enabled and ProcUI expects the app to be told to exit. `lifecycle_final_exit()`
  recomputes that decision (`lifecycle_from_hbl`), and for a menu Quit that was not preceded by EXITING and is not
  from HBL it clears the callbacks, calls `SYSLaunchMenu()`, polls `ProcUIProcessMessages(TRUE)` (acknowledging
  RELEASE_FOREGROUND) until EXITING, bounded to 10 s, then `ProcUIShutdown()`. HOME/EXITING and HBL paths are
  unchanged. SD release on the way out is deferred to this function (`session_sd_release`) so `exit.log`, written on
  its own FS client, can record each stage; the last persisted line is "before SD unmount", and later steps go to
  OSReport only. `exit.log` is truncated by the first session of a run and holds the title id and `from_hbl`.
- **Holo sights.** The original draws `sfTransparent` faces blended; the Wii U treated them as cutout only, so
  holo-sight glass was opaque. Model faces now carry `vCutout` 2 (keyed and blended); `terrain.frag` outputs alpha
  0x70/255 for it, as the PC and the 3DS do. The weapon's vertices are ordered with the solid and keyed faces first;
  `c2_weapon_transparent_start()` marks where the blended ones begin, and `main.c` draws them second with source-alpha
  blending and depth writes off. World objects ignore the alpha (blending stays off for them).

## 2026-12-05 — Wii U: the scope frame model covers the screen

- **Finding.** On hardware (vanilla and Fallen Kings sniper, no `SCOPE.RGBA`)
  the frame model drew as a rounded rectangle of about 84% of the screen with
  the world unmasked around it. The frame is modelled for the original's 4:3
  camera (`RenderNearModel` with `CameraW` = 1.25 `VideoCX`, tan 0.8 across and
  0.6 down, x3 in optic mode), where it fills the whole screen. The Wii U drew
  it with the world's own camera (0.75 / 1.333 per depth, tan 1.333 / 0.75, a
  wider view), which shrinks the frame to 0.6 across (0.8 with the 16:9
  widening) and 0.8 down. The PC's view-matrix path has a different vertical
  field, so its `widen` did not carry over.
- **Fix.** `hunt_setup::gun_ndc_scale`: in optic mode the view model is
  projected with the original's camera, stretched to the whole screen
  (x 1.25 and y 1/0.6, per zoom), and the `widen` is dropped. The zoom is at
  least the original's 3, so a dialect gun with a smaller zoom still covers
  the view. Plain guns keep the world camera. Unit tests check the extent
  against the original's projection. No black overlay fallback was added.

## 2026-12-05 — Wii U: debug overlay hidden by default, Wii U is a supported platform

- **Debug overlay.** The frame-time overlay (`metrics_visible` in `wiiu-ver/perf-probe/main.c`)
  starts hidden on each hunt and is shown with hold R and tap D-pad Left. It was shown by default
  while the port was being measured; a player-facing build should not carry a diagnostic on the
  TV. V-sync stays on by default. The toggle is unchanged, so the overlay can still be shown.
- **Docs.** The Wii U is described as a supported platform, like the 3DS, not a demo. Its controls
  and the overlay and v-sync toggles moved from the README to [WIIU.md](WIIU.md#controls-and-debug-overlay),
  with the detail still in `wiiu-ver/perf-probe/README.md`. The README keeps a short Wii U section.
  Earlier entries, release notes and the changelog keep the wording they had when written.

## 2026-12-06 — Picked animals brought to another map take that map's whole set (Fallen Kings)

Report: in Carnivores Fallen Kings (own base) some animals did not move, some played no or a wrong death animation, and some spawned frozen.

- **Cause (ours).** Fallen Kings writes most animals as a placeholder (`file = 'blank.car'`, `health = 0`, `radius = 0`, clip numbers for the placeholder) with the real model, health, radius, trophy flag and `deathtype` set per map by `overwrite areaN { ... }`; the Hadrosaurus keeps even its health and clips inside `overwrite area1`. The picked-anywhere rule (2026-10-24) brings a picked animal to a map it does not live on, but took only the `file` from its first map. The animal arrived with the real model and the placeholder's `health = 0` (born dead: the "frozen" animals, in the death phase) and the base `dieAnim`/`sleepAnim` numbers (the running clip instead of the death clip). `read_picked_anywhere` now resolves such an animal (placeholder model or no health here) against the first map that supplies a model or health, with that map's time of day: model, health, radius, trophy, death and sleep clips together. Pick-conditional blocks of other maps (`overwrite charN areaM`) still do not carry over; unconditional `overwrite charN` blocks do. An animal with data on the current map, or one not picked, is untouched. After the change the real-path simulation (`c2-parity mee-sim`, now run through `read_picked_anywhere`) has no picked animal with a real model standing still except the cases below.
- **Original behaviour, kept.** The upstream engine has no `blank.car` special case: with no map overwrite an animal keeps the placeholder, spawns by the group tables (`spawngroup 1` lists nearly every animal on every map) and, with a texture of all zero (transparent), is invisible. Clip numbers beyond the placeholder's 4 clips are out of range there as here. Not picked and not on its map is therefore the mod's own data, not changed. Basilophosaurus #78 (`ai = 0`, placeholder, real only on areas 2 and 3) is such an invisible placeholder on the other maps; `overwrite char6` marks it on the radar when picked, as authored.
- **Missing `dieAnim` (Acrophyseter, Thalassocnus, Rhomaelosaurus, Iserosaurus).** Original: `deathType[0]` stays zeroed, so the death phase is logical animation 0 (`ReadDeathTypeInfo`; defaults exist only for the poacher). Our `DinoInfo::death` returns the same zeroed entry. No fallback added.
- **Mod data defects, not changed.** `BOOMSFX.car` has 1 clip with walk 1 / swim 3; Meganeurella (AI 2) uses clip 7 of a 6-clip model (still stands on map 2); `FOGHORNSFX.car` has a single clip. Several model files resolve only case-insensitively (`Isero1.car`, `Nicro.car`, the two above); the VFS is case-insensitive on every platform.

## 2026-12-06 — In-hunt Settings on the PC and Android (reverses "in-hunt Options are left out")

The earlier decisions that left options out of the hunt (the phone's OPTIONS hexagon dropped, "options stay in the main menu", `## Touch controls` and `Esc menu` above) are reversed for the PC and Android builds. The 3DS and Wii U are unchanged.

- **One screen, three looks.** The menus' options screen is embedded in the hunt as a child `Menu` (`Menu::open_settings`, `hunt_view/settings.rs`). It takes the hunter's in-memory save and the PC settings in force, and builds no hunt lists, specimens or setup art (`menu/load_lists.rs` holds what only the setup needs). The original board, the phone kit and the terminal look all end a settings-only menu with `settings_done()` instead of going to the main menu, and none writes the hunter's save (`store_me` does nothing for it): a hunt's own end writes the save, and a second writer could overwrite queued hunt saves. While it is open the view hands it update, draw and input; the hunt does not tick. Escape or Android Back closes it first; only the next press resumes.
- **Applies live, written at the hunt's end.** The child's options are copied into the hunt's save (`hunt.room.options`, whole) and the PC settings into the setup after every change, and the hunt re-reads what it took at its start (`follow_settings`: view range, drawn range and foliage distance, brightness, modern looks, map toggles, blood, death animation, secret radar, teleport, map holsters, rifle sway, the resolution scale). A completed hunt's save carries the options (`flow.rs` writes `hunt.room`); a hunt that dies or is restarted writes no save, so the hunter's own options (units, keys, brightness, mouse) from that hunt are not kept, while the PC settings are stored as the screen closes. A restart keeps the changed options for the new hunt. Terrain and sprites are drawn from the radius each frame, so a mid-hunt change of render or foliage distance needs no reload (verified in code and by the view test; the look on a GPU is a hand check).
- **Rows left out in a hunt** (`option_scroll::hidden_in_hunt`): the ones read as a hunt starts or that reach what it is made of or the trophies: Aggressiveness, Density, All dinos huntable, secret dinosaur count, Dynamic time, Pitch black night, Multi ammo, Advanced observer, Bounded fleeing, Hardcore survival, the DHC OS terminal and Advanced UI switches, Remove unlocked trophies, Remember last hunt. Also Classic texture filter: the sampler is built with the area's textures, so it cannot change mid-hunt (it takes effect with the next hunt, as before). Rules-file locks hold: the child starts from the locked settings and the locked rows stay hidden. View range is live although it is the original's `ctViewR`, which also scales how far animals notice the hunter; it is a hand check.
- **Where it opens.** DHC OS: a SETTINGS button at the bottom of the field menu (`Choice::Settings` and `Command::Settings` in `c2_core::dhc::hunt_end`; shown only when the platform sets `HuntScreens::settings`, off by default, so the 3DS and Wii U screens and their tests are unchanged; their console driver answers the command with nothing). Phone kit: an OPTIONS hexagon in the menu's fourth place (furthest right, `HuntKit::menu_places`), key 4 or Numpad 4, pad X; shown only on the hexagon prompt of a live hunter (not after a death, not with the game's own `EXIT.TGA` prompt). Key 4 is also weapon slot 4 in the hunt; on the prompt it opens the settings and does not select the weapon. The original bar prompt (a game without the phone art and with DHC OS off) has no entry.
- **Input care.** The pad's pointer and direct-read flags are reset on each side of the change, fire and jump wait to be let go, and the tap that closes the screen is not a tap on the menu below.


## 2026-12-06 — No flashlight beam message; a Hide HUD setting (PC and Android)

- **Beam switch is silent.** Switching the flashlight between the wide and the narrow beam (K, the pad's Recenter on the call picker) showed "Flashlight: wide/narrow beam" in the phone kit's yellow notice line (and the PC window title). The message is gone; the beam itself shows the state, the choice is still kept for the next hunt, and the light's own toggle and button are unchanged. The original has no narrow beam at all (its flashlight is the one wide cone, `source/c2-source`), so this is an addition of ours and the removal is a preference, not a divergence from the original.
- **Hide HUD.** `PcSettings::hide_hud` (`hide_hud` in `c2rs.cfg`, off by default), row "Hide HUD (menu only)" on the Game tab beside the ammunition and picker rows (a presentation choice, not a video quality), so it shows in the original board, the phone kit and the DHC OS terminal (its non-DHC tab) alike. It is live in the in-hunt Settings (not in `hidden_in_hunt`) and applies on the next frame. It is not a rules-file `Lock`; like the ammunition count there is nothing for an instance to fix.
  - Hidden: breath bar, ammunition (pictures and count), kill notice, survival wave box and messages, teleport countdown, Hardcore ship line, beacons and knife, binocular life info, the radar and compass (the original's 3D wind indicator and compass too), call icon, trophy banner and plaque, the kit's compass and ammo and hexagons and yellow notice line, the touch controls, the light buttons and N line, the control hint bars.
  - Kept: the phone kit's "menu" tab, the DHC OS "MENU" tab, Escape and the pad's menu button, the pause and exit prompts (with their hints and the Hardcore forfeit warning), the DHC OS field menu, recap and death screens, the in-hunt Settings, and the screens the player opens on purpose and cannot use blind: the full map, an open weapon or call picker (the held key's list), and the trophy room's question.
  - **Touch.** The stick, fire, call and weapon buttons are not drawn but their areas still answer, so a hunter who knows the layout can play; only the menu tab is drawn. Hiding them as well as disabling them was rejected: it would make the hunt unplayable on a phone with no way to turn the setting off in the hunt other than the menu.
- `c2-pc hunt ... --hide-hud` renders a hunt with it on, for shots.

## 2026-12-06 — A hide-HUD key (PC keyboard only)

- **Action.** "Hide HUD", default H, flips `PcSettings::hide_hud` in a hunt: the value the Options row and the in-hunt Settings edit, so the row stays in step. It is kept at once in `c2rs.cfg` as the setting is, and shows no message (the HUD is going away).
- **Stored in `PcSettings`, not the key map.** The hunter's `KeyMap` is 17 virtual-key codes inside the original's 1660-byte save (`c2_formats::sav`, shared with the 3DS and Wii U); a new slot would change the file. The key is `PcSettings::hide_hud_key` (`hide_hud_key` in `c2rs.cfg`, a VK code like the map's). A config without it, or with 0 or a bad value, has H. The key is therefore the same for every hunter on the machine.
- **Listed with the other bindings.** `menu::options::ACTIONS` entries are now `Slot::Key` (the hunter's map) or `Slot::HideHud` (the PC setting), so the row appears and rebinds in the original board, the phone kit (its tab reset restores H) and the terminal look. The Android build lists one row fewer (`action_count`); the key does nothing there.
- **No collision.** H (72) is not in the original's default keys (W S arrows Mouse1 E A D Ctrl Space Shift X Alt C B), and the hunt's fixed keys are Tab, Esc, P, G, F, K, T, Caps Lock and the digits. If the hunter binds a hunt action to the same key, that action wins (as with G and P): the hide key does nothing.
- **When.** Read in `update_extras`, so not on the exit/pause menu, a death or trophy screen, or an open picker; also not with a DHC OS dialog, the original dead prompt or the in-hunt Settings open. No text is typed in a hunt.

## 2026-12-06 — Phone kit touch HUD parity (PC and Android)

The phone kit's touch HUD is brought nearer the mobile game's. Reference: the game's Help picture (`hud_control.jpg`) and its Help text, and two in-hunt screenshots; the game's own layout code is not recoverable from the APK's data files, so places are read off those pictures (to a few pixels) and are ours. Nothing here applies to the 3DS or Wii U, to a PC game without the kit, or to the original's save.

- **Translucent backs (corrects the 2026-11-01 entry, whose claim that each side sits "on the kit's translucent back" was not true of the code: `game_buttons_back` was never drawn).** The 180 x 320 picture is a large hexagon over a small one, opaque at the edge it is made for and fading away from it. The screenshots settle the orientation: it is drawn as it is at the screen's LEFT edge (behind the compass and the fire or binoculars button) and mirrored at the RIGHT (behind the call and the weapon). The evidence is the small hexagon's offset towards its edge: the weapon button sits nearer the edge than the call (0.105 against 0.135 of the screen height from the edge), as the fire button does at the left, and the sky is darkened at the hexagon edge facing the middle of the screen. Scale 1.15 times the atlas size on a 720-high screen; opacity: sky samples next to and inside the panels give about a quarter darkening at the hexagon's edge, against a picture alpha of about three quarters, so the picture is tinted 0.35. Not recovered: the exact original alpha and scale; hidden HUD and the map have no backs.
- **Places (`touch_geom`).** One module gives the art's places and the touch boxes. The compass is 0.22 of the height wide at the large hexagon's middle with the "AREA MAP" label; its tap area is the hexagon's box (the old tap rectangle did not match the art). The call, weapon, compass and fire/binoculars answer over their whole hexagon's box. The stick ring is drawn 1.2 times larger (the arrows 0.32 of the height apart, as the screenshots), its knob travel and centre unchanged, the touch circle 1.15 of the picture. The "menu" tab is a trapezoid. The light buttons start under the call and weapon panel.
- **Rounds** show at the weapon button's top right corner in the touch layout; an earlier version also drew a thin ring at the view's middle while armed on a touch screen; see the 2026-12-06 entry on the crosshair dot below, which removed it.
- **Crosshair dot** (`crosshair_dot`, off): every look, PC and Android. A small white dot (about 4 px at 720p, scaling with the screen height, a thin dark rim for bright sky and snow) at the exact middle of the view. It is HUD: hidden by Hide HUD, and not drawn in the binoculars and scope (their own cross-hairs), the map, pickers, menus, pause or after a death. No message.
- **Touch settings** (`touch_*` in `c2rs.cfg`, shown only with the phone kit, live in the in-hunt Settings): lefty (swaps the sides; the stick to the right; the kill notice and survival boxes are not mirrored), the fire mode, tap to jump, look speed (0.5x to 2x, the middle exactly today's scale) and look inversion (on top of Reverse mouse). Fire modes are those of the game's Help (left button, quick tap in the lower part of the screen, button attached to the weapon in the middle). The Help does not say how big the "lower section" is, how long a "quick tap" is, or where the attached button sits; ours: below 0.55 of the height, under 0.25 s and 0.03 of the height of movement, at the lower middle. Tap to jump is the Help's "quick tap to jump" on the look area, off by default so today's behaviour holds; with the quick-tap fire mode a lower tap fires and a higher tap jumps.
- **Analogue stick.** The push gives a share of the top speed: a 0.12 dead zone, full walking speed at the existing 0.92 run push, the run speed beyond. `Controls` is a shared type with the 3DS and Wii U, so it is not changed: the booleans come on past the dead zone and the view holds the walking speeds at the share after each tick (`hunt_view::stick`), only while a finger holds the stick and not in water. Not recovered: the mobile game's own curve.
- **Skipped:** the RESUPPLY button (the Help's item 8), safe-area insets, look acceleration or smoothing.

## 2026-12-06 — The touch sight ring is replaced by the white crosshair dot

Device feedback on the touch HUD parity build: the dark-blue sight ring drawn at the view's middle while armed on a touch screen showed with Crosshair dot off, and a small white dot was expected for aiming instead. The ring (a generated picture, drawn whenever touch was on and a weapon was out, independent of `crosshair_dot`) is removed. With the setting off, nothing aiming-related is added by the engine in any look (the weapon art's own sight and the binocular and scope overlays are untouched); with it on, the small white dot of the entry above is the only aid, in the original, DHC OS and phone kit looks. The setting's name and storage are unchanged.

## 2026-12-10 — Reference parity is tracked in the regression audit

The master audit records how much of Carnivores 2 and the upstream Modder's Edition Engine the rewrite accounts for (REGRESSION.md, Reference parity).

- **Tracked data.** `docs/parity/inventory.json` holds file names, function and key names, line numbers and body hashes of the references, and no source text. `docs/parity/map.toml` holds reviewed statuses. Both are committed so CI can validate the map without `source/`.
- **Not a 1:1 target.** Intentional differences count as accounted for, with a note.
- **Only review changes a status.** A reference name found in our code is shown as a lead and counts for nothing.
- **Initial statuses.** Only `renderasm.cpp`, `Render3DFX.cpp` and `Audio_DLL.cpp` in both references are marked `replaced`; everything else is unreviewed.
- The modernized MEE fork is not inventoried; it is an authority for a few areas only.

## 2026-12-10 — A dialect trophy spot sets where its plaque shows

The reference (`Game.cpp: ProcessTrophy`, `Characters.cpp: PlaceTrophy`) no longer measures the plaque from the animal's nose. A trophy's plaque shows within 148 units of its spot's landing cell centre plus `xdata`/`zdata`, `ydata` above the ground there, and nearly every authored spot in the mods checked sets them. The rewrite follows this; a spot without the keys reads them as zero, as the reference does.

Kept ahead of the nose: stock rooms (the original's rule), the plain stands past a spot table (ours), and a phone room that is given a spot table, whose points were measured against another room's walls.

## 2026-12-10 — MEE `HideBinoc`

A hidden animal is passed over by binocular identification (`ScanLifeForms`), so it is also not recorded as identified in the Field Guide; it can still be discovered by a kill or by being killed by it. The reference shows identification only with `-bintext`; the rewrite always shows it and applies `HideBinoc` regardless.

## 2026-12-10 — MEE scope cross-hair colour

Dialect weapons draw the scope cross-hairs opaque in their `croR`/`croG`/`croB` colour, with unset channels zero (black), as the Modder's Edition does (`ReadWeaponLine`, `Render_Cross`). Original-dialect weapons keep the translucent dark blue.

## 2026-12-10 — MEE fish spray (`jumpPart*`, `idlePart*`)

Ported from `AnimateFish` and `AddElementsA`, including that a re-think within one step sprays again and that animals under two thirds scale spray nothing; the amount depends on frame rate, as in the reference. Differences: `idlePart*` before any look animation is ignored (the reference writes out of bounds); the distance gate uses the render distance; script values are bounded against overflow; the 3DS keeps at most 60 spray bursts and 64 water rings (reference: 698 and 2001), an estimate not yet measured on hardware. The ring limit applies to all water rings.

## 2026-12-10 — MEE AI 28 is a flyer

Supersedes the interim Ceratosaurus mapping. `dino/mee_titan.rs` follows `AnimateTitan`; death is `AnimateIcthDead`, with no sleep when tranquilized.

- Kept quirks: alarmed on the ground beyond `flydist`, it takes off only when an animation ends on a step with the airborne flag set; the "turned away" test in the attack flight subtracts pi rather than two pi and rarely triggers; a flyer that takes off during an idle group does not turn until alarmed; `canSwim` applies the swim animation even in flight over water.
- Deviations, as for other dialect AIs: swim speed only on water; bounded fleeing applies when enabled; the re-think loop is limited to 16 repeats.
- As with other flyers, it takes no part in awareness, predation, hardcore hesitation or survival waves, and the menus show no diet for it.
- No available game uses AI 28; checked with synthetic tests only.

## 2026-12-10 — 3DS benchmark install

A fixed workload for before/after performance comparisons (`docs/3DS.md`, Benchmark).

- **Marker file, not a build.** The release app runs the benchmark when `benchmark.txt` is beside the pack, after
  asking. The builder writes it into a separate `3ds/benchmark/` install, so the measured binary is the shipped
  one. Unlike `autotest.txt` it carries no commands.
- **Original game only**, to keep results comparable between machines and over time.
- **Fixed game time per frame** (two 20 ms ticks), seed, settings and camera path. The workload does not depend
  on the frame rate, so a faster build does not simulate or draw something else.
- **`bench_plan::VERSION`** changes with any change to the workload; results across versions are not comparable.
- The frame loop is the benchmark's own (`benchmark.rs`): input, pause screens and hunt endings are left out.
  Changes to the order of work in the hunt loop must be made there too.

## 2026-12-10 — Object shadows are baked into the light maps at load

Ported from `RenderLightMap` (`area/shadows.rs`), run once in `Area::new` on every platform. Mobile areas need it too: their light maps match the PC's unshaded ones.

- Every loaded light map is shaded for its own time of day, so dynamic time blends the shadows.
- The ground is never drawn darker than 64, with or without clouds, as in the original; dawn and night are slightly lighter than before.
- Hardening for mod data: a circle radius of 0 or less is skipped; radius and line length are capped at 64 cells.

## 2026-12-10 — Animal shadows (PC and Android)

Ported from `RenderShadowClip` (`dino/shadow.rs`, `render/shadow.rs`), behind the existing shadows option, now a video menu row. VR, 3DS and Wii U draw none yet.

- Overlapping triangles darken the ground once (a mark pass in the frame's alpha channel); the original blends each triangle. A surface format without usable alpha falls back to one blended pass.
- All faces are drawn without an alpha test or back-face culling.
- With dynamic time the slant blends by the time weights.

## 2026-12-10 — Looking into the sun (PC and Android)

Ported from `RenderSun`, `GetSkyK` and `GetTraceK` (`glare.rs`). Not in VR, where a full-screen flash is uncomfortable; not yet on 3DS or Wii U.

- No framebuffer read-back: clouds are looked up in the sky texture on the CPU, and cover is nine rays against terrain, objects and animals. The rescue ship does not block.
- Kept quirk: only things within about 20 cells cover the sun, so distant mountains do not.
- The map overlay is not washed. The sun's own sprite is not dimmed by cloud.

## 2026-12-10 — Health bar whenever the hunter is hurt

`RenderHealthBar` on every platform (`game/health_bar.rs`), so poison fog shows damage.

- PC under water shows only the existing breath bar. Hiding the HUD hides both.
- VR places it in the world ahead of the player and moves it only when the head turns well away.

## 2026-12-10 — In-game screenshots and the cancelled transport message

- F12 on desktop writes `screenshots/HUNTnnnn.png` in the data folder, never overwriting. The original wrote a BMP beside the game and restarted its numbering each run.
- "Transportation cancelled." follows our death line on PC rather than replacing it.

## 2026-12-10 — Hide HUD keeps the binocular and scope views

- Hide HUD no longer removes the binocular and scope masks or the cross-hairs (corrects the 2026-12-06 Hide HUD entry). The phone kit does not draw the gun while scoped, because its mask stands in for the scope model, so hiding the mask left only the zoom with no reticle.

## 2026-12-10 — 3DS: animals outside the view are not posed

On an Old 3DS each extra animal in range cost about 2 ms of CPU per frame, whether or not it was on screen.

- The 3DS now skips posing and uploading animals outside the view frustum, as the PC and the original renderer (`renderd3d.cpp`) do. Drawing only: the simulation and hit tests are unaffected.
- PC and 3DS share the radius (`c2_core::dino::reach`): the farthest vertex of any animation frame (at least twice the rest pose's), times the animal's scale if above 1, plus a cell. It is deliberately wider than the original's, so nothing pops at the screen edges. The PC's earlier radius ignored scale.
- `pose` is optimised without changing a bit of its output, because the hit tests use it (`c2-core/tests/pose_identity.rs`). No approximate trigonometry.
- `LinearBuf` writes no longer flush the data cache one by one. `C3D_FrameEnd(0)` flushes the whole linear heap before it starts the GPU's command queue (checked in the linked citro3d), and these buffers are only read by a frame's draw calls. A buffer read any other way (a GX transfer outside a frame, or `C3D_FrameEnd` with `GX_CMDLIST_FLUSH`) would need its own flush.

## 2026-12-10 — 3DS: animals are drawn by index

Expanding every posed animal to three vertices a face wrote each vertex about three times a frame.

- Each species' distinct corners (position index and texture coordinate, `c2_core::model::IndexedFaces`) and a `u16` index list are built once at load. Per frame only the distinct corners are written, and `C3D_DrawElements` draws them. Faces keep their order, so the solid and cut-out passes are the same ranges as before.
- The index list is in linear memory and is flushed once when written. The per-animal vertex buffers shrink by more than the index lists take.
- A model with more distinct corners than `u16` reaches, or whose index list does not fit in memory, is drawn corner by corner as before.
- Animals only. Weapons, the ship and the other posed models are one or a few per frame and keep the old path.

## 2026-12-10 — Wii U benchmark install

The 3DS benchmark (above) on the Wii U, to measure the current renderer before changing it
(`wiiu-ver/perf-probe/README.md`, Benchmark).

- **One plan for both consoles** (`c2_core::bench_plan`, moved from the 3DS app). The Wii U sets its hunts up as
  an Old 3DS does (animals, ambient species, think rates, notice distance), not as its own menu would, so each
  scene's `animals` and `state` equal the 3DS's. `c2-mods/tests/wiiu_benchmark.rs` checks that on the host over
  the original game. Rendering is the Wii U's own, unchanged.
- **The hunt's frame loop draws the scenes**, one session per scene, so what is timed is the shipped renderer
  with v-sync on and the map on the GamePad. Input, settings, saves and the per-frame CSV capture are off.
- **The 40-animal crowd runs last** (`bench_plan::crowd_last`), being the likeliest to crash.
- **Crash evidence.** A scene's rows are appended when it ends, and a progress file is written every 50 frames,
  each time opened, flushed and closed. The frame after a write neither advances the scene nor is timed.
- **No `gpu` row:** the console's GPU timestamps proved unreliable (`performance.h`). `wait` includes the wait
  for the previous frame's GPU work and for the display.
- The renderer's existing log writes during a hunt are left in, as part of what is being measured.

## 2026-12-10 — Wii U logging is opt-in

`startup.log`, `lifecycle-*.log`, `exit.log` and the per-frame `performance-*.csv` are written only with **Enable logging** on (`settings.txt` `logging=1`, default off). Turning it on asks for confirmation.

- The setting is read before the first log is opened, so a start-up fault can be traced by turning it on beforehand.
- A panic appends its message to `crash.log` either way.
- The benchmark install has no settings file, so it runs without logs; its own results are unaffected.
- Fixed: the three "hunt frame 0" checkpoints repeated every 30 frames, because the counter they tested restarts there.


## 2026-12-11 — 3DS and Wii U: "Show shadows"
- A settings toggle on both consoles, off by default, for the animals' shadows the PC and Android draw (`c2_core::dino::shadow`: opacity, view-range limit, the sun's slant by time of day, none for tranquilized or finished bodies). Turning it on asks "Can cause performance issues in larger modded games. Continue?" (Yes/No; No is the default and B). Turning it off asks nothing. Saved as `shadows` in each console's `settings.txt`.
- **Wii U:** the same shadow as the PC: the posed model flattened onto the ground (`shadow::flatten`), drawn after the animals, blended, no depth write. It reads one black texel of the actor atlas through the shader's existing blended mode (alpha 0x70 of 255; the PC's is 0x60, and a dying animal's shadow does not fade, only ends). No shader change.
- **3DS:** a basic shadow: `shadow::blob`, a round eight-triangle patch under each animal, about half its model's reach wide, slid along the sun's slant, every corner laid on the ground, at the PC's opacity (fading as the PC's does). The flattened model is too many triangles for a 3DS. The patch is round, not turned to the animal's heading.
- The static object shadows in the terrain light maps are unchanged and always on.

## 2026-12-11 — DHC OS preparation: live points and greyed items
- The terminal's selection rules were already enforced in `c2_core::dhc::terminal` (`toggle` refuses an unaffordable pick, `deploy_problem` refuses a hunt over the account; a price of 0 is always affordable). The preparation screens did not show them: the status bar's CREDITS number was the whole account and never moved, and the carousel gave no sign that an item was out of reach.
- The status bar (terminal setup and Advanced preparation) now reads `POINTS LEFT` with the remaining points; the compact setup's account line reads `BALANCE <left> OF <account>` so the live number is not the part cut off on a narrow screen.
- A carousel item the remaining points cannot pay (and that is not picked) is dimmed and covered by a grey vertical gradient (the original mobile menu greys such items to 40-45 % brightness), and its tag reads `NOT ENOUGH POINTS`. Recipes that price everything at 0 grey nothing. Tapping a greyed item is refused by the core, as before.

## 2026-12-12 — Script mods (Lua)

Lua script mods of script API 1, the frozen core of The Herbivores Project's scripting API (its `script-api-1.json`, the project's own description of the API: 159 functions, 18 events, 5 classes; this part did not copy the file in, part 3 keeps a copy in `crates/c2-script/conformance/`), written for C2RS from that file and the HD edition's public modding guide. No code comes from the HD engine. The project agreed on it as an optional feature, for PC and Android only (2026-12-10 and 2026-12-12).

- **A crate of its own** (`c2-script`: `mlua` 0.12 with a vendored Lua 5.4) behind an optional `lua` feature of `c2-pc`, on for the PC release builds and in `c2-android`. The 3DS and Wii U builds do not use `c2-pc` and are unchanged; their launcher builders should later refuse an instance with script mods. No Lua state exists without a script mod (`play` or `hunt` with `--script-mod DIR`, Android's `scripts/` folder).
- **The game is a `Host`:** `c2-script` knows the game only through that trait, which `c2-pc` implements for the menus and for a running hunt (`scripts/`). During each call from the game, the API functions reach it through a scoped bridge function, so no game state is held or shared between calls, and nothing is `unsafe`.
- **c2-core** gains only what scripts do to a hunt: `Character::uid` (a number the frontend gives each creature; the simulation never reads it), `Hunt::add_character`, `Hunt::kill_character` (no trophy, score or ship), and `remove_character` made public. Without script mods none of it runs.
- **Sandbox** as the HD edition's: one environment per mod with copies of the API tables; no `io`, `debug` or `package`; `os` only `clock`, `time`, `date` and `difftime`; `load` text only; `require` of the mod's own files (`@id/name` for another enabled mod's). Added: a 3-second watchdog per call into the scripts (an instruction-count hook that coroutines inherit, and that `pcall` cannot swallow) and a 128 MB limit on Lua's memory, all mods together. An error is reported with the mod, file and line, and stops that mod only (the shared rule; the HD edition drops a handler after 20 errors instead).
- **Determinism:** timers count game time, 10 ms per simulation tick: the menus count ticks of their own, a hunt its own ticks, none while paused. A timer fires on the tick its time is reached (`every` at least one tick apart). The gameplay events (`spawn`, `kill`, `shot`) fire after the tick they happened in. `math.random` is seeded with 0 when the scripts start and with the hunt's seed at each `new_hunt`. Not covered: the order in which `pairs` visits string keys, which Lua varies from run to run; the API's own lists, `json.encode` and the `table` extras sort their keys.
- **Frame and ids:** positions and headings are converted to the shared frame (shared x = C2RS z, shared z = -C2RS x; the hunter's yaw is his heading minus 90 degrees, a creature's its own heading). Health: the hunter's in the API's units (128 full), a creature's as `_RES.TXT` gives it. Species ids are `_RES.TXT` names in the game's namespace (`c2:t-rex`, the alias table's rule); bare names and type numbers (the species' index) work too. `game.id()` is the MOD-FORMAT game id (`c2`, `iceage-pc`, `dinohunter-apk`); `game.apiVersion()` is 1, the script API this edition implements.
- **`mod.json`** in the HD format (`name`, `version`, `author`, `description`, `games`, `main`, `api`, `requires`, `optional`). `"api": N` is the HD API a mod was written for: up to 7 runs (script API 1 is the core of HD API 7). `"api": {"script": N}` runs up to 1. `games` is logged, not enforced: the shared conformance tests name the HD games, and a mod given by its folder is meant to run.
- **Conformance:** `c2-pc script-test TEST_DIR GAME_DIR [--hunt]` runs one test mod headless, alone, with a fresh data folder, on 10 ms frames: from the main menu, or in a hunt on the game's first map with the hunt menu's first choices (`c2_regress::game::Game` loads it, `Herd::place` places the animals). It exits with 1 on a `TEST FAIL`, a stopped mod or no `TEST DONE`. `core_basics` (21 checks) and `core_hunt` (14 checks) pass on Carnivores 2.
- **Not yet:** `hud`, `sound`, `keys`, `hunt`, `weather`, `player.addCredits` (it must go through the save queue), writable species fields, creature fights and teams, `game.timeScale`, the game's texts, and the events a script can change or cancel (`hit`, `creature_damage`, `player_death`, `player_damage`, `noise`, `call`, `weapon_change`, `key`) and `trophy`. Those need hooks inside the hunt's tick and come in later pull requests.
- **Release bundles:** the third-party notices follow the `lua` feature and include the Lua notice from the vendored `lua.h` (`lua-src` is a build dependency, compiled in).

## 2026-12-12 — Survival: Ice Age stand-ins in the built-in wave list

- **Defect.** Classic survival is offered once six stock identities are present, and its waves come from the built-in list (`survival_waves::DEFAULT`), which names Chasmosaurus, Allosaurus, Velociraptor, Spinosaurus and Ceratosaurus. Ice Age has none of them, so `script::resolve` dropped every wave: no script, `budget_ready()` false, `c2-cook --check` reported "MISSING: an attacking animal" and the 3DS refused the mode ("Survival needs an attacking animal"). The stand-ins chosen on 2026-10-23 (`mobile_arcade::STAND_INS`) had become reachable only through `Survive::for_game` when the survival rewrite stopped using it.
- **Fix.** When the built-in list is the one followed (always for Classic; for Modded and Hardcore when no waves file is set), an animal the survival's roster lacks is sent as its stand-in (`STAND_INS`: Allosaurus as Smilodon, Velociraptor as Wolf, Spinosaurus as Bear, Ceratosaurus as Diatryma, Chasmosaurus as Wooly rhinoceros), if the roster has that. A roster that has the named animal never uses a stand-in, so Carnivores 2 is unchanged. A pack with neither still skips the name with the existing warning. A custom waves file names its animals itself and gets no stand-ins.
- **Tests.** `c2-core` `classic_survival_sends_ice_age_stand_ins_only_where_the_animal_is_missing`: an Ice Age roster yields 20 waves and `budget_ready()`; the Carnivores 2 roster resolves by name; a mixed roster takes a stand-in only for the missing animal; a roster with neither stays empty and not ready.

## 2026-12-12 — A placeholder animal's per-map block that names a placeholder file

- **Defect.** Fallen Kings' `?` animal (#34) is a placeholder (`file = 'blank.car'`) whose only per-map block is `overwrite area9 { file = 'ANIMALS/1PRIMARKIA//2TE/blank.car'; health = 20; ... }`. `area9` names no hunt map of that game (a trophy-room-only name, see "D3" above), and the file is not shipped. `read_picked_anywhere` takes the first per-map set that brings a model or a health (`map_model_hunt`); the block counted through its health, so on every hunt the placeholder took the missing path and `c2-cook --check` reported "MISSING: model of #34" on AREA1 to AREA8.
- **Fix.** An `areaN` block that names a `file` counts as bringing a model only if that file is not a `blank.car` placeholder; a block with no `file` still counts through its health. The animal then stays on its own `blank.car`, as in the original, whose per-map blocks apply only on the map they name. Real per-map overrides (a real model, or a health with no file) are unchanged.
- **Test.** `c2-core` `a_placeholder_whose_only_map_block_names_a_placeholder_stays_on_its_own_file`.

## 2026-12-12 — Mobile-import pins state their import base

- **Finding.** The C2 APK recipes (`c2-apk`, `c2-apk-everything-free`) pin a Titanis whose files come from the Ice Age APK imported over Carnivores 2 with the Modder's Edition 1.1.1. Importing the same APK over the Ice Age game, or with Modder's Edition 1.2, gives other files, and the recipe header named no base, so the pin could not be reproduced and the pack was never built. The pin itself was correct.
- **Change.** Both recipes' headers carry the `c2-pc mobile ... --base C2 --overlay ME` command and the `--mods titanis=IMPORT/Titanis` verify line. `tools/test_recipe_lint.py` requires every tracked recipe that has a mod made from the user's own APK to carry a `c2-pc mobile ... --base` command in its header (no game files needed, so it runs in CI).

## 2026-12-12 — Script mods: hooks in the hunt's tick, `hunt`, fights and species

The second part of script API 1 in C2RS, on the first (above): the events a script can change or cancel, the `hunt` namespace with its rules, `player.addCredits`, creature fights and teams, and writable species fields. Still from the frozen `script-api-1.json` and the HD edition's public guide only.

- **Hooks in the tick, not after it:** `c2-core` gets `Hunt::hooks` (`Option<Box<dyn Hooks>>`, `None` without script mods) and asks it at the spot where the game decides: the shot and each round's hit (`apply_hit`, before any damage), the shot's noise, drowning and poisonous fog, the hunter's death (`kill_hunter`), drawing or choosing a weapon, a kill's points (`add_ship_task`), the hunting call, and predation's strikes. Each hook is an enum value whose writable fields (`damage`, `amount`, `points`, `radius`) the hunt reads back, and a hook may cancel what it announces. With `hooks` at `None` every path is the old one: the regression scenario's state hashes are unchanged.
- **Indices stay valid during a tick:** a handler may kill, hurt, spawn (appended) or change creatures at once; a creature it removes is gone after the tick (`c2-pc` keeps the removal), so the tick's own indices stay right. A kill bite of predation is held (`Predators::held`) and lands after the herd's step, through `creature_damage`, while a script listens for that event or a creature has armor; a held strike that can no longer land (one before it in the same step killed its victim or its attacker: `Predators::can_land`) is dropped before its event. Otherwise a bite lands at once, as without scripts, and the hooks hear of the kill after the step (`Hook::CreatureKill`, no script event) for the counts, so a mod that leaves creatures alone leaves predation's timing alone.
- **`shot` moves into the tick** (it fired after it), so a shot's events come in the order they happen: `shot`, each round's `hit`, then `noise`.
- **Rules:** `HuntTuning` in `c2-core` holds the numbers scripts may change, with the game's as defaults and the same arithmetic (`combo_div` 10 keeps `successes / 10`, `off_target_k` 0.5 the halving): the teleport cooldown (`relocateDelay`), the evacuation wait (`evacuateDelay`, 4 s), the score factors for camouflage, cover scent, tranquilizer and radar, the combo, credits per flyer (0) and the hunter's full health. The API's bonuses are percentages: `(factor - 1) * 100`; `bonusNoRadar` is how much more a kill without the radar is worth (`1 / radar factor`). Changed rules, species and fights last the session, until the scripts unload; each new hunt starts with them.
- **Not in C2RS's rules, kept honest:** there is no supply ship, so `hunt.supply()` is always `none` and `hunt.resupplies()` is a counter scripts may keep that nothing spends; teleports are not counted (`hunt.relocations()` is nil, as in Ice Age). A kill scores at once, as in the original, so `trophy` fires at the kill (not when the ship lifts the body); `hunt.trophies()` lists the hunt's scored kills. `hunt.credits()` are this hunt's: the player's credits less what he had when it began.
- **Fights are predation:** `world.fights(true)` turns on the hunt's predation, or, in a hunt without settings, carnivores hunting prey and cheaper carnivores (`fights 1`); `false` keeps the game's own settings aside. `Character::team` (0 = none): creatures of two teams treat each other as prey (carnivores) or foes to charge (defensive herbivores), the same team as friends, and a rival they hunt is not a predator to run from (else two raptor teams only ran); `world.clearTeams()` resets them. Fights turn on even where no species hunts another (a map with one species), so teams fight there too. A creature's kills and damage dealt and taken are counted from `creature_damage` and the kills that landed at once; a kill counts only for a victim that was alive.
- **Species writes** act on the hunt's species definition: `health`, `mass`, `size`, `radius`, `score`, `smell`, `sight`, `hearing`, `scaleMin` / `scaleRange` (`scale0` / `scale_a` in thousandths), `dangerous`, `radar`, `scannable`; `huntable` and `flyer` follow the AI and cannot change. `s:applyToLiving()` and `s:reset()`. A new hunt applies the session's edits to its species and its creatures.
- **`player.addCredits`** changes the trophy room's score: in a hunt the hunt's save keeps it (and `hunt.credits()` is unchanged), in the menus the signed-in player's save is stored at once. Over a hunt's settings menu there are no credits to change (that save is the hunt's): `addCredits` returns false there. `player.maxHealth(n)` sets `HuntTuning::max_health`.
- **Script-only creature state:** `c.armor` (the share of a hit's or bite's damage before the event) and `c.canKillHunter = false` (his death by that creature is cancelled) live in `c2-pc`, applied through the hooks; `world.god(true)` cancels every harm and death the same way.
- **Large values stay in range** where they enter the game: `player.maxHealth` and a species' `health` at 1,000,000 at most (the game counts health in whole numbers, the hunter's in thousandths), `scaleMin` and `scaleRange` at 100, `bonusNoRadar` at -99 % at least; `hunt.balance` refuses NaN and infinity as `hunt.rules` does. A kill's points are held at ±1,000,000 where they are made (after the `trophy` hook), and the hunt's sums of them (the summary, the account, the survival score, the end menu's tally) saturate, as do the score, flyer credits, regeneration and credit sums. The breath bar measures health against `rules.max_health`.
- **Unloading undoes everything, in a hunt too:** a reload during a hunt puts back the game's rules and score factor, its species as loaded (the living ones made over to them) and its own fights, and drops armor, harmless creatures, teams and the chosen call species, as well as god mode. Game state the scripts changed (credits, health, positions) stays.
- **Names:** the Rust type is `HuntTuning` (3DS and the Wii U probe have `HuntRules` types of their own); scripts see `HuntRules`, the script API 1 name. A creature cannot target itself.
- **Each mod's files in a folder of its own** (follow-up from the review of the first part): `moddata/<id>/save.json`, `settings.json` and `data/`, where the first part had `moddata/<id>.json`, `<id>.settings.json` and `<id>/`, so a mod named `x.settings` could meet mod `x`'s settings. Ids are compared without case (`Foo` and `foo` are one folder on Windows and macOS: the second does not run), lose trailing dots, and a name Windows reserves for a device (`CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9`, also before a dot) gets a `_` in front. Nothing was released with the old layout, so nothing moves.
- **Not yet:** `hud`, `sound`, `keys` (and the `key` event), `weather`, `game.timeScale` and the game's texts; creature fields and methods that need the renderer or new AI (`tint`, `visible`, `height`, `c:screen`, `c:follow`, `c:roar`, `c:jump`, `c:bite`, `c:attackHunter`, `c:wander`, `tame`, `speed`, the senses' factors, `ai = false`), animation names, and species fields beyond the list above (speeds, trophy poses, calls, colours). `c:die({byHunter = true})` scores the kill but does not fire `trophy`.

## 2026-12-12 — Script mods: the rest of script API 1 (weather, HUD, sounds, keys, creatures)

The third part, on the second (above): everything script API 1 has that the first two left out, so a core-only mod runs in full. Script API 1 gained `game.edition()` on 2026-12-12 (it is now 160 functions, 18 events and 5 classes); `c2-script`'s `api_coverage` test reads the frozen `script-api-1.json` (a copy in `crates/c2-script/conformance/`) and finds every function, field and method in a running mod, each event's name among the events the runtime fires, and script API 1's counts. Still from that file and the HD edition's public guide only. `HD_API` goes from 7 to 8: the re-frozen script API 1 is the core of the HD edition's API 8 (`from_hd_api` in the file), so a `mod.json` with `"api": 8` runs if it keeps to the core.

- **What scripts change of the look and sound goes through one place, `c2-pc/src/look.rs`:** the scripts' host writes it (the weather to draw, HUD parts, tints, sounds, the follow camera, the game's speed), the hunt view and the menus read it each frame and write back what they drew (the camera, which creatures were drawn) and what the player holds. It is always compiled; without script mods it stays at its default and every new path in the renderer, audio and HUD is behind its non-default value, so frames and state hashes are unchanged (the regression scenario `vanilla_map2_four_dinos` with `--same-state` against a run of main: identical state hashes and pixel-identical screenshots).
- **The weather is made from the map's own:** the presets (`map`, `clear`, `overcast`, `fog`, `rain`, `storm`, `snow`, `blizzard`) are fractions and mixes of the map's values, so a night map stays a night map. Each value fades on its own in game time, so a fade, a random strike and its thunder land on the same tick in every run (random strikes draw from a generator seeded by the hunt). C2RS's maps have no fog distances: the map's `fogStart` / `fogEnd` are the view's (its radius and fog start), `viewDistance` its radius. C2RS has no sun colour: the map's `sunColor` is a light by the time of day, and `sunColor`, `shadowColor`, `skyPlaneColor` and `cloudsSpeed` act as factors on the game's own lighting (everything lit), creature shadows (the ground's baked shadows stay), sky plane and cloud scroll. Rain (up to 3000 streaks slanted by the wind), the cloud cover, bolts and the flash are new drawing, used only by scripts; snow thins the map's own snowfall or adds one on the view side, without touching the simulation. Thunder comes after `distance / 128 / 343` seconds; rain and thunder sounds are made in code, or a mod's `rain.wav` and `thunder.wav`. Fog volumes a script changes go to the hunt (`Hunt::fogs`, `None` without scripts), whose poison check reads them each tick, drawn or not; the view draws its own copy and leaves the area as loaded. A water's opacity is its RSC depth coefficient clamped to 0 to 1.
- **The wind** drifts at random in C2RS, with no target: `targetYaw` and `targetSpeed` are where it is. `Wind::locked` stops the drift and the 4 to 18 limit but still draws the drift's random numbers, so the rest of the hunt runs as it would. A lock lasts the hunt (a new hunt has its own wind).
- **HUD parts** are the HD edition's ten names (`credits` has no part here and changes nothing; `menu` is the phone's MENU tab) and C2RS's own (`wind`, `map`, `call`, `crosshair`, `breath`, `kill`, `hardcore`, `touch`, `lights`). `hud.openMenu` opens the hunt's exit prompt, as Esc does. Changes last until the scripts unload.
- **Sounds** are found by name: the playing mod's folder (any subfolder), the other script mods', then the game's `HUNTDAT/SOUNDFX`. 8- and 16-bit integer PCM; positioned sounds are silent past `radius` and share the game's 16 voices. The menus make an audio output only when a script plays a sound. `sound.ambience` scales the area's ambient loop and its random sounds.
- **Keys:** winit's keys get SDL's names and scancodes (`A`, `F5`, `Space`, `Left Shift`, `Keypad 0`), as in the HD edition. Scripts see each key going down or up before the hunt or the menu; a key a handler cancels (or a `keys.bind` function that does not return `false`) is hidden from the game until it is released. Controller buttons do not come as keys: C2RS reads pads as actions. `keys.binding` maps the HD edition's actions onto C2RS's key map (and adds `strafe`, `crouch`, `nextcall`); `resupply`, `cameraroll`, `trophylock`, `trophydelete`, `nextweapon` and `prevweapon` have no key.
- **The rest of `game`:** `game.timeScale` scales the hunt's simulated time (and with it game-time timers), not the menus'. C2RS has no table of its texts (they are in the code, in English): `game.text` returns what a script set with `game.setText`, and nothing changes on screen. `game.project` uses the last frame's camera. `game.edition()` is `classic`. `game.id()` tells the mobile Ice Age (`iceage-apk`, a game built from the APK) from the PC one, which it took for `iceage-pc` before.
- **Creatures:** a script-controlled creature carries a `Control` (`Character::control`, `None` without scripts): its time factor (`speed`, with 0 freezing it), `ai = false`, and factors on how far it moves, how fast it turns and how fast its animations play under its AI; `sight`, `smell` and `hearing` scale its senses (0 hearing: deaf); `tame` creatures never notice, flee from or kill the hunter (a hit still alarms them). `tint`, `visible`, `cameraDistance` and `c:follow` go through the look (a tint rides in the creature's texture layer, so the instance layout stays). `fightMode` comes from predation's goal (`attack`, `charge`, `flee`; C2RS has no flanking or watching), `awareOfHunter` from what last alarmed it, `locked` is always false (no trophy-room handles). The methods (`animate`, `anims`, `findAnim`, `sound`, `screen`, `attackHunter`, `bite`, `wander`, `jump`, `roar`, `threat`) use the game's own animations, sounds, attack and kill, with `player_death` and `creature_damage` firing as for the game's own. `c.bleeding` now reads the bleeding time; it read the blood trail's timer before.
- **Species:** written fields that C2RS's AI and hunt use: `carryHeight`, `callVariants`, `radarColor`, the walk, run, jump, swim, fly and glide speeds (the T-Rex AI keeps its own), `fleeTurnSpeed`, `killRadius` (0: it kills nothing), `answersCalls`, `fearsCalls`, `killCamera`, and `s:animFps` / `s:animSound`. Approximations: `radarMark` turns on C2RS's one mark; `killCamera.waterDepth` is kept but C2RS tests water its own way. Kept and read back, with nothing in C2RS that uses them: `bloodColor` (blood is drawn red), `trophyPose`, `animSets`, `hunterModel`, `charge` and `chargeWhen` (C2RS's plant eaters do not charge).
- **World:** `world.invisible` and `world.frozen` are switches of the hunt, kept for the session; `world.trace` is the shot tracer with the creatures' models (inside a tick event it sees no creatures); `world.nextTime` sets the time of day the hunt menu starts the next hunt with; `world.randomPoint` tries up to 512 points from the hunt's random generator, and finds nothing for `zone` (C2RS has no zones).
- **Part 2's review rules hold for the new parts:** values are held in range where they enter the game (fog distances, strike points, sound positions and radii, HUD offsets, a creature's senses, bleeding, skid, follow distance, wander radius and bite damage, a species' carry height and kill radius), and creature fields take finite numbers only, as species fields do. A reload in a hunt also takes back script control of its creatures, `world.invisible` and `world.frozen` (with the rest of part 2's undo there), and the scripts' own undo ends the weather, a locked wind, HUD changes, the ambience and the game's speed.
- **A fight's kill and damage count once the bite has landed** (point 2 of the second review of part 2, and its follow-up in the review of this part): `Predators::land` says what a held strike did (`Landed::Killed(health)`, `Hurt(n)` or `Missed`), and the hunt then hears `Hook::CreatureKill` or `Hook::CreatureHurt` for it, so kills of both paths, held and landed at once, and the damage are counted in one place, as applied (a kill counts the health its victim had as the bite landed, after the `creature_damage` handlers). A `creature_damage` handler that kills the attacker or the victim, turns the attacker away or turns fights off leaves nothing counted (`c.kills`, `damageDealt`, `damageTaken`, the `kill` event's killer).
- **Code layout** (item 6 of the review of part 2): `c2-pc`'s `scripts/hunt_host.rs` keeps the host; its hooks (`wants`, `run_hook`) and the session (`Session`, the rules conversion, the species edits, `fights`) are in `hunt_host/hooks.rs` and `hunt_host/session.rs`; `c2-script`'s species handle is in `species.rs`. A move only, in a commit of its own.
- **Conformance:** `core_weather` and `core_misc` run in CI with the other three. Their copies (and the other three, and `script-api-1.json`) are from the shared suite's revision that lists every base game in its test mods' `games`, so `mods.list.games` holds in C2RS too. C2RS's `.gitignore` refuses every `.wav`; one exception lets in `core_misc`'s own test beep.

## 2026-12-13 - Script mods, part 4: the review's last notes, smaller files, the launcher

The fourth and last part of script API 1 in C2RS: the six notes from the review of part 3, a move-only split of the five files that had grown well past the size of the others, script mods in the launcher, and a check of the Android build.

- **A kill counts the health its victim had as the bite landed:** `Predators::land` returns `Landed::Killed(health)`, read just before the strike kills, and the held strike's `Hook::CreatureKill` carries it, so a `creature_damage` handler that changes the victim's health and still lets the bite kill is counted as applied.
- **`killCamera` takes finite numbers only,** through the same check as `c.skid` (`world::finite_field`): NaN or an infinity is an error naming the field, and finite values are held within 0 to 20,000 units as before.
- **A sound is looked up among files that can be played:** `sound.rs`'s `find` keeps only paths that are a file of at most 16 MB, so a folder named like the sound, or a file too large, in one mod no longer hides the sound in the next mod.
- **`sound.play` returns false for a sound the frame's cap drops** (64 a frame), checked before the sound is decoded.
- **Smaller sound caches on Android:** the sound files, decoded samples and clips kept for scripts take at most 16, 16 and 32 MB there (64, 64 and 128 MB on the PC, 256 MB together). A phone has far less memory for the whole game, its textures and Lua's 128 MB included, and what falls out of a cache is only read, decoded or made again on its next play. 16 MB still holds one file of the largest size (checked at compile time), and 32 MB of clips about three minutes of the game's 22 kHz sounds.
- **No cache keeps an entry larger than its limit** (the review of this part): a clip, decoded sound or file larger than its cache is made, decoded or read for its play and not kept, and the entries already kept stay. Before, the cache emptied itself and kept it anyway, and a 16 MB 8-bit mono WAV (32 MB decoded, a 128 MB clip) went well past Android's limits. So the caches keep at most 64 MB on a phone.
- **Each mod's folder is listed once for its sounds** (the review of this part): `sound.play` looked for each new name by listing every script mod's folder and subfolders, before the frame's cap of 64 applies, so a loop over many distinct names could stall a slow phone. The first look into a folder's subfolders lists its `.wav` files by name (exact names, as before); later names are a lookup there, and a path found is checked again before it is used. A reload lists them again, so a file added to a mod is found after `mods.reload()`.
- **Code layout** (the review of part 3): `c2-script`'s Creature handle is in `world/creature.rs`, the weather's API tables in `weather/api.rs` (the state stays in `weather.rs`), `host.rs`'s species and creature types in `host/creatures.rs` and its weather, wind, HUD and sound types in `host/look.rs` (re-exported, so every path stays), and `tests.rs`'s hunt, look and mod folder tests in `tests/hunt.rs`, `tests/look.rs` and `tests/mods.rs`; `c2-pc`'s `impl Host for HuntHost` is in `scripts/hunt_host/host.rs`. They are child modules, so no visibility changed. Moves only, one commit per file.
- **Script mods in the launcher:** they go in `scripts/` in the launcher's data folder, beside the add-ons it installs, one folder each (on Android the game reads the app's `files/scripts/`, not the data folder). Only `scripts::dir()` decides where that folder is; the launcher's view keeps it in a field, so a test can give it a folder of its own. Settings lists each mod with its name, version and whether the game loads it, or why not (its `mod.json` or main file does not read, it asks for a newer API, a mod before it in load order has its id, or a mod it requires is missing or does not load); errors while a mod runs show only in the game's log. The launcher reads them with `c2-script`'s `manifest::scan`, so it links `c2-script`, and Lua with it. Play passes `--script-mod` for each mod that loads; Play Vanilla and the VR app run none. A `c2-pc` built without the `lua` feature refuses `--script-mod`, so with script mods in that folder Play needs a release build (they all have it) or `--features lua`.
- **One scan for the launcher and the game** (the review of this part): `manifest::scan`, next to `manifest::find`, reads each folder of a folder of mods and judges the ones that read in load order with `manifest::problem`, the check the game itself makes as it starts each mod. The launcher's first list had its own copy of the checks and ran the duplicate id check in folder order, so the two could disagree when `requires` puts a mod before another whose id differs only in case. Both now say the same: a required mod "is missing" or "does not load".
- **Android:** the arm64 build of `c2-android`, which turns on `lua`, compiles with no warnings (NDK r30, API 26). Not yet run on a phone.

## 2026-12-13 - Script mods: what one mod can do to the game and to the others

A review of the HD edition's copy of the script API found classes of bugs where a script could hang the game,
flood its memory or stop other mods. Each was checked in C2RS with a test (`c2-script`'s `tests/hardening.rs`,
which runs every case on a thread with a time limit, so a hang fails instead of stopping the run).

- **Affected, fixed:**
  - An `xpcall` handler ran with Lua's hooks off when the watchdog's own error called it, so a looping handler
    froze the game. The sandbox's `xpcall` skips the mod's handler once the time is up.
  - A to-be-closed variable's `__close` ran with the hooks off while the watchdog's error unwound it (also when
    Lua closes a coroutine the watchdog stopped). Chunks that declare `<close>` variables are refused (main file,
    `require`, `load`); a small scanner skips strings and comments.
  - A `__gc` runs with the hooks off whenever Lua collects the table: in the game's own calls, in another mod's
    call, and when the scripts are dropped. `setmetatable` (the prelude's, also behind `class`, `table.copy` and
    `table.deepcopy`) refuses a metatable with `__gc`.
  - `json.encode` and `mod.save` had only a depth limit: 25 tables each holding the one before twice are 33
    million values, built outside Lua's memory in one call the watchdog cannot stop. Writing stops at 16 MB of
    text, and `json.decode` refuses more than 16 MB.
  - Printed lines and errors had no length limit (kept outside Lua's memory until logged): cut at 4 KB.
  - `events.off` and `timer.cancel` took any mod's ids; they take the caller's own only. `events.emit` refuses
    the game's event names, which let a mod fire a fake `hit` or `kill` at the others.
  - `mods.reload()` from a main file or `mods_loaded` reloaded every frame without end: ignored while the mods
    load.
- **Not affected, with a test that stays:** the game reads event tables, the mod table and its settings raw, so
  metamethods left on them run nothing outside a call; an error object's `__tostring` runs under the watchdog;
  the shared handles' metatables (creatures, `world.weather`, `world.wind`) and the string metatable are out of
  reach. A mod that fills Lua's memory (one limit for all mods) stops the other mods and makes the game's own
  calls into Lua fail, but as errors the game logs: mlua aborts nothing.
- **Left as it is:** the shared memory limit means one mod can starve the others; a `mods.reload()` from a later
  event reloads when the mod asks, as often as it asks.
