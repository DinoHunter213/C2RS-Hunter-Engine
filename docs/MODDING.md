# Modding

This build supports **add-on mods**: data-only mods that add or replace files
under `HUNTDAT/` and/or change `_RES.TXT` entries on top of vanilla (new or
reworked dinosaurs, weapons, areas, textures, menus). Game folders made for
the community Modder's Edition Engine are read in its own `_RES.TXT`
dialect, and whole standalone games made from Carnivores 2 can be played on
their own or combined beside the base game (see "Standalone games" below).
A mod combination can be shared as a
**recipe**: credits, download URLs and file hashes, never the mods themselves.

## Installing a mod
Put each mod in its own folder (for example under `source/mods/`). The folder
must contain the mod's `HUNTDAT` folder, either directly or inside one
subfolder. A `.zip` works too, laid out the same way inside, and needn't be
unpacked (other archive types, such as `.rar` or `.7z`, must be extracted
first). ZIP limits and generated-install recovery are documented in
[Security hardening notes](SECURITY-HARDENING.md). A mod shipped as a complete copy of the game is fine: files
identical to vanilla, executables, DLLs, logs and map-editor side files are
ignored.

### Loose add-ons
Most add-ons are shipped as loose files with instructions ("drop the `.car`
in HUNTDAT, paste this entry into `_RES.TXT` over the Spinosaurus, use our
hunter model"). Give such a folder as a mod as it is; it is installed the
way the instructions would have you do it, and the merge report says what
was decided:
- A folder holding `MENU`, `SOUNDFX`, `WEAPONS` or `AREAS` stands for
  `HUNTDAT`. Other files named like a game file replace it (`CALL7_A.WAV`);
  a new `.car` goes in `HUNTDAT`; `DINOn`/`CALLn`/`WEAPONn` menu files and
  call sounds go to their folders. Pictures and anything else are left out.
- The `{ ... }` entries are read from its text files (readmes included).
  A folder with its files under `HUNTDAT` and no `_RES.TXT` of its own is
  read the same way when a readme beside it holds the entry.
- An entry written for an older Modder's Edition (`clone`, a `spawninfo`
  with its own `spawnmax` / `spawnrate`, `idleAnim`) is read in today's
  keys; the merge report says so.
- An add-on with entries for several games: on a Modder's Edition base the
  one introduced as for the Modder's Edition is used, else the first.
  Trophy-room entries and "Legacy" folders are skipped; of a Modder's
  Edition folder and a plain one, the one matching the base is used.
  Of a Carnivores 2 copy and a Carnivores+ one (`Carnivores 2 version` /
  `Carnivores+ version`, or just `C2` / `C+`), the Carnivores 2 one; an
  entry in a Modder's Edition folder beside it (`ME_Res`) is the entry on
  a Modder's Edition base, with the Carnivores 2 copy's files. Such a
  folder of copies is one add-on, whichever level it is added from.
- Menu art for slot n (`DINO7.TGA`) means the entry was made to replace
  that slot ("paste it over the Spinosaurus"). Instead it is **added in a
  slot of its own**, next to the original: its menu pictures, texts and
  calls are renumbered to the new slot, its slot conditions follow, and it
  is priced like the slot it was made for. `WEAPONn` the same for weapons.
  Exception: an animal on the original game's data (not the Modder's
  Edition) takes the slot over, since that engine places animals by AI
  number. The menu lists scroll with the mouse wheel; up to 22 animals.
  An entry named like an existing one changes it; anything else is added.
- A hunter model (`hunter...car`) carrying the add-on's kill animations
  is **merged**: the extra animations of every add-on's hunter are added to
  the game's hunter and each add-on's `hunterAnim` numbers are moved to
  match, so several such add-ons work together.
- Fix-ups: an entry naming a model the add-on doesn't ship uses its
  closest-named one; an entry for the original game that takes over a slot
  on a Modder's Edition base keeps that slot's spawn tables; an add-on with
  no entry at all (a skin pack) only adds its new files.

## Modder's Edition add-ons
Add-ons written for the Modder's Edition Engine need its data under them
(download the 1.1.1 release: <https://www.moddb.com/mods/carnivores-modders-edition/downloads/carnivores-modders-edition-111>).
Its release ships only the files it changes, to be copied over the
original game; give that folder as an `--overlay` and it is layered over
the game the same way (its `_RES.TXT` replaces the original's):
```
cargo run --release -p c2-pc -- play ../source/c2-original --overlay "PATH/Carnivores 2" --mod ADDON_DIR --mod OTHER
cargo run --release -p c2-pc -- mod build ADDON_DIR... --base ../source/c2-original --overlay "PATH/Carnivores 2" --out DIR
```

### Skins and rarities
In the Modder's Edition dialect a skin is a character entry of its own
(its own `.car`), and everything about where and how often it spawns is
written with spawn groups and conditional blocks. This engine reads them
as the Modder's Edition engine does:
- **Rarity** is `spawnratio` within a `spawninfo { spawngroup = N }`: a
  skin with 0.05 beside one with 1 is picked about 1 time in 21.
- **Chance or fixed share.** A spawn group with `randomise = TRUE` picks
  each animal by ratio at random. Without it, entries are taken in turn,
  each once its accumulated ratio reaches 1, so which skins spawn depends
  only on how many the group spawns that hunt. A rare skin that should
  sometimes appear and sometimes not belongs in a randomised group.
- **Map-exclusive skins:** put the skin's `spawninfo` inside
  `overwrite area3 { ... }` and give it none outside, and it spawns on
  area 3 only. `overwrite area1 area4 { ... }` applies on either area.
- **Different rarities per island:** one `overwrite` per area (or set of
  areas), each with its own `spawninfo` and `spawnratio`. An `overwrite`
  replaces the earlier `spawninfo` blocks; an `addition` adds to them.
- **Conditions combine** as in the engine: areas listed together are
  either-or, as are times and `charN` (picked menu slots); different kinds
  must all hold (`overwrite area2 time2` = area 2 at night). Matching is by
  substring, so `area10` also matches area 1 (the tenth area is `area0`).
- **More than 128 entries.** The Modder's Edition engine stops at 128
  character entries. This engine has no such limit; a game that needs more
  can ship the extra skins as an add-on that `requires` the base game.

To see what a game's tables come to without playing, `c2-parity spawns`
places each area and time of day many times (seeds 1..N, the first
landing, by default every menu animal picked) and prints, per character,
the share of hunts it appeared in and its mean count:
```
cargo run --release -p c2-parity -- spawns GAME_DIR [--areas 1,2|all] [--times 0,1,2|all] [--picked slots|all|none] [--hunts 200]
```
A `-` means the character never spawned there: a map-exclusive skin shows
`-` in every other area's column.

### The Variant manager

The launcher's Variant manager lists the dinosaurs and skins of a recipe's
sources and asks only about skins the game cannot place by itself. What to
know when answering:
- **Some entries come from detection limits, not real ambiguity.** A mod that
  writes paths as `A//b.car`, uses placeholder models, or declares hunt-menu
  categories ("Large Carnivores") is read as the game reads it. When an
  entry still looks odd, the model may simply be unused by the mod, or the
  mod may be unfinished.
- **Do not guess with unfamiliar models.** Leaving a skin unanswered is
  better than placing it in the wrong species. Nothing is inferred from file
  names; a suggestion is never applied for you.
- **"Do not use in this modpack" is a decision, not "unsure".** It writes
  `menuSlot = -2`: the animal is never picked from the hunt menu and never
  spawns. To decide later, leave the skin unanswered.
- **Mixing mods is allowed.** Putting a skin of one mod in a species of
  another mod, or in a different animal of its own mod, is explained in the
  Fix window before you apply it (and as a note on the Add window's row), not
  forbidden: it can be what a modpack wants. A species that already uses the
  skin's model cannot take it again (the model paths are compared with
  repeated slashes collapsed); Apply is disabled and the reason shown.
- **An emptied dinosaur leaves the hunt menu.** When your answers move its only skin elsewhere, leave all its
  skins out or stop it being picked, the build hides its menu entry. An animal moved into it keeps it listed.
- **Saved answers are never rewritten.** "Answers to check" lists saved
  placements that mix sources or animals or repeat a model, and an identity
  answer that picks an animal otherwise than its own mod declares is listed
  there too, naming both menu entries, and shown as a warning in the preview.
  It is a caution, not an error: overriding a mod's menu can be intended. Change one in the skin's Fix window if it is not what you
  meant.
- **Not every entry is a defect.** "Skins with issues" lists what needs your
  decision: a probable skin the mod does not declare, a skin you took out of
  an entry, a model your own entry still needs a template for, a lost ID. A
  model that no entry of its mod uses is optional content: the original game
  never spawns it, so leaving it is faithful. These are listed apart under
  "N unused models in <mod> (optional)", closed by default, not counted in the
  red "!" and not flagged in the tree; "Place…" opens the Fix window for one
  you want. A model you left out with "Do not use" is not listed at all; the
  list notes how many models the recipe leaves out.
- **One cause, one row.** Candidates the registry matches to the same
  species sit under one line saying so, skins a build moved into one species
  likewise, and a model-only candidate for a file a probable skin of the same
  mod already names is that skin's model, not a second entry (the paths are
  compared by the game's rules: case and repeated slashes do not matter).
  Grouping only arranges the list. Each skin keeps its own answer, a
  suggestion is never applied, and nothing is inferred from file names, rigs
  or trophy groups.
- **Answers for a mod you removed are kept.** The preview says once per mod
  "N answers kept for <mod>, not in this recipe".
- **Field Guide class.** An ambient or aquatic species has a "Field Guide
  class" picker, for the animals the guide files wrongly. By default ("From
  the game") land ambients (AI 1 to 9) and water animals worth no points are
  listed from the start, and water animals and waders (AI 30 to 34) worth
  points are aquatic dinosaurs: found first, and counted on their maps. So a
  wading Brachiosaurus can show as aquatic and a scoreless swimmer as
  ambient wildlife. The recipe keeps your choice:
  ```toml
  [[settings.species.class]]
  species = "genesis:aquatic:models/fish/fish.car"   # the species ID
  guide = "aquatic"                                  # or "water_ambient", "ambient"
  ```
  | `guide` | Heading | Listed | Filter | Map's aquatic count |
  |---|---|---|---|---|
  | `aquatic` | AQUATIC | once found | aquatic | yes |
  | `water_ambient` | AMBIENT WILDLIFE | from the start | aquatic | no |
  | `ambient` | AMBIENT WILDLIFE | from the start | ambient | no |

  Only the Field Guide changes: AI, spawns, score, trophies and your record
  do not, and animals found before stay found. It needs the species registry
  active and a new build (consoles: build and copy the game again; for now a
  recipe with add-ons only gets no species answers on consoles). An answer
  on a huntable animal, or for a species no longer in the recipe, does
  nothing; the preview notes say so and the recipe keeps it. The built game
  keeps the answers in `HUNTDAT/_GUIDE.TXT`: an older app ignores it and shows
  the game's own classes, with everything else as before. An older launcher
  drops the answer when it saves the recipe.
- **Radar dots.** Each skin row has a "Radar dot" picker (the game's own, a
  colour of your choice, or no dot), and each dinosaur has "Always show on
  radar" and "All skins have same radar colour". With the last ticked, every
  skin's dot takes the colour of the dinosaur's default skin (the game's, or
  the one you set on that skin) instead of its own, such as an albino's
  purple; whether a skin shows, and its "?", stay its own, and a tracker hit
  keeps the tracker's colour. The other skins' colour pickers are then
  greyed. The recipe keeps it on the species:
  ```toml
  [[settings.species.radar]]
  id = "anachronous:menu:aerosteon"   # the species ID
  same_color = true
  ```
  It needs the species registry active and a new build. It acts in games
  that use the Modder's Edition `_RES.TXT` dialect, where skins carry radar
  colours, on the PC, Android, 3DS and Wii U maps alike.
- The `dhc-os*` recipes in `recipes/` are experimental; their species
  answers are not verified references.

> **Work in progress.** The `dhc-os` and `dhc-os-exp` recipes are not
> released yet. Their answers are still being checked, and they will be
> published once they are ready. Until then, treat them as examples of the
> manager's workflow, not as a modpack to install.

### Field Guide pictures for skins
The Field Guide shows each skin it lists as a picture. On the 3DS and Wii U
pictures are all it shows. For a skin, the guide uses the first of these it
finds:
1. **A picture you ship for the model:** a TGA named like the model, in
   `MENU/PICS/SKINS/` of your mod (`DINOS/VELO_ALB.CAR` ->
   `MENU/PICS/SKINS/VELO_ALB.TGA`). Make it like a menu picture (357x208,
   16, 24 or 32 bits, RLE or not). A combined standalone's pictures apply to
   its own models (those under its folder) first.
2. **The menu picture drawn for the model:** a menu entry's `DINOn.TGA`
   belongs to that entry's default skin only. When a recipe places your
   animal in another species as a skin, its own menu picture goes with it.
   The entry's other skins never borrow it.
3. **A picture drawn from the model**, as for roaming add-ons in the menu.

The same pictures are used for species the hunt menu does not list (secret,
aquatic and ambient animals) when you ship one for the model. A build
copies each picture to `HUNTDAT/MENU/PICS/SKINS/<model key>.TGA` (the
model's path with `/` as `_` and no `.CAR`), where every platform reads it;
a file that is not a readable TGA is left out with a warning.

## Playing with mods
```
cd pc-ver
cargo run --release -p c2-pc -- play ../source/c2-original --mod ../source/mods/MyMod --mod ../source/mods/Other
```
Mods load in the order given (a mod is moved after any mod it `requires`).
The combined game is built in the data directory
(`~/.local/share/c2rs/packs/<mods>/`), linking to your files rather than
copying them; your game and mod folders are never written. Its
`MERGE_REPORT.md` lists the load order, every conflict and who won, every
`_RES.TXT` change and every file taken from a mod.

To build a combined game folder somewhere else:
```
cargo run --release -p c2-pc -- mod build MOD_DIR... --base ../source/c2-original --out DIR
```

## Script mods (Lua)
Builds with the `lua` feature (the release bundles and the Android app) run **script mods**: Lua 5.4
scripts of script API 1, the shared core of The Herbivores Project's scripting API, which both of its
editions implement (C2RS is its Classic edition; the HD edition's modding guide describes the same
functions and events). A script mod is a folder with `main.lua` and usually a `mod.json`:
```json
{ "name": "My mod", "version": "1.0", "games": ["c2"], "main": "main.lua", "api": {"script": 1} }
```
```
cargo run --release -p c2-pc --features lua -- play GAME --script-mod MY_MOD   # repeat for more
```
`c2-pc hunt GAME/HUNTDAT/AREAS/AREA1.MAP --script-mod MY_MOD` starts a hunt on that map at once, to
try a mod quickly. On Android, put each script mod's folder in `scripts/`, beside `addons/`. With the
launcher on the PC, put it in `scripts/` in the data folder (`~/.local/share/c2rs/scripts`,
`%APPDATA%\c2rs\scripts`, `~/Library/Application Support/c2rs/scripts`): Settings shows whether each
loads, and Play runs those that do. Without a script mod no Lua runs.

- Each mod has its own globals and its own copies of the API tables. There is no `io`; `os` has only
  the clock and dates; `load` takes only text; `require` loads the mod's own files (`"@id/name"`: a
  file of another enabled mod). A call into a mod that runs for more than 3 seconds, an error, or
  Lua memory past 128 MB (all mods together) stops that mod, with the file and line in the log; the
  game keeps running.
- `timer.after`, `timer.every` and `timer.now` count game time: 10 ms per tick of the simulation, in
  the menus and in hunts, none while the game is paused. A timer fires on the tick its time is
  reached, and `math.random` is seeded from each hunt's seed.
- The events a script may change or cancel (`hit`, `creature_damage`, `player_damage`,
  `player_death`, `noise`, `call`, `weapon_change`), and `shot` and `trophy`, run inside the tick at
  the moment the game decides them; the game reads their writable fields and `e.cancelled` back.
  `spawn` and `kill` fire right after the tick they happened in. A creature a handler removes stays
  in place until the tick is over.
- `world` in the script API is the API's own namespace for the hunt's creatures and species (`world.spawn`,
  `world.count`, `world.species` ...). It is not `HUNTDAT/_WORLD.TXT` (the per-map rules) and not a
  [World](#worlds-map-groups) (a map group).
- Positions and headings are in the shared world frame: `x` from 0 to 262144, `z` from 0 to -262144,
  128 units to a metre, yaw in degrees with 0 along -z and 90 along +x.
- Species ids are the game's `_RES.TXT` names in its namespace: `c2:t-rex`, `c2:velociraptor` (Ice
  Age: `iapc:`); bare names work too. `world.species()` lists them. `game.id()` is `c2`, `iceage-pc`,
  `dinohunter-apk` or `iceage-apk` (the mobile games, built from an APK); `game.edition()` is
  `classic` (the HD edition's is `hd`).
- `mod.json`'s `games` is shown in the log but not enforced. `"api": N` (the HD edition's API
  numbers) runs up to 8; `"api": {"script": N}` up to 1.
- Each mod keeps its data in a folder of its own, `moddata/<id>/` in the data directory: `save.json`
  (`mod.save`), `settings.json` (`mod.setting`) and `data/` (`mod.writeData`): at most 16 MB a file,
  and 64 MB and 1000 files in `data/`. The mod id is its folder's name, with anything but letters,
  digits, `-`, `_` and `.` turned into `_` (at most 64 characters), trailing dots dropped, and a `_` in
  front of a name Windows reserves (`CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9`, also
  before a dot). Two mods whose ids differ only in case are the same mod (one folder on Windows and
  macOS): the second does not run. A file a mod names, and a link in its folders, must stay inside its
  own folder or its data folder.
- The 3-second limit counts Lua instructions, so it cannot stop a single long call into Lua's C
  library: a `string.find`, `match`, `gmatch` or `gsub` pattern that backtracks without end on a
  long string freezes the game until it is done. Keep patterns simple on long or untrusted text.
- So that no mod can hang the game or stop the others: an `xpcall` handler does not run once the
  3 seconds are up (the error goes on), a metatable cannot have `__gc` and a file cannot declare a
  `<close>` variable (Lua runs both where the limit cannot stop them; `<const>` is fine),
  `events.off` and `timer.cancel` stop only the mod's own listeners and timers, `events.emit`
  fires a mod's own events but not the game's (`hit`, `kill` ...), and `mods.reload()` is ignored
  while the mods load. A printed line keeps its first 4 KB, and `json.encode`, `mod.save` and
  `json.decode` stop at 16 MB of text.

How C2RS's rules meet the API:
- `hunt.rules` and `hunt.balance` change the game's own numbers: `relocateDelay` is the teleport's
  cooldown, `evacuateDelay` the wait after confirming the exit, `scoreMultiplier` the hunt's score
  factor, `unlicensedScore` the share an animal that is not a target scores (the original's 0.5),
  `comboBonus` the 0.1 each earlier kill adds, and the `bonus*` rules the score changes with
  camouflage (-15 %), cover scent (-20 %) and the tranquilizer (+25 %); `bonusNoRadar` is how much
  more a kill without the radar is worth (the radar takes 30 % away), at -99 % at least. Changed
  rules, species and `player.maxHealth(n)` last until the scripts unload: later hunts start with
  them. Unloading or reloading during a hunt undoes them in that hunt too, with fights, teams,
  armor, `canKillHunter`, god mode and the call's species; credits, health and positions stay.
- The game counts health and points in whole numbers, so `player.maxHealth(n)` and a species'
  `health` go up to 1,000,000, `scaleMin` and `scaleRange` to 100, and a kill is worth at most
  1,000,000 points either way (a `trophy` handler's `points` too). `hunt.balance` and `hunt.rules`
  take finite numbers only, and so do creature and species fields. Other values are held in range
  as they reach the game: fog distances to 1,000,000 units, strike points and sound positions within
  four map widths, radii, carry heights and the follow camera's distance within one, HUD offsets to
  100,000 pixels, a creature's sense factors to 100, its bleeding to an hour, a skid to a minute and
  its direction to -1..1 each way, a creature's `scale` to 100 (as `scaleMin`), and a kill camera's
  heights and distances to 20,000 units.
- Unloading or reloading also takes back a hunt's creatures from script control (their speed,
  senses, `tame`, `ai = false`), `world.invisible` and `world.frozen`, a locked wind, the weather,
  hidden or moved HUD parts, the ambient sounds' volume and the game's speed.
- `player.addCredits(n)` returns the new total, or false where there are no credits to change (the
  settings over a hunt: that save is the hunt's).
- A kill scores at once, as in the original: `trophy` fires then (its `points` are the credits) and
  `hunt.trophies()` lists the hunt's scored kills. `hunt.credits()` are this hunt's.
- There is no supply ship: `hunt.supply()` is always `none`, `hunt.resupplies()` a number scripts
  may keep (0 at the start of a hunt) that nothing spends, and the resupply rules are kept but not
  used. Teleports are not counted: `hunt.relocations()` is nil.
- Creature fights (`world.fights`) are C2RS's predation: on, a hunt without its own predation
  settings gets carnivores hunting prey and cheaper carnivores; off, the game's own settings wait
  aside. Creatures of two teams (`c.team`) fight whatever their species, also on a map with one
  species. A kill bite is `creature_damage` with all the victim's health; less leaves it alive.
  While no script listens for `creature_damage` and no creature has armor, bites land in the herd's
  step as without scripts (the kills are still counted). A creature cannot target itself. A bite's
  kill and damage count (`c.kills`, `damageDealt`, `damageTaken`, the `kill` event's killer) once it
  has landed, as applied: a `creature_damage` handler that kills the attacker, turns it away or turns
  fights off leaves the victim alive and nothing counted.
- Species writes (`health`, `mass`, `size`, `radius`, `score`, `smell`, `sight`, `hearing`,
  `scaleMin`, `scaleRange`, `dangerous`, `radar`, `scannable`) act on the hunt's species; `huntable`
  and `flyer` follow the species' AI.

- The weather belongs to the hunt's map, and nothing changes until a script calls `weather.*`.
  The presets are made from the map's own sky, so a night map stays a night map; fades and random
  lightning count game time. C2RS's maps have no fog distances of their own: the map's `fogStart`
  and `fogEnd` are where the view's fog is (VIEW RANGE), `viewDistance` how far it draws. C2RS has
  no sun colour: the map's `sunColor` is a light by the time of day, and `sunColor`, `shadowColor`,
  `skyPlaneColor` and `cloudsSpeed` act as factors on the game's own lighting, creature shadows,
  sky and clouds. Rain, snow, the cloud cover, bolts and thunder are drawn and heard for scripts
  only; a mod's `rain.wav` and `thunder.wav` replace the sounds the game makes for them. A fog
  volume made poisonous hurts as the map's own do, from the hunt's next tick. The wind has no target in C2RS (`targetYaw`
  and `targetSpeed` are where it is), and `world.wind.locked` lasts for the hunt.
- A tick takes at most 4 strikes (`weather.strike` returns nil for more) and 256 thunders on
  their way; a frame draws at most 16 new bolts and plays at most 16 thunders and 64 script
  sounds (`sound.play` and `sound.playAt` return false for the rest), and only while the game
  has a free voice (16 sounds at once, as in the original).
- `hud` knows the HD edition's parts (`menu`, `health`, `ammo`, `credits`, `compass`, `trophy`,
  `survive`, `evacuation`, `keyhints`, `binoculars`) and C2RS's own (`wind`, `map`, `call`,
  `crosshair`, `breath`, `kill`, `hardcore`, `touch`, `lights`); `hud.elements()` lists them.
  `credits` has no part here. `hud.openMenu()` opens the exit prompt, as Esc does.
- `sound.play("x.wav")` finds the file by name in the mod's folder (any subfolder), then in the
  other script mods', then among the game's `HUNTDAT/SOUNDFX`; 8- or 16-bit PCM WAV files. A file
  is read and decoded once, whatever name found it (64 MB of files and of decoded sounds are kept,
  16 MB each on Android, the oldest go first; a sound that decodes to more is decoded for each
  play), and again after a reload. Only a file counts: a folder of that name, or a file over 16 MB,
  is passed over for the next mod's. Each mod's subfolders are listed once, so a file added there
  later is found after a reload.
  `sound.ambience` changes the area's ambient loop and its random sounds only.
- Keys have SDL's names (`A`, `F5`, `Space`, `Return`, `Left Shift`, `Keypad 0`, `Up`). Scripts
  see a key before the game: one a `key` handler cancels, or that a `keys.bind` function takes
  (anything but `return false`), the game does not see until it is released. Escape is the
  exception: scripts see it, but the game always does too (pause, the exit prompt and the settings
  from it, back in the menus; C2RS has no settings key of its own). Controller buttons do not come
  as keys. `keys.binding` gives the player's keys for `forward`, `back`, `left`,
  `right`, `run`, `jump`, `fire`, `binoculars`, `weapon`, `call`, `map`, `zoom`, `slot1`-`slot6`,
  and C2RS's `strafe`, `crouch` and `nextcall`.
- `game.timeScale` speeds up or slows the hunt (and its game-time timers), not the menus. C2RS
  has no table of its texts: `game.text` returns what scripts set with `game.setText`, and the
  screen keeps the game's own.
- Creatures: `speed`, `moveSpeed`, `turnSpeed`, `animSpeed`, `sight`, `smell`, `hearing`, `tame`
  and `ai = false` change what C2RS's AI does for that creature; `tint`, `visible`,
  `cameraDistance`, `c:follow` and `c:screen` come from the drawing; `fightMode` is predation's
  (`attack`, `charge`, `flee`); `locked` is always false. Species fields C2RS has no use for
  (`bloodColor`, `trophyPose`, `animSets`, `hunterModel`, `charge`, `chargeWhen`) are kept and
  read back; the T-Rex AI keeps its own speeds.
- `world.trace` inside a tick event (`hit` ...) sees the ground, water and objects, not the
  creatures. `world.randomPoint` with a `zone` finds nothing (C2RS has no zones).

All of script API 1 is there: every function, field, method and event of
`crates/c2-script/conformance/script-api-1.json`. `cargo test -p c2-script api_coverage` looks up
each function, field and method in a running mod, checks each event's name against the events the
runtime fires, and checks the counts (160, 152, 34 and 18).

A conformance test (a script mod that prints `TEST PASS` / `TEST FAIL` lines and then `TEST DONE`)
runs headless, alone and with a fresh save folder, from the main menu or (`--hunt`) in a hunt on the
game's first map:
```
cargo run --release -p c2-pc --features lua -- script-test TEST_DIR GAME [--hunt]
```
It prints the mod's lines and exits with code 1 when a check fails, the mod stops, or no
`TEST DONE` comes within 60 seconds of game time (`--timeout SECONDS`).

## More than 254 kinds of object in an area
An area made for this engine can go past the `.MAP`'s 254 kinds of
object with two side files beside it, `AREAn.OBX` and `AREAn.RSX`,
which the original engines never open. Make the extra objects in copies
of the area with any map editor, then join them:
```
cargo run --release -p c2-pc -- area-layers AREA2.MAP --layer AREA2B.MAP --layer AREA2C.MAP --out DIR
```
and ship the two files from `DIR` in the mod's `HUNTDAT/AREAS/`. Details
in [EXPANSION.md](EXPANSION.md) ("More objects per area").

## Balance files
Prices and scores of your own, over any game (the launcher's Balance tab
writes one; add-on weapons are often too cheap next to the others):
```toml
start = 500                 # a new hunter's points

[[animals]]
name = "Manospondylus"      # the menu's name; the second "Raptor" is "Raptor #2"
price = 400                 # roaming add-ons have no price of their own
score = 45                  # basescore

[[weapons]]
name = "MP5 SD"
price = 180

[[areas]]
name = "Fort Ciskin"
price = 40
```
Only what you list changes; names the game doesn't have are skipped.
`c2-pc balance GAME [--overlay DIR] [--mod DIR]...` prints every current
value in this form. `c2-pc play ... --balance FILE` and
`c2-cook ... --balance FILE` apply it: the rewritten `_RES.TXT` /
`_MENU.TXT` / `.c2map` files go in a layer over the game, never into your
folders.

## How mods are combined
- **Files:** the last mod that provides a file wins. Two mods providing the
  same file is reported as a conflict.
- **`_RES.TXT`:** merged entry by entry, not as a whole file, so two mods can
  each change a different dinosaur or weapon. Entries are matched by `name`.
  A changed entry modifies that slot; an entry renamed in place (a T-Rex slot
  that now holds a different animal) replaces the slot, because saves and the
  menu refer to dinosaurs by position; anything else is added. `prices` lines
  are matched by key and position. Two mods changing the same entry
  differently is a conflict; the later mod wins.
- The merged `_RES.TXT` is written in a normalised layout (comments dropped).
- **Build everything in one step.** An add-on is read against the base game
  it was made for, so give all add-ons together over that game (`--mod A
  --mod B`, or one recipe). A folder already built with add-ons, or combined
  from standalone games, takes no further add-ons: it does not record where
  the base game's entries end, so a new weapon or animal would replace one
  already there. `c2-pc` and `c2-cook` refuse and say how to build instead.
  `--overlay` copies files over a game as they are, built or not.

## `mod.toml`
Optional. Without one, the manifest is inferred. To see (or save) the
inferred one:
```
cargo run --release -p c2-pc -- mod detect MOD_DIR --base ../source/c2-original           # print
cargo run --release -p c2-pc -- mod detect MOD_DIR --base ../source/c2-original --write   # save MOD_DIR/mod.toml
```
`--write` is the only command that writes into a mod folder, and it refuses
to overwrite an existing `mod.toml`. Fields (all optional):

```toml
[mod]
id = "example-raptors"          # default: from the folder name
name = "Example Raptor Pack"
version = "1.0"
authors = ["Original Author"]
source_url = "https://example.com/mod-page"

[files]                         # empty = detect against vanilla
adds = ["HUNTDAT/NEWRAPTOR.CAR"]
replaces = ["HUNTDAT/MENU/MENUM.TGA"]

[res]                           # informational; the merge reads _RES.TXT itself
adds_dinos = ["newraptor"]
modifies_dinos = []
adds_weapons = []
modifies_weapons = []

[deps]
requires = ["other-mod-id"]     # must also be loaded; loads first
conflicts = ["bad-mod-id"]      # refuse to load together

[engine]
features = []                   # reserved for exe-patch features
```

## Recipes
A recipe (`recipes/*.toml`) names each mod with its credit, URL and the
SHA-256 of every file it uses, plus the load order, explicit conflict winners
and optional text patches of our own.

The complete format, every key, which tool applies what and troubleshooting are in
[RECIPES.md](RECIPES.md); this section summarises.

The format, with made-up mods and hashes (`recipe new`, below, writes a real
one):
```toml
[recipe]
id = "example"
name = "Example pack"
version = "0.1"              # your pack's version: free text, never compared
schema = 1                   # the recipe file format; missing means 1
base = "c2-vanilla"          # checked against bases/c2-vanilla.toml

[[mods]]
id = "example-raptors"
credit = "Original Author"
url = "https://example.com/mod-page"
# folder = "Raptor Pack v2"  # optional: the folder name under --mods
files = { "HUNTDAT/VELO2.CAR" = "sha256:0000000000000000000000000000000000000000000000000000000000000000" }

[[mods]]
id = "example-textures"
credit = "Other Author"
url = "https://example.com/textures"
files = { "HUNTDAT/MENU/MENUM.TGA" = "sha256:0000000000000000000000000000000000000000000000000000000000000000" }

[load_order]
order = ["example-textures", "example-raptors"]

# Both mods could provide the same file; this one picks the winner.
[[resolve]]
path = "HUNTDAT/MENU/MENUM.TGA"
winner = "example-textures"

# A _RES.TXT entry changed by two mods: keep one mod's version.
# [[resolve]]
# entry = "characters:Velociraptor"
# winner = "example-raptors"

# Our own small edit, applied after merging (a unified diff, path relative to
# this file).
# [[patches]]
# target = "_RES.TXT"
# patch = "patches/example/res-balance.patch"
```

```
# You: make a recipe from mods you have (pins every file they use)
cargo run --release -p c2-pc -- recipe new MOD_DIR... --base ../source/c2-original --id my-pack --out ../recipes/my-pack.toml
# Anyone: download the listed mods into one folder, then
cargo run --release -p c2-pc -- recipe verify ../recipes/my-pack.toml --base ../source/c2-original --mods DOWNLOADS
cargo run --release -p c2-pc -- play ../source/c2-original --recipe ../recipes/my-pack.toml --mods DOWNLOADS
```
`verify` finds each entry by its `folder` hint, a folder named like its id, or
the folder whose files match the most hashes, and lists every missing or
different file with the URL to get it. It checks the base game and file hashes
only: a recipe that passes can still fail to build (an id in `load_order` that
no mod has, a missing patch file, a weapon restriction naming no weapon), and
`verify` does not report unknown keys. Run `recipe build` to check the rest.

An add-on is installed from its listed files only. An overlay or standalone game
is used as a whole folder; the listed files are the ones checked.

`[recipe] schema` is the recipe file format, an integer (missing means 1). Set
3 for a lock on blood or the death animation; 2 for species scores, rarity,
cross-mod links, merges, or a skin placed in another mod's species, left unused,
or given its own entry from a template; otherwise 1. The launcher writes it for
you. A recipe with a newer schema than the build supports is refused with both
numbers named. `[recipe] version` is your own version of the pack, free text
that is never compared. `recipe build`, `recipe preview`, `play --recipe` and
`c2-cook --recipe` warn about each key they do not read (a mistyped
`max_distnace` shows up this way); `[[variants]]` refuses unknown keys. A
top-level `[missions]` table is reserved: accepted, reported as not
implemented, and ignored. Missions are written as
[`[[settings.world.missions]]`](#missions).

The launcher lists only recipes that load. If an instance disappears after a
hand edit, drop the file on the launcher window to see the error. The complete
format is in [RECIPES.md](RECIPES.md).

The launcher saves a recipe by editing the file in place: comments, key order
and blank lines stay as written, a changed value keeps the comment beside it,
and a removed entry or section goes with the comments inside it. Keys the build
does not read are not kept when it saves.

Building a recipe also checks its settings and warns, without changing the
build, about values outside their range (they are clamped), names the built
game does not have (areas, animals, weapons; those entries are skipped) and
features the target platform lacks (for example variant cards on the 3DS and
Wii U). Each warning names its key, for example
`settings.balance.animals[1].name`.

A recipe can also hold the choices made for its game, so the launcher's
Instances tab can rebuild it later exactly as it was:
```toml
[settings]
menu = "mobile"              # mod, original, ice-age, mobile, game:<standalone id>
three_ds_target = "o3ds"     # or n3ds

[settings.pictures]          # auto (default), pc or mobile
scope = "mobile"

[settings.tuning]            # auto: the phone's only on an APK base alone
shotgun = "pc"
```
An unset `menu`, `three_ds_target` or `ice_age_title` keeps the launcher's
current choice. Unset `offer_survival`, `advanced_dhc_ui`, `pictures`, `tuning`
and balance mean off, automatic or no changes.

These choices (and `[settings.balance]`) are applied by the launcher. `c2-pc`
and `c2-cook` do not read them from a recipe: pass `--balance FILE` and
`--offer-survival` to `c2-pc play` or `c2-cook`, and `--target` to `c2-cook`.
`recipe build` does not apply a balance file.

`c2-cook --recipe` also leaves out weapon restrictions and species answers. This
includes a 3DS or Wii U build, made in the launcher, of a recipe without
standalone games. To keep them, build the game with `c2-pc recipe build` and
cook the built folder with `--game`.

The launcher lists every recipe
under `recipes/`, any folder deep. `recipes/instances/testing/` is ignored
by git, for your own.

### Advanced Dinosaur Behavior and AI

An advanced instance setting (launcher: the recipe editor's Advanced tab)
for animal behavior beyond the original game. Every part is opt-in; with
none turned on the animals behave exactly as in the original. Predation,
awareness and creature behavior (archetypes, senses, friends and foes),
below, are the parts implemented today. The planned parts (herds, the
remaining predator capabilities, needs and migration, player trust, auto
mode) are specified in [BEHAVIOR.md](BEHAVIOR.md).

#### Predation (carnivores hunt herbivores)

Off unless the recipe turns it on. Not part of the original game, and
experimental everywhere: on maps where many animals spawn close together,
chases and fights pile up and get chaotic. It is tested on PC; on the 3DS,
Wii U, Android and VR it may also cause lag or game-breaking bugs.
```toml
[settings.predation]
enabled = true
priority = "prey"            # "hunter" (default): animals only while not after you;
                             # "custom": per animal, see prefers_hunter
carnivore_fights = true      # carnivores hunt carnivores at least 10% cheaper
apex = "T-Rex"               # one animal above every other; the rest by price
# chain = ["T-Rex", "Spinosaurus", "Velociraptor"]   # or the whole order, top first

[[settings.predation.animals]]
name = "Velociraptor"
scavenger = true             # eats once from dead herbivores it senses, then runs

[[settings.predation.animals]]
name = "Triceratops"
diet = "herbivore"           # or "carnivore"; omitted: from its AI
defensive = true             # charges carnivores below it for 5-10 s
prefers_hunter = true        # with priority = "custom": goes for you before other animals
```
- `priority = "custom"`: an animal with `prefers_hunter` acts as under `hunter`, the rest as under
  `prey`. It is a preference: a carnivore that cannot walk straight to you (water, a cliff or a
  boulder in the way) does not hold off prey that is near.
- The food chain is the hunt-menu price (with any balance edits), unless
  `apex` or `chain` is given. Animals not in `chain` rank below it, by price.
- A carnivore hunts herbivores at or below it. Within 10% of each other, the
  cheaper carnivore backs off; at the same price they ignore each other
  (so do two unpriced ones, such as roaming add-ons). Two after one prey:
  the clearly higher one, else the closer one.
- Animals notice each other by their own sight, smell and hearing values, so
  keen prey can run before a predator sees it. Prey runs from a predator
  that is after it, or one ready to hunt nearby (16 cells); one that is
  eating, resting or chasing something else scares it only within 4 cells.
- A predator eating a kill stops when it is shot, hears a shot or notices
  the hunter.
- A carnivore swimming when it kills does not eat. It bites once, if its model
  has a bite clip that works in water, and swims on; the body sinks and is not
  scavenged. A swimming scavenger bites once at a body it reaches and leaves.
  A bite clip is one named `bite`, `chomp` or `attack` (`att`, `atk`) that is
  not a leap, or the T-Rex's kill clip (`Tx_kill`). The original's other
  carnivores have none. A Modder's Edition animal needs the clip listed
  in its `_RES.TXT` entry (`jumpAnim`, a kill type's `eatAnim`, any other).
- A body left by a predator is not a trophy and scores nothing. After a
  minute, once you can't see it, it comes back as a new animal of its kind
  somewhere out of sight, so the map's population stays the same. Animals
  you kill don't come back.
- Names are `_RES.TXT` names, case ignored. The built game gets
  `HUNTDAT/_PREDATION.TXT`, which every platform reads; survival and the
  trophy room ignore it.

#### Awareness (suspicion, investigating, searching)

In the original an animal is either calm or alarmed, and an alarmed one
knows exactly where the hunter is for as long as the alarm lasts. Awareness
(experimental; PC and Android) puts states in between. It is off unless the
recipe turns it on, and Play Vanilla leaves it out.

```toml
[settings.behavior.awareness]
enabled = true
suspicion = 160          # half-notices up to this percent of its alarm threshold (100-300; default 160)
investigate_after = 2    # seconds of suspicion before it comes to look (0-30; default 2)
search = 20              # seconds a predator searches; the longest a look lasts (0-300; default 20)

[[settings.behavior.animals]]
name = "Velociraptor"
search = 40              # unset keys inherit the global value, then the default
```

Per-animal values share the `[[settings.behavior.animals]]` list with
creature behavior (below). Recipes that kept them in
`[[settings.behavior.awareness.animals]]` still load and are saved in the
new place.

- **Suspicious:** a calm animal whose sight or smell comes close to its
  alarm threshold, without reaching it, half-notices the hunter. Standing
  up, moving closer or the wind turning can still alarm it outright.
  `suspicion = 100` turns this off for an animal.
- **Investigating:** after `investigate_after` seconds of that, it walks to
  where it noticed him. A herbivore stops 12 cells short; a carnivore goes
  all the way. It is still calm: a look ends when it gets there or after
  `search` seconds.
- **Pursuing:** alarmed, as the original. A carnivore chases the hunter
  while it can see or smell him. When it cannot (he is behind cover, or too
  far), it runs to where it last sensed him.
- **Searching:** there, or after 8 seconds without sensing him, it works
  round that place in widening steps, 3 to 10 cells out. Sensing him again
  resumes the chase; after `search` seconds it gives up and calms.
- **Crouching** (stealth crouch) makes the hunter harder to notice only
  until he is noticed. An alarmed carnivore's senses are tested as if he
  stood, so crouching never ends a chase or a search; breaking its line of
  sight does.
- A shot heard by an alarmed animal moves its idea of where the hunter is
  to where the shot came from.
- The big land animals take part: the stock herbivores and carnivores, and
  a Modder's Edition game's hunting AIs and T-Rex. Ambient animals, fish,
  flyers and brachiosaurs, and a survival wave's animals, behave as before.
- Names are `_RES.TXT` names, case ignored. The built game gets
  `HUNTDAT/_BEHAVIOR.TXT`. The 3DS, Wii U and VR do not read it yet.
- With creature behavior on, an animal's `investigate` and `search`
  capabilities (below) can switch the look or the search off for it; an
  animal without `search` calms when it reaches the place it lost the
  hunter.

#### Creature behavior (archetypes, senses, friends, foes, herds and the hunter)

Per-animal behavior on top of the original AIs (experimental; PC and
Android). Off unless the recipe turns it on; Play Vanilla leaves it out.
An animal with nothing set behaves as the original.

```toml
[settings.behavior]
enabled = true

[[settings.behavior.animals]]
name = "Velociraptor"
archetype = "pursuit_predator"
capabilities = { scavenge = false }        # explicit switches beat the archetype's
senses = { sight = 1.2, hearing = 1.5, smell_range = 30 }
friends = ["Velociraptor"]
foes = ["Gallimimus"]

[[settings.behavior.animals]]
name = "Parasaurolophus"
archetype = "herd_grazer"                  # herd, juveniles and circle on
juveniles = ["Para Juvenile"]              # species that are its young
juvenile_scale = 85                        # its members under 85% of its largest size are young
hunter = { eligible = true, time = 300 }   # quiet company makes it trusted, then friendly
```

- **Archetypes** are named sets of default capabilities: `grazer`,
  `herd_grazer`, `defender`, `pursuit_predator`, `pack_hunter`,
  `ambush_predator`, `apex`, `ice_age_grazer`, `ice_age_predator` (the
  table is in [BEHAVIOR.md](BEHAVIOR.md#archetypes)). An archetype never
  changes what the animal eats or which AI it runs.
- **Capabilities** in effect today: `investigate` and `search` (need
  awareness on), `scavenge` (eats from herbivore bodies, as predation's
  scavenger tag), `defend` (a herbivore charges carnivores below it and
  its foes, as predation's defensive tag), and the herd capabilities
  below. A value is resolved as: the animal's explicit switch, then a
  predation tag, then the archetype, then the original behavior. The other
  capability names (`stalk`, `ambush`, `listen`, `hesitate`, `retreat`,
  `needs`) are kept for later phases and do nothing yet.
- **Senses** multiply the animal's own `_RES.TXT` sight, hearing and smell
  (0.25 to 4; above 1 it senses farther) and can cap how far each reaches,
  in cells (1 to 255). They apply to noticing the hunter, to hearing shots
  and calls, and to predation's sensing of other animals.
- **Friends** are never hunted, charged or fled from, and an animal shares
  the alarms of the friends it lists (it runs when they run). **Foes** are
  hunted by a carnivore, charged by a defensive herbivore and fled from by
  other herbivores, even with predation's food chain off. A listing applies
  only to the animal that lists it.
- **Herds** (`herd`): animals of one species, of two species that list
  each other as friends and both herd, and an animal's listed juveniles,
  form a herd when they are within 16 cells of each other. Members wander
  near their leader's goal, a lone member walks over to the nearest kin
  within 48 cells, and an alarm (the hunter, or a predator with predation
  on) reaches every member within 16 cells, so the herd runs together.
  Dialect packs keep their own leader and alarms and take no part.
- **Juveniles** (`juveniles`, with `herd`): the species in `juveniles`,
  and with `juvenile_scale` (10 to 99) the animal's own members under that
  share of its largest size, are its young. Young herbivores keep near an
  adult and, when alarmed, run to behind it, away from the threat.
- **Circle defense** (`circle`): when a threat comes within 30 cells of a
  herd's young, its adults walk a ring round them (the young walk a small
  ring inside) instead of running. The ring breaks into flight, and a
  defender's charge, when the threat comes within 11 cells, an adult dies
  or is wounded, or 20 seconds pass; the herd then waits 30 seconds before
  ringing again. The original herbivores have no guard pose, so they walk.
- **Coordinated pursuit** (`coordinate`, carnivores with `herd`):
  packmates take up each other's attack on the hunter, share prey instead
  of leaving it to one predator, and close in from different sides.
- **The hunter relationship** (`hunter`): how the animal stands toward
  the hunter. `start` is `wary` (the original, default), `trusted` or
  `friendly`. With `eligible = true`, crouching quietly 6 to 24 cells
  from it (not running, no shots or calls, the animal calm) for half of
  `time` seconds (10 to 3600, default 300) makes it trusted, and for all
  of it friendly. A trusted animal is not alarmed by a crouched hunter
  nearby and keeps 10 to 20 cells from him; a friendly one is not alarmed
  by him standing or walking either and keeps closer (8 to 14). Running,
  shots and wounds alarm both as usual. A shot it hears, a call, or
  standing up or running inside 6 cells applies `reset`: `reset` (back to
  its start level, default), `pause` (progress kept) or `decay` (a quarter
  of `time` lost). Hitting or killing it or a herdmate makes the herd
  hostile for the rest of the hunt: wary, never trusting again, and quicker
  to notice you. A carnivore takes part only with `predator_ok = true`.
  Kills score as usual. A trusted herd leader brings its herd along; the
  followers keep to the herd.
- The launcher shows a guessed archetype beside each animal, from its AI;
  it is only used if you pick it. Validation warns about unknown names,
  archetypes and capabilities, a name listed as both friend and foe, a
  friend that lists the animal as a foe, friends one of which hunts the
  other on predation's food chain, an animal listed as its own juvenile,
  a `juvenile_scale` out of range, and an unknown `hunter` level or reset
  or a `time` out of range. The Hunter column sets the start level,
  coexistence and a carnivore's opt-in; `time` and `reset` are recipe keys.
- With DHC OS, a herding species' Field Guide file shows the species it
  herds with and its young (a species the hunter has not identified shows
  as `???`), and whether it accepts the hunter: WHEN QUIET, or TRUSTED or
  FRIENDLY FROM THE START.

### Instance rules (times of day, locked settings, spawn rules)

Also on the recipe editor's Advanced tab (Settings > "Show the Advanced tab
in the instance editor"), with the base game's parts (`[recipe.skip]`).
Nothing set: the game plays as it was. The `blood` and `death_animation` locks
need `schema = 3` in `[recipe]`.
```toml
[recipe]
schema = 3                       # needed for blood and death_animation

[settings.rules]
times = ["day", "night"]         # times of day the hunt menu offers; empty: all three
hidden = ["T-Rex"]               # in the game, but not in the hunt menu
scuba_gear = true                # offer scuba gear on the gear list (hidden by default)

[settings.rules.locks]           # fixed, and removed from the in-game settings
dynamic_time = false
advanced_observer = false
multi_ammo = true
mobile_radar = true
teleport = false
all_huntable = false
secret_dinos = 4                 # unpicked huntables per map (0: none)
survival_budget = 500            # starting survival points (unset: from menu prices); set on the launcher's Base game page
secret_radar = false             # "Show secret dinosaurs on radar": false (the default) is the original's radar visibility
blood = false                    # no blood sprays or trails; kept in Play Vanilla
death_animation = false          # black screen and the prompt at once; kept in Play Vanilla

[settings.rules.survival]        # Modded and Hardcore survival (the launcher's Base game > Game modes)
waves = "scripted"               # "budget" (default): bought from the budget; "scripted": the waves file
animals = "vanilla"              # "both" (default), "vanilla" (stock) or "modded" (installed, not stock)
hardcore = true                  # offer Hardcore survival (players can turn it off in game)

[[settings.rules.areas]]
area = "Vengar Peninsula"        # the area's name, as the balance editor lists it
max_huntable = 3                 # at most 3 of the picked animals spawn here

[[settings.rules.secrets]]
animal = "T-Rex"                 # an unpicked animal that always spawns...
count = 2                        # ...this many times, at random spots
areas = ["Vengar Peninsula"]     # empty: every area
```
- A hardcore instance: hide the carnivores from the hunt menu and give each
  area its own as secrets. Players pick herbivores and track the carnivores
  down.
- At least one time of day stays. Survival keeps its own time.
- A locked setting never overwrites the player's own value in the settings
  file, which every game shares; other instances still get the player's own.
- Secrets are placed where the original places its animals, at least 40
  cells from the hunter, after the game's own secret dinos are counted, so
  they always come. The area caps count the picked animals only.
- Areas and animals are named, not numbered, so the rules survive add-ons
  being reordered. `Raptor #2` is the second animal named Raptor. In `hidden`
  it counts in the [game's menu order](#same-named-entries); in `secrets`,
  among all the characters of `_RES.TXT`, which gives another number only if
  an earlier character off the menu has the name too, or `_MENU.TXT` orders
  the menu differently. Names the built game doesn't have are skipped.
- The built game gets `HUNTDAT/_RULES.TXT` (areas by map name, `AREA3`).
  PC, Android, 3DS and Wii U read it (VR only its blood and death animation
  locks). The 3DS and Wii U lock only the settings they have: blood, death
  animation, mobile map, teleport, all dinos, multi ammo, advanced observer,
  secret dinos on radar and a survival budget above 0, plus secret dinos per
  map on the 3DS and dynamic time on the Wii U. On the 3DS each secret animal is loaded
  like a pick and takes memory; on the Wii U it takes a model slot, if one
  is free.
- `blood` and `death_animation` hold in every mode and in Play Vanilla. A recipe
  with either needs `[recipe] schema = 3`, which older launchers and tools refuse
  to open. Left at a lower schema, an older launcher drops the locks on its next
  save. They are settings, not tamper protection
  ([RECIPE-SETTINGS.md](RECIPE-SETTINGS.md#locking-blood-and-the-death-animation)).
- Ammo per weapon is on the Balance tab (`shots` in `[settings.balance]`).

### Standalone games
Whole games made from Carnivores 2 (most need the Modder's Edition as the
overlay) are combined beside the base: each keeps its own areas, animals
(on its own maps) and weapons, renumbered after the base's; add-ons go on
top, on the base's maps.
```
cargo run --release -p c2-pc -- combine GAME_DIR... --base ../source/c2-original --overlay "PATH/Carnivores 2" [--mod ADDON]... [--ambients tied|random] --out DIR
cargo run --release -p c2-pc -- play ../source/c2-original --overlay "PATH/Carnivores 2" --standalone GAME_DIR... [--mod ADDON]...
```
A game folder can be the folder you extracted (the game may be a few
folders down). Games made for the original engine are read as dialect
games: each animal takes the animations and spawns of the base's animal
with the same AI. `COMBINED.md` in the result says what each game got.

Parts of a game can be left out: `--skip N=area2,dino1,weapon3` (repeatable)
for the `N`th game (from 1), numbers from 1 in that game's own menu order.
What is kept closes up (no gaps in the numbering); the left-out animals'
characters are not added, and their conditions go with them. The
launcher's "Pick parts" under each standalone game does the same. In a
recipe it is the standalone's `skip`:
```toml
[[standalones]]
id = "carnivores-triassic"
skip = { areas = [2], huntables = [1, 2], weapons = [1] }
```
The 3DS and Wii U take each standalone whole, as a pack of its own.

The base game's own parts can be left out the same way, with
`[recipe.skip]` (numbers from 1 in the base's menu order: the game with its
overlays, so the Modder's Edition's list when it is one). This is how an
instance swaps stock content for modded content: leave out a stock map,
animal or weapon and let an add-on or a standalone game stand in for it.
It works whatever the base is (Carnivores 2, the Modder's Edition, an APK
build or a standalone game on its own), with add-ons and with standalone
games combined beside it; it applies on PC, the 3DS and the Wii U. In the
launcher: the instance editor's Advanced page, "The base game's parts".
```toml
[recipe]
id = "my-instance"
base = "c2-vanilla"

[recipe.skip]
areas = [2]       # the second stock area
huntables = [9]   # the T-Rex (the ninth stock animal)
weapons = [1, 4]  # the pistol and the X-Bow
```
What is kept is renumbered with no gaps; add-ons and standalone games come
after it, so their own numbers move up by as many as were left out. At least
one area must be left in the whole game (the build stops otherwise). A
left-out animal's character goes with it, also an add-on's change to it.
Files of left-out parts that carry no number (models) stay in the built
folder, unused.

In a recipe, `[[overlays]]` (the Modder's Edition release) and
`[[standalones]]` are listed like mods, with their files' paths in each
game's folder; `[combine] ambients = "tied"` (or `"random"`); `[[mods]]`
are then add-ons over the combined game, and patches apply to it:
```
cargo run --release -p c2-pc -- recipe new ADDON... --base ../source/c2-original --overlay "PATH/Carnivores 2" --standalone GAME_DIR... --id my-pack --out my-pack.toml
cargo run --release -p c2-pc -- recipe build my-pack.toml --base ../source/c2-original --mods DOWNLOADS --out DIR
```
An overlay made by `c2-pc mobile-ui YOUR.apk --out DIR` (the phone's menu and touch
art for Android, no `_RES.TXT`; see [`android-ver/README.md`](../android-ver/README.md))
is pinned the same way. Its marker, `HUNTDAT/MOBILE/phone-ui.txt`, stands for the rules
file; every file in it is pinned, and a file the recipe does not list is refused like a
changed one (`--accept-overlay ID` accepts the folder given for it). `c2-pc mobile-ui
--digest DIR` prints a digest of the whole folder (the same on every machine for the same APK).

`--mods DOWNLOADS` holds each download in a folder of its own; the overlay
comes from the recipe. `--mods` can be given more than once, and
`--mods ID=FOLDER` names the folder of one entry (`ID` its id) so nothing
else is searched. In the launcher, drop the recipe on the window: the Add-ons
tab lists each entry with its download page and takes a folder for it.

Loose add-ons work the same way (`loose = true` on the mod): their files are
listed by their path in the add-on's folder (the models, menu files, sounds,
the hunter model and the text files holding the entries; readmes without an
entry are left out), and the add-on is installed from those files only, so
a download with extra files in it builds the same game. A recipe of
Modder's Edition add-ons needs the same `--overlay` when it is verified and
built. `recipe build ... --out DIR` writes the
combined game to a folder instead of playing it.

- `[[resolve]] path = "HUNTDAT/..."`, `winner = "mod-id"`: that mod's copy of
  the file wins regardless of load order.
- `[[resolve]] entry = "characters:T-Rex"`, `winner = "mod-id"`: only that
  mod's change to the `_RES.TXT` entry applies.
- `[[patches]] target = "_RES.TXT"`, `patch = "patches/x.patch"`: a unified
  diff (`diff -u`, `git diff`) applied after merging; line endings don't
  matter and hunks may have moved. Patches must sit inside the recipe's
  folder: a relative path to a file, with no `..`, drive, absolute path or
  reserved name (`\` is read as `/`). A recipe naming any other path does
  not load.
- `base` names a file in `bases/` (`bases/<base>.toml`), without folders; a
  recipe whose `base` is a path does not load.
- The launcher's Import and Export copy a recipe with its patches and base
  hash list. They stop, copying nothing, if a patch is already there with
  other content, or if a link leads out of either folder.

`base = "c2-vanilla"` is checked against `recipes/bases/c2-vanilla.toml`
(hashes of every vanilla `HUNTDAT` file, from `recipe base`). The check reads
the game alone (`--base`, or `play`'s game folder), before any `--overlay`:
an overlay such as the Modder's Edition changes some of those files, so keep
it in its own folder rather than copying it into the game. `c2-pc recipe
verify`, `recipe build` and `play --recipe` stop at a different game unless
`--accept-base` is given. An overlay is checked only when the recipe lists it
in `[[overlays]]`, against the hashes pinned there. `recipe base` takes no
`--overlay`. `c2-cook --recipe` makes the same check of `--game` and takes
`--accept-base` too.

A pinned overlay with missing or different files is refused unless
`--accept-overlay ID` (the entry's `id`; repeatable) is given, for another
release or your own edit of it. It covers only the folder named for that
entry with `--mods ID=FOLDER`, which must hold at least one of the listed
files and `HUNTDAT/_RES.TXT`; a folder found by searching a downloads folder
is not accepted. `recipe verify` lists what differs:

```
cargo run --release -p c2-pc -- recipe verify my-pack.toml --base ../source/c2-original --mods DOWNLOADS --mods ID=FOLDER
cargo run --release -p c2-pc -- recipe build my-pack.toml --base ../source/c2-original --mods DOWNLOADS --mods ID=FOLDER --accept-overlay ID --out DIR
```

The whole folder is then copied over the game, as a matching one is, so a
file it lacks stays as the base game has it, or is absent. `recipe verify`,
`recipe build`, `recipe preview`, `play --recipe` (`c2-pc` and `c2-vr`) and
`c2-cook --recipe` take the flag. Accepting the base never accepts an overlay,
nor the reverse, and add-ons and standalone games must always match.
`c2-vr play` reads only the recipe's pinned overlays and its blood and death
animation locks: it makes no base check and loads no add-on or standalone
game.

A recipe for Carnivores: Ice Age as the base game says `base = "ice-age"`
(`recipe new ... --base-id ice-age`; `recipes/bases/ice-age.toml`, made with
`recipe base --base ICE_AGE --id ice-age`).

Ready-made recipes for the 3DS installs: `recipes/ice-age-android.toml`,
`c2-android.toml` and `c2-everything.toml` (their headers say how to verify,
play and cook each one for the 3DS). The mobile games' animals in them come
from your own APK (`c2-pc mobile`), so their hashes match only the same APK
release.

## Checking a mod's files
`c2-parity scan <dir>` parses every `.CAR`, `.3DF`, `.MAP`, `.RSC` and
`_RES.TXT` under a directory and reports anything malformed.

### Hardcore hunt

`[settings.hunt]` (the launcher's Advanced page) is an opt-in ruleset for an
instance's hunts: equipment limits, drop-off and pickup zones with extraction
by ship, ammunition drops, a knife, and carnivores that circle before they
attack. Each rule works on its own. PC only so far. The rules, their defaults
and the recipe keys are in [HARDCORE-HUNT.md](HARDCORE-HUNT.md).

### Flee limits (bounded fleeing)

An advanced instance setting on the recipe editor's Advanced tab, opt-in and
not part of the original game. **Bounded fleeing** itself is a switch in the
game's options (off by default); the recipe only sets the limits it uses.
Without a `[settings.flee]` section the built-in limits apply when a player
turns the option on. Experimental on 3DS and Wii U; PC is the tested platform.
After a flight, sight and smell of the hunter wait out a lockout that the
recipe does not set: it depends on the hunter's movement (soft, on PC, Wii U
and VR) or is 15 s (3DS).
```toml
[settings.flee]
enabled = true
max_distance = 24        # cells a flight may cover (4-200; default 24)
max_duration = 20        # seconds a flight may last (2-300; default 20)
chase_extension = 10     # seconds a still-pursuing hunter may add (0-120; default 10)
retrigger_lockout = 4    # seconds repeated noises cannot re-arm fear (0-60; default 4)

[[settings.flee.animals]]
name = "Parasaurolophus"
max_distance = 40        # unset keys inherit the global value, then the default
```
- Scared animals aim inside the map, clear of cliffs, water and prohibited
  areas; a flight ends at the distance or duration cap unless the hunter is
  still closing in, and then by at most `chase_extension`.
- Names are `_RES.TXT` names, case ignored. The built game gets
  `HUNTDAT/_FLEE.TXT`, which PC, Android, 3DS, Wii U (with Bounded fleeing on in
  Settings) and VR (`--bounded-flee`) read.
- The launcher shows what the original does for each animal (no distance or
  duration limit; fear timers re-armed by closeness and noise) beside each
  field, whether or not custom limits are on.
- Carnivores that are chasing are never limited; fish, flyers and
  brachiosaurs keep their own movement.

### World zones, player starts and extraction points

`[settings.world]` holds shapes and points drawn on the areas' maps: zones
(circles and polygons), player starts and extraction points. It is an advanced
setting, opt-in and not part of the original game. Zones are used by the
[spawn ecosystem](#spawn-ecosystem); player starts and extraction points are
data for the planned missions, which no hunt uses yet.
```toml
[settings.world]
enabled = true
min_extraction_gap = 0.25    # least start-to-extraction distance, as a
                             # fraction of the map's side (0-1; unset: no rule)

[[settings.world.zones]]
id = "marsh"                 # one word: letters, digits, - and _ (at most 32)
area = "Vengar Peninsula"    # as the balance editor names it
shape = "circle"
center = [512.0, 300.5]
radius = 40.0                # 0.5-1024 cells
tags = ["no_spawn"]

[[settings.world.zones]]
id = "ridge"
area = "Vengar Peninsula"
shape = "polygon"
points = [[100.0, 100.0], [200.0, 100.0], [150.0, 220.0]]

[[settings.world.spawns]]
id = "beach"
area = "Vengar Peninsula"
at = [100.0, 200.0]

[[settings.world.extractions]]
id = "pad"
area = "Vengar Peninsula"
at = [300.0, 400.0]
```
- Coordinates are map cells as floats, `[x, z]`: world units / 256, the unit
  of the Modder's Edition `region{}` rectangles and of the flee limits. A map
  is 1024 cells a side. They are never picture pixels.
- A polygon has 3 to 64 points in order, either winding; the last joins the
  first. Its edges may not cross or touch, and it must enclose some area.
- Zone ids are unique in the recipe; so are start ids, and extraction ids.
  Tags are free words; `no_spawn` makes a no-spawn zone while the
  [spawn ecosystem](#spawn-ecosystem) is on, the others have no meaning yet.
- The recipe is where the entries are written and shared. The build derives
  `HUNTDAT/_WORLD.TXT` from it (one section per map), because packs on the
  consoles and Android never see the recipe; do not edit that file by hand.
- Entries that can't be used are left out of the build and reported as
  warnings: an area the game lacks, an id that is not one word or is used
  before, an unusable shape, a point with no position. A zone or point
  outside the map, and an area where no start is `min_extraction_gap` from
  an extraction point, are warned about and kept.
- Off, absent or empty: no `_WORLD.TXT`, and the build is unchanged. Play
  Vanilla leaves the section out.

#### Spawn ecosystem

`[settings.world.ecosystem]` decides which animals appear in which zone, and
how many. It is opt-in, experimental, and applies on PC and Android (the
validator warns for the other targets). Survival and the trophy room ignore it.
```toml
[settings.world.ecosystem]
enabled = true
max_animals = 40             # living animals on a map (0-255; unset: no limit)

[[settings.world.ecosystem.species]]
name = "Velociraptor"        # as the balance editor names it
max = 4                      # living at once, on any map

[[settings.world.ecosystem.zones]]
zone = "ridge"               # the id of a [[settings.world.zones]] entry
max = 6                      # living animals inside at once
contain = "hard"             # "hard", "soft", or unset
allow = ["Stegosaurus"]      # only these appear here (empty: any animal)
weights = [{ name = "Stegosaurus", weight = 3.0 }]

[[settings.world.ecosystem.zones]]
zone = "marsh"
no_spawn = true              # nothing appears here
avoid = true                 # wandering and fleeing animals keep out

# By time of day (dawn, day, night): only the keys given differ.
[settings.world.ecosystem.night]
max_animals = 20
species = [{ name = "Velociraptor", max = 8 }]
[[settings.world.ecosystem.night.zones]]
zone = "ridge"
max = 2
no_spawn = false
allow = []                   # given and empty: any animal
weights = [{ name = "Stegosaurus", weight = 0.5 }]

# How far from the hunter new animals appear (cells; unset: 40).
[settings.world.ecosystem.safety]
initial_distance = 40        # at the start of a hunt
respawn_distance = 60        # replacements for killed animals
extra_distance = 40          # the instance rules' extra animals
out_of_view = true           # replacements only where he is not looking
species = [{ name = "Tyrannosaurus Rex", distance = 80 }]
```
- The rules steer where the game's own placement puts an animal: at the start
  of a hunt, when a killed animal is replaced, when an ambient animal is moved
  ahead of the hunter, and for the instance rules' extra animals. A refused
  spot is one more spot the placement skips. Nothing already on the map is
  ever removed or moved, and no-spawn zones do not keep animals from walking in.
- A spot inside several zones must be accepted by each of them.
- Caps count living animals; a body does not hold a place. A cap that is
  already reached leaves the animal out (a replacement waits and comes when
  there is room). A species cap covers the species' skin variants together.
- `weights`: how readily an animal appears in the zone, against 1 anywhere
  else on the map (0-10; 0: never). `weight = 3` in one zone makes a spot
  there three times as likely to be taken as a spot outside it. With an
  `allow` list, animals not listed never appear in the zone.
- `contain = "hard"`: animals placed in the zone never cross its edge, even
  when fleeing or chasing (they slide along it). `"soft"`: they wander inside
  and may leave while fleeing or chasing; calm again, they drift back.
  Containment follows the zone an animal was placed in.
- `avoid = true`: animals do not head into the zone, wandering or fleeing
  (with Bounded fleeing on). One already inside may leave. It is not a wall:
  a chase, or a walk to a target on the far side, may still cross it.
  Flights with Bounded fleeing on also stay inside a `hard` zone by choosing
  another way, instead of pressing against its edge.
- **By time of day.** `dawn`, `day` and `night` tables hold what differs at
  that time: `max_animals`, per-species `max`, and per zone `no_spawn`, `max`,
  `allow` and `weights`. A key that is not given is inherited from the main
  rule; a weight or species cap replaces the one for that animal only.
  Containment and `avoid` do not change with the time. The rules of the
  current time apply to each animal as it is placed; with dynamic time that
  follows the clock, and a cap that drops at nightfall never removes an
  animal, it only stops new ones.
- **Spawn safety.** Distances are cells from the hunter, measured as the
  original does (x plus z); unset, each is the original's 40. A species'
  own distance is used when larger. Replacements are looked for within 78
  cells of the hunter, so a `respawn_distance` above about 70 finds few
  spots. `out_of_view` refuses replacement spots within 60 degrees of where
  the hunter faces and inside his view distance.
- Rules that can't be met never hang a hunt: each placement gives up after a
  bounded number of tries and the animal is left out. A replacement that
  finds no room or no spot is tried again every 5 seconds (up to 16 wait).
- A rule for a zone that is not drawn, a second rule for a zone, unknown
  animals and out-of-range numbers are reported as warnings.
- Off or absent, the build has no `eco` lines and hunts are unchanged. Play
  Vanilla leaves the section out with the rest of `[settings.world]`.
- In the launcher: recipe editor, Advanced page, **Spawn ecosystem**: one
  entry per zone drawn in the map editor, **Spawn safety**, and **At dawn /
  By day / At night** for the map cap and each zone's spawning and cap.
  Per-animal caps, allow lists and weights by time are written in the file.

**The map editor.** The launcher's recipe editor draws these for you:
Advanced page, **World zones: map editor**. Choose an area and it shows the
area's overview, the picture the game's map screen uses, read from the
instance's game (the base game must be set; add-ons without a folder yet are
left out).
- **Circle**: press at the centre and drag out to the rim.
- **Polygon**: click each corner in turn; click the first corner again, or
  **Finish**, to close it. An outline whose edges cross is refused.
- **Player start**, **Extraction point**: click the spot.
- **Select / move**: click an entry to select it, then drag its squares (a
  circle's centre and rim, a polygon's corners) or the point itself.
  - Drag inside a polygon to move the whole of it; it stops at the map's
    edges with its shape kept.
  - Drag from an edge of the selected polygon to add a corner there (the
    small dots mark the edges; a polygon holds 64 corners at most).
  - Right-click a corner to remove it. A polygon keeps at least 3.
- The readout under the map gives the cell under the pointer. The list below
  it holds the area's entries; the selected one's id, tags and numbers can be
  typed. Positions are kept to a tenth of a cell.
- The editor changes only the recipe (saved with the editor's **Save**, which
  keeps the file's comments). Entries on areas the instance does not have are
  kept and counted, not shown.

### Missions

A mission is a fixed challenge on one area: the recipe sets the time of day,
the animals on the map, the weapons and the equipment; the hunter enters by
one of the mission's entry points, makes the kills it asks for and leaves by
one of its exit points. Missions are part of `[settings.world]` and use its
player starts and extraction points.

**Status: editor and data only.** Missions are saved in the recipe, checked
and built into `HUNTDAT/_WORLD.TXT`; no game lists or plays them yet. They
will be listed by the [DHC OS terminal](#dhc-os-terminal-rules) only: with the
original menus, and on platforms without the terminal, an instance's missions
are hidden.

```toml
[[settings.world.missions]]
id = "rex-run"                   # letters, digits, - and _
name = "Rex run"                 # shown in the mission list; unset: the id
area = "Vengar Peninsula"        # the area's name, as the balance editor lists it
time = "night"                   # dawn, day (default) or night
entries = ["beach"]              # ids of [[settings.world.spawns]] on that area
exits = ["pad"]                  # ids of [[settings.world.extractions]] there
animals = ["Tyrannosaurus Rex", "Velociraptor"]
weapons = ["Shotgun"]
equipment = ["Radar"]            # as the DHC islands name it; none listed: none
time_limit = 600                 # seconds (30-86400); unset: no limit
requires = ["first-steps"]       # missions to complete before this is offered
kills = [
    { name = "Tyrannosaurus Rex", count = 1 },
    { count = 3 },               # no name: any of the mission's animals
]
```
- The lists are the mission's whole loadout: the player does not pick.
- A mission needs at least one usable entry and one usable exit on its own
  area; without them, on an area the game lacks, or with an id that is not one
  word or is used before, it is left out of the build and warned about.
- Also warned about and kept: an unknown time, animal, weapon or equipment
  name; no animals or weapons; no kill required (reaching an exit then
  completes it); a kill of an animal the mission does not list; a count or
  time limit out of range (clamped); a requirement that names no mission,
  itself, or a mission that requires it back; every mission requiring another
  (none offered at the start); with `min_extraction_gap`, no exit far enough
  from an entry; missions with `[settings.world]` off.
- Play Vanilla leaves the section out.
- `[[settings.world.areas]]` (`area`, `fixed_start = "<start id>"`,
  `fixed_exit = true`) records where hunts on a course-style map should begin
  and end. It is saved and built into `_WORLD.TXT`; no hunt reads it yet.

**The mission editor.** Recipe editor, Advanced page, **Missions**: add a
mission (it starts on the area the map editor shows, with every start and
extraction point drawn there), then set its name, area, time, entry and exit
points, animals, weapons, equipment, time limit, the missions that unlock it
and its kill requirements. Each mission lists what the validator finds wrong
with it. The panel warns when the DHC OS terminal is off, because the
instance's missions would then be hidden.

### Weapon restrictions

`[[settings.weapon_restrictions]]` fixes, per weapon, whether it may fire
tranquilizer darts and whether its kills count as trophies. Unset, a weapon is
as the game has it (both allowed). The build writes `c2rs_allow_tranq` and
`c2rs_allow_trophy` into the weapon's `_RES.TXT` entry. A plain name is the first
weapon of that name; `Pistol #2` is the second. A name that matches no weapon
stops the build. Kept by Play Vanilla. `c2-cook --recipe` does not apply them
(see [Recipes](#recipes)). The recipe editor's Advanced page has a row per
weapon (**Weapon restrictions**).

```toml
[[settings.weapon_restrictions]]
name = "Sniper rifle"
allow_tranq = false
allow_trophy = true
```

### Weapon hands (`_HANDS.TXT`)

A weapon's `.CAR` is the hunter's first-person view: arms and gun in one
model. Views that show the gun alone (the DHC OS armoury file's 3D model;
guns held in VR, later) leave the arms out. The hunt's own first-person
weapon always draws the whole model.

The original game's hand rig is recognised by itself: 23 bones with
consecutive numbers whose vertex counts are exactly the original's, as in
the rifle, shotgun, double barrel and (twice) the pistol, and in any mod gun
that reuses those hands. Anything else is shown whole, arms included,
unless a `HUNTDAT/_HANDS.TXT` names its parts. A mod can ship this file
beside its weapons. A model is named by its file's SHA-256, the way recipes
name files, so two mods' `RIFLE.CAR`s never share rules:

```text
model sha256:<hex digest of the .CAR>  ; the lines below are this model's
keep all                  ; ignore what was recognised
drop owner 1-23 26        ; hide faces whose vertices are all on these bones
drop piece 4 7            ; hide these mesh pieces
keep owner 5              ; show these bones' faces after all
keep piece 2              ; show these pieces, whatever else says
menu art                  ; the DHC armoury shows the menu picture, not the model
```

A piece is a connected part of the mesh: faces that share a vertex, or
have vertices at exactly the same place, numbered from 0 by their first
face. `c2-pc` logs each weapon's digest, what decided its mask and how many
faces were hidden when its armoury file opens. Two mods that both ship
`_HANDS.TXT` don't merge: the later one's file wins, as with any file.

**The hands editor** picks pieces by clicking them. In the launcher it fills the
instance editor's page: open it from the Advanced page (**Open editor...**, or **Edit**
on an entry) or from an instance's **Options > Weapon hands...**. The guns of the
instance's game (mods' weapons included) are listed in the game's order, each marked
*in recipe*, *changed, not used* or *nothing recognised*. Hidden parts are tinted red;
click a piece to hide or show it, drag to turn the model, right-drag to move it, wheel
to zoom. **Undo**, **Reset** (the game's own rules for the model) and **Gun only**
(the gun as the armoury draws it), and **Use gun menu art instead in DHC** (the armoury
shows the gun's menu picture instead of its model, as it already does for scoped guns;
kept as `menu art` / `menu_art = true`, with the same precedence as the hand rules) are above the view. Left and Right change gun, `1`-`9`
and `0` pick guns 1-10 and `Shift`+digit guns 11-20 (not while a text field has focus).
**Save** (bottom right, bright only while there are changes; Enter does it too) writes
every changed gun to the instance (the recipe draft; the instance's own Save keeps it).
Guns with the menu picture chosen are marked `[menu art]` in the list. Closing asks
about guns changed and not saved. A choice equal
to the game's own rules writes no entry, and guns that share one model file change
together. The player's global `hands.txt` is never changed here; a gun with no entry in
the instance starts from it.

From a terminal the separate window is still there, and it edits the global file:

```
c2-pc hands <GAME_DIR|HUNTDAT|WEAPONS dir|file.car>
```

In it, click a piece to hide or show it; `H` shows the
gun alone as the armoury draws it; `R` goes back to the game's rules for that
model; `[` `]` change file; `N`/`P` and `Space` choose and play animations;
drag to orbit, wheel to zoom. The window title names the piece under the
cursor and its bones. Each change is saved at once to the player's own
`hands.txt` in the data folder (`~/.local/share/c2rs` on Linux, `%APPDATA%\c2rs`
on Windows), whose entry for a model replaces the mods' `_HANDS.TXT` rules
for it (an instance's own entries still win over it). Android and Windows
packages built by the launcher carry these choices in their game's
`_HANDS.TXT` (rebuild the package after editing). The editor also prints the
model's lines; paste them into your mod's `HUNTDAT/_HANDS.TXT` to ship them.

**In a recipe.** What you **Use** in the editor is kept in the recipe, where each
entry can be edited or removed on the Advanced page. Everyone who builds or imports the
recipe on PC or Android gets them, and **Export...** shares them. The 3DS and Wii U have
no gun-only view and do not use them. **Import hands.txt...** adds the rules of a rules
file (a mod's `_HANDS.TXT`; or drop a `.txt` on the editor) after a preview of what is
added, replaced and left out as not in this instance; **From my global file** does the
same with your `hands.txt`. A file is read to 4 MiB and 100,000 rules. **Import
recipe...** offers a `<recipe name>.hands.txt` found beside the recipe (never a plain
`hands.txt`). By hand:

```toml
[[settings.hands]]
model = "sha256:<hex digest of the .CAR>"   # as in [[mods]] files
note = "HUNTDAT/WEAPONS/LEVER.CAR"          # for readers only
keep_all = false                            # ignore what was recognised
drop_pieces = [3, 4]
keep_pieces = [1]
menu_art = false                            # true: the armoury shows the menu picture
drop_owners = []                            # bones, as `drop owner`
keep_owners = []
```

The build writes these into the game's `_HANDS.TXT`, each entry marked
`scope instance`. The order, lowest first: the mods' own rules, the player's
`hands.txt`, the recipe's. For a model the recipe names, its rules replace the
others; the player's `hands.txt` replaces only the mods' rules, never the
recipe's. They change no hunt, so Play Vanilla keeps them.

### DHC OS terminal rules

The **DHC OS terminal** is an optional in-universe front end (DinoHunt Corp)
for the main menu and hunt setup. Players turn it on in the game's options
or the launcher's Menu panel (**DHC OS terminal**, off by default). On, it
replaces whichever menu style is picked, the Android (APK) menus too. It is never shown in Play Vanilla, and
**Classic menu** in the terminal returns to the original menu until the game
restarts. It lists what the original menu lists, with the same pictures,
descriptions, prices and account, and starts the hunt the same way.

A recipe can give the terminal rules, by hand or in the recipe editor's
Advanced page (**DHC OS terminal rules**: the defaults, a row per animal and
a row per area). Without `[settings.dhc]` (or with `enabled = false`) nothing
is written and the terminal offers everything the original menu offers.
```toml
[settings.dhc]
enabled = true
discovery = "sighting"       # off (default), sighting, scan or kill
licence_cost = 200           # score points (0-100000; default 200)

[[settings.dhc.animals]]
name = "Velociraptor"        # _RES.TXT name, case ignored
discovery = "kill"           # unset: the default above
licence_cost = 500           # unset: the default above

[[settings.dhc.islands]]
area = "Vengar Peninsula"    # the area's name, as the balance editor lists it
animals = ["Parasaurolophus", "Pachycephalosaurus"]   # empty: every animal
weapons = ["Pistol", "Shotgun"]                       # empty: every weapon
equipment = ["Radar"]        # Camouflage, Radar, Cover Scent, Double Ammo,
                             # Night Vision, Flashlight; empty: all
times = ["dawn", "day"]      # empty: every time the instance offers
```
- Island lists restrict what the terminal issues on that area: other items
  show as RESTRICTED, and picks made elsewhere that the island does not allow
  are dropped on arrival. They do not change what spawns: that is
  `[settings.rules]` (`hidden`, `secrets`, area caps).
- `discovery` and `licence_cost` are read and validated now; secret-animal
  discovery and licences are a later phase and change nothing yet. Licences
  will cost the original score points, never a second currency.
- The built game gets `HUNTDAT/_DHC.TXT` (areas by map name, `AREA1`). PC,
  Android, 3DS (`c2-cook` packs it) and Wii U apply the island rules in the
  original menus too: a barred item is dimmed and can't be picked, changing
  the area drops what the new one doesn't issue, and a hunt with a barred
  pick or time is refused. A [World](#worlds-map-groups)'s exclusives are the
  exception: off their maps they are not listed at all. Wii U and VR have no
  terminal; VR ignores the rules, and the build warns for both.

#### Same-named entries

Where animals or weapons share a name, `Rifle` is the first in the game's
menu order and `Rifle #2` the second, as the balance editor lists them;
roaming add-ons count after the menu's own animals. Every menu that applies
island lists, World exclusives and `hidden` animals reads them that way,
however it sorts its list and whichever entries it leaves out. The PC and
Android menus list only the first animal of a name.

#### Worlds (map groups)

A **World** is a named set of maps, usually one modpack's. Animals and
weapons can be made exclusive to a World's maps: on every other map they
are left out of the lists altogether (not shown as restricted). Animals and
weapons no World claims are offered on every map. Maps in no World are
listed under an automatic last World, **Other maps**. Set Worlds up in the
recipe editor's Advanced page (**Worlds**, under the DHC OS terminal rules)
or by hand:
```toml
[settings.dhc]
enabled = true                # without it nothing below applies
other_maps_color = "#5cff9d"  # the "Other maps" World's hologram (unset: green)

[[settings.dhc.map_groups]]
name = "Anachronous"          # the World's name in the menus
color = "#46d9ff"             # its hologram's colour (unset: green)
game = "anachronous"          # optional: a combined standalone's id (or
                              # "base"); its maps join the World
maps = ["Vengar Peninsula"]   # more maps: area names or map names (AREA2)
animals = ["Velociraptor"]    # only on this World's maps
weapons = ["Crossbow"]        # only on this World's maps
game_animals = true           # with game: all its hunt-menu animals too
```
- A map belongs to one World. A map listed in two stays in the first, an
  animal or weapon claimed by two is the first's, and a World without maps
  hides nothing. The build warns about each.
- The build writes them into `_DHC.TXT` as `group` and `map` lines, with
  `hide animal` / `hide weapon` lines on each map outside the World. Hidden
  items can't be picked on any platform that applies the island rules.
- In the Advanced DHC OS UI (PC and Android) the hunt preparation opens on
  the Worlds: a carousel of the same holographic globe in each World's
  colour, its maps and exclusives beside it. Choosing one limits the map
  carousel to its maps, and the dinosaur and gun carousels leave out what
  the chosen map hides.
- The other menus leave out what the picked map hides too: the plain DHC OS
  terminal's tabs, the PC and Android original menus, and the 3DS and Wii U
  menus. The rows, pages and scrolling cover only what is listed, and picks
  the new map hides are dropped, and not paid for, when the map changes. A
  survival, which brings its own map and animals, hides nothing. What a
  map's island lists merely do not issue stays listed as restricted.
