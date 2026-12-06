# The new look's UI

Phase 6 of the revamp. The world became a sunlit painted diorama; the UI
was still a chunky pixel font on flat brown boxes. This is the skin that
puts the HUD and the screens in the same world: parchment and limestone,
bronze and gold, deep ink, a lapis accent and terracotta for trouble. It is
a skin, not a redesign: the layout, every hit box, the text, the keys and
the accessibility features (UI scale, the players' symbols, the controls
overlay) are the old UI's. It is drawn with the new art on
(`Settings::new_art`, `mapview --look 1`); with it off the UI is the old
one to the pixel, which the old golden images hold.

Code: `crates/view/src/skin.rs` (palette, font, boxes, icons), the
`Painter` in `crates/view/src/hud.rs` (how the HUD and screens draw), and
`tools/look/ui_font.py` (the baked type).

## Palette

From the buildings' pigments (`tools/look/lib.py`, `PAL`), as sRGB.

| Name | Hex | From | Use |
| --- | --- | --- | --- |
| Parchment | `#F1E5C7` | plaster, warmed | panels, plates |
| Stone | `#E4CFA0` | limestone | a button at rest |
| Stone, lit | `#F7E8BE` | limestone in sun | a hovered button |
| Stone, drained | `#CCC4B4` | | a greyed button |
| Ink | `#2C1C12` | wood_dark to black | text |
| Rubric | `#802A14` | tile_dark, deepened | headings, the old gold text |
| Cream | `#FAF3E2` | linen | text on a dark chip or key cap |
| Muted | `#544A3E` | | text on a greyed button |
| Bronze, dark | `#603C1A` | bronze in shadow | every frame's outer edge |
| Bronze | `#CC8F3D` | bronze | a panel's frame, rules |
| Gold line | `#DEAC3E` | gold | the thin line inside a panel, the hover edge |
| Lapis | `#1F389E` | lapis | the accent (a cheat's notice) |
| Terracotta | `#A63C20` | terracotta, deepened | warnings |
| Terracotta wash | `#ECB296` | | a flashed resource |
| Ochre | `#ECBE5C` | yellow_ochre | gold chips: idle villagers, the F1 hint, a newly opened button's halo |
| Malachite | `#2E9654` | malachite | health |
| Red ochre | `#C43A26` | red_ochre | low health |
| Gold | `#F0B430` | gold | progress |
| Trough | `#422C1A` | wood_dark | bars' troughs, the minimap's well, key caps |

Contrast (WCAG 2, every pair the skin draws text in; the test
`every_text_pair_meets_wcag_aa` holds them at 4.5:1 or better): ink on
parchment 13.1, rubric on parchment 7.4, ink on stone 10.7, ink on lit
stone 13.4, muted on drained stone 5.0, rubric on drained stone 5.4, cream
on terracotta 5.8, ink on the terracotta wash 8.9, ink on ochre 9.4, rubric
on stone 6.1, cream on lapis 9.0, ink on gold 8.8, cream on the trough
11.8.

## Type

Two faces under the SIL Open Font License 1.1 (`assets/ui/OFL.txt`):
**Carlito Bold**, a sturdy humanist sans, for everything at the HUD's text
size, and **Caladea Bold**, a serif with some classical weight, for text at
twice that and up: the selection's name, the resource counts, headings, the
age banner and the title. All the game's text is capitals, set with a
little tracking (the serif more, for an inscription's spacing), kerned.

The faces are baked, not shipped: `tools/look/ui_font.py` renders each
with FreeType, hinted, at every cap height the UI asks for at the UI
scales the game offers (sans 7, 9, 11, 14, 18, 21, 28 px; serif 14 to 84
px, the large sizes with only the title's characters) into one grey
coverage atlas, `assets/ui/font.png`, with the metrics in
`assets/ui/font.txt` (advances, bearings, kerning pairs). When the atlas is
built the glyphs are coloured in the skin's four inks. Text is always
drawn at a bake's own pixel size, never scaled, picked by the cap height
the UI wants in device pixels (`7 × text scale × UI scale`), and every
glyph lands on a whole device pixel: crisp at 1×, 1.25×, 1.5×, 2× and up.
Advances are the face's own, fractional (the hinter's whole-pixel
advances made a 9 px cap, the bake a 1.25x UI scale takes, 9% wider than
the face is and cut labels that fit at 1x); the pen runs fractional and each
glyph lands on the nearest whole pixel. The sans's tracking is rounded down
(it would be a pixel a letter, 5% of the width, from a 10 px cap up), the
kerning is rounded.

### Size

The small text is 7 HUD px of cap height, set at `7 x text scale x UI
scale` device px. At the old default of 1x on a 2x display that is 14 device
px, 7 pt: a footnote on a 13 to 14 inch MacBook (1.6 mm of cap height at
arm's length; body text wants 2). The default HUD size is therefore 1.25
(`DEFAULT_UI_SCALE`; the sizes are 100, 125, 150 and 200 %): the small text
is a 9 px cap at 1x (18 device px on a 2x display, 2.0 mm) rather than 7
(14), the large 18 rather than 14, and nothing in the layout moves, since a
scale only multiplies what is drawn. The window's logical size is what
matters: 1280 x 720 is 1024 x 576 HUD px at 1.25, and the settings panel
(800 x 510), the controls overlay, the setup screen and the title (470 high)
all fit it; at 1.5 they fit from about 1440 x 900 up. A settings file that
has a HUD size keeps it. Considered and not chosen: a bigger bake for the
small text alone (cap 9 at 1x) puts the words 29% wider than the old font's
in boxes the old font sized, so labels would be cut; it is the same
legibility as 1.25 for more breakage.

| | cap 7 text | cap 14 text |
| --- | --- | --- |
| 1x display, HUD size 100 % (before) | 7 px | 14 px |
| 1x display, 125 % (now) | 9 px | 18 px |
| 2x display, 100 % (before) | 14 px | 28 px |
| 2x display, 125 % (now) | 18 px | 35 px |
| 2x display, 150 % | 21 px | 42 px |

Tests: `command_buttons_hold_their_words_at_every_scale` (the build and
train buttons' words fit at device scales 1, 1.25, 1.5, 2 and 2.5, in HUD
windows 1280 x 720 and 1024 x 576), and the width check in
`the_painter_measures_fits_and_sets_text_on_the_pixel_grid` at every scale.

Layout keeps measuring as it always did: a panel's size, a button's
width, a briefing's line count come from the old font's metrics
(`font::width`, `font::wrap`), so nothing that is clicked moves. What is
drawn is measured in the skin's type (`Painter::measure`, `Painter::fit`):
centring, right-aligning and cutting to fit. The skin's sans is narrower
than the old font for the HUD's words, so what fitted still fits.

## Boxes

Every box is nine pieces (four corners, four edges, a fill), rendered when
the atlas is built for each of seven device scales (1, 1.25, 1.5, 2, 2.5,
3, 4) so that their rounded corners and lines fall on whole device pixels;
a UI scale between them uses the nearest. Over a box's face lies a sheen
(light at the top, shade at the foot) for a soft bevel; a panel's
parchment has a faint fibre grain, tiled a device pixel to a pixel; a box
standing over the world casts a soft drop shadow.

- **Panel**: parchment; a dark bronze edge, bronze, parchment, then a thin
  gold line; corners rounded 6 px. The resource bar and the bottom panel
  are panels whose ends run off the window.
- **Plate**: parchment with a light inner edge, rounded 4 px: tooltips,
  notices, the hint, objectives, the narrator, the Wonder clocks, a line
  over the world (the banner's subtitle).
- **Buttons**: rest is limestone with a lit inner edge and a dark bronze
  edge; hover is lit limestone with a gold edge; greyed is drained stone
  with a pewter edge and muted text. A button newly opened by a technology
  has an ochre halo round it. (The UI has no pressed state of its own; a
  click acts at once.)
- **Chips**: terracotta with cream text for a warning (a refused reason in
  a tooltip, an error on a screen); the terracotta wash for a flashed
  resource; ochre for a newly opened button's halo. A chip in the
  resource bar would say "click me", and nothing in the bar is clicked, so
  the bar has none (see the HUD).
- **Trough**: a sunken dark bronze-brown, for bars, key caps, the minimap's
  well and the setup screen's preview.

## The HUD

- **Resource bar**: a parchment band. Each resource's own new art (the
  berry bush, a tree, the stone and gold mines, area-filtered to icon
  size) stands for its name beside its count in the serif, the worker
  count small after it; then population, idle villagers, the civilization
  and age, warnings and the F1 hint. It reflows as before when the window is
  narrow. Without the icons (no new art), the names are written. The rule
  for the bar: boxes are for what can be clicked (hover state and all), and
  nothing here can, so it is text. What wants attention (a full house, idle
  villagers, a farm without wood) is rubric after a small terracotta dot;
  the hint to press F1 is small and muted; only a resource the last click
  fell short of takes a terracotta wash while it flashes. (The old UI
  keeps its boxes.)
- **Selection panel**: the name in the serif, the facts in the sans, the
  health as a bar in a trough (malachite, red ochre under half). One
  thing selected shows its own picture (its idle frame facing the camera,
  whole, in its owner's colour, in the look the world draws it in; up to
  60 x 50 HUD px: `skin::PANEL`; see "Pictures: which look") in a
  small framed inset, a trough, at the right of the panel's left part
  under the health bar, where the old panel had nothing; the lines beside
  it are cut to keep clear of it. A building going up has a gold bar
  beside its BUILDING n% (as the site's bar over the world). A group
  (which the old panel lists as counts: N SELECTED, the villagers, the
  soldiers by kind) also has a chip per kind (and per look of it: two
  owners' Town Centers are two chips) along the foot of that part, a small
  stone button with the kind's picture (cropped as a command button's) and
  its count on a key cap set inside the chip's lower right corner. The production queue's boxes are
  stone buttons with each unit's own picture, gold rising behind the head
  as it trains; a technology keeps its letter. Nothing that is clicked
  moves, and nothing more of the world is covered.
- **Command grid**: stone buttons. A build or train button at least 80
  HUD px wide shows the building's or unit's own idle frame, in the
  player's colour and the player's look of it (their architecture and age,
  so the buttons change when they age up), at the left at the button's full height (26 of 30 HUD
  px, up to 36 wide), the label and cost beside it,
  which move over only as far as the picture is wide (if the words would
  not fit beside the large picture, a smaller one, 22 px tall and 26
  wide, is used). A unit's picture is its head and shoulders, not its
  whole narrow figure (`skin::crop_box`: from the top of its head, the
  first row near its anchor wider than a spear's shaft, down about 56% of
  its height, 60% for a rider, as wide as the picture's shape, over the
  figure); a building, a ship or an engine of war is shown whole. The key on a
  small dark key cap at the bottom right, the key the player bound it to.
  Narrower buttons keep the label alone. Stop, stances, formations and
  technologies keep their words.
- **Tooltip**: a plate with a shadow; the first line in rubric; a greyed
  button's reason on a terracotta chip.
- **Notifications**: plates, each marked with a small chip of its kind:
  terracotta an attack, pewter a loss, ochre research and ages, lapis a
  cheat.
- **The minimap** sits in a trough set into the bottom panel. The trough
  stops at the panel's top edge, so the diamond's top point stands above
  the panel over the world as it always did: a frame round the whole
  diamond would have covered two corners of world the old HUD left open.
  Ground never seen is the world's haze (ink blue, `minimap::UNSEEN_HAZE`)
  rather than black, and the map's edge is a thin bronze line
  (`minimap::EDGE`, the edge tiles), so the diamond reads against the dark
  well and its top point against the haze over the world
  (`Minimap::render_marked_in`). The camera's
  view is a box on it (below).
  (Measured: over the same frame, no pixel the old HUD left showing is
  covered by the skin's; only the soft shadows darken the world's edge by
  a few steps.)
  **The view box**: the ground the window shows, a thin cream line with an
  ink edge on each side (one device pixel of line, one or two of edge, on
  the device's grid) over land, water and haze alike. The window's four
  corners go through the world's ground plane to the map and from the map
  onto the diamond (`minimap::view_box`); on a square map the iso projection
  makes that an upright rectangle (the diamond is the map in the same 2:1
  projection), on any other a staircase of pixels. Each side is cut to the
  map (`minimap::view_box`'s clip, in map fractions), so a view that reaches
  past the map's edge, as the camera at a corner or zoomed out does, stays
  inside the diamond. It follows the camera every frame (the minimap's
  picture is refreshed twice a second; the box is not part of it), is
  smaller as the camera zooms in, and is in the new skin alone: the old
  UI's goldens have none. The minimap is a texture the renderers draw after
  every UI sprite, so the box is a second list of sprites drawn after it
  (`Scene::over`, `Hud::over`: the rasteriser and the GPU draw them as they
  draw the rest, flat fills only). Clicking or dragging on the minimap moves
  the camera there, as before (`app::input::jump_to_minimap`, the scrub
  while the button is down).
  Tests: `the_view_box_corners_are_the_cameras_view_corners`,
  `the_view_box_shrinks_as_the_camera_zooms_in`,
  `the_view_box_stays_on_the_minimap`, `the_skins_minimap_wears_the_cameras_view_box`.
- **Health bars over the world**: small troughs with the bar inside, set
  in a cream ring with a dark edge: a low health bar is red and so are
  the roofs it stands over, and a plain dark trough was lost on them.
  Construction bars are gold in the same frame; the selection panel's bar
  stands on parchment and needs no ring.
- **Banner**: a panel with the serif title in rubric; its subtitle stands
  on a plate so it reads over the world.
- **Overlays** (controls, performance, objectives, the narrator, the cheat
  line): panels and plates. The controls overlay's panel is as wide as its
  columns need (at least 660 HUD px; the Town Center's line was cut in the
  old face's columns), its key column as wide as its longest key; a lone
  period or comma is written PERIOD or COMMA.

## The screens

The title, setup, load, settings (both pages), campaigns, briefing, pause,
results and the scenario editor's strips all use the same panel, buttons,
warnings and type; the setup, load and replays, settings and the scenario editor's front
door stand over the same live diorama as the title and the campaigns, dimmed
by a warm dark wash (`skin::DIM`) and darkened towards the window's edge in
ten nested bands (`skin::VIGNETTE`), so the panel is the bright thing and
the screen is still in the game's world (`Sheet::backdrop_dim`; the app
shows the diorama behind them with the new art on, mapview with `--look 1`;
the layout does not depend on it, and without the diorama the backdrop is a
flat dark warm field). The key values on the settings screen are key caps
(a trough with cream text), the period, comma, equals, minus, slash and
semicolon with their names beside the sign. The title screen's panel keeps the old one's width (sized by the
old font), and the title is the serif at 3.75 times the text size, a step
under the old title's four, so that its wider capitals keep a margin
inside it. The step buttons' minus and plus (setup, settings) are drawn as
bars centred in the button rather than set in the type, whose hyphen sits
at the middle of the lower case, low in a 16 px button. The setup
screen's map preview lies in a trough. One fix that is the skin's alone:
the setup screen's rows run one row past the height the panel allows for
them (`3 + opponents + 2` rows are counted, `4 + opponents + 2` drawn), so
the civilization's lines sat on the seed row; with the skin they are set
clear of it. Nothing that is clicked moves; the old UI keeps the overlap,
as its golden image does.

## Icons

An icon is the new art itself (stone and gold, below, the exception): the frame the
world shows, area-filtered down when the atlas is built, once for each of
the first four device scales (1, 1.25, 1.5, 2; larger scales use the 2×
one) so it is never resampled again on the way to the screen.

- A **resource** is its node: the berry bush for food, a tree for wood;
  stone and gold are drawn instead (`skin::drawn_icon`): the mines' own
  art is a pale cloud and a dark rock at icon size. Stone is three cut
  blocks, gold a heap of ingots, each a prism seen from above (a top and two
  sides, an edge round every face) supersampled 6 x 6 a device pixel at each
  icon scale. Shown in the resource bar in place of the
  word, only when all four exist (with the new art off, or a set
  missing, the words are written as before).
- A **unit or building** is its idle frame, facing the viewer, in the
  owner's colour: on a build or train button at least 80 HUD px wide (a
  unit's head and shoulders), in a production queue's box, in the
  selection panel's inset and on a group's chips.
  Which look of it: see below.
- What has no picture keeps its word: stop, the stances and formations,
  technologies and ages (a queued technology keeps its letter), toggles
  such as reseeding and unloading. A picture is used only where the thing
  is a thing in the world; an invented pictogram for "aggressive" or
  "tool age" would be one more thing to learn.
- The key a button answers to is always written, on a small dark key cap
  at the button's bottom right, so the grid can be learnt from the screen.

## Pictures: which look

A kind has one picture per look the world can draw it in, not one: a house
is Egyptian mudbrick for an Egyptian in the Stone Age and the Egyptian
late look in the Bronze, and the HUD shows what the world shows
(`docs/look/buildings.md`, "Which look"). `Atlas::hud_look(kind, age, arch,
state)` answers with the same `Atlas::variant` the scene asks, so the two
cannot disagree, and returns a `skin::Look { slot, state }`:

- **Who it is for.** The selection panel's portrait and a group's chips are
  for the selected entity's *owner*: their architecture
  (`scene::look_of`) and the age they are in now, so an enemy's building
  selected shows the enemy's look. The build and train buttons and the
  queue's boxes are the *local player's*: `Painter::owner_look`, set from
  the player each frame, so the buttons change on the age-up. A button for
  what cannot be built yet (greyed) shows `variant`'s answer for the age
  now: the look it would have if built at once, else the first look the
  kind has. Units have one look (`variant` returns the kind).
- **A site** shows its construction stage's own frame (the same stage the
  world draws: `scene::site_stage`) in the selection panel, not the
  finished building. A look without stage frames shows the building. Rubble
  has no picture: a falling building cannot be selected.
- **How it is filed.** Under `PORTRAIT_ID + kind` as before, at a
  facing of `bucket | state << 2` (state 0 standing, 1 to 3 a site's
  stages) and an index of `picture | slot << 2` (picture 0 the queue's, `BIG`,
  `PANEL`, `SMALL_CROP`; slot `architecture * 5 + age code`, the age code
  0 to 3 for an age's set and 4 for `sprites::EARLY`; `sprites::hud_slot`
  reads it off a set's id). Slot 0, state 0 is what it always was: the first
  architecture's kind itself.
- **How it is baked.** `push_skin` picks, among the colour frames it is
  given, one `skin::Source` for every (kind, look, state) something can
  draw (`chosen_sources`; "Pictures: size" says which), and
  `skin::pictures` makes their pictures at the one icon scale in use,
  area-filtered as before, a source at a time on every core
  (`sheets::par_map`). With per-match loading the colour frames are the
  match's architectures' (`Loadout`), so those are the looks baked; a set
  loaded later (`App::ensure_world_art`, the editor's everything, a tier
  of an architecture's buildings: `docs/look/buildings.md`, "Only the
  tiers in use") is in the atlas after the rebuild that loads it, and its
  pictures with it. While a tier is not loaded, `variant` answers with the
  architecture's look in the tier that is, and so does `hud_look`: the
  HUD shows what the world draws, and its pictures are there.
- **Why baked, not drawn scaled.** The sprite path would scale a frame at
  draw time, but a 250 px building down to 30 px by a nearest or bilinear
  sample, the two renderers' picking different texels, shimmers and differs
  between them (see "How it reaches the screen"); the area filter at bake
  time is what keeps the pictures crisp and identical.
- **Memory.** See "Pictures: size" below.
- Tests: `the_huds_pictures_wear_the_look_the_world_draws` (an Egyptian in
  the Stone Age: the House button and the Town Center's portrait are the
  Egyptian early sets, the Greek enemy's Town Center the Greek early one;
  after the Bronze Age the late ones), `a_sites_portrait_is_its_stage`,
  `a_looks_hud_slot_is_its_architecture_and_age`.

## Pictures: size

A picture is drawn at the one device size its UI scale (`Painter::s`, the
setting times the display's density) is nearest to: `skin::Pictures::
bucket_for`, the skin's nearest bucket (1, 1.25, 1.5, 2, 2.5, 3, 4) no
larger than 2x, the icon buckets. The big button picture, the small one
(a narrow button, the chips), the portrait, the queue's and the resource
icons all take that one bucket, and a window draws at one scale at a time,
so the atlas holds the pictures **at that bucket alone**. They were baked at
all four icon buckets, which was three quarters of their memory, and for
every look a kind can wear, whoever might see it.

- **Which pictures.** `chosen_sources` asks, for each kind, which look an
  owner of each architecture in each age draws it in (`pick_variant`, as
  `Atlas::hud_look` asks), and wants:
  - the selection panel's portrait and the chips' small picture of every
    look an owner of any architecture the atlas holds can wear (an enemy's
    building or group is shown in the enemy's look); the portrait only for
    a resource;
  - the big and small button pictures of the *local player's* looks (the
    architectures of `SkinSpec::buttons`) for what can be built or trained,
    and the queue's picture for the units that are trained: not the enemy's
    looks, which no button shows;
  - a building's three construction stages' portraits (the panel's only:
    stages are on no button, chip or queue) in the looks above, for a kind
    that is built; no stage for a unit, and none beyond the looks that
    have the frames;
  - a look with no art of its own is the kind's first, as `hud_look` falls
    back, and takes the same pictures.
- **Whose buttons.** The app's `skin_spec`: the local player's
  architecture in a match (`ME`), every architecture in a replay (its viewer
  can be any side) and in the editor (a side's civilisation is a click
  away).
- **Changing the scale.** The HUD size in the settings and a window moved to
  a display of another density change the device scale; so does the next
  match with another civilisation for the local player. Each frame the app
  (`App::ensure_pictures`) compares the atlas's `Atlas::skin_spec` with
  the one it wants and, if they differ, calls `Atlas::rebake_pictures`: the
  frames the pictures are made from are read back from the colour pages
  (they are the same ones the build chose from), the new pictures made, and
  the old ones taken out. The pictures are the *last* frames in the table
  and are laid after every other frame (`pack_colour`), whose places the
  packer does not change, so a rebake only rewrites the pictures' part of
  the pages (growing or shortening a single page; if they would need another
  page, the pages are laid afresh and the scenery made again:
  `Rebaked::Moved`), and the app puts the atlas on the GPU again. It takes
  tens of milliseconds, not the load's seconds, and no sheet is read.
- **A missing size is never silent.** `Atlas::picture` is how the painter
  and the HUD's layout look a picture up: the size asked for, else the one
  that is baked (drawn a little too big or small for a frame, until the next
  frame's `ensure_pictures`), counted in `Atlas::picture_misses`. A kind
  with no picture at all is not a miss. `mapview` bakes for `--dpi` and
  `--ui-scale`; tests that draw at several scales from one atlas ask for
  `SkinSpec::EVERYTHING`.
- **Memory.** The skin's pictures were about 4 to 7 MB of colour page (one
  look a kind), then 16 MB for the first architecture alone, 28 MB for a
  match of two (Greeks against Egyptians) and 52 MB for all four, with the
  looks and their stages baked at four sizes for everyone. Now, at the
  default size (1.25x): 2.8 MB for the first architecture alone, 2.9 MB for
  the title, 4.9 MB for two architectures, 9 MB for all four (the editor);
  `cargo test --release -p view --test atlas_memory -- --ignored --nocapture`
  prints them, and `the_huds_pictures_stay_small` holds two architectures
  under 8 MB. At the 2x bucket (a 200 % HUD, or 125 % on a 2x display:
  the pictures' area goes with the scale squared) they are about two and a
  half times as much: 7 MB for the first architecture, 12 MB for two, and
  three fifths of that the stages' portraits (`ATLAS_SCALE=2`,
  `ATLAS_BREAKDOWN=1` print it). The rest of the skin (the type at every
  size, the boxes' pieces at every bucket, about 5 MB) is baked for every
  scale as it was. Loading is about a quarter of a second faster for two
  architectures (the packer has a fifth of the pictures to lay); baking
  again for another scale takes about 100 to 150 ms for one or two
  architectures, about a second for all four in two pages (laid afresh).
- Tests: `pictures_are_baked_for_the_scale_in_use_and_what_is_drawn`,
  `every_picture_the_hud_can_ask_for_is_baked` (every kind, architecture,
  age and stage, at two scales: found, no miss),
  `a_picture_at_another_size_falls_back_to_the_baked_one_and_is_counted`,
  `rebaking_for_another_scale_gives_the_pictures_a_fresh_atlas_has` (the
  same pictures as a fresh atlas for that scale, in place and with the pages
  laid afresh; no other frame disturbed), `the_hud_finds_its_pictures_at_the_scale_in_use`
  (HUDs of selections of both sides in two ages), and the app's
  `the_huds_pictures_are_baked_again_when_the_scale_changes`.

## Left in the old skin

On purpose: the world's own feedback and the accessibility marks are not
UI chrome, and they stay as they were.

- The players' symbols (`GD-A11Y-03`): their pixel shapes are what is
  tested to be tellable apart, so they are drawn as before, beside the
  skin's type.
- The attack chevrons at the window's edge: palette black and red, which
  read over any ground.
- The minimap's picture and its marks (its well, the haze's colour for
  ground never seen and the edge's line are the skin's), and
  everything drawn in the world: selection rings, rally flags, the
  building ghost, the box drag.
- With the new art off, all of it: the old UI to the pixel.

## How it reaches the screen

Everything the skin draws is a frame on the atlas's colour pages, added
when the atlas is built with the skin (`Atlas::with_sheets_skinned`; the
game passes `Settings::new_art`): the glyphs in each ink, the boxes'
pieces and shadows at each scale, its flat colours, the sheen and grain,
and the icons and portraits made from the colour sets already loaded
(each look of each kind: "Pictures: which look"). The
GPU renderer and the software rasteriser draw them as they draw any colour
frame (straight alpha, sampled texel for texel), so neither needed a
change. The painter places every one of the skin's sprites, flat fills and
rules included, with its edges on whole device pixels, stored in HUD
pixels so the UI's scale on the way out lands them back on the grid: a
one-pixel rule under a UI scale of 1.5 is the same width wherever it
falls, and the GPU (which fills a pixel whose centre an edge passes) and
the rasteriser (which rounds) fill the same pixels. Nothing the skin
draws is resampled except the sheen over a box taller than 96 device px:
the sheen is baked once for each height up to that and laid texel for
pixel, since the two renderers would pick a minified gradient's texels
differently (the GPU at a pixel's centre, the rasteriser at its corner).
The headless test `the_skinned_hud_draws_as_the_rasteriser_draws_it`
(`crates/render/tests/headless.rs`) holds it: a skinned HUD with a
tooltip, a notice, the hint and a flashed resource at a UI scale of 1.5
over a bright ground, drawn by both, no pixel more than three steps
apart (a step of blend rounding for each layer: shadow, face, sheen,
grain).
A box is about a dozen sprites, a line of text a sprite a glyph; the HUD
stays a few hundred sprites a frame. The skin adds a few megabytes to the
colour pages (most of it the type at the larger scales).

Pictures: the golden images `look-hud`, `look-title-screen` and
`look-setup-screen` under `tools/mapview/tests/golden-images`; and
`mapview --look 1 --hud 1 --select 6 --notices 1`, `--screen
title|setup|settings|load|campaigns|briefing|pause|results|editor`
(with `--look 1` the setup, load and settings are over the diorama), and
`--scenario burning --select-kind town_center` for a damaged building's
bar.
