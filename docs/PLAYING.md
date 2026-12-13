# Playing on PC

This guide covers installing the PC build, the launcher, the command line, controls and the
optional PC settings. For the project overview, see the [README](../README.md).

You need your own Carnivores 2 install: the folder that contains `HUNTDAT/`. The bundles and
the source tree contain no game or mod files.

## Install

Download the bundle for your system from the
[latest release](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest):

- **Windows (64-bit):** [windows.zip](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest/download/windows.zip). See [Windows builds](WINDOWS.md) for details.
- **Linux (x86-64, glibc 2.35 or newer; Ubuntu 22.04 or newer):** [linux.tar](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest/download/linux.tar)

Extract the **whole archive** into a writable folder and keep the executables, `recipes/` and the
other included files together. Then:

- **Windows:** open `c2-launcher.exe`.
- **Linux:** run it from a terminal:
  ```sh
  mkdir -p c2rs
  tar -xf ~/Downloads/linux.tar -C c2rs
  cd c2rs
  ./c2-launcher
  ```

Press **+ New** (in the **New instance** box), name the instance and press **OK**. On the **Base
game** page, use **Choose game folder...** to select your own game folder, press **Save and exit**,
then press **Play** on the instance.

Linux still needs desktop/audio libraries and graphics drivers. Runtime packages and
console-packaging requirements are in the [bundle guide](BUNDLE.md).

### Build from source

Install stable Rust from <https://rustup.rs> and Git. On Linux, install the ALSA and udev headers
and build tools:

```sh
sudo apt install build-essential pkg-config libasound2-dev libudev-dev   # Debian / Ubuntu
sudo dnf install gcc pkgconf alsa-lib-devel systemd-devel                 # Fedora
sudo pacman -S base-devel alsa-lib                                        # Arch
```

Then clone and build:

```sh
git clone https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine.git c2rs
cd c2rs/pc-ver
cargo build --release          # builds c2-pc, the launchers and c2-vr into pc-ver/target/release/
cargo run --release -p c2-launcher --bin c2-launcher   # or ./target/release/c2-launcher
```

Windows source builds need Visual Studio Build Tools; see [Windows builds](WINDOWS.md).

## The launcher

The launcher sets up the game, manages mods, plays on PC, and packages instances for Windows,
Android, the 3DS and the Wii U. It opens on **Instances**: one box per instance (a whole game: a
base game, its add-ons and its choices), plus the **New instance** box with **+ New**. Each box shows
the base game, the number of add-ons, a yellow **⚠ N missing** when files can't be found, and the
time played (or **Unplayed**). **Import recipe...** copies in a recipe someone shared. **Settings**
is the only other tab.

- **Play** checks the instance's downloads and base game, builds the combined game (cached until
  something changes) and starts it. Missing downloads are listed with their download pages.
- **Build** asks for a platform: **Windows** (experimental), **Android**
  ([Android](../android-ver/README.md)), **3DS** or **Wii U**. Output, packaging and artwork choices
  are remembered separately for each instance.
- **Options** (or a right click on the box): **Play Vanilla**, **Edit**, **Clone**, **Fix missing**,
  **Export...** (the recipe to share, with its base game's hash list and patches), **Play in VR**,
  **Weapon hands...** (the instance's weapon hands editor: choose which parts of each gun are the
  hunter's arms; the editor's **Save** keeps the changed guns in the instance, and the instance's Save keeps it) and **Delete**. **Fix missing** looks through the mod and add-on folders set in
  Settings and keeps what it finds. It reports separately what is still missing, no game folder, a
  base game that can't be checked and one that differs.
- **Play Vanilla** plays the instance without its enhanced rules (predation, custom flee limits,
  spawn rules, locked settings), with the same prices and saves; its hover text lists what is left
  out. It is greyed out for an instance that has none. The instance itself is not changed
  ([what is kept](RECIPE-SETTINGS.md)).
- **Script mods:** **Play** also runs the Lua script mods in `scripts/` in the data folder
  (`~/.local/share/c2rs/scripts` on Linux, `%APPDATA%\c2rs\scripts` on Windows,
  `~/Library/Application Support/c2rs/scripts` on macOS), one folder each. **Settings** lists them
  with their version and whether each loads, or why not. **Play Vanilla** runs none, and neither
  does **Play in VR**: the VR app has no script mods ([script mods](MODDING.md#script-mods-lua)).
- After **Import recipe...**, a recipe with enhanced rules lists them, each with **Remove** (taken
  out of the instance) and, for predation and custom flee limits, **Restore defaults** (kept on,
  with the built-in values). Both save the recipe the way **Edit** does, keeping its comments.

**Edit** has these pages, with **Save**, **Save and exit**, **Discard changes** and **Cancel** at
the bottom. An instance made by **+ New** or **Clone** is removed by **Cancel** while it has never
been saved.

- **Base game:** the name and game folder: your Carnivores 2 (or Ice Age) folder (**Choose game
  folder...**), a game built from your APK (**Build from my APK...**), or a standalone mod used as the
  base game on its own. The folder is checked against the base game's file hashes. Pinned overlays
  (such as the Modder's Edition), the **Menu** choice and **Game modes** ([Survival](#survival)) are
  here too.
- **Add-ons:** standalone games (combined beside the base; **Pick parts** keeps only the areas,
  animals and weapons you want) and add-ons in load order, each with its folder. Animals can also be
  imported from Ice Age or the mobile games' APKs. Drop folders on the window to add them.
- **Balance:** PC or phone rules, and every area, animal and weapon with its price and score, plus
  the starting points. **Refresh list** reads them again after other pages change. Changes stay in
  the instance and are never written into the game.
- **Advanced:** shown after ticking **Settings** > **Advanced** > **Show the Advanced tab in the
  instance editor**. It has the base game's own **Pick parts**, the times of day, locked settings,
  spawn and weapon rules, the weapon hands editor (**Open editor...**, **Import hands.txt...**) and the
  experimental options.

**Launch protection:** each instance keeps its own game folder. Play and the builds stop when that
folder's files don't match the base game the recipe names (its SHA-256 hashes). Overlays are copied
over the game afterwards and are not part of this check, so keep them in their own folders. Use the
right folder, or tick **Use this game anyway** when it is another version of the same game; the
instance remembers that choice for that folder. It is offered only for a game that was checked and
differs, never with no game folder or one without `HUNTDAT`. A recipe whose base game hash list
(`recipes/bases/`) is missing or broken is not played at all: restore the list, or remove `base`
from the recipe to allow any game.

An overlay the recipe pins is checked against its own hashes. When its folder holds a game but
files are missing or different, the recipe page lists them; choose the right folder, or tick **Use
this folder anyway** for another release or your own edit of it. The instance remembers that for
that overlay and folder only, and forgets it once the folder matches. It does not accept the base
game, and add-ons and standalone games must always match. **Play in VR** finds, checks and accepts
pinned overlays the same way, but does not check the base game or load the recipe's add-ons and
standalone games (see [PC VR](#pc-vr-early)).

**Send games to consoles:** Settings can share the 3DS, Wii U and Android games you built with devices on your
own network. It is off until you turn it on. The apps download them with **Connect to PC** (**Get from PC** on
Android); see [Sending games to consoles](LAN.md).

## Command line

With a downloaded bundle, run these from the extracted folder. Replace `cargo run --release -p c2-pc --`
with `./c2-pc` (or `.\c2-pc.exe` on Windows). Bundled recipes are in `recipes/`.

```sh
cargo run --release -p c2-pc -- play PATH/TO/Carnivores2
```

Register a hunter (or pick one copied from your install), then Hunt, Options, Trophy, Statistics and
Credits, as in the original. Your game folder is never written to. Saves go to `~/.local/share/c2rs/`
(the first run copies your game's saves). On Windows they live under `%APPDATA%\c2rs`.

With mods:

```sh
cargo run --release -p c2-pc -- play GAME --mod ADDON_DIR --mod ADDON.zip              # add-ons
cargo run --release -p c2-pc -- play GAME --overlay "PATH/Carnivores 2" --mod ADDON    # on the Modder's Edition
cargo run --release -p c2-pc -- play GAME --standalone GAME_DIR                         # a standalone game beside the base
cargo run --release -p c2-pc -- play GAME --recipe ../recipes/c2-mee-addons.toml --mods DOWNLOADS --overlay "PATH/Carnivores 2"
cargo run --release -p c2-pc --features lua -- play GAME --script-mod SCRIPT_MOD    # a Lua script mod
```

Lua script mods: [MODDING.md](MODDING.md#script-mods-lua) (the bundles' `c2-pc` has Lua built in).

Give the add-ons of one game together: in one recipe, or in one command with several `--mod` flags.
A folder that is already combined, or was built with add-ons, takes no `--mod`; the command stops and
says how to build it instead. Build a combined game and its add-ons through the recipe workflow
([MODDING.md](MODDING.md#how-mods-are-combined)).

Add `--classic` to a `--recipe` command to play it as **Play Vanilla**: the same game, prices and
saves, without the recipe's enhanced rules (predation, custom flee limits, spawn rules, locked
settings) and with the opt-in enhancements in Options (teleport, dynamic time, multi ammo and the
like) at their defaults. Your recipe, settings and the normal build are left as they are; the
classic build has its own folder. What is kept and what is turned off: [RECIPE-SETTINGS.md](RECIPE-SETTINGS.md).

More on mods, recipes and balance files: [MODDING.md](MODDING.md); the recipe file format: [RECIPES.md](RECIPES.md).

## Controls

Keyboard and mouse follow your bindings (Options > Controls). Gamepads on PC and Android use
Xbox/Steam Deck labels: left stick moves (click to sprint), right stick looks (click to cycle
lights), LT draws, RT fires, LB binoculars, RB map, A jump, B supported firing modes, X call, Y next
weapon. Hold X/Y for the call/weapon picker; inside them, right-stick click changes the flashlight
beam and B swaps split lethal/tranq ammo. D-pad up crouches, down changes calls, left reloads, right
racks; Start pauses, Select opens the exit prompt (with the DHC OS terminal, the field menu: see
[Ending a hunt](#ending-a-hunt)). Advanced Observer uses A double-tap for flight and
X to stop or resume time. In menus, A confirms and B goes back. Full mapping, including Android's
default-on **Fire reloads when empty** and the optional picker pause: [pc-ver/CONTROLLER.md](../pc-ver/CONTROLLER.md).
Nintendo ports keep their own mappings.

On PC, **F12** saves a screenshot as `HUNT0001.png` (and so on) in the `screenshots` folder of your
data folder (`~/.local/share/c2rs` on Linux, `%APPDATA%\c2rs` on Windows).

## Ending a hunt

Esc (Android: Back) asks to leave; **Y** or Enter leaves, **R** restarts, **N** resumes. Leaving takes 4
seconds, and only then are the hunt's trophies and points saved. Dying keeps neither: the prompt comes after
the death camera, and 12 seconds after the death the game returns to the menu by itself. There is nothing to
resume after a death, so **N** (pad **B**) then reads **Main menu** and goes there at once, and the prompt can
also be clicked with the mouse. A hunt started from the command line has no menu: a death there can only start
the hunt over, so the prompt has the one entry **New hunt**, which **Y** (or Enter), **R** and **N** (pad **A**,
**Y** and **B**) all give. A hunter killed
while waiting to leave dies as at any other time. **Restart** saves no trophies or points either, but the
Field Guide's record keeps the hunt given up: the deployment, its shots, kills and binocular finds, and the
death if you restart after one. In a game without the phone's own buttons, tapping **Leave**, **Restart** or
**Resume** (**Main menu**) under the prompt answers it on a touch screen.

On the consoles with the terminal off: on the 3DS, **A** and **B** answer the prompt yes and no, and over a dead
hunter both go to the menu at once (**B = main menu**), as does the bottom screen's **MAIN MENU** button. The
Wii U has no prompt over a dead hunter: its death screen follows the death camera and offers **Restart hunt** and
**Main menu**, by buttons or on the GamePad.

When every stand of the trophy room is taken, a new trophy replaces the last stand that isn't locked (the
24th, unless you locked it). With all of them locked, the kill scores but keeps no trophy.

If a hunt can't be saved (a full disk, a file in the way), **Save failed - still trying** shows in the bottom
left corner, in the hunt and in the menu; play goes on. The game tries again every few seconds and as it closes,
and what you earned stays on screen meanwhile. Fix the cause before closing: a hunt still unsaved then is not in
your save, only in a [recovery copy](#recovery-copies), if one can be written.
The terminal and the log name the file and the reason.

The 3DS and the Wii U show the same line and keep the hunt in the same way while the app runs, trying again every
few seconds; the title says "Not saved yet" in place of "Saved" until it is written. The 3DS shows the line in the
top screen's bottom left corner (above the button hints) and logs the file and reason to `save.log` in its folder
and the debugger. The Wii U shows it over the hunt in the bottom left and on its menus in the top right, and
reports the file and reason through the system log (OSReport) and the startup or lifecycle log in the app's
folder.

### With the DHC OS terminal

With the terminal on (below), the hunt has its own screens, in games built from an APK too (PC and Android,
the [3DS](#dhc-os-hunt-screens-on-the-3ds) and the [Wii U](#dhc-os-hunt-screens-on-the-wii-u), whose controls
are below).

- **Field menu.** Esc, Select or Android's Back opens it while the hunt goes on: the animals are still
  active, and you can't move until it closes. **P**, Pause or Start opens the same menu with the hunt frozen,
  and closes it again. **Resume hunt**, **Leave hunt** and **Restart hunt** (which asks first). A hardcore
  hunt has **Forfeit hunt** instead of Leave, which asks too; a survival **End survival**. On a touch screen
  a **MENU** tab at the top opens it (APK-built games use their menu tab), and the live menu also offers
  **Pause**. **SETTINGS**, the last button, opens the options over the hunt (see
  [PC options](#pc-options)).
- **Countdown.** The seconds left before evacuation show at the top of the screen.
- **Hunt Successful!** After leaving alive, the kills with their weapon, range, trophy stand and points
  (tagged TRANQ or NOT TARGET), and your account. The hunt is saved before this screen appears, so **Try
  again** starts the same hunt with everything you earned: repeat hunts for points as often as you like.
- **You Died!** The screen waits for you: what killed you, the kills and the points lost. **Retry** or
  **Exit to menu**.
- A forfeited hardcore hunt shows **Hunt Forfeited**, and an ended survival **Survival Ended**. Observer
  hunts and the trophy room have no recap.
- **Hunt not saved.** If the save can't be written, the screen names the file and why. **Save again** once the
  problem is fixed, or leave without saving (asked twice). Leaving without saving throws the hunt away: no
  [recovery copy](#recovery-copies) is kept. Closing the game while the screen is still open does keep one.

| Do | Keyboard | Controller | Touch or mouse |
|---|---|---|---|
| Move | Arrows, Tab | D-pad, left stick, LB / RB | |
| Choose | Enter, Space | A | Tap or click the button |
| Resume or back | Esc, N | B (Select closes the field menu) | |
| Leave (field menu) | Y | | |
| Restart, Retry or Try again | R | Y (recap only) | |
| Exit to menu (recap) | Esc | B | |
| Scroll the kill list | Up / Down, Page Up / Down, wheel | D-pad up / down, right stick | Drag |

A screen takes an answer a moment (0.6 s) after it opens, once every button is up, so a shot or jump already
held doesn't answer it. A hunt started from the command line offers **Exit game** instead of the menu.

#### DHC OS hunt screens on the 3DS

START opens the field menu over the live hunt and closes it; SELECT or the bottom screen's **Pause** button
opens it frozen, and SELECT closes it. D-Pad or Circle Pad moves, **A** chooses, **B** goes back, **Y** is
Retry or Try again on a recap, and every button can be tapped; drag the recap's kill list to scroll it. In the
trophy room, START or **Leave** leaves. More: [3DS](3DS.md#hunt-screens-with-dhc-on).

#### DHC OS hunt screens on the Wii U

\+ or the GamePad map's **MENU** button opens the field menu over the live hunt, and + or B closes it; D-pad
Right opens it frozen and closes it again. D-pad or left stick moves, **A** chooses, **B** goes back, **Y** is
Retry or Try again on a recap, and every button can be touched on the GamePad; drag the recap's kill list to
scroll it. In the trophy room, + leaves. More:
[Wii U](../wiiu-ver/perf-probe/README.md#dhc-os-hunt-screens).

## Recovery copies

A hunt that still can't be saved when the game closes is written somewhere else instead, if it can be. On Android
that also happens when the app is put away with a save failing (the system may end it there), and on the Wii U
whenever the app lets go of the SD card with one waiting, so a copy can be left for a hunt that is saved later
after all. A crash, a forced close, power loss or the 3DS's out-of-memory screen leaves no copy.

The game says where a copy went, or that none could be written: on a PC in the terminal and the log; on Android
in `c2rs.log`; on the 3DS on the screen when you quit from the menu, and in `save.log`; on the Wii U on the title
screen and in the logs. The folders, tried in order:

| | First | If that can't be written |
|---|---|---|
| Linux | `~/.local/state/c2rs-recovery/` (or in `$XDG_STATE_HOME`) | `c2rs-recovery-USER/` in `/tmp` (often emptied at a restart) |
| Windows | `%LOCALAPPDATA%\c2rs-recovery\` | `c2rs-recovery-USER\` in `%TEMP%` |
| macOS | `~/c2rs-recovery/` | `c2rs-recovery-USER/` in the temporary folder |
| Android | `Android/data/io.github.c2rs/files/c2rs-recovery/` | the app's own storage, moved to the first folder at the next start that can |
| 3DS | `/c2rs-recovery/NAME/` on the SD card | `/3ds/NAME/recovery/` |
| Wii U | `/c2rs-recovery/NAME/` on the SD card | `/wiiu/apps/NAME/recovery/` |

`NAME` is the app's folder (`c2rs` on the 3DS and `carnivores-probe` on the Wii U unless you named the install).
A copy is a few numbered files, such as `0001.txt`, `0001-trophy00.sav` and `0001-trophy00.rec`. The text file
names the hunter, the score, the hunts and kills in the record, and the file each belongs to. A copy never
replaces another file; each folder keeps the 10 newest complete ones.

**Nothing is restored automatically**, because an old copy would replace newer progress. To restore one:

1. Close the game.
2. Open the newest `.txt`. Check the hunter's name and the file it belongs to (the number in `trophy0N` is the
   hunter's slot; a 3DS pack other than `c2rs.c2pk` adds its name). Compare its score and its hunts and kills with
   what the game shows for that hunter now. If you have hunted and saved since, keep what you have.
3. Copy the files it names (the current save and record) somewhere safe.
4. Copy `0001-trophy0N.sav` and `0001-trophy0N.rec` over them, without the number in front. A copy of a death has
   only the record: a death keeps no score or trophies.
5. A file ending `.lines-only` holds only the lines that weren't saved, because the record couldn't be read when
   the copy was made. Don't copy it over the record: once you have a readable record, add these lines to its end (a
   `best_wave` line only if it is higher than the record's, in place of it).

## PC options

- **Map zoom / pan** (Options > Video, off by default): with the map open, use the wheel to zoom at
  the pointer, right-drag to pan, and Home to restore the full map.
- **Dynamic time** adds an optional 60-minute day/night cycle, starting at the chosen time. Night
  equipment is selected under Equipment before the hunt: **N** toggles night vision and **L** the
  flashlight (only one at a time). Dynamic-time night kills earn +20% while night vision is off; the
  flashlight keeps that bonus. **K** switches (silently) the flashlight beam between wide and a narrow one that
  reaches farther (remembered for the next hunt). Details: [DYNAMIC_TIME.md](DYNAMIC_TIME.md).
- **Advanced binoculars** (Equipment, 40 points, not in the original): while looking through the
  binoculars, each living huntable animal has a green outline, red while it is after you (an
  alerted or hunting carnivore, or a charging Chasmosaurus). Kills score 40% less. Desktop-only for
  now (not on Android); the phone-style setup pages call it
  "Binoculars+".
- **Scuba gear** (Equipment, 30 points, not in the original; only in instances that turn it on
  under the launcher's Advanced page > Extra equipment): under water you move about two thirds
  faster and swim faster at the surface, the underwater fog lies twice as far away, and the oxygen
  tank makes drowning take twice as long. Kills score 15% less. PC and Android for now.
- **Night vision in fixed-time Night hunts** is free and starts on, as in the original; **N** (or the
  right stick click) switches it off. Scoring is unchanged.
- **Pitch black night** (Options > Game, on by default): with night vision off at night, the world
  darkens to about an eighth of its light. Off, the night keeps its light maps' colours.
- **Original underwater fog** (Options > Video, off by default): under water, the fog thickens with
  depth and distance as in the original, instead of a fixed wall of fog at about a third of the view.
- **Multi ammo** (Options > Game, off by default): picking the tranquilizer asks **Half tranq** (each
  weapon's rounds split between lethal rounds and darts; **T** swaps them, and the other kind loads
  when one runs out; the HUD shows "lethal:" and "tranq:" rows) or **Full tranq** (darts only, as the
  original).
- **Advanced observer mode** (Options > Game): in observer hunts, teleport by the map with no wait or
  cooldown, **F** flies (jump rises, crouch sinks), **T** stops time for camera shots.
- **Show secret dinosaurs on radar** (Options > Game, off by default; 3DS: settings, "Secret dinos
  radar"; Wii U: Settings): off, the radar is the original's, so animals you have not picked and
  no mod marks do not appear. Picked animals stay green, tracker hits keep their colour, and
  animals a mod marks to show keep the mod's colour. On, unmarked huntable animals (and picked
  ones a mod hides) show as blue dots.
- **Settings in a hunt** (PC and Android): the options screen opens over a running hunt. In the DHC
  OS terminal use **SETTINGS** in the field menu. In a game with the phone's art (and the DHC OS
  terminal off) the menu has a fourth hexagon, **OPTIONS**, furthest right: tap it, or press **4**
  (Numpad 4, or **X** on a pad). The hunt stands still behind it; Esc, Back or the screen's Back button
  returns to the menu, and a second Esc resumes. Changes apply at once (units, brightness, key
  bindings, view and foliage distance, modern looks, blood, map options and the rest) and are saved
  when the hunt ends alive. A hunt that is lost or restarted keeps the PC settings but not the hunter's
  own options (units, keys, brightness). Rows that decide what a hunt is made of or the trophies
  (aggressiveness, density, all dinos huntable, dynamic time, multi ammo, advanced observer, bounded
  fleeing, hardcore survival, the DHC OS terminal switches, remove unlocked trophies, remember last
  hunt, classic texture filter) are not offered there; an instance's locked settings stay locked.
- **Hide HUD** (Options > Game, off by default; PC and Android; `hide_hud` in `c2rs.cfg`): hides the
  hunt's HUD (radar, compass, ammunition, hints, messages, call and weapon icons, the touch controls,
  the binocular and scope masks). The menu tab, Esc, the pause and exit prompts, the map and the
  held pickers, the recap screens and Settings stay. On a touch screen the stick, fire, call and weapon
  areas still answer while hidden. On the PC keyboard **H** flips it in a hunt (rebind it under
  Controls; `hide_hud_key` in `c2rs.cfg`); the key does nothing on Android or while a prompt, menu or
  the in-hunt Settings is open.
- **Crosshair dot** (Options > Game, off by default; PC and Android, every look): a small white dot
  (a thin dark rim keeps it readable on bright sky) at the exact middle of the view; off, nothing
  marks the middle but the weapon's own sight. It belongs to the HUD, so Hide HUD hides it, and
  the binoculars, scope, map, pickers and menus have none.
- **Touch layout** (Options > Game, only in a game with the phone's art; touch only): **lefty layout**
  mirrors the controls (stick and fire to the right, call and weapon to the left, compass to the
  right); **fire button** is Left (default; replaces the binoculars button), Tap lower screen (a quick
  tap fires) or On weapon (the button sits at the weapon in the middle of the screen); **tap to jump**
  makes a quick tap on the look area jump; **look speed** (half to twice, middle is the default) and
  **invert look** apply to a finger drag only, never to the mouse. The move stick is analogue: walking
  speed follows the push, running from a full push.
- **Bounded fleeing** (Options > Video, off by default; experimental on 3DS, where it is in the
  hunt options, and on Wii U, in Settings; in VR, `c2-vr play GAME --bounded-flee`): scared
  animals keep to the map and run clear of cliffs and water (fish keep to water of their depth)
  instead of off the edge, a flight ends after a limited distance or time, and repeated
  noises cannot keep an animal afraid. Limits come from the instance's recipe (see
  [MODDING.md](MODDING.md#flee-limits-bounded-fleeing)) or built-in defaults.
- **Modern graphics** (Options > Video, each off by default): looks taken from the modernized
  Modder's Edition Engine, each with its own switch, on any game. They change the picture only.
  - **Animated waves** (`modern_waves`): open water rises and sways in a slow swell instead of lying
    flat. The shoreline and distant water (the far levels of High-end view) stay still.
  - **Water depth tint** (`modern_water_tint`): under water, the view darkens the deeper you
    are, in the water's own colour (brown swamp water turns dark brown, the sea dark blue), and
    the bed loses the colours that water absorbs. It takes the place of Pretty underwater view's
    even tint and works with that option on or off.
  - **Sun and moon glow** (`modern_sky_glow`): a soft halo around the sun and the moon, a warm
    band along the horizon by day, and a slightly darker sky overhead.
  - **Water reflections** (`modern_reflections`): the water mirrors the shore, trees, sky and
    animals, and stays clear enough near you to show the bed and what swims in it. The world is
    drawn twice, so expect a lower frame rate; meant for faster PCs and phones.
  - **Sun through fog** (`modern_fog_glow`): looking towards the sun, the fog that lies in the
    maps' hollows and swamps glows warm.
  - **Desaturated night** (`desaturated_night`): with night vision off at night, the ground,
    trees and animals lose most of their colour and half their light; the sky and moon stay
    bright. Works with Pitch black night on or off.
  - **Underwater effects** (`modern_underwater`): the underwater view is blue whatever the
    water's own colour. (Drops running down the screen after surfacing are planned for a later
    release.)
- **Predation** is part of the advanced instance setting Advanced Dinosaur Behavior and AI
  (launcher: the recipe editor's Advanced tab), off unless a recipe turns it on. See [MODDING.md](MODDING.md#predation-carnivores-hunt-herbivores).
- **DHC OS terminal** (Options > Game, or the launcher's instance editor > Base game > Menu; off by
  default; not in Play Vanilla; replaces any menu style, the Android menus too): the hunter list, main menu and hunt
  setup as a DinoHunt Corp terminal, with the game's own pictures, descriptions and prices. Arrow
  keys, wheel, D-pad or left stick move; Enter, Space, the pad's A, a click or a tap picks (a click or
  tap acts as it lifts; drag a list to scroll it, and Page Up / Page Down or LT / RT move a page);
  Left/Right, Tab, LB / RB or **1**-**4**
  switch between AREA, TARGETS, ARMS and GEAR; **T** changes the time of day; **F** deploys; Esc or B
  goes back. The budget shows the account after the permits and the kill-score multiplier of the gear
  picked. The hunter list (log in, register with the waiver, delete), the options screen, the quit
  prompt and the hunt's exit prompt (Esc) are in the same look; **Change
  hunter** opens it from the terminal. **Classic menu** returns to the original menu until the game restarts. **DHC OS CRT
  effects** adds scanlines, a vignette and noise (off by default; `dhc_crt_layers` in `c2rs.cfg` picks
  them: 1 scanlines, 2 vignette, 4 noise). **DHC OS sounds** (on by default) are the terminal's beeps. In the terminal's look these rows are on the
  options' fourth tab, **DHC OS**.
  - **Options:** one row is focused, with a line of help. Up/Down move; Left/Right change a value (a
    slider moves a twentieth of its range; the two counts step in their own units); Enter or A switches,
    starts a key binding or asks before removing unlocked trophies. A slider takes a click, tap or drag
    on its bar only. While a binding waits, press a key or mouse button, or Esc, B or **CANCEL** to keep
    the old one. A pad player sees the controller's fixed layout on the CONTROLS tab. Options are saved
    on leaving the screen, and when the game is closed or put in the background there.
  - **Hunters:** a pad player picks **NEW HUNTER** (or presses Y) and types on the on-screen keyboard
    (X erases, Y types a space, LB / RB change case, Start accepts, B cancels); X deletes the picked
    hunter after asking. A tap on the name field opens the same keyboard on a PC touch screen; Android
    uses its own keyboard.
  - **Prompts** have a focused answer, the safe one first: Left/Right choose, Enter or A answers.
  - **Small screens:** **DHC OS large menu text** (PC, off by default; `dhc_large_menu` in `c2rs.cfg`)
    gives larger text, rows and buttons and a **BACK** button, and splits the options' GAME tab into
    **HUNT** and **GAME**. Android chooses these sizes by the screen's size and density. The Advanced
    UI's stages keep their sizes, with the large BACK button.
  - **Trophy room** actions still need a keyboard.

  **Advanced DHC OS UI** (off by default; shown only while the terminal is on)
  turns the hunt setup into a preparation screen: the loadout record at the left, a carousel of the areas in
  the middle with the highlighted area's relief turning in 3D, and its survey at the right (picture,
  description, the dinosaurs and weapons issued there, and how many dinosaurs on it are undiscovered).
  Left/Right, the wheel or the arrows browse without choosing; Enter, Space, the pad's A or R, or a click on
  the area or **USE THIS MAP** chooses it. The dinosaur, gun and equipment stages are the terminal's setup
  tabs for now; Esc returns to the area carousel. The launcher's instance editor can force it on for an
  instance ("Advanced DHC OS UI: Always On", shown while the terminal is on), which fixes the in-game switch
  and changes nothing else.
  On a touch screen, hold a row of the loadout record to remove it.
  The terminal's **Field manual** is a database of the hunt setup's areas, animals and weapons, in
  three lists (Left/Right, 1-3 or a click switch them), each with its picture; Enter opens a file
  after a short retrieval sequence. An animal's file lists its diet, length, estimated height and
  weight (the range of sizes the hunt gives it), permit price and kill score, the areas it is
  restricted to (only when it is), the areas where it may turn up without a permit, and the
  hunter's records for it: kills, the largest and the highest-scoring kill, kept after the trophy
  leaves the room (kills from before this release have no size on record). An area's survey lists
  its description, permit, times of day (when the island limits them), the animals and weapons its
  island issues (ALL when it restricts none), how many animals may turn up there that have no
  permit in the hunt setup ("total dinosaurs unknown"), and the hunts completed there (left alive;
  counted from this release). A weapon's file lists its rounds, magazine, pellets and scope, its
  price, its restrictions (no tranquilizer darts, kills not kept as trophies), the areas that issue
  it (only when some don't), and the kills made with it and the longest of them. In a survey or a
  weapon's file the listed animals, weapons and areas are links: hover or the arrows focus one,
  a click or Enter opens its file, and Esc goes back to the file before. Above the list are its search
  and filters: click or tap them, or press Up on the first row, then Left/Right and Enter or A; a pad
  types the search on the on-screen keyboard. On the hunt setup's
  AREA, TARGETS and ARMS tabs, **V** (the pad's X) opens the focused item's file. **DHC OS 3D
  specimens** (off by default) shows the model, turning, instead of the picture: the animal
  (animated), the weapon (at rest, without the hunter's arms where the
  original hands are recognised; other guns show whole) or the area's terrain (cut to the island, without its trees and
  rocks): drag to turn it, the wheel or a two-finger pinch to zoom, the pad's right stick turns it.
  Leave it off on
  slower machines. A
  recipe can restrict what each island issues ([MODDING.md](MODDING.md#dhc-os-terminal-rules)); the
  original menus follow the same rules. The launcher recommends the terminal once per instance whose
  recipe has advanced settings, without turning it on.

### Survival

Survival is **off by default**: in the launcher, **Edit** the instance and tick **Base game** >
**Game modes** > **Survival mode**, then **Save**. The main menu and the DHC OS terminal offer
it (PC, Windows packages, and 3DS and Wii U packs built after the change). From the command line:
`c2-pc play ... --offer-survival`, or `c2-cook ... --offer-survival` for a console pack. A game
built from your APK always offers it.

Survival offers **Classic** (stock animals; hidden on standalone rosters) and **Modded** (eligible
stock and installed mod animals). Neither requires an APK. Classic always follows its own script
(below). Modded's waves are set up per instance under the same **Survival mode** box:

- **Waves:** **Random from a starting budget** (the default) buys each wave at random at hunt-menu
  prices from a separate budget that grows 10% per round. **Scripted waves** follows the instance's
  waves file instead.
- **Animals:** **Vanilla** (the stock animals), **Modded** (installed animals that are not stock) or
  **Both** (the default). Water animals are never sent.
- **Starting budget:** the first wave's points; 0 (automatic) uses the pack's `survival_start` (the
  menu script's `prices` section) or else twice the cheapest eligible dangerous animal's price
  (minimum 10). A value below that is raised to it, so the first wave always has an animal it can
  afford. The game's options no longer have a budget row.
- **Edit waves...** (with Scripted waves) writes the instance's waves file if it is missing and opens
  it. It starts as Classic's 20 waves. One wave per line, animals by name (case ignored, so mod
  animals work), separated by commas; `Allosaurus x2` sends two; lines starting with `;` are
  comments and blank lines are ignored. After the last wave the last repeats. Names the survival does
  not have are skipped (the game log names them), and a wave left with no animal is skipped. The file
  is `survival-waves.txt` in the instance's saves folder, and a Windows package carries a copy. Without
  a file the built-in list is used.

The wave source, animals and budget also apply in Play Vanilla. Android, the 3DS and the Wii U use
the built-in waves; the consoles keep budget waves from every eligible animal, and honour the starting
budget.

Choosing Classic or Modded starts immediately on Mount Ravan in the mobile survival ravine, with a
shotgun only. Waves come from the fixed approach; ordinary map wildlife is removed. A standalone
game without the stock animals holds its survival on its last area instead, with the shotgun if it
has one, else its third weapon; the hunter's spot and the waves' approach are then found on that
map (dry, walkable ground near its centre). Movement remains
enabled. Console memory and wave limits still apply.

Wave animals come hunting at once and never give up, go straight for the hunter through trees, rocks
and steep ground, leave no blood trail, and their bodies sink after 4 s. No water animals are sent. In
Classic the waves are a fixed list (20 waves of Chasmosaurus, Allosaurus, Velociraptor, Spinosaurus and
Ceratosaurus, then the last for ever), and the hunter starts on the ravine's spot with the shotgun already
in hand, cannot jump, has a narrower view, and his shots spend no shells, spread less, hit three times as
hard and are stopped only by animals. There is no shell row in a survival. Ending a survival is at once,
with no countdown, and its recap shows the final score (the points of the kills) and the highest score.

**Hardcore survival** (PC; off by default, not part of the original game): tick **Hardcore
survival** under the instance's **Survival mode** and a third choice appears. It has Modded's waves
(the same wave source and animals), but at a night that never ends, as pitch black as the dynamic day
cycle's midnight, with the flashlight, the radar and the shotgun. A player can hide it again with the
**Hardcore survival** switch in Game options (and the DHC OS options), which shows only when the
instance offers it; that switch is the only survival setting in the game. Play Vanilla does not offer
Hardcore survival.

### Hardcore hunt

An instance can offer a hardcore ruleset (off by default; the launcher's Advanced
page; [rules](HARDCORE-HUNT.md)). With the DHC OS terminal it is the `HARDCORE HUNT` entry under
`HUNT SETUP`, so both are available; the regular hunt is unchanged. `SURVIVAL` on the same menu
lists the survival modes. In a hardcore hunt:

- The map opens first: click the drop-off spot, then the pickup zone.
- `G` calls the ship to the pickup zone. Stand in the zone while it hovers to
  leave with your trophies. Leaving with `Esc` (in the terminal, **Forfeit hunt**) loses them.
- The knife (with every weapon empty: fire stabs, `F` dodges) is experimental and unfinished.
  It is off unless the launcher's "Enable the experimental knife" is ticked.

## PC VR (early)

`cargo run --release -p c2-vr -- play GAME` with an OpenXR runtime running (SteamVR, Monado or
WiVRn). `c2-vr check` reports which runtime it found. Plan and status:
`pc-ver/crates/c2-vr/GAMEPLAN.md`.

With `--recipe FILE`, VR reads a recipe's pinned overlays over the game as `c2-pc play` does:

```sh
cargo run --release -p c2-vr -- play GAME --recipe my-pack.toml --mods ID=FOLDER
```

Give each pinned overlay's folder with `--mods ID=FOLDER` (or a downloads folder with `--mods DIR`),
and add `--accept-overlay ID` to use a given folder that differs. The pinned overlays take the place
of any `--overlay` folders, and VR does not start if one cannot be used.

VR does not yet check the base game against the recipe (`--accept-base` has no effect), and loads
neither add-ons, standalone games nor script mods. Apart from the pinned overlays, it reads only the
blood and death animation locks from a recipe.
