# Changelog

## Unreleased

### Added

- PC and Android: Lua script mods of The Herbivores Project's shared script API 1 (`play --script-mod DIR`,
  Android's `scripts/` folder), and `c2-pc script-test` for its conformance tests. Behind the `lua` feature,
  which the release builds and the Android app turn on; no Lua runs without a script mod.
- Script mods: the events a script can change or cancel (`hit`, `creature_damage`, `player_damage`,
  `player_death`, `noise`, `call`, `weapon_change`, `trophy`) run inside the hunt's tick; the `hunt` namespace
  with `hunt.rules`, `player.addCredits`, creature fights and teams (on C2RS's predation), and writable species
  fields; unloading the scripts undoes their changes, in a running hunt too. The conformance test
  `core_hunt_info` runs in CI.
- Script mods: the rest of script API 1, so every function, field, method and event of it is there: the weather
  (presets and fades, rain, snow, fog, the cloud cover, lightning and thunder, `world.weather`, `world.wind`), the
  HUD's parts and the hunt's menu, sounds (a mod's own WAV files and the game's, ambience), keys and the `key`
  event, `game.timeScale`, `game.project` and `game.edition()`, and the creature, species and world parts that
  need the renderer or the AI (tints, the follow camera, a creature's own speed and senses, tame creatures, script
  control, jumps, roars, bites, species speeds and calls, `world.trace`, `world.frozen` ...). The conformance tests
  `core_weather` and `core_misc` run in CI.
- Launcher: Settings lists the Lua script mods in `scripts/` in the data folder, with their version and whether
  each loads, and Play runs those that do.

## 0.10.1 — 2026-12-11

A quick follow-up to 0.10.0: recipe variant cards now cook for the 3DS and Wii U, both consoles get a
**Show shadows** setting, the graphics libraries move to wgpu 31, and the recipes gain mandatory credits
and download links, with a GitHub Pages site built from them. Notes: `docs/releases/v0.10.1.md`.

### Added

- 3DS and Wii U: **Show shadows** setting, off by default. Turning it on asks "Can cause performance issues in
  larger modded games. Continue?". The Wii U draws the PC's flattened animal shadows; the 3DS draws a basic
  round patch under each animal.
- `c2-cook`: a recipe with `[[variants]]` cards cooks for the 3DS (`--target o3ds`/`n3ds`) and Wii U. Each card
  becomes a registry link in memory; the recipe file is not changed. A card whose members are all one species
  stops the cook with the reason, and the recipe validator no longer warns about cards on consoles.
- Recipes: the Genesis 2.0 mobile recipe.
- A GitHub Pages site (`site/`) lists the committed recipes with their credits, download links, install
  steps, per-platform feature support and release download totals. CI builds it on pushes, releases and daily.
- `scripts/validate_recipe.py` checks recipe files against the current schema. CI runs it on every committed
  recipe, and on recipe submissions opened as issues, which get a comment and a `recipe-valid` or
  `recipe-needs-fix` label.

### Changed

- Every mod, overlay, standalone and non-stock base in a recipe needs a credit and a download link (a recipe
  built from your own APK says so instead of linking). Missing ones fail the validator.
- PC and Android: graphics libraries updated to wgpu 31, eframe 0.38 and naga 31.
- README platform status updated: Windows is no longer marked experimental; the 3DS, Wii U and Android
  descriptions match the current builds.

### Fixed

- PC and Android: the hunt menu's account line showed the whole account and never changed while you picked.
  It now shows the points left, and the phone setup line leads with the live balance.
- PC and Android: in the preparation carousel, dinosaurs, maps and guns the points left can't pay are greyed
  out with a grey gradient and a "NOT ENOUGH POINTS" tag. Picked items stay selectable so they can be dropped,
  and recipes that price everything at 0 grey nothing.


## 0.10.0 — 2026-12-11

Games and app updates go from the PC to consoles and Android over your own network. Hunts gain the original
game's object and animal shadows, sun flash and health bar, and more Modder's Edition data is honoured.
Gameplay is verified on PC, Android, 3DS and Wii U; sending games and app updates from the PC has not been
tried on hardware yet. Notes: `docs/releases/v0.10.0.md`.

### Added

- Launcher: **Settings > Send games to consoles** shares the built 3DS packs, Wii U installs and Android games
  on the local network. Off until turned on (`docs/LAN.md`).
- 3DS, Wii U and Android: **Connect to PC** (**Get from PC** on Android) finds the launcher, pairs once with a
  4-digit code, and downloads and checks the game. A stopped download continues where it left off, and saves
  are kept. A paired device takes games and updates only from that PC.
- 3DS and Wii U: update the app from the PC. Press X twice on the title screen and pick **Update this app**.
  The old app stays usable if anything goes wrong.
- A `.cia` now has the app's version, which FBI shows (it showed 0.0.0).
- Map objects cast shadows on the ground, following the time of day (every platform).
- PC and Android: animals and the hunter's body cast shadows, with a **3D shadows** video option.
- PC and Android: looking into the sun washes out the screen, unless clouds, terrain, trees or animals cover it.
- A health bar shows whenever the hunter is hurt, so poisonous fog is no longer a silent killer.
- PC: **F12** saves a screenshot to the `screenshots` folder of the user data directory.
- "Transportation cancelled." shows when death ends an evacuation.
- 3DS: a benchmark install (launcher's 3DS page) that plays six fixed scenes and records frame times.
- Wii U: the same benchmark (`c2-wiiu-builder --benchmark`). Results are written after each scene, with a
  progress record that survives a crash.
- Every build records a content fingerprint and a network protocol version in `INFO.TXT`, groundwork for
  multiplayer: the PC, Android, 3DS and Wii U builds of one recipe give the same fingerprint.

### Changed

- Wii U: log and frame-time files are no longer written to the SD card unless **Enable logging** is turned on
  in Settings. A crash message is still saved to `crash.log`.
- Modder's Edition: scope cross-hairs are drawn solid in each weapon's `croR`/`croG`/`croB` colour; a weapon
  that sets none has black cross-hairs.
- Modder's Edition: `HideBinoc` animals can't be identified through the binoculars, and `dontBend` models stay
  straight through turns.
- Modder's Edition: AI 28 is a flyer that takes off, glides and dives (it ran as a Ceratosaurus). Tested on a
  synthetic animal only.
- Modder's Edition: fish and Mosasaurus animations throw water spray and rings.
- The ground is never drawn darker than in the original, so dawn and night are slightly lighter.
- The Android app asks for the network permission.

### Fixed

- Modder's Edition trophy rooms show each plaque where the room places it.
- PC and Android: with **Hide HUD** on, the scope and binocular views keep their mask and cross-hairs
  (phone art). Only the zoom was left.
- 3DS: animals outside the view are no longer processed, and drawing those in view costs less CPU, so crowds
  should run faster (not yet measured on hardware).
- The weapon in hand no longer changes brightness in steps as you walk (PC, 3DS).
- A balance file now applies over a recipe's species score answers on PC, as it already did on consoles.

### Security

- `serde_json` updated past published advisories.

### Dependencies

- Replaced releases withdrawn from crates.io (yanked): `serde` 1.0.230, `pin-project-lite` 0.2.19 and
  `sha2` 0.11.3.
- Updated `toml` to 1.2.3; `zip` to 9.9.0 (3DS and Android); `glam` to 0.34.3 (3DS); `pollster` to 1.0.3
  (Android); and the `ctru-rs`/`ctru-sys` 3DS bindings, which now leave the gyroscope and accelerometer alone
  on exit unless the app turned them on.

## 0.9.0 — 2026-12-06

Touch HUD parity with the mobile game, and a settings screen inside the hunt. The Android build can play a
PC base or a standalone mod with the phone's menus and touch controls, from a UI-only overlay of your own
APK. Hunts have a Hide HUD setting and an optional crosshair dot, and a fix makes Fallen Kings' picked
animals work on every map. Saves, recipes and console packs read as before; `c2rs.cfg` gains keys whose
defaults keep today's behaviour. Notes: `docs/releases/v0.9.0.md`.

Shoutout to an anonymous user for their work on the survival mode! We were able to finalize the mobile feel of survival mode inside of the PC version of the game!

### Changed

- The Android launcher tab keeps a PC base without the phone overlay blocked: the per-session "Build with
  the DHC OS terminal only" button is removed until custom touch controls exist. A full APK base, a PC base
  plus the overlay and the command line are unchanged, and the app still falls back to `--dhc-only` when a
  game has no phone kit.
- A crosshair dot was added to the options menu
- Android documentation states that the build is not yet 1:1 with the mobile game.
- Dependencies: `anyhow` 1.0.105, `sha2` 0.11.3 and `toml_edit` 0.25.21 in the 3DS and Android workspaces.

- Survival: wave animals hunt from the start and never give up, keep the hunter as their target, skip
  collision checks (they go straight through trees, rocks and slopes), leave no blood trail, and their
  bodies sink after 4 s (Classic, Modded and Hardcore). The fenced waves are gone. Classic's waves are a
  fixed list of five stock animals; its hunter starts on the ravine's spot with the shotgun in hand,
  cannot jump, has a narrower view, and his shots spend no shells, spread less, hit three times as hard
  and pass through the ground and objects. Water animals are never sent.
- Survival ends at once from the exit prompt (no 4 s evacuation), with a recap that shows the final
  score and the highest score. The shell row no longer shows in a survival on PC.
- Wii U: the debug overlay (frame times) starts hidden; hold R and tap D-pad Left to show it.

- Survival setup moved to the launcher, per instance (Base game > Game modes > Survival mode): the
  starting budget is no longer an in-game option, and Hardcore survival is offered by the instance
  instead of the PC Game options. The game keeps one **Hardcore survival** switch (Game options and
  DHC OS options), shown only when the instance offers it, to turn it off. `c2rs.cfg` no longer reads
  `survival_budget`, `survival_fixed_waves` or the old `hardcore_survival`.

### Added

- In-hunt Settings (PC and Android): the options screen opens over a running hunt. In the DHC OS terminal
  it is the field menu's last button, **SETTINGS**; with the phone's art it is a fourth hexagon,
  **OPTIONS**, in the hunt menu (key 4, Numpad 4, pad X). The hunt stands still behind it. Changes apply at
  once and are saved with the hunt when it ends alive. Rows that decide what a hunt is made of, the
  trophies and the texture filter are not offered there, and an instance's locks hold. The 3DS and Wii U
  are unchanged.
- Hide HUD (Options > Game, `hide_hud`, off by default; PC and Android): hides the hunt's HUD layers and
  keeps the menu tab, prompts, map, held pickers, end screens and Settings. Touch areas still answer. On the
  PC keyboard **H** flips it in a hunt; it is rebindable under Controls (`hide_hud_key`, a virtual-key code;
  stored in `c2rs.cfg`, not in the hunter's save). `c2-pc hunt --hide-hud` renders a hunt with it on.
- Android: a PC base or a standalone mod plays with the phone's menus and touch controls from a UI-only
  APK overlay. `c2-pc mobile-ui YOUR.apk --out DIR` extracts only the phone UI (atlases, fonts, compass,
  `SPRITES.CFG` without per-item sprites; no animals, weapons or maps) and a marker holding the APK's SHA-256;
  `--digest DIR` prints the overlay's digest. The launcher's Android tab offers **Select Android APK now**
  (the popup "Please use the Android APK as an overlay"), and the recipe pins the overlay by hash; a file the
  recipe does not list is refused like a changed one. The phone menus load over a PC base with
  `--mobile-menu`; DHC OS stays selectable. Survival is forced only for a full APK base: with the overlay it
  follows the instance's offer-survival rule. A marked overlay needs no `_RES.TXT`.
- Touch HUD parity (phone kit, PC and Android): translucent panels behind the compass and the fire or
  binoculars button (left edge) and behind the call and weapon buttons (right edge, mirrored); the compass
  at the mobile game's place with its **AREA MAP** label; touch areas that cover each whole hexagon; the
  rounds at the weapon button's corner; a trapezoid menu tab; an analogue move stick (a dead zone, a share of
  the walking speed from the push, running from a full push; keys and pads are as before).
- Touch settings (Options > Game, only with the phone's art; live in the in-hunt Settings): **lefty layout**
  (`touch_lefty`), **fire button** (`touch_fire`: Left, Tap lower screen, or On weapon, as the mobile game's
  Help describes), **tap to jump** (`touch_tap_jump`), **look speed** (`touch_look_speed`, half to twice) and
  **invert look** (`touch_look_invert`). Look speed and inversion apply to a finger drag, never to the mouse.
  `--lefty` and `--fire-mode` for shots.
- Recipes: Carnivores Fallen Kings with its own base (`fallen-kings.toml`, `bases/fallen-kings.toml`), an
  `-everything-free` copy of each bundled recipe, with every menu price (areas, animals, guns) at 0, and
  refreshed Anachronous, Ice Age and Android recipes. The mobile-import hashes are re-pinned to the importer's
  current output.

- Survival score: the points of the survival's kills; the record keeps the best (`best_score`).
- Launcher survival settings for Modded and Hardcore survival: **Waves** (random from a starting
  budget, or scripted), **Animals** (Vanilla, Modded or Both), **Starting budget** (0: automatic) and
  **Hardcore survival**, kept in the recipe (`[settings.rules.survival]`,
  `[settings.rules.locks] survival_budget`).
- Scripted survival waves from an editable waves file (**Edit waves...**): one wave per line, animals
  by name, `Allosaurus x2`, `;` comments, the last wave repeating. It starts as Classic's 20 waves.
  Read on PC and in Windows packages (`c2-pc play --survival-waves FILE`).

- Launcher weapon hands editor (Advanced > **Open editor...**, per-row **Edit**, Options > Weapon hands...):
  a 3D view of each gun's model with the gun list, Undo, Reset, **Gun only** and one **Save** button that
  writes the changes to the recipe. A **Use gun menu art instead in DHC** box makes the DHC armoury show
  the gun's menu picture, in the list and in the weapon's file view, as scoped guns already do.
  **Import hands.txt...** (or drop a file on the editor) previews what is added, replaced or not in the
  instance; **Import recipe...** offers a `<recipe stem>.hands.txt` beside the recipe. Rules files are
  capped at 4 MiB and 100,000 rules.

### Changed (weapon hands)

- Weapon hands precedence is now mod rules, then the player's global `hands.txt`, then the instance's
  rules (`[[settings.hands]]`), so an instance can no longer be overridden by a global file. `_HANDS.TXT`
  marks the instance's entries with `scope instance`; PC, PC VR and the Android and Windows packages
  read it. **Add my weapon hands** is now **From my global file** in the import preview. This is for
  manual adjustment to create a more seamless experience with the DHC OS 3d viewer on PC and Android.
- The launcher reads an instance's weapon list in the background instead of hashing every base `.CAR`
  on the interface thread.

### Fixed

- Fallen Kings: an animal picked on a map that does not list it is no longer born dead or frozen. It takes
  the map's own model, health, radius, trophy and death and sleep clips together (the picked-anywhere rule
  used the model alone, so it arrived with the placeholder's health and the base game's death clip numbers).
  A missing `dieAnim` follows the original (logical animation 0). Basilophosaurus (#78) off areas 2 and 3
  stays an invisible placeholder, as in the original.

### Development and tests

- The hunt-view GPU tests use the production save isolation (`save::isolate`) again, with a per-thread
  folder as a separate test seam; the real path and the first-run save import are tested in a child process.
- Tests that need the original game print `SKIPPED` when `C2_ORIGINAL_DIR` is unset and fail when
  `C2_REQUIRE_GAME` is set. Test scratch folders are removed when a test ends, and links into the game are
  unlinked, not followed.
- Frames of the hunt-view tests repeat exactly with a frozen render clock and a fixed seed; new tests cover
  the phone kit (menu-only HUD, the OPTIONS hexagon, touch areas under a hidden HUD), the UI-only overlay
  (extraction, pinning, menu gate, launch detection, launcher logic), the settings screen, the touch
  layout, the analogue stick and the touch modes.

### Removed

- The `survival_fixed_waves` stopgap in `c2rs.cfg`; the launcher's wave source replaces it.

## 0.8.6 — 2026-12-04

The release after the v0.8.4 review. It ships updated bundled recipes, a reference for the recipe file
format (`docs/RECIPES.md`, also in the desktop bundles) and stricter recipe checks, the DHC OS hunt
screens on the PC, Android, 3DS and Wii U, recovery copies for hunts that can't be saved, radar choices in the Variant
manager, and safer handling of mod folders, recipes and settings files. Saves are read as before. A
recipe that locks blood or the death animation is written as schema 3, which older apps refuse.
Notes: `docs/releases/v0.8.6.md`.

- Recipes: _placeholder, to finalize once the updated recipes are committed: list the recipes added or
  changed and what each one sets up._

### Changed

- PC and Android: a settings change that can't be written is kept and tried again every few seconds, with
  the same corner notice as an unsaved hunt, instead of being dropped.
- Wii U: B on the death screen goes to the main menu, as on the other platforms.
- Advanced DHC OS UI (PC and Android): on the equipment stage **BEGIN HUNT** is at the far right and the
  observer button left of it. Keys and pad buttons are unchanged.
- DHC OS terminal (PC and Android): a click or tap acts as it lifts, and lists scroll by dragging.
  Prompts focus the safe answer first, so Enter or A on the log off prompt now stays. Removing unlocked
  trophies asks in a popup. In the Advanced UI a finger removes a loadout row by holding it.
- DHC OS terminal on small screens: larger text, rows and buttons with a BACK button, chosen by the
  screen on Android and by **DHC OS large menu text** on the PC.
- Another World's exclusive dinosaurs and weapons are no longer listed as restricted: the DHC OS terminal,
  the PC and Android menus, the 3DS and the Wii U leave them out of the map's lists, as the Advanced DHC OS
  UI already did. Picks the new map hides are dropped without being paid for. Per-map allow-lists still
  show what they leave out as restricted.
- **Show secret dinosaurs on radar** (formerly "Secret dinos on radar") is off by default on every platform,
  so the radar shows no blue dots for animals nothing marks, as in the original. Settings saved by an earlier
  build keep their value; new installs and settings files without the key start off. A recipe lock still fixes
  either value. The 3DS row reads "Secret dinos radar".
- 3DS: the rifle no longer sways. Its controls have no way to steady the aim.
- `c2-pc recipe verify` stops at everything `recipe build` refuses (an unknown `load_order` id, a missing patch
  file, a weapon restriction naming no weapon, rarity or link weights not totalling 100, a failing combine),
  with the build's message, and prints the load warnings. It now takes as long as the merge.
- Recipes: an add-on, overlay or standalone entry with no `id`, an `id` another entry uses, or no files makes
  the recipe fail to load; such an entry did nothing before. The launcher names each recipe it can't load, in
  red above the grid, with the reason. `[[settings.dhc.map_groups]]` without `[settings.dhc] enabled` warns.
- `c2-cook --recipe` applies weapon restrictions and species answers (identities, scores, radar dots, skins,
  links, Field Guide classes) as `c2-pc` does, for a recipe without standalones, and refuses the same wrong
  answers. Cook a console pack again to get them.
- `c2-pc recipe` commands refuse `--balance` instead of ignoring it. The recipe check no longer warns that
  `priority = "custom"` falls back to the hunter, nor that the Wii U and VR ignore flee limits, and it warns
  about `charN` condition words that name no huntable slot of the game.
- Launcher: **Fix missing**, Settings and the recipe check page give the same advice (one mods folder, each
  download unpacked in its own folder); the check page offers **Add a mod folder...** and lists the folders
  searched.
- Launcher: closing the window removes a never-saved instance, as **Cancel** does. Greyed **Build** buttons on
  the Windows and Android pages say why.
- Remember last hunt (PC and Android) restores the lights, binoculars and scuba gear too, where the setup
  offers them.
- DHC OS terminal on narrow phones: the setup, index and hunter lists use taller rows. In the compact Advanced
  DHC OS UI the carousel's chevrons and the stage trail are larger touch targets. **DHC OS large menu text** is
  offered on Android too, where it forces the compact sizes.
- Advanced DHC OS UI: the dinosaur sheet shows **SIGHT**, **SCENT** and **HEARING** bars, relative to every
  listed animal, in place of the hunt menu's own meters. The description scrolls with the wheel, the stage
  names at the top go to that stage, the corporation's name goes to the main menu, and night vision shows
  `EQUIP_NV.TGA` where a game ships it.
- Wii U, DHC OS terminal: the area, animal and weapon setup pages are laid out per screen: the GamePad keeps the
  lists and touch, the TV shows the focused entry's picture and text beside the picks so far.
- Games built from the Android APK: the hunt's menu tab shows only while touch is in use, like the other touch
  buttons. The ammunition is drawn top left, with the compass below and its "AREA MAP" caption removed.
- Phone trophy rooms: every stand faces straight in from its wall.
- The Ice Age add-on pinned by `c2-everything.toml`, `c2-all-in-one.toml` and `ice-age-android.toml` was
  rebuilt from the APK (its Hyaenodon drew black). An Ice Age add-on imported with an earlier release no longer
  matches: import it again with `c2-pc mobile`.
- The repository is named C2RS-Hunter-Engine; links point there. The license file is the plain MIT text, so
  GitHub detects it; the scope note is in the README's Legal section. The README lists more features and how to
  contribute.
- Launcher: a `launcher.toml` or `balance.toml` that can't be read or parsed is
  renamed to `<name>.broken`, with a message saying what is used instead and how
  to get the file back. Before, it silently became the defaults and the next
  save wrote over it. Saves now replace the file whole.
- A recipe's files are looked for at most five folders above the folder chosen
  for an entry, and only the files the recipe lists are opened there.
- PNG pictures of more than 8192 x 8192 pixels are not decoded.
- Desktop bundles include the README, the playing guide, the release notes and
  third-party license notices.
- Release builds, CI and Windows use Rust 1.100.1. CI, Windows and Audit run on
  pushes to `main` and on pull requests.
- `async-executor` 1.14.1 and `clipboard-win` 5.4.3 replace yanked versions.

### Added

- DHC OS terminal (PC and Android, APK-built games too): the hunt has a field menu in place of the pause and
  leave prompts, an evacuation countdown, and a recap at its end. **Hunt Successful!** lists the kills and the
  account and offers **Try again**, after the hunt is saved; **You Died!** waits for **Retry** or **Exit to
  menu** instead of returning to the menu by itself. A save that fails is shown and can be tried again. With
  the terminal off, these screens are unchanged.
- DHC OS terminal, 3DS: the same field menu, countdown and recaps, by buttons and on the touch screen, with the
  recap's kill list on the bottom screen. A death waits for **Retry** or **Exit to menu**. The trophy room gets a
  **Leave** button. With the terminal off, these screens are unchanged.
- DHC OS terminal, Wii U: the same field menu, countdown and recaps on the TV and the GamePad, by buttons and
  GamePad touch, with a **MENU** button on the GamePad map. A death waits for **Retry** or **Exit to menu**, and
  a hunt left alive shows its recap before the title. With the terminal off, these screens are unchanged.
- Recovery copies: a hunt that still can't be saved when the game closes (also when the Android app is put away,
  and before the Wii U releases the SD card) is written, numbered and never over another file, to a second folder
  and then a last-resort one, with a text file naming the hunter and where each file belongs. The game says where,
  or that it couldn't. Nothing is restored automatically ([Playing](docs/PLAYING.md#recovery-copies)). Leaving
  without saving still keeps nothing. All platforms.
- Recipes: a pinned overlay with missing or different files can be used anyway, for another release or an
  edited copy. The launcher lists the files and offers **Use this folder anyway**, remembered per instance
  and folder; `c2-pc` and `c2-cook` take `--accept-overlay ID` for the folder given as `--mods ID=FOLDER`.
  Accepting the base game is separate, and add-ons and standalone games must still match. Use the launcher,
  game and cooker from the same release.
- Instances can lock blood and the death animation on or off (launcher: Advanced page; recipe:
  `[settings.rules.locks]`). The locks also hold in Play Vanilla and VR. A locked recipe is written as
  schema 3, which older launchers and tools refuse to open; older apps ignore the locks.
- Variant manager: a "Field Guide class" picker on ambient and aquatic species (`[[settings.species.class]]`)
  files one as an aquatic dinosaur, water ambient or land ambient. The Field Guide only; build the game again.
  Older apps ignore the answer.
- `docs/RECIPES.md`: the recipe file format's reference (keys, which tool applies which setting, names and IDs,
  errors and fixes, a complete example kept loading by a test). The desktop bundles include it.
- Variant manager, radar: a **Radar dot** picker on each skin (the game's own, a colour, or no dot) and, on each
  dinosaur, **Always show on radar** and **All skins have same radar colour** (`[[settings.species.radar]]`
  `dot`, `always`, `same_color`). With the last, every skin is drawn in the default skin's colour; whether it
  shows, and its "?", stay its own. "No dot" also hides tracker hits, as the original's hidden dinosaurs were.
  They need the species registry active and a new build, and act in games read through the Modder's Edition
  `_RES.TXT` dialect.
- Launcher: **Choose from list...** on each entry list of the editor adds an entry from another instance whose
  folder still holds the listed files (checked by hash in this session), without typing the folder again.
  Add-ons from an instance on another base are pinned again.
- Games built from the Android APK (PC and Android): a **Rifle sway** switch, off by default as in the phone
  game, and **Ammo as count (6/6)**, bullet pictures by default. Both rows show only in such a game.
- Hold breath while the rifle sways: Left Ctrl on the PC, a click of the right stick on a pad (a tap still
  cycles the lights). It steadies the aim from a 3-second reserve that refills at half speed; running dry
  leaves the hunter winded for a moment.
- Map on a touch screen (teleporting on): tap a spot, then **RELOCATE** at the map's bottom to go there.
- DHC OS trophy room (PC and Android): a row of buttons to move, remove, lock and answer, by touch or click; on
  a pad, the D-pad moves, X removes, Y locks, A and B answer.
- 3DS: a damaged save is reported before the menu. A, then A again, deletes it (the hunter's record is kept);
  B leaves the app with the file untouched so it can be copied off the card.
- The 3DS cooker reports a menu picture it can't use.
- A Feature Request form on GitHub.

### Fixed

- 3DS, DHC OS terminal: **A** and **B** did nothing on the prompt after a death, and the hunt returned to the
  menu by itself. The new screens replace it.
- PC and Android, terminal off, a hunt started without a menu: the prompt over a dead hunter still read **Leave**
  and **Restart** beside **New hunt**, though each starts a new hunt. It now shows one **New hunt** entry naming
  the keys or buttons (APK-built games' hexagons: one **AGAIN**). The keys are unchanged.
- 3DS, terminal off: **A** and **B** did nothing on the prompt after a death. Both now go to the main menu at
  once, **B** reading **main menu**, as does a new **MAIN MENU** button on the bottom screen; the death is recorded
  once and nothing is banked.
- 3DS and Wii U, terminal off: a save or record that couldn't be written was dropped (the 3DS ignored record
  errors and said "save failed" once; the Wii U said the hunt was saved). It is now kept while the app runs,
  tried again every few seconds and shown by **Save failed - still trying**, and the title says "not saved yet"
  until it is written.
- Wii U, DHC OS terminal: the recap of a survival left alive said **SAVED**, though only the record is written
  there. It now reads **RECORD ONLY: NO SAVE**. What is saved is unchanged.
- 3DS and Wii U: saves and the hunter's record are written beside the file and renamed into place, so a write
  cut short keeps the old file; a save or record that can't be read is no longer overwritten.
- Wii U: a hunter's record over 256 KB was not saved, without a message.
- A hunter killed while waiting to be evacuated now dies as at any other time, as in the original; the hunt
  ended when the countdown did. All platforms.
- A full trophy room no longer overwrites a locked trophy: the last unlocked stand is taken, and none when all
  are locked. All platforms.
- PC and Android: **Restart** now records the hunt given up (deployment, shots, kills, binocular finds, and a
  death after one), as the 3DS and Wii U do; a restart after a death erased it. No trophies or points are
  saved.
- PC and Android: saves and the hunter's record are written whole or not at all, a record that can't be read is
  no longer replaced, and a hunt that couldn't be saved is tried again when it closes.
- PC and Android, DHC OS terminal: the leave and death panel's **Resume** did nothing after a death, the D-pad
  did not move its focus, the pad's **A** could leave from **Resume**, taps were ignored on Android and a
  desktop click was lost. The new screens replace it.
- PC and Android: the original leave prompt can be answered by tapping its hints on a touch screen.
- PC and Android: with the DHC OS terminal off, a save that fails now shows "Save failed - still trying" in the
  bottom left corner, in the hunt or the menu, is printed and logged with the reason, and is retried until the
  game closes. The hunter's earnings stay visible while it waits.
- PC and Android: after a death, the original prompt's **Resume** now returns to the main menu and says **Main
  menu** (**New hunt** in a hunt started without a menu); it did nothing. A mouse click answers that prompt too.
- PC and Android: the original pause no longer says Esc or Select leaves for the menu; they resume (the trophy
  room is still left), and after a touch the hint names the touch controls.
- DHC OS terminal: the deploy sequence says **Permits filed** rather than that the account was debited; nothing
  is taken from it.
- DHC OS terminal: the options, the Half / Full tranquilizer question, hunter names and deletion, the
  Field Guide's filters and search, and the trophies' row can be used with a controller alone; the
  keyboard's arrows and Enter work in the options.
- DHC OS terminal: a click or tap on a slider's label no longer sets it to zero, and a tap while a key
  binding waits no longer binds the left mouse button. In the original menus a controller no longer binds
  it either, and a new touch cancels the binding.
- Advanced DHC OS UI: the equipment stage's controller hints name X for the time of day and Y for
  observer mode.
- DHC OS terminal: options changed on a screen left open are saved when the game is closed or put in the
  background.
- PC VR: a recipe's pinned overlays are loaded, found and checked as PC Play does it, including a folder
  accepted with **Use this folder anyway** (`--accept-overlay`); VR did not load them. `c2-vr play` also no
  longer takes the argument after a flag such as `--accept-base` as that flag's value. VR still checks no
  base game and loads no add-ons or standalone games.
- Variant manager: moving a dinosaur's only skin to another species now takes its emptied entry off the hunt
  menu, as the manager says; it stayed listed. Build the instance again.
- The `recipes/example.toml` instance is gone: it named made-up mods, so it could never be completed. The
  format it showed is now in `docs/MODDING.md`.
- Same-named dinosaurs and guns: `Name #2` is the second one in the game's menu order in every menu. The PC
  and Android DHC OS terminal and Advanced DHC OS UI, and the 3DS and Wii U animal lists, counted their own
  price-sorted lists, so island rules and another World's exclusives could fall on the wrong entry. The 3DS
  and Wii U now count roaming add-ons after the menu's own animals for `hidden` animals too, as the PC does.
- Recipes: an unmodified base game is no longer refused because of an overlay. The base check read the game
  with the Modder's Edition copied over it and reported its four replaced files as differences. It now reads
  the game alone; `c2-pc recipe base` no longer takes `--overlay`.
- Console builds: `c2-cook --recipe` now refuses a game that is not the recipe's base game, as PC does,
  instead of cooking it. Pass `--accept-base` for another version of the same game; the launcher passes it
  after **Use this game anyway**. Use the launcher and cooker from the same release.
- Advanced Dinosaur Behavior: a carnivore that kills while swimming no longer plays the standing eating
  animation in the water. It bites once, if its model has a clip for that, and swims on; the body sinks to
  the bottom and is not scavenged. Swimming scavengers no longer stand eating either.
- Modder's Edition water animals, waders and wary flyers with no score or trophy spot no longer count as
  trophies: no ship, score or trophy stand for them.
- A shared recipe can no longer write files outside the recipes folder. Recipes naming such paths do not
  load, and Import and Export never replace a patch and leave nothing behind when they fail.
- PC VR: the sky, sun, objects and animals are lit again instead of black, and ground-lit objects take the
  light of their own cell at dawn, day and night.
- PC VR: the ground and water are drawn again; they had been missing since v0.5.0.
- PC VR: water is as opaque as on PC. Where a map's water value is above 1, as for some water in
  Carnivores 2's own maps and much of it in mods, the headset drew shallow and nearby water too clear.
- PC and Android survival no longer carries a weapon the game's menu does not list, such as Fallen
  Kings' DP12 Pitbull: it picks among the menu's weapons, as the 3DS and Wii U do.
- A damaged or hostile picture, sound or phone-game file that claims an enormous size is now refused (a
  sound is left out of a console game) instead of crashing the app or tool, and a malformed sound no longer
  hangs the 3DS or Wii U. Pictures may be up to 8192 x 8192; for the 3DS and Wii U, up to 4096 x 4096.
- Launcher: **Build Windows package** now passes **Use this game anyway** to `c2-pc`. An instance on an
  accepted different game was refused as not being the recipe's base game.
- Launcher: with no game folder, a folder without `HUNTDAT` or a base that can't be checked, the recipe page
  no longer says the folder differs or offers **Use this game anyway**, which could continue to Play with no
  game. A recipe with no base no longer accepts a folder without `HUNTDAT`.
- Launcher: **Fix missing** reports missing downloads, no game folder, a base that can't be checked and a
  differing base separately, no longer reports success when the base wasn't checked, and no longer reports
  a mismatch for a game accepted with **Use this game anyway**.
- Launcher: a first start no longer shows the upgrade notices. Players with launcher settings or saved
  hunters still see them.
- Launcher: **Cancel** after **+ New** or **Clone** removes the instance that was never saved.
- Launcher: the DHC OS terminal switch no longer replaces a game settings file it can't read; it says so and
  leaves the file alone.
- Launcher and Android app: texts no longer ask for a base built from an APK where a PC game is accepted, or
  name controls that don't exist. The DHC OS terminal checkbox says it applies at once. Several help texts
  no longer show long gaps.
- DHC OS terminal, plain setup at the 4:3 size: the earnings ran into the tranquilizer label and the observer
  label into **DEPLOY**.
- DHC OS terminal: the tranquilizer question dims the whole window, not only the 4:3 canvas.
- PC and Android: the original options screen is saved when the app is suspended or closed on it, as the
  terminal's options already were.
- PC and Android: a `c2rs.cfg` that exists but can't be read is copied to `c2rs.cfg.unreadable` before the next
  save; if the copy fails, the save is skipped instead of writing over it.
- Launcher: a failed write of the DHC OS terminal switch no longer marks the instance as asked or starts the
  game.
- Android: the launcher's Survival switch reaches the Android app.
- Mobile import: a character whose texture can't be found fails the import instead of writing a black model;
  the Ice Age Hyaenodon's texture is found under its model's internal name.
- A linked folder pointing back into itself no longer repeats a mod's files or
  stalls a build. Linked folders are still followed.
- A failed or interrupted combined-game export keeps the earlier one and can be
  run again.
- Steam Deck installer: SteamOS's read-only root is enabled again after an
  error or Ctrl-C during the package step, and builds use the committed lockfile.

### Internal

- 3DS: `draw.txt` records an animal in view that could not be drawn, and why.
- Wii U: the layouts shared by the C and Rust sides are asserted at compile time.
- `anyhow` 1.0.105, `pollster` 1.0.3, `toml` 1.2.2, `toml_edit` 0.25.21 and `zip` 9.9.0 (Dependabot updates
  applied locally). `c2-core` and `c2-pc` no longer depend on the unused `c2-platform`.
- The species build steps live in `c2_mods::species::pipeline`, shared by `c2-pc` and `c2-cook`; a cooker test
  checks that a species score and radar answer reach the cooked game.
- CI: the portable `c2-core` test builds have their imports again, and the Android lockfile lists `tracing`.
- `CODEOWNERS` is removed; `SECURITY.md` names `cargo deny`; the Code of Conduct states a 7-day acknowledgement.
- `c2-pc menu-parity` no longer reports a difference for an animal the Advanced
  DHC OS UI leaves off its carousel.
- `cargo deny` checks all four workspaces; a test checks documentation links.
- Documentation index, version history, and the Android signing-key requirement.

## 0.8.4 — 2026-11-28

The first published release of the Advanced DHC OS UI (map, dinosaur and gun
carousels) with Worlds (map groups), a species registry and the Variant manager,
creature behavior with the hunter's trust, a weapon hands editor, a map editor
for zone spawns, the Field Guide with hunter records, tallies and console
support, Android on a PC base, and a launcher storage view. It also carries the
fixes made after the 0.8.0 draft. The draft's local `v0.8.0` tag was never
published and is not moved. Notes: `docs/releases/v0.8.4.md`.

### Added

- Advanced DHC OS UI (PC, Android; off by default, Options > DHC OS): the map
  carousel draws every visible area as a 3D relief; a dinosaur carousel and a
  gun carousel follow (a scoped weapon shows its menu picture); equipment is a
  touch-sized list with time of day, tranquilizer and the total score
  multiplier. BEGIN HUNT and the observation probe sit in the bottom bar. Pad
  and touch input are supported.
- Field Guide (PC, Android): files can be browsed with Left/Right, and a
  finished hunt goes into the hunter's record on the PC, Android, 3DS and Wii U
  through one shared step. The record keeps deploys, kills (by skin variant),
  rounds and binocular scans. Secret species and skin variants appear in the
  guide once found; a species with skins lists them under SKINS FOUND.
- Android: a game built from a PC Carnivores 2 install plays with the DHC OS
  terminal and the Advanced DHC OS UI fixed on. An APK base keeps the phone
  menus.
- Launcher: Settings > Storage shows data and build-output sizes and removes
  known leftover install and backup folders after confirmation.
- Species registry (PC, Android, 3DS, Wii U; on by default on PC, set with
  `[settings.species] registry = "off" | "shadow" | "active"`): one list of
  species and skins across the base game, standalones and add-ons, with
  stable variant IDs. A recipe can place, merge or leave out skins, set scores
  and spawn shares (`[[settings.species.rarity]]`) and link species across
  mods (`[[settings.species.link]]`), correct a variant's menu identity
  (`[[settings.species.identity]]`) and rebind an old ID
  (`[[settings.species.rebind]]`). A model-only skin spawns with a copy of
  its species' entry. Recipes that use scores, rarity or links are written as
  schema 2. Hunter records, the Field Guide and trophies use the registry's
  names, so each skin is recorded and unlocked on its own.
- Variant manager (launcher, Add-ons page): every hunt-menu entry with its
  skins, spawn shares, score and menu identity, with a preview of what a build
  would change. Variant cards from earlier recipes convert to links, and
  add-on characters that a later add-on replaces are listed.
- `c2-pc mod estimate` and the launcher's species panel show each skin's share
  of simulated hunts, labelled as estimates.
- Field Guide: search and filters for kind, status and map; a skin box for
  animals with several skins; unidentified species listed as "???" with the
  maps they are reported on; ambient and aquatic animals; herds and young shown
  in a file. A mod can ship a picture per model in `MENU/PICS/SKINS/`.
- Field Guide on the 3DS and Wii U: filtered lists, 2D pictures, and skins drawn
  from their models. The Wii U gains the DHC OS look (Settings: `dhc_terminal`,
  on by default), with a boot log and setup lists.
- Worlds (map groups): `[[settings.dhc.map_groups]]` names a set of maps, with
  animals and weapons exclusive to it. Maps outside every group fall under an
  automatic "Other maps" World, and hidden items are refused by every platform.
  The Advanced DHC OS UI (PC, Android) opens on a World stage with a coloured
  globe per World; choosing one limits the map carousel to its maps. The
  launcher has a colour picker per World.
- Creature behavior (`[settings.behavior] enabled`, PC and Android): per-animal
  archetypes, sense multipliers and friend and foe lists; herds that wander near
  their leader; juveniles that follow a guardian; adults that circle young
  against a threat; and packs that share prey and close in from spread angles.
  The launcher's Advanced tab has a per-animal grid. Existing AI is unchanged.
- Creature behavior, hunter relationship (PC and Android): `_BEHAVIOR.TXT` and
  the recipe's `hunter = { ... }` table set each species' starting stance toward
  the hunter (wary, trusted or friendly), whether it can be trusted, and the
  trust timings. Quiet company (a crouched hunter 6 to 24 cells away, with no
  shots or calls) makes an eligible animal trusted, then friendly; a shot, a
  call, or standing up or running close resets it. The launcher's creature grid
  has a Hunter column, and the Field Guide's HERDING section shows whether a
  species accepts the hunter. Stance, weapon, sound and scent responses to the
  hunter are still to come, and no scores change.
- Predation: a "Custom" priority (`[settings.predation] priority = "custom"`)
  gives a per-animal preference for the hunter.
- Launcher: a one-time notice that recipes made before 0.8.0 can behave
  differently.
- Weapon hands editor, for mod authors: so a gun model's arms and other parts
  that gun-only views should hide can be removed, and the weapon works in the
  DHC OS armoury carousel. `c2-pc hands <game|HUNTDAT|dir|file.car>`, or Options >
  Weapon hands... on an instance's launcher page, shows each weapon model with
  the faces those views hide tinted red; a click hides or shows a mesh piece.
  Edits go to the author's own `hands.txt`, which overrides `_HANDS.TXT` for the
  models it names, and each change prints a block to ship in a mod's
  `HUNTDAT/_HANDS.TXT`. A recipe can carry the rules as `[[settings.hands]]`, and
  its Advanced page can copy the author's rules for the instance's weapons.
- Map editor: selecting a zone shows its spawn rule, offering only the animals
  its map allows. Per-area `fixed_start` and `fixed_exit` points
  (`[[settings.world.areas]]`, written to `_WORLD.TXT`) are set in the editor,
  with a gold ring on the fixed start; hunts do not read them yet. The mission
  editor has its own map section to pick, and add, entry and exit points.
- `c2-pc area|hunt --bench FRAMES` times frames with the ground drawn and
  skipped.

### Changed

- Launcher: section labels are white in both looks.
- 3DS: the DHC OS settings and hunt-selection options fit inside their boxes.
- 3DS and Wii U now record deploys, rounds and scans as the PC does; on the 3DS
  a death or a restart at the exit prompt records the hunt (no trophies).
- Dependencies: toml 1.1.8, toml_edit 0.25.19, glam 0.34.3, kira 0.12.6, wgpu
  and naga 30.0.2. `url` 2.5.9 fixes RUSTSEC-2026-0592 (a stack overflow in
  `Url::origin()` on nested `blob:` URLs), which failed the audit workflow.
- Dev builds use `debug = "line-tables-only"`.
- Wii U: the flat `carnivores-probe` install is retired; installs are per
  title. Saves and trophies are not migrated.
- Wii U: a failed hunt load shows its reason and code on the title and returns
  to the menu with the hunter's picks, instead of stopping until HOME.
- Add-ons are no longer merged over a built game. A folder that is a combined
  game, or was built with add-ons, takes no further add-ons: `c2-cook --mod`,
  `c2-pc mod build`, `play --mod` and a recipe without standalones refuse it and
  name the supported route. Put every add-on in one recipe, or pass them together
  over the base game (`c2-pc combine GAME... --base BASE --mod ADDON`). Raw
  overlays are unchanged.
- 3DS packs load a weapon's own model for the hunt it plays (per-map weapon
  models). Packs cooked before this release need cooking again.
- A hunt loads the first hunter and the hunters its animals' kills play on,
  rather than every hunter model. A standalone's hunter models are kept, so its
  kills play its own animations.
- Radar: a map's authored visibility is honoured, and a "Secret dinos on radar"
  setting controls whether secret animals show (`secret_radar` on the Wii U).
- Variant manager: a grouped issue tree and a needs list. Species cautions and
  orphans are listed.
- Add-on merges keep the add-on's own pieces: same-named blocks stay distinct,
  the add-on's `_MENU.TXT` is merged by its changes, its weapons are read against
  the base game's and appended past it, its spawn, pack and trophy groups are
  kept and their links follow, a new trophy table is written before the
  characters, and area table blocks follow their areas.
- Combined weapon conditions name their own game's maps, and a condition word a
  game has nothing for is not used.
- Wii U: a hunt that needs more models than the atlas holds is refused with a
  message instead of failing; the menu offers the weapons its menu lists.
- Dependencies: `zip` 9.8.2, `rfd` 0.18.0, `toml` 1.2.1, `toml_edit` 0.25.20 and
  `sha2` 0.11 (pc-ver). The 3DS and Android lockfiles are synced to the new
  `sha2` version. Digests are written as hex by `c2_mods::recipe::hex_lower`;
  sha2 0.11 output no longer implements `{:x}`. The produced values are
  unchanged.
- Launcher: a second one-time notice covers saves and backups (see
  Compatibility).

### Fixed

- Wii U, 3DS and PC VR: some models had holes in their textures. Only faces
  flagged as cutouts are now see-through, as on the PC. Existing 3DS packs need
  no recook.
- `url` is 2.5.9 in pc-ver, which fixes RUSTSEC-2026-0592 (stack overflow in
  `Url::origin()` on nested `blob:` URLs). The scheduled Audit workflow failed
  on main without it.
- PC, Android: hunts and the 3D model viewers no longer need storage buffers in
  the vertex shader, which some older drivers lack (Mesa's r600, for Radeon HD
  5000 and 6000 series GPUs on Linux). The terrain, fog zones and model light
  read their map data from textures. A shader or limit the driver lacks now
  ends the hunt's loading with a message instead of closing the game.
- PC, Android (OpenGL backend): texture arrays with one layer, or with a
  multiple of six on a square texture, were taken for plain or cube textures,
  so some models drew black or with another model's texture.
- Survival: "Survival spawn blocked; retrying" on Mount Ravan (AREA5). Routing
  round trees and rocks walled off the spawn box, so no wave animal could
  be placed. The box now falls back to terrain-only routing when objects
  would close it off. Details in `docs/DECISIONS.md`.
- `_PREDATION.TXT`: the fights flag is read without regard to case, so `True`
  or `On` no longer turns carnivore fights off.
- Survival: the starting budget never falls below the automatic one (the
  larger of 10 and twice the cheapest eligible price). A Wii U install locking
  50 points against a Classic roster failed to load with error -24.
- Add-on merge: a combined game's characters keep their own menu identity. An
  add-on no longer gives Anachronous's area-9 Carnotaurus, a roamer, the
  Genesis Carnotaurus slot, which brought it to every map as a target.
- Dialect animals read the Modder's Edition `smellK` key as their smell
  factor, as the original engine does, so they smell the hunter again. Console
  packs need rebuilding to pick this up.
- Add-ons with one copy per game (`C+`, `C2`, `ME_Res`, as in Saurophaganax)
  use the copy made for each base, so the result no longer depends on the
  folder the add-on was added from.
- Species registry: a species whose call number names another entry's menu slot
  (Genesis Troodon) is marked unselectable in active builds, so it is never
  picked as that entry and still spawns and calls by its own rules.
- Hunts with nearby seeds no longer start their skin streams with nearly the
  same draw.
- Species registry: a drawn skin scores by its own rules. Kill scores used the
  group owner's rules for every variant, so a custom-rarity albino scored as the
  normal skin.

- Damaged or unexpected weapon-model packs load safely: a listed model that is
  missing or not a model leaves that hunt without a view model (and fails
  `--check`), and unreadable `weapon_*` lines are skipped.
- A kill plays the hunter animation that the animal's own game gives it on that
  map, not another game's.
- A model key that a hunter and an animal share is charged the same way in any
  order by the memory plan.
- A menu weapon keeps its game's menu name and price, and a weapon the menu does
  not list is not offered.
- An animal that a condition turns into a context animal (AI 0) is carried into
  the combined game.
- A kill by a context animal is not recorded under the huntable species it
  resembles.
- Packed variants follow the combiner's indices, so a skin keeps its source's
  identity. A category species' slot maps to the combined menu.
- Wii U: the HuntChoice C header carries `secret_radar`, with its layout checked
  on both sides. A locked setting keeps the player's own value.
- Wii U: a condition header that a hunt meets stays conditional in the real-data
  report, which tells full, partial, skipped and failed apart.

### Compatibility

- **Saves and backups.** Keep a copy of your save folder before you play this
  version; the launcher shows a one-time notice that says so. On PC the save
  folder is `c2rs` in your user data. Older trophies can still load, but are not
  guaranteed to show as before: one made before the species registry takes its
  animal from its old index until its first registry load, so changed animal
  order or skins can change which animal it shows.
  A trophy whose skin the instance no longer has is hidden, not deleted, and
  returns when the skin does or when the recipe answers its rebind. Settings >
  Storage removes only leftover install and backup folders.
- **Combined games.** Rebuild a combined game and its add-ons from the recipe. A
  build that adds an add-on to a folder already built with add-ons now stops
  with an error (see Changed).
- **3DS packs.** Packs cooked before this release need cooking again, for the
  per-map weapon models.
- **Recipes made before 0.8.0.** The launcher's notice and the Variant manager
  list what changed, as in the 0.8.0 draft.

### Internal

- The registry-skin test no longer trips Clippy 1.100's `needless_range_loop`,
  and the species-play registry test no longer depends on the fixture's line
  endings, so CI passes on Linux and Windows.
- `c2-cook` tests the add-on refusal through the cooker binary
  (`tests/combined_input.rs`).
- Regression test for `sha256_file` across read chunks.
- Workspace versions are 0.8.4 for PC, 3DS and Android; the Android manifest
  `versionCode` is 804.
- `c2-parity --picked` takes plain menu slots; a slot past the last is refused.
- The Field Guide's shared 2D book (`c2_core::dhc::book`) serves the 3DS and
  Wii U.
- `c2-parity spawns --hash` prints a per-seed placement fingerprint.
- Shader checks run without a GPU (`c2-pc` `render_shader_tests.rs`, with naga
  as a dev-dependency).

## 0.7.1 — 2026-11-17

Fixes for the 0.7.0 build: the Wii U hunt setup's shared structure, the
3DS title page layout, and CI on the current stable toolchain. Notes:
`docs/releases/v0.7.1.md`.

### Fixed

- Wii U: the C header mirroring `HuntChoice` lacked the bounded fleeing
  field added in 0.7.0, so the C and Rust sides disagreed on its layout.
  Both now have it (120 bytes, `bounded_flee` at offset 112), and the
  layout checks on each side expect that.
- 3DS title page: the buttons close up when Survival is not offered (0.7.0
  left a gap) and are listed in order: Play, Survival, Trophies, Settings,
  Quit, Profile, centred in one column. Drawing and taps use the same
  layout (`menu/title_layout.rs`), so a tap always hits the button drawn.
  More than six buttons would split into two columns.
- 3DS DHC OS title: the "MAIN MENU" header is removed; the first button's
  frame overlapped it.
- 3DS hunt options: the label is now "Bounded fleeing (exp)" so it fits
  its box.
- `dump_texels` reports a usage message on missing arguments instead of
  panicking.

### Internal

- Clippy on the current stable toolchain is clean (`needless_range_loop`,
  `unnecessary_lazy_evaluations`, `too_many_arguments`).
- The recipe round-trip test normalises line endings, so it passes on a
  Windows checkout with CRLF files.
- New host tests for the 3DS title layout (`c2-cook`).

## 0.7.0 — 2026-11-17

Survival switch, poisonous fog, scuba gear, advanced binoculars, bounded
fleeing and flyer spawns, and the DHC OS field manual, island rules and CRT
pass. Notes: `docs/releases/v0.7.0.md`.

### Survival

- Survival is offered only when the game asks for it: a `survival` line in
  `_RULES.TXT`, `c2-pc play --offer-survival`, or a game built from the APK
  (always on). Without it, the original menu's Survival button, the DHC OS
  SURVIVAL entry and the Wii U title entry are hidden.
- Launcher: Survival mode is set on the instance editor's Base game page (off
  by default), saved with the instance's settings. `c2-cook --offer-survival`
  writes the rules line into 3DS and Wii U packs.
- Survival starts on Mount Ravan when the stock animals are present, else on
  the last listed area (standalone games included), with the shotgun or else
  the third weapon (`survival_area`, `survival_weapon`).
- The arena is fitted to each map at survival start: the ravine where it fits,
  else one found on the map. Genesis Redux, Fallen Kings and JPHL had no waves
  before this, as their ravine was off their land.
- Wave movement routes round objects; Stegosaurus waves no longer stall among
  trees.
- `c2-cook --check` follows the menus' survival pick and skips survival when a
  pack does not offer it.

### Poisonous fog and gear

- Mortal fog zones (AREA5's volcanic gas in the vanilla game) drain health and
  kill the hunter while the eye is under the zone's top and above water. This
  applies whether or not fog zones are drawn.
- Advanced binoculars (new gear, 40 points, PC only): each living huntable
  animal gets a green outline through the binoculars, red while it is after
  the hunter. Kill score is 60% in the hunt and the DHC terminal. Command line:
  `c2-pc hunt --advanced-binoculars`.
- Scuba gear (new gear, 30 points): offered only when a recipe sets
  `[settings.rules] scuba_gear` (launcher: the instance's Advanced page, Extra
  equipment). Diving is faster (top speed 0.5 instead of 0.3, surface swimming
  0.4 instead of 0.25), the underwater fog reaches twice as far and the oxygen
  tank makes drowning take twice as long. Kill score is 85%. Command line:
  `c2-pc hunt --scuba`.
- The modern underwater fog now ends at a fraction of the hunt's view range
  rather than the drawn distance, so at long render distances water no longer
  looks nearly clear. The default render distance is unchanged.
- Launcher instance boxes have a yellow border and a yellow Play button, and
  paths are white.

### Animals

- APK-based games: an animal past the PC's AI range (AI 21, running as a PC
  kind) keeps its original-engine AI when a dialect add-on joins it. The
  nightmare-run copy's Oviraptor stood still before this fix.
- Bounded fleeing: a scared animal that has fled and still sees or smells the
  hunter waits out a lockout before fleeing again: 15 s when walking beside it,
  25 s standing still, 45 s moving away, and at once when running at it (PC,
  Wii U and VR). On 3DS the lockout is a fixed 15 s. Shots and calls keep their
  noise lockout. See `docs/DECISIONS.md` (2026-11-17).
- Flyers spawn halfway through their altitude band, at least 256 above the
  ground, and never on the ground.

### DHC OS

- Advanced DHC OS UI (PC, experimental): a launcher switch in the instance
  editor, "Advanced DHC OS UI: Always On". HUNT SETUP opens a map carousel
  with the map's relief, a survey panel (permit, status, issued animals and
  weapons), the hunter's record and the points. Off by default; with it off
  the terminal and original menus are as before.
- Island rules from `_DHC.TXT` apply in the original menus (PC, Android, the
  3DS hexagon menu, Wii U): barred items are dimmed and refused, picks are
  pruned on an area change, and a forbidden hunt start is refused.
- PC launcher: DHC OS is recommended once per instance with advanced settings
  (at import review, or before the first Play).
- UI beeps (the "DHC OS sounds" option) and a CRT pass (scanlines, vignette,
  noise; `dhc_crt_layers`).
- Field manual (PC, Android): lists every animal of the hunt setup with its
  picture. A file gives its diet, size, estimated height and weight, permit
  price, kill score, the areas it is restricted to, and the hunter's kills and
  largest kill for it. The "DHC OS 3D specimens" option (off by default) turns
  the model instead of the picture.
- Field manual areas and armoury: an area's survey (permit, times, issued
  animals and weapons, TOTAL DINOSAURS UNKNOWN, hunts completed there), a
  weapon's file (rounds, restrictions, kills and its longest) and 3D models of
  the area's terrain and of each weapon. Listed names link to their files.
- Kill records keep each kill's size (older records still load), and hunts
  left alive are counted per map.
- Weapon hands: the first-person weapon models in the armoury lose their
  arms. The hand rig is recognised only by its full signature. A mod can
  override it with `HUNTDAT/_HANDS.TXT`. 149 of 842 local weapon files are
  recognised and none is emptied. Hunts draw weapons as before.
- PC VR: the four original guns are prepared as holdable. Guns are not drawn in
  VR yet.
- File notes read as paragraphs.

## 0.6.0 — 2026-11-16

Spawn ecosystem and awareness rules, bounded fleeing, the DHC OS terminal and
launcher look, modern graphics options, memory-planned 3DS hunts and Play
Vanilla. Notes: `docs/releases/v0.6.0.md`.

### Modern graphics (PC, VR shaders; all off by default except where noted)

- Options > Video > Modern graphics: water waves, depth-tinted water, sky glow
  around the sun and moon, water reflections (the world drawn a second time at
  half size), sun through fog, underwater effects (blue underwater fog and
  tint) and desaturated night. Screen drops after surfacing are held back.
- Fog zones from the map's own fog list fill the ground floor, so a game's
  hollows and swamps carry their own fog colours (`c2_core::fog`). Original
  underwater fog thickens with depth and distance as in the original.
- Night: with night vision off, "Pitch black night" (on by default) darkens
  the world; off, the night keeps its own colours. This was part of dynamic
  time before; dynamic time itself looks as before.
- `c2-pc hunt --modern` turns every Modern graphics option on for one run;
  `--dive MS` places the hunter under deep water or wets the screen for
  captures.
- Fix the APK fog colour byte order (`0x00BBGGRR`).

### Trophy room, terminal, launcher and 3DS

- The trophy room's saved layout (`TROPHY.SPOT`) names the map it was made
  for and is ignored, with a log line, when a mod replaced that map.
- PC DHC OS terminal: pad navigation (D-pad or left stick with key repeat,
  A/B/Start, shoulders), a records page and layout geometry shared by pages.
- Launcher: follows the DHC OS look by default; Settings > Look > Legacy
  restores the earlier look. The missing-file marker is red under DHC.
- 3DS: the DHC OS terminal is on by default (`dhc_terminal = 0` keeps the
  original menus); settings and fixed options and hunt-selection screen
  options to fit inside their boxes properly
- Hardcore hunt: Esc at the pickup zone calls the ship.
- Far-animal stagger covers dialect animals and is enabled on the 3DS.
- VR: failed constructors release what they made, frame fences are reset
  just before submit and the exit waits for the device, so an error no longer
  hangs the exit.

### Rules, 3DS memory plan, ecosystem and other changes

- 3DS: a hunt's memory is planned instead of checked pass or fail. The
  picked animals come first (one of each at least), then secret animals,
  ambient animals and, new on the 3DS, aquatic animals (fish, sea animals
  and waders of Modder's Edition games), each as far as memory goes. The
  menu shows "Dinos up to N, ambient M" and names the pick to drop when a
  hunt does not fit. Packs must be cooked again for the plan (pack 5);
  older packs load as before.
- 3DS: a "Secret animals" hunt option for Modder's Edition games; ambient
  animals read AUTO/OFF.
- `c2-cook --plan PACK.c2pk` prints the 3DS memory plan for each area.
- 3DS packs hold an area's repeated sound once.
- Wii U: a Modder's Edition weapon with a muzzle flash (`muzzflash`) shows it
  (`MUZZ4.CAR`, as on the PC and Android) while firing.
- Recipes can carry `[settings.world]`: zones (circles and polygons), player
  starts and extraction points on the areas' maps, in map cells. Builds write
  them to `HUNTDAT/_WORLD.TXT`; the spawn ecosystem uses the zones. Play Vanilla leaves
  the section out.
- Spawn ecosystem (experimental, PC and Android): `[settings.world.ecosystem]`
  sets, per zone drawn in the map editor, which animals appear there, how
  readily, how many at once, and whether they stay inside (hard or soft
  containment); no-spawn zones; caps per species and per map. The rules steer
  the game's own placement and never remove an animal. Edited in the launcher
  (recipe editor > Advanced > Spawn ecosystem); off by default; Play Vanilla
  leaves it out. See MODDING.md.
- Spawn ecosystem: rules by time of day (`dawn`, `day`, `night` override the
  main rule key by key, following dynamic time); spawn safety (distance from
  the hunter at the start, for replacements and for extra animals, a larger
  distance per species, replacements out of view); `avoid` zones that
  wandering and fleeing animals keep out of; replacements that find no room
  or no spot are retried instead of dropped.
- Awareness (experimental, PC and Android): `[settings.behavior.awareness]`
  gives animals states between calm and alarmed. One that almost notices the
  hunter grows suspicious and comes to look; a carnivore that loses him runs
  to where it last sensed him, searches round it and gives up after a set
  time. Stealth crouch helps only until the hunter is noticed. Edited in the
  launcher (recipe editor > Advanced > Awareness); off by default; Play
  Vanilla leaves it out. See MODDING.md.
- Bounded fleeing also covers the stock carnivores' retreat and, in Modder's
  Edition games, shy fish, wary flyers, brachiosaurs and ambient animals:
  each keeps to the map and to the ground or water it lives in.
- Wii U: a "Bounded fleeing (experimental)" row in Settings.
- VR: `c2-vr play GAME --bounded-flee`.
- `c2-regress`: the behaviour script can judge a bounded flight
  (`[behaviours.flee]`; `scenarios/flee_bounds.toml`).
- Launcher: a map editor on the recipe editor's Advanced page draws those
  zones and points on an area's overview picture. A polygon can be moved
  whole, given a corner by dragging from an edge, and lose one by a
  right-click.
- Recipes can carry `[[settings.world.missions]]`: fixed challenges with an
  area, time of day, animals, weapons, equipment, entry and exit points, kill
  requirements, an optional time limit and unlock requirements. They are
  checked and built into `_WORLD.TXT`; no game lists or plays them yet.
- Launcher: the recipe editor's Advanced page gains a mission editor, the DHC
  OS terminal's rules (discovery, licence costs, what each area offers) and
  per-weapon restrictions (tranquilizer darts, trophies). The mission editor
  warns when the DHC OS terminal is off, since missions will be listed there
  only.
- Read rules written for older Modder's Edition releases (`clone`, ambient
  sections, per-animal spawn info, `idleAnim`), in games and in add-on
  entries. Their map ambients, brachiosaurs and sea animals now spawn.
- Read an add-on's entry from a readme beside its `HUNTDAT` folder.
- Keep fish and waders to suitable water when replaced, respawned or added by
  rules; never place a fish on dry ground.
- Observer mode: dangerous fish and the Giant deer no longer attack, and an
  observer cannot be killed.
- Add the PC setting "Water animals on radar" (off by default).
- Carnivores: Ice Age: the Diatryma's kill is synchronized as in the original.
- `c2-regress` runs a game with the rules play generates for it, so Ice Age
  scenarios use Ice Age's AIs; clips are recorded as model clips. Earlier Ice
  Age baselines are superseded.

- Rebuild the regression audit's master report as one filterable page: coverage
  matrix by game, scenario and engine, derived and declared findings, gameplay
  comparisons, matched original/Rust screenshots, compact and full sweeps, full
  or compact views, a blink-comparison viewer, and review statuses stored
  separately in `reviews.json`. Add `--report`, `--serve` and `--only` to
  `tools/regression_audit.py`.
- `c2-regress` rejects unknown flags and flags without a value, never reuses a
  run directory within the same second, and fails native runs whose executable
  lacks a required hook import.

- Make binocular identification follow configured draw distance up to 1,000 m,
  with tighter zoom-sensitive aiming and a shared aim/terrain-visibility point.

- Fix imported animals with a shared run/swim clip using swimming speed on dry
  ground, including APK Diatryma add-ons. Preserve configured speeds and clips.

## 0.5.3 — 2026-11-10

Desktop release bundles, texture import fixes and broader original-engine
regression coverage. Notes: `docs/releases/v0.5.3.md`.

- Add exact-tag Windows/Linux bundle builds and release attachment automation,
  with the launcher, host engines/tools, recipes, base hashes and file manifests.
  Game/mod assets and personal instances are excluded. Console payloads and
  third-party packaging tools remain separate.
- Windows x64 test builds use the static MSVC runtime; launcher startup is
  confirmed in a VM. Bundle hunt acceptance, clean-machine checks and physical
  Windows performance testing remain pending.
- Support more than 254 PC map object types through `.OBX`/`.RSX` side files and
  `c2-pc area-layers`; console packs retain their existing limits.
- Keep phone-menu sprites aligned when base parts are skipped.
- Extend original-engine tours and spawn diagnostics to Modder's Edition games,
  correct the initial tour camera, and test 200 MEE character entries.
- Preserve opaque near-black texels when importing APK models, and fall back to
  internal model names for texture lookup. Add synthetic import/runtime tests.
- Add deterministic texture-review captures, original-engine comparisons, local
  HTML reports and verified lossless capture archives.
- Extend walking/running, death and settled-body regression checks and record
  engine revision provenance. Human review is mandatory.
- Document Steam Deck updates, Desktop Mode setup and controller limitations.
- Add platform comparison screenshots and document bundle validation.

## 0.5.2 — 2026-11-08

Launch protection, predation and regression-tool fixes, and finally some o3ds performance numbers. 
Notes: `docs/releases/v0.5.2.md`.

### Launcher and command line

- An instance whose base game hash list is missing, broken or empty no longer plays unchecked.
  The recipe page explains how to fix it.
- **Use this game anyway** is remembered per instance for that game folder, so it isn't asked
  again on every launch.
- `c2-pc play --recipe`, `recipe build` and `recipe verify` stop when the game differs from the
  recipe's base; `--accept-base` allows another version of the same game.

### Hunt (PC, Android)

- With predation on, a carnivore that finished (or was interrupted in) a meal no longer stands
  eating for the rest of the hunt; it walks off and its AI takes over again.
- With predation on, a carnivore shot dead next to its prey can no longer kill it or eat from a
  body in the moment before it stops hunting.
- With predation on, an animal killed by another one comes back as a new animal of its kind,
  out of the hunter's sight, a minute later, so predators no longer empty the map. The hunter's
  own kills still don't come back, and a predator's kill still scores nothing.
- With a pick limit set (`--max-picks`, used by Android), a refused pick shows **Limit reached**
  instead of doing nothing.

### Gameplay regression scenarios (PC; developer tool)

- Comparing with a baseline fails when the scenario file's text differs, not only its id or
  version.
- Repeats that disagree fail the run. `publish` requires agreeing repeats (`--repeat` 2 or
  more) and the scenario text in the repository.
- The published vanilla baselines were re-recorded from the committed scenario file.
- Kill-animation scenarios (`kill_animations.toml`): each animal is released toward the
  hunter and checked to kill it with the right death, body clip and killer pose. Runs on
  Carnivores 2, Ice Age and three modded packs, and against the original engines
  (`run --engine original`), where Carnivores 2 matches clip for clip.
- A visual check that compared no pictures no longer counts as a pass. `--same-state` fails a
  comparison on differing checkpoint state, and `publish` won't overwrite a baseline without
  `--replace`.
- The rendered pass's checkpoint hashes must match the headless run's.

### Android

- The Android tab warns when two instances' phone names give the same package, and install
  refuses.
- The manifest version matches the workspace again (it had stayed at 0.4.3); a test fails if
  they drift.

### Mods

- A recipe or instance `skip` of 0 is rejected when read from a file, as it already was on the
  command line.

### Nintendo 3DS

- First Old 3DS / 2DS readings for ten packs: about 30 fps with animals in view on most, up to
  45–57 fps with none. JPHL's AREA4–5 and Genesis Redux don't start a hunt yet. Details in
  `3ds-ver/README.md`; the optimisation plan is in `docs/ROADMAP.md`.

## 0.5.1 — 2026-11-07

Two fixes: standalone instances could play Carnivores 2's animals, and observer mode
dropped the night vision and flashlight. Notes: `docs/releases/v0.5.1.md`.

### Launcher

- An instance on a standalone base (Carnivores Triassic, Triassic MEE, JPHL and the other
  non-Carnivores 2 bases) no longer takes the overlays set on the old Game tab. Those are
  Carnivores 2 releases such as the Modder's Edition; copied over a standalone, their
  `_RES.TXT` replaced the game's animals with Carnivores 2's. The hunt menu showed
  Carnivores 2 names over the standalone's pictures, Carnivores 2 animals spawned, and the
  editor's Advanced lists (predation, spawn rules, base game parts) and Balance page listed
  Carnivores 2's animals. Opening or saving such an instance in the editor, or using it
  from the recipe page, saved those overlays into it.
- Instances that already have the Game tab's overlays saved into them drop them when
  played, edited or built. An overlay given to the instance on purpose (one that differs
  from the Game tab's) is kept. Carnivores 2 instances that combine standalones still take
  the Game tab's overlays, as before.

### Hunt (PC, Android)

- Night vision and the flashlight work in observer mode. The menu left them out of every
  observer hunt, though the gear page let you pick them, so N, L, the pad's stick click and
  the phone's light buttons did nothing. Camouflage, scent and the tranquilizer are still
  left out of observer hunts.

## 0.5.0 — 2026-11-07

Regression scenarios for validating changes, instance rules, experimental predation, the first
Android build, a high-end view and hardcore survival. Notes: `docs/releases/v0.5.0.md`.

### Gameplay regression scenarios (PC; developer tool)

- `c2-regress` runs a versioned, deterministic scenario (`vanilla_map2_four_dinos`): area 2, a fixed
  seed and view, four pinned animals, every weapon fired once, binoculars, map, call switch and the
  PC's pickers. It records the manifest, metrics, events, tick and frame times, logs and checkpoint
  screenshots, compares runs with approved baselines (functional, visual, performance) and builds an
  HTML report and a side-by-side screenshot PDF. Carnivores 2 and Ice Age run on PC; Carnivores 1 is
  reported unsupported; the consoles are planned. See `docs/REGRESSION.md`.
- Documented how to use the scenarios to validate fixes and optimizations, AI-assisted ones included
  (`docs/REGRESSION.md`, "Validating a change"), with what a passing run does and does not prove.
  `CONTRIBUTING.md` and a new pull request template ask for the results.
- Published reference baselines from the vanilla Carnivores 2 and Ice Age data (scores only, verified
  against the base hash lists): compare a pull request's runs with `--baseline published`.
- The Android Dinosaur Hunter and Ice Age games (2.0.1) as scenario games (`c2-apk`, `ice-age-apk`), run
  on a folder rebuilt with `c2-pc mobile-base`. Their screenshots cover the phone HUD (compass, wind,
  binocular mask, scope, painted map). Published baselines for both, verified against hash lists of
  the rebuilt folders.
- Scenario version 2: Ice Age (and its APK build) runs on area 4, where all four animals are in view
  from the first landing; on area 2, terrain hid some of them. All four baselines re-published.
- The scenario runner loads Modder's Edition data as the PC hunt does; such games pick species by
  character index. `c2-regress species` lists a game's characters for picking them. Game sections
  can override the landing and view direction, and set-up refuses an animal whose model is a
  `blank.car` placeholder.
- `c2-pc recipe base` hashes the game's files as they are on disk, without the engine's compatibility
  layers. Ice Age data built from the APK got its rewritten `_RES.TXT` hashed instead, so the list
  never matched the folder. The existing PC lists are unchanged.

### Parity fixes from the original-engine comparison (PC, VR)

- The hunt view now shows the original's wind indicator (bottom left) and compass (bottom right) on
  every game not built from the APK, which keeps its own. Hidden with binoculars or scope up, in the
  trophy room, during the death camera, and while Caps Lock is toggled on, as in the original.
- Hunt-setup lists use the original's 16 px rows (was 19 px), so ten rows fit in each box.

### Instance rules (launcher Advanced tab; PC, Android, 3DS, Wii U)

- The Advanced tab (Settings, off by default) now gathers what a modpack maker fine-tunes. Nothing set
  there, the game plays as it was. Recipes keep it all (`[settings.rules]`, `docs/MODDING.md`).
  - **The base game's parts**: which of its areas, animals and weapons are kept (moved here from the
    Base game page).
  - **Times of day**: drop dawn, day or night from the hunt menu; one always stays.
  - **Locked settings**: dynamic time, advanced observer mode, multi ammo, mobile radar, teleport, all
    dinos huntable, secret dinos per map and the survival starting budget can be fixed at a value and
    removed from the in-game settings. The player's own values in the shared settings file are kept.
  - **Spawn rules**: at most so many picked animals per area; secret animals (which, how many, on which
    areas) that always spawn at random spots; and animals kept off the hunt menu that still roam as
    secrets, e.g. herbivores to pick and each area's carnivores to track down.
- **Ammo** per weapon on the Balance tab, for the base game's weapons and add-ons', with the game's value
  on hover.

### Predation (all platforms; experimental)

- **Carnivores hunt herbivores**, an advanced instance setting (recipe editor > Advanced, or
  `[settings.predation]` in a recipe), off by default. Carnivores chase and kill animals below them on
  the food chain (hunt-menu price, one apex, or a custom drag-and-drop order), and the prey runs from
  them. Options: hunter-first or prey-first, carnivore-on-carnivore fights (10% price margin, face-offs
  when closer), per-animal diet, scavenger and defensive tags. A predator's kill is no trophy.
  Experimental everywhere (marked so in the launcher): maps where many animals spawn close together
  can get chaotic. Least tested on 3DS, Wii U, Android and VR.
- A predator eating its kill stops when shot, alarmed or when it notices you; unpriced carnivores
  (e.g. roaming add-ons) no longer hunt each other; prey stops fleeing a predator that is eating,
  resting or chasing something else, and grazes unless it comes very close.
- An animal chasing or fleeing another no longer alarms its pack against you: pack members stay calm
  while one hunts, and a herd fleeing a predator runs from the predator, not from you. A far-off chase
  is no longer heard as if it were next to you.
- Observer hunts no longer apply your saved camouflage, scent or tranquilizer (the radar stays; the
  save keeps them for your next hunt).
- `c2-parity predation AREA.MAP [seconds] [prey]`: a headless run of an area's animals with predation
  on, reporting kills and step cost.

### Video (PC)

- **Foliage distance** slider (Video options), replacing the "Far sprites" switch: how far trees, bushes
  and rocks are drawn as models before their flat far sprite. Leftmost is the original's 24 cells;
  rightmost is models out to the render distance. A saved "Far sprites: Off" carries over as rightmost.
- **High-end view** (Video options, off by default; experimental on Android): render distance up to the
  whole map (1024 cells instead of 384), the far ground drawn in coarser levels so it stays affordable,
  and objects fading from model to sprite instead of popping. Animals behave as at the old maximum.
- `c2-pc area ... --high-end --foliage CELLS` previews both in the map viewer.

### Android (new; menus checked on an Android handheld)

- First Android build (`android-ver/`, `build-apk.sh`): the PC game in an APK. It needs a game built from
  your own mobile APK as its base, plus optional add-ons. No standalones; at most 8 animals and 8 weapons
  per hunt. Touch works in the menus.
- **Faster hunts on phones** (measured on one Android handheld): only what the camera can see is drawn,
  the ground past 128 cells uses coarser levels, textures get mip levels as in the original, and near
  objects draw first. About 47 -> 55 fps at the same settings; higher view settings are now playable.
- **Resolution** option (Video options, 50-100%): draws fewer pixels and lets the phone scale up.
- The frame rate is logged to `c2rs.log` every 5 seconds.
- Standalone games beside the mobile base: `c2-pc combine` now takes a base built from an APK (it has no
  `_MENU.TXT`; its `_RES.TXT` serves as the menu) and keeps its `from-apk.txt`, so the combined game plays
  on Android. Combined on the PC and copied as the app's `game/` (`android-ver/README.md`).
- Android hunts: the mobile game's touch buttons (move stick, look, fire, weapons, binoculars, call,
  map, menu), shown while touching and hidden while a controller is used. Controllers work, built-in
  ones included.
- **Map puts the gun away** (Options, on by default): pressing the map with a gun out puts it away and
  opens the map.
- `c2-pc play --max-picks N`: at most N animals and N weapons per hunt (Android uses 8).
- Launcher: **Build > Android** packages a saved instance (APK-built base) as `c2rs.apk` plus the
  app's `files/` folder, and can install both over adb. The game is swapped in only once fully
  pushed; saves are kept. The app reads an optional `files/balance.toml`.
- Launcher, Android: **Name on the phone** per instance. Empty, the instance installs as the shared
  `c2rs` app; named, it becomes an app of its own (`io.github.c2rs.<name>`) with its own files and saves,
  so a vanilla and a standalone instance can be installed on one device. Needs the Android SDK's build
  tools: the APK is relabelled with `aapt2` and signed with the debug key.
- Fixed: in a game built from an APK, add-on maps, animals and weapons showed only their names in the
  hunt setup's honeycomb. They now show their own menu picture, cut to the cell's shape (also on PC
  with `--mobile-menu`).

### Survival (PC)

- **Hardcore survival**, off by default (Game options > "Enable hardcore survival mode"):
  Modded's waves on Mount Ravan at a night that never ends, with the flashlight on, the
  radar and the shotgun. `c2-pc hunt ... --survival hardcore` starts one directly.

### Launcher

- `[recipe.skip]` leaves out the base game's own maps, animals and weapons beside add-ons
  and standalone games too, so modded content can replace them (instance editor, Base game
  page). Leaving out every area is refused.
- An experimental **Advanced** tab in the instance editor, hidden unless Settings >
  Experimental shows it (its contents: Instance rules and Predation, above).

## 0.4.3 — 2026-11-05

Overhauled Launcher: it is now built around instances, and an instance can no longer play
a game other than its own.

### Launcher

- **Instances first.** overhauled the launcher so that the main focus is the instances.
- Each box has **Play**, **Build** and **Options**. Build asks for the platform (Windows,
  3DS or Wii U) and shows only that builder, with **Cancel** to go back. Options (also on a
  right click): **Edit**, **Clone**, **Fix missing**, **Export…**, **Play in VR**(note VR is 
  in very early stages, only working on vanilla gameplay currently), **Delete**.
- **Edit** has Base game, Add-ons and Balance pages, with **Save**, **Save and exit**,
  **Discard changes** and **Cancel**. Any standalone game can be the base game; the page
  says which game the chosen folder is. Balance has **Refresh list**.
- **Fix missing** looks through the mod and add-on folders (Settings) for an instance's
  base game and downloads, and keeps what it finds.

### Fixes

- **Launch protection:** each instance keeps its own game folder. Play and the builds stop
  when that folder doesn't match the base game's hashes in the recipe; **Use this game
  anyway** lets another version of the same game through. Before, an instance could play
  whatever game was last set on the Game tab.
- Steam Deck game mode: the Auto interface size no longer flips every frame, and no longer
  deadlocks on the first frame.

## 0.4.0 — 2026-11-05

Gameplay options, a reworked survival mode and a much larger launcher. Versions 0.2 and 0.3
were skipped; nothing was released under them.

### Gameplay (core, PC, 3DS, Wii U)

- Opt-in day/night cycle with night vision and flashlight equipment (one at a time) and
  night scoring by the current time. This Feature is left out of the 3ds for the time being.
  PC also has a switchable narrow flashlight beam (K).
- Multi ammo: Half tranquilizer splits each weapon's rounds between lethal ones and darts,
  with a key or button to swap them. A darted animal sleeps and scores as the tranquilizer's.
  This is an optional in-game setting, to both preserve the vanilla gameplay and add a 
  feature I personally always wanted
- Advanced observer mode: instant teleports with no cooldown, flying, and a time stop.
  Hopefully now its easier to take screenshots. This is also an in-game option in the 
  settings.
- Survival rewritten on a points budget. Only Classic and Modded remain, both starting in
  the Mount Ravan ravine with the shotgun and a configurable starting budget. Mobile
  Survive files, dialect waves, Hardcore/Custom and the ring spawn are removed. Fixed
  survival spawns. The death message names the killer.
- PC map: zoom centred on the cursor, panning, and aligned radar and teleport selection.
  Scrollable modifier lists.
- Android-based games always use the phone's menus: round night vision and light buttons,
  touch input, and an animals page with twenty per page. Pad sticks and the D-pad scroll
  menu lists (Steam Deck). There was an issue where the launcher would allow for the PC
  menu to be selected when using ONLY the android apk and would result in an unusable 
  game menu.

### Launcher

- All on / All off for add-ons and standalones. **Pick parts** leaves out areas, animals
  and weapons of a standalone game (`c2-pc --skip`, recipe `skip`). This also works for an
  instance's base game when it is a standalone (PC, 3DS and Wii U).
- Editing an instance covers its balance: a new hunter's points and each area's, animal's
  and weapon's price and score.
- A Menu choice for Android and for each standalone's own menus. **Stop using** moved to the
  Instances page and "Use my APK as the game" moved into the Base game box. Instances are
  shown as wrapping cards with an always visible scroll bar.
- An Interface size setting, and full screen under Steam's game mode / Big Picture
  (Steam Deck). New `steamdeck/` install script.
- Fixed: a standalone that is on is no longer also loaded as an add-on. 3DS and Wii U
  builds no longer stay greyed out when the game was picked as a parent folder. Recipe
  artwork and instance saves are fixed too.
  
### Steamdeck Support

- see [install script](steamdeck/installscript.sh) for the install script, this will help
  make installation on a steamdeck easier and also for updating on the steamdeck! 

### 3DS cooker

- `c2-cook` writes a pack when only some areas are over the memory budget. It names those
  areas and fails only when none fits. Some modded maps might not load on the 3ds but will
  still let you build the 3ds files. Looking into the possibility of shrinking those areas
  down when writing 3ds packs.

### Hardening, CI and code health

- Bound `_RES.TXT` nesting, keep sub-blocks when writing, and reject invalid menu slot
  hints without dropping their files.
- Validate PKM payloads before allocating, bound mobile ELF scans, and reject cooked-pack
  payload ranges outside the file.
- Check texture tiling preconditions in every build. Synthetic tests cover legacy ZIP names,
  blood rendering and small-radius survival attacks.
- Split the shared hunt and survival logic into focused modules.
- Windows VM test notes. Experimental Wii U lighting and controls

See [release notes](docs/releases/v0.4.0.md) for platform limits and validation scope.

## 0.1.0 — 2026-11-02

First tagged source release of the Rust rewrite and console-port tools.

- PC gameplay, mod merging, saved recipes/instances, Ice Age and mobile conversion,
  plus 3DS cooking/build tools, a Wii U demo and experimental OpenXR support.
- Hardened archive extraction, bounded untrusted input and runtime writes, and
  staged generated-install publication. Automatic RAR/7z extraction is disabled.
- Extracted launcher workers into typed jobs with one shared handle; pending
  results cannot be overwritten. Split presentation into focused modules.
- Published a roadmap and documented the release process.

See [release notes](docs/releases/v0.1.0.md) for platform limits and validation scope.
