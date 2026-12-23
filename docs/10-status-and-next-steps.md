# 10 — Status and next steps

**As of 2026-12-06.** The living summary of where the project is and what
comes next, for anyone joining or checking in. The roadmap (`docs/06`) holds
the milestone definitions and their acceptance tests; this document says
which of them are done, what was learned, and what the next steps are. Update
it whenever a milestone lands or the plan changes.

**Target platform: macOS.** Development, live testing and release acceptance
focus on the Mac. The Linux CI jobs are the fast gate and the other leg
of the determinism check, without a shipping commitment; Windows was
dropped from CI on 2026-09-21.

---

## 1. Where we are

Seven milestones landed (M0 to M6); M7, the feel pass, is in progress, M8 and
M9 are built and await the owner's play, and the new look (below) is merged.

| Milestone | Status | Acceptance |
|---|---|---|
| M0 — Foundation | Landed | `simrunner determinism --ticks 10000`: a synthetic match replays bit-identically |
| M1 — A world you can look at | Landed | A map from a seed, scrolled and zoomed, rendered by the GPU path and the software rasteriser alike |
| M2 — Villagers, movement, economy | Landed | Gathering all four resources, building, training with rally points, on a pathfinder that does not get stuck |
| M3 — Ages, production and technology | **Landed 2026-09-11** | Stone → Tool → Bronze in a live match, with the settlement visibly changing at each transition |
| M4 — Combat | **Landed 2026-09-13** | Two forces of 40 fight; counters work; no unit stalls in the acceptance arena; native readability approved |
| M5 — An opponent | **Landed 2026-09-18** | 20 headless AI-vs-AI matches, Hard beats Easy 18 of 20: 20 of 20, 18 by elimination, in CI |
| M6 — Game shell | **Landed 2026-09-19** | Configure, play, save, reload and watch a replay without a terminal: the run in `crates/app/src/tests.rs`; the owner played the Mac build 2026-09-20 |
| M7 — The feel pass | **In progress since 2026-09-20** | Chunks 1–5 landed: audio, the score, visual feedback, tooltips and hints, the performance pass; the `RM-M7-01` playtest is the owner's (§4d). The sprite art is the **new look** since 2026-12-06 (`docs/look/`, `docs/07` D38): full-colour renders of code-built 3D models, on by default; the old indexed art stays behind the NEW ART setting (D39). Every sound is still a synthesised placeholder |
| M8 — Breadth | **Built 2026-10-05** | Every item in `docs/06` M8; the owner's playtest is to come |
| M9 — Content | **Built 2026-10-05**, awaiting the owner's play | Campaigns, the learning campaign, the editor, two historical campaigns (`docs/07` D35) |
| M10 — Multiplayer | **Paused 2026-12-06** | Moved out of M9 (D35); paused on the owner's word, not cancelled (D42). The lockstep architecture (D3) stays |

The Mac checks of 2026-09-12 exercised the economy and age progression
(§3, row 4), then the native combat/siege window (work record below).
The second pass confirmed garrison/ungarrison, dragged walls, gate replacement
and passage, attacks, rubble and a completed 40-versus-40 fight. The owner
initially reported that arrows looked random. After the readability changes,
the owner approved the 2026-09-13 native rerun as clear enough to proceed.
PRs #9 and #10 are merged; M4 is landed with the native readability gate passed.
The software rasteriser (`docs/07` D13) remains the source of the repository's
golden images; native observations are recorded separately below.

### What you can do in the game today

Open the game on its title screen, set up a skirmish (map size, one to
seven computer opponents each at a difficulty, the population cap and the
seed, with the map previewed) and play it: select and command villagers,
gather food, wood, stone and gold, build Houses and Storehouses, train
villagers from the Town Center with rally points onto resources, put up the
ten M3 buildings as your age allows, research technologies at the Storehouse
and Market, advance Stone → Tool → Bronze → Iron behind the resource-and-
buildings gate, and farm with auto-reseed. Train the six Tool Age soldiers,
attack, attack-move and patrol with stances and formations; drag a palisade
or stone wall, set a gate into it, put up a Watch Tower and garrison it or
the Town Center; knock the other side's buildings down to rubble. The
opponents play from the first tick, scouting, building, advancing and
coming for the Town Center; Escape opens the pause menu (resume, resign,
quit, save) and the results come up when the match is decided. F5 or
the menu saves the match; LOAD GAME on the title lists the saves and
resumes one where it was. Every match played is recorded; WATCH REPLAY
plays one back with pause and speed, through any side's eyes or
everyone's. SETTINGS holds the HUD size, edge scrolling, the window mode
and every general key, kept in a file. A stack in the lower left names
attacks, losses, research and ages, and a click on one looks there.
The game is heard: units answer an order and a click, the woodline and
the fight sound where they are and only where the player can see, a
button clicks and a greyed one buzzes, the bell tolls for an attack and
a fanfare for an age, every sound a synthesised placeholder for now.
A stem plays under the match and changes with the age; a fight in view
brings the drums in; surf, wind or birds sit under the camera by the
ground it is over. SETTINGS holds the four volumes. A blow moves what
it hits and leaves a spark; a kill throws dust the way the blow went; a
building coming down raises a cloud over its rubble; a site rises in
three stages under hammering villagers; a bush thins and a vein shrinks
as they are used; a tree falls toward whoever felled it; an attack on
your own out of view is a red chevron at the screen's edge, and a
flash on the minimap; a loss pings the minimap. The world is drawn in the
new look (2026-12, `docs/look/`): a sunlit painted diorama in full
colour, not the old 8-bit indexed art. The ground is painted from
textures that blend across tile boundaries along a wobbling edge, with
water that drifts and foams at the shore, scattered flowers, tufts, rocks,
scrub and reeds, and five looks of tree. Each of the four architectures
has its buildings, humble in the Stone and Tool Ages and grand from the
Bronze Age; they rise in three stages, fall to rubble, fly a waving flag
in the owner's colour, smoke from their hearths and burn when hurt. The
villagers, soldiers, riders, siege engines, ships and animals are figures
on a shared rig: a villager chops, mines, picks, hoes and hammers at its
job and walks its load home on its shoulder or in its arms. Ground never
seen is a soft haze that reveals nothing hidden, ground remembered is
cool and faded, cloud shadows drift over the land, and the screens and
the HUD are parchment and bronze with a serif face and pictures of the
art on their buttons. SETTINGS has a NEW ART row (from the next start)
and, with it on, an ATMOSPHERE row; with NEW ART off the game draws the
old art to the pixel (D39). Every unit, building and technology button has a tooltip
with its cost, time, what it counters and what counters it, and its
key. Five first-time hints come in context, each at most twice, and
SETTINGS turns them off. A refused click flashes the resource it is
short of; a new unit standing idle chimes.

```sh
cargo run --release -p new-empire           # the game window
cargo run -p mapview -- --scenario ages --stockpile 5000 --ticks 100 \
    --select-tc 1 --hud 1 --out frame.png   # the same frame, headless
```

### The three streams

Work has run as three streams that merge into this branch:

- **Core** (simulation, view, app, tools): M0–M3 above, and M4 to step 5.
- **Art pipeline** (`docs/08`): the render-to-sprite pipeline is built and
  proven end to end. The camera and light rig are frozen, `atlas` validates
  and composes sheets against the one palette (`docs/07` D19). Every
  unit, building and map node the simulation has is modelled by code in
  `tools/render/` and rendered through it, and the ground carries a grain
  rendered from modelled patches (`docs/07` D28). Buildings, villagers and
  infantry change their look with their owner's age (`docs/07` D29).
  **Since 2026-12-06 this is the old art:** the new look (`docs/look/`,
  D38) is drawn by default and `tools/look` builds it; the indexed pipeline
  and `atlas` stay, and draw when NEW ART is off.
- **Test and automation** (`docs/09`): CI runs the unit and behaviour tests,
  the replay corpus, the golden images, requirement traceability, the perf
  budget, generated-file drift, CLI-caller and workflow checks, and the art
  gate. Property tests and a soak runner exist; the nightly job that would
  run them at depth does not yet.

---

## 2. What M3 established

Details are in `docs/06` (status) and `docs/04` §19 (implementation notes).
The points that affect what comes next:

- **Technology is a production-queue item**, and effects fold into
  per-player modifiers that the gather, movement and construction systems
  read. Combat modifiers (attack, armour, range, speed) slot into the same
  struct.
- **The age gate is one query, `Simulation::can_research`**, and the
  command panel greys buttons with the reason the simulation would give.
  Every later gate (unit availability, upgrades) should follow the pattern:
  a public query the HUD asks and the command re-runs before paying.
- **Static tables stay in Rust** (`docs/07` D20) until the roster stops
  moving. The `data` crate and its validator are deferred, not dropped.
- **The HUD owns the hotkey table.** Buttons carry their keys; the app looks
  the pressed letter up in the buttons it last drew. New commands get a
  hotkey by getting a button.
- **The perf budget was spent early, and has been bought back.**
  `marching-8p` (roughly 320 units pathing at once, no combat, no AI) sat
  at about 6.5 ms p99 on per-unit A\* against the 6 ms `docs/04` §12 allows
  for pathfinding at full population. M4 chunk 1's flow fields brought it
  to about 2.4 ms (record below), which is the headroom the armies of the
  rest of M4 and the opponent of M5 will spend.

---

## 3. Review follow-up before M4

The 2026-09-11 code review identified a short stabilisation pass before the
combat work below. Keep the work in these independently reviewable chunks;
all four chunks are done.

| Chunk | Scope | Status / completion check |
|---|---|---|
| 1 — Restore CI | Fix the stable Clippy failure in PNG palette validation | Merged as `dac80ad` after final CI passed on PR #6 |
| 2 — Input routing | Handle minimap clicks before the general HUD hit test; allow Storehouse and Market research cancellation | Merged by the owner in PR #7 as `384ae28` |
| 3 — Commands and production | Resolve WASD/command hotkey conflicts and update controls documentation; retain a paid training item when the entity cap prevents spawning | Merged in PR #8 as `9e0b3e6` after final CI passed; 295 local macOS tests passed |
| 4 — Real-window check | Run the Mac app through selection, gathering, building, training, cancellation and age advancement | Done 2026-09-12 on a MacBook Air (Mac16,13, Apple M4, macOS 27.0). First launch aborted (winit on macOS 26, fixed as `cf5e310`); with the fix, everything in the list worked. Feedback below. |

### Work record: chunk 1

- Reviewed the default branch at `ead7002`, including this status document.
- Confirmed CI run `34645363689` failed at the palette iterator in
  `crates/view/src/sheets.rs`, with downstream jobs skipped.
- Changed the iterator to `as_chunks::<3>().0.iter()` and compared the
  dereferenced RGB array with the palette entry. This preserves complete
  three-byte groups, their order, the 256-entry limit, and the transparent
  index-zero exception. The renderer already uses this array-chunk pattern.
- Local whitespace and requirement-traceability checks passed. Rust was not
  installed during chunk 1, so GitHub Actions supplied the Rust and platform
  verification; the game window was not exercised.
- The first CI attempt caught an array-reference comparison mismatch in
  the iterator edit; it was corrected in `332c444` before the full rerun.
- Full CI passed for code commit `332c444` in
  [run 34646217196](https://github.com/bomielke-ukus/new-empire/actions/runs/34646217196):
  lint and purity (including art, generated-file, traceability, CLI and
  workflow gates), tests on Linux/macOS/Windows, replay and determinism
  checks, software-rendered frames, performance budgets, the 300-match
  soak, and agreement of simulation hashes across platforms.
- The subsequent documentation commit also passed full CI in
  [run 34646894917](https://github.com/bomielke-ukus/new-empire/actions/runs/34646894917).
  [PR #6](https://github.com/bomielke-ukus/new-empire/pull/6) was merged as
  `dac80ad` before starting chunk 2.

### Work record: chunk 2

- Read `docs/09-test-plan.md` and used app-level input injection to cover
  the gap between HUD/selection and simulation commands.
- Minimap left-clicks now take priority over HUD and placement handling;
  right-click movement and rally orders bypass the HUD only inside the
  minimap diamond. Right-click still cancels active building placement.
- The UNQUEUE action carries the ID of the building whose queue is shown.
  Storehouse/Market research can now be cancelled, including with a Town
  Center in the selection, without accidentally cancelling that TC's queue.
- Added five headless app regressions covering navigation at three viewport
  sizes, scrubbing, selection/placement preservation, movement/rallies,
  outside-diamond HUD clicks, both research cancellation input methods,
  exact refunds and mixed selection. Four tests failed against the old
  handlers; all 12 app tests pass after the fixes.
- Installed a task-local Rust toolchain without modifying the shell profile
  or system toolchain, enabling local macOS tests. The full workspace suite
  passed (290 tests, zero failures), as did Clippy with warnings denied,
  formatting and requirement traceability.
- Full GitHub CI passed for code commit `662e086` in
  [run 34648843607](https://github.com/bomielke-ukus/new-empire/actions/runs/34648843607):
  lint/purity and all preliminary gates, macOS tests, the additional
  Linux/Windows jobs, performance, the 300-match soak and cross-platform
  hash agreement. This result entry was added after that run, with no
  executable changes. [PR #7](https://github.com/bomielke-ukus/new-empire/pull/7)
  was subsequently merged by the owner as `384ae28` before chunk 3.
- Clarified macOS as the target in the README, architecture, testing plan
  and this status file. Windows/Linux CI remains additional verification.
- No simulation rules or golden fixtures changed. The real-window Mac
  check remains chunk 4; chunk 2's tests do not complete it.

### Work record: chunk 3

- Confirmed the PR #7 merge and branched from `384ae28`. Followed the
  testing plan's distinction between behaviour regressions, deterministic
  replay stability, reference images and live hardware testing.
- Reserved WASD for camera movement in the physical-key handler. Build
  shortcuts now use O (Storehouse), N (Archery Range), J (Watch Tower);
  research uses Q, E, I, K, Z in displayed order. Updated the README and
  UX controls, including the existing Shift+E edge-scroll toggle.
- Extracted keyboard dispatch from window exit handling so the same
  press/release/repeat path can run in headless app tests. Added two tests
  for camera-only keys, release, replacement commands, repeats and Escape,
  plus a HUD test for shortcut uniqueness across mixed selections.
- Completed training now leaves the queue only after a unit spawns.
  Two new simulation regressions cover waiting at the entity cap, preserving
  queue order, spawning once with the rally after capacity opens, no second
  charge, and full cancellation refunds. Both also pass with debug invariant
  checks enabled; the recovery test verifies its replay.
- Both app regressions and both capacity regressions failed on the old
  behaviour before the fixes. Focused checks now pass.
- The full corpus identified exactly one intended digest change:
  `entity-cap-pressed`, whose paid units now remain queued. Updated only
  its expected digest/final hash; all replay input files remain unchanged.
  Existing expected hashes for affected older replays are not compatible
  with the corrected behaviour; the replay file format is unchanged.
- Refreshed reference renders: only `gather-hud.png` changed. Inspected the
  before/after images; Storehouse, Archery Range and Tower shortcut labels
  change, with the scene and layout preserved.
- Full local macOS verification passed: 295 tests, zero failures; Clippy
  with warnings denied, formatting and requirement traceability also pass.
- Full CI passed for code commit `ad37ec5` in
  [run 34650485707](https://github.com/bomielke-ukus/new-empire/actions/runs/34650485707):
  macOS tests, all preliminary gates, additional Linux/Windows tests,
  performance, the 300-match soak and cross-platform hash agreement.
  The final documentation commit `43a3473` also passed full CI in
  [PR run 34651001791](https://github.com/bomielke-ukus/new-empire/actions/runs/34651001791)
  and [push run 34650998730](https://github.com/bomielke-ukus/new-empire/actions/runs/34650998730).
- At the owner's request, marked
  [PR #8](https://github.com/bomielke-ukus/new-empire/pull/8) ready and
  squash-merged it as `9e0b3e6`, with the verified final head protected
  against intervening changes.

### Work record: chunk 4

- **First launch on the Mac (2026-09-12) aborted before a window
  appeared.** MacBook Air, Mac16,13, Apple M4, macOS 27.0 (26A428). The
  crash report shows a Rust panic inside winit's `applicationDidFinishLaunching`
  callback, which cannot unwind, so the process aborted with SIGABRT.
- **Diagnosis.** macOS 26 changed the Objective-C type encoding of
  `countByEnumeratingWithState:objects:count:` from unsigned to signed.
  winit 0.30 enumerates `NSScreen` through it at launch, and objc2 0.5's
  signature check (active in debug builds) panics there. Upstream fixed it
  on winit's main branch by enabling objc2's `relax-sign-encoding` feature
  (rust-windowing/winit#4302); the 0.30 line does not carry the fix.
- **Fix.** `crates/app/Cargo.toml` enables `relax-sign-encoding` on objc2
  for macOS. The app also installs a panic hook that copies every panic
  message to `new-empire-panic.log` in the working directory, so a crash in
  a native callback leaves the cause on disk beside the crash report.
- **The renderer is now exercised on a real device in CI.**
  `crates/render/tests/headless.rs` creates a wgpu device on whatever
  adapter exists (a software Vulkan driver on the Linux job, Metal on the
  macOS runner where available), builds every pipeline, renders a frame and
  reads it back. It passed here on lavapipe. It skips only when no adapter
  exists at all.
- **Rerun with the fix: passed.** The window, the Metal path and every item
  on the chunk 4 list (selection, gathering, building, training,
  cancellation, age advancement, minimap orders, WASD camera) worked on the
  MacBook Air. The owner's feedback from the session is recorded in the
  next section, with what was done about each point.

### Work record: Mac feedback, round 1 (2026-09-12)

The live check passed once the launch abort was fixed. Feedback from it, and
what was done:

- **"Zoom barely does anything" and "the panel is too small to read"** had
  one cause: the app ignored the display's scale factor. On the Retina
  MacBook the window is 2560×1440 device pixels, so the world and the HUD
  drew at half their intended size, and the zoom range of 1× to 2× only got
  back to the intended look. Now `Camera::dpi` folds the scale factor into
  the zoom, the HUD lays out in its own pixels and scales on the way out,
  the minimap, the panel band and drag thresholds scale with it, and `F2`
  cycles a further 1×/1.5×/2× HUD magnification. Zoom runs 0.5× to 3× in
  six levels, steps about the cursor, and accumulates wheel travel so a
  trackpad steps once per unit of travel instead of once per event.
  Pinned by the `retina-hud` golden and by camera, input, HUD and app tests.
- **Colours are boring.** Done as a palette pass, shown as before/after
  renders: the light ends of the terrain, foliage and building-material
  ramps in `assets/palette/ancient.ron` carry more chroma and lightness
  while the dark ends stay cool and deep, so shadows keep their weight;
  grass tiles lean toward dry grass in patches a few tiles across so a
  meadow is not one flat green; per-tile brightness variation widened.
  The baked table and the villager sheet's palette chunk were regenerated
  (`atlas export --rust`, `atlas repalette`), the player-colour separation
  test still passes, and every golden image was re-baselined.
- **The Town Center and House look boring.** Decided 2026-09-12: stay with
  the plan. Real buildings come from the render pipeline (`docs/08` §9
  step 3), textured in M7, and the placeholders stand until then. No
  placeholder polish and no early greybox of the two buildings.
- **A reminder of the keyboard commands.** Done: `F1` or `?` opens a
  controls overlay generated from the same hotkey tables as the command
  grid, the resource bar shows "F1 CONTROLS" for the first minute, and
  Escape closes the overlay first. Pinned by the `controls-overlay` golden
  and HUD and app tests.

### Work record: M4 chunk 1 — flow fields and the sector graph (2026-09-12)

- **What landed.** `crates/sim/src/flow.rs`: the sector graph (16×16-tile
  sectors, portals per open edge run, intra-sector cost tables), corridor
  search per group, flow fields flooded over the corridor and shared by
  every unit bound for the same destination, incremental extension for
  stragglers, stop-early floods, eviction after 20 seconds unread. The
  simulation's `plan_paths` groups planning units by destination and
  serves up to 16 destinations a tick; `movement` steers along the field
  with a twelve-tile lookahead. `docs/04` §20 has the design notes.
- **`TA-PATH-02` is closed.** `STALL_TICKS` is 3; the give-up rule is a
  separate measure (no progress toward the goal for 20 seconds while
  staying put), so the replan allowance that pinned the timer at 40 is
  gone. The claiming test walls a walker's corridor mid-trip and asserts a
  new heading within 3 ticks. `DEFERRED` in the traceability script is
  empty.
- **Measured.** `marching-8p` p99 6.5 ms → 2.4 ms, p50 0.9 → 0.6 ms;
  `crowded` p99 2.9 → 1.9 ms; `economy-2p` unchanged. The first version was
  slower than A\* (7.2 ms); `docs/09` §8 records each step from there,
  because the lesson — the flood and corridor loops were paying for
  `BTreeMap` lookups and binary heaps, not for the algorithm — will
  recur. `simrunner bench --stats` now prints the field diagnostics that
  found it. Ceilings in `perf/budgets.ron` lowered to three times the new
  numbers.
- **What changed for the player.** Nothing visible on purpose: gathering,
  building and marching behave as before, with units taking straighter
  lines through open ground and re-steering rather than stopping when a
  house goes up in front of them. The corpus and five golden images were
  re-recorded for the changed unit positions.
- **Not done, deliberately.** The priority half of `TA-PATH-06`
  (player-issued before AI-issued orders) still waits for M5, when there
  is an AI to issue anything. Formations are chunk 4's.

### Work record: M4 chunk 2 — the damage model and the roster (2026-09-12)

- **What landed.** `crates/sim/src/combat.rs`: the `docs/02` §8 rule as a
  pure function, elevation from the map, per-class technology bonuses,
  siege friendly fire as a property of the damage type. The kinds table
  carries a class and a combat block per kind and the six slice soldiers:
  Clubman, Axeman, Spearman (Barracks), Slinger, Bowman (Archery Range),
  Light Cavalry and the Scout (Stable). Four military technologies: the
  Axe line upgrade, Toolworking, Leather Armour, Fletching. `docs/04` §21
  has the design notes.
- **The matrix.** `docs/damage-matrix.md`, generated by `simrunner matrix`
  and held to the table by `check-generated.sh`: kinds, damage per hit,
  hits to kill, and the elevation rows.
- **What changed for the player.** The Barracks, Archery Range and Stable
  panels list their rosters with hotkeys (C, P, G, B, L), greyed with the
  reason until the age or the Axe arrives; unit tooltips carry cost,
  time, hit points, attack, counters and countered-by (`UX-TIP-01`); a
  selected fighter shows its attack and armour after research; the
  selection panel counts soldiers by kind; F1 lists the training keys.
  The six soldiers have placeholders built on the villager's body with a
  weapon each. The corpus bot now trains soldiers, so every corpus digest
  was re-recorded.
- **Not done, deliberately.** Nothing deals a hit yet: attack orders,
  target acquisition, projectiles, stances and death are step 4. Buildings
  have no armour of their own until step 5. The Stone Thrower and the
  other non-slice units stay out of the table; the siege rule is tested
  on the damage type, not on a unit.

### Work record: M4 chunk 3 — fighting (2026-09-12)

- **What landed.** `crates/sim/src/battle.rs` and `formation.rs`: attack,
  attack-move and patrol orders; target acquisition by stance
  (aggressive, defensive, stand ground, passive) with a leash that decides
  how far a unit chases and a memory of what it goes back to; melee hits
  and homing projectiles on the reload; death into a corpse that lies for
  thirty seconds and takes no part in anything; villagers running for
  the Town Center when hit, with one alarm per ten seconds for their
  side; formations (line, box, staggered, flank, or none) laid out facing
  the way the group walks, at the slowest member's pace. `docs/04` §22
  has the design notes.
- **What changed for the player.** Right-click an enemy to attack. With
  soldiers selected the panel offers attack-move (`M`) and patrol (`P`),
  which arm the cursor for one click; the four stances (`Q E I K`, the
  current one starred); and the formation (`Z` cycles it). A selected
  soldier's panel shows its stance and formation and what it is doing.
  Arrows fly, bodies fall and lie, and "UNDER ATTACK" goes up when your
  villagers are hit. The bot now raids in the corpus scenarios, so every
  digest was re-recorded and a `battle-hud` golden image was added.
- **Measured.** The acquisition scan is every fourth tick per unit over
  every entity; `marching-8p` and `crowded` stay inside their ceilings.
- **Not done, deliberately.** Hunting (`docs/07` D15) still waits: animals
  cannot be attacked and there is no carcass. Buildings die without
  rubble and without armour of their own, and towers do not shoot yet:
  step 5. Waypoints (`UX-CMD-04`) and garrison (`UX-CMD-09`) are
  untouched. Attack-move is `M`, not the `A` `docs/03` names, because
  `A` pans the camera.

### Work record: M4 chunk 4 — buildings in combat (2026-09-12)

- **What landed.** Rubble: a building at zero health is the same entity
  marked dying for sixty seconds, its footprint open from the first tick,
  its garrison out, its queue lost, a site refunding nothing. Building
  armour on the kinds table (arrows do the minimum to any building).
  Towers and the Town Center shoot through the same passes as units: the
  Watch Tower one arrow of its own, plus one per unit garrisoned inside
  either. Palisade Wall (Tool), Stone Wall and Gate (Bronze) as one-tile
  buildings placed in runs; a gate goes onto a wall segment of yours and
  shuts while an enemy is within two tiles. Garrison (`UX-CMD-09`): units
  inside cannot be hit or picked, still count toward population, and come
  out on ALL OUT or when the building falls; a villager who runs home
  under attack goes inside. A column on attack-move walled out breaks in.
  `docs/04` §23 has the design notes; `docs/07` D21 the decisions.
- **What changed for the player.** J opens a DEFENCES page in place of the
  build grid: tower, palisade, stone wall, gate, back. A wall is dragged as
  a run with a live count and cost in the top bar; the ghost hatches every
  tile of it. Right-click a tower or Town Center of yours with units
  selected to garrison them; the building's panel shows INSIDE n/cap and
  offers ALL OUT (`T`). A selected tower or Town Center shows its attack
  and armour. Rubble is drawn where a building stood; an open gate shows
  its doors swung back. `mapview --scenario siege` and the `siege-hud`
  golden image show a siege; the corpus bot builds wall runs, gates and
  towers and garrisons, so every corpus digest was re-recorded.
- **Measured.** The gates pass and building acquisition add nothing
  measurable; `marching-8p` and `crowded` stay inside their ceilings.
- **Verified.** Full CI passed on the first attempt for both M4 commits of
  the day: chunk 3 (`6753c84`, run `34696906353`) and chunk 4 (`a978d73`,
  run `34699090008`), on every platform job. The status-document commit
  that followed (`6135fda`, run `34701101338`) failed on macOS in the
  config sweep (`properties_sim`), on a latent bug older than this chunk:
  a building placed and a move ordered in the same tick left the grid
  dirty for the move's connectivity query. Fixed the same day by
  relabelling the grid between commands, with the seed kept in the
  regression file and a unit test for the pair. The subsequent native Mac
  combat/siege checks and remaining readability issue are recorded below.
- **Not done, deliberately.** Repair (`docs/03` §3's cursor table) is not
  in the plan's step and waits; a damaged building stays damaged. The
  Guard Tower is not a slice item. "Automatic gate suggestion at road
  crossings" (`UX-PLACE-03`) has no roads to suggest at. Collapse and dust
  are art (M7); rubble appears at once. The Town Center stays off the
  build panel until Q3 is answered (§6). Hunting still waits.

### Work record: M4 acceptance automation (2026-09-12)

- Added a command-driven 40-versus-40 mixed-army fixture, with a 6,000-tick
  deadline and a per-unit 400-tick inactivity check. Invariants run every
  tick. Both armies converge on the centre of a flat arena; the fixture
  covers a controlled fight, not all terrain or formation combinations.
- The reference battle ends at tick 699 (about 35 seconds), with 17 units
  surviving on side 1 and a longest individual inactivity span of 148 ticks.
  Its test checks 80 spawns, a decisive outcome, recipe/corpus agreement and
  per-tick replay determinism. The `RM-M4-01` marker moved from the old
  one-on-one test to this automated acceptance test; readability stays manual.
- Added only `battle-40v40.ron`, its digest and its golden image. The new
  `mapview --replay` option renders the actual corpus at tick 200. Inspected
  the frame: both armies, ranged fire and the selected unit's HUD are visible.
  Existing replay inputs, digests and reference images remain unchanged.
- Added `simrunner battle` and `simrunner balance`. Both specified counters
  win 10/10 trials on each side: 12 Spearmen versus 9 Light Cavalry, and
  14 Slingers versus 10 Axemen, at equal total resource budgets. Seeds vary
  deployment and each is repeated with owners/sides exchanged. The gate
  requires at least 90% wins separately on each side and no stalled trials.
  CI also runs balance in release with invariant checks on every platform.
- Proved the inactivity detector rejects passive, stopped armies. Temporarily
  removing the Spearman's cavalry bonus made its balance check fail with
  zero wins. Removing the Slinger bonus did not change its win rate in this
  arena; its existing damage-model test remains the check for that exact
  bonus. Restored the original data afterward. No gameplay stats changed.
- Cleaned up the testing plan's stale corpus/image/coverage counts, closed
  M1/M2 backlog, GPU claims and old command-count wording, and documented
  what the new acceptance checks establish and what remains manual.
- Incorporated the concurrent navigation fix `83c9f24` from the default
  branch before completing review; its regression adds one workspace test.
- Local macOS verification: all 355 workspace tests pass, plus all four
  acceptance/CLI tests in release with debug invariant checks. Formatting,
  Clippy with warnings denied, purity, traceability, generated-file freshness
  and art conformance pass.
- Full GitHub CI passed for combined code commit `ecf6cd6` in
  [run 34702500527](https://github.com/bomielke-ukus/new-empire/actions/runs/34702500527):
  lint/purity and preliminary gates (including CLI callers and workflows),
  macOS and additional Linux/Windows tests, release combat/balance trials
  with invariants, performance, the 300-match soak and cross-platform hash
  agreement. This result entry was added afterward with no executable changes.
  [PR #9](https://github.com/bomielke-ukus/new-empire/pull/9) awaited review
  and merge at this checkpoint; its merge is recorded below. No live Mac combat playtest has been performed in this chunk.

### Work record: live Mac combat check (2026-09-12)

- Tested PR #9 head `70df19f`, still awaiting merge. Hardware: MacBook Air
  (Mac16,13), Apple M4, 16 GB, macOS 27.0 (26A428). The native Metal window
  visibly rendered, with the title reporting roughly 60 fps during these
  observations; this is a smoke check, not a performance benchmark.
- **Normal-start checks passed:** launch, readable HUD at the displayed
  window size, Space pause/resume, speed adjustment to 8x, F1 controls and
  Escape dismissal, villager selection, barracks placement/construction,
  and Clubman training. The visible food/population changes confirmed the
  unit was produced.
- **Controlled siege setup:** a local-only bootstrap prepared a Bronze-age
  arena through Spawn/Research commands, with units, buildings and an enemy
  wall/gate. It starts paused and records a replay on normal exit; game
  input, simulation and rendering handlers are unchanged. The temporary
  bootstrap edits were restored afterward, and the production binary rebuilt.
  This distinguishes controlled-fixture evidence from the normal-start pass.
- **Garrison passed:** drag-selected three Bowmen, right-clicked the Watch
  Tower and resumed. At tick 3315, the tower's live panel showed INSIDE 3/5,
  HP 250/250 and population unchanged at 9/35.
- **Resumed after manual unlock. Ungarrison passed:** ALL OUT (`T`)
  returned all three Bowmen to the world; the panel changed to INSIDE 0/5
  and population remained 9/35.
- **Defences passed:** one villager completed a six-segment dragged palisade
  and a four-segment dragged stone wall. Replacing an own palisade segment
  with a gate refunded 5 wood and charged 30 stone. Its doors visibly opened
  during friendly villager passage. The final gate had 350/350 HP and each
  stone wall 400/400 HP.
- **Combat and destruction passed:** three Axemen right-click attacked the
  enemy gate and reduced it to visible rubble. After switching them to
  Aggressive, attack-move sent them through that breach, killed the enemy
  Clubman and destroyed the house; its rubble was visible at tick 12494.
  All three Axemen survived and finished their orders. This native sequence
  used an explicit gate attack before attack-move; automatic breach selection
  against a fully closed wall retains its separate automated test coverage.
- **Native 40-versus-40 run passed functionally:** loaded the committed
  `battle-40v40.ron` at tick 6 and ran at 1x with no tactical intervention.
  The live view showed both armies approaching, projectiles, casualties and
  the surviving orange army. At the final pause, tick 1178, player 0 had no
  living soldiers and player 1 had 17, matching the automated arena outcome;
  the 25 entities still counted by the title included eight remaining corpses.
  The window reported about 60 fps during combat. The captured game content
  was 1280×720 logical pixels; physical display resolution was not independently
  re-measured in this pass. GPU: Apple M4, 10 cores, Metal supported.
- **Replay evidence passed:** the local siege recording contains 94 commands
  and 15275 ticks; production `simrunner verify` reproduced every tick twice
  (final hash `350ffd7c33a118ba`). The native battle recording contains 82
  commands and 1178 ticks and likewise verified (`3780a6da33f68800`). Recordings
  and final-world summaries are retained locally as `mac-siege-played.ron`,
  `mac-battle-played.ron` and matching `mac-*-result.txt` files in the task's
  `work` directory. They are local evidence, not new committed golden fixtures.
- **Readability did not pass.** The owner selected “It needs clearer visuals”
  and added: “I could see arrows flying, but it was quite random.” The observer
  also found infantry roles difficult to distinguish in the clustered fight.
  This is a presentation issue to investigate, not evidence that simulation
  targeting is random. The UNDER ATTACK banner incorrectly displayed the
  age-up subtitle “NEW BUILDINGS AND TECHNOLOGIES AVAILABLE”; confirmed in
  `crates/view/src/hud.rs`, which applies that subtitle to every banner.
  Both findings remain open; no gameplay or presentation fix is claimed here.
- Both native sessions were closed normally and their recordings verified.
  Production sources remain unchanged. PR #9 checkpoint `79ca7e4` passed both
  CI runs (`34704682171`, `34704679626`); the documentation update below will
  trigger its normal rerun. At that checkpoint PR #9 was draft/unmerged; the later closure is recorded below.
- The initial app-control timeouts were traced to a temporary shell launcher;
  a fresh native app bundle was controllable. A process sample showed active
  Metal rendering and no startup panic was found. This is not recorded as a
  demonstrated game startup defect.

### Work record: combat readability follow-up (2026-09-12–13)

- **Problem:** the owner could see arrows but found the fighting random-looking.
  Infantry shared nearly identical bodies with tiny weapons; every projectile
  was a short horizontal mark irrespective of its flight direction.
- **Presentation changes on `codex/combat-readability`, stacked on PR #9:**
  procedural infantry now carry larger, outlined clubs, axe heads, long spears
  with shields, raised slings and curved bows with quivers. A short strike or
  release pose follows the actual reload counter rather than a free-running
  animation. Rendered sprite sheets still take precedence over placeholders.
- Arrows point along their current aim in all eight facings and have team-colour
  fletching. A 200 ms impact spark marks the position of actual damage events;
  repeated hits on one target coalesce, and pause/speed controls apply to the
  effect. Both the native app and replay image renderer collect the same
  per-tick presentation history. Combat rules, costs, targeting, replay inputs
  and simulation hashes are unchanged. Projectiles remain the shared arrow
  placeholder for now; separate sling-stone artwork is not part of this chunk.
- **Attack warning fixed:** typed age-up and attack notifications replace the
  shared text-only banner. Only an age-up displays the buildings/technologies
  subtitle. A HUD regression covers the distinction.
- **Validated locally:** 357 workspace tests passed, including all replay
  digests. New checks cover all eight arrowhead directions and team-colour
  tails, impact expiry/idempotence and replay equivalence. Formatting, Clippy
  with warnings denied, art conformance, generated files, purity and
  traceability passed. The normal release app and an isolated native test app
  built successfully. Four intentionally changed golden images were inspected
  and updated: `army-hud`, `battle-hud`, `siege-hud`, `battle-40v40`; the other
  nine are unchanged. Full code CI passed for `0179152` in run
  `34727546332`: all seven jobs, including macOS, supplemental Windows/Linux
  checks, performance, the 300-match soak and cross-platform hash agreement.
  This acceptance-record update changes documentation only and triggers its
  normal CI rerun.
- **Native recheck passed (2026-09-13):** after the earlier app-control
  timeout, selecting `uk.newempire.codex.readability` resumed the native window
  at tick 6. On the same Apple M4 MacBook Air/macOS 27.0, the same 40-versus-40
  replay ran at 1x with no tactical intervention. The window showed distinct
  weapons, direction-facing projectiles, attack poses and impact cues at about
  60 fps. The owner answered: **“Yes, this is clear enough to proceed.”**
- The battle was paused at tick 835 after player 0's last soldier died.
  The saved world held 17 living player-1 soldiers and 53 corpses (70 entities
  in the title); it matches the automated outcome. Production `simrunner verify`
  reproduced all 835 ticks twice, final hash `9875adee3ccba0d9`, 82 commands.
  The accepted recording is retained locally as
  `work/mac-readability-battle-accepted-played.ron`, with its matching
  `mac-readability-battle-accepted-result.txt` world summary.
- A second short native run specifically verified the **UNDER ATTACK banner
  without the age-up subtitle**, visible near tick 176. It was closed at tick
  366 and its 82-command replay also verified (`91d2af9d6414d07e`). Both windows
  were closed normally. No production code changed during this acceptance pass.
- The isolated app's setup bootstrap remains local in `work/mac-readability-app`
  and `work/mac-playtest/New Empire Readability.app`; production startup and
  Cargo manifests were never replaced. The earlier control timeout is resolved.
  The owner's readability approval completed the native gate. The following
  merge record closes M4; M5 has not started.

### Work record: M4 merged and closed (2026-09-13)

- Merged [PR #9](https://github.com/bomielke-ukus/new-empire/pull/9) as
  `155c98391ba9cacd3526a8d8b7432692783b4dc9`, preserving its ancestry so the
  stacked readability PR could follow cleanly. Its final head `38aba74`
  passed the full PR workflow (`34706310971`).
- Retargeted [PR #10](https://github.com/bomielke-ukus/new-empire/pull/10)
  to the default branch. Verified the new base tree exactly matched its prior
  tested base and the change remained the expected 13 files. Its final head
  `b303d5d` passed the full PR workflow (`34727917977`), then merged as
  `78620a549af067ab4d7669f95641c801a3639f53`. Both merges were guarded by the
  expected head SHA. The merged tree matches the accepted local tree.
- Updated the roadmap and status to mark **M4 landed**, and enabled
  `RM-M4`, `GD-COMBAT` and `GD-STANCE` enforcement in the traceability gate.
  The gate passes with no missing landed requirements. Existing automated
  wall-breach coverage and the documented native smoke scope remain unchanged.
- All 357 local workspace tests and full code CI had passed before merging;
  the owner approved the native battle and both native recordings verified.
  This closure commit changes documentation and traceability enforcement only;
  normal post-merge/closure CI runs remain separate from those completed checks.

### Work record: the Town Center on the build panel (2026-09-18)

- Q3 answered (`docs/07` D22): the Government Centre stays its own
  building. The Town Center is on the villager's build panel, and a second
  one needs a finished Government Centre standing, as in the original;
  `Simulation::can_build` is the non-positional half of `can_place` and
  the panel greys the button with its words ("NEEDS A GOVERNMENT CENTRE").
  The Town Center's button has no key: every letter is taken (`docs/04`
  §23), so it is placed by clicking, and the controls overlay says so.
- The plan below is rewritten for M5, and the three `docs/09` §11 items
  are a parallel track for a second agent.

### Work record: M5 chunk 1 — fog of war and the AI boundary (2026-09-18)

- **What landed.** `crates/sim/src/fog.rs`: a `Fog` per player with a
  visibility count per tile, an explored bitset and the static things last
  seen by anchor tile, recomputed every tick from every standing, living,
  un-garrisoned entity's sight (`docs/07` D23 for why not incrementally);
  the explored bitset and the memories are in the state hash. Two new
  crates: `fogged`, whose `FoggedView` is one player's view of a match
  over `sim`'s public API and re-exports the command and data types an
  opponent needs and nothing that reaches the world; and `ai`, which
  depends on `fogged` and not on `sim`, holds `Difficulty` and an
  `Opponent` seeded from the match whose `think` returns commands (none
  yet), and whose three compile-fail cases prove the world is unnameable
  from there (`TA-AI-01`); they check the error code, not the message,
  after CI's newer compiler reworded it and the first version went red. Who issued a command
  (`Source::{Player, Ai}`) is recorded in the queue and the replay log
  without changing the file format; the last source to name a unit is its
  path priority, and `plan_paths` serves the player's requests first
  (`TA-PATH-06`, whole now). The Town Center gate on a Government Centre
  from the same day is recorded above. `docs/04` §24 has the notes.
- **What changed for the player.** Nothing visible: fog is computed and
  not yet drawn (step 2). `simrunner ai` runs opponents on every side
  headless with invariants on and verifies the recording; they explore
  what their start kit sees and issue nothing.
- **Measured.** The corpus test in debug went from 17 s to about 45 s
  before the stamp was cheapened with a bitset test per tile, and every
  corpus digest was re-recorded for the fog history now in the hash. The
  per-tick fog pass, measured by running the release bench with and
  without it: `marching-8p` p50 0.7 → 1.5 ms and p99 2.5 → 3.5 ms,
  `crowded-map` p50 0.9 → 1.7 ms and p99 2.2 → 3.5 ms, `economy-2p` p50
  0.15 → 0.18 ms and p99 0.18 → 0.23 ms. The gate stays inside its
  ceilings (7.5 ms and 6 ms), so the cost is recorded and not yet paid
  down; the candidates are the memory loop over every static entity per
  player, the full visibility clear each tick and the disc stamp itself.
  A recording with only player-issued commands serialises exactly as it
  did before: `sources` is written only when an opponent issued
  something, so `battle-40v40.ron` and the corpus files did not change
  shape.
- **Not done, deliberately.** Cliffs neither block nor extend sight beyond
  the one-tile bonus for high ground. Rendering the three states, the
  minimap and remembered buildings is step 2. `GD-AI-01` is claimed only
  when an opponent issues a command (step 3).

### Work record: M5 chunk 2 — fog in the presentation (2026-09-18)

- **What landed.** `GD-FOG-01` on screen. `crates/view/src/fog.rs` turns a
  player's fog into a light per tile corner, black beside ground never
  seen and the mean of seen-once and in-sight tiles otherwise; terrain
  vertices carry their corner and both renderers shade each tile from it,
  the GPU reading the corner texture in the terrain vertex shader. The
  scene is built for a viewer: their own things anywhere, others' only in
  sight, projectiles only in sight, and every memory drawn as the building
  or node it was, in the age it was seen, dimmed, not pickable; `Memory`
  gained the owner's age and whether it was a site, so a remembered
  building does not give away an advance made out of sight. The minimap is
  fogged the same way and is now drawn by the rasteriser in the panel's
  corner, so `mapview --hud 1` shows the whole window the game shows. The
  app sees through the player's eyes, uploads the lights once per tick, and
  refuses to place on ground never seen. `mapview --fog 0` shows the whole
  map. `docs/04` §6 and §7 are rewritten to what was built, §25 has the
  notes.
- **What changed for the player.** The map starts black beyond the
  settlement's sight, ground seen once stays dimmed with what was there
  when it was seen, and enemy units are seen only where someone of yours
  is looking. Impact sparks in the fog are not shown.
- **Measured.** The lights are a pass over the map's tiles, once per tick,
  a fraction of a millisecond at Giant size, and not in the simulation's
  budget at all. The corpus digests are re-recorded for the two new memory
  fields in the hash. Every golden image is re-baselined for the fog and
  the minimap; `fog-scout` is new and pins the three states in one frame.
- **Not done, deliberately.** A remembered building cannot be right-clicked
  as a target: it has no entity behind it. Sound in the fog is `docs/05`'s
  rule for when there is sound. Cliffs still neither block nor extend
  sight.

### Work record: M5 chunk 3 — the economy manager (2026-09-18)

- **What landed.** The opponent issues commands (`GD-AI-01` claimed):
  `crates/ai/src/economy.rs` is the build-order planner and the economy
  manager. A thought every few ticks (by difficulty) reads the view and
  orders villagers to the resource furthest below its share, a house ahead
  of the cap, a villager while under the target, the Storehouse by the
  wood and the Barracks for the age gate, the Tool Age when the
  simulation allows it, farms once the food in sight is short, and adopts
  any site nobody is building. `BuildOrder::for_difficulty` is the table
  behind it. The view grew a villager's job, a node's remaining amount, a
  building's queue and the population limit; a memory carries its handle
  (`docs/07` D24). `simrunner ai --stats --save` shows each side and
  keeps the recording. `docs/04` §26 has the notes.
- **What changed for the player.** Two units walking toward each other
  along one line no longer stand where they meet until they give up: they
  step aside and pass (`separation`, `TA-PATH-05` test). Every corpus
  digest is re-recorded for it, and the 40v40 battle and the balance
  trials still pass.
- **Measured.** A Standard opponent on Inland 96: 8 villagers and two
  houses by four minutes, the Tool Age between six and eight minutes, and
  by twelve minutes 16 villagers, four houses, three to five farms, the
  Storehouse, Barracks, Archery Range and Market, on every seed tried.
  Slower than a good player of the original by about a third, mostly for
  want of hunting. Stone and gold stay untouched until food and wood are
  stocked, so the Bronze Age is not reached in twelve minutes.
- **Not done, deliberately.** No scouting: the opponent explores 3–4% of
  the map, what its start kit sees. No soldiers, no reaction to attack;
  step 4. Hunting is still owed, and would be the biggest single gain to
  the opening.

### Work record: M5 chunk 4 — the military manager and scouting (2026-09-18)

- **What landed.** `crates/ai/src/military.rs`: the scout rides widening
  rings to ground not yet seen; soldiers are trained to a composition by
  age from what the side's buildings can train; an alarm at home is
  answered by every soldier at home; a raid goes out at the order's hour
  with `attack_size` soldiers to the nearest enemy building that does not
  shoot back, in sight or remembered, and the army walks into the Town
  Center's arrows only at twice that; Hard builds a Watch Tower. The
  military spends what the economy leaves, less what is saved for the
  Tool Age. `FoggedView::events` passes on the player's own alarms and
  losses. `simrunner ai --difficulty` runs mixed matches. `docs/04` §27
  has the notes, including the two things the first version got wrong.
- **What changed for the player.** Nothing on screen: no opponent is in
  the app yet (M6's setup screen). Under `simrunner ai`, a Hard opponent
  now scouts, raids and defends.
- **Measured.** Hard against Easy on Inland 96 for twenty minutes: Hard
  sees 70–80% of the map, Easy 5%; Hard ends with 20 villagers, 7–8
  soldiers standing and the Tool Age; Easy with 10 villagers and 1–2
  soldiers, having lost houses and villagers to raids. Neither eliminates
  the other in twenty minutes: the armies are small and raids trade
  soldiers for houses. Four-player mixed matches run and replay.
- **Not done, deliberately.** No walls. No counters to what the enemy
  fields (the composition is fixed by age). No victory or defeat: step 5,
  which also decides what "beats" means at a time limit, since twenty
  minutes ends with both Town Centers standing.

### Work record: M5 chunk 5 — victory, defeat and the acceptance run (2026-09-18)

- **What landed.** Conquest (`GD-WIN-01`): `Simulation::standing`,
  `winner`, `over` and `score`, `CommandKind::Resign`, the victory and
  defeat banners in the app. The fourth difficulty: Hardest is Hard with
  a declared 25% gather bonus set on the match (`docs/07` D25). The
  acceptance run: `simrunner versus`, its record
  `tools/simrunner/tests/versus-hard-easy.golden`, the `acceptance` CI
  job (`RM-M5-01`), and the test that plays the first recorded match.
  Two stalls the run found, fixed: a villager sent to a tree with no
  ground beside it, and villagers shut into pockets between farms (the
  simulation re-seats a displaced unit into open ground and the manager
  refuses a placement that seals a pocket). `docs/04` §28 has the notes.
- **What changed for the player.** The match ends: VICTORY when every
  other side is out, DEFEAT when yours is. Two units walking through a
  site going up are no longer dropped into a pocket between buildings.
- **Measured.** Twenty matches, Hard against Easy, thirty minutes each,
  in 86 s of release time: Hard wins 20 of 20, every one on score, none
  by elimination. Scores run 9,500–14,300 to 2,700–7,100. No invariant
  broke and no villager stood idle with work in sight.
- **Not done, deliberately.** No match is won by taking the Town Center:
  the armies are too small and raids trade soldiers for houses. The
  opponent we want ends a match; the one we have wins on points. No
  counters to what the enemy fields, no walls, no hunting, no resign
  key in the app (M6's menu). The nightly job could run more seeds and
  longer limits than CI's twenty.

### Work record: M5 tuning — an army that ends a match (2026-09-19)

- **What landed.** The opponent empties its buildings once an alarm has
  passed (its whole workforce used to sit in the Town Center for the rest
  of the match); the army masses to the attack size and goes at the enemy
  Town Center as one, aggressive; soldiers are trained for food alone
  when wood is short and Hard builds a second Barracks; a side without a
  Town Center keeps gathering and builds one; the scout keeps riding once
  the map is seen. The acceptance limit is forty minutes. `docs/04` §29
  has the notes, one per thing found.
- **What changed for the player.** Nothing in the app. Under `simrunner
  versus`, Hard now ends a match.
- **Measured.** Twenty matches, Hard against Easy: 20 wins, 18 by
  elimination between twenty and thirty-nine minutes, 2 on score at the
  limit. No invariant broke, no villager stuck. 123 s of release time.
- **Not done, deliberately.** No counters to what the enemy fields, no
  walls, no siege. Standard against Standard is not in the record. A
  human will find the assault predictable: it comes from the nearest
  side, at the Town Center, at about twenty minutes.

### Work record: M6 chunk 1 — the shell, the setup screen and the opponent in the app (2026-09-19)

- **What landed.** `crates/view/src/shell.rs`: the title, the setup
  screen, the pause menu and the results, built like the HUD (sprites
  and hit rectangles in HUD pixels, scaled on the way out), and the
  `Setup` model whose `config()` is the one place the screen's choices
  become match parameters. The app has a shell state (title, setup,
  match) around the match it had; the opponents think in its tick loop
  on their own `FoggedView` and issue as the AI; Escape opens the pause
  menu instead of closing the window. `mapview --screen title|setup`
  renders the screens for the golden images. `docs/04` §30 has the
  notes.
- **What changed for the player.** The game opens on a title screen.
  NEW GAME (or Enter) opens the setup: the map (Inland; the rest with
  M8), the size from Tiny 96 to Giant 240, one to seven opponents each
  at Easy, Standard, Hard or Hardest, the population cap 50 to 200, the
  seed with a SHUFFLE, and the seed's map previewed as the minimap will
  show it. A Hardest opponent has "+25% GATHER RATE" beside it. START
  (or Enter) begins the match against opponents that play from the
  first tick. In the match, Escape with nothing to cancel opens the
  pause menu, which pauses: RESUME, RESIGN and QUIT TO TITLE, the last
  two taking a second click. When the match is decided the results come
  up: VICTORY or DEFEAT, why, and each side's score; KEEP WATCHING puts
  the panel away, BACK TO TITLE leaves. `new-empire [SEED]` pre-fills
  the seed; without one the clock picks.
- **Measured.** A Giant map with eight players generates and previews in
  under 0.2 s, so every arrow press regenerates the preview. Four app
  tests drive the flow through the window's own handlers, five unit
  tests pin the screens and the setup model, two golden images pin the
  title and the setup screen.
- **Not done, deliberately.** LOAD GAME, WATCH REPLAY and SETTINGS are
  on the title greyed NOT YET: chunks 2 to 4. The title shows the
  placeholder name (`docs/07` Q5). Civilisation, teams, victory
  conditions and starting age (`docs/02` §13) wait for the content they
  need. A seed cannot be typed: the arrows and SHUFFLE are it. Nothing
  has been clicked on the Mac yet; the screens are verified by the
  handlers and the software rasteriser, as every milestone's first
  chunk has been.

### Work record: M6 chunk 2 — save and load (2026-09-19)

- **What landed.** `crates/save`: a save is the whole `Simulation`
  (which carries its command log, so a save is its own replay,
  `TA-SAVE-01`), the opponents mid-thought and the camera, under three
  version numbers checked before the world is parsed (`TA-DET-06`);
  `Save::verify` replays the log inside and requires the snapshot's
  hash. `ai` derives serde on the opponent; `sim` gains
  `STATE_VERSION` and moves the alarm rate-limit out of scratch so a
  resumed match raises its next alarm when the unsaved one would. The
  app has SAVE GAME on the pause menu and F5, a LOAD GAME screen on the
  title listing the saves newest first from their file names, and a
  `resume` that shares `enter_match` with a new game. `simrunner verify`
  takes a save. `docs/04` §31 has the notes.
- **What changed for the player.** F5, or SAVE GAME on the pause menu,
  writes the match to the saves directory and says so. LOAD GAME on the
  title lists the saves (seed, match clock, when, players); clicking one
  or pressing Enter resumes it at its tick with the opponents where they
  were in their thinking and the camera where it was. A save from
  another build is refused on that screen with both version numbers.
  Saves live under `NEW_EMPIRE_SAVES` or the platform's data directory.
- **Measured.** A save of a Tiny map after 600 ticks of two opponents is
  241 KB of RON; a loaded save continues identically to
  the unsaved match for 300 ticks of opponent play. Three unit tests in
  the save crate, one app test through the handlers, one on the built
  `simrunner`, one golden image.
- **Not done, deliberately.** No save names: the time, seed and tick
  are the name. No delete on the load screen. Saves are plain RON, not
  compressed. The list shows at most ten, newest first, and says how
  many older there are. Nothing has been clicked on the Mac.

### Work record: M6 chunk 3 — replay playback (2026-09-19)

- **What landed.** `save::replays`: a recording is the simulation's
  replay written under a name for when the match started, its seed,
  how far it got and its players, like a save. The app records the
  match when it is decided, when it is left and when the window is
  closed on it, replacing the match's earlier file each time, so a
  match leaves one recording. WATCH REPLAY on the title lists the
  recordings; watching one is the match state with a `Playback` that
  issues the log's commands at their ticks, as `Replay::run` does, and
  no opponents thinking. Tab cycles the viewer through each player's
  fog and then no fog at all (`FogLights::lit`); the HUD, the minimap,
  the banner and the alarm follow the viewer. Nothing the watcher does
  issues a command: `issue` is a no-op in playback and the panels,
  hotkeys, right-click and Delete are looked at, not used. The status
  line shows `REPLAY 12:34/40:00 P2`; the results screen says REPLAY
  OVER where the recording ends. `docs/04` §32 has the notes.
- **What changed for the player.** WATCH REPLAY on the title. In a
  replay: Space pauses, `[` `]` set the speed up to 16×, Tab changes
  whose eyes, Escape's menu has SAVE and RESIGN greyed and QUIT needs
  no second click. Recordings live under `NEW_EMPIRE_REPLAYS` or the
  platform's data directory beside the saves.
- **Measured.** A recorded match watched back to its end reaches the
  recorded match's state hash and command count, in the app test, with
  the viewer changed twice on the way. One unit test in the save crate,
  one app test through the handlers, one more case in the shell tests.
- **Not done, deliberately.** No seeking: a replay runs forward from
  tick 0, and the way back is to watch it again. No recording is
  written for a match that never ticked. A recording says nothing of
  the difficulties; the sides are PLAYER 1 to n. A save's history can
  be watched only by way of `simrunner verify`, not from the title.

### Work record: M6 chunk 4 — settings (2026-09-19)

- **What landed.** `crates/view/src/settings.rs`: `Settings` (the HUD
  size, edge scrolling, fullscreen, and a key per `Control`, seventeen
  general controls named by `winit`'s key names) with `bind` refusing a
  key another control holds, a letter the panels use
  (`hud::command_letters`), Escape and the digits, each with its reason;
  pretty RON with every field defaulted so an older file loads. The
  settings screen: three settings with step buttons, a CHANGE button per
  control that waits for the next key. The app keeps `settings.ron` in
  the data directory, applies every change at once and writes it at
  once, routes its general keys through the bindings (arrows, the keypad
  and `?` stay fixed aliases), and the controls overlay names the bound
  keys. `crates/app/src/keys.rs` turns key names back into keys for the
  four pan keys the camera reads while held. The font gained `[ ] = ;`
  so those keys can be shown. `docs/04` §33 has the notes.
- **What changed for the player.** SETTINGS on the title. Edge
  scrolling's toggle moved from Shift+E to F3 (E is a panel letter, and a
  binding is one key); Home jumps to the Town Center where H did with
  nothing selected. Fullscreen is borderless and takes effect at once.
- **Measured.** Nothing timed; the file is a few hundred bytes. Two unit
  tests in the settings module, one in `keys`, one shell test, one app
  test through the handlers; the overlay and settings screen goldens.
- **Not done, deliberately.** The panels' command letters (build, train,
  research, stance, formation, stop and the rest) are the HUD's tables
  and are not rebindable; `GD-A11Y-02` is met for the general keys only,
  and full rebinding is owed to M7 or M8 with a per-command capture
  flow. No audio settings (there is no audio). No edge-scroll dead zone
  setting, no key for a second binding per control, no mouse settings.
  Fullscreen has not been tried on the Mac.

### Work record: M6 chunk 5 — notifications and the acceptance run (2026-09-19)

- **What landed.** `crates/view/src/notify.rs`: `Notices`, a stack of
  what happened to the side (an attack, a loss, a technology, an age),
  each with a tile to look at where there is one, timed in match ticks
  so it stands still with the match, leaving after thirty seconds, the
  newest five shown; an attack within twelve tiles and twenty seconds of
  an attack on the stack is not added (`UX-NOTIFY-01`). The HUD draws
  the stack above the panel on the left with a mark per kind, and a
  notice with a place is a `Jump` button; the app puts the camera there
  on a click, before the world gets the click. The app raises notices
  from the simulation's alarm and death events for the viewer's side,
  from an age reached (at the Town Center) and from a technology
  finishing (ages excepted). `docs/04` §34 has the notes. The
  `RM-M6-01` run is an app test: title, setup, a skirmish played to
  VICTORY, a save in the middle, the save reloaded, the recording
  watched to its end, every step a button or a key through the window's
  handlers.
- **What changed for the player.** A stack of notices in the lower
  left: UNDER ATTACK, VILLAGER LOST, HOUSE DESTROYED, STONE MINING
  RESEARCHED, TOOL AGE; clicking one with a place looks there. The
  UNDER ATTACK banner stays as it was.
- **Measured.** The acceptance run, headless: a Tiny map, an Easy
  opponent, forty clubmen take the town inside ten minutes of match
  time; the test runs in under ten seconds of wall time with the rest
  of the app's tests.
- **Not done, deliberately.** No sound cues (M7), no minimap flash or
  ping, no "cannot afford" or "population capped" notice (the panels
  grey the button and say why), no notice for an idle unit at a rally.
  The M6 run has not been done by hand on the Mac; `docs/06` says so.

### Work record: a downloadable Mac build (2026-09-20)

- The owner asked for a build to test on the Mac. Nothing in the
  development environment can produce one (Linux, no Apple SDK), so CI
  does: `.github/workflows/mac-build.yml` builds `New Empire.app` on an
  Apple Silicon runner on every push to `main` and on demand, and attaches
  it to the run as `New-Empire-macOS-<commit>` for thirty days.
  `scripts/bundle-mac.sh` lays the bundle out (the release binary,
  `assets/sprites`, `packaging/macos/Info.plist` with the version and run
  number filled in, `PkgInfo`), ad-hoc signs it and zips it with `ditto`,
  which keeps the bundle's permissions. Without those tools it still
  assembles the layout, which is how it was dry-run on Linux.
- A double-clicked bundle runs with `/` as its working directory, where
  the old lookup (`assets/sprites` in the working directory or an
  ancestor) finds nothing, and the game would have fallen back to
  placeholders without a word. `view::sheets::candidates` now looks beside
  the binary and in `Contents/Resources` first, then the working directory
  and its ancestors. A unit test pins the order; `mapview` copied into a
  bundle layout and run from an empty directory loaded the villager set.
- The first run of the workflow was by hand on the development branch;
  `main` builds on its next push.
- Not done: the bundle is not notarised, so the first launch of a
  downloaded copy goes through Privacy & Security, Open Anyway (the
  README says how); it is Apple Silicon only; it has no icon.

### Work record: M7 chunk 1 — the audio engine (2026-09-20)

- The owner played the downloadable Mac build and reported that it plays
  well, which closes the Mac pass owed on M6 as far as playing goes; the
  save, load and replay steps by hand on the Mac are not separately
  confirmed. `docs/06` M6 says so.
- `crates/audio`, pure: `Bus` (UI, voices, world, music), `Cue` (the
  bark and the selection call per class, the swing per task, hits on
  units and buildings, deaths per class, completed, trained, deposited,
  research, a fanfare per age, click, invalid, alarm, loss), `Clip`,
  `Library`, `Listener`, `Play` and `Mixer`: four voices per cue on the
  wall clock, ±5% pitch from the mixer's own generator, round-robin
  never twice running, gain and pan from the listener with an
  off-screen floor of 0.2 (`TA-AUDIO-01`, `UX-AUDIO-02`).
  `placeholder.rs` synthesises every cue's clips at 22,050 Hz.
  `events.rs` maps a tick's events to cues through one player's fog
  (`TA-AUDIO-02`).
- `crates/sim`: `Task` and `WORK_PERIOD`; events `Completed`,
  `Trained`, `Researched`, `Deposited` and `Work`, the last raised by a
  villager gathering within reach or building once every sixteen ticks,
  staggered by slot. Events are not state: no hash, corpus or replay
  moved; `check-sim-purity` passes.
- `crates/app/src/sound.rs`: `Speaker` (silent, a recorder for tests,
  the device), `Device` on `kira` with a sub-track per bus and every
  clip decoded once, `recordings` loading `assets/sounds/<cue>/*.wav`
  over the placeholders. `main.rs`: the bark raised in `issue` before
  the command is queued (`UX-AUDIO-01`), the selection call at every
  place the selection is set, a click in `do_action` and on shell
  buttons, a buzz on a greyed panel button, the tick's cues in
  `tick_once` through the viewer's fog, the listener from the camera
  each frame, the device opened after the settings in `main`.
  `kira` is `default-features = false` with `cpal` and `wav`.
- Settings: `volumes` (four percentages, music at 70 by default) with
  `volume` and `step_volume`; `ShellAction::Volume`; the settings screen
  widened to 800 with a VOLUME column beside the keys. The
  settings-screen golden image rebaked; the battle goldens moved within
  tolerance and were restored.
- CI: the Linux lint and test jobs install `libasound2-dev`, which
  `cpal` builds against. The bundle script copies `assets/sounds` when
  it exists.
- Tests as `docs/09` records them; `TRACEABILITY_LANDED` gained
  `UX-AUDIO` and `TA-AUDIO`. Nothing has been heard on the Mac: the
  device is opened there for the first time by the next build.

### Work record: M7 chunk 2 — the score and the beds (2026-09-21)

- Windows dropped from the CI matrix at the owner's request: nothing
  targets it, and its job was the slowest. The determinism check now
  compares Linux and macOS. README, `docs/04`, `docs/06` and `docs/09`
  say so.
- `crates/audio/src/score.rs`: `Layer` (a stem per age, the combat
  stem, four beds) with folder names; `Fade`; `Score` deciding the
  cross-fades and the combat stem from the age, the count fighting in
  view and the time (`CROSSFADE_MS` 4,000, `COMBAT_IN_MS` 1,000,
  `COMBAT_OUT_MS` 3,000, `COMBAT_HOLD_MS` 6,000,
  `FIGHTING_FOR_COMBAT` 6); `Ground` and `Ambience` deciding the beds'
  levels from the ground under the camera (`BED_FADE_MS` 2,000,
  `BED_GAIN` 0.35). `Library` holds a loop per layer beside the cues.
- `placeholder.rs`: a `Loop` builder with a seam cross-fade; the four
  stems, the combat stem and the four beds synthesised (`docs/04` §36).
- `crates/app/src/sound.rs`: `Speaker::fade` and the device's loops,
  started silent and tweened; `Recording` for the tests holds plays and
  fades; recordings load a layer's loop from its folder. `main.rs`:
  `hear_the_match` every match frame (the view surveyed every five
  ticks or half a second for the fight and the ground, the age every
  frame), `hear_nothing` every shell frame.
- Tests as `docs/09` records them. Nothing has been heard on the Mac.

### Work record: M7 chunk 3 — the visual feedback (2026-09-21)

- `crates/sim`: `Event::Hit` carries `from`, where the blow came from;
  `Event::Felled` is raised when a node is used up, with the node's
  tile and the last gatherer's. Events are not state: nothing hashed
  or saved moved.
- `crates/view/src/feedback.rs`: `CombatFeedback` keeps impacts, puffs
  (a kill's five motes thrown the way the blow went, a building's
  rising ring of ten, a hammer's two), falling trees and the attacks
  that mark the edge; `decorate` nudges the struck sprite away from
  the blow for three ticks, draws the spark, the motes and the falling
  tree; `edge_indicators` draws the red chevron at the view's inset
  edge for an attack on the viewer's own out of view, one per twelve
  tiles per three seconds, blinking after the first. `scene.rs`: a site
  in three stages (pegs, the lower half, most of it) by clipping the
  building's frame from the top; a bush or vein drawn at half to full
  size by what is left. The app and `mapview` add the edge marks to the
  UI layer.
- `mapview`: the `fell` scenario (eight villagers on a tree, three on a
  bush, three on a vein); a note on stderr of the start tile and of
  every felling, for whoever picks a golden's camera and tick.
- Tests as `docs/09` records them; goldens `site-stages`,
  `felled-tree`, `edge-mark` added, three rebaked.

### Work record: M7 chunk 4 — tooltips, hints and the rest of the notifications (2026-09-21)

- `crates/view/src/hud.rs`: `Button::tip` and `Button::lacks`; unit,
  building and technology tooltips built from the kind and technology
  tables (`unit_tip`, `building_tip`, `tech_tip`, `effect_words`); the
  tooltip box drawn above the panel by the hovered button, the reason
  last when greyed; `HudInput::hint` and `HudInput::flash`; the hint
  line centred above the panel; the bar's resources boxed red when
  flashed; `Hud::hint` for the tests.
- `crates/view/src/hints.rs`: `Hint`, `Keys`, `Conditions`, `Hints`
  and `conditions` (`docs/04` §38). Settings gained `hints` and
  `hints_shown`; the settings screen a HINTS row; `ShellAction::ToggleHints`.
- `crates/view/src/minimap.rs`: `Mark` and `render_marked`;
  `feedback.rs` keeps the viewer's losses and gives `minimap_marks`.
- `crates/audio`: `Cue::Idle` and `Cue::Poor` with placeholders;
  `Event::Trained` carries `idle`, and the idle chime is the owner's.
- `crates/app`: the hints read from the match each frame, a hint's
  count written to the settings file as it starts, the attack a passing
  condition for ten seconds after the bell; a greyed click short of a
  resource flashes it and plays the line; the minimap re-rendered with
  its marks eight times a second while one is up.
- `mapview`: `--hover-button LABEL` and `--hint 1`; the minimap drawn
  with its marks. Goldens `tooltip-hud` and `hint-hud` added,
  `edge-mark` rebaked. `TRACEABILITY_LANDED` gained `UX-TIP`.

### Work record: M7 chunk 5 — the performance pass and the playtest handoff (2026-09-21)

- `crates/sim`: `Simulation::step_timed` and `Timings` (`docs/04` §39);
  the fog of war incremental (`Scratch::sight`, `cover`, `fresh`,
  `touched`, `aged`; `Fog::see` reporting the first observer, `unsee`,
  `forget`, `observers`); `Violation::FogDrift` and the recount in
  `check`; `bucket_mobiles` shared by separation and `acquire`;
  `nearest_enemy` through the buckets; the acquisition filter reordered.
  The corpus digests and the versus record are unchanged: the
  optimisations are exact.
- `tools/simrunner`: `Style::Melee` and `Style::Opponents`; the
  `battle-400` and `opponents-8p` benchmarks; `Scenario::play` (the
  recording replayed, the opponents live where there are any, checked
  against what they said when recorded); `bench` stepping the
  simulation itself instead of `Replay::run`, whose per-tick state hash
  every earlier number had included; `--stats` printing the phase table.
  `perf/budgets.ron` reset to three times the new p99s, with the two new
  rows; the CI job summary prints the phases.
- `crates/view/src/perf.rs`: `Series`, `Meter`, `Readout` and the lines
  of the box; `HudInput::perf` and the box in the top-left corner.
- `crates/app`: `F4` toggles the readout (unbindable; a binding on `F4`
  wins); the frame recorded each frame, the tick through `step_timed`,
  the opponents' thinking timed.
- `mapview --perf 1`; golden `perf-readout` added.
- `docs/09` §8 rewritten with the phase table against `docs/04` §12 and
  the method; §9.1 the `RM-M7-01` observation sheet.
- After the merge: the `Playtest build` workflow, a GitHub Release with
  `New Empire.app` zipped beside the player's `READ ME FIRST.txt`
  (`packaging/macos`), cut by name from the Actions tab or a
  `playtest-*` tag; `scripts/bundle-mac.sh` stages that folder for both
  workflows (README, "Playtest builds").

### Work record: playtest-2 — repair (2026-09-22)

The owner's choice while away from the Mac (`docs/10` §5 debts a 1997
player trips over): repair, waypoints, hunting, and attack-move on `A`,
each its own commit.

- `crates/sim`: `Order::Repair` and `CommandKind::Repair`; `tick_work`
  walks a villager up to a site or a damaged building alike (`Job`);
  `repairs()` after construction: at build speed, as many repairers
  counting as of builders, paid when it starts by `repair_due` (half the
  cost in proportion to the health missing, rounded up), the paid mark
  kept in the building's `work` while anyone is at it, the repairers
  stood down when the side cannot pay or the building is whole;
  `Simulation::repairable`. Demolition stops repairers as it stops
  builders. `docs/02` `GD-BUILD-02`, claimed by two tests in
  `behaviour_siege.rs`.
- `crates/view`: REPAIRING / GOING TO REPAIR in the status line.
- `crates/app`: right-click on a damaged building of the player's with
  villagers selected repairs it (`UX-CMD-01`'s row), the cursor a cross
  over it (the system has no wrench); the villagers answer.
- Not done at the time: the AI did not repair. It does since the work
  record "the opponent hunts and repairs" below.

### Work record: playtest-2 — waypoints (2026-09-22)

- `crates/sim`: `CommandKind::Queued(Box<CommandKind>)`, a waypoint
  holding any job-giving command (`queueable`; a stop or a nested
  waypoint fails validation, `CommandError::NotQueueable`); `Pending`
  (an order and its trip) and the entity store's `queue` column, read
  through `queue_at` and grown on demand by `queue_mut` so a save from
  before loads, hashed only when non-empty so the corpus digests stand.
  `apply_queued` applies the command inside as if given outright, which
  resolves it fully (the site placed and paid, each unit's slot in the
  formation and its trip), then takes what was set for a busy unit off
  again onto its queue and puts its job back; `advance_queues` at the end
  of the orders pass starts the next job the tick a unit falls idle, a
  patrol from where it stands. A job given outright, or a stop, clears
  the queue. `behaviour_waypoints.rs`: three tests claim `UX-CMD-04`.
- `crates/view`: `scene::order_point` and the marks (`UX-CMD-11`): a
  dotted line from the unit through where each job is headed, a flag
  over each queued one, a queued building its own site; the status line
  reads "MOVING, THEN 2 MORE".
- `crates/app`: Shift held while any order is given makes it a waypoint
  (`issue`), so right-click, the targeting clicks and building placement
  all queue; the units answer. One test.
- `mapview --scenario waypoints`; golden `waypoints`.

### Work record: playtest-2 — hunting (2026-09-22)

- `crates/sim`: `kinds::huntable`; an attack on nature's animal is
  allowed, a villager's with `Then::Hunt` so the kill turns into
  gathering the carcass; a hit animal runs six tiles from the hunter
  through its wander; a dead animal lies `CARCASS_TICKS` (three minutes,
  `decay_ticks(kind)`) with its food on it, `gatherable_by` while it
  lies; nature's animals are still never acquired on a unit's own.
  `docs/02` `GD-ECON-06`, `docs/07` D15 closed; `behaviour_hunting.rs`.
- `crates/view`: the corpse span per kind; HUNTING in the status line.
- `crates/app`: right-click on an animal with villagers selected hunts
  it (crosshair); a carcass is a gather target.
- Not done at the time: the opponent did not hunt (it does now, below);
  no boar (`docs/02` §3.2), which
  fights back and is M8's.

### Work record: playtest-2 — attack-move on `A` (2026-09-22)

The owner's call (`docs/07` D26): the arrow keys pan by default, `A` is
attack-move as `docs/03` `UX-CMD-02` always said, and WASD is a binding
away on the settings screen, which then takes `A` back from attack-move.
`Settings` defaults, the HUD's key on ATTACK MOVE, the controls overlay
and the settings screen follow; goldens rebaked. The panel's command
letters are still not rebindable (`GD-A11Y-02`).

### Work record: the opponent hunts and repairs (2026-09-22)

- `crates/sim`: a carcass's clock stands still while anyone has it as a
  gather target, walking to it, working it or carrying from it
  (`GD-ECON-06` amended: "decays if left"). Before, a lone hunter lost
  more than half of every kill: one villager needs about five minutes to
  gather 140 food at the spec's rate, and the carcass lasted three.
- `crates/fogged`: `Job::Repairing` and `Job::Hunting`; a carcass with
  food on it is listed in the sightings (`Sighting::carcass`), as a player
  sees it lying there; `FoggedView::repair_cost`, what a repair of one of
  the player's own buildings would be charged now.
- `crates/ai`: the economy manager hunts (`GD-AI-02`). Live animals in
  sight within `HUNT_RANGE` (12) tiles of a drop-off are the herd; a hunt
  starts only while the bushes and farms near home hold less than
  `HUNT_WHEN_FOOD_BELOW` (300) food and no carcass lies waiting, with at
  most `BuildOrder::hunters` out at once (Easy 1, Standard 2, Hard 3; a
  save from before reads 2): an idle villager picked for food goes after
  the nearest animal, and one food gatherer a thought joins the hunt. A
  hunter counts as a food gatherer. Carcasses are food nodes, but not for
  the farm count or the rally point, since they do not last. It repairs:
  the most damaged of its buildings below three quarters of its health,
  with no enemy soldier within eight tiles, gets a villager, the Town
  Center two, the cost counted against the stock at once.
- Why the threshold: meat is gathered no faster than berries
  (`GD-ECON-02`) and the herd is farther away, so a hunt that competes
  with the bushes costs food. Hunting whenever the herd was in sight left
  a Standard opponent a villager short at eight minutes; hunting only
  once nothing else was near never happened in twenty minutes on six
  seeds. As the home bushes run low, every difficulty hunts on every seed
  tried, mostly from the seventh minute.
- Tests: the carcass clock in `behaviour_hunting.rs`; an opponent that
  hunts its home herd and one that repairs a house after a raid in
  `tools/simrunner/tests/ai_economy.rs`, both claiming `GD-AI-02`.
  `versus-hard-easy.golden` rewritten: Hard still wins 20 of 20
  (`RM-M5-01` needs 18), but 8 by elimination and 12 on score at the
  forty-minute limit, where it was 18 and 2. Repair is the reason: Easy
  mends its Town Center between Hard's waves. With repair switched off
  and hunting kept, six of the seeds that moved all ended by elimination
  again at about their old times.

### Work record: playtest-4 — per-farm reseed (2026-09-22)

The owner's go on the four gaps `playtest-4` closes: per-farm reseed,
rebindable panel letters, a panel highlight for finished research, and
positional ambient beds, each its own commit.

- `crates/sim`: `docs/02` `GD-ECON-05` asks for a reseed switch "per-farm
  and globally". `Player::auto_reseed` stays the side's switch and a new
  farm's setting; `Player::reseed_exceptions` holds the farms whose own
  switch differs, hashed only when non-empty so recorded matches stand;
  `farm_reseeds`, `set_farm_reseed`, `set_auto_reseed` (which clears the
  exceptions, so every farm follows). `CommandKind::SetFarmReseed`; a farm
  removed leaves the list. One sim test.
- `crates/view`: a farm's panel shows and flips its own switch
  (`Action::ToggleFarmReseed`); the Town Center's and the Market's the
  side's. The "wood too low to reseed" notice counts only farms whose
  own switch is on.
- `crates/app`: R on selected farms sets them all to the opposite of the
  first's. One app test.

### Work record: playtest-4 — rebindable panel letters (2026-09-22)

`docs/02` `GD-A11Y-02` asks for full key rebinding; until now the
settings screen moved the seventeen general keys and the panels' command
letters were fixed.

- `crates/view` settings: `Settings::letters` maps a letter to the key
  it has moved to; a letter left out answers to its own key, so older
  files load unchanged. `letter_key`, `letter_for`, `letter_shown`,
  `bind_letter`. A letter keeps its meaning on every panel; only its key
  moves. Onto a key another letter holds, the two swap, so no panel can
  have two commands on one key. Escape, a digit and a key a general
  control holds are refused with the reason. A general control is
  refused a key a letter answers to (the pan keys excepted, as before,
  `docs/07` D26), and may take one a letter has left. One unit test.
- `crates/view` shell: the settings screen has two pages, the general
  keys and PANEL LETTERS (A to Z in two columns, each with CHANGE),
  switched by a button at its top right. Capture is per control or per
  letter (`Capture`).
- `crates/view` HUD: a button's key corner, its tooltip's first line and
  the controls overlay's letter rows show the key the letter answers to.
- `crates/app`: a key press finds its letter through the settings; `F4`
  opens the timings only while no letter has moved onto it. One app test:
  H moved to F6 on the screen and kept in the file, Space refused for B
  with the reason, then in a match F6 places a house, H does nothing, and
  the button's tooltip and the overlay say F6.
- `tools/mapview`: a `settings-letters` screen and golden; the settings
  screen golden rebaked for the PANEL LETTERS button.

### Work record: playtest-4 — the panel highlight for finished research (2026-09-22)

`docs/03` §6.3 lists "fanfare, panel highlight" for research or age-up
complete; the fanfare and the notice were in, the highlight was not.
It is now a light-gold ring on every command button the finished
technology opened, for as long as its notice stays up.

- `crates/view` HUD: `opened_by(action, tech, player)` says whether a
  button's action is open now and was not without that technology (or,
  for an age, before it): an age opens its buildings, units and
  technologies, a technology the unit its line becomes and what needed
  it. The rule reads the tables, not the sim's refusals, so a button
  the side cannot afford is still ringed. `HudInput::fresh` carries the
  side's recent technologies with the tick each finished;
  `Button::fresh` is drawn as the ring for `FRESH_TICKS` (the notice's
  thirty seconds of match time). One unit test.
- `crates/app`: records each technology and age the viewed side
  finishes, clears the list for a new match or a change of eyes in a
  replay. **A bug fixed on the way:** the app found a new technology by
  counting past the old length of the side's list, but that list is in
  id order, so a technology earlier in the table finishing after a later
  one (the Bronze Age after Woodworking, say) was missed and the last in
  the table announced again. It now compares the lists. One app test,
  which fails on the old counting.
- `tools/mapview`: `--fresh` rings what the side's technologies opened as
  if each had just finished; the `ages-fresh-hud` golden.

### Work record: playtest-4 — positional ambient beds (2026-09-22)

`docs/05` §5.1 asks for ambient beds that are "low, looping,
positional"; they were low and looping and followed the view as a
whole.

- `crates/audio`: `Fade` carries a pan; `Ground::across` holds where
  each kind of ground lies across the view; `Ambience` keeps a pan per
  bed beside its level, scaled by the world sounds' width, and fades a
  bed whose place moved by 0.1. A bed going quiet keeps its place. One
  unit test.
- `crates/app`: the survey places each on-screen tile by where its middle
  projects in the window, and leaves out the tiles of the view's
  bounding box that are off screen, so the fractions are of what is
  seen. The device glides a loop's panning with its volume. One app
  test; the score test now points the camera at its villager, whose
  explored ground was off screen and heard only through the old box.
- Not heard here: this container has no audio device, so the pans are
  tested as the numbers the device is given. Whether they sound right is
  for the Mac.

### Work record: the name, and the keys in the release notes (2026-09-25)

The owner named the game and asked for the keys in the release notes.

- **The name** (`docs/07` D27). The owner's first choice was *Brenden's
  Age of Empires*; *Age of Empires* is Microsoft's trademark and the
  builds are public downloads, which was raised, and the owner chose
  *Brenden's Empires*. The title screen, the window, the bundle's name,
  display name and identifier (`dev.brendens-empires.game`), the app,
  folder and zip the player unzips, the release title and asset
  (`Brendens-Empires-macOS-<name>.zip`), the note, the README and the
  specs' titles say it. The code name `new-empire` stays on the
  repository, crates, binary, environment variables and the data folder,
  so settings, saves and recordings made so far are found. The pixel font
  gained an apostrophe.
- **The keys** in every playtest release's text: `mapview --keys` writes
  the controls overlay's two columns, from the same tables and the
  default settings, as `packaging/macos/KEYS.md`, with the mouse spelled
  out; the release workflow appends it after the note, and a rerun of a
  release now replaces its text as well as its zip.
  `scripts/check-generated.sh` regenerates it and fails on any
  difference, so a key moved in the game cannot be left wrong in the
  notes. `playtest-4`'s text predates this; the next release carries it.

### Work record: hunting that pays from the start (2026-09-25)

The owner, playing: hunting should come earlier and be worth more. They
chose the strong version: meat at 0.75 a second against 0.45 for
berries, 200 food a gazelle, four gazelles seven tiles out, and the
opponent hunting from the opening.

- **What the numbers alone did not fix.** A hit gazelle ran six tiles
  and a villager needed three hits, so every kill ended 19 to 22 tiles
  from the Town Center after a chase of most of a minute, and each 10
  food meant walking twenty tiles each way: slower than the bushes
  however fast the meat came. Measured, not guessed: a Standard opponent
  hunting from the opening fell to 8 villagers at eight minutes. So a
  hit animal now bolts `BOLT_TILES` (2), and villagers carry +2 attack
  against animals, so two hits take a gazelle and the kill lies about
  nine tiles out.
- `crates/sim`: `MEAT_GATHER_RATE` (0.75) as the base when the node is a
  carcass, through `Modifiers::gather_rate_from`, so food bonuses apply
  to meat as to berries; the gazelle holds 200; the start kit's herd is
  four gazelles in a 2×2 group seven tiles out, searched for over five
  tiles so every start gets all four (the old line of three could lose
  one: seed 5's second player had two). Across 59 seeds every start's
  fourth gazelle is within 9.9 tiles. One sim test.
- `crates/ai`: the hunt starts with the match, up to the difficulty's
  hunters (Easy 1, Standard 2, Hard 3), one carcass at a time; the
  "food near home below 300" condition is gone. Food gathered by eight
  minutes, seeds 1 to 5: Easy 560 to 800 (was 510 to 660), Standard 640
  to 930 (was 540 to 630) with 10 to 14 villagers, Hard 740 to 940 (was
  620 to 730).
- The map generator changed, so every corpus replay on a generated map
  was re-recorded from its scenario and its digest refreshed in the same
  commit, deliberately: the old commands named entities whose ids the
  extra gazelle had moved. The damage matrix shows the villager's bonus.
  The Hard-against-Easy record is rewritten; see the commit for the
  tally. Golden images on generated maps are rebaked.

### Work record: the art, first step (2026-09-25)

The owner asked where art could come from; of free packs, a hired modeller
or models made here by code, they chose the last (`docs/08` §9 step 3).

- **Rendering here.** Blender 4.5 LTS renders on this machine's CPU. The rig
  now names Cycles with no bounces as its engine: EEVEE without a GPU ran at
  about twenty seconds a frame, Cycles under one. The engine fallback in
  `rig.py` never reached Cycles (the engine property's static list holds
  only built-in engines), which is fixed. The villager is re-rendered on
  Cycles so every set comes from one engine.
- **Buildings.** The rig anchored buildings like units, at the frame's
  bottom; the renderer places a building by its footprint's centre, so the
  building classes now anchor there (`rig.json`; `atlas rig` checks it; the
  lowest-pixel rule in `atlas validate` allows the footprint's half-height).
  `render_sheet.py --still` renders a building square to the grid.
- **The kit and the first two.** `tools/render/kit.py`, `slice.py` and
  `scripts/render-sprites.sh`; the spearman (bronze cone helmet, spear,
  shield, a thrust) and the house (mudbrick, thatch, the owner's cloth over
  the door; three construction stages, finished, rubble). Golden images with
  the villager, the spearman or a house are rebaked.
- **Next:** the other units and buildings once the owner has seen these two.

### Work record: the art, the infantry (2026-09-29)

The owner took the look and said go; `playtest-5` went out first.

- The clubman (a club), axeman (bronze cap, axe), slinger (headband,
  sling whirled overhead), bowman (linen cap, a bow in the left hand drawn
  with the right, a quiver over the shoulder) join the spearman. Weapons are
  thicker than the first spear and lean out from the body, so they show
  past the figure's outline when it faces the viewer; at 34 px the headgear
  and the weapon are what tells the soldiers apart.
- **A bug fixed in `atlas`:** `Palette::nearest` skipped the player ramp but
  not the reserve (233 to 238), so a bronze helmet quantised into an index
  with no colour of its own and `validate` rejected the set. It skips the
  reserve now; a unit test sweeps colours through it.
- The swordsman, heavy cavalry, priest and stone thrower in `docs/05`'s slice
  list have no kinds in the simulation yet, so they are not modelled.
- **A regression caught and fixed in picking.** Units are picked by the
  opaque pixel under the cursor. The rendered figures have a gap between
  their legs, so a right-click on the middle of an enemy soldier near its
  feet fell through to the ground and became a move (the app test on
  attack-move and stances caught it). `selection::pick` now takes a click
  within `PICK_SLACK` (3) window pixels of a drawn pixel.
- **The riders.** `kit.Rider`: a horse whose legs swing in diagonal pairs at
  the walk, a seated rider who carries the weapon and thrusts with it, and a
  fall onto the side that slides back onto its own tile. The scout (a pale
  horse, a javelin, bare-headed) and the light cavalry (a bay, a bronze cone,
  a lance).
- **The buildings.** Every building kind the simulation has but the walls
  and gate, which the renderer draws as joined runs: the Town Center
  (three tiles, a hall with an upper storey and a flag), Storehouse (an
  open shed of sacks and jars), Barracks (flat roof, a spear rack), Farm
  (rows of crop), Archery Range (hut and targets), Stable (stalls and a
  paddock), Market (awnings of the owner's colour), Watch Tower (one tile),
  and the Bronze Age Temple, Academy, Siege Workshop and Government Centre.
  Each has three construction stages (slab, half walls, full walls under
  scaffolding), the building and its rubble. Until now the renderer drew
  a rising site as generic pegs and then the finished frame cut short, and
  rubble as a generic pile; `Atlas::stage_frame` and `Atlas::own_rubble`
  now give a rendered set's own frames, and the old drawing remains for
  kinds without one.
- **What the map is made of.** The tree, berry bush, gold and stone veins
  (one standing frame each) and the gazelle (`kit.Animal`: it grazes at
  rest, walks, tosses its head, falls onto its side and lies as the
  carcass). They belong to nobody, so `atlas` knows them as neutral sets:
  no player colour, and a node needs only its idle frame.

### Work record: the art, walls and the gate (2026-10-03)

The last kinds drawn by the old placeholder code are rendered now.

- **A wall is a post and its arms.** A wall is laid a tile at a time, each
  tile its own entity, and a run has to read as one wall whatever way it
  turns. A wall's set holds its post as the finished frame and, as frames
  of their own, an arm from the post to the tile's edge or corner in each
  of the eight directions (`arm`). The scene draws each tile's post and an
  arm toward every wall or gate of the same owner beside it
  (`crates/view/src/walls.rs`): a diagonal is joined only when neither
  tile between holds a piece, so a corner turns through its tile, and
  both tiles of a joint always reach for each other. Only what the viewer
  is shown counts, so an arm never points at a wall hidden in the fog.
  An arm toward the viewer is drawn over its post and one away under it;
  one running sideways on screen goes under too, because a diagonal arm's
  inner end is cut to the pier's corner and that cut faces the viewer
  from behind the pier. The run being dragged joins up the same way.
- **The gate turns along its wall.** Its set holds it `shut` and `open`
  in four orientations, the line of the walls it stands in (x, y, either
  diagonal), and the scene picks the line from its neighbours; a wall
  joins a gate only along that line. Its stages are square, the same
  whichever way it will face.
- **The models.** The palisade: a stout post banded in the owner's
  colour, rows of sharpened stakes lashed with rope; the stone wall: a
  square pier banded under its cap, crenellated stretches; the gate: two
  towers with the owner's banners, a lintel, two doors across the passage
  or swung back. `atlas` knows the new frames (`WALL_PIECES`,
  `GATE_PIECES`) and requires them of those sets alone; an arm is the one
  frame whose anchor may lie beside its pixels, since it is drawn on its
  post's.
- **The atlas is trimmed.** With these three sets the atlas passed 8192
  rows, the texture size the GPU path asks wgpu for. Each rendered frame
  is now packed as its drawn pixels rather than its whole cell, to edges
  on the sheet's scale so a frame drawn at 1× samples the same pixels; the
  rendered art takes half the room it did. At zoom 0.5 a trimmed frame
  samples from a different starting pixel, which moved some shading in
  `fog-scout`; the falling tree leans by the tree's drawn height now,
  which moved a few pixels in four others.
- **Goldens:** `siege-hud` rebaked with the joined palisade and its gate,
  and a new `walls` scene (`mapview --scenario walls`): a corner, a T, both
  diagonals, gates open and one held shut, a lone post.

### Work record: the art, the villager at work (2026-10-03)

The attack swing stood in for every job; now each job has its own.

- **The villager is built like the rest.** It was the greybox script's
  until now; `kit.Villager` builds it on the soldiers' figure (the same
  proportions, the owner's tunic, a stone hatchet) in `slice.py`, and the
  greybox script is gone. Its five animations are every unit's.
- **Tasks** (`docs/05` §2.2), six frames each, looping: **chop** (the
  hatchet swung into the trunk), **mine** (a pick brought down to the
  vein), **farm** (a hoe to the ground), **build** (a mallet, for repair
  too) and **forage** (bent to the bush, picking with one hand and then
  the other, and for butchering a carcass). Each tool shows only on its
  own animation.
- **Carry walks**, eight frames at the walk's pace: logs on the shoulder,
  a basket of berries, a basket of gold, a stone block in both arms.
- **The game picks** (`scene::villager_anim`): a villager working a tree
  chops, a vein mines, a farm hoes, anything else forages; building or
  repairing hammers (repairing showed the villager standing idle until
  now); walking with a load carries it. A set without these frames swings
  and walks as before.
- **Goldens:** every scene with a villager rebaked.

### Work record: the ground's grain (2026-10-03)

The owner chose a grain over the blended ground, over full tile sets
(`docs/07` D28).

- **The patches.** `slice.py` models a tile of each ground type: blades
  of three greens, pebbles and clods on earth, hardpan cracked into
  plates, wind ripples on sand, close ripples and long swells on water,
  leaf litter and twigs on the forest floor, drifts on snow. Each is laid
  again on the eight tiles round it and rendered through the terrain
  view, so the render is one period of an endless field and tiles without
  a seam.
- **The sheet.** `atlas detail` turns the eight renders into
  `assets/terrain/detail.png`: a greyscale layer each, 128 by 64, its
  diamond averaging 128 (no change to the colour) and varying by a set
  contrast per type, strongest on grass and litter, faint on water and
  snow. `atlas validate` checks it; `scripts/render-sprites.sh` renders
  the `ground_*` subjects and composes them.
- **Drawing it.** `TerrainVertex` names the texel each tile corner maps
  to in its type's layer; the terrain shader reads it nearest in the
  fragment stage and the rasteriser per pixel, and both multiply the
  colour by it (`view::detail`). The app and `mapview` load the sheet
  from beside the sprites, and the Mac bundle carries it; without it the
  ground draws as before. The GPU path is checked by naga here and needs
  a look on the Mac.
- **A golden that saw nothing.** `zoomed-out` looked at another player's
  start through player 0's fog, which had never seen it, and had been a
  black frame since fog of war came in. It is drawn without fog now.
- **Goldens:** every one rebaked.

### Work record: more realistic art (2026-10-03)

The owner, looking at the screenshots, asked for more realistic graphics.
Every sprite set and the ground's grain are re-rendered.

- **Light.** A dim sky joins the three suns (rig.json `sky`). It is direct
  light, so it reaches only what nothing shades: creases, undersides and
  the ground under a body darken as they do outdoors. Bounces stay off;
  they would tint whatever stands beside the magenta player colour pink.
- **Shadows on the ground.** The rig lays a shadow catcher under every
  subject but the ground patches, lit only by a sun of its own (rig.json
  `shadow`, light-linked so it lights the ground and nothing else while
  the three suns do not reach the ground). The shadow is short, falls back
  and to the right, and stays inside each class's frame; `atlas quantize`
  keeps it, however strong, as the palette's translucent shadow index.
- **Surfaces.** Each material has a pattern in object space
  (`kit.SURFACES`): wood grain, brick courses on mudbrick and dressed
  stone, rows on tiled roofs, mottled stone and earth, leafy variation,
  with relief; the colour moves either side of the base and averages it.
- **Shapes.** Every mesh has its edges bevelled and smooth-shaded
  (`kit.soften`); the flesh of a figure, a horse or a gazelle is rounded
  nearly to capsules, what it wears much less. Trees, bushes, veins and
  crops are built of lumpy clumps (`kit.clump`) rather than stacked
  cylinders and boxes.
- **Buildings.** A stone plinth, a framed door with a lintel and a step,
  small windows with sills on the faces the camera sees, thatch over a
  thick eave in two courses with a knot at the top, ridges on gables, roof
  beams through flat-roofed walls, jars and a woodpile.
- **A quantiser bug, fixed.** `Palette::nearest` skipped the specials at
  248 and above but not the shadow at 239, which is black: the darkest
  shading of every set landed on it and was drawn see-through, a horse's
  legs most of all. It is skipped now; every set is recomposed.
- **Goldens:** every one rebaked.

### Work record: the icon, the title theme and the collapse (2026-10-04)

- **The Mac app's icon** is the Town Center, rendered through the rig in
  the first player's blue on a rounded tile of grass greens on the macOS
  grid (`tools/render/icon.py`). It writes `packaging/macos/icon.png` and
  `AppIcon.icns`, the .icns in plain Python so no Mac is needed;
  `scripts/bundle-mac.sh` puts it in the app and `Info.plist` names it.
- **Music on the title screen.** The score has a title layer
  (`audio::Layer::Title`, the `stem-title` cue): it plays under the title
  and the other screens outside a match and cross-fades with the age's
  stem when a match starts or ends. It is a placeholder like every sound.
- **A building falls.** When a building is destroyed its standing frame
  sinks into its rubble over `scene::COLLAPSE_TICKS` (16 ticks, 0.8 s),
  cut off at the ground and lowered row by row, under the dust cloud that
  was already there. A site that is destroyed unbuilt does not sink.

### Work record: the art, the ages (2026-10-04)

`docs/05` §2.5 asks for a building to look different in each age it
stands in, and for infantry to change costume (`docs/07` D29). The
rendered sets had one look; only the placeholders changed with the age.

- **Buildings.** `kit.STYLE_AGE` rebuilds a building in its age's
  materials (`kit.AGE_MATERIALS`) and adds the age's work to each walled
  block (`kit.style_building`). Tool Age: shingle roofs and a timber
  frame of posts and rails on the mudbrick. Bronze Age: terracotta roofs,
  plastered walls and a stone base course. Iron Age: slate roofs, walls of
  dressed stone, white cornices and corner pilasters. The roof is what
  reads from the camera's height, so each age has its own roof colour:
  straw, wood brown, terracotta, slate grey. The market and the siege
  workshop have no walls to restyle and age in their own models: the
  market's square goes from earth to stone to white paving round an
  obelisk, the workshop takes a slate roof and a stone back wall.
- **Figures.** `kit.age_dress` dresses the villager and the infantry.
  Villagers: a belt, then a linen cap, a straw hat with a brim, a dark
  hood and a cape. Soldiers: a hide cap, belt and shoulder wraps in the
  Tool Age, a bronze cap, pads and greaves in the Bronze, iron ones and a
  cape in the Iron; a bronze helmet turns iron. Most of it is on the head,
  the part of a 34 px figure that reads. The tunic stays in view, since
  its colour says whose the figure is.
- **Which sets.** `slice.AGED`: the eight Stone Age buildings in all
  three later ages, the four that come with the Bronze Age in the Iron;
  the villager, clubman, axeman and spearman in all three. The farm, the
  walls and the gate look the same in every age; the ranged soldiers and
  the riders keep one look (`docs/02` §4 dresses the villager and the
  infantry). That is 40 sets, named for the age: `house_tool`,
  `temple_iron`.
- **In the game.** `view::sprites::set_target` reads the age from the
  set's name and files the frames under the kind's variant id, as the
  placeholders' are. `Atlas::variant` answers with the variant drawn for
  the latest age up to the owner's, so a temple keeps its own look in the
  Bronze Age. The atlas is 4096 wide now: with all 69 sets loaded it
  fills 6802 of the GPU's 8192 rows, where at 2048 wide it would need
  13727.
- **Rendering** the 40 sets took 68 minutes on the CPU (5.8 MB of sheets).
- **Goldens:** the five scenes in a later age (`ages-*`, `army-hud`,
  `tooltip-hud`) rebaked; the Stone Age scenes are unchanged.

### Work record: each age its own music (2026-10-04)

The owner, playing, asked for the music to change with each age as the
buildings do. The four stems had shared one tune, tempo and key and only
added layers. Each is its own piece now (`docs/05` §5.3): Stone at 60
beats a minute, frame drum and bone flute in A minor pentatonic; Tool at
80, the lyre's figure, a shaker and the flute in D dorian; Bronze at 96, a
processional horn over a walking bass and the chorus in G mixolydian; Iron
at 112, doubled war drums, a snare, a hammering bass and the horn high in
C harmonic minor. The synthesiser has a held horn, a bass, a shaker and a
snare for them. Still placeholders, replaced by name.

### Work record: M8 chunk 1 — the later ages' soldiers (2026-10-04)

The owner asked for the rest of the roadmap after M7. M8 starts with the
Bronze and Iron Ages' military, which the Academy and the Siege Workshop
had stood empty for (`docs/02` §5.2-§5.4).

- **Ten soldiers.** Bronze: the Swordsman (Barracks), Hoplite (Academy),
  Chariot Archer (Archery Range), Heavy Cavalry (Stable), Stone Thrower
  (Siege Workshop). Iron: the Legionary (the Hoplite line, after Legion),
  Horse Archer, War Elephant, Catapult (the Stone Thrower line, after
  Torsion) and Ballista. Siege and the elephant take two population.
  Stats are `docs/02`'s opening values; the missing armour values are
  ours (`docs/damage-matrix.md` lists every number).
- **Siege throws at the ground** (`docs/07` D30): a stone lands where its
  target stood and hurts everything within its blast, the thrower's own
  side included (`GD-COMBAT-04`), with dust where it lands and a sound of
  its own. The spec's §7 and §5.2 disagreed on the Legionary's line; the
  table won.
- **In the game:** a training letter for each (O, H, M, B; never W, A, S
  or D), short labels where the name is long, tooltips that say two
  population and that a stone hits friends too, and placeholder drawings
  until the models are rendered.
- **Goldens:** `army-hud` and `tooltip-hud` rebaked: the Barracks panel
  shows the Swordsman, greyed until the Bronze Age.

### Work record: cheat codes for resources (2026-10-04)

The owner, playing, asked for resource cheats for the player and never
for a computer opponent (`docs/02` `GD-CHEAT-01`). Enter in a match opens a
line under the resource bar; `BOUNTIFUL HARVEST`, `MIGHTY OAK`, `SOLID
ROCK` or `MIDAS TOUCH` and Enter again gives 1000 food, wood, stone or gold,
with a green notice. While the line is open its letters are text: no
hotkey fires and no held key pans. A code is `CommandKind::Cheat`, so the
replay holds it with who gave it; the simulation skips one whose source is
a computer opponent, and a replay being watched takes no orders at all.
The view's own replay of the feedback now issues each recorded command as
whoever gave it. The joke units the spec also asks for are not built.

### Work record: the next idle soldier on `,` (2026-10-04)

The owner asked for a key to cycle through idle units. `.` already did the
villagers (`docs/03` §2); `,` now does the soldiers the same way: every
unit of the player's that is not a villager, out in the open with no
order (`Simulation::idle_soldiers`), one at a time with the camera brought
to each, round and round. It is rebindable on the settings screen as
NEXT IDLE SOLDIER and listed in the controls overlay and the release
notes' keys.

### Work record: M8 chunk 2 — the opponent fields the later ages (2026-10-04)

The computer opponent had built nothing past the Tool Age's two
buildings, researched nothing but ages and so never had an Axeman, and in
Hard-against-Hard matches neither side left the Tool Age in forty
minutes: its gold share was given to food and wood whenever their stock
ran low, which in a later age's economy is always.

- **What it builds and trains.** The Academy, the Siege Workshop and the
  Stable in the Bronze Age (the first two are the Iron Age's pair); a
  Bronze Age army of Swordsmen, Hoplites, Bowmen, Chariot Archers, Heavy
  Cavalry, Axemen and a few Stone Throwers, and an Iron Age one adding
  Legionaries, Horse Archers, War Elephants, Catapults and Ballistas.
  Siege stays a small share: its stones land on the opponent's own men.
- **Line upgrades.** It researches the upgrade of whatever its mix
  holds: the Axe, Legion, Torsion.
- **Saving for the ages.** The next age is saved for once the army is
  big enough to attack with, and the Bronze Age after ten minutes in the
  Tool Age regardless; from the Bronze Age on, the building the next age
  needs is saved for too. The gold share is kept from the Bronze Age on,
  and an army reserve applies only to what a soldier costs; the
  food-only Clubman fallback stops at the Tool Age.
- **Result.** In Hard against Hard both sides reach the Bronze Age and
  most the Iron, fielding Swordsmen, Hoplites, Heavy Cavalry, War
  Elephants and Stone Throwers. Hard still beats Easy in 20 of 20
  (`RM-M5-01`); the record is rewritten. `simrunner ai --stats` now
  lists what each side trained, by kind.

### Work record: M8 chunk 3 — detailed figures and the new roster's art (2026-10-04)

The owner, playing on the Mac, found the soldiers too plain: blocks for
bodies and horses like tables. The figures are rebuilt and every unit is
rendered again, with the later ages' soldiers rendered for the first time.

- **The figure** (`kit.Humanoid`). Jointed: thighs carry shins and upper
  arms carry forearms, so knees and elbows bend in the walk and the
  blows. A lofted torso narrow at the waist with a yoke of shoulders, a
  kilt or a robe, a belt, sleeves, a neck, a face with a nose and eyes,
  hair or a beard; helmets as a cap, a crested helm (the crest a
  crescent, not a block), a cone or a band. Weapons have shape: a leaf
  blade, a recurved bow, a crescent axe, a knobbed club, a broad sword,
  a tower shield and a rimmed round one.
- **The horse** is one model for every rider, built of the same lofted
  pieces with a neck, a head, a mane and jointed legs; the rider sits it
  with bent legs. The chariot, the war elephant (with a howdah of the
  owner's colour) and the three engines are new models.
- **The ages' dress** is redone on the new body: domes on the helmets,
  pads on the upper arms, greaves on the shins, a lofted cape.
- **The sets.** The eight first sets, the ten Bronze and Iron Age
  soldiers (`slice.py`), and the fourteen aged sets of the villager and
  the infantry, the swordsman and the hoplite now in the Iron Age too:
  32 sets, rendered in about three hours on the CPU.
- **The priest, the relic and the Wonder** are modelled too: the priest
  in a linen robe with a stole of the owner's colour and a staff, lifting
  its hands to chant; the relic a gilded casket on a plinth; the Wonder a
  ziggurat of three steps with a stair, a shrine of columns under a gilded
  roof and the owner's banners, in the Wonder size class (five tiles).
  The relic is neutral (`atlas validate`'s `NEUTRAL_SETS`): no owner's
  colour, no construction, no rubble. With these three the placeholders
  are all replaced (`view::sprites::AWAITING_ART` is empty).
- **The atlas** would need 10011 rows at 4096 wide, more than the GPU's
  8192, so it is 8192 wide now (`ATLAS_WIDTH`): 5109 rows, a 64 MB
  texture where it was 32 MB.
- **Goldens:** 24 of the 28 scenes rebaked for the new figures.

### Work record: M8 chunk 4, first part — priests (2026-10-04)

The Priest (`docs/02` §5.5) is trained at the Temple from the Bronze Age
for 125 gold: 25 hit points, no attack, passive like a villager.

- **Conversion** (`GD-PRIEST-01`). A right-click on an enemy unit sends a
  selected priest to it (the cursor turns to help's question mark, the
  system's nearest to the spec's convert cursor); soldiers selected with
  it attack, in the same command. The priest walks to within 7 tiles and
  chants for between four and ten seconds, drawn from the simulation's
  generator; a target that steps out of reach holds the chant while the
  priest follows. At the end the unit is the priest's side's for good,
  standing idle, its queue gone; the soldiers who were fighting it stop.
  A priest at its chant does not run when hit.
- **Faith** (`GD-PRIEST-02`). A conversion spends it; it comes back over
  40 seconds, in the priest's reload counter, inside a building as out.
  A spent priest sent at a unit walks there and waits for it. The panel
  shows it as FAITH n%.
- **What turns** (`GD-PRIEST-03`). Units of another side, siege
  included; not buildings, not nature's animals, not the priest's own.
- **Healing** (`GD-PRIEST-04`). A priest not converting gives 3 hit
  points once a second to the most wounded unit of its side within 4
  tiles, not itself and not a siege engine.
- **Heard and told.** The chant is heard by the priest's side and by
  whoever sees the unit it is chanting at, though the priest is in their
  fog; a conversion rings for the side that gained it, sounds the loss
  for the side that lost it, and puts a notice on both sides' stacks.
- **Not yet.** The priest is drawn as a placeholder (a robe, a stole in
  the player colour and a staff) until its model is rendered; the
  computer opponent trains none. (Both done since: chunks 3 and 5.)

### Work record: M8 chunk 4, second part — relics and the Wonder (2026-10-04)

The two victories that end a match on a clock (`docs/02` §10), and the
relics the second needs (`docs/07` D31, answering Q2).

- **Relics** (`GD-WIN-03`). Five on every generated map, placed last so
  the rest of the map is as it was: in the open ground at least a sixth of
  the map from any start, apart, each with walkable ground all round it
  that the first start can reach. A relic on the ground is nature's and
  blocks its tile; it cannot be attacked. A right-click on one sends the
  selected priests for it (the grab cursor); the first there takes it up
  and carries it to the nearest Temple of its side's, or to the one
  right-clicked; with no Temple it stands holding it. Held in a Temple a
  relic earns a gold every two seconds. A fallen priest drops its relic
  where it fell, a fallen Temple drops all it held round its rubble, a
  converted priest brings its relic over. A carried relic is drawn over
  its priest's head; the panel says CARRYING A RELIC, and a Temple's says
  how many it holds.
- **The Wonder** (`GD-WIN-02`). An Iron Age building, 1000 wood, stone
  and gold, 5×5, 4,000 hit points and 1,500 builder-seconds, placed from
  its button (every letter was taken). Its clock starts when it stands
  finished and stops if it falls.
- **The clocks.** Ten minutes each, read once a second, in the state hash
  only once one has run (a match without them hashes as before). Shown to
  every side under the top bar's right end; a finished Wonder and a side
  coming to hold every relic are announced to every side with a notice
  and a sound, and a Wonder is marked on every minimap, gold-rimmed in its
  owner's colour. The results screen says which victory it was.
- **The opponent's view.** Another side's units inside a building, and
  its relics, are no longer in the computer opponent's sightings: the
  garrisoned ones were showing through the building's tile.
- **Recorded again.** Relics on generated maps change every generated
  match: the eight corpus entries on them have new digests (the four on
  flat maps do not), and the Hard-against-Easy record is rewritten.
- **Not yet.** The Wonder and the relic are drawn as placeholders until
  rendered. The opponent's use of them is the next record. (Both done
  since: chunks 3 and 5.)

### Work record: M8 chunk 5 — the opponent's priests and its answer to the clocks (2026-10-04)

- **The clocks.** An enemy Wonder standing, or an enemy holding every
  relic, and the opponent sends every idle soldier at it at once, as an
  aggressive attack-move, whatever the size of its army: at the Wonder,
  which every side is told of, or at the nearest Temple of the holder's
  it knows of, or its Town Center. A Wonder of the player's draws the
  army within seconds of standing (`tools/simrunner/tests/ai_temple.rs`).
- **Priests.** Standard keeps two and Hard three; Easy never leaves the
  Tool Age. From the Bronze Age the economy builds a Temple after the
  age's own buildings, and the priests are trained there with gold kept
  in reserve. An idle priest takes a relic in hand into the Temple, goes
  for the nearest relic it knows of that no other priest is fetching (in
  sight, or remembered where it was seen), and otherwise, with its faith
  back, converts the dearest enemy unit within 8 tiles; while the army is
  out, an idle priest at home goes to where the army is. The view gives
  the opponent a priest's relic, its faith, what it is fetching or
  converting, and the public clocks; no more than its panel shows a
  player.
- **What it does in a match.** In Hard against Hard the Bronze Age comes
  late (around half an hour in), so its priests do too; a rich Hard
  opponent alone has relics in its Temple inside 25 minutes. Hard still
  beats Easy 20 of 20; the six records long enough for a Temple are
  rewritten.
- **Its own Wonder.** Hard, in the Iron Age, with the Wonder's cost in
  hand and 600 food and 300 wood over, raises one by the Town Center with
  five builders. A rich Hard opponent alone (20,000 of each to start) has
  one standing within 40,000 ticks; no recorded Hard-against-Easy match gets that rich, and the
  record is unchanged.

### Work record: M8 chunk 6 — the map types (2026-10-04)

`docs/02` §9's map types, all but Islands, which needs ships. The setup
screen's MAP row now turns through Inland, Highland, Oasis, Coastal,
Continental and Narrows; `mapview --map` and `simrunner ai --map` take
them too.

- **How they are made.** Inland's own generator is untouched, so every
  Inland map and the corpus are as they were. The others share its
  pieces: Highland steps the ground up at lower noise (36/48/60 against
  50/64/78), with 160% of the mines and 70% of the forests away from the
  starts; Oasis paints desert first, pours a lake in the middle, and
  grows six groves round it, with 35% of the other forests. The water of
  Coastal (a sea 22% deep down a side the seed picks, the starts' ring
  moved off it and smaller), Continental (a round land, 40% of the map
  across, in a sea) and Narrows (a river seven tiles wide through the
  middle, half-way between the first two starts' bearings so they fall on
  either shore, crossed at three fords that no forest may grow across)
  is a noise-bent depth: three tiles in is deep, one or two shallow, and
  two of sand along its edge. Water lies at the lowest level and blocks
  everything. None lies within 14 tiles of a start.
- **Relics** go in last as on Inland, but on a map with too little open
  ground for five at the full distances (Continental with eight sides)
  they are placed closer to the starts and each other, down to half.
- **Checked.** Every type, six seeds each, at two players on 96 tiles,
  four on 128 and eight on 168: every start has its kit on dry land, the
  map validates in at most six attempts, and has its relics; the water
  maps have water and the others none; the Narrows has starts on both
  shores. Hard against Standard plays every type for 25 minutes.
- **Not yet.** Islands, and anything on water: docks, fishing, ships.
  The palms are the ordinary trees.

### Work record: M8 chunk 7 — the civilizations (2026-10-04)

`docs/02` §11's eight, with the spec's table read onto the game as it is
(`docs/07` D32: what names a ship, a guard tower or a priest's second
tier waits for it).

- **In the simulation.** `sim::civs` holds the table. A match names one
  per side in `SimConfig::civs`; a match that names none plays and hashes
  as before, so the corpus and the opponent's record are untouched. A
  civilization's effects fold into the side's modifiers from the first
  tick; hit points, speed, strike rate, cost, hunting and a priest's reach
  are read where they apply (`Simulation::max_health_of`, `civ_speed`,
  `cost_of`, `tech_age`), and costs are charged and refunded at the same
  price. What it is denied is refused with its name ("NOT FOR THE
  EGYPTIANS") and its buildings' rosters leave it out.
- **On screen.** The setup screen's CIVILIZATION row picks the player's,
  its bonuses written beside it; each opponent's is dealt from the seed
  and shown on its row. The top bar names the side's civilization with
  its age; the build grid leaves out what it is denied; buttons,
  tooltips and health bars show its costs and hit points.
- **The opponent.** Its army mix hands a denied kind's share to the rest.
  Two Hard opponents, Egyptians and Greeks, play twenty minutes and field
  nothing either is denied.
- **Not yet.** The other three architecture sets: every civilization's
  buildings look the same.

### Work record: the opponent's technologies and its economy (2026-10-04)

The opponent researched only the ages and the line upgrades, and a Hard
opponent reached the Iron Age in about half its long matches. Now it
researches like a player, and the reason it stalled is fixed.

- **Technologies** (`ai::research`). Standard and Hard research the ten
  that are neither an age nor a line upgrade, each once it is worth
  having to the side: Woodworking first; Toolworking, Leather Armour
  and Fletching for the soldiers it fields; Domestication and Plough
  once it farms; Gold and Stone Mining for what its villagers gather;
  Carrying Baskets and Scaffolding. One at a time, with a reserve kept
  and nothing the economy is saving for touched. Until the army has gone
  out once, research gets only what the army leaves (an earlier version
  that went first held Hard's first raid back by four minutes on
  average). Easy researches nothing.
- **What research is worth.** Over 80 Hard-against-Hard matches with
  one side researching and the sides swapped halfway, the researching
  side won 39 to 43 (49–54%, both orders tried): what it spends on
  technology it does not spend on soldiers. It is in because a player
  researches and the opponent's later soldiers are the stronger for it,
  not because it wins more.
- **Why Hard stalled in the Bronze Age.** Its wood ran out. The forest
  by its one Storehouse was cut, its woodcutters walked across the map,
  and twelve of them brought in 75 wood a minute while thirteen farms
  reseeding ate it. The Siege Workshop, the second building the Iron Age
  needs, was never paid for while 2,700 food piled up. Three changes to
  the economy (`ai::economy`):
  - **A Storehouse by the work.** Once a third of the woodcutters or
    miners (two at least) are more than eight tiles from every drop-off,
    a new Storehouse by the node the furthest of them works; one at a
    time, six at most. Wood gathered in the Bronze Age more than doubled
    (2,133 against 910 over the same thirteen minutes of one match);
    gold rose by 70%.
  - **A glut.** A resource stocked past 1000 (and past what is saved
    for it) gives half its gatherer share to the one furthest below what
    is being saved for, or below 200. Stone counts as short only when
    something saved for costs it.
  - **Patience in every age.** The next age is saved for after ten
    minutes in an age whatever the army, the Iron Age included (only
    the Tool Age had it), and Hard saves for a Wonder after ten minutes
    in the Iron Age.
- **Results.** In 10 forty-minute Hard-against-Hard matches, the
  surviving sides reached the Iron Age 11 times in 15 (6 in 13 before).
  Against Easy, Hard reaches the Iron Age inside forty minutes and
  raises a Wonder in five of six hour-long matches, from the ordinary
  start. Hard still beats Easy 20 of 20 and Standard 10 of 10, and
  Hard still raids Easy inside twenty minutes.
- **Tests** (`tools/simrunner/tests/ai_research.rs`): Standard researches
  and Easy does not; Hard reaches the Iron Age; Hard raises a Wonder
  from the ordinary start. `simrunner ai --stats` lists what each side
  researched and gathered. The Hard-against-Easy record is rewritten.

### Work record: naval, first part — the water, the Dock and fishing (2026-10-04)

Boats are in the simulation (`docs/02` §5.6, `docs/07` D33). This part
is the ground they stand on and the first of them; warships, transports,
the trade boat, Islands and the opponent's use of all of it follow.

- **A second grid.** `Simulation::water` is a `NavGrid` with the water
  open and the land blocked, built from the map with
  `NavGrid::water_from_map`; Docks and fish block it where they stand.
  It has its own sector graph and flow fields in `Scratch`. Path planning
  runs once per element (`plan_paths(naval)`), and walking, the push
  between units, being put back on open ground, standing, approaching a
  target and spreading a group all ask the grid of the unit's element
  (`grid_of`). Move, attack-move and patrol part a mixed group by element
  (`by_element`). The water grid is derived, so it is not hashed; a save
  from before reads it empty and `rebuild_water` makes it. Every corpus
  match is on dry ground and keeps its digest.
- **Kinds.** `KindInfo::naval`; `Class::Ship` (the per-class technology
  tables keep their eight entries, read through `Modifiers::of`/`add`,
  and a ship's is none); the Dock (27), the fishing boat (50) and fish
  (105). `kinds::gathers`, `can_gather` and `carry_base`.
- **The Dock** is placed only where all nine of its tiles are open water
  with open land and open water beside them (`PlaceError::NeedsShore`),
  is built by villagers from the land, trains boats onto the water beside
  it, and is the drop-off for boats only (`is_dropoff_for` matches the
  gatherer's element). The HUD places it by its button, every letter
  being taken.
- **Fishing.** A fishing boat takes a Gather order on fish and nothing
  else, and a villager the reverse; the boat's hold is 15. The app sends
  selected fishing boats to fish on a right-click.
- **Fish** on the wet map types (`mapgen::place_fish`), after everything
  else so the rest of each map is unchanged.
- **Placeholders** for the Dock, the boat and fish (`AWAITING_ART`).
  Goldens: the six scenes with the build grid or the controls overlay
  rebaked for the Dock's button.
- **Tests** (`crates/sim/tests/behaviour_naval.rs`, `GD-NAVAL-01`): the
  Dock's placement, built from the shore, trained boats on the water, a
  catch brought home, fish a boat's and the land a villager's, boats and
  walkers each on their own element, a mixed group parting, a replay.
- **Not yet.** Warships, transports, trade, Islands; the opponent builds
  no Dock. On Coastal the sea can lie sixty tiles from a start.

### Work record: naval, second part — warships (2026-10-04)

- **Three warships** at the Dock (`docs/02` §5.6): the Archer Ship (Tool
  Age), the War Galley (Bronze) and the Catapult Ship (Iron, two
  population, a blast like the Catapult's).
- **Across the shore** (`Simulation::reaches`): a unit is a target for
  another on the other element only if the attacker's weapon reaches
  over the water, so a clubman neither takes a ship for a target nor
  obeys an order to attack one; ships, archers, towers and siege shoot
  across. A chase across the shore that arrived as near as its element
  goes, out of reach, ends the fight instead of waiting at the edge.
- **The Greeks' ships** are 30% faster (D32's last waiting bonus but the
  guard towers and the priests' tier).
- **HUD**: the Dock trains on F, B, G and O; placeholders for the three.
- **Tests** (`GD-NAVAL-02`): an Archer Ship sinks a fishing boat; ship
  and shore shoot each other; a clubman cannot fight a ship; a ship sent
  inland gives up; the Greek bonus.

### Work record: naval, third part — transports, Islands and trade (2026-10-04)

- **Transports** (`sim::transport`, `GD-NAVAL-03`): ten aboard. Boarding
  is the garrison order on a moving carrier: the walker makes for the
  land nearest the boat and waits (`board`), and the boat comes in to the
  water nearest the party (`come_alongside`). Aboard, units ride where it
  goes (`carry_passengers`, for boats only, so a carried relic is as it
  was). `CommandKind::Unload` / `Order::Unload` sail to the water nearest
  the place and put everyone ashore on the land beside it
  (`put_ashore`); `Ungarrison` on a transport lands them only if land is
  within three tiles. A transport that sinks or is scuttled drowns its
  passengers; one converted brings them over.
- **Islands** (`MapKind::Islands`): starts on a ring at 40% of the map
  with ±2° jitter; each island as wide as half the gap to the nearest
  start; a deep channel on the bisector between every two starts, no
  nearer either than 12 tiles; a map where starts still connect is
  rejected. Relics on any island (`place_relics_on`). The other map
  types' starts and maps are unchanged.
- **Trade** (`GD-NAVAL-04`): the Trade Boat, `CommandKind::Trade` and
  `Order::Trade` — 20 wood out, `trade_gold(tiles)` = 10 + ¾ a tile home.
- **App and HUD**: a right-click on land with a loaded transport
  unloads there; a trade boat right-clicked onto another side's Dock
  trades; the transport's ALL ASHORE (U); the Dock trains the transport
  (H) and the trade boat (M); placeholders for both.
- **Tests**: transports board, ride and land, nobody gets off at sea and
  boats do not board, a sunk transport drowns its passengers; a trade
  boat's two round trips and their gold, and no trade at home; every
  island is its own and on the sea (up to eight players on the smallest
  map); the app's two right-clicks.

### Work record: naval, fourth part — the opponent at sea (2026-10-04)

- **`ai::navy`.** A Dock once the Stone Age's buildings stand, where
  there is water near home worth one (fish, or an enemy over the water):
  the nearest site the opponent may place, with land beside it that it
  knows is open and joined to home (a sandbar or a tree-locked strip
  will not do) and water beside it that is open sea, not a pond.
  Fishing boats on the fish it knows of; warships when the enemy is at
  sea or over the water, the best the age allows; one to find an enemy
  not yet found by sailing to the edge of the water seen.
- **The ferry.** When the enemy (its Town Center, or the nearest enemy
  building known) cannot be walked to over the land the opponent has
  seen, and it has a Dock, the army waits at home instead of walking to
  the shore; the navy spends before the army; transports are trained,
  the gathered army boards, sails to the shore nearest the enemy and is
  put ashore, and the army manager takes it from there. Whoever misses
  the boat stands down for the next one.
- **In the simulation**, two fixes the opponent found: a boat trained at
  a Dock comes out onto the largest water beside it (a Dock against a
  cove trained boats into a two-tile pocket); `Military` keeps warships
  and transports out of the land army, and ALL OUT leaves transports'
  passengers aboard.
- **Results.** On Islands, Hard beats Easy inside an hour (seed 1 in the
  test); in Hard against Hard both sides land waves of 10 to 19 soldiers
  every few minutes from about twenty minutes in. Inland play is
  unchanged: the Hard-against-Easy record still matches.
- **Tests** (`tools/simrunner/tests/ai_navy.rs`): Standard fishes on
  Islands; Hard carries its army across and wins.
- **Not yet.** The opponent does not trade, does not escort its
  transports, and lands only near the enemy's Town Center. On Coastal
  maps whose sea is far from its start it builds no Dock.

### Work record: naval, fifth part — the boats' art (2026-10-04)

- **A size class for boats** (`docs/05` §2.3, `docs/08` §7). A unit's
  sprite is anchored at its feet, 3 px above the frame's bottom; a
  boat's position is the middle of its hull, which reaches as far toward
  the camera as away from it, so under the Heavy class the near half of
  every hull was cut off. `Ship` is 80 × 80 at 1×, anchored 24 px above
  the bottom, and counts a two-tile footprint for the validator's
  allowance below the anchor. `rig.json`, `atlas` (manifest, compose,
  rig, validate) and `view::sheets` know it.
- **The models** (`tools/render/kit.py`, `Boat`): a hull tarred at the
  water line and planked above, a deck below an open rail, foam where it
  meets the water, a mast and yard with a sail of the owner's colour
  (linen banded in it for the fishing and trade boats) and reef bands,
  oars that trail aft at rest and sweep at the walk, and crew in linen
  belted in the owner's colour. Each kind's fittings: the fisher's net,
  the transport's benches, the trader's bales and jars, archers at the
  rail, the galley's second bank of oars, shields and bronze ram, and the
  catapult ship's engine, which throws up over its top.
- **Sinking.** A holdout plane at the water line (`kit.water_line`)
  hides what a boat has taken under: it heels, its bow lifts, it goes
  down until the masthead is all that shows, and planks, a cask and a
  ring of foam are left on the water. The fish use the same plane, so
  their backs and fins break the surface; one leaps over its splash.
- **The Dock**: piles in the water, a deck of planks, mooring posts, a
  shed under slate with a band of the owner's colour, a crane with a
  bale, crates, casks, nets drying on a rack and the owner's flag; built
  pile by pile, half-decked, decked under a scaffold; its rubble is
  stumps and planks adrift.
- **Two kit fixes on the way.** `rod` draws only in the y-z plane, so
  the yard (along x) had no length and the oars hung straight down;
  `beam` points any way. A solid rail flush with the hull's top made
  coincident faces that shaded black; the rail is now `oval_ring`, open
  over a deck set below it.
- **Atlas**: the eight sets took about 900 of the atlas's rows (§5).
  Every kind the simulation has is now drawn from a rendered set; the
  view test that checked the list of kinds awaiting art checks that none
  is.

### Work record: the other three architectures (2026-10-05)

- **Atlas pages** (`view::sprites`, `render`). The sprite atlas is a
  texture array; a page is at most 8192 rows, and what does not fit goes
  on the next. Each frame and sprite instance carries its page, which
  rides to the shader above the flip bit; the software rasterizer, picking
  and `mapview --atlas` read it. One page is still as tall as it needs.
- **Looks by architecture** (`view::sprites`, `view::scene`). A set named
  `house_egyptian`, `house_mesopotamian_bronze` or `house_asian_iron`
  draws the kind in that architecture and age; the plainly named sets are
  the Greek (`docs/07` D34). A building is drawn in its owner's
  civilization's architecture, the latest age it has a set for, and the
  Greek set's where it has none; a match that names no civilization draws
  the Greek. Variant ids leave room for four architectures below the UI's.
- **The models** (`tools/render/kit.py`, `style_architecture`): each
  building restyled after it is built, as the ages restyle the Greek —
  each architecture's materials age by age, its roofs in place of the
  thatch and gables (flat with a parapet, cavetto cornice and a
  wind-catcher; flat and crenellated; hipped with turned-up corners and,
  in tile, a ridge with horns), its wall work (painted bands and a
  battered foot; buttresses and blue glaze with gold rosettes; a podium
  and lacquered posts with brackets), and Egyptian papyrus capitals. What
  stood on the old roof is set on the new. Three Wonders of their own: a
  cased pyramid with obelisks, a ziggurat with a glazed shrine, a
  double-eaved hall on terraces with gate towers.
- **On the way**, two traps in the kit: a turned object's `bound_box` is
  its own axes' box turned, far larger than the mesh (bounds come from
  the vertices now), and a solid band flush with a wall's top shades
  black (bands are open rims, short of the top).
- **Sets**: 123 new (40 buildings by age and a Wonder in each
  architecture), 240 in all, every one validated. The Dock, the farm, the
  walls and the gate are everyone's.
- **Tests**: set names with an architecture and an age; the lookup's
  fallbacks (the architecture's latest age, then the Greek); frames that
  overflow a page.

### Work record: M9, first and second chunks — scenarios and campaigns (2026-10-05)

- **Scenarios in the simulation** (`sim::scenario`, `GD-CAMP-01` to
  `04`). A scenario is a RON file carried in the match's configuration,
  so a save and a replay carry it: a generated or drawn map, its sides
  (name, who plays it, civilization, age, stockpile, technologies), what
  stands where (a placement may be tagged, for a trigger to name), the
  player's objectives and the triggers. Triggers are checked once a
  second, in order; objectives decide the match, and the skirmish
  victories hold only when the scenario says so. The scenario's state is
  hashed only when there is one, so the corpus did not move. A scenario
  is checked when it is read, and refused with every problem found; a
  `standard_start` on the empty Flat map is one.
- **Campaigns** (`save::campaigns`, `GD-CAMP-05`). A campaign is a
  directory under `assets/campaigns` with a `campaign.ron` naming its
  scenarios in order; a scenario that does not read is left out and said,
  rather than the menu lost. The scenarios won are kept in
  `campaigns.ron` beside the settings; each opens the one after it.
- **In the game.** CAMPAIGNS is first on the title. The campaigns screen
  lists each campaign and its scenarios, won, open or locked (a locked
  one says why); a briefing gives the story and the objectives the
  player is told, and PLAY (or Enter) starts it, with the computer's
  sides played by the AI at the difficulty the scenario names. In the
  match the objectives stand at the top right, marked as they go (a done
  one in gold, a failed one marked red), and the narrator's line at the
  top, for at least eight seconds; an objective shown, done or failed is
  also a notice and a cue. The results say how the scenario ended —
  every objective done, the failed objective, or the scenario's own
  reason — and offer CAMPAIGNS, PLAY AGAIN and NEXT. A resignation in a
  scenario is said as one.
- **Tools.** `mapview --campaign <file>` plays a scenario for a number
  of ticks and draws it with the HUD and the last line said;
  `--screen campaigns` and `--screen briefing` draw the two screens. The
  Mac bundle copies `assets/campaigns`.
- **Tests**: the scenario behaviours (setup from a drawn map, objectives
  and their outcomes, the triggers, the checks, a save's round trip);
  every shipped campaign reads, checks and uses only the font's
  characters; progress unlocks the next and survives a restart; the app
  plays a campaign from the title through a win, a kept unlock, the next
  briefing, a loss with its reason, a retry and a resignation. The title
  screen's golden image is re-recorded for the CAMPAIGNS button.

### Work record: M9, third chunk — the learning campaign (2026-10-05)

- **Four scenarios** in `assets/campaigns/learning`, as `docs/02` §13
  lists them: gathering and building, advancing an age, combat, counters.
  Drawn 64-tile maps of the Nile (desert, black land, sand bank, river)
  with low dunes in the desert. Their text is checked against the font.
- **Triggers can wait on any of several things, or on one not holding**
  (`Condition::Any`, `Condition::Not`, `GD-CAMP-03`), so a raid comes
  when the army is ready or at five minutes, whichever is first, without
  marking the army objective done for a player who has not trained it.
  Their parts are checked like any other condition.
- **`Simulation::objective(id)`** says how an objective stands.
- **Played through in the tests**: a plain bot (villagers kept at work,
  buildings put near where they are wanted, soldiers sent at what comes)
  wins each scenario: in 9.4, 9.3, 4.8 and 10.5 game minutes. A slow
  player is raided on time and the objective stays open.
- **Balance found on the way, not changed:** one Spearman loses to one
  Light Cavalry (it needs nine hits to kill the rider, the rider seven);
  the counter only wins at equal cost and in numbers, as `simrunner
  balance` measures (12 against 9). The fourth scenario's first wave is
  three riders against the six spearmen it asks for, so the lesson
  reads. Whether the counter should be harder is the owner's call.
- **Scenario 4 is set in 1550 BC**, not early Egypt (`docs/02` §13 as
  built): horses came with the Hyksos.

### Work record: M9, fourth chunk — the scenario editor (2026-10-05)

- **The editor** (`GD-CAMP-06`, `docs/02` §13 as built): SCENARIO EDITOR
  on the title opens new maps (48 to 128 tiles) or a scenario, the
  player's own or a campaign's as a copy. Terrain, height and units on
  the map with a brush or a click; the title, the briefing, the sides,
  the objectives and the triggers as lists of chips; a check tab; SAVE,
  PLAYTEST and EXIT. The model (`app::editor`) holds the scenario and
  nothing else; the world on screen is a match made from it.
- **The player's own scenarios** (`save::campaigns::load_user`) are a
  campaign on the campaigns screen with every scenario open; the editor
  saves into it and lists it again.
- **Simulation**: `site_clear` says whether a kind could stand on a
  tile whoever's it is; `view::scene::tile_marks` draws the brush.
- **Typing**: the editor's lines take letters, digits, space and the
  punctuation the font has (`cheats::text_char`), as a US keyboard lays
  them out.
- **Tests**: the model (a new map plays at once; painting and heights
  that stay valid; placing, naming and erasing; every field of every
  objective, condition and action stepped both ways without leaving a
  problem the check does not name; saving by title without overwriting;
  a generated map baked to the same ground and the same things); the
  screens fit at 1024 by 640; the app plays the whole flow from the
  title through a playtest and back and opens the file again. An opt-in
  test (`NE_SHOT_DIR`) draws the editor in each tool with the software
  rasterizer for looking at; it was looked at.
- **Not done**: undo; resizing a map; copying and pasting; editing the
  parts of `Any` and `Not` in the editor (they are shown and deleted).
  Closing the window with changes unsaved loses them.

### Work record: M9, fifth chunk — the historical campaigns (2026-10-05)

- **The Persian Wars and Sargon of Akkad**, four scenarios each
  (`docs/02` §13 as built), on drawn maps of Attica, Thermopylae, the
  straits of Salamis, Boeotia and southern Mesopotamia. Two are full
  matches against the computer (Plataea, Uruk); the others are battles
  and sieges driven by triggers.
- **`Condition::Since`**: so long after a trigger first happened. The
  Marathon fleet sails twenty seconds after the battle, Kish raids four
  minutes into the Cupbearer; the editor offers it.
- **`Side::start`**: where a side starts, so a battle opens on the army,
  not on the town behind it.
- **The shipped-campaign check** now also holds every building to land
  and every ship to water, and keeps sides other than the player's out
  of each other's sight (there are no alliances; "Spears Against Horses"
  had its waves entering by Avaris's tower, now fixed).
- **Played through**: the bot of `crates/sim/tests/common/bot.rs`, shared
  with the learning campaign, plays each battle as a player would: holds
  posts, takes on what comes near, turns to the Immortals, attacks
  soldiers, then towers, then the target, keeps Sargon sheltered.
  Marathon's plain falls with 11 hoplites standing and Athens is reached
  with the fleet 18 tiles short; Thermopylae is held with 27 of 32 (and
  lost by standing still); Salamis is won with 11 ships of 20; the gulf
  with 17 of 30; the four quarters held and their camps destroyed. The
  Plataea and Uruk computers are seen to gather and give orders.
- **Found on the way, and left for the owner** (§6): soldiers on their
  default stance do not answer archers shooting from beyond their sight;
  a first Town Center needs a Government Centre, though D22 speaks of a
  second; a Spearman loses to a Light Cavalry one on one.

### Work record: the owner's three answers (2026-10-05)

The three questions M9 left in §6, answered as recommended (`docs/07`
D36):

- **Soldiers answer what hits them** (`GD-STANCE-03`,
  `crates/sim/src/battle.rs` `answer`). An Aggressive or Defensive unit
  that is free (idle, attack-moving, patrolling) and is hit by an enemy
  unit turns on it, seen or not, as far as its stance's leash or two
  tiles past where the shooter stood, whichever is further, then walks
  back. Stand ground and Passive do not answer; towers are not answered.
  The stance tooltips say "in sight or shooting".
- **A first Town Center is free**: only a second needs a Government
  Centre. A foundation counts as the first.
- **The Spearman's bonus against cavalry is +12**: six hits to a Light
  Cavalry's seven, three to a Scout, ten to Heavy Cavalry
  (`docs/damage-matrix.md`).
- **Recorded again**: the 40-a-side battle's input and three corpus
  digests (`battle-40v40`, `marching-crowd`, `smallest-map`); the
  Hard-against-Easy record, Hard still winning 20 of 20. The battle
  acceptance and the counter balance pass (the Spearman wins 10 of 10
  each side). The golden images did not move.
- **The campaigns played again**: all fourteen tests pass. Thermopylae
  is held with 28 of 32 and still lost by standing still; the gulf is
  won with 12 of 30 (was 17); Marathon's fleet is 16 tiles short. King
  of the Four Quarters got harder: the rebels now go for the bowmen who
  shoot them and break in at the north gate, and a defence that trains
  nothing loses its swordsmen and cannot raze the camps. The bot now
  keeps the town working and the Barracks training through the siege,
  as a player would, and holds with 25 and wins at 14.3 minutes. The
  scenario itself is unchanged.

### Work record: the safeguards — conservation, fuzzing, the nightly job (2026-10-07)

The three items of the parallel track (§4b), never taken up there, built
in the main line:

- **Resource conservation** (`crates/sim/src/ledger.rs`,
  `Violation::NotConserved`): held on nodes, carried and stockpiled, plus
  spent and lost, less made, constant from the first tick. Every flow is
  recorded where it happens (`docs/09` §5 lists them). The books are not
  state, so no digest moved. Every simulation test with
  `sim/debug-checks` (352), the corpus, the 300-match soak and the twenty
  Hard-against-Easy matches pass with it on.
- **Fuzz targets** (`fuzz/`): the replay reader, through a new
  `save::replays::parse` that `read` now calls, and the command stream,
  every variant. 9,500 reader runs and 41,000 command runs clean after one
  find: **a water map under 73 tiles panicked** in `mapgen::pour` (a
  `clamp` whose minimum passed its maximum), reachable from a replay, a
  save or a hand-written scenario. Fixed; no shipped map changes (every
  size that worked keeps its numbers), pinned by a test generating every
  map type at 48 to 72 tiles.
- **`simrunner mapgen`**: every playable map type over `--seeds` seeds at
  the setup screen's sizes and player counts. Its first run found
  **Islands with eight players on a Tiny map falling back to flat grass**,
  9 seeds of 28 there (22 of 200 in a closer look; seven players and
  every larger size are fine). The setup screen now refuses it with the
  size that fits ("Islands for 8 players needs a map 128 wide, not 96"),
  from `mapgen::smallest_size`; the engine still accepts it, so no save
  or replay is refused.
- **The nightly job** (`.github/workflows/nightly.yml`, 04:17 UTC and by
  hand): the soak at 1,000 matches of 6,000 ticks, every simulation test
  with `sim/debug-checks`, the properties at 16 times their cases (the two
  that set their own count now scale with `PROPTEST_CASES`), the map
  sweep, each fuzz target for twenty minutes with its corpus kept, and
  Miri over the entity store (its tests, and its properties at 8 cases:
  clean, 8 minutes). GitHub mails a failure to whoever last changed the
  schedule.
- **Stale notes** in §5 corrected: boats fish, and the buildings have
  their four architectures.

### Work record: the players' symbols (2026-10-08)

Q9 answered (`docs/07` D37, `GD-A11Y-03`):

- **Eight symbols** (`view::symbols`): circle, square, triangle, diamond,
  plus, X, triangle upside down, star, in player order; 9 pixels square,
  drawn into the atlas (`sprites::UI_SYMBOL`) in the player ramp with a
  black outline, so the row colours them like everything else.
- **Over the world** (`scene`): above each selected unit and building
  by default; with SYMBOLS at ALWAYS over every unit and building but
  walls and gates; none at OFF. Drawn over everything so nothing hides
  them. The editor shows them too.
- **In lists** (`shell`): the setup screen's player rows and the results
  screen draw the symbol where the colour square was.
- **The setting** (`settings::Settings::player_symbols`): SYMBOLS on the
  settings screen under HINTS, SELECTED, ALWAYS or OFF; an older settings
  file reads as SELECTED. `mapview --symbols` for pictures.
- **Tests**: the eight shapes differ from each other by at least 12
  pixels; the scene draws them where each setting says, in the owner's
  colour, over the world, never over nature's; the settings file and
  screen carry the setting. The golden images were recorded again with
  the symbols over their selections, and `battle-symbols` shows the
  fight with ALWAYS.

### Work record: the menu screens' diorama, and the locked rows (2026-10-11)

From the owner's look at playtest-8:

- **A live picture behind the campaigns and a briefing**
  (`view::diorama`): a Greek town and an Egyptian one under its pyramid,
  each raided from its far side while its villagers work and its tower
  shoots, galleys fighting at sea, played at the game's speed and begun
  again when the raids are spent (at most 100 seconds). The panel stands
  in the middle of the window, so the fights are set to either side of
  it, and the camera keeps both towns in view at any window size. It is
  a scenario (`assets/menu/diorama.ron`, drawn by
  `tools/campaigns/menu.py`, built into the game), so the editor opens
  it. The ground and fog it puts on the GPU are swapped back when a
  match or the editor starts. `mapview --screen campaigns --ticks N`
  draws it; golden image `campaigns-screen`.
- **The title screen too** (2026-10-12, at the owner's asking): the
  same diorama behind it, carrying on into the campaigns; over it the
  title and the menu stand on a panel and the line along the bottom on a
  dark strip, so they read. Golden image `title-screen` recorded again.
- **The locked rows overflowed the panel**: each printed "WIN THE
  SCENARIO BEFORE IT FIRST" beside it, past the panel's edge. A locked
  row now says LOCKED inside it, and the rule is said once inside the
  panel. The app test checks nothing is drawn past the panel's edge.

### Work record: the new look (2026-11 to 2026-12)

Pull request #28, merged 2026-12-06 (merge commit `4025add`); work from
2026-11-10. The owner's direction (`docs/07` D38): drop the aim of looking
like the original, and make a sunlit painted diorama instead. The art is
code-driven 3D models, built in Blender as a module by `tools/look` and
rendered to full-colour sprites. The simulation is untouched (`crates/sim`
has no changes); the specs are `docs/look/*.md`, one per phase.

- **Phase 1, the renderer's colour sets** (`docs/look/colour-sets.md`):
  sprite sets in `assets/look`, RGBA with soft alpha, a shadow in the
  picture and a player-colour mask (the owner's eight-step ramp applied
  through the mask's grey), drawn by the GPU renderer and the software
  rasteriser alike. They sit on their own atlas pages, packed by a
  skyline packer, which fall back to smaller pages on a GPU with a small
  texture limit.
- **Phase 2, the ground** (`ground.md`): a texture per ground type blended
  across tile boundaries along a wobbling edge, a broad tint over tens of
  tiles, water that drifts with foam at the shore, scenery scattered from
  the map's seed (flowers, tufts, rocks, scrub, reeds) and five looks of
  tree.
- **Phase 3, the buildings** (`buildings.md`): 18 kinds for each of four
  architectures (Greek, Egyptian, Mesopotamian, Asian), each with its three
  construction stages and rubble made from the one model; waving flags
  in the owner's colour, chimney smoke, and fire that grows as a building
  is hurt. Two tiers (D40): an early look for the Stone and Tool Ages
  (38 sets) and the late one from the Bronze Age, switched on the age-up.
- **Phase 4, the units** (`units.md`): every unit, ship, animal and
  resource on a shared rig, keeping the old sets' animation names, frame
  counts, timings and impact frames; the villager's tasks and loads; one look
  per kind (D40), authored at half the buildings' resolution (D41), the
  decay synthesised from the death's last frame.
- **Phase 5, the atmosphere** (`atmosphere.md`): fog as a soft haze that
  shows nothing the fog rules hide, remembered ground cool and faded, the
  ground fading out past the map's edge, cloud shadows, glints on deep
  water, a gentle grade on the world only; new arrows, stones, sparks,
  dust, splashes on water, and flocks of birds.
- **Phase 6, the UI** (`ui.md`): a skin, not a redesign: parchment panels,
  a baked open-licensed face (Carlito and Caladea, SIL OFL), pictures of the
  art on buttons and in the selection panel, a view box on the minimap.
  Layout, hit boxes, text and keys are the old UI's.
- **Memory and loading**: a match loads only its sides' units, their
  architectures and the building tiers their ages need. A tier change is
  built on a background thread and uploaded 16 MiB a frame; the HUD's
  pictures are baked from the loaded sets with the atlas. A start with the new art
  no longer builds the old atlas first.

**How it is switched.** On by default (D39). SETTINGS has NEW ART (from the
next start) and, with it on, ATMOSPHERE. Off, the old art is drawn and
`assets/look` is not read. `mapview` takes `--look 1`, `--civ`, `--age`,
`--time` and `--atmo`, and has new scenarios.

**What was verified.** CI on the head commit: lint, tests on Ubuntu and
macOS, soak, performance, AI acceptance and cross-platform hashes. Every
pre-existing golden image still matches with NEW ART off. Twelve new look
golden images (`docs/09` §4.5). GPU drawing compared with the software
rasteriser on an emulated adapter (`crates/render/tests/headless.rs`:
colour frames, the textured ground, the skinned HUD, the atmosphere). The
owner played playtest builds 10 to 12 on Apple Silicon.

**What was not.** Frame rate on a real GPU: no number exists. The staged
atlas upload on ageing up has been measured only on an emulated adapter
(1.3 to 1.5 ms per 8 MiB slice, the first slice 130 to 160 ms there).

**Known limits.**

- Units are authored at half the buildings' resolution (D41), so they are
  softer zoomed in.
- Sprite textures for a two-civilisation match are about 180 to 200 MiB
  (Greeks against Egyptians: 180.0 MiB before the Bronze Age, 200.0 while a
  side's late tier is loaded beside its early one; `docs/look/buildings.md`,
  "Only the tiers in use"), against 128 MiB for the old art. Compressed
  textures (BC7) were evaluated and not built.
- The atmosphere costs frame time on a slow machine; the settings row turns
  it off (`atmosphere.md`, "Cost"). Measured on the software path: a whole
  `mapview` run on a fogged start took about 1.8 s against 1.2 s without it.
- While the viewer remembers an enemy building from before the Bronze Age,
  that architecture's early tier stays loaded.
- `docs/look/` records no list of open visual defects. What it lists as not
  done: no ambient-occlusion blobs, no band or reflection under ships and
  docks, no butterflies or leaves (`atmosphere.md`), and the mask texture
  not cut down to the frames that use it, 7 MiB (`buildings.md`, "Memory").

**Next.** Audio: every sound is still a synthesised placeholder (`docs/07`
Q7); a pass of offline-synthesised recordings is starting, in `crates/audio`,
`tools/sound` and `assets/sounds`. Small visual follow-ups from the owner's
playtests. Multiplayer is paused (D42).

### Resume here next session

**The new look is in** (above, 2026-12-06), on by default. Next: the
recordings pass for audio, small visual follow-ups, and the owner's
playtests. **M10, multiplayer, is paused** (D42), not the next step.

**M9 is built** (`docs/07` D35): scenarios and campaigns, the learning
campaign, the scenario editor, and the two historical campaigns. The
three questions it raised are answered and built (D36, above). Next:
the owner plays them.

**The safeguards are in** (above): resource conservation checked every
tick, two fuzz targets, the map sweep and the nightly job. Watch the
first nightly runs; a red job's artifact reproduces what it found.

**M8's items are all built** (`docs/06`): the later ages' soldiers are in the
simulation (chunk 1) and the opponent fields them (chunk 2); the
detailed soldiers and the new roster are rendered (chunk 3);
priests, relics and the Wonder are in (chunk 4) and the opponent uses
them (chunk 5); five map types are in (chunk 6) and the eight
civilizations (chunk 7); the opponent researches its technologies and
builds Storehouses by its work; naval is in the simulation — the water,
the Dock, fishing, warships, transports, trade and Islands (above).
The opponent goes to sea, and the boats, the Dock and the fish are
rendered; the four architecture sets are drawn (above, `docs/07` D34).
Next: the owner's playtest of M8.

**M7's five chunks have landed; what remains of M7 is the owner's** (§4d):
the measurement on the Mac with `F4` open during a big fight, recorded
against `docs/09` §8's table; the six players through the `RM-M7-01`
sheet (`docs/09` §9.1), whose tally decides the milestone and admits
`RM-M7` to `TRACEABILITY_LANDED`. The sprite art is code-built
(`docs/08` §9) for everything, the ground's grain included, and a modeller's work can replace any set by name; the name is settled
(`docs/07` D27). The parallel track (§4b) runs on its own branch. After M7,
`docs/06` M8.

## 4. What M4 completed — Combat

The roadmap's list, in the order we intend to build it. Each step is
shippable on its own and has a headless test before it has a sprite.

1. **Flow fields and the sector graph** (`docs/04` §5). **Done
   2026-09-12**, record above: group movement of 40 units on one field
   instead of 40 A\* searches, the `TA-PATH` tests green, `TA-PATH-02`
   closed, `marching-8p`'s p99 cut from 6.5 ms to 2.4 ms against the aim
   of halving it.
2. **The damage model.** **Done 2026-09-12**, record above: attack,
   armour classes, class bonuses, elevation, minimum damage 1, siege
   friendly fire (`GD-COMBAT-01`–`05`) as a pure function, with the
   damage matrix generated, committed and diffed.
3. **Military units and their buildings.** **Done 2026-09-12**, record
   above: the six slice soldiers in the `kinds` table with their rosters,
   the four military technologies in the `tech` table, the panels and
   placeholders to match. The Siege Workshop still trains nothing: no
   siege unit is in the slice.
4. **Attack orders.** **Done 2026-09-12**, record above: attack,
   attack-move and patrol (`UX-CMD-02`, `-03`), projectiles, target
   acquisition, stances (`UX-CMD-07`), formations (`UX-CMD-08`), and
   villagers fleeing and raising an alarm (`GD-STANCE-02`).
5. **Buildings in combat.** **Done 2026-09-12**, record above: rubble,
   building armour, towers and the Town Center shooting, walls in runs,
   gates that shut on an enemy, garrison (`UX-CMD-09`). The Town Center as
   a buildable followed on 2026-09-18 once Q3 was answered.
6. **The 40-versus-40 acceptance match** (`RM-M4-01`). Automated coverage
   added in the current review chunk: bounded fight, replay corpus, golden
   image and equal-budget counter trials. See the record below and
   `docs/09`. The native functional smoke pass and owner readability approval
   are recorded above; the acceptance and readability PRs are now merged.

## 4b. What M5 completed — An opponent

`docs/06` M5: an AI that plays through the same command interface a human
uses and sees only what a human sees (`GD-AI-01`, `TA-AI-01`, `docs/07`
D7), four difficulties, and victory and defeat. `RM-M5-01` holds in CI:
twenty headless AI-versus-AI matches, no crashes, no stuck units, Hard
beats Easy 20 of 20, 18 by elimination. In the order it was built, each
step shipped and tested headless before it had a sprite:

1. **Fog of war in the simulation and the AI boundary.** **Done
   2026-09-18**, record above: per-player visibility, explored and
   memories from a `fog_of_war_update` pass; `FoggedView` in its own
   crate; the `ai` crate that cannot name the world (`TA-AI-01`), with an
   opponent that issues nothing yet, driven by `simrunner ai`; the
   priority half of `TA-PATH-06`.
2. **Fog in the presentation** (`GD-FOG-01`). **Done 2026-09-18**, record
   above: a light per tile corner shading the terrain in both renderers,
   buildings and nodes drawn from memory where seen once, units only in
   sight, the minimap fogged and now in every golden image, `fog-scout`
   pinning the three states in one frame.
3. **The economy manager and build orders.** **Done 2026-09-18**, record
   above: villagers to resources by share, houses ahead of the cap, farms
   once the food in sight is short, the age gate met and taken, a build
   order per difficulty; and the head-on walking stall it found, fixed.
4. **The military manager and scouting.** **Done 2026-09-18**, record
   above: the scout rides rings to unseen ground; soldiers to a
   composition by age; the alarm answered at home; raids at soft targets
   and the army at the Town Center by size; a tower for Hard. Walls are
   owed.
5. **Difficulty, victory and defeat.** **Done 2026-09-18**, record
   above: conquest, resign, the score at a time limit, Hardest's declared
   bonus, `simrunner versus` with its record and the `acceptance` CI job;
   Hard 20 of 20 on score.

### The parallel track

**Built 2026-10-07 in the main line**, not by a second agent: see the work
record "the safeguards" in §3. The plan as it stood:

Three items from `docs/09` §11 are independent of M5 and are being done
alongside it by a second agent (Codex), on its own branch, merged by pull
request. The fence that keeps the two from colliding:

| Item | Touches | Order and rule |
|---|---|---|
| **The nightly job.** A workflow on a schedule: the soak runner at depth, the property tests with a case count in the thousands, a mapgen sweep over 1,000 seeds (`docs/09` §5), the fuzz targets for a bounded time. | `.github/workflows/nightly.yml`, `scripts/check-workflows.sh` | First: nothing in M5 touches these files. |
| **The fuzz targets.** `cargo-fuzz` targets for the replay reader and the command interface, rebuilt for the nineteen command variants of today (`Command::validate` and `Simulation::issue` must survive any bytes). | A `fuzz/` crate, `Cargo.toml` workspace excludes, the README | Second: also disjoint from M5. |
| **The resource-conservation invariant** (`docs/09` §5): map remaining + carried + stockpiled + spent is constant per tick, with a reseed converting 60 wood into a farm's food at seeding and a destroyed site's unbuilt cost gone for good. | `Simulation::check` and its `Violation`, the corpus and soak runners that call it, a behaviour test | Last, and as a check and a test only. If it fails on an existing corpus match, the pull request reports the failure; it does not change simulation behaviour or re-record digests, since M5's fog pass will be re-recording the corpus and two sets of digest edits do not merge. |

Neither track edits the other's files. The parallel track does not edit
the status rows in §1, the plans in §4 and §4b or the landed list in
`scripts/check-traceability.sh`; it appends its own work record to §3 and
the merge reconciles. M5 stays out of the three files above.

---

## 4c. What M6 completed — The game shell

`docs/06` M6: a player launches the game, configures and plays a full
skirmish to a victory screen, saves mid-match, reloads, and watches the
replay, without touching a terminal (`RM-M6-01`). In the order we intend
to build it, each step shippable and driven headless through the app's
own handlers before anyone clicks it:

1. **The shell, the setup screen and the opponent in the app.** **Done
   2026-09-19**, record above: a title screen; a setup screen with the
   map size, one to seven opponents each at a difficulty, the population
   cap and the seed, the map previewed, the Hardest bonus declared beside
   the opponent that gets it; the opponents thinking in the app's tick
   loop; the pause menu with resign and quit; the results screen.
2. **Save and load** (`TA-SAVE-01`, `TA-DET-06`). **Done 2026-09-19**,
   record above: `crates/save`, the whole simulation with its log and the
   opponents' minds, three versions checked before the world is read;
   SAVE GAME and F5; the load screen; `simrunner verify` on a save.
3. **Replay playback with speed controls.** **Done 2026-09-19**, record
   above: every match played is recorded when decided or left, one file
   per match; WATCH REPLAY lists the recordings; playback from the log
   with pause, speed to 16× and Tab for whose eyes, nothing issued.
4. **Settings.** **Done 2026-09-19**, record above: `settings.ron` in
   the data directory; the HUD size, edge scrolling and the window mode;
   every general key rebound on the settings screen with the panels'
   letters, Escape and the digits refused (`GD-A11Y-02` for the general
   keys; the panels' command letters are owed).
5. **Notifications with click-to-jump and the acceptance run.** **Done
   2026-09-19**, record above: the stack in the lower left, attacks
   rate-limited by area (`UX-NOTIFY-01`), a click looking where a
   notice points; and the `RM-M6-01` run through the app's handlers,
   title to victory to save to load to replay. The Mac pass is owed.

The name (`docs/07` Q5) now bites: the title screen shows the
placeholder.

---

## 4d. What comes next: M7 — The feel pass

`docs/06` M7: the milestone that decides whether this is the game you
remember. In the order we intend to build it, each chunk shippable and
verified headless before anyone hears or sees it on the Mac:

1. **The audio engine.** **Done 2026-09-20**, record above: `crates/audio`
   with the four buses, cues, voice limiting, pitch variation, round-robin
   and positional gain (`TA-AUDIO-01`, `UX-AUDIO-02`); the simulation's
   new events and their mapping through the fog (`TA-AUDIO-02`); the
   units answering the moment they are told (`UX-AUDIO-01`); clicks,
   refusals, the bell and the fanfares; a synthesised placeholder for
   every cue with recordings replacing them by name; `kira` in the app;
   the volumes on the settings screen.
2. **Music and ambience.** **Done 2026-09-21**, record above: a stem
   per age cross-fading over four seconds on age-up, the combat stem in
   when six or more units fight in view and out after a six-second
   lull, an ambient bed per kind of ground under the camera on the
   world bus; every loop a synthesised placeholder, replaced by name.
3. **Visual feedback** (`docs/03` §6.2). **Done 2026-09-21**, record
   above: the hit flinch and spark, the kill puff thrown the way the
   blow went, the collapse cloud, the hammer's dust, three visible
   construction stages, bushes thinning and veins shrinking, trees
   falling toward their fellers, the red chevron at the screen's edge
   for an attack on the player's own out of view; three golden images.
4. **Tooltips, hints and notification polish.** **Done 2026-09-21**,
   record above: every unit, building and technology tooltip with cost,
   time, what it counters and what counters it, and the key
   (`UX-TIP-01`); five contextual hints, each at most twice, counted in
   the settings file, HINTS OFF on the settings screen; the idle chime,
   cannot-afford with the resource flashing, the minimap flash and ping.
5. **The performance pass and the playtest handoff.** **Done
   2026-09-21**, record above: the tick measured by phase against
   `docs/04` §12 (`Simulation::step_timed`, `simrunner bench --stats`,
   `F4` in the app); two scenarios the budget was written for, four
   hundred soldiers fighting and eight Hard opponents on a full world
   with their thinking timed; the fog of war made incremental and the
   target search bucketed, bit-identical to before and about half the
   tick on the eight-player maps; the ceilings reset to what the tick
   alone costs; the `RM-M7-01` observation sheet (`docs/09` §9.1). The
   Mac measurement and the six players are the owner's.

**Not in these chunks:** the real sprite art for two civilisations across
three ages and its animations (`docs/06` M7 bullets 2 and 3). They are
the art pipeline's step 3 (`docs/08` §9). The owner chose on 2026-09-25
to have them modelled here by code; every kind the simulation has is
done (the work records above); on 2026-12-06 the art became the new look
(work record above, D38). What is left of them is in §5.

---

## 5. Owed items and known debt

Stated so they are not rediscovered.

- **Every sound is a placeholder** (`docs/07` Q7): synthesised tones and
  noise, the stems and the beds included. A pass of offline-synthesised
  recordings is starting (2026-12). Recordings under
  `assets/sounds/<cue>/`, `stem-title/`, `stem-<age>/`, `stem-combat/` and
  `bed-<kind>/` replace them by name.
- **The title theme is a placeholder too** (2026-10-04): a slow drone,
  drum, flute and lyre under the title and the other screens outside a
  match, cross-fading with the match's stem (`audio::score`); a recording
  under `assets/sounds/stem-title/` replaces it by name.
- **The performance numbers are from a shared-runner-class machine**
  (`docs/09` §8): every §12 row is inside its budget there, but the
  measurement on the Mac is the owner's (`F4`). Rendering is read, not
  gated. `orders` on a full economy is the next phase worth a look.
- **`RM-M7-01` is unrun.** The sheet is written (`docs/09` §9.1); the
  six players are the owner's, and `RM-M7` stays out of the traceability
  gate until their tally is in.
- **The art:** the new look is drawn by default (work record above); the
  rest of this item describes the **old art**, still in the repo and drawn
  with NEW ART off. It was code-built (`docs/08` §9), rounded and textured but
  simple in form: every unit,
  building and node the simulation has is modelled, with its deaths,
  construction stages and rubble. The ground is blended colour under one
  grain per type, repeated on every tile, with no variants or transition
  tiles (`docs/07` D28). A falling building sinks into its rubble
  under a dust cloud (`scene::COLLAPSE_TICKS`) rather than breaking apart.
  Buildings have the four architectures of `docs/07` D34; the units have
  one look for every civilization. A modeller's work can replace any set
  by name.
- **The sprite atlas fills a page and a sliver** (the old art's indexed
  atlas, with NEW ART off; with it on the colour pages are sized per match,
  `docs/look/colour-sets.md`) (8170 rows of the first
  8192-row page and 164 of the second; 215 sets): two layers of a texture
  array, 128 MB, of which the second is nearly empty. Packing tighter than
  shelves sorted by height (a skyline packer) would likely bring it back to
  one page until the next sets come.
- **The opponent's Wonder comes late**: after ten minutes in the Iron
  Age, which Hard reaches thirty-five to forty-five minutes in. Standard
  never goes past the Bronze Age, by its order.
- **The Mac build is not notarised and is Apple Silicon only.**
  Notarising needs an Apple Developer account and a signing identity in
  the workflow's secrets; an Intel slice needs a second target and `lipo`
  (the owner has no Intel Mac, so none is planned). The icon is the
  rendered Town Center (`tools/render/icon.py`, 2026-10-04).
- The age-up **fanfare** waits for audio (M7). The sweep and banner exist.
- **The ages restyle, they do not rebuild** (`docs/07` D29; the old art:
  the new look has an early and a late building tier and one look per unit
  kind, D40): a
  building keeps its shape through the four ages and changes its
  materials and trim; a figure keeps its body and changes its dress. The
  ranged soldiers and the riders have one look in every age.
- ~~**A save's snapshot is trusted on load.**~~ Since 2026-12-20 reading a
  save checks the snapshot's invariants, so an incoherent one is refused
  on the LOAD GAME screen with the reason, and hand-edited saves are
  tested on every run (`docs/09` §4.6). That found and fixed a real panic:
  a building of a player the match does not have crashed on finishing a
  unit. What remains: the snapshot is checked for *coherence*, not
  *genuineness*. `Save::verify` would prove it genuine by replaying the
  match, but takes 5–20 s or more on a long one, so it is not run on load;
  a consistent world with its stockpile edited still loads. For a
  single-player game with cheat codes that is a fair trade.

---

## 6. Decisions needed

Open questions in `docs/07` that will block or shape the next milestones,
in the order they bite:

| Question | Blocks | Recommendation |
|---|---|---|
| Q9 — A second ownership cue besides colour | M4 (readability of a fight), M7 | Answered 2026-10-08 (`docs/07` D37): a symbol per player (`GD-A11Y-03`) |
| Q1 — Naval in the vertical slice? | M4 scope | Leave it out of the slice; the map generator has water but nothing sails |
| Q8 — Four ages or five? | Content tables | Four, as `docs/02` stands; M3 shipped the four-age structure |
| Q5 — The game's name | M6 (menus), M9 | Answered: *Brenden's Empires* (`docs/07` D27) |
| Should soldiers answer archers shooting from beyond their sight? | Feel of every fight | Answered 2026-10-05 (`docs/07` D36): yes, on Aggressive and Defensive (`GD-STANCE-03`) |
| Does a *first* Town Center need a Government Centre? | Rebuilding a lost town | Answered 2026-10-05 (`docs/07` D36): no, only a second, as D22 says |
| A Spearman loses to a Light Cavalry one on one | Counter clarity (`GD-COMBAT-02`) | Answered 2026-10-05 (`docs/07` D36): the bonus is +12, six hits to the rider's seven |

---

## 7. How to check the state yourself

```sh
cargo test --workspace                       # everything, headless
scripts/check-traceability.sh                # every landed requirement has a test
scripts/check-perf.sh                        # bench against perf/budgets.ron
cargo run -p simrunner -- golden             # the replay corpus still verifies
cargo test -p mapview --test golden_images   # the pinned frames still render
scripts/bundle-mac.sh                        # New Empire.app into target/bundle (on a Mac)
```

The golden images under `tools/mapview/tests/golden-images/` are the
quickest way to see what the game looks like without building it.
