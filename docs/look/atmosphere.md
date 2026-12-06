# The atmosphere (the revamp, phase 5)

With the new art on (`Settings::new_art`) and its atmosphere on
(`Settings::atmosphere`, on by default, the settings screen's ATMOSPHERE
row, shown only with the new art), the picture is drawn as one sunlit
place: never-seen ground is a soft ink-blue haze, remembered ground a cool
faded memory, the ground fades into the haze past the map's edge, cloud
shadows drift over everything, deep water glints, and a gentle grade warms
the world. Off (either setting), every frame is drawn exactly as before:
the non-look golden images and the look ones drawn with `--atmo 0`
(`look-battle-flat`) are unchanged by it.

The maths is written once, in `crates/view/src/atmosphere.rs`; the
software rasteriser calls it (`raster::draw_backdrop`,
`raster::draw_ground_with`, `raster::draw_sprites_with`), and the GPU does
the same sums in `crates/render/src/shaders/` (`common.wgsl`: memory and
grade; `ground.wgsl`: haze, feather, clouds, glints, backdrop;
`sprites.wgsl`). A unit test checks the shaders' constants against the
module's; `crates/render/tests/headless.rs`
(`the_atmosphere_draws_as_the_rasteriser_draws_it`) checks the GPU's
frame against the rasteriser's (mean channel delta about 0.4, under 1% of
pixels more than 6 apart).

Everything is a function of world position, the window position (the
vignette) and the renderers' clock (`ground::wrap_time`, `--time` in
mapview, 0 in tests), every drift a whole number of cycles in its
512-second period. Nothing is random and nothing reads the wall clock.

All noise is `assets/look/terrain/noise.png` (`docs/look/ground.md`),
read at other scales.

## Fog of war

The fog's light per tile corner (`view::fog`) is interpolated over the
ground as before: 0 never seen, 0.5 seen once, 1 in sight.

- **Haze** where the light is 0: a mix of ink blue (0.17, 0.19, 0.26)
  and dusky grey (0.25, 0.25, 0.29) by the noise at about 20 and 6 tiles
  across, in world space, so it pans with the map. Exactly the haze,
  whatever the ground under it. Zoomed out the mottle is calmer, or its
  clouds crowd the window and read as a storm: its contrast about the
  middle is 40% at zoom level 0.5 (`HAZE_CALM`), rising to all of it at
  zoom level 1 and in (`atmosphere::haze_contrast`; the zoom level is the
  player's, display scale aside, the camera uniform's `c1.z` on the GPU).
- **Feather**: known ground rises out of the haze as the light goes from 0
  to 0.5, after the noise (about 3 tiles and 1 across) takes up to 0.4 off
  the light. So the edge wobbles instead of following the tile corners,
  and only ever onto ground the player knows: where the light is 0 the
  haze is all there is. Nothing is revealed that the fog rules did not
  already show (tested over random fog states:
  `raster::tests::the_atmospheres_fog_leaks_nothing_of_ground_never_seen`).
- **Memory** at light 0.5: the colour kept 40% saturated toward its luma,
  times (0.55, 0.59, 0.71): dimmer, greyer and cool, so it reads as
  remembered rather than as merely dark. Between 0.5 and 1 it blends to the
  colour itself. Buildings and nodes drawn from memory (sprite light 128)
  get the same tone.
- **Sprites in the haze**: a world sprite fades into the haze as the
  ground under each of its pixels does, so a tree or a building on the
  last tiles explored has no hard edge and a forest's edge fades as one,
  not tree by tree. How far the ground at a point rises out of the haze
  is `atmosphere::known` (the feather and ramp above), read per pixel at
  the pixel's own spot on the ground plane (`atmosphere::ground_known`:
  the fog's bilinear light and the feather noise, as the ground reads
  them), so the sprite and the ground behind it are hazed in step. The
  rasteriser does it per pixel; the sprite shader does the same sums
  (it reads the fog's light texture and the ground's noise, bound as
  groups 2 and 3 of the sprite pipeline). Worked once a sprite on the CPU
  (`atmosphere::sprite_fog`, one word of its instance data): whether the
  fog touches it at all (not, and it is drawn as before, byte for byte,
  if the light at every corner its ground covers is clear of the
  feather), how far the ground where it **stands** rises out of the haze
  (its foot; for an effect on a building, the building's foot,
  `SpriteInstance::stand`), and the haze's colour at its foot. A pixel
  shows (`SpriteFog::veil`) no more than the ground under it, and no more
  than its foot's haze lets it, thinning to no limit 96 px above its foot
  (`SPRITE_RISE`), so a tree standing in the feather is hazed at the base
  and clear by the canopy where the ground behind it is clear; but, over
  ground never seen, a sprite that stands in the clear shows up to 45% of
  itself (`SPRITE_STAND`, a tall thing in front of the haze, softened),
  and never less than 30% of itself (`SPRITE_VEIL_MIN`): what stands on
  known ground is never lost. Because the limit that varies from sprite to
  sprite is only the foot's, over the band between those two, neighbours
  agree to within 0.15 where the old flat per-foot number stepped by up to
  0.7 (tested: `atmosphere::tests::neighbouring_sprites_fade_alike`). It
  only ever hides: nothing is shown over ground never seen beyond that
  band (`raster::tests::the_atmospheres_fog_leaks_nothing_of_ground_never_seen`
  checks sprites on known tiles over random fog, pixel by pixel: over
  ground never seen the sprite shows no more than 45% against the haze).
  - **Shadows** (translucent, near-black pixels: the palette's shadow and
    the colour sets' baked ones, `atmosphere::is_shadow`) are not hazed
    toward the haze's colour; their alpha is multiplied by how far the
    ground under them rises out of the haze (`atmosphere::shadow_alpha`),
    so a hazed sprite's shadow fades as the ground does and is gone over
    the haze, not left as a dark patch.
  - **Smoke, flags and fire** on a building take its building's foot as
    where they stand, so the effect is hazed as the building is, not by
    the ground under its own box (high above the foot, often over the
    haze while the building is in sight).

## The map's edge

A backdrop pass draws first, under the ground: a triangle over the whole
window, each pixel's point on the ground. On the map, the haze (the
ground covers it). Past the edge, the ground goes on as the map ends
(types clamp) at the height and in the slope's shade of the edge beside
it (`terrain::Relief`, a texture of corner heights and shades on the GPU:
each pixel is lifted to the height of the nearest edge point, twice, so
a raised edge shows no seam), in the fog's light at the nearest point of
the edge (so ground beside a never-seen edge tile is haze), faded out
over 1.6 tiles, the distance stretched by the noise so the fade is
ragged. A pixel further inside the map than the highest ground can lift
it is the haze unlifted, without reading the relief.

## Cloud shadows

Two reads of the noise, 32 and 40 tiles across, drifting toward the
world's -x (up and left on screen) at 0.06 and 0.08 tiles a second, mixed
0.55 to 0.45; the shadow rises over 0.54 to 0.68 of it, darkening by 17%
at most (`CLOUD_DEPTH`, 15% before: in a strip of four frames 40 s
apart the Greek temple's marble changed by 7.9% and a stretch of grass by
9%; now 9.2% and 10.6%, and about 38% of the window changes by 8% or
more; `cloud_shadows_are_perceptible_in_motion`), on about a quarter of
the ground. Applied to ground in sight
(scaled down to none on memories, and not on the haze). A world sprite
takes the shadow at its foot (the middle of its box's bottom edge,
unprojected), computed on the CPU once per sprite
(`atmosphere::sprite_cloud`) and handed to the GPU in the sprite's
instance data, so a building is never brighter than the grass under it.

## Grade

On the world only (the ground, the backdrop and world sprites: never a
screen-space sprite, the HUD or the minimap): saturation up to 14% more at
mid-grey (none at black or white); highlights warmed by factors up to
(1.035, 1.01, 0.955) and shadows cooled by (0.96, 1, 1.06), by factors so
black stays black and white marble is not pushed past white; a vignette
darkening the corners 6% at most. Applied per layer before blending,
which differs from grading the finished frame only at translucent edges.

## Glints

On deep water only, weighted by its share of the blend: two fine reads of
the noise (0.6 and 0.85 tiles across, drifting with the water two ways)
must both be high, and a broad one too, so the glints are sparse, small
and never line up; up to 55% white. Zoomed in past 1, the fine reads are
taken finer by the zoom level (`atmosphere::glint_scale`), so a glint
stays a point a few pixels across on screen instead of swelling into a
blob (`glints_stay_small_on_screen_zoomed_in`).

## Combat feedback and life

Colour sets from `tools/look/fx_combat.py` (a module of its own, so the
effects of `fx.py` keep their export hashes), exported by `export_all.py`,
filed under `sprites::FX_COMBAT` and drawn by number
(`Atlas::combat_fx`):

- `fx_arrow`: an arrow in flight, frame `k` toward facing `k`, its
  fletching in the owner's colour, in place of the old pixel arrow.
- `fx_stone`: the siege stone, tumbling.
- `fx_spark`: the burst where a blow lands, in place of the cross of
  squares.
- `fx_dust`: the puff of a kill, a hammer (smaller) and a building's fall
  (a ring of them, larger), in place of the squares; and **hoof dust**
  behind mounted units on the move, a puff every 0.56 s.
- `fx_splash`: the same puff over **water**, shallow or deep (chosen by
  the terrain under the puff, `feedback::puff_fx`): a white-blue column of
  spray and droplets rising and falling over a widening foam ring, 6
  frames of 70 ms like `fx_dust`. A stone that lands in the sea, a ship
  that is sunk and a dock that falls (or is hammered) throw it instead of
  the dust, which on water read as a beige cloud; a stone is one splash, a
  larger building a ring of them. Hoof dust stays dust (cavalry never
  stands on water). With no splash set loaded the dust stands in.
- `fx_birds`: a small flock crossing now and then, one flock per 48 x 48
  tiles, 40 seconds of every 128, placed from the map's seed and the
  clock; drawn only where the ground under it and under where it shows on
  screen is in sight.

Without the new art these sets are not loaded and the old art is drawn.
They are drawn with the new art whether or not the atmosphere is on.

## Not done

- No ambient-occlusion blobs: every unit, tree and resource set already
  bakes its shadow.
- No darker band or reflection under ships and docks; no butterflies or
  leaves.

## Cost

Software path (`mapview`, 1920 x 1080, whole process including loading):
the Greek town 1.19 s to 1.52 s; a fogged start 0.96 s to 1.67 s (the
haze and backdrop cover most of the window). The golden-image test went
from 14.3 s to 18.5 s (with one more scene).

Since trimmed, pixels unchanged: the ground never seen is the haze alone,
without first working out the ground it hides; and `mapview` draws the
backdrop only where the ground leaves it showing
(`raster::draw_ground_in_atmosphere`, the same picture to the byte as the
backdrop then the ground, tested). Profiled (`perf`, the fogged start at
1920 x 1080), the drawing of the ground and backdrop went from 0.86 s of
CPU to 0.34 s; the whole run (best of five, a busy machine) from about
2.0 s to 1.8 s, against 1.2 s without the atmosphere; the rest is loading
the art.

GPU: one more full-window triangle (the backdrop: 2 noise samples a pixel
inside the map, the relief's 8 loads and the full ground shader only past
the edge); on ground in sight, 2 more noise samples (the clouds), 2 + 2
more (feather, haze) only near the fog's edge, 3 more on deep water
(glints); sprites, a few dozen ALU operations for the tone, the haze and
the grade, and, only for a sprite the fog touches, 4 loads of the fog's
light and 2 noise samples a pixel (the sprites are otherwise texture-free
beyond their art). Trimmed: the land's tint (2 noise samples)
is read only where there is land in the blend, and the foam's smoothed
water reads the 3 x 3 tiles its four points share once (9 loads, not 16).
Turn the setting off on a slow machine.
