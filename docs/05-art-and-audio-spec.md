# Art and Audio Spec

> **The new look (2026-12-06, `docs/07` D38).** The game's art is now
> full-colour renders of code-built 3D models in a sunlit painted style, not
> indexed pixel art, and `docs/look/` governs it (`colour-sets.md` for the
> format, then `ground.md`, `buildings.md`, `units.md`, `atmosphere.md`,
> `ui.md`). It is drawn by default; with NEW ART off in the settings the old art
> described below is drawn as before (D39). What this document no longer
> governs: the indexed 256-colour palette (§2.4), the per-age variants (§2.5),
> the terrain tiles (§3) and the UI art (§4). What still holds: the
> projection and tile size (§1), the five authored facings mirrored to eight
> (§2.1), the animation names, frame counts, timings and impact frames
> (§2.2: the manifests count frames from 0, so the "frame 4" of the attack is
> `impact: Some(3)`), the sprite classes of §2.3 as the base cell size (a
> colour set is the class's size times its `scale`, or a `frame` of its own
> when that is too small), and all of the audio (§5 onward), which the
> revamp did not touch. Each section below says which side it is on.

We cannot use Age of Empires' assets — they are Microsoft's. We can absolutely
use the *techniques*, which are documented and unencumbered, and the visual
language of late-90s isometric pixel art, which is not owned by anyone.

This document is the contract that any artist (human, generative, or
commissioned) must produce against, so that art from different sources still
cuts together into one game.

Where the art comes from in practice, what the inventory costs, and how the
render-to-sprite pipeline works is `docs/08-art-production.md`. This document
stays source-agnostic on purpose: it says what the art must *be*.

---

## 1. Projection and grid

- **Isometric 2:1 dimetric projection.** A tile is twice as wide as it is tall.
- **Base tile: 64 × 32 pixels** at 1× zoom.
- **Art is authored at 2× (128 × 64 per tile)** and downsampled for 1×, so the
  game is sharp on HiDPI displays and we are not re-drawing everything in a year.
- World-to-screen:

```
screen_x = (world_x − world_y) × 32
screen_y = (world_x + world_y) × 16 − elevation × 16
```

- **Elevation step: 16 px** (half a tile height) per level, 4 levels maximum.
  Cliffs are drawn as dedicated edge tiles, not as stretched terrain.

---

## 2. Sprites

### 2.1 Facings

- **8 facings**, authored as **5** (S, SW, W, NW, N) and **mirrored** for the
  remaining 3 (SE, E, NE). The renderer flips horizontally via an instance flag.
  This is what the Genie engine did and it cuts frame count by ~37%.
- Facing is derived from the unit's movement or attack vector, quantised to 8.

### 2.2 Animation set

Every mobile unit ships with:

| Animation | Frames | Notes |
|---|---|---|
| Idle | 4 | Loops; subtle breathing/shifting |
| Walk | 8 | Loops; foot-plant on frames 1 and 5 |
| Attack | 6 | Hit lands on frame 4 (the "impact frame", tagged in the manifest) |
| Death | 8 | Plays once, holds on the final frame |
| Decay | 4 | Corpse fade over ~30 s |

Villagers add per-task animations: **chop, mine, forage, farm, fish, build,
repair, carry** (carry variants show the resource being carried — this is a small
detail that does an enormous amount of work for readability).

Buildings ship with three construction stages, the finished building and its
rubble. A wall is laid a tile at a time, so its finished frame is its post
alone and its set adds an **arm** toward each of the eight neighbours; the game
draws each tile's post with an arm toward each wall of the same owner beside it.
The gate adds itself **shut** and **open** in each of four orientations, the
line of the wall it stands in.

### 2.3 Sizes

*Still in force as the class table: a colour set's cell is its class's size
times its `scale` (2 for buildings; 1 for units, authored at half
resolution, D41), unless the set gives a `frame`
(`docs/look/colour-sets.md`). The pixel sizes in the table are the old
indexed art's.*

| Subject | Sprite size at 1× |
|---|---|
| Villager, infantry | 40 × 48 px |
| Cavalry, chariot | 56 × 56 px |
| Elephant, siege | 72 × 72 px |
| Boat | 80 × 80 px, anchored 24 px above the bottom: a hull reaches as far toward the camera as away from it, so a boat is drawn by its middle |
| Small building (House, Farm) | 64 × 64 px (1×1 or 2×2 tiles) |
| Medium building (Barracks, Storehouse) | 128 × 96 px (2×2 tiles) |
| Large building (Town Center, Temple) | 192 × 144 px (3×3 tiles) |
| Wonder | 384 × 320 px (5×5 tiles) |

Anchor point is the sprite's ground contact point, declared per frame in the
atlas manifest. Getting anchors wrong is the most common source of "sprites
sliding around" bugs, so they are authored data, not a guess.

### 2.4 Palette and player colours

*Superseded for the new look: its sets are RGBA with soft alpha, not
indexed (`docs/look/colour-sets.md`). Player colour is a grey mask
through the owner's eight-step ramp, which is still palette indices
240–247 of the owner's row, so the player colours and their
colour-blindness bars stand. The indexed rules below apply to the old art.*

- **Indexed 256-colour palette**, one shared palette per architecture set.
  Restricting the palette is what makes independently produced art look like one
  game, and it is why the 1997 aesthetic is coherent. **As built:** the four
  sets share the one palette, `ancient`; its sand, cloth and granite ramps
  carry the sandstone, the paint and glaze, and the dark tile.
- **Palette indices 240–247 are reserved for player colour** and remapped in the
  fragment shader to the owning player's ramp. Art is drawn once, in the
  reserved indices, and appears in all eight player colours.
- Player colours: blue, red, green, yellow, cyan, magenta, grey, orange —
  checked against deuteranopia and protanopia simulation before we commit. That
  check is `cargo test`, not a review step; the ramps are generated to maximise
  the worst pair rather than picked by eye, and owners are assigned in that
  order so small games only use the best-separated four. See D18 and
  `docs/08` §6.
- Index 0 is transparent.

### 2.5 Age variants

*Superseded for the new look (D40): buildings have two tiers, an early
look for the Stone and Tool Ages and a late one from the Bronze Age
(`docs/look/buildings.md`, "Early looks"), and a unit has one look in every
age (`docs/look/units.md`, "Which look"). The four-age walk below is the old
art's.*

Pillar 1 ("you can see your empire advance") lives here. Each building needs
**one sprite per age it exists in** — not a recolour, a visibly different
structure: thatch and timber in the Stone Age, mudbrick in the Tool Age, dressed
stone and columns in the Bronze Age, monumental in the Iron Age.

Infantry get costume variants per age too (hides → cloth → bronze → iron).

This is the single largest art cost in the project, and it is where the money
should go.

**As built** (`docs/07` D29): a building keeps its shape and changes its
materials and trim. Stone Age: mudbrick under thatch. Tool Age: a timber
frame on the mudbrick, shingle roofs. Bronze Age: plaster over a stone
base course, terracotta roofs. Iron Age: dressed stone with cornices and
pilasters, slate roofs. That is the Greek architecture; the Egyptian, the
Mesopotamian and the East Asian restyle the same buildings in their own
materials, roofs and wall work, age by age, each with its own Wonder
(`docs/07` D34). The infantry go from tunics to hide caps and
wraps, then bronze and then iron caps, pads and greaves, with a cape in the
Iron Age; villagers from bare heads to a linen cap, a straw hat and a hood.
The ranged soldiers, the riders, the farm and the walls have one look.
The figures are jointed, with faces, hair or helmets, belts and shaped
weapons, and the riders sit horses of the same build (2026-10-04, after
the owner found the first figures too plain). The Wonder is Iron Age only
and has the one look.

---

## 3. Terrain

*Superseded for the new look by `docs/look/ground.md`: a texture per type
blended across tile boundaries, moving water and scattered scenery. The
text below is the old art's.*

- **Terrain types:** grass, dirt, desert, sand/beach, shallow water, deep water,
  forest floor, snow. Each with **4 tile variants** to avoid visible tiling.
- **Edge blending**: transitions between types via alpha masks, 8 directional
  mask tiles per pair, blended in the shader.
- **Trees** are entities, not terrain — they occupy a tile, have hit points and
  are removed when felled, so the forest line visibly recedes over a match.
- **Cliffs**: 12 dedicated tiles (4 straights, 4 outer corners, 4 inner corners)
  per elevation transition.
- Decorative clutter (rocks, shrubs, bones) scattered by the map generator,
  purely visual, no collision.

**As built** (`docs/07` D28): the ground's colours blend per vertex between
types, and each tile carries its type's rendered grain over them, one layer
per type; the variants and mask transitions above are not built.

---

## 4. UI art

*Superseded for the new look by `docs/look/ui.md`: a skin over the same
layout, with a baked serif and sans face, and the pictures baked from the
world's art. The text below is the old UI's.*

- **Panel style:** carved stone and timber frames, warm neutrals, matching the
  era. High contrast against the world so the HUD reads instantly.
- **Icons:** 48 × 48 px at 1×, one per unit, building, technology and command.
  Silhouette-first: an icon must be identifiable at 24 px in greyscale.
- **Fonts:** one serif display face for headings and age names, one clean
  sans-serif for numbers and body. Both must render crisply at small sizes; all
  numerals tabular so resource counters do not jitter as they tick.
- **Cursor set:** default, move, attack, gather (one per resource), repair,
  garrison, convert, invalid.

---

## 5. Audio

### 5.1 Inventory

| Category | Count | Notes |
|---|---|---|
| Unit acknowledgments | 3–5 per unit type | Randomised, never repeating consecutively |
| Unit selection | 1–2 per unit type | Distinct from acknowledgment |
| Attack / impact | 4 per damage type | Melee, pierce, siege |
| Death | 2–3 per unit class | |
| Work loops | 1 per gather task | Chopping, mining, foraging, farming, fishing, building |
| Building | Complete, destroyed, under-construction loop | Per size class |
| Ambient beds | 1 per terrain type | Low, looping, positional |
| UI | Click, invalid, notification, research complete | |
| Age fanfare | 1 per age | Short, distinct, memorable |
| Music | 1 title theme + 1 stem per age + 1 combat stem | Cross-faded; the theme plays outside a match |

### 5.2 Rules

- Every player action produces a sound within **50 ms**. This is the single most
  important audio requirement in the document.
- Randomised pitch (±5%) and round-robin selection on all repeated sounds.
- Voice limiting: at most 4 concurrent instances of any one sound.
- World sounds are positional (pan + distance attenuation from camera centre)
  and audible but quiet off-screen, so you hear your economy running.
- Nothing plays for events in fog you cannot see — audio must not leak
  information the fog is hiding.

### 5.3 Musical direction

Ancient-world instrumentation — frame drums, lyre, oud, bone flute, low male
chorus — with each age's stem adding instrumentation over the last, so the score
"ages up" with the player. Sparse rather than constant: silence between cues is
what makes the world feel large.

Each age's stem is its own piece, not the last one with a layer added: the
owner, playing, found four stems that shared a tune and a tempo sounded like
one (2026-10-04). Each has its own tempo, mode and tune, so an age reached is
heard as well as seen. As placeholders (`audio::placeholder`): the Stone Age
at 60 beats a minute in A minor pentatonic, frame drum and bone flute; the
Tool Age at 80 in D dorian, the lyre's running figure, a shaker and the
flute; the Bronze Age at 96 in G mixolydian, a processional horn over a
walking bass and the chorus; the Iron Age at 112 in C harmonic minor, doubled
war drums, a snare, a hammering bass and the horn high.

---

## 6. Production plan

Art is not on the critical path for gameplay. The order is:

1. **Placeholder pass (immediately).** Flat coloured diamonds and boxes with
   correct sizes, anchors and facings, so everything is playable and testable
   before a single sprite exists. Generated as files by `atlas placeholder`
   rather than at runtime, so they exercise the whole pipeline and pass the same
   gate real art will — see D17. **Done.**
2. **Greybox pass.** One real sprite set for one civ, one age — proving the
   pipeline end to end (source PNG → atlas → manifest → in-game, with player
   colour remapping and mirroring working).
3. **Vertical slice art.** 2 civs × 2 ages, ~12 units, ~10 buildings.
4. **Full art.** Remaining ages, civs and architecture sets.

Every sprite goes through `tools/atlas`, which validates size, anchor, facing
count and palette conformance and **fails the build** on violation. That
validation is what keeps art from four sources looking like one game. It is
wired into CI as `scripts/check-art.sh`.
