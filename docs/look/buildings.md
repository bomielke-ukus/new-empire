# Buildings in the new look (phase 3)

Binding for every building colour set (`docs/look/colour-sets.md` holds
the format; this file says what a building set contains, how the game
picks one, and how the art kit makes it).

## Which look

Set names are as for the old art: `<kind>` is the first architecture's
(Greek), `<kind>_egyptian`, `<kind>_mesopotamian`, `<kind>_asian` the
others; an age suffix (`_tool`, `_bronze`, `_iron`) after the
architecture's makes a look for that age and later, and `_early` (colour
sets only) the look before the Bronze Age (see "Early looks").

With the new art on (`Settings::new_art`, `mapview --look 1`):

1. A kind with **any** colour set is drawn from colour sets only. Every
   indexed set of that kind, of every age and architecture, is left out
   (`Atlas::with_sheets`). There is no placeholder for it either.
2. For an owner of architecture A in age G the look is, in order: A's
   colour set of the latest age up to G; else the first architecture's
   colour set of the latest age up to G; else the kind's first colour set
   (by architecture, then age) as a stand-in, so a kind whose only colour
   set is `temple_egyptian` is that temple for everyone.
3. A kind with no colour set at all is drawn as before, from its indexed
   sets, ages and architectures included.

Phase 3 made one look per kind per architecture, the grand one. An age set
added later (`temple_iron`) wins from that age on, exactly as the old art's
do. With the new art off no colour set is loaded and none of this changes
anything (tested:
`with_the_new_art_a_kind_with_a_colour_set_never_falls_back_to_old_art`).

### Early looks: the town grows up

The game is progress through the ages, so a town starts humble and steps
up when it reaches the Bronze Age. Two tiers, so each kind costs one more
set, not three, and the late sets kept their names and export hashes:

| tier  | ages          | set                              | what |
|-------|---------------|----------------------------------|------|
| early | Stone, Tool   | `<kind>[_<arch>]_early`          | humble materials (below) |
| late  | Bronze, Iron  | `<kind>[_<arch>]` (as before)    | the phase 3 look |

`_early` is an age suffix of its own (`sprites::EARLY`; `set_target` gives
it age code 4, filed under `EARLY_LOOK_BASE + arch * 500 + kind`). Rule 2
above becomes, for an owner of architecture A in age G: A's colour set of
the latest age from Tool up to G; else, below the Bronze Age
(`EARLY_UNTIL`), A's early set; else A's set without an age; then the same
three for the first architecture; then the stand-in. So an architecture
with its own late look but no early one keeps its own look in every age
(it never borrows the Greek early hut), and a `_tool` set would still win
in the Tool Age. Tested: `an_early_look_draws_its_kind_before_the_bronze_age`.

The view needs nothing else: the scene asks `Atlas::variant` for every
building every frame with its owner's age now, so on the age-up every
building, finished, half built or fallen, switches look at once, under
the age-up glow; a site's stages and a ruin's rubble are the early or late
set's own (each set has its stages and rubble), so they follow the look
the owner's age gives. A building remembered in the fog keeps the age it
was seen in (`sim::fog::Memory::age`), as before. A match's atlas holds
only the tiers in use ("Memory", "Only the tiers in use").

Early sets exist for every kind buildable before the Bronze Age
(`crates/sim` `kinds.rs`: the Town Center, House, Storehouse, Barracks and
Dock from the Stone Age; the Farm, Watch Tower, Archery Range, Stable and
Market from the Tool Age). The Palisade is a wall of stakes in every age
and keeps its one look. The Egyptian and Mesopotamian farms are already a
reed-shaded plot on a canal, so they have none: 38 sets.

They are built in modules of their own, `tools/look/greek_early.py`,
`egyptian_early.py`, `mesopotamian_early.py`, `asian_early.py`, on a shared
kit `early.py` (thatch courses, conical and hip thatch, wattle, stake
palisades, daub on fieldstone, rough logs, dyed hides, hide shields,
stone-tipped spears, clubs). They import the late modules for their props,
so the late sets' hashes do not change when an early model does. Same
footprints, classes, `flags: False` main flag poles, smoke points and fire
counts as the late sets; the same props (the training dummy, weapon racks
and target in a barracks, timber, stone, sacks and gold in a store, the
scarecrow in a farm); the player's colour on flags, cloths, hides and
shields:

| | Greek | Egyptian | Mesopotamian | Asian |
|-|-|-|-|-|
| walls | lime-washed daub on fieldstone | plain mudbrick, one house whitewashed | mud plaster, rounded tops; reed | loess daub between timber posts; rammed earth |
| roofs | steep thatch in courses | palm logs under reed mats, ends showing | arched reed halls (mudhif), reed mats | deep conical and steep hip thatch |
| town centre | a megaron: long hall, porch on two posts, a second hut, a wattle court with the hearth | a whitewashed two-storey house, a mud wing, beehive granaries, a walled court | a great mudhif beside a mud house, a reed-fenced court, the standard | a long hall on a rammed-earth platform, a round house, the drum and streamers |
| house | a one-room hut, wattle yard, goat | a palm-log-roofed box, reed shade, bread oven | a reed hut and a mud store, oven | a round house under a cone of thatch, millet rack, pig |
| barracks | a stake palisade, a thatched shed | a mud-walled yard, reed shade, cowhide shields | a reed hall, a plain mud yard wall | a rammed-earth yard, thatched shed |
| tower, dock, farm | log tower, log jetty with a dugout, wattle field | palm-trunk tower, log jetty with a papyrus boat | mud tower with a reed top, reed hall over a reed boat | log tower, jetty with a bamboo raft, millet field |
| archery range | straw targets before a high earth bank with turf on top and a low wattle revetment, rag lane markers, a thatched lean-to over a bow rack | targets before an earth butt faced with plain mudbrick, a reed shade on palm posts over the bow rack, a reed mat shooting line | targets before a rounded mud bank, a reed shelter over the bow rack, a reed fence | targets before a rammed-earth bank capped with thatch, a thatched shed over the bow rack, a bamboo fence |
| stable | a thatched daub byre, horses over wattle half-doors, a rough-rail paddock, a log trough | mudbrick stalls under palm logs, horses over reed half-doors, palm-rail paddock, mud trough | a mud-plastered byre with three stalls, a little reed hay hall, palm rails, mud trough, the standard | a post-and-daub hall under a thatched hip, a hay shed, bamboo paddock, log trough |
| market | a thatched store hut, stalls of rough posts under dyed cloths and a hide, goods on mats, a goat | a plain mudbrick store, cloth and hide stalls on palm posts, produce on reed mats, a donkey | a reed store hall, stalls on palm poles, a coracle of fish (tipped up on a stone, its bowl and catch showing), a donkey | a round store house, stalls under thatch and dyed cloth, painted pots, a pig |

The ranges' butts read as butts: in every early range the bank stands well
over the targets (0.6 to 0.85 tall), and the targets are smaller (`r`
0.17, the Egyptian `s` 0.7) and stand low (`early.target(stand=0.1)`: the
rim a tenth above the ground, not 0.3), so the earth shows over and between
them rather than a row of targets in front of a shed. In every early stable
the paddock horse stands side-on at the paddock's left (`(-0.6, -0.44)`,
facing `-3 pi / 4`), the trough and hay on the right: on screen it is left
of the stall doors, which it used to hide (it stood in the middle of the
front, in line with them). The Mesopotamian byre has three stalls, not
four: four heads crowded at zoom 1.

The late Asian market's shop is roofed in bark shingle (`asian.SHINGLE`),
not the grey tile of the halls of state, so it no longer reads as one.

The Tool Age kinds share their props through `early.py`: a straw target
on a pole tripod with a ring of the owner's colour, an A-frame bow rack,
hide quivers banded in the owner's colour, rags on sticks for lane markers
and signs, a log trough, a stall door with a horse looking out, hay heaps,
a market stall (rough posts, a split-log counter on stones, a cover of
dyed cloth, hide or thatch, goods: baskets, pots, fleeces or fish) and a
mat of goods. None of them smokes; each has three fire points.

Thatch (`early.thatch`) is streaked along its slope: the shader takes a
horizontal tangent from the surface's normal and stretches its noise down
the slope, so a gable, a hip, a cone and a lean-to all show straw without
UVs, with a few weathered patches. Each course's lowest strip is darker
(the `thatch_dk` point attribute the roof builders write, 1 at the eave),
so the courses step and the eave reads as a line; a gable's ends carry a
chevron of thatch over the courses' cut ends, which read black.

The early Egyptian town centre was the smallest of the four beside its
late look: its upper storey now covers most of the house, with a little
roof room on top, and the court has a higher wall, a gate of two mud piers
under a palm-log lintel hung with the owner's cloth, and a taller mast.


What they cost (`atlas_memory`, sprite textures in MiB, before the early
sets, with the first 26, with all 38): Greeks only 130.5, 143.0, 145.5;
Greeks against Egyptians 175.5, 198.0, 205.5; Egyptians against Shang
175.5, 195.5, 203.0; the title 138.0, 153.0, 155.5; all four 250.5, 293.0,
305.5. They are loaded by the same per-match rule
as the rest (`Architectures::keeps` by the name's architecture), so a match
holds only its architectures' early sets. A match holds both tiers of
every kind, though only one is drawn per side at a time; loading the late
tier only once a side reaches the Bronze Age (and dropping the early one
once every side has) would win the 20 to 30 MiB back, but needs the app to
reload the atlas mid-match (`App::ensure_world_art` does so for units
today). Not done.

`mapview --scenario town --age stone|tool|bronze|iron` lays the town out
in that age with only what it can build (the Iron Age by default); the
look golden `look-town-early` is the Greek town in the Tool Age.

## What a building set holds

One cell size and one anchor for every frame; the class is not turning, so
one row per animation, one column per frame, in this order:

| animation      | frames | ms   | loops | what                                        |
|----------------|--------|------|-------|---------------------------------------------|
| `construction` | 3      | 200  | no    | the site, the building at ~35%, at ~70%     |
| `idle`         | 1      | 160  | yes   | the building                                |
| `rubble`       | 1      | 200  | no    | what is left when it falls                  |
| (walls) `arm`  | 8      | 1000 | no    | one arm per neighbour, see Walls            |
| (gate) `shut`, `open` | 4 each | 1000 | no | one per line, see Walls                 |

Unused cells (the idle and rubble rows' columns 2 and 3) are transparent.
The view uses these exactly as an indexed set's: construction stage
`done / (work / 3)` picks the frame (`Atlas::stage_frame`), uncropped;
`Atlas::own_rubble` while the building lies fallen; for its first
`COLLAPSE_TICKS` the idle frame sinks into the rubble. A building set
without them falls back to the generic pegs, the idle frame cropped, and
the footprint's indexed rubble, so a set must have all three.

Player colour: the mask is made per frame from the model, so whatever is
player-coloured in a stage keeps its mask. Flags and awnings may be absent
from the stages and rubble.

## How the kit makes them (`tools/look`)

The art agent writes only the idle model function. `export.py --stages`
renders, from that one model, with no per-model work (`stages.py`):

- **construction 0**: the model removed; the footprint pegged out with
  string at knee height, a levelled earth patch, a trench along the walls'
  line (the model's ground rectangle), a pile of squared blocks in the
  wall's colour and a stack of timber; on a 3 x 3 or larger site, pegs
  along the sides and three piles of blocks (six on a Wonder's) and more
  timber; a farm's site its first furrows, fence stakes and seed sacks, a
  dock's a row of piles driven along its back, logs and planks
  (`stages_fix.py`, below).
- **construction 1, 2**: the model cut by a horizontal plane at 35% and 70%
  of its height (of its mass: thin poles and flags do not count). The walls
  are left open-topped, never capped flat (a flat cap reads as a finished
  roof): a cut through a mass as wide as a room (twice its area over its
  perimeter at least 0.2 tile) becomes a ring of wall, its thickness
  showing, round a dark interior sunk to the floor (or to whatever stands
  inside); a very wide mass (over 1.0: a ziggurat's stage, a pyramid) a
  ring round a shallow sunken core; a post or a thin wall keeps a flat cap.
  Blocks of the next courses lie along the ring's outer edge one or two
  high here and there, so the top steps. A wall mass whose own top is under
  the cut once its roof is gone is opened the same way just below its top.
  A roof is never half there: any part wholly above 40% of the
  height that mostly faces up, or is the roof's colour, goes; small things
  (plants, pots) crossing the cut go rather than being sliced. Timber
  scaffolding round the ground rectangle up to the cut: posts, ledgers,
  braces on the two sides the camera sees, planks along the top; a few
  blocks waiting in front.
- **rubble**: the model removed; on its ground rectangle a dust stain, a
  low mound, broken blocks in the wall colour, charred beams, broken tiles
  in the roof colour and two stubs of wall.
- Colours: the idle frame is rendered first and its colours clustered
  (`stages.palette`): the wall is the commonest colour in the picture's
  lower half, the roof the commonest clearly different one in its upper
  part. A Greek ruin comes out white and terracotta, an Egyptian one
  sandstone.
- After rendering, every cell is trimmed to the union of all frames' drawn
  pixels (on even pixels) and the anchor moved with it.

`export.py --anims '{"arm": [{"arm": 0}, ...]}'` adds animations whose
frames are the same builder called with more keyword arguments.

### `SETS` and the batch export

Each architecture module (`greek.py`, `egyptian.py`, `mesopotamian.py`,
`asian.py`), and `nature.py` for the resources (`gold_mine`, `stone_mine`,
`berry_bush`: one `idle` frame each, `stages=False`, as their old sets),
declares its sets:

```python
SETS = {
    "barracks_egyptian": dict(
        func="egyptian.barracks",   # required: MODULE.FUNC
        cls="MediumBuilding",       # required: size class (docs/05 2.3)
        tiles=2,                    # the game's footprint (default: the class's)
        kwargs={},                  # builder keyword arguments
        fit=None,                   # scale the model to this many tiles
        model_tiles=None,           # the model's own footprint, for fit
        stages=True,                # True: building stages; "flat": farm; False: idle only
        anims={},                   # {"arm": [{"arm": k} for k in range(8)]}
        sun_angle=None, samples=None,
    ),
}
```

`/usr/bin/python3.13 tools/look/export_all.py [--only NAME ...] [--jobs N]
[--force] [--list] [--debug DIR]` exports every declared set and checks it
with `check_set.py`. A set is skipped when its manifest's
`// export-hash:` line matches the hash of: the entry, the source of the
module that draws it and every `tools/look` module it imports, `lib.py`,
`stages.py`, and `export.py`'s `EXPORT_VERSION`.

## Inside the footprint

Nothing of a building stands on the ground outside its footprint (half
a tile each way for a 1 x 1, 1.0 for a 2 x 2, 1.5 for a 3 x 3, 2.5 for the
Wonder): a prop past it pokes into the next tile and overlaps the building
or units there. `export.py` checks it on every export (the idle model's
vertices at most 0.1 above the ground, the largest |x| or |y|; "ground-level
reach ... OUTSIDE" when over the half-width by more than 0.001); roofs,
eaves, flags and cloth higher up may overhang a little, as they do.
`tools/look/reach.py` prints every set's reach without rendering (about a
minute for all 110; `--detail` names the meshes that reach furthest).

All 110 building sets are inside: the last 35 that were not (1.002 to
1.077 of the half-width; the Greek watch tower 1.15) had props pulled in,
not the buildings shrunk: wheels of the engines in the siege workshops, the
Egyptian stall horses' rumps through the back wall, the Egyptian
government centre's sphinxes, sacks, hides and crates at the yard's edge,
ladders and door steps of the watch towers (a ladder's foot now stands on
the footing), the gate piers of the Egyptian town centres, the bitumen dado
of `mesopotamian.mud_block` (a hair, 0.005, proud of the corner buttresses,
not 0.0125), the Greek early barracks' shed walls (they were set outward
by a sign slip), the Greek gate's plinth. The largest now are the gates
and walls, at exactly the tile's edge where they join their neighbours,
then the Asian town centre and barracks (0.999), the Mesopotamian Wonder
(0.998).

## Walls and gates

Today (`crates/view/src/walls.rs`, `scene.rs::push_arms`) a wall tile is
its **post** (the `idle` frame) plus one **arm** frame per neighbour it
joins, drawn on the post's anchor: `arm` frame k reaches toward
`WALL_DIRECTIONS[k]` = (1,0), (1,1), (0,1), (-1,1), (-1,0), (-1,-1), (0,-1),
(1,-1) in game tiles, ending at the shared edge (orthogonal) or corner
(diagonal), where the neighbour's arm meets it. Arms are depth-sorted
against the post by `arm_depth`. A gate is not a post: it is `shut` or
`open` frame l (0 to 3), standing across line l, the line of
`WALL_DIRECTIONS[l]`; its `idle` frame is its look in memory and ghosts.
There is one frame per direction, not per neighbour mask.

Game axes to the kit's: game +x is the model's +X, game +y the model's -Y
(the camera looks from (+X, -Y)). So arm k points along
`(dx, -dy)` of `WALL_DIRECTIONS[k]` in the model.

A colour wall supplies: `func(arm=None)` drawing the post alone when `arm`
is None and the arm k alone (no post) otherwise, both centred on the tile;
declared with `anims={"arm": [{"arm": k} for k in range(8)]}`. A gate:
`func(line=0, open=False)`, declared with `anims={"shut": [{"line": l,
"open": False} ...], "open": [... True]}`, its idle being line 0 shut. The
exporter renders these now; the stages and rubble are made from the idle
(the post), which is what a wall site shows.

**Shadows apart.** Each piece is rendered alone, so its shadow on the
ground is drawn where its neighbours' pieces stand: the afternoon sun casts
along game -y, so along a wall running in y a post's shadow lies under the
arms of the tile behind it, which are drawn before the post, and the shadow
painted over them in dark bars. The atlas therefore cuts every colour wall's
and gate's frame in two (`sprites.rs::split_shadow`): the shadow (its
translucent near-black pixels, `is_shadow`) and the rest, each trimmed, one
anchor; `Atlas::shadow_of(frame)` gives the shadow. The scene draws it at
the piece's depth less `WALL_SHADOW_DEPTH` (1.4), under the post and arms
of the tile behind, so it falls on the ground and not on the wall (tested:
`a_colour_wall_casts_its_shadow_apart`). Other buildings keep their shadows
in their frames. It costs some page area: the two trimmed rectangles
overlap (about 2.5 MiB an architecture).

## Farms

A farm is one `idle` frame today: the view has no sown, growing or
exhausted states (a farm is reseeded in place, and is not drawn smaller as
it is worked). A colour farm declares `stages="flat"`: construction 0 is the
pegged site, 1 and 2 the field cut at 35% and 70% of its crop height with
no scaffolding, the rubble a trampled stain with a few broken fence rails.
Field states, if wanted later, would be more `idle`-like animations chosen
by `resource / base`; not built.

## Docks

The dock stands on the shore with water under it. The new water is drawn by
the ground (`docs/look/ground.md`), so the dock's sprite must be
transparent wherever water should show: the model has no water, sea bed or
ground of its own, its piles end at z = 0 (the water's surface), and the
shadow catcher at z = 0 gives its shadow on the water as translucent black.
Its rubble should be floating planks rather than a heap: a dock declares
`stages="flat"` until stages.py has a water rubble.

## Smoke, flags and fire

Built for smoke, flags and fire.

### Attachment points

A building's model places named empties, `lib.attach(kind, loc, parent)`
(`attach_smoke`, `attach_smoke_dark`, `attach_flag`, `attach_fire`), in
its own frame. `export.py` projects them into the cell and writes them
into the manifest, in authored pixels like the anchor, for the standing
(idle) look only:

```ron
    attach: [
        (kind: Smoke, at: (148, 60)),        // a hearth's or chimney's mouth
        (kind: Fire, at: (100, 150)),        // where it burns, in the order fires catch
    ],
```

- **Smoke** (`SmokeDark` for a forge) is lifted, if the model hides the
  point from the camera, until it is seen: smoke from a courtyard hearth
  rises from behind the wall in front of it.
- **Fire**: every building with stages places its own `attach_fire`
  empties (`greek.place_fires`, applied to a module's builders by
  `with_fires` just before its `SETS`): the camera's rays every 0.045 unit
  across the built model, kept where they land facing the camera on its
  mass (not a pole, a cloth, a plant or the player's colour) between 0.42
  and 0.88 of the height of its visible top, with neighbours round them that
  do too, so on roofs and upper walls, never at a wall's foot and never so
  high the flames stand on nothing; the first nearest the upper middle, each
  next the farthest on screen from those chosen, leaning toward the higher.
  How many: 2 for a 1 x 1 building, 3 for 2 x 2 and for a dock, 4 for a
  town centre, 5 for a Wonder. For a model with no `attach_fire` (the walls
  and gates), the exporter finds them: the camera's rays every 4 px across the cell, kept
  where they land on the building's own mass (above 0.4 of a unit, facing
  the camera, not a pole, a rod, a sheet such as a cloth or door, a plant
  or anything in the player's colour) with neighbours 12 px round that do
  too; the first nearest the upper middle of the mass (the roof), each next
  the farthest from those chosen. How many: 2 for a 1 x 1 building, 3 for
  2 x 2, 4 for 3 x 3, 5 for a Wonder, 1 for a wall post or gate, none for a
  farm or a resource; `fires=N` in a `SETS` entry overrides (docks: 3).
- **Flag** points are written only for a model built without its own cloth
  (kwargs `"flags": False`, see "Flags").

Who smokes now (placed by hand in the four architecture modules):

| | house | town centre | temple | siege workshop (dark) |
|-|-|-|-|-|
| Greek | a chimney pot on the ridge | a chimney pot on the hall's ridge | the altar's fire | a smith's hearth under the frame |
| Egyptian | the yard's bread oven | a hearth on the upper roof | incense, from the sanctuary's roof | the shed |
| Mesopotamian | the yard's bread oven (not the roof, under its shade) | the gate's brazier | the terrace's brazier | under the reeds |
| Asian | the kitchen's chimney | the incense in the ding | the incense in the ding | the shed |

No store, market, stable, range, academy, government centre, dock, tower
or wall smokes; every building with stages can burn.

### Points without re-rendering

`export.py --points-only` (and `export_all.py --points-only`, every set,
stale or not, a few seconds each) rebuilds the model, checks it still
renders what was rendered, and rewrites only the manifest's `attach` and
its export hash. The check is `// export-geometry: F` in the manifest's
header, written by every export: a hash of every mesh's evaluated vertices
(world space, to 1e-4), face and loop counts, shading, render and shadow
flags and materials, and every material's node values and links, over the
idle and the extra animations (the stages are made from the idle by
`stages.py`, which the export hash covers). An empty draws nothing and is
not in it, so adding `lib.attach` calls changes the module's source (every
set it draws goes stale) but not the fingerprint; any other change does,
and `--points-only` then fails (exit 3): that set needs a full export.
`--adopt` took the fingerprints of the sets exported before there were any,
allowed only while their hash was up to date.

### The effects (`tools/look/fx.py`)

Colour sets of their own, filed under `sprites::FX + i` as the scenery is
(`FX_SETS`), loaded with every architecture. Each is a looping `idle`
(declared as `anims={"idle": [{"frame": i} ...]}` with `timing`), class
`SmallBuilding`, its anchor the attachment point; its builders set
`no_ground` (no shadow catcher: an effect casts no shadow and the flag hangs
below its origin). Smoke and fire are billboards: discs in the camera's
plane, Principled with a black base and their colour as emission, alpha a
soft rim broken by noise, so the sheet's alpha is soft and straight.

| set | frames | ms | what |
|-|-|-|-|
| `fx_smoke` | 16 | 125 | one soft plume: 22 puffs with very soft rims, each born every 1/22 of the loop and overlapping its neighbours well over half, rising 2.2 units (slowing), swelling, leaning right with the wind, thinning; shaded as balls lit from the sun's side, the core a little darker and warmer than the rim so it shows on white marble. The builders raise Cycles' transparent bounces to 64: past the default 8 a ray stops on the last disc and draws it solid |
| `fx_smoke_dark` | 16 | 125 | the same, sooty |
| `fx_fire_small` | 8 | 100 | six flame tongues (three stacked discs each: yellow core, orange, red rim) under half a tile across, a breathing glow, a dark column of smoke out of the tips |
| `fx_fire_large` | 8 | 100 | three clusters of taller tongues, a wider glow, a dense dark column rolling out of the flames on the fire's loop (behind them) |
| `fx_flag` | 8 | 125 | a flag's cloth 0.72 x 0.44 (player colour, a gold stripe across its middle) waving from a pole's top: a wave running to the fly, growing toward it, the folds lit; masked |

Every loop divides the renderers' clock's period (512 s), so it wraps
unseen.

### In the view

`Scene::build_full` (`SceneOptions::time`: the renderers' clock, seconds,
the water's; 0 in mapview unless `--time`, and in tests) draws, for every
standing finished building (not a site, not falling, not rubble, not a
building remembered in the fog), an effect sprite per attachment point, at
the building's ground point plus the point's offset from its anchor, at
the building's depth plus `FX_DEPTH` (0.03, a thousandth more per point),
`slot = u32::MAX` (never picked), the frame at `time` plus a phase by a
hash of the building's tile and the point, so no two chimneys puff in
step. Smoke always; the flag always, in the owner's colour; fire by health
(`scene::fires`, `BURNS_BELOW`): under 66% one small fire at the first
point, under 50% two, under 33% every point with the first two large, under
15% every one large. The old art draws no fire, and has no attachment
points, so with the new art off nothing changes. The app passes its GPU
clock in a match, the editor and the title's diorama.
`mapview --scenario burning` is the town with five buildings hurt to each
step by player 1's axemen, spawned beside them and taken away again.

### Flags

The main flag of a town centre, a government centre, a Wonder, a watch
tower, a dock and a barracks is the animated `fx_flag`; small pennants
(houses, stores, ranges' lane flags, market flags), hanging banners and
standards stay static cloth in the model. The flag helpers (`greek.flag`,
which the Mesopotamian buildings use too, `egyptian.flagpole`,
`asian.flag`) take `flags`: `False` draws the pole and finial alone and an
`attach_flag` empty where the cloth's hoist would be; those six builders
take `flags` and pass it to their main flag only, and their `SETS` entries
set `"flags": False`. So with the new art the flag is in the owner's colour
from the view (`fx_flag`'s mask), waves out of step with its neighbours
(the phase hash), and is absent on a site, a part-built frame and the
rubble (the view draws effects on finished standing buildings only; the
stages show the bare pole). The Greek and Asian barracks and the Asian and
Mesopotamian docks had no flying flag; each has one now. One size for all:
a town centre's flag is smaller than its old static one was (1.0 x 0.62),
a tower's larger.

### Stage fixes outside stages.py

`stages.py` is in every unit set's export hash too (`export_all.digest`),
so the building modules import `stages_fix.py`, which wraps two of its
functions in the export process: a strongly saturated wall colour (the
Ishtar gate's blue glaze) gives way to the commonest earthy one, so a
glazed gate's rubble is brick, not blue; and in a flat set (a farm) the
crops are squashed to 35% and 70% of their height in construction 1 and 2,
so the field grows (they were cut at a share of the field shelter's height,
which left them whole). Fold it into `stages.py` the next time the units
are re-exported anyway.

The early modules have one more, `stages_early.py` (imported by `early.py`,
so only the early sets' hashes cover it): `stages.cut_model` drops a roof
that mostly faces up or is the roof's colour, but steep thatch is neither
(its courses are thick slabs pitched past 55 degrees, in a procedural
material), so the cut sliced it and the 70% frame showed each slab's dark
underside. Every early thatch roof (a mesh named `roof` in a `thatch`
material) now goes whole under the same rule as other roofs: above 25% of
the height or crossing the cut.

`stages_fix.py` also (imported through `greek.py`, so every building set's
hash covers it, no unit's):

- **Palette hints.** The stages' colours are read off the idle render, and
  a model whose walls are mostly in shade gave them the shade: the Greek
  early hut's lime-washed daub under its deep thatch came out olive-grey
  blocks and rubble, the mud stables dark brown. A builder may name its
  colours on its root, `stages_fix.hint(root, wall, roof)` (sRGB base
  colours, custom properties `stage_wall` and `stage_roof`), and they win
  over the measured ones: the Greek early house, town centre, barracks,
  storehouse, stable and market (`WALL`, `THATCH`), the four early stables'
  and the Mesopotamian markets' and late stable's mud or daub.
- **The site sized to the footprint.** Construction 0 was one pile of
  blocks and one of timber whatever the size, so a town centre's or a
  Wonder's site was a big empty plot, and a flat set's (farm, dock) a bare
  patch of earth. Now a 3 x 3 or larger site gets pegs every 0.7 along its
  string and three piles of ten blocks (six, larger, on a Wonder's; one pile
  of more than ten stacked into a tower) and more timber; a farm's site its
  first four furrows hoed along the back, a stack of fence stakes and three
  seed sacks; a dock's a row of piles driven along its back, a stack of
  logs and one of planks.

## Memory

The effects add five small sets: 4.9 MiB of colour pages (RGBA and mask,
frames trimmed one by one): each smoke 1.7, the large fire 1.0, the small
0.4, the flag 0.06.

Colour frames are trimmed one by one in the atlas, so a set costs the sum
of its frames' drawn rectangles at 5 bytes a pixel (RGBA and mask).
Measured on the five Greek sets with their stages (phase 3):

| set          | class  | cell (trimmed) | 5 frames |
|--------------|--------|----------------|----------|
| house        | 2 x 2  | 326 x 284      | 1.42 MiB |
| barracks     | 2 x 2  | 340 x 272      | 1.49 MiB |
| temple       | 2 x 2  | 326 x 264      | 1.39 MiB |
| watch_tower  | 1 x 1  | 276 x 308      | 0.99 MiB |
| town_center  | 3 x 3  | 530 x 434      | 3.30 MiB |

The colour pages for everything in `assets/look` went from 2048 x 768
(7.5 MiB, the five buildings with one frame each, the trees and the
scenery) to 2048 x 1408 (13.8 MiB).

Projection for 18 kinds in one architecture: eleven 2 x 2 kinds at about
1.45 MiB, two 3 x 3 (Town Center, Dock) at 3.3, the Watch Tower at 1.0, the
two walls (8 arm frames more) and the gate (8 gate frames more) at about
1.8 each, the 5 x 5 Wonder at about 9: some 38 MiB. Measured with all four
architectures exported: one 8192 x 3840 page, 150 MiB with masks (8192 x
4096, 160 MiB, once the walls' shadows are cut apart), before the units'
colour sets.

### Only the architectures in play

So the atlas holds the colour building sets of the architectures of the
civilisations in play and no others, plus the first architecture's where
one of theirs lacks a look of a kind (the fallback of "Which look") or a
side has no civilisation (it builds in the first), plus everything with no
architecture: trees, scenery, resources, and the units the sides can have
(`docs/look/units.md`, "Memory"). With every architecture exported, the
Egyptians against the Shang hold no Greek building.

- `view::sprites::Architectures` is the set (`of_match(sim)`, `of_civs`,
  `of_sides`, `FIRST`, `ALL`); `keeps(name)` says whether a colour set is
  of an architecture in it. `view::sprites::Loadout` is it with the
  match's units (`sprites::Units`): what the atlas holds.
- `sheets::load_art_for(sprites, look, new_art, loadout)` reads every
  manifest first and decodes only the images of the sets
  `sprites::worth_decoding` picks (`load_art` is it with `Loadout::ALL`):
  the colour sets the loadout keeps, the first architecture's where it is
  a fallback, and an indexed set only if no kept colour set replaces it,
  which with the new art on is none of `assets/sprites` (with it off,
  every one, as before). The images are decoded on
  every core (`sheets::par_map`, std threads, the biggest first), and
  `Atlas::with_sheets` cuts the sets' frames out in parallel too, in the
  sets' order, so the atlas is the same whatever the threads do.
- The game (`crates/app`): `App::art` is the loadout the atlas holds with
  the new art on (as the settings had it at start; `None` with it off, and
  then nothing here happens). The game starts with an empty atlas and
  `load_settings` loads the art the settings ask for, so with the new art
  on the old art is never decoded or packed at all.
  `App::ensure_art(want)` rebuilds the atlas when the loadout differs and
  re-uploads it (`render::Renderer::upload_atlas`, new
  textures and bind group), and rebuilds the diorama's scenery, whose
  sprites point into the pages. Called from `enter_match` (a skirmish, a
  campaign scenario, a loaded save, a replay, a playtest) with the match's
  loadout, before the world's scenery is made, in the moment the game
  already takes to set the match up; after every tick,
  `App::ensure_world_art` loads the set of a unit that turns up without
  one. The editor asks for everything (a side's civilisation, and any
  kind, is a click away); the title's diorama needs its sides'
  architectures in their ages' tiers (the Greeks and the Egyptians in the
  Iron Age: the late looks) and the units standing in its world
  (`Loadout::of_world`): when a match's atlas covers that, it does not
  reload on the way back to the title. A match holds only the tiers of
  its buildings' looks in use: see "Only the tiers in use" below. At start, with the new art
  on, the first architecture and every unit are loaded.
- `mapview` loads everything, as the goldens always have, unless `--civ`
  or `--enemy-civ` names the civilisations: then only theirs.

Measured (release build, 4 cores shared with an export running; median of
three; the decode includes the indexed sets, which every load reads):

| match | colour pages | decode | atlas | total | peak RSS |
|-------|--------------|--------|-------|-------|----------|
| before: everything, one thread | 8192 x 3840, 150 MiB | 1030 ms | 490 ms | 1.5 s | 857 MB |
| Greek only (start, diorama) | 4096 x 2368, 46 MiB | 335 ms | 196 ms | 0.53 s | 445 MB |
| Greek v Egyptian | 8192 x 2240, 87 MiB | 415 ms | 260 ms | 0.68 s | 584 MB |
| Egyptian v Shang (+ Greek) | 8192 x 3136, 122 MiB | 529 ms | 334 ms | 0.86 s | 734 MB |
| all four (editor) | 8192 x 4096, 160 MiB | 636 ms | 396 ms | 1.03 s | 874 MB |

On one thread the same loads take 0.82, 0.96, 1.17 and 1.47 s: the decode
is bound by allocating and faulting in the decoded pages as much as by
inflating them, so four threads give about 1.5 times, not 4. The
decoded sheets are dropped once the atlas is built; the peak is theirs and
the atlas's together. Tested: `a_match_holds_only_the_buildings_of_its_architectures`,
`switching_matches_swaps_the_architectures_loaded`, and the GPU's
`a_colour_frame_draws_as_the_rasteriser_draws_it` (with the atlas uploaded
in place of another).

### Everything in colour

With every kind in colour (130 sets: four architectures' buildings, every
unit, trees, resources, scenery, effects), measured by
`crates/view/tests/atlas_memory.rs` (release, median of three, 4 shared
cores; run it with `cargo test --release -p view --test atlas_memory --
--ignored --nocapture`). Sprite textures in MiB, indexed pages plus colour
pages (RGBA and mask); "before" is the atlas as it was when every kind first
had a colour set:

| load | before | now | after the units' re-export |
|------|--------|-----|----------------------------|
| new art off | 128.0 | 128.0 (unchanged) | 128.0 |
| title, diorama (Greek, every unit) | 161.0 | 148.0 | 138.0 |
| Greeks only (two Greek sides) | 161.0 | 138.0 | 128.0 |
| Greeks v Egyptians | 193.5 | 185.5 | 175.5 |
| Egyptians v Shang | 228.5 | 183.0 | 175.5 |
| four architectures (editor) | 263.5 | 258.0 | 248.0 |

Where it went: the indexed pages with the new art on were already only the
UI's frames (8192 x 128, 1 MiB), but every indexed set was still decoded
and the game built the whole old atlas at start before the settings
switched to the new; now neither happens, and the indexed page is 1024 x
512. The skyline packer fills the colour pages to 92-93% (shelves, 86-88%).
A match of two Greek civilisations loads no chariot or horse archers; a
match with no Greek side loads no Greek building its architectures do not
fall back on. Loading (decode and pack, median of three runs of three, on four shared cores) went
from 0.42 to 0.36 s for the title, 0.52 to 0.47 s for Greeks against
Egyptians, 0.65 to 0.39 s for Egyptians against Shang and 0.68 to 0.55 s
for all four: the decode is a third shorter, the skyline packs in about
the time the shelves did. The start with the new art on also no longer
builds the old atlas first (another 0.21 s). The last column projects the
units exported without decay frames (`decay: Synth`, `docs/look/units.md`, "Memory";
`sprites::tests::projected_memory_without_decay_frames`). On a GPU
limited to 4096 the same frames take 2 to 4 pages of 4096 wide, 1 to 3 MiB
more.

What is left is pixels: for Greek against Egyptian, 171 MiB of trimmed
frames (165 after the re-export), 96.5 MiB of them units', of which 23.3
are the death's lying frames. Below about 170 MiB for two architectures,
with nothing given up, takes compressed textures:

- **BC7** for the RGBA pages (wgpu's `TEXTURE_COMPRESSION_BC`: desktop
  GPUs under Vulkan, D3D12 and Metal on macOS; not most mobile GPUs, nor
  WebGL) is a quarter of RGBA8, and the mask as **BC4**
  half of R8: Greek against Egyptian would take about 50 MiB, not 175.
  BC7 handles soft alpha well (mode 6, separate per-block endpoints) but
  not perfectly: a 4 x 4 block's colours lie on one or two lines, so a
  block where a unit's cloth meets its skin or the shadow meets a bright
  edge shifts by a few levels, and the player-colour path reads the
  sheet's grey through `luma * 7` to pick a ramp step, which magnifies a
  luma error of 1/255 into 7/255 of a ramp step: likely a visible
  shimmer between frames on the masked cloth. Doing it needs: an encoder
  (`intel_tex_2`, ISPC kernels with prebuilt binaries, at load time costs
  CPU seconds for 170 MiB even at its fast setting (not measured here); or
  a build step writing compressed sheets beside each set, which then have
  to be packed in 4 x 4 blocks with frames on 4-pixel boundaries); a fallback to RGBA8 where the feature is
  missing; the rasteriser decoding the same blocks (or the look goldens
  comparing across a tolerance) so `a_colour_frame_draws_as_the_rasteriser_draws_it`
  still holds; and picking (`Atlas::solid_at`) reading alpha from the
  compressed or a separate copy. Recommended only if the budget must
  drop well below 170 MiB: then the mask uncompressed (it is the player
  colour) and BC7 at the slow setting for RGBA, built offline per sheet
  so the game does not encode, with a check that the masked cloth's luma
  error stays under 1/255.
- Smaller, lossless: packing the frames that use the mask first and
  giving the mask texture only their rows would save the mask under the
  rest, 7 MiB of 175 (80% of the frames' area has some player colour).
  Not done.

### Only the tiers in use

A building is drawn in its owner's tier (early before the Bronze Age, late
from it on: "Early looks"), and every building of a side switches with it
when it advances, so most of a match is spent with each architecture in
one tier. Holding both tiers of every architecture in play cost a Greeks
against Egyptians match 215 MiB of colour pages; a match's atlas now holds
only the tiers in use.

- **What is a tier's.** `view::sprites::Tiers` is two bits an
  architecture, early and late; `Loadout::tiers` says which an atlas holds
  (only of its architectures). `worth_decoding` keeps a building's colour
  set if it is drawn in a tier the loadout holds for its architecture
  (`set_tiers`, as `pick_variant` picks): `<kind>_early` early only; the
  set named without an age late only when the kind has an early look, in
  both when it has none (the temple, the Egyptian farm: loaded with
  either); a `_tool` set in both unless a `_bronze` one follows; `_bronze`
  and `_iron` late. A first-architecture set kept as another's fallback
  takes the tiers of any architecture in play. A load that does not know
  the ages holds both: the editor (`Loadout::ALL`), `mapview` and the tests
  (`Loadout::of_civs`, `From<Architectures>`), so nothing `mapview` draws
  changes.
- **What a match needs** (`Tiers`): `of_ages`, each side's tier;
  `remembered`, the early tiers of the buildings the viewers remember in
  the fog, which are drawn in the age they were seen in (an advance out of
  sight is not given away), read only while an atlas holds an early tier
  no side is in, every 20 ticks (`tiers::REMEMBERED_EVERY`); and `coming`,
  the late tier of an architecture with a side before the Bronze Age whose
  Town Center has the Bronze Age at the head of its queue with at most 20
  seconds of it to go (`tiers::COMING_LEAD`; read from the world's
  production queues, which the sim makes public). The fog remembers no age
  its owner has not reached, and refreshes what is in sight when its owner
  advances, so the remembered early tiers only ever go. In a replay every
  side's fog counts (the viewer can be switched).
- **When it changes.** `App::enter_match` loads what the match needs now
  and what is coming (`App::match_loadout`: a new match, a saved game, a
  replay, a scenario starting in any age), as before in the moment the
  match is set up. After every tick `App::ensure_tiers` wants
  `tiers::wanted(have, need, coming)`: what is needed and coming, and every
  late tier held (no side goes back an age, so a late tier is never let
  go in a match, and an advance abandoned near its end and begun again
  loads it once). When that differs from what the atlas holds, and no
  atlas is already being built, `tiers::ArtJob` builds it on a thread of
  its own (`sheets::with_threads`, all cores but one: decode and pack
  exactly as a load does). One job at a time: what changes meanwhile goes
  into the next one, together. A built atlas that would lose a look drawn
  now, or a unit loaded meanwhile (`tiers::may_replace`), is let go and
  another built. Otherwise it goes up to the GPU 16 MiB a frame
  (`Renderer::begin_atlas_upload`, `continue_atlas_upload`,
  `finish_atlas_upload`, while the sprites are still drawn from the old
  textures), and when all of it is there it is swapped in
  (`App::swap_atlas`): the atlas, the loadout, the scenery made again (its
  sprites point into the pages), the old atlas freed on another thread.
  Its HUD pictures were baked for the skin as it was when it started;
  `ensure_pictures` bakes them again if that has changed. A side's
  advance so costs two swaps: its late tier, 20 seconds before the age,
  in beside the early (the age then switches the looks on its tick, with
  nothing to load); its early tier out, after it, once no side of that
  architecture nor any building remembered is drawn in it. A match of four
  sides advancing one after another loads each architecture's late tier
  once and lets its early tier go once
  (`tiers::tests::staggered_advances_load_each_tier_once`).
- **Never a missing or wrong look.** Should the age come before its tier
  (a slow machine, an age reached without the research), `Atlas::variant`
  draws the architecture's look in the tier the atlas holds: after the
  sets of the owner's architecture for the age, its early look
  (`pick_variant`; the first architecture's through its stand-in, made of
  the sets loaded), never another architecture's and never nothing; the
  HUD's pictures follow (`hud_look` asks `variant`). The swap is between
  frames: the frame before draws the old atlas from the old textures, the
  frame after the new from the new.
- **The editor** holds everything, and `ensure_tiers` does nothing there; a
  playtest enters a match as any match does. Nothing changes with the new
  art off (`App::art` is `None`).

Measured (`atlas_memory`, release, 4 shared cores; colour pages with
masks, the HUD's pictures at 1.25x; "both" is the moment between a side's
late tier coming in and its early tier going):

| match | before | now |
|-------|--------|-----|
| Greeks v Egyptians, both before the Bronze Age | 215.0 | 180.0 |
| .. the Greeks' late tier coming (both Greek tiers, Egyptian early) | 215.0 | 200.0 |
| .. the Greeks in the Bronze Age, the Egyptians not | 215.0 | 182.5 |
| .. both in the Bronze Age | 215.0 | 185.0 |
| .. both in it, an Egyptian building remembered from the Stone Age | 215.0 | 200.0 |
| Greeks only, before / in the Bronze Age | 155.0 | 135.0 / 137.5 |
| four architectures, before / in the Bronze Age | 320.0 | 257.5 / 262.5 |

A tier change, measured in the app's test match (release, background
thread on three of four shared cores): read 200 to 250 ms, packed 330 to
580 ms, 0.55 to 0.8 s in all, against 20 seconds of lead. On the game's
thread: the upload in slices (on the software Vulkan driver, `render`'s
`atlas_upload_report`, 200 MiB: 1.3 to 1.5 ms a 8 MiB slice; one slice,
the first submit after the textures are made, takes 130 to 160 ms there,
which is the driver zero-filling the new 160 MiB layer on the CPU; a GPU
clears it itself), then the swap: the scenery 2.4 ms on a 240 x 240 map,
the old atlas freed elsewhere (5 to 25 ms there). Not measured on a real
GPU here.

What is left: the moment both of a side's tiers are held (20 seconds and
the background load before its advance, the background load after) and,
for as long as the viewer remembers one of an enemy's buildings as it was
before the Bronze Age, that enemy's early tier: 200 MiB for the Greeks
against the Egyptians. Keeping only the early looks of the kinds
remembered would save a few MiB of the 17.5, not the rest; drawing a
remembered building in its owner's look now would give the advance away.

Tested: `a_match_loads_only_the_tiers_in_use`,
`a_look_falls_back_to_the_tier_loaded`, the app's
`ageing_up_loads_the_late_tier_and_lets_the_early_go` (the job held back
until after the age: drawn in the early look meanwhile, then swapped,
then the early tier let go, two swaps and no more),
`an_early_look_remembered_stays_until_seen_again_and_a_replay_follows`,
`a_match_entered_in_the_iron_age_loads_only_the_late_looks`, the `tiers`
module's tests, and the GPU's `a_colour_frame_draws_as_the_rasteriser_draws_it`
(the atlas also put up a row at a time).
