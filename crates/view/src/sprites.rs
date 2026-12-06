//! The sprite atlas, and the procedural placeholder art that fills it until
//! real sprites exist.
//!
//! Placeholders are deliberately built through the *real* pipeline: palette
//! indices, per-frame anchors, five authored facings mirrored to eight. When
//! drawn art arrives it replaces the canvases; nothing downstream changes.

use sim::entity::KindId;
use sim::kinds;
use std::collections::HashMap;

use crate::font;
use crate::iso;
use crate::palette::*;

/// Reserved kind ids for UI frames. Real kinds stay below these.
pub const UI_SOLID: KindId = 59_000;
/// Selection ring for a footprint of `n` tiles: `UI_RING + n` (0 = unit).
pub const UI_RING: KindId = 58_000;
/// Placement footprint, valid: `UI_FOOT_OK + footprint`.
pub const UI_FOOT_OK: KindId = 58_100;
/// Placement footprint, blocked: `UI_FOOT_BAD + footprint`.
pub const UI_FOOT_BAD: KindId = 58_200;
/// Construction site: `UI_SITE + footprint`.
pub const UI_SITE: KindId = 58_300;
/// The age-up glow, a gold footprint, at this id plus the footprint.
pub const UI_FOOT_GLOW: KindId = 58_400;
/// An arrow in flight.
pub const UI_ARROW: KindId = 58_500;
/// Rubble where a building stood, by footprint (1..=3).
pub const UI_RUBBLE: KindId = 58_600;
/// A siege engine's stone in flight.
pub const UI_STONE: KindId = 58_700;
/// A player's symbol (`crate::symbols`): `UI_SYMBOL + owner`.
pub const UI_SYMBOL: KindId = 58_800;
/// Light glyphs: `UI_GLYPH + index into font::CHARS`.
pub const UI_GLYPH: KindId = 60_000;
/// Dark glyphs: `UI_GLYPH_DARK + index into font::CHARS`.
pub const UI_GLYPH_DARK: KindId = 61_000;
/// Gold glyphs, for the age banner, at this id plus the character index.
pub const UI_GLYPH_GOLD: KindId = 62_000;
/// Scenery (`crate::scenery`, `docs/look/ground.md`): the set
/// `decor_<kind>_<n>` is filed under `DECOR + kind * 100 + n`, `kind` the
/// index of its name in [`DECOR_KINDS`]. Pictures only: no simulation kind
/// is ever one of these.
pub const DECOR: KindId = 63_000;
/// The kinds of scenery, by the middle of their sets' names.
pub const DECOR_KINDS: [&str; 5] = ["flowers", "tuft", "rock", "bush", "reeds"];
/// The forest tree's other looks (`docs/look/colour-sets.md`, "Trees"):
/// the set `tree_<n>` (`n` 1 to 99) is filed under `TREE_LOOK + n`; the
/// set `tree` is the kind itself. Which one a tree wears is
/// [`Atlas::tree_look`].
pub const TREE_LOOK: KindId = 63_500;
/// The effects drawn at a building's attachment points
/// (`docs/look/buildings.md`, "Smoke, flags and fire"): the set
/// `FX_SETS[i]` is filed under `FX + i`. Pictures only, as the scenery is.
pub const FX: KindId = 63_700;
/// The effects' sets, by [`Effect`].
pub const FX_SETS: [&str; 5] = [
    "fx_smoke",
    "fx_smoke_dark",
    "fx_fire_small",
    "fx_fire_large",
    "fx_flag",
];

/// The new look's combat feedback and small life
/// (`docs/look/atmosphere.md`, `tools/look/fx_combat.py`): the set
/// `FX_COMBAT_SETS[i]` is filed under `FX_COMBAT + i`. Pictures only.
pub const FX_COMBAT: KindId = 63_720;
/// The combat effects' sets, by [`CombatFx`].
pub const FX_COMBAT_SETS: [&str; 6] = [
    "fx_arrow",
    "fx_stone",
    "fx_spark",
    "fx_dust",
    "fx_birds",
    "fx_splash",
];

/// A combat effect or a touch of life, drawn from its colour set's frames
/// by number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CombatFx {
    /// An arrow in flight: frame `k` flies toward facing `k`.
    Arrow = 0,
    /// A stone in flight, tumbling.
    Stone = 1,
    /// Where a blow lands.
    Spark = 2,
    /// A puff of dust.
    Dust = 3,
    /// A few birds far above.
    Birds = 4,
    /// A splash on water: what a stone or a fall throws up there in place
    /// of the dust.
    Splash = 5,
}

/// An effect drawn at an attachment point: a looping colour set of its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Effect {
    /// Pale hearth smoke.
    Smoke = 0,
    /// Sooty forge smoke.
    SmokeDark = 1,
    /// A few flames.
    FireSmall = 2,
    /// A blaze.
    FireLarge = 3,
    /// The owner's flag waving from a pole's top.
    Flag = 4,
}

/// One of a building look's attachment points: what, and where in 1x
/// pixels from the look's anchor (its ground point).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Attachment {
    /// What happens there.
    pub kind: crate::sheets::AttachKind,
    /// Right of the ground point, 1x px.
    pub dx: f32,
    /// Below the ground point, 1x px (negative: above it).
    pub dy: f32,
}

/// How far a tree with variants is moved off its tile's centre, tiles at
/// most along each axis, so the rows of a forest do not line up.
pub const TREE_JITTER: f32 = 0.16;
/// A kind's looks for an age or an architecture live above this:
/// `AGE_VARIANT_BASE + (architecture * 4 + age) * 500 + kind`, below the
/// UI's ids. See [`Atlas::variant`].
pub const AGE_VARIANT_BASE: KindId = 50_000;
/// A kind's early looks (a set named `<kind>[_<arch>]_early`, see
/// [`EARLY`]) live above this: `EARLY_LOOK_BASE + architecture * 500 +
/// kind`, below [`AGE_VARIANT_BASE`].
pub const EARLY_LOOK_BASE: KindId = 48_000;
/// The age code [`set_target`] gives an early look: a set named
/// `<kind>[_<arch>]_early` draws the kind before the Bronze Age (the Stone
/// and Tool Ages), and the set named without an age from the Bronze Age
/// on (`docs/look/buildings.md`, "Which look"). Not an age index: the
/// ages are 0 to 3.
pub const EARLY: u8 = 4;
/// The first age (by [`sim::Age::index`]) an early look no longer draws:
/// the Bronze Age.
pub const EARLY_UNTIL: u8 = 2;

/// The colour text is drawn in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    /// On dark panels.
    White,
    /// On light buttons.
    Black,
    /// The age banner.
    Gold,
}

/// Palette indices that get a solid fill frame, for panels and bars.
pub const SOLIDS: &[u8] = &[
    BLACK,
    WHITE,
    SHADOW,
    BROWN_DARK,
    BROWN,
    TAN,
    SAND,
    GREEN_DARK,
    GREEN,
    GREEN_LIGHT,
    GREY_DARK,
    GREY,
    GREY_LIGHT,
    GOLD_DARK,
    GOLD,
    GOLD_LIGHT,
    RED,
    RED_DARK,
    P_BASE,
    P_LIGHT,
    P_DARK,
];

/// Animations a kind may have. Military placeholders include a brief strike
/// and all mobile placeholders have corpses; rendered sets supply their own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Anim {
    /// Standing.
    Idle = 0,
    /// Walking.
    Walk = 1,
    /// Working or attacking (the art's `attack`).
    Work = 2,
    /// Dying.
    Death = 3,
    /// Lying dead.
    Decay = 4,
    /// A building rising: one frame per stage (`docs/03` §6.2).
    Construction = 5,
    /// What a fallen building leaves.
    Rubble = 6,
    /// A wall's arm toward a neighbour, one frame per direction
    /// ([`crate::walls::WALL_DIRECTIONS`]).
    Arm = 7,
    /// A gate shut, one frame per orientation.
    Shut = 8,
    /// A gate open, one frame per orientation.
    Open = 9,
    /// A villager felling a tree.
    Chop = 10,
    /// A villager working a vein.
    Mine = 11,
    /// A villager picking a bush or butchering a carcass.
    Forage = 12,
    /// A villager tending a farm.
    Farm = 13,
    /// A villager building or repairing.
    Build = 14,
    /// A villager walking a load of food home.
    CarryFood = 15,
    /// A villager walking a load of wood home.
    CarryWood = 16,
    /// A villager walking a load of stone home.
    CarryStone = 17,
    /// A villager walking a load of gold home.
    CarryGold = 18,
}

impl Anim {
    /// The art pipeline's name for this animation.
    pub fn from_name(name: &str) -> Option<Anim> {
        match name {
            "idle" => Some(Anim::Idle),
            "walk" => Some(Anim::Walk),
            "attack" => Some(Anim::Work),
            "death" => Some(Anim::Death),
            "decay" => Some(Anim::Decay),
            "construction" => Some(Anim::Construction),
            "rubble" => Some(Anim::Rubble),
            "arm" => Some(Anim::Arm),
            "shut" => Some(Anim::Shut),
            "open" => Some(Anim::Open),
            "chop" => Some(Anim::Chop),
            "mine" => Some(Anim::Mine),
            "forage" => Some(Anim::Forage),
            "farm" => Some(Anim::Farm),
            "build" => Some(Anim::Build),
            "carry_food" => Some(Anim::CarryFood),
            "carry_wood" => Some(Anim::CarryWood),
            "carry_stone" => Some(Anim::CarryStone),
            "carry_gold" => Some(Anim::CarryGold),
            _ => None,
        }
    }
}

/// Timing of one kind's animation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AnimInfo {
    /// Frame count.
    pub frames: u32,
    /// Milliseconds per frame.
    pub frame_ms: u32,
    /// Whether it repeats.
    pub loops: bool,
}

/// One image in the atlas.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Frame {
    /// Which kind.
    pub kind: KindId,
    /// Authored facing (`facing8` index); 0 for static things.
    pub facing: u8,
    /// Which animation.
    pub anim: Anim,
    /// Frame index within the animation.
    pub index: u8,
    /// Authored pixels per 1× pixel. A frame drawn at 1× is `w / scale` wide.
    pub scale: u8,
    /// Which page of the atlas: an indexed page, or with [`COLOUR_PAGE`]
    /// set a colour page, its number in the low bits.
    pub page: u8,
    /// Atlas rectangle.
    pub x: u16,
    /// Atlas rectangle.
    pub y: u16,
    /// Atlas rectangle.
    pub w: u16,
    /// Atlas rectangle.
    pub h: u16,
    /// Pixel of the frame that sits on the entity's ground point.
    pub anchor_x: i16,
    /// Pixel of the frame that sits on the entity's ground point.
    pub anchor_y: i16,
}

impl Frame {
    /// Draw width at 1× zoom.
    pub fn draw_w(&self) -> f32 {
        self.w as f32 / self.scale.max(1) as f32
    }

    /// Draw height at 1× zoom.
    pub fn draw_h(&self) -> f32 {
        self.h as f32 / self.scale.max(1) as f32
    }

    /// Anchor in 1× pixels.
    pub fn draw_anchor(&self) -> (f32, f32) {
        let sc = self.scale.max(1) as f32;
        (self.anchor_x as f32 / sc, self.anchor_y as f32 / sc)
    }
}

/// Facings that are authored; the other three are mirrors.
pub const AUTHORED: [u8; 5] = [1, 2, 3, 4, 5];

/// Which authored facing draws `facing8`, and whether to mirror it.
pub const fn source_facing(facing8: u8) -> (u8, bool) {
    match facing8 & 7 {
        0 => (2, true),
        7 => (3, true),
        6 => (4, true),
        f => (f, false),
    }
}

/// The bit of [`Frame::page`] (and `SpriteInstance::page`) that marks a
/// colour page (`docs/look/colour-sets.md`); the page number is in the
/// bits below it.
pub const COLOUR_PAGE: u8 = 0x80;

/// A texture atlas plus its frame table: indexed pages, and colour pages
/// beside them for the colour sets, which are sized by their own frames.
pub struct Atlas {
    /// Texture width.
    pub width: u32,
    /// Height of each page.
    pub height: u32,
    /// Indexed pages: layers of a texture array, each `width` × `height`.
    pub pages: u32,
    /// Palette indices, row-major, page after page.
    pub indices: Vec<u8>,
    /// Width of each colour page; 0 without colour sets.
    pub colour_width: u32,
    /// Height of each colour page; 0 without colour sets.
    pub colour_height: u32,
    /// Colour pages: layers of a second pair of texture arrays, each
    /// `colour_width` × `colour_height`; none without colour sets.
    pub colour_pages: u32,
    /// The colour pages' pixels, RGBA8 with straight alpha, row-major,
    /// page after page.
    pub colour: Vec<u8>,
    /// The colour pages' player-colour mask, a byte a pixel, laid out as
    /// [`Atlas::colour`] is.
    pub mask: Vec<u8>,
    frames: Vec<Frame>,
    lookup: HashMap<(KindId, u8, Anim, u8), usize>,
    /// A wall's, a gate's or an arm's colour frame to its shadow on the
    /// ground, drawn apart from it ([`Atlas::shadow_of`]).
    shadows: HashMap<(KindId, u8, Anim, u8), usize>,
    anims: HashMap<(KindId, Anim), AnimInfo>,
    /// `(kind, age index, architecture index)` to the id its frames in that
    /// look are filed under.
    variants: HashMap<(KindId, u8, u8), KindId>,
    /// A kind with colour sets but none for the first architecture's first
    /// age, to the id of the colour set that draws it instead.
    stand_ins: HashMap<KindId, KindId>,
    /// Names of the rendered sets that replaced placeholders.
    pub loaded_sets: Vec<String>,
    /// The tree's looks, [`kinds::TREE`] first then each `tree_<n>` set's
    /// id: one entry when there are no others.
    trees: Vec<KindId>,
    /// A building look's attachment points, by the id it is filed under:
    /// only colour sets have any.
    attach: HashMap<KindId, Vec<Attachment>>,
    /// The looks whose decay the view draws from the death's last frame
    /// ([`Atlas::decay_look`]), by the id they are filed under.
    synth_decay: std::collections::HashSet<KindId>,
    /// What the UI skin's pictures were baked for; `None` without the skin.
    skin: Option<SkinSpec>,
    /// Where the colour frames start in the frame table, and where the
    /// HUD's pictures do among them (the last ones, so that they are
    /// replaced without moving anything else: [`Atlas::rebake_pictures`]).
    colour_start: usize,
    picture_start: usize,
    /// How many times a picture was asked for at a size that was not baked
    /// and another was drawn instead ([`Atlas::picture`]).
    picture_misses: std::sync::atomic::AtomicU32,
}

/// What the HUD's pictures are baked for (`docs/look/ui.md`, "Pictures:
/// size"): the device scale they are drawn at and whose command buttons
/// they serve.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SkinSpec {
    /// The sizes baked.
    pub pictures: crate::skin::Pictures,
    /// The architectures whose owner's command buttons and queue are drawn
    /// (the local player's; a replay's viewer may be any side). Portraits
    /// and chips are baked for every architecture the atlas holds.
    pub buttons: Architectures,
}

impl SkinSpec {
    /// Every size and every architecture's buttons: for tests and tools
    /// drawing at several scales from one atlas.
    pub const EVERYTHING: SkinSpec = SkinSpec {
        pictures: crate::skin::Pictures::Every,
        buttons: Architectures::ALL,
    };

    /// For a window drawing `device_scale` device px to a HUD px, with the
    /// local player in an architecture of `buttons`.
    pub fn at_scale(device_scale: f32, buttons: Architectures) -> SkinSpec {
        SkinSpec {
            pictures: crate::skin::Pictures::at_scale(device_scale),
            buttons,
        }
    }
}

/// What [`Atlas::rebake_pictures`] did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rebaked {
    /// The pictures were already as asked.
    Unchanged,
    /// Only the pictures changed; every other frame is where it was (the
    /// scenery's sprites stay good), but the pages are to be uploaded again.
    InPlace,
    /// The pages were laid out afresh: upload them and make anything that
    /// points into them again.
    Moved,
}

/// How a corpse whose set has no decay frames is drawn at a moment of its
/// decay ([`Atlas::decay_look`]): as the exporter drew those frames, the
/// death's last frame faded and a little sunk.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DecayLook {
    /// Of [`DECAY_FADE_STEPS`]: how far faded (0, not at all).
    pub fade: u8,
    /// How far sunk into the ground, in 1x pixels.
    pub sink: f32,
}

/// The corpse's opacity on the decay's last frame (`tools/look/unitexport.py`,
/// `DECAY_FADE`).
pub const DECAY_FADE: f32 = 0.55;

/// Fading is carried in steps of 1/20 of opacity ([`DecayLook::fade`],
/// `SpriteInstance::fade`): 0.55 is nine of them.
pub const DECAY_FADE_STEPS: u8 = 20;

/// How far the corpse has sunk by the decay's last frame, in 1x pixels:
/// the exporter's 0.05 of a unit (`tools/look/anim.py`, `decay`), which
/// matches its frames best at two pixels (measured on the hoplite:
/// `the_synthesised_decay_looks_as_the_exported_frames_did`).
pub const DECAY_SINK: f32 = 2.0;

impl Atlas {
    /// Finds the idle frame for a kind at a facing, and whether to mirror it.
    /// Static kinds ignore the facing.
    pub fn frame(&self, kind: KindId, facing8: u8) -> Option<(&Frame, bool)> {
        self.frame_at(kind, facing8, Anim::Idle, 0)
    }

    /// The frame of `anim` to show at `time_ms` into it, falling back to idle
    /// and then to whatever single frame the kind has.
    pub fn frame_at(
        &self,
        kind: KindId,
        facing8: u8,
        anim: Anim,
        time_ms: u32,
    ) -> Option<(&Frame, bool)> {
        let index = |a: Anim| -> u8 {
            match self.anims.get(&(kind, a)) {
                Some(info) if info.frames > 0 && info.frame_ms > 0 => {
                    let f = time_ms / info.frame_ms;
                    if info.loops {
                        (f % info.frames) as u8
                    } else {
                        f.min(info.frames - 1) as u8
                    }
                }
                _ => 0,
            }
        };
        if anim == Anim::Decay && self.synth_decay.contains(&kind) {
            // No decay frames: the death's last (it does not loop), the
            // whole decay long.
            return self.frame_at(kind, facing8, Anim::Death, u32::MAX);
        }
        for a in [anim, Anim::Idle] {
            let idx = index(a);
            if let Some(&i) = self.lookup.get(&(kind, 0, a, idx)) {
                return Some((&self.frames[i], false));
            }
            let (f, flip) = source_facing(facing8);
            if let Some(&i) = self.lookup.get(&(kind, f, a, idx)) {
                return Some((&self.frames[i], flip));
            }
        }
        None
    }

    /// The id to look a kind up under for an owner in age `age` (by
    /// [`sim::Age::index`]): the variant drawn for the latest age up to
    /// `age` that has one, else the kind itself. A rendered set is drawn
    /// anew only for the ages that change it (`house_tool`, `temple_iron`;
    /// see [`set_target`]), so a temple keeps its own look in the Bronze Age
    /// and a slinger in every age.
    ///
    /// With the new art on, a kind with any colour set has only colour
    /// sets here ([`Atlas::with_sheets`]), so this picks the colour set for
    /// the architecture, else the first architecture's, in every age; a
    /// colour set named for an age (`temple_iron`) wins from that age on,
    /// as an indexed one does. A kind whose colour sets lack the first
    /// architecture's first age falls back to its first colour set.
    ///
    /// Before the Bronze Age an architecture's early look
    /// (`house_egyptian_early`, [`EARLY`]) stands in for its set named
    /// without an age, so a Stone Age town is humble and grows up with its
    /// owner; a set named for the Tool Age would still win in that age.
    pub fn variant(&self, kind: KindId, age: u8, arch: u8) -> KindId {
        pick_variant(&self.variants, &self.stand_ins, kind, age, arch)
    }

    /// The look a tree on tile `(x, y)` wears: one of [`Atlas`]'s tree
    /// sets, picked by a hash of the tile, so the same tree is the same
    /// every frame and every run and a forest is a mix. The kind itself
    /// when there are no other looks (the new art off).
    pub fn tree_look(&self, x: i32, y: i32) -> KindId {
        if self.trees.len() <= 1 {
            return kinds::TREE;
        }
        // The last look (the olive, a different green) is a third as common
        // as each of the others, so it dots a forest rather than patching it.
        let n = self.trees.len() as u32;
        let h = tile_hash(x, y, 0x7EE) % (3 * (n - 1) + 1);
        self.trees[if h < 3 * (n - 1) { h / 3 } else { n - 1 } as usize]
    }

    /// How far a tree on tile `(x, y)` is drawn off the tile's centre, in
    /// tiles, each axis within [`TREE_JITTER`]: by a hash of the tile, and
    /// nothing without other looks (the new art off). The tree stands where
    /// it stands; only its picture moves, and its depth with it.
    pub fn tree_offset(&self, x: i32, y: i32) -> (f32, f32) {
        if self.trees.len() <= 1 {
            return (0.0, 0.0);
        }
        let h = tile_hash(x, y, 0x0FF5);
        let unit = |b: u32| (b & 0xFFFF) as f32 / 65535.0 * 2.0 - 1.0;
        (unit(h) * TREE_JITTER, unit(h >> 16) * TREE_JITTER)
    }

    /// Every look of the tree, the kind itself first.
    pub fn tree_looks(&self) -> &[KindId] {
        &self.trees
    }

    /// Where smoke, flags and fire go on a standing building drawn in
    /// `look` (`docs/look/buildings.md`, "Smoke, flags and fire"): none
    /// for a look without them, so none at all with the new art off.
    pub fn attachments(&self, look: KindId) -> &[Attachment] {
        self.attach.get(&look).map_or(&[], Vec::as_slice)
    }

    /// The frame of `effect` at `time_ms` into its loop, if its set is
    /// loaded.
    pub fn effect(&self, effect: Effect, time_ms: u32) -> Option<&Frame> {
        self.frame_at(FX + effect as KindId, 0, Anim::Idle, time_ms)
            .map(|(f, _)| f)
    }

    /// Frame `index` of a combat effect's set (`docs/look/atmosphere.md`),
    /// if the set is loaded: wrapping for the loops, the last held for the
    /// rest.
    pub fn combat_fx(&self, fx: CombatFx, index: u32) -> Option<&Frame> {
        let kind = FX_COMBAT + fx as KindId;
        let info = self.anim_info(kind, Anim::Idle)?;
        let n = info.frames.max(1);
        let i = if info.loops {
            index % n
        } else {
            index.min(n - 1)
        };
        self.frame_at(kind, 0, Anim::Idle, i * info.frame_ms)
            .map(|(f, _)| f)
    }

    /// How many frames a combat effect's set has: 0 if it is not loaded.
    pub fn combat_fx_frames(&self, fx: CombatFx) -> u32 {
        self.anim_info(FX_COMBAT + fx as KindId, Anim::Idle)
            .map_or(0, |a| a.frames)
    }

    /// Timing of an animation, if the kind has it.
    pub fn anim_info(&self, kind: KindId, anim: Anim) -> Option<AnimInfo> {
        self.anims.get(&(kind, anim)).copied()
    }

    /// How to draw `kind`'s corpse `time_ms` into its decay, if its set
    /// has no decay frames (`docs/look/units.md`, "Memory"): frame `k` of
    /// the decay's `n` (by its timing, as frames would be picked) is the
    /// death's last frame faded to `1 - (1 - DECAY_FADE) k / (n - 1)` and
    /// sunk `DECAY_SINK k / (n - 1)`, as `tools/look/unitexport.py` drew
    /// them. `None` for a set with decay frames of its own, and any other.
    pub fn decay_look(&self, kind: KindId, time_ms: u32) -> Option<DecayLook> {
        if !self.synth_decay.contains(&kind) {
            return None;
        }
        let info = self.anims.get(&(kind, Anim::Decay))?;
        let n = info.frames.max(1);
        let k = (time_ms / info.frame_ms.max(1)).min(n - 1);
        let t = k as f32 / (n - 1).max(1) as f32;
        Some(DecayLook {
            fade: ((1.0 - DECAY_FADE) * t * DECAY_FADE_STEPS as f32).round() as u8,
            sink: DECAY_SINK * t,
        })
    }

    /// The longest side of any of its pages, indexed or colour: what a GPU
    /// must allow a texture to measure to hold it.
    pub fn largest_side(&self) -> u32 {
        self.width
            .max(self.height)
            .max(self.colour_width)
            .max(self.colour_height)
    }

    /// Every frame.
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    /// Palette index at a pixel of a page; 0 outside, and on a colour page.
    pub fn index_at(&self, page: u8, x: u32, y: u32) -> u8 {
        if x < self.width && y < self.height && (page as u32) < self.pages {
            self.indices[((page as u32 * self.height + y) * self.width + x) as usize]
        } else {
            0
        }
    }

    /// Where a pixel of a colour page lies in [`Atlas::mask`], if `page`
    /// is a colour page and the pixel is on it.
    fn colour_offset(&self, page: u8, x: u32, y: u32) -> Option<usize> {
        let p = (page & !COLOUR_PAGE) as u32;
        (page & COLOUR_PAGE != 0
            && x < self.colour_width
            && y < self.colour_height
            && p < self.colour_pages)
            .then(|| ((p * self.colour_height + y) * self.colour_width + x) as usize)
    }

    /// RGBA (straight alpha) at a pixel of a colour page; transparent
    /// outside, and on an indexed page.
    pub fn rgba_at(&self, page: u8, x: u32, y: u32) -> [u8; 4] {
        self.colour_offset(page, x, y).map_or([0; 4], |i| {
            let p = &self.colour[i * 4..i * 4 + 4];
            [p[0], p[1], p[2], p[3]]
        })
    }

    /// The player-colour mask at a pixel of a colour page; 0 outside, and
    /// on an indexed page.
    pub fn mask_at(&self, page: u8, x: u32, y: u32) -> u8 {
        self.colour_offset(page, x, y).map_or(0, |i| self.mask[i])
    }

    /// Whether a pixel of a page is the thing itself, for picking: an
    /// index other than transparent and the shadow, or on a colour page
    /// more than half covered and not shadow on the ground (a soft edge is
    /// not, nor a unit's contact shadow however dark under its feet).
    pub fn solid_at(&self, page: u8, x: u32, y: u32) -> bool {
        if page & COLOUR_PAGE != 0 {
            let p = self.rgba_at(page, x, y);
            p[3] > 128 && !is_shadow(&p)
        } else {
            let idx = self.index_at(page, x, y);
            idx != TRANSPARENT && idx != SHADOW
        }
    }

    /// An atlas with nothing in it: a stand-in until the art is loaded,
    /// never drawn from.
    pub fn empty() -> Atlas {
        pack(Vec::new(), 1, 1)
    }

    /// Builds the placeholder atlas: coloured shapes for every kind the
    /// simulation knows, at the sizes the art spec calls for, plus the UI
    /// frames (solid fills, glyphs, selection rings, placement footprints).
    pub fn placeholder() -> Atlas {
        Atlas::with_sheets(&[])
    }

    /// The placeholder atlas, with every kind that has a rendered sprite set
    /// in `sheets` drawn from that set instead, and its looks in later ages
    /// from the sets named for them. Sets whose name matches no kind are
    /// ignored. A colour set replaces the indexed set of its name
    /// (`docs/look/colour-sets.md`), and its frames go on colour pages.
    pub fn with_sheets(sheets: &[crate::sheets::Sheet]) -> Atlas {
        Atlas::with_sheets_max(sheets, ATLAS_PAGE_HEIGHT)
    }

    /// [`Atlas::with_sheets`] for a GPU whose textures may measure at most
    /// `max_side` a side (`max_texture_dimension_2d`): no page is wider
    /// or taller, and what does not fit goes on further pages. At 8192 and
    /// up, the atlas is [`Atlas::with_sheets`]'s.
    pub fn with_sheets_max(sheets: &[crate::sheets::Sheet], max_side: u32) -> Atlas {
        Atlas::with_sheets_skinned(sheets, max_side, false)
    }

    /// [`Atlas::with_sheets_max`], and with `skin` the new look's UI
    /// (`crate::skin`, `docs/look/ui.md`) on its colour pages: drawn with
    /// the new art on (`Settings::new_art`), so the UI matches it.
    pub fn with_sheets_skinned(
        sheets: &[crate::sheets::Sheet],
        max_side: u32,
        skin: bool,
    ) -> Atlas {
        Atlas::with_sheets_spec(sheets, max_side, skin.then_some(SkinSpec::EVERYTHING))
    }

    /// [`Atlas::with_sheets_skinned`] with the skin's pictures baked as
    /// `skin` says: for the scale the window draws at, not for every one.
    pub fn with_sheets_spec(
        sheets: &[crate::sheets::Sheet],
        max_side: u32,
        skin: Option<SkinSpec>,
    ) -> Atlas {
        let max_side = max_side.clamp(MIN_SIDE, ATLAS_PAGE_HEIGHT);
        let mut canvases: Vec<Entry> = Vec::new();
        let mut colour: Vec<ColourEntry> = Vec::new();
        // The new art's rule (`docs/look/buildings.md`, "Which look"): a
        // kind with any colour set is drawn from its colour sets only, in
        // every age and architecture; its indexed sets, of every age and
        // architecture, are left out. Only kinds with no colour set at all
        // keep the old art. Without colour sets (the new art off) nothing
        // here changes anything.
        let colour_kinds = colour_kinds(sheets);
        let replaced = |s: &crate::sheets::Sheet| {
            !s.colour
                && (sheets.iter().any(|c| c.colour && c.name == s.name)
                    || set_target(&s.name).is_some_and(|(k, _, _)| colour_kinds.contains_key(&k)))
        };
        let mut anims: HashMap<(KindId, Anim), AnimInfo> = HashMap::new();
        let mut attach: HashMap<KindId, Vec<Attachment>> = HashMap::new();
        let mut variants: HashMap<(KindId, u8, u8), KindId> = HashMap::new();
        let mut loaded_sets = Vec::new();
        let mut synth_decay = std::collections::HashSet::new();
        // A kind with colour sets has no placeholder either: what it has no
        // colour set for is drawn from the colour sets it has.
        let mut covered: Vec<KindId> = colour_kinds.keys().copied().collect();
        // Without a first-architecture colour set of its first age, the
        // kind itself is drawn by its first colour set (by architecture,
        // then age), so no look of it ever falls through to old art.
        let stand_ins: HashMap<KindId, KindId> = colour_kinds
            .iter()
            .filter(|(_, &first)| first != (0, 0))
            .map(|(&k, &(age, arch))| (k, look_id(k, age, arch)))
            .collect();
        // Which id each set is filed under: scenery (`crate::scenery`) and
        // the tree's other looks under their own ids; the first
        // architecture's Stone Age set as the kind itself; any other look
        // under its variant id, as the placeholders' are. With the id, a
        // kind's look's (kind, age, architecture); `None` for a set left out.
        type Filed = Option<(KindId, Option<(KindId, u8, u8)>)>;
        let filed: Vec<Filed> = sheets
            .iter()
            .map(|sheet| {
                if replaced(sheet) {
                    return None;
                }
                if let Some(id) = decor_id_for_set(&sheet.name)
                    .or_else(|| tree_id_for_set(&sheet.name))
                    .or_else(|| fx_id_for_set(&sheet.name))
                {
                    return Some((id, None));
                }
                let (base, age, arch) = set_target(&sheet.name)?;
                let id = if age == 0 && arch == 0 {
                    base
                } else {
                    look_id(base, age, arch)
                };
                Some((id, Some((base, age, arch))))
            })
            .collect();
        // Every frame cut out of its sheet, the sets side by side on the
        // machine's threads (most of the time an atlas takes to build), in
        // the sets' order whatever the threads do.
        // A colour wall's and gate's shadows are cut apart from them.
        let casts_apart = |base: KindId| kinds::is_wall(base) || base == kinds::GATE;
        let jobs: Vec<(&crate::sheets::Sheet, KindId, bool)> = sheets
            .iter()
            .zip(&filed)
            .filter_map(|(sheet, f)| {
                f.map(|(kind, target)| {
                    let split = sheet.colour && target.is_some_and(|(b, _, _)| casts_apart(b));
                    (sheet, kind, split)
                })
            })
            .collect();
        let cut = crate::sheets::par_map(&jobs, |&(sheet, kind, split)| {
            cut_frames(sheet, kind, split)
        });
        for ((sheet, f), (indexed, coloured)) in sheets
            .iter()
            .zip(&filed)
            .filter_map(|(sheet, f)| f.map(|f| (sheet, f)))
            .zip(cut)
        {
            let (kind, target) = f;
            match target {
                Some((base, 0, 0)) => covered.push(base),
                Some((base, age, arch)) => {
                    variants.insert((base, age, arch), kind);
                }
                None => {}
            }
            loaded_sets.push(sheet.name.clone());
            if sheet.decay == crate::sheets::Decay::Synth
                && sheet.animations.iter().any(|a| a.name == "decay")
            {
                synth_decay.insert(kind);
            }
            if sheet.colour && !sheet.attach.is_empty() {
                let sc = sheet.scale.max(1) as f32;
                let (ax, ay) = (sheet.anchor.0 as f32, sheet.anchor.1 as f32);
                attach.insert(
                    kind,
                    sheet
                        .attach
                        .iter()
                        .map(|a| Attachment {
                            kind: a.kind,
                            dx: (a.at.0 as f32 - ax) / sc,
                            dy: (a.at.1 as f32 - ay) / sc,
                        })
                        .collect(),
                );
            }
            for animation in &sheet.animations {
                let Some(anim) = Anim::from_name(&animation.name) else {
                    continue;
                };
                anims.insert(
                    (kind, anim),
                    AnimInfo {
                        frames: animation.frames,
                        frame_ms: animation.frame_ms,
                        loops: animation.loops,
                    },
                );
            }
            canvases.extend(indexed);
            colour.extend(coloured);
        }
        let still = |kind: KindId, facing: u8, canvas: Canvas| Entry {
            kind,
            facing,
            anim: Anim::Idle,
            index: 0,
            scale: 1,
            canvas,
        };
        // A corpse for every mobile placeholder: one frame, any facing, that
        // the death and decay animations both show.
        type Anims = HashMap<(KindId, Anim), AnimInfo>;
        let fallen =
            |kind: KindId, base: KindId, age: u8, canvases: &mut Vec<Entry>, anims: &mut Anims| {
                for anim in [Anim::Death, Anim::Decay] {
                    canvases.push(Entry {
                        kind,
                        facing: 0,
                        anim,
                        index: 0,
                        scale: 1,
                        canvas: draw_fallen(base, age),
                    });
                    anims.insert(
                        (kind, anim),
                        AnimInfo {
                            frames: 1,
                            frame_ms: 1000,
                            loops: false,
                        },
                    );
                }
            };
        for k in kinds::all() {
            if covered.contains(&k.id) {
                continue;
            }
            if k.mobile {
                for f in AUTHORED {
                    canvases.push(still(k.id, f, draw_kind(k.id, f)));
                    if is_military_foot(k.id) {
                        for index in 0..2 {
                            canvases.push(Entry {
                                kind: k.id,
                                facing: f,
                                anim: Anim::Work,
                                index,
                                scale: 1,
                                canvas: military_foot(k.id, f, 0, index == 0),
                            });
                        }
                    }
                }
                if is_military_foot(k.id) {
                    anims.insert(
                        (k.id, Anim::Work),
                        AnimInfo {
                            frames: 2,
                            frame_ms: 150,
                            loops: false,
                        },
                    );
                }
                fallen(k.id, k.id, 0, &mut canvases, &mut anims);
            } else {
                canvases.push(still(k.id, 0, draw_kind(k.id, 1)));
                if k.id == kinds::GATE {
                    // The gate standing open, filed under the work animation.
                    canvases.push(Entry {
                        kind: k.id,
                        facing: 0,
                        anim: Anim::Work,
                        index: 0,
                        scale: 1,
                        canvas: gate(true),
                    });
                    anims.insert(
                        (k.id, Anim::Work),
                        AnimInfo {
                            frames: 1,
                            frame_ms: 1000,
                            loops: false,
                        },
                    );
                }
            }
            if !has_age_variants(k.id) {
                continue;
            }
            // The Stone Age look is the kind itself; the three later ages
            // are drawn in their materials and filed under variant ids.
            for age in 1..=3u8 {
                if variants.contains_key(&(k.id, age, 0)) {
                    // Drawn by a rendered set.
                    continue;
                }
                let id = variant_id(k.id, age);
                if k.mobile {
                    for f in AUTHORED {
                        canvases.push(still(id, f, draw_kind_aged(k.id, f, age)));
                        if is_military_foot(k.id) {
                            for index in 0..2 {
                                canvases.push(Entry {
                                    kind: id,
                                    facing: f,
                                    anim: Anim::Work,
                                    index,
                                    scale: 1,
                                    canvas: military_foot(k.id, f, age, index == 0),
                                });
                            }
                        }
                    }
                    if is_military_foot(k.id) {
                        anims.insert(
                            (id, Anim::Work),
                            AnimInfo {
                                frames: 2,
                                frame_ms: 150,
                                loops: false,
                            },
                        );
                    }
                    fallen(id, k.id, age, &mut canvases, &mut anims);
                } else {
                    canvases.push(still(id, 0, draw_kind_aged(k.id, 1, age)));
                }
                variants.insert((k.id, age, 0), id);
            }
        }
        for &idx in SOLIDS {
            let mut c = Canvas::new(4, 4, (0, 0));
            c.rect(0, 0, 4, 4, idx);
            canvases.push(still(UI_SOLID + idx as KindId, 0, c));
        }
        for facing in AUTHORED {
            let (dx, dy) = facing_dir(facing);
            let mut c = Canvas::new(32, 32, (16, 16));
            let hand = (16.0 - dx * 9.0, 16.0 - dy * 9.0);
            shaft(&mut c, hand, (dx, dy), weapon(18.0, 4.0, BLACK, BLACK));
            shaft(&mut c, hand, (dx, dy), weapon(17.0, 2.0, LINEN, WHITE));
            c.circle(hand.0, hand.1, 3.0, P_BASE);
            canvases.push(still(UI_ARROW, facing, c));
        }
        let mut stone = Canvas::new(12, 12, (6, 6));
        stone.circle(6.0, 6.0, 5.0, BLACK);
        stone.circle(6.0, 6.0, 4.0, GREY_DARK);
        stone.circle(5.0, 5.0, 2.0, GREY_LIGHT);
        canvases.push(still(UI_STONE, 0, stone));
        for (owner, shape) in crate::symbols::SHAPES.iter().enumerate() {
            canvases.push(still(UI_SYMBOL + owner as KindId, 0, symbol(shape)));
        }
        for fp in 0..=3u32 {
            canvases.push(still(UI_RING + fp as KindId, 0, ring(fp)));
            if fp > 0 {
                canvases.push(still(
                    UI_FOOT_OK + fp as KindId,
                    0,
                    footprint(fp, GREEN_LIGHT),
                ));
                canvases.push(still(UI_FOOT_BAD + fp as KindId, 0, footprint(fp, RED)));
                canvases.push(still(
                    UI_FOOT_GLOW + fp as KindId,
                    0,
                    footprint(fp, GOLD_LIGHT),
                ));
                canvases.push(still(UI_SITE + fp as KindId, 0, site(fp)));
                canvases.push(still(UI_RUBBLE + fp as KindId, 0, draw_rubble(fp)));
            }
        }
        for (i, ch) in font::CHARS.chars().enumerate() {
            canvases.push(still(UI_GLYPH + i as KindId, 0, glyph(ch, WHITE)));
            canvases.push(still(UI_GLYPH_DARK + i as KindId, 0, glyph(ch, BLACK)));
            canvases.push(still(UI_GLYPH_GOLD + i as KindId, 0, glyph(ch, GOLD_LIGHT)));
        }
        let pictures = skin
            .map(|spec| push_skin(&mut colour, &variants, &stand_ins, spec))
            .unwrap_or_default();
        // With the new art, little is left on the indexed pages (the UI's
        // frames and projectiles: `docs/look/colour-sets.md`, "In the
        // atlas"), so they are sized as the colour pages are, not a full
        // page width; without it, as they always were.
        let width = if colour.is_empty() {
            ATLAS_WIDTH.min(max_side)
        } else {
            let mut sizes: Vec<(u32, u32)> =
                canvases.iter().map(|e| (e.canvas.w, e.canvas.h)).collect();
            sizes.sort_by_key(|s| std::cmp::Reverse(s.1));
            colour_size(&sizes, max_side, shelve).0
        };
        let mut atlas = pack(canvases, width, max_side);
        pack_colour(&mut atlas, colour, pictures, max_side);
        atlas.skin = skin;
        // The tree's other looks count only beside a drawn tree.
        let mut trees: Vec<KindId> = (1..100)
            .map(|n| TREE_LOOK + n)
            .filter(|&id| atlas.frame(id, 0).is_some())
            .collect();
        trees.insert(0, kinds::TREE);
        atlas.trees = trees;
        atlas.anims = anims;
        atlas.variants = variants;
        atlas.stand_ins = stand_ins;
        atlas.attach = attach;
        atlas.loaded_sets = loaded_sets;
        atlas.synth_decay = synth_decay;
        atlas
    }

    /// The arrow drawn for a projectile in flight.
    pub fn arrow(&self, facing: u8) -> Option<(&Frame, bool)> {
        self.frame(UI_ARROW, facing)
    }

    /// The stone drawn for a siege engine's shot in flight.
    pub fn stone(&self) -> Option<&Frame> {
        self.frame(UI_STONE, 0).map(|(f, _)| f)
    }

    /// A frame by its exact key: the UI skin's (`crate::skin`).
    pub fn frame_exact(&self, kind: KindId, facing: u8, index: u8) -> Option<&Frame> {
        self.lookup
            .get(&(kind, facing, Anim::Idle, index))
            .map(|&i| &self.frames[i])
    }

    /// The look the HUD's pictures of `kind` take for an owner of
    /// architecture `arch` in `age`, as the world draws it
    /// ([`Atlas::variant`]); `state` is the building's
    /// ([`crate::skin::STATE_STANDING`] or a stage of a site). A
    /// state the look has no picture for is the building standing, and a
    /// look with no picture the kind's first.
    pub fn hud_look(&self, kind: KindId, age: u8, arch: u8, state: u8) -> crate::skin::Look {
        use crate::skin::{Look, PANEL, PORTRAIT_ID};
        let slot = hud_slot(self.variant(kind, age, arch)).map_or(0, |(_, s)| s);
        let probe = self.skin.map_or(0, |s| s.pictures.probe());
        [
            Look { slot, state },
            Look {
                slot,
                state: crate::skin::STATE_STANDING,
            },
            Look::default(),
        ]
        .into_iter()
        .find(|l| {
            self.frame_exact(PORTRAIT_ID + kind, l.facing(probe), l.index(PANEL))
                .is_some()
        })
        .unwrap_or_default()
    }

    /// What the skin's pictures were baked for; `None` without the skin.
    pub fn skin_spec(&self) -> Option<SkinSpec> {
        self.skin
    }

    /// How many times [`Atlas::picture`] drew a picture baked for another
    /// size because the one asked for was not baked: nothing, while the
    /// atlas is baked for the scale the HUD draws at.
    pub fn picture_misses(&self) -> u32 {
        self.picture_misses
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The HUD picture `pic` ([`crate::skin::PANEL`] and the rest) of
    /// `look` filed under `kind` at icon bucket `bucket`
    /// ([`crate::skin::Pictures::bucket_for`]). Where that size was not
    /// baked (the window's scale has just changed and the atlas is to be
    /// baked again: [`Atlas::rebake_pictures`]) the size that was, counted
    /// in [`Atlas::picture_misses`], rather than none.
    pub fn picture(
        &self,
        kind: KindId,
        look: crate::skin::Look,
        pic: u8,
        bucket: u8,
    ) -> Option<&Frame> {
        self.frame_exact(kind, look.facing(bucket), look.index(pic))
            .or_else(|| {
                let have = self.skin?.pictures.probe();
                if have == bucket {
                    return None;
                }
                let f = self.frame_exact(kind, look.facing(have), look.index(pic))?;
                self.picture_misses
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                Some(f)
            })
    }

    /// Bakes the skin's pictures again as `spec` says, as the window's UI
    /// scale or display density has changed or the local player's
    /// architecture has: the colour frames the pictures are made from are
    /// read back from the colour pages, and the pictures laid after every
    /// other frame, which stay where they are (the pages are grown or
    /// shortened if they must be, and where that cannot be done, laid
    /// afresh: [`Rebaked::Moved`]). `max_side` is the atlas's page limit.
    /// The pages are to be uploaded again unless [`Rebaked::Unchanged`].
    pub fn rebake_pictures(&mut self, spec: SkinSpec, max_side: u32) -> Rebaked {
        self.rebake(spec, max_side, true)
    }

    /// [`Atlas::rebake_pictures`]; without `in_place` the pages are laid
    /// afresh whether or not the pictures would fit where they are (for
    /// the test of that way, which a small atlas never needs).
    fn rebake(&mut self, spec: SkinSpec, max_side: u32, in_place: bool) -> Rebaked {
        if self.skin.is_none_or(|have| have == spec) {
            return Rebaked::Unchanged;
        }
        let max_side = max_side.clamp(MIN_SIDE, ATLAS_PAGE_HEIGHT);
        let in_shadows: std::collections::HashSet<usize> = self.shadows.values().copied().collect();
        let cands: Vec<_> = (self.colour_start..self.picture_start)
            .filter(|n| !in_shadows.contains(n))
            .map(|n| {
                let f = &self.frames[n];
                (n, f.kind, f.facing, f.anim, f.index)
            })
            .collect();
        let sources: Vec<crate::skin::Source> =
            chosen_sources(cands, &self.variants, &self.stand_ins, spec.buttons)
                .into_iter()
                .map(|(n, kind, look, wants)| {
                    let f = self.frames[n];
                    let (w, h) = (f.w as usize, f.h as usize);
                    let (mut rgba, mut mask) =
                        (Vec::with_capacity(w * h * 4), Vec::with_capacity(w * h));
                    for y in 0..h {
                        let at = self.colour_index(f.page, f.x as u32, (f.y as usize + y) as u32);
                        rgba.extend_from_slice(&self.colour[at * 4..(at + w) * 4]);
                        mask.extend_from_slice(&self.mask[at..at + w]);
                    }
                    crate::skin::Source {
                        kind,
                        look,
                        w: w as u32,
                        h: h as u32,
                        anchor: (f.anchor_x, f.anchor_y),
                        rgba,
                        mask,
                        wants,
                    }
                })
                .collect();
        let mut pictures: Vec<ColourEntry> = crate::skin::pictures(&sources, spec.pictures)
            .into_iter()
            .map(skin_entry)
            .collect();
        drop(sources);
        pictures.sort_by_key(|e| std::cmp::Reverse(e.canvas.h));
        // The old pictures go: cleared from the pages, out of the tables.
        let (width, pages) = (self.colour_width, self.colour_pages);
        for n in self.picture_start..self.frames.len() {
            let f = self.frames[n];
            for y in 0..f.h as usize {
                let at = self.colour_index(f.page, f.x as u32, (f.y as usize + y) as u32);
                self.colour[at * 4..(at + f.w as usize) * 4].fill(0);
                self.mask[at..at + f.w as usize].fill(0);
            }
        }
        self.frames.truncate(self.picture_start);
        let start = self.picture_start;
        self.lookup.retain(|_, n| *n < start);
        // Laid after the others, which the packer puts where they were.
        let fixed: Vec<(u32, u32)> = self.frames[self.colour_start..start]
            .iter()
            .map(|f| (f.w as u32, f.h as u32))
            .collect();
        let sizes: Vec<(u32, u32)> = fixed
            .iter()
            .copied()
            .chain(pictures.iter().map(|e| (e.canvas.w, e.canvas.h)))
            .collect();
        let single = pages == 1;
        let limit = if single { max_side } else { self.colour_height };
        let (spots, needed, used) = skyline(&mut sizes.iter().copied(), width, limit);
        if in_place && needed <= pages && (!single || used <= max_side) {
            let height = if single {
                used.div_ceil(64).max(1) * 64
            } else {
                self.colour_height
            };
            self.colour.resize((width * height * pages * 4) as usize, 0);
            self.mask.resize((width * height * pages) as usize, 0);
            self.colour_height = height;
            for (e, &(pg, px, py)) in pictures.into_iter().zip(&spots[fixed.len()..]) {
                self.put_colour(e, pg, px, py);
            }
            self.skin = Some(spec);
            return Rebaked::InPlace;
        }
        // They do not fit where the pages are: everything laid afresh.
        let shadow_of: std::collections::HashSet<usize> = in_shadows;
        let mut entries = Vec::with_capacity(fixed.len());
        for n in self.colour_start..start {
            let f = self.frames[n];
            let (w, h) = (f.w as usize, f.h as usize);
            let (mut rgba, mut mask) = (Vec::with_capacity(w * h * 4), Vec::with_capacity(w * h));
            for y in 0..h {
                let at = self.colour_index(f.page, f.x as u32, (f.y as usize + y) as u32);
                rgba.extend_from_slice(&self.colour[at * 4..(at + w) * 4]);
                mask.extend_from_slice(&self.mask[at..at + w]);
            }
            entries.push(ColourEntry {
                kind: f.kind,
                facing: f.facing,
                anim: f.anim,
                index: f.index,
                scale: f.scale,
                canvas: ColourCanvas {
                    w: w as u32,
                    h: h as u32,
                    anchor: (f.anchor_x, f.anchor_y),
                    rgba,
                    mask,
                },
                shadow: shadow_of.contains(&n),
            });
        }
        self.frames.truncate(self.colour_start);
        let colour_start = self.colour_start;
        self.lookup.retain(|_, n| *n < colour_start);
        self.shadows.clear();
        self.colour = Vec::new();
        self.mask = Vec::new();
        pack_colour(self, entries, pictures, max_side);
        self.skin = Some(spec);
        Rebaked::Moved
    }

    /// The offset of a pixel of a colour page in [`Atlas::colour`] (and
    /// [`Atlas::mask`]).
    fn colour_index(&self, page: u8, x: u32, y: u32) -> usize {
        let pg = (page & !COLOUR_PAGE) as usize;
        (pg * self.colour_height as usize + y as usize) * self.colour_width as usize + x as usize
    }

    /// Writes a picture into the pages where the packer put it and files it.
    fn put_colour(&mut self, e: ColourEntry, pg: u32, px: u32, py: u32) {
        let c = e.canvas;
        self.frames.push(Frame {
            kind: e.kind,
            facing: e.facing,
            anim: e.anim,
            index: e.index,
            scale: e.scale,
            page: COLOUR_PAGE | pg as u8,
            x: px as u16,
            y: py as u16,
            w: c.w as u16,
            h: c.h as u16,
            anchor_x: c.anchor.0,
            anchor_y: c.anchor.1,
        });
        self.lookup
            .insert((e.kind, e.facing, e.anim, e.index), self.frames.len() - 1);
        let n = c.w as usize;
        for row in 0..c.h {
            let src = (row * c.w) as usize;
            let dst = self.colour_index(COLOUR_PAGE | pg as u8, px, py + row);
            self.colour[dst * 4..(dst + n) * 4].copy_from_slice(&c.rgba[src * 4..(src + n) * 4]);
            self.mask[dst..dst + n].copy_from_slice(&c.mask[src..src + n]);
        }
    }

    /// Whether the new look's UI skin is on the colour pages
    /// ([`Atlas::with_sheets_skinned`]).
    pub fn has_skin(&self) -> bool {
        self.frame_exact(crate::skin::MISC_ID, crate::skin::Misc::Sheen as u8, 0)
            .is_some()
    }

    /// A 4×4 fill of a palette index, for stretching into rectangles.
    pub fn solid(&self, idx: u8) -> &Frame {
        self.frame(UI_SOLID + idx as KindId, 0)
            .or_else(|| self.frame(UI_SOLID + BLACK as KindId, 0))
            .map(|(f, _)| f)
            .expect("solid frames exist")
    }

    /// The glyph for a character, light or dark.
    pub fn glyph(&self, c: char, dark: bool) -> Option<&Frame> {
        self.glyph_ink(c, if dark { Ink::Black } else { Ink::White })
    }

    /// The glyph for a character in an ink, if the font has it.
    pub fn glyph_ink(&self, c: char, ink: Ink) -> Option<&Frame> {
        let i = font::CHARS.find(c.to_ascii_uppercase())? as KindId;
        let base = match ink {
            Ink::White => UI_GLYPH,
            Ink::Black => UI_GLYPH_DARK,
            Ink::Gold => UI_GLYPH_GOLD,
        };
        self.frame(base + i, 0).map(|(f, _)| f)
    }

    /// A player's symbol, in the player ramp so the row colours it
    /// (`crate::symbols`); none for nature.
    pub fn symbol(&self, owner: u8) -> Option<&Frame> {
        if owner as usize >= crate::symbols::SHAPES.len() {
            return None;
        }
        self.frame(UI_SYMBOL + owner as KindId, 0).map(|(f, _)| f)
    }

    /// Selection ring for a footprint (0 for units).
    pub fn ring(&self, footprint: u8) -> Option<&Frame> {
        self.frame(UI_RING + footprint.min(3) as KindId, 0)
            .map(|(f, _)| f)
    }

    /// Construction site for a footprint.
    pub fn site(&self, footprint: u8) -> Option<&Frame> {
        self.frame(UI_SITE + footprint.clamp(1, 3) as KindId, 0)
            .map(|(f, _)| f)
    }

    /// A building's own frame for construction stage `stage` (0 to 2), if
    /// its rendered set has one.
    pub fn stage_frame(&self, kind: KindId, stage: u8) -> Option<&Frame> {
        self.lookup
            .get(&(kind, 0, Anim::Construction, stage))
            .map(|&i| &self.frames[i])
    }

    /// A wall's arm toward its neighbour in direction `k`
    /// ([`crate::walls::WALL_DIRECTIONS`]), if its rendered set has arms.
    pub fn wall_arm(&self, kind: KindId, k: u8) -> Option<&Frame> {
        self.lookup
            .get(&(kind, 0, Anim::Arm, k))
            .map(|&i| &self.frames[i])
    }

    /// The gate standing across line `line` (0 to 3), shut or open, if its
    /// rendered set has the orientations.
    pub fn gate_frame(&self, kind: KindId, line: u8, open: bool) -> Option<&Frame> {
        let anim = if open { Anim::Open } else { Anim::Shut };
        self.lookup
            .get(&(kind, 0, anim, line))
            .map(|&i| &self.frames[i])
    }

    /// The shadow `frame` casts on the ground, drawn apart from it, if it
    /// is one of a colour wall's or gate's: a post's shadow falls along
    /// the wall onto its neighbours' arms, and drawn with the post it would
    /// darken them where they stand in front of it (`docs/look/buildings.md`,
    /// "Walls and gates"). Drawn under every piece of the wall instead
    /// ([`crate::scene::WALL_SHADOW_DEPTH`]), it falls on the ground.
    pub fn shadow_of(&self, frame: &Frame) -> Option<&Frame> {
        self.shadows
            .get(&(frame.kind, frame.facing, frame.anim, frame.index))
            .map(|&i| &self.frames[i])
    }

    /// A building's own rubble, if its rendered set has one.
    pub fn own_rubble(&self, kind: KindId) -> Option<&Frame> {
        self.lookup
            .get(&(kind, 0, Anim::Rubble, 0))
            .map(|&i| &self.frames[i])
    }

    /// Rubble for a footprint: what a fallen building leaves.
    pub fn rubble(&self, footprint: u8) -> Option<&Frame> {
        self.frame(UI_RUBBLE + footprint.clamp(1, 3) as KindId, 0)
            .map(|(f, _)| f)
    }

    /// Placement footprint overlay.
    /// The age-up glow for a footprint: the placement hatch in gold.
    pub fn glow(&self, footprint: u8) -> Option<&Frame> {
        self.frame(UI_FOOT_GLOW + footprint as KindId, 0)
            .map(|(f, _)| f)
    }

    pub fn footprint(&self, footprint: u8, ok: bool) -> Option<&Frame> {
        let base = if ok { UI_FOOT_OK } else { UI_FOOT_BAD };
        self.frame(base + footprint.clamp(1, 3) as KindId, 0)
            .map(|(f, _)| f)
    }
}

/// A selection ellipse in the player ramp, anchored at its centre.
fn ring(footprint: u32) -> Canvas {
    let (w, h) = if footprint == 0 {
        (40, 20)
    } else {
        (64 * footprint + 8, 32 * footprint + 4)
    };
    let mut c = Canvas::new(w, h, ((w / 2) as i16, (h / 2) as i16));
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let (rx, ry) = (cx - 1.0, cy - 1.0);
    c.ellipse(cx, cy, rx, ry, P_LIGHT);
    c.ellipse(cx, cy, rx - 2.0, ry - 1.5, TRANSPARENT);
    c
}

/// A player's symbol: the shape in the player's colour, lit along its top
/// edge, inside a black outline a pixel wide so it reads on any ground.
fn symbol(shape: &[&str; 9]) -> Canvas {
    let mut c = Canvas::new(11, 11, (5, 5));
    let filled = |x: i32, y: i32| {
        (0..9).contains(&x)
            && (0..9).contains(&y)
            && shape[y as usize].as_bytes()[x as usize] == b'#'
    };
    for y in -1..10 {
        for x in -1..10 {
            if filled(x, y) {
                let lit = !filled(x, y - 1);
                c.set(x + 1, y + 1, if lit { P_HIGHLIGHT } else { P_BASE });
            } else if (-1..=1).any(|dy| (-1..=1).any(|dx| filled(x + dx, y + dy))) {
                c.set(x + 1, y + 1, BLACK);
            }
        }
    }
    c
}

/// A translucent-looking footprint diamond in a single colour.
fn footprint(fp: u32, idx: u8) -> Canvas {
    let (w, h) = (64 * fp, 32 * fp);
    let mut c = Canvas::new(w, h, ((w / 2) as i16, (h / 2) as i16));
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    c.diamond(cx, cy, cx - 1.0, cy - 1.0, idx);
    // Hatch so the ground shows through.
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            if (x + y) % 3 != 0 {
                let i = (y as u32 * w + x as u32) as usize;
                if c.px[i] == idx {
                    c.px[i] = TRANSPARENT;
                }
            }
        }
    }
    c.diamond(cx, cy, cx - 1.0, cy - 1.0, BLACK);
    c.diamond(cx, cy, cx - 3.0, cy - 2.0, TRANSPARENT);
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let i = (y as u32 * w + x as u32) as usize;
            if c.px[i] == TRANSPARENT && (x + y) % 3 == 0 {
                // Re-apply the hatch fill inside the outline.
                let dx = (x as f32 + 0.5 - cx).abs() / (cx - 3.0);
                let dy = (y as f32 + 0.5 - cy).abs() / (cy - 2.0);
                if dx + dy <= 1.0 {
                    c.px[i] = idx;
                }
            }
        }
    }
    c
}

/// A 5×7 glyph in one colour.
fn glyph(ch: char, idx: u8) -> Canvas {
    let mut c = Canvas::new(font::GLYPH_W, font::GLYPH_H, (0, 0));
    for (y, row) in font::rows(ch).iter().enumerate() {
        for (x, p) in row.chars().enumerate() {
            if p == '#' {
                c.set(x as i32, y as i32, idx);
            }
        }
    }
    c
}

/// Atlas texture width. A page's height grows to fit, up to the GPU's limit
/// (8192 a side by default): with every rendered set, its age looks and the
/// later ages' soldiers loaded, a narrower atlas runs past it. One byte a
/// pixel (`R8Uint`), so a full page is 64 MB.
pub const ATLAS_WIDTH: u32 = 8192;

/// The tallest a page may be; what does not fit goes on the next page, a
/// further layer of the texture array (each architecture's buildings
/// filled more than one).
pub const ATLAS_PAGE_HEIGHT: u32 = 8192;

/// The smallest texture side an atlas is built for ([`Atlas::with_sheets_max`]):
/// every GPU wgpu runs on allows 2048.
pub const MIN_SIDE: u32 = 2048;

/// A frame waiting to be packed.
struct Entry {
    kind: KindId,
    facing: u8,
    anim: Anim,
    index: u8,
    scale: u8,
    canvas: Canvas,
}

/// A colour set's frame, trimmed: RGBA with straight alpha and its mask.
struct ColourCanvas {
    w: u32,
    h: u32,
    anchor: (i16, i16),
    rgba: Vec<u8>,
    mask: Vec<u8>,
}

impl ColourCanvas {
    fn new(w: u32, h: u32, anchor: (i16, i16)) -> ColourCanvas {
        ColourCanvas {
            w,
            h,
            anchor,
            rgba: vec![0; (w * h * 4) as usize],
            mask: vec![0; (w * h) as usize],
        }
    }
}

/// A colour frame waiting to be packed.
struct ColourEntry {
    kind: KindId,
    facing: u8,
    anim: Anim,
    index: u8,
    scale: u8,
    canvas: ColourCanvas,
    /// The shadow split from the frame of this key, not the frame.
    shadow: bool,
}

/// Every frame of `sheet` that draws an animation the view knows, filed
/// under `kind`, cut out of the sheet and trimmed to what is drawn: an
/// indexed set's to go on the indexed pages, a colour set's on the colour
/// pages.
///
/// With `split` (a colour wall or gate), each frame's shadow on the ground
/// is cut apart from it into a frame of its own ([`Atlas::shadow_of`]).
fn cut_frames(
    sheet: &crate::sheets::Sheet,
    kind: KindId,
    split: bool,
) -> (Vec<Entry>, Vec<ColourEntry>) {
    let mut canvases = Vec::new();
    let mut colour = Vec::new();
    for (ai, animation) in sheet.animations.iter().enumerate() {
        let Some(anim) = Anim::from_name(&animation.name) else {
            continue;
        };
        if !sheet.in_sheet(ai) {
            // A synthesised decay: drawn from the death's last frame.
            continue;
        }
        for (fi, &facing) in sheet.facings().iter().enumerate() {
            for frame in 0..animation.frames {
                let (x, y, w, h) = sheet.frame_rect(ai, fi, frame);
                let (ax, ay) = sheet.anchor_for(ai, fi, frame);
                // Trimmed to what is drawn: a rendered frame is mostly
                // transparent, and the atlas has to fit the GPU's texture
                // limit (8192 a side by default). The anchor moves with the
                // trim, so it lands as before.
                let (bx, by, bw, bh) = drawn_bounds(sheet, x, y, w, h, sheet.scale);
                // A wall's arm is anchored on its post, outside it.
                let anchor = (ax as i32 - bx as i32, ay as i32 - by as i32);
                let anchor = (anchor.0 as i16, anchor.1 as i16);
                if sheet.colour {
                    let mut c = ColourCanvas::new(bw, bh, anchor);
                    for yy in 0..bh {
                        for xx in 0..bw {
                            let (sx, sy) = (x + bx + xx, y + by + yy);
                            let i = (yy * bw + xx) as usize;
                            c.rgba[i * 4..i * 4 + 4].copy_from_slice(&sheet.rgba_at(sx, sy));
                            c.mask[i] = sheet.mask_at(sx, sy);
                        }
                    }
                    let shadow = split.then(|| split_shadow(&mut c, sheet.scale)).flatten();
                    let entry = |canvas, shadow| ColourEntry {
                        kind,
                        facing,
                        anim,
                        index: frame as u8,
                        scale: sheet.scale as u8,
                        canvas,
                        shadow,
                    };
                    colour.push(entry(c, false));
                    if let Some(sh) = shadow {
                        colour.push(entry(sh, true));
                    }
                    continue;
                }
                let mut c = Canvas::new(bw, bh, anchor);
                for yy in 0..bh {
                    for xx in 0..bw {
                        let idx = sheet.index_at(x + bx + xx, y + by + yy);
                        c.set(xx as i32, yy as i32, idx);
                    }
                }
                canvases.push(Entry {
                    kind,
                    facing,
                    anim,
                    index: frame as u8,
                    scale: sheet.scale as u8,
                    canvas: c,
                });
            }
        }
    }
    (canvases, colour)
}

/// Whether a colour pixel is shadow on the ground: translucent and black
/// or nearly (`docs/look/colour-sets.md`: the shadow catcher's translucent
/// black, and the soft edge where the thing meets it).
fn is_shadow(p: &[u8]) -> bool {
    p[3] < 255 && p[0].max(p[1]).max(p[2]) < 16
}

/// Takes the shadow out of a colour frame into a frame of its own with the
/// same anchor, each then trimmed to what it draws on multiples of `scale`
/// as [`drawn_bounds`] trims: `None`, the frame untouched, if it casts
/// none.
fn split_shadow(c: &mut ColourCanvas, scale: u32) -> Option<ColourCanvas> {
    let mut sh = ColourCanvas::new(c.w, c.h, c.anchor);
    let mut any = false;
    for i in 0..(c.w * c.h) as usize {
        let p = &mut c.rgba[i * 4..i * 4 + 4];
        if p[3] != 0 && is_shadow(p) {
            sh.rgba[i * 4..i * 4 + 4].copy_from_slice(p);
            p.fill(0);
            c.mask[i] = 0;
            any = true;
        }
    }
    if !any {
        // Nothing moved: the frame is as it was.
        return None;
    }
    *c = trim(c, scale);
    Some(trim(&sh, scale))
}

/// A colour frame cut down to the pixels it draws, on multiples of `scale`,
/// its anchor moved with the cut; one transparent pixel if it draws none.
fn trim(c: &ColourCanvas, scale: u32) -> ColourCanvas {
    let (w, h) = (c.w as usize, c.h as usize);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if c.rgba[(y * w + x) * 4 + 3] != 0 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    if x1 == 0 {
        return ColourCanvas::new(1, 1, c.anchor);
    }
    let s = scale.max(1) as usize;
    let (x0, y0) = (x0 / s * s, y0 / s * s);
    let (x1, y1) = ((x1.div_ceil(s) * s).min(w), (y1.div_ceil(s) * s).min(h));
    let mut out = ColourCanvas::new(
        (x1 - x0) as u32,
        (y1 - y0) as u32,
        (c.anchor.0 - x0 as i16, c.anchor.1 - y0 as i16),
    );
    for y in y0..y1 {
        let (src, dst) = (y * w + x0, (y - y0) * out.w as usize);
        let n = x1 - x0;
        out.rgba[dst * 4..(dst + n) * 4].copy_from_slice(&c.rgba[src * 4..(src + n) * 4]);
        out.mask[dst..dst + n].copy_from_slice(&c.mask[src..src + n]);
    }
    out
}

/// The smallest rectangle of a sheet's frame at (`x`, `y`), `w` by `h`,
/// that holds every drawn pixel (any alpha, for a colour set), relative to
/// the frame, with its edges on
/// multiples of `scale` so the frame samples down to 1× on the same pixels
/// as before the trim; the whole frame if nothing is drawn.
fn drawn_bounds(
    sheet: &crate::sheets::Sheet,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    scale: u32,
) -> (u32, u32, u32, u32) {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for yy in 0..h {
        for xx in 0..w {
            if sheet.drawn_at(x + xx, y + yy) {
                x0 = x0.min(xx);
                y0 = y0.min(yy);
                x1 = x1.max(xx + 1);
                y1 = y1.max(yy + 1);
            }
        }
    }
    if x1 == 0 {
        return (0, 0, w, h);
    }
    let s = scale.max(1);
    let (x0, y0) = (x0 / s * s, y0 / s * s);
    let (x1, y1) = (x1.div_ceil(s) * s, y1.div_ceil(s) * s);
    (x0, y0, x1.min(w) - x0, y1.min(h) - y0)
}

/// Shelf-lays rectangles of `sizes`, in the order given, onto pages
/// `width` wide and at most `page_height` tall, a pixel apart: each one's
/// (page, x, y), the page count, and how far down the last page is used.
fn shelve(
    sizes: &mut dyn Iterator<Item = (u32, u32)>,
    width: u32,
    page_height: u32,
) -> (Vec<(u32, u32, u32)>, u32, u32) {
    let mut out = Vec::new();
    let (mut page, mut x, mut y, mut shelf_h) = (0u32, 0u32, 0u32, 0u32);
    let mut used = 0u32;
    for (w, h) in sizes {
        if x + w > width {
            x = 0;
            y += shelf_h + 1;
            shelf_h = 0;
        }
        if y + h > page_height {
            page += 1;
            x = 0;
            y = 0;
            shelf_h = 0;
        }
        out.push((page, x, y));
        shelf_h = shelf_h.max(h);
        used = used.max(y + shelf_h);
        x += w + 1;
    }
    (out, page + 1, used)
}

/// How tall the pages are for `pages` pages, the last used `used` deep:
/// one page is as tall as it needs to be (to the next power of two); more
/// than one are all `page_height`.
fn page_height_for(pages: u32, used: u32, page_height: u32) -> u32 {
    if pages == 1 {
        used.next_power_of_two().clamp(1, page_height)
    } else {
        page_height
    }
}

/// Shelf-packs the frames, tallest first, onto pages `width` wide and at
/// most `page_height` tall. One page is as tall as it needs to be (to the
/// next power of two); more than one are all `page_height`.
fn pack(mut canvases: Vec<Entry>, width: u32, page_height: u32) -> Atlas {
    canvases.sort_by_key(|e| std::cmp::Reverse(e.canvas.h));
    let (spots, pages, used) = shelve(
        &mut canvases.iter().map(|e| (e.canvas.w, e.canvas.h)),
        width,
        page_height,
    );
    let height = page_height_for(pages, used, page_height);
    let mut frames = Vec::new();
    let mut lookup = HashMap::new();
    let mut indices = vec![0u8; (width * height * pages) as usize];
    for (e, (pg, px, py)) in canvases.into_iter().zip(spots) {
        let c = e.canvas;
        frames.push(Frame {
            kind: e.kind,
            facing: e.facing,
            anim: e.anim,
            index: e.index,
            scale: e.scale,
            page: pg as u8,
            x: px as u16,
            y: py as u16,
            w: c.w as u16,
            h: c.h as u16,
            anchor_x: c.anchor.0,
            anchor_y: c.anchor.1,
        });
        lookup.insert((e.kind, e.facing, e.anim, e.index), frames.len() - 1);
        for row in 0..c.h {
            let src = (row * c.w) as usize;
            let dst = (((pg * height) + py + row) * width + px) as usize;
            indices[dst..dst + c.w as usize].copy_from_slice(&c.px[src..src + c.w as usize]);
        }
    }
    Atlas {
        width,
        height,
        pages,
        indices,
        colour_width: 0,
        colour_height: 0,
        colour_pages: 0,
        colour: Vec::new(),
        mask: Vec::new(),
        frames,
        lookup,
        anims: HashMap::new(),
        variants: HashMap::new(),
        stand_ins: HashMap::new(),
        shadows: HashMap::new(),
        loaded_sets: Vec::new(),
        trees: vec![kinds::TREE],
        attach: HashMap::new(),
        synth_decay: Default::default(),
        skin: None,
        colour_start: 0,
        picture_start: 0,
        picture_misses: Default::default(),
    }
}

/// A packer: lays rectangles of the sizes given, in that order, onto pages
/// of the width and the most height given, a pixel apart; each one's
/// (page, x, y), the page count, and how far down the last page is used.
type Packer =
    fn(&mut dyn Iterator<Item = (u32, u32)>, u32, u32) -> (Vec<(u32, u32, u32)>, u32, u32);

/// The size of every page for frames of `sizes` laid by `packer`, none
/// wider or taller than `max_side`: the width is the smallest power of two
/// that holds the widest frame and, growing before another page is added,
/// lets the frames fill about a square; the height is what one page uses,
/// rounded up to a multiple of 64. When one page of `max_side` is not
/// enough, the pages are `max_side` wide and as short as still lets the
/// frames fit on as few pages (a texture array's layers are all alike, so a
/// last page half full would cost a whole one). Also the page count.
fn colour_size(sizes: &[(u32, u32)], max_side: u32, packer: Packer) -> (u32, u32, u32) {
    let lay = |width: u32, height: u32| packer(&mut sizes.iter().copied(), width, height);
    let widest = sizes.iter().map(|s| s.0).max().unwrap_or(1);
    let mut width = widest.next_power_of_two().min(max_side);
    loop {
        let (_, pages, used) = lay(width, max_side);
        if pages == 1 && (used <= width || width == max_side) {
            return (width, used.div_ceil(64).max(1) * 64, 1);
        }
        if width == max_side {
            // The shortest height, to a multiple of 64, that needs no more
            // pages than full ones do.
            let tallest = sizes.iter().map(|s| s.1).max().unwrap_or(1);
            let (mut lo, mut hi) = (tallest.div_ceil(64), max_side / 64);
            while lo < hi {
                let mid = (lo + hi) / 2;
                if lay(width, mid * 64).1 <= pages {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
            return (width, hi * 64, pages);
        }
        width *= 2;
    }
}

/// Skyline-packs rectangles of `sizes`, in the order given (tallest first
/// packs best), onto pages `width` wide and at most `page_height` tall, a
/// pixel apart: each rectangle goes where its top comes lowest on the
/// first page it fits on, so a short frame fills the gap beside a tall one
/// rather than starting a shelf of its own. Returns as [`shelve`] does.
fn skyline(
    sizes: &mut dyn Iterator<Item = (u32, u32)>,
    width: u32,
    page_height: u32,
) -> (Vec<(u32, u32, u32)>, u32, u32) {
    // Each page's skyline: (x, y) segments left to right, each reaching to
    // the next one's x (the last to the page's edge, a pixel past it for
    // the gap); y is where the next rectangle there may start.
    let mut pages: Vec<Vec<(u32, u32)>> = vec![vec![(0, 0)]];
    let mut out = Vec::new();
    // How far down each page is used.
    let mut used = vec![0u32];
    let edge = width + 1;
    for (w, h) in sizes {
        let (pw, ph) = (w + 1, h + 1);
        let place = |sky: &Vec<(u32, u32)>| -> Option<(usize, u32, u32)> {
            let mut best: Option<(usize, u32, u32)> = None;
            for i in 0..sky.len() {
                let x = sky[i].0;
                if x + pw > edge {
                    break;
                }
                let mut y = 0;
                let mut j = i;
                while j < sky.len() && sky[j].0 < x + pw {
                    y = y.max(sky[j].1);
                    j += 1;
                }
                if y + h <= page_height && best.is_none_or(|b| y < b.2) {
                    best = Some((i, x, y));
                }
            }
            best
        };
        let (page, (i, x, y)) = match pages
            .iter()
            .enumerate()
            .find_map(|(p, sky)| place(sky).map(|b| (p, b)))
        {
            Some(found) => found,
            None => {
                pages.push(vec![(0, 0)]);
                used.push(0);
                let p = pages.len() - 1;
                (p, place(&pages[p]).unwrap_or((0, 0, 0)))
            }
        };
        // The rectangle's top edge (plus the gap) replaces the segments it
        // covers; the one it ends inside starts again after it.
        let sky = &mut pages[page];
        let mut j = i;
        while j < sky.len() && sky[j].0 < x + pw {
            j += 1;
        }
        let rest = (j > 0 && sky[j - 1].0 < x + pw && (j == sky.len() || sky[j].0 > x + pw))
            .then(|| (x + pw, sky[j - 1].1))
            .filter(|&(rx, _)| rx < edge);
        let mut new = vec![(x, y + ph)];
        new.extend(rest);
        sky.splice(i..j, new);
        out.push((page as u32, x, y));
        used[page] = used[page].max(y + h);
    }
    (out, pages.len() as u32, used.last().copied().unwrap_or(0))
}

/// The kind and the HUD look slot ([`crate::skin::Look::slot`]) a colour
/// set's id stands for: the kind itself is slot 0; an age's set of an
/// architecture is `architecture * 5 + age`, the early one `+ 4`.
fn hud_slot(id: KindId) -> Option<(KindId, u8)> {
    let split = |n: KindId| (n % 500, n / 500);
    match id {
        0..1000 => Some((id, 0)),
        EARLY_LOOK_BASE..AGE_VARIANT_BASE => {
            let (kind, arch) = split(id - EARLY_LOOK_BASE);
            (arch < 4).then_some((kind, arch as u8 * 5 + EARLY))
        }
        _ if (AGE_VARIANT_BASE..AGE_VARIANT_BASE + 16 * 500).contains(&id) => {
            let (kind, n) = split(id - AGE_VARIANT_BASE);
            Some((kind, (n / 4) as u8 * 5 + (n % 4) as u8))
        }
        _ => None,
    }
}

/// The colour frame a skin frame is packed as.
fn skin_entry(f: crate::skin::SkinFrame) -> ColourEntry {
    ColourEntry {
        kind: f.kind,
        facing: f.facing,
        anim: Anim::Idle,
        index: f.index,
        scale: 1,
        canvas: ColourCanvas {
            w: f.w,
            h: f.h,
            anchor: (0, 0),
            rgba: f.rgba,
            mask: f.mask,
        },
        shadow: false,
    }
}

/// Adds the UI skin's frames (`crate::skin::frames`) to the colour frames
/// to be packed, and returns its pictures ([`crate::skin::pictures`]) apart,
/// to be packed after them: the icons and portraits made from the colour
/// frames already there (`chosen_sources`).
fn push_skin(
    colour: &mut Vec<ColourEntry>,
    variants: &HashMap<(KindId, u8, u8), KindId>,
    stand_ins: &HashMap<KindId, KindId>,
    spec: SkinSpec,
) -> Vec<ColourEntry> {
    let cands = colour
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.shadow)
        .map(|(n, e)| (n, e.kind, e.facing, e.anim, e.index))
        .collect::<Vec<_>>();
    let sources: Vec<crate::skin::Source> =
        chosen_sources(cands, variants, stand_ins, spec.buttons)
            .into_iter()
            .map(|(n, kind, look, wants)| {
                let e = &colour[n];
                crate::skin::Source {
                    kind,
                    look,
                    w: e.canvas.w,
                    h: e.canvas.h,
                    anchor: e.canvas.anchor,
                    rgba: e.canvas.rgba.clone(),
                    mask: e.canvas.mask.clone(),
                    wants,
                }
            })
            .collect();
    colour.extend(crate::skin::frames().into_iter().map(skin_entry));
    crate::skin::pictures(&sources, spec.pictures)
        .into_iter()
        .map(skin_entry)
        .collect()
}

/// Which colour frames the HUD's pictures are made from, and which pictures
/// of each are made (`docs/look/ui.md`, "Pictures: size"): from `frames`,
/// `(handle, kind, facing, anim, index)`, the entry for each (kind, look)
/// worth a picture: each look's still idle frame, a unit's facing the
/// camera, and a building's construction stages. Returns
/// `(handle, kind, look, wants)`.
///
/// What is worth one is what the HUD can ask for: the selection panel's
/// portrait and the chips' picture of every look an owner of any
/// architecture in any age can be drawn in (`pick_variant`, as
/// [`Atlas::hud_look`] asks); the command buttons' and the queue's of the
/// looks the local player's architectures (`buttons`) have; a construction
/// stage's portrait, of a building, and no other picture of a stage.
fn chosen_sources(
    frames: Vec<(usize, KindId, u8, Anim, u8)>,
    variants: &HashMap<(KindId, u8, u8), KindId>,
    stand_ins: &HashMap<KindId, KindId>,
    buttons: Architectures,
) -> Vec<(usize, KindId, crate::skin::Look, u8)> {
    use crate::skin::{
        Look, STATE_STAGE, STATE_STANDING, WANT_BIG, WANT_CROP, WANT_PANEL, WANT_QUEUE,
    };
    let wanted = crate::skin::source_kinds();
    // The entry each (kind, look) is pictured from: the idle frame facing
    // the viewer (first of 0, 7, 1, else any); a stage or rubble's own.
    let mut chosen: std::collections::BTreeMap<(KindId, Look), (u8, usize)> = Default::default();
    for (n, kind, facing, anim, index) in frames {
        if index > 2 {
            continue;
        }
        let Some((kind, slot)) = hud_slot(kind).filter(|(k, _)| wanted.contains(k)) else {
            continue;
        };
        let (state, rank) = match (anim, index) {
            (Anim::Idle, 0) => (
                STATE_STANDING,
                [0, 7, 1].iter().position(|&f| f == facing).unwrap_or(3) as u8,
            ),
            (Anim::Construction, i) => (STATE_STAGE + i, facing),
            _ => continue,
        };
        let key = (kind, Look { slot, state });
        match chosen.get(&key) {
            Some(&(r, _)) if r <= rank => {}
            _ => {
                chosen.insert(key, (rank, n));
            }
        }
    }
    let mut made: std::collections::BTreeMap<(KindId, Look), (usize, u8)> = Default::default();
    let mut want = |kind: KindId, look: Look, wants: u8| {
        // A look with no art of its own is pictured as the kind's first
        // ([`Atlas::hud_look`]).
        let look = [look, Look::default()]
            .into_iter()
            .find(|l| chosen.contains_key(&(kind, *l)));
        if let Some(l) = look {
            made.entry((kind, l)).or_insert((chosen[&(kind, l)].1, 0)).1 |= wants;
        }
    };
    for &kind in &wanted {
        let info = kinds::info(kind);
        let resource = crate::skin::RESOURCE_ART.contains(&kind);
        let button = info.buildable || info.trained_at.is_some();
        let site = info.buildable && !info.mobile;
        for arch in 0..4u8 {
            for age in 0..4u8 {
                let id = pick_variant(variants, stand_ins, kind, age, arch);
                let slot = hud_slot(id).map_or(0, |(_, s)| s);
                let mut wants = WANT_PANEL;
                if !resource {
                    wants |= WANT_CROP;
                }
                if button && buttons.contains(arch) {
                    wants |= WANT_BIG | WANT_CROP;
                    if info.mobile {
                        wants |= WANT_QUEUE;
                    }
                }
                want(
                    kind,
                    Look {
                        slot,
                        state: STATE_STANDING,
                    },
                    wants,
                );
                if site {
                    for stage in 0..3 {
                        let look = Look {
                            slot,
                            state: STATE_STAGE + stage,
                        };
                        if chosen.contains_key(&(kind, look)) {
                            want(kind, look, WANT_PANEL);
                        }
                    }
                }
            }
        }
    }
    made.into_iter()
        .map(|((kind, look), (n, wants))| (n, kind, look, wants))
        .collect()
}

/// Skyline-packs colour frames, tallest first, onto colour pages sized by
/// [`colour_size`] (not by the indexed pages), and adds them to its frame
/// table with [`COLOUR_PAGE`] set. `max_side` is the most a page may
/// measure either way. The indexed pages are not touched.
///
/// The `pictures` (the HUD's, which change with the UI scale) are laid
/// after `fixed`, so that `fixed` goes where it would go without them and a
/// later [`Atlas::rebake_pictures`] can replace them and nothing else; they
/// are the last frames in the table.
fn pack_colour(
    atlas: &mut Atlas,
    mut fixed: Vec<ColourEntry>,
    mut pictures: Vec<ColourEntry>,
    max_side: u32,
) {
    atlas.colour_start = atlas.frames.len();
    atlas.picture_start = atlas.frames.len();
    if fixed.is_empty() && pictures.is_empty() {
        return;
    }
    fixed.sort_by_key(|e| std::cmp::Reverse(e.canvas.h));
    pictures.sort_by_key(|e| std::cmp::Reverse(e.canvas.h));
    let first_picture = fixed.len();
    let entries: Vec<ColourEntry> = fixed.into_iter().chain(pictures).collect();
    let sizes: Vec<(u32, u32)> = entries.iter().map(|e| (e.canvas.w, e.canvas.h)).collect();
    let (width, height, pages) = colour_size(&sizes, max_side, skyline);
    let (spots, _, _) = skyline(&mut sizes.into_iter(), width, height);
    assert!(
        pages <= u32::from(!COLOUR_PAGE) + 1,
        "{pages} colour pages; the page bits hold 128"
    );
    let mut rgba = vec![0u8; (width * height * pages * 4) as usize];
    let mut mask = vec![0u8; (width * height * pages) as usize];
    for (n, (e, (pg, px, py))) in entries.into_iter().zip(spots).enumerate() {
        if n == first_picture {
            atlas.picture_start = atlas.frames.len();
        }
        let c = e.canvas;
        atlas.frames.push(Frame {
            kind: e.kind,
            facing: e.facing,
            anim: e.anim,
            index: e.index,
            scale: e.scale,
            page: COLOUR_PAGE | pg as u8,
            x: px as u16,
            y: py as u16,
            w: c.w as u16,
            h: c.h as u16,
            anchor_x: c.anchor.0,
            anchor_y: c.anchor.1,
        });
        let table = if e.shadow {
            &mut atlas.shadows
        } else {
            &mut atlas.lookup
        };
        table.insert((e.kind, e.facing, e.anim, e.index), atlas.frames.len() - 1);
        for row in 0..c.h {
            let src = (row * c.w) as usize;
            let dst = (((pg * height) + py + row) * width + px) as usize;
            let n = c.w as usize;
            rgba[dst * 4..(dst + n) * 4].copy_from_slice(&c.rgba[src * 4..(src + n) * 4]);
            mask[dst..dst + n].copy_from_slice(&c.mask[src..src + n]);
        }
    }
    atlas.colour_width = width;
    atlas.colour_height = height;
    atlas.colour_pages = pages;
    atlas.colour = rgba;
    atlas.mask = mask;
}

/// The suffix of a set that draws a kind in a later age, and the age (by
/// [`sim::Age::index`]); `_early` the kind before the Bronze Age
/// ([`EARLY`]), which only colour sets have.
const AGE_SUFFIXES: [(&str, u8); 4] = [
    ("_tool", 1),
    ("_bronze", 2),
    ("_iron", 3),
    ("_early", EARLY),
];

/// The suffix of a set that draws a kind in an architecture other than the
/// first, and the architecture (by [`arch_index`]). The first, the Greek,
/// is the set named plainly.
const ARCH_SUFFIXES: [(&str, u8); 3] = [("_egyptian", 1), ("_mesopotamian", 2), ("_asian", 3)];

/// The view's index of an architecture (`docs/02` §11): which of the sets
/// a building is drawn from.
pub fn arch_index(arch: sim::civs::Architecture) -> u8 {
    use sim::civs::Architecture;
    match arch {
        Architecture::Greek => 0,
        Architecture::Egyptian => 1,
        Architecture::Mesopotamian => 2,
        Architecture::Asian => 3,
    }
}

/// The architectures (by [`arch_index`]) whose colour sets an atlas holds
/// (`docs/look/buildings.md`, "Memory"): those of the civilisations in a
/// match. The first, the Greek, is always among them, as every other's
/// fallback and the look of a side with no civilisation.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Architectures(u8);

impl Architectures {
    /// The first architecture alone.
    pub const FIRST: Architectures = Architectures(1);
    /// All four.
    pub const ALL: Architectures = Architectures(0b1111);

    /// These and `arch` too.
    pub fn with(self, arch: u8) -> Architectures {
        Architectures(self.0 | (1 << (arch & 3)))
    }

    /// Whether `arch` is among them.
    pub fn contains(self, arch: u8) -> bool {
        arch < 4 && self.0 & (1 << arch) != 0
    }

    /// Those of `civs`; the first alone if there are none. The first is
    /// not among them otherwise: its buildings are loaded beside them only
    /// where one of theirs has no look of its own ([`worth_decoding`]).
    pub fn of_civs(civs: impl IntoIterator<Item = sim::Civ>) -> Architectures {
        let a = civs.into_iter().fold(Architectures(0), |a, c| {
            a.with(arch_index(c.info().architecture))
        });
        if a.is_empty() {
            Architectures::FIRST
        } else {
            a
        }
    }

    /// Those of the sides of the match `sim` holds; a side with no
    /// civilisation builds in the first.
    pub fn of_match(sim: &sim::Simulation) -> Architectures {
        let sides: Vec<Option<sim::Civ>> = (0..sim.players().len())
            .map(|p| sim.civ(p as sim::PlayerId))
            .collect();
        Architectures::of_sides(&sides)
    }

    /// Those of sides playing `civs`, a `None` one with no civilisation
    /// (which builds in the first); the first alone if there are none.
    pub fn of_sides(civs: &[Option<sim::Civ>]) -> Architectures {
        let a = Architectures::of_civs(civs.iter().flatten().copied());
        if civs.iter().any(Option::is_none) {
            a.with(0)
        } else {
            a
        }
    }

    /// Whether a colour set of this name is loaded with these: one of a
    /// kind in an architecture among them, or of no architecture at all
    /// (the first's, the trees, the scenery).
    pub fn keeps(self, set_name: &str) -> bool {
        set_target(set_name).is_none_or(|(_, _, arch)| self.contains(arch))
    }

    /// Whether every one of `other` is among these.
    pub fn covers(self, other: Architectures) -> bool {
        self.0 & other.0 == other.0
    }

    /// How many there are.
    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    /// Whether there are none: never for those a match or a loadout holds.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl std::fmt::Display for Architectures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = ["Greek", "Egyptian", "Mesopotamian", "Asian"];
        let on: Vec<&str> = (0..4)
            .filter(|&a| self.contains(a))
            .map(|a| names[a as usize])
            .collect();
        f.write_str(&on.join(", "))
    }
}

/// The unit kinds whose colour sets an atlas holds (`docs/look/units.md`,
/// "Memory"): those some side of the match can train, and any already in
/// its world. Only the kinds a civilisation can be denied are ever left
/// out (trainable units, ids below 64); buildings, resources and the
/// neutral animals and relic are always kept.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Units(u64);

impl Units {
    /// Every unit.
    pub const ALL: Units = Units(u64::MAX);
    /// None that may be left out: only the kinds that are always kept.
    pub const NONE: Units = Units(0);

    /// Whether `kind` is a unit that may be left out of an atlas.
    pub fn optional(kind: KindId) -> bool {
        static OPTIONAL: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        let mask = OPTIONAL.get_or_init(|| {
            kinds::all()
                .iter()
                .filter(|k| k.mobile && k.id < 64)
                .fold(0, |m, k| m | 1 << k.id)
        });
        kind < 64 && mask & 1 << kind != 0
    }

    /// These and `kind` too, if it is a unit that may be left out (any
    /// other is always there).
    pub fn with(self, kind: KindId) -> Units {
        if Units::optional(kind) {
            Units(self.0 | 1 << kind)
        } else {
            self
        }
    }

    /// Whether `kind`'s sets are loaded with these: always, unless it is
    /// a unit that may be left out and is not among them.
    pub fn contains(self, kind: KindId) -> bool {
        !Units::optional(kind) || self.0 & 1 << kind != 0
    }

    /// Whether every one of `other` is among these.
    pub fn covers(self, other: Units) -> bool {
        self.0 & other.0 == other.0
    }

    /// The units a side playing `civ` can have: every one its
    /// civilisation is not denied; every one at all without a
    /// civilisation.
    pub fn of_civ(civ: Option<sim::Civ>) -> Units {
        kinds::all()
            .iter()
            .filter(|k| Units::optional(k.id))
            .filter(|k| civ.is_none_or(|c| c.allows(k.id)))
            .fold(Units::NONE, |u, k| u.with(k.id))
    }

    /// The units the sides of `sim`'s match can have, and every kind
    /// standing in its world (a scenario's or a save's, of any kind). A
    /// priest converts only from the sides in play, so whatever changes
    /// hands is among them; a kind that turns up some other way (a
    /// scenario's trigger) is caught by [`Loadout::with_world`].
    pub fn of_match(sim: &sim::Simulation) -> Units {
        (0..sim.players().len())
            .map(|p| Units::of_civ(sim.civ(p as sim::PlayerId)))
            .fold(Units::NONE, |a, u| Units(a.0 | u.0))
            .with_world(sim)
    }

    /// These and every kind in `sim`'s world.
    pub fn with_world(self, sim: &sim::Simulation) -> Units {
        let world = sim.world();
        world
            .slots()
            .map(|s| world.kind[s.index()])
            .fold(self, Units::with)
    }

    /// How many may-be-left-out kinds are among these.
    fn len(self) -> usize {
        kinds::all()
            .iter()
            .filter(|k| Units::optional(k.id) && self.contains(k.id))
            .count()
    }
}

/// Which tiers of its buildings' looks an atlas holds for each
/// architecture (`docs/look/buildings.md`, "Memory", "Only the tiers in
/// use"): the early look (the Stone and Tool Ages', the sets
/// `<kind>[_<arch>]_early`) and the late (the Bronze and Iron Ages', the
/// sets named without an age). A set an architecture draws in ages of both
/// tiers (one of a kind with no early look: the temple, the Egyptian farm)
/// is in both, so it is loaded with either.
///
/// Two bits an architecture (by [`arch_index`]): `1 << 2 * arch` the early
/// tier, `2 << 2 * arch` the late.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Tiers(u8);

impl Tiers {
    /// Neither tier of any architecture.
    pub const NONE: Tiers = Tiers(0);
    /// Both tiers of every architecture: whatever the ages.
    pub const BOTH: Tiers = Tiers(0xFF);
    /// The early tier of every architecture.
    pub const EARLY: Tiers = Tiers(0x55);
    /// The late tier of every architecture.
    pub const LATE: Tiers = Tiers(0xAA);

    /// The tier an owner of architecture `arch` in age `age` (by
    /// [`sim::Age::index`]) is drawn in: the early before the Bronze Age
    /// ([`EARLY_UNTIL`]), the late from it on.
    pub fn for_age(arch: u8, age: u8) -> Tiers {
        let bit = if age < EARLY_UNTIL { 1 } else { 2 };
        Tiers(bit << (2 * (arch & 3)))
    }

    /// Whether the early tier of `arch` is among these.
    pub fn early(self, arch: u8) -> bool {
        arch < 4 && self.0 & 1 << (2 * arch) != 0
    }

    /// Whether the late tier of `arch` is among these.
    pub fn late(self, arch: u8) -> bool {
        arch < 4 && self.0 & 2 << (2 * arch) != 0
    }

    /// These and those of `other`.
    pub fn union(self, other: Tiers) -> Tiers {
        Tiers(self.0 | other.0)
    }

    /// Those among these and `other`.
    pub fn intersect(self, other: Tiers) -> Tiers {
        Tiers(self.0 & other.0)
    }

    /// Whether every one of `other` is among these.
    pub fn covers(self, other: Tiers) -> bool {
        self.0 & other.0 == other.0
    }

    /// These, of the architectures `archs` only.
    pub fn of(self, archs: Architectures) -> Tiers {
        let mask = (0..4u8)
            .filter(|&a| archs.contains(a))
            .fold(0u8, |m, a| m | 3 << (2 * a));
        Tiers(self.0 & mask)
    }

    /// Whether these hold no tier at all.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The tiers of sides each playing a civilisation (`None`: none, which
    /// builds in the first architecture) in an age (by
    /// [`sim::Age::index`]).
    pub fn of_sides(sides: &[(Option<sim::Civ>, u8)]) -> Tiers {
        sides.iter().fold(Tiers::NONE, |t, &(civ, age)| {
            let arch = civ.map_or(0, |c| arch_index(c.info().architecture));
            t.union(Tiers::for_age(arch, age))
        })
    }

    /// The tiers the sides of `sim`'s match are drawn in now, each in its
    /// age: every building of a side switches look with it when it
    /// advances (`docs/look/buildings.md`, "Early looks").
    pub fn of_ages(sim: &sim::Simulation) -> Tiers {
        let sides: Vec<(Option<sim::Civ>, u8)> = (0..sim.players().len())
            .map(|p| {
                let p = p as sim::PlayerId;
                (
                    sim.civ(p),
                    sim.player(p).map_or(0, |pl| pl.age.index() as u8),
                )
            })
            .collect();
        Tiers::of_sides(&sides)
    }

    /// The early tiers the buildings `viewers` remember in the fog are drawn
    /// in: a building is drawn from memory in the age it was seen in
    /// (`sim::fog::Memory::age`), so an enemy's Stone Age house seen once
    /// stays that house until it is seen again, whatever its owner's age
    /// now. Only the early tiers: the fog remembers no age its owner has not
    /// reached, so a late look remembered is a late look its owner is drawn
    /// in now. Nodes and the units' kinds are left out (they have no tiers).
    pub fn remembered(sim: &sim::Simulation, viewers: &[sim::PlayerId]) -> Tiers {
        let sides = sim.players().len();
        let mut t = Tiers::NONE;
        for &v in viewers {
            let Some(fog) = sim.fog(v) else {
                continue;
            };
            for (_, m) in fog.memories() {
                if m.age >= EARLY_UNTIL || m.owner as usize >= sides {
                    continue;
                }
                let info = kinds::info(m.kind);
                if info.mobile || !info.buildable {
                    continue;
                }
                let arch = sim
                    .civ(m.owner)
                    .map_or(0, |c| arch_index(c.info().architecture));
                t = t.union(Tiers::for_age(arch, m.age));
                if t.covers(Tiers::EARLY) {
                    return t;
                }
            }
        }
        t
    }

    /// The late tiers about to be needed: those of the architectures with a
    /// side before the Bronze Age researching it at a Town Center
    /// (`sim::tech::AGE_BRONZE` at the head of its queue) with at most
    /// `within` ticks of the research to go. Read from the world's
    /// production queues, as the HUD reads them. The research takes a
    /// minute and a half: asked for its last few seconds, the late tier is
    /// loaded in time for the advance, and not held beside the early for
    /// the whole minute and a half (nor for an advance abandoned).
    pub fn coming(sim: &sim::Simulation, within: u32) -> Tiers {
        // Only the sides that could still need one: before the Bronze Age.
        let mut candidates: Vec<(sim::PlayerId, u8)> = Vec::new();
        for p in 0..sim.players().len() {
            let p = p as sim::PlayerId;
            let age = sim.player(p).map_or(0, |pl| pl.age.index() as u8);
            if age < EARLY_UNTIL {
                let arch = sim.civ(p).map_or(0, |c| arch_index(c.info().architecture));
                candidates.push((p, arch));
            }
        }
        if candidates.is_empty() {
            return Tiers::NONE;
        }
        let total = sim::tech::info(sim::tech::AGE_BRONZE).map_or(0, |t| t.ticks());
        let world = sim.world();
        let mut t = Tiers::NONE;
        for s in world.slots() {
            let i = s.index();
            let Some(head) = world
                .production
                .get(i)
                .and_then(Option::as_ref)
                .and_then(|p| p.queue.first())
            else {
                continue;
            };
            if head.item != sim::orders::Item::Tech(sim::tech::AGE_BRONZE)
                || total.saturating_sub(head.progress) > within
            {
                continue;
            }
            if let Some(&(_, arch)) = candidates.iter().find(|&&(p, _)| p == world.owner[i]) {
                t = t.union(Tiers::for_age(arch, EARLY_UNTIL));
            }
        }
        t
    }
}

impl std::fmt::Display for Tiers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = ["Greek", "Egyptian", "Mesopotamian", "Asian"];
        let on: Vec<String> = (0..4u8)
            .filter(|&a| self.early(a) || self.late(a))
            .map(|a| {
                let which = match (self.early(a), self.late(a)) {
                    (true, true) => "early and late",
                    (true, false) => "early",
                    _ => "late",
                };
                format!("{} {which}", names[a as usize])
            })
            .collect();
        f.write_str(&on.join(", "))
    }
}

/// What an atlas holds with the new art on: the colour buildings of some
/// architectures, in some tiers, and the colour sets of some units
/// (`docs/look/buildings.md` and `docs/look/units.md`, "Memory");
/// everything else is always there.
///
/// Its tiers are only ever of its architectures ([`Tiers::of`]), so two
/// loadouts holding the same are equal.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Loadout {
    /// Whose buildings.
    pub archs: Architectures,
    /// Which units.
    pub units: Units,
    /// Which tiers of their buildings' looks: both for a load that does
    /// not know the ages (the editor, `mapview`), those in use for a match
    /// ([`Loadout::of_match`]).
    pub tiers: Tiers,
}

impl From<Architectures> for Loadout {
    /// Those architectures' buildings in both tiers and every unit.
    fn from(archs: Architectures) -> Loadout {
        Loadout {
            archs,
            units: Units::ALL,
            tiers: Tiers::BOTH.of(archs),
        }
    }
}

impl Loadout {
    /// The first architecture in both tiers and every unit.
    pub const FIRST: Loadout = Loadout {
        archs: Architectures::FIRST,
        units: Units::ALL,
        tiers: Tiers(0b11),
    };
    /// Everything: the editor, where a side's civilisation, its age and any
    /// kind are a click away.
    pub const ALL: Loadout = Loadout {
        archs: Architectures::ALL,
        units: Units::ALL,
        tiers: Tiers::BOTH,
    };

    /// What the match `sim` holds needs now: its sides' architectures in
    /// the tiers of their ages ([`Tiers::of_ages`]), the units they can
    /// have and the kinds in its world.
    pub fn of_match(sim: &sim::Simulation) -> Loadout {
        let archs = Architectures::of_match(sim);
        Loadout {
            archs,
            units: Units::of_match(sim),
            tiers: Tiers::of_ages(sim).of(archs),
        }
    }

    /// What drawing the world of `sim` as it stands needs: its sides'
    /// architectures in the tiers of their ages and the kinds in it, and
    /// no unit it does not hold (the menu's diorama, which a match's atlas
    /// covers).
    pub fn of_world(sim: &sim::Simulation) -> Loadout {
        let archs = Architectures::of_match(sim);
        Loadout {
            archs,
            units: Units::NONE.with_world(sim),
            tiers: Tiers::of_ages(sim).of(archs),
        }
    }

    /// For sides playing `civs`, a `None` one with no civilisation, in
    /// both tiers (whatever their ages: `mapview`, the tests).
    pub fn of_civs(civs: &[Option<sim::Civ>]) -> Loadout {
        let archs = Architectures::of_sides(civs);
        Loadout {
            archs,
            units: civs
                .iter()
                .map(|&c| Units::of_civ(c))
                .fold(Units::NONE, |a, u| Units(a.0 | u.0)),
            tiers: Tiers::BOTH.of(archs),
        }
    }

    /// These with the tiers `tiers` (of these architectures only).
    pub fn with_tiers(self, tiers: Tiers) -> Loadout {
        Loadout {
            tiers: tiers.of(self.archs),
            ..self
        }
    }

    /// These, and every kind standing in `sim`'s world: what to load
    /// when something turns up that the atlas was built without (a
    /// scenario's trigger spawning it). The same loadout when nothing has.
    pub fn with_world(self, sim: &sim::Simulation) -> Loadout {
        Loadout {
            units: self.units.with_world(sim),
            ..self
        }
    }

    /// Whether a colour set of this name is loaded with these, as far as
    /// its architecture and kind tell: which tier a set is in depends on
    /// the kind's other sets too ([`worth_decoding`]).
    pub fn keeps(self, set_name: &str) -> bool {
        self.archs.keeps(set_name)
            && set_target(set_name).is_none_or(|(kind, _, _)| self.units.contains(kind))
    }

    /// Whether every one of `other` is among these.
    pub fn covers(self, other: Loadout) -> bool {
        self.archs.covers(other.archs)
            && self.units.covers(other.units)
            && self.tiers.covers(other.tiers)
    }
}

impl std::fmt::Display for Loadout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let all = Units::ALL.len();
        let n = self.units.len();
        write!(f, "{} buildings", self.archs)?;
        // The tiers only when not both of every architecture held.
        if self.tiers != Tiers::BOTH.of(self.archs) {
            write!(f, " ({})", self.tiers)?;
        }
        if n == all {
            write!(f, ", every unit")
        } else {
            write!(f, ", {n} of {all} units")
        }
    }
}

/// Which of the sets `sets` (each its name and whether it is a colour set)
/// are worth decoding for an atlas holding `loadout` with the new art on:
/// a colour set it keeps, and an indexed set that no kept colour set
/// replaces ([`Atlas::with_sheets`]'s rule, `docs/look/buildings.md`,
/// "Which look"). An indexed set of a kind with colour sets, of any age or
/// architecture, is never drawn, so it is never read beyond its manifest.
///
/// A building's sets are kept for the loadout's architectures; the first
/// architecture's too only if one of them has no look of its own for the
/// kind in the first age (the fallback of "Which look"), and if none of
/// them nor the first has one, the kind's first set (the stand-in). With
/// every architecture's buildings exported, a match of the Egyptians and
/// the Shang holds no Greek building.
pub fn worth_decoding(sets: &[(&str, bool)], loadout: Loadout) -> Vec<bool> {
    // Each kind's colour sets: (index, age, architecture).
    let mut by_kind: HashMap<KindId, Vec<(usize, u8, u8)>> = HashMap::new();
    for (i, &(name, colour)) in sets.iter().enumerate() {
        if let Some((k, age, arch)) = set_target(name).filter(|_| colour) {
            by_kind.entry(k).or_default().push((i, age, arch));
        }
    }
    let keeps_colour = |i: usize, name: &str| -> bool {
        let Some((kind, _, arch)) = set_target(name) else {
            // Scenery, effects, the tree's other looks.
            return true;
        };
        if !loadout.units.contains(kind) {
            return false;
        }
        let of_kind = &by_kind[&kind];
        // The tiers it is drawn in, against those the loadout holds: its
        // architecture's, or for a fallback any architecture's. Only for a
        // kind with a look for an age (an early look): every set of any
        // other kind is drawn in every age.
        let (_, age, _) = set_target(name).expect("a kind's set");
        let (in_early, in_late) = set_tiers(of_kind, age, arch);
        let (want_early, want_late) = if loadout.archs.contains(arch) {
            (loadout.tiers.early(arch), loadout.tiers.late(arch))
        } else {
            (0..4u8)
                .filter(|&a| loadout.archs.contains(a))
                .fold((false, false), |(e, l), a| {
                    (e || loadout.tiers.early(a), l || loadout.tiers.late(a))
                })
        };
        let aged = of_kind.iter().any(|&(_, g, _)| g != 0);
        if aged && !(in_early && want_early || in_late && want_late) {
            return false;
        }
        if of_kind.iter().all(|&(_, _, a)| a == 0) {
            // No architecture to choose between: units, resources, trees.
            return true;
        }
        if loadout.archs.contains(arch) {
            return true;
        }
        let has = |want: u8| of_kind.iter().any(|&(_, g, a)| a == want && g == 0);
        let lacking = (0..4u8).any(|a| loadout.archs.contains(a) && !has(a));
        if !lacking {
            return false;
        }
        if of_kind.iter().any(|&(_, _, a)| a == 0) {
            arch == 0
        } else {
            // No first-architecture set either: the stand-in, the kind's
            // first by architecture, then age.
            let first = of_kind.iter().min_by_key(|&&(_, g, a)| (a, g)).map(|e| e.0);
            first == Some(i)
        }
    };
    let kept: Vec<bool> = sets
        .iter()
        .enumerate()
        .map(|(i, &(name, colour))| !colour || keeps_colour(i, name))
        .collect();
    let colour_names: std::collections::HashSet<&str> = sets
        .iter()
        .zip(&kept)
        .filter(|((_, colour), &k)| *colour && k)
        .map(|((name, _), _)| *name)
        .collect();
    let colour_kinds: std::collections::HashSet<KindId> = colour_names
        .iter()
        .filter_map(|n| set_target(n))
        .map(|(k, _, _)| k)
        .collect();
    sets.iter()
        .zip(kept)
        .map(|(&(name, colour), kept)| {
            if colour {
                return kept;
            }
            // An indexed set of a unit the loadout leaves out is not drawn
            // with the new art either: the unit's colour set comes with it.
            let left_out_unit = !colour_names.is_empty()
                && set_target(name).is_some_and(|(k, _, _)| !loadout.units.contains(k));
            !(colour_names.contains(name)
                || set_target(name).is_some_and(|(k, _, _)| colour_kinds.contains(&k))
                || left_out_unit)
        })
        .collect()
}

/// Which tiers ([`Tiers`]) a kind's colour set of age `age` (by
/// [`set_target`]) and architecture `arch` is drawn in, `(early, late)`,
/// given the kind's colour sets `of_kind` (`(index, age, architecture)`):
/// as [`pick_variant`] picks. An early look only before the Bronze Age; the
/// set named without an age before it only if there is no early look, and
/// from it on unless a Tool or Bronze Age set wins; a
/// Tool Age set in the Tool Age, and on unless a Bronze Age one wins; a
/// Bronze or Iron Age set only from the Bronze Age.
fn set_tiers(of_kind: &[(usize, u8, u8)], age: u8, arch: u8) -> (bool, bool) {
    let has = |g: u8| of_kind.iter().any(|&(_, ga, a)| a == arch && ga == g);
    match age {
        EARLY => (true, false),
        0 => (!has(EARLY), !has(1) && !has(2)),
        1 => (true, !has(2)),
        _ => (false, true),
    }
}

/// The kind a rendered sprite set draws, the age and the architecture, by
/// the set's name: `house` is the house as built in the Stone Age, and in
/// any later age without a set of its own; `house_tool`, `house_bronze` and
/// `house_iron` are the house in the three ages after it;
/// `house_egyptian` and `house_egyptian_bronze` are the Egyptian's;
/// `house_early` and `house_egyptian_early` are the looks before the
/// Bronze Age (age [`EARLY`]).
pub fn set_target(name: &str) -> Option<(KindId, u8, u8)> {
    let (rest, age) = AGE_SUFFIXES
        .iter()
        .find_map(|&(suffix, age)| name.strip_suffix(suffix).map(|rest| (rest, age)))
        .unwrap_or((name, 0));
    let (rest, arch) = ARCH_SUFFIXES
        .iter()
        .find_map(|&(suffix, arch)| rest.strip_suffix(suffix).map(|rest| (rest, arch)))
        .unwrap_or((rest, 0));
    kind_for_set(rest).map(|kind| (kind, age, arch))
}

/// Every kind with a colour set among `sheets`, to the first of its colour
/// sets' (age, architecture) by architecture and then age: `(0, 0)` when
/// the first architecture's first-age set is there. Empty without colour
/// sets (the new art off).
fn colour_kinds(sheets: &[crate::sheets::Sheet]) -> HashMap<KindId, (u8, u8)> {
    let mut out: HashMap<KindId, (u8, u8)> = HashMap::new();
    for (kind, age, arch) in sheets
        .iter()
        .filter(|s| s.colour)
        .filter_map(|s| set_target(&s.name))
    {
        let e = out.entry(kind).or_insert((age, arch));
        if (arch, age) < (e.1, e.0) {
            *e = (age, arch);
        }
    }
    out
}

/// The id a scenery set (`decor_flowers_0`, `decor_rock_2`, ...) is filed
/// under, or `None` if the name is not one.
pub fn decor_id_for_set(name: &str) -> Option<KindId> {
    let rest = name.strip_prefix("decor_")?;
    let (kind, n) = rest.rsplit_once('_')?;
    let k = DECOR_KINDS.iter().position(|&d| d == kind)?;
    let n: KindId = n.parse().ok().filter(|&n| n < 100)?;
    Some(decor_id(k, n))
}

/// The id a look of the tree (`tree_1`, `tree_2`, ...) is filed under, or
/// `None` if the name is not one. `tree` itself is the kind.
pub fn tree_id_for_set(name: &str) -> Option<KindId> {
    let n: KindId = name.strip_prefix("tree_")?.parse().ok()?;
    (1..100).contains(&n).then_some(TREE_LOOK + n)
}

/// The id an effect's set (`fx_smoke`, ...) is filed under, or `None` if
/// the name is not one of [`FX_SETS`].
pub fn fx_id_for_set(name: &str) -> Option<KindId> {
    FX_SETS
        .iter()
        .position(|&n| n == name)
        .map(|i| FX + i as KindId)
        .or_else(|| {
            FX_COMBAT_SETS
                .iter()
                .position(|&n| n == name)
                .map(|i| FX_COMBAT + i as KindId)
        })
}

/// A well-mixed hash of a tile and a salt, for picking a tree's look (and
/// an effect's phase).
pub(crate) fn tile_hash(x: i32, y: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ salt;
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

/// The id variant `n` of scenery kind `kind` (an index into
/// [`DECOR_KINDS`]) is filed under.
pub fn decor_id(kind: usize, n: KindId) -> KindId {
    DECOR + kind as KindId * 100 + n
}

/// Which kind a rendered sprite set draws, by the set's name.
pub fn kind_for_set(name: &str) -> Option<KindId> {
    Some(match name {
        "villager" => kinds::VILLAGER,
        "scout" => kinds::SCOUT,
        "clubman" => kinds::CLUBMAN,
        "axeman" => kinds::AXEMAN,
        "spearman" => kinds::SPEARMAN,
        "slinger" => kinds::SLINGER,
        "bowman" => kinds::BOWMAN,
        "light_cavalry" => kinds::LIGHT_CAVALRY,
        "town_center" => kinds::TOWN_CENTER,
        "house" => kinds::HOUSE,
        "storehouse" => kinds::STOREHOUSE,
        "barracks" => kinds::BARRACKS,
        "farm" => kinds::FARM,
        "archery_range" => kinds::ARCHERY_RANGE,
        "stable" => kinds::STABLE,
        "market" => kinds::MARKET,
        "watch_tower" => kinds::WATCH_TOWER,
        "temple" => kinds::TEMPLE,
        "academy" => kinds::ACADEMY,
        "siege_workshop" => kinds::SIEGE_WORKSHOP,
        "government_centre" => kinds::GOVERNMENT_CENTRE,
        "palisade_wall" => kinds::PALISADE_WALL,
        "stone_wall" => kinds::STONE_WALL,
        "gate" => kinds::GATE,
        "tree" => kinds::TREE,
        "berry_bush" => kinds::BERRY_BUSH,
        "gold_mine" => kinds::GOLD_MINE,
        "stone_mine" => kinds::STONE_MINE,
        "gazelle" => kinds::GAZELLE,
        "swordsman" => kinds::SWORDSMAN,
        "hoplite" => kinds::HOPLITE,
        "legionary" => kinds::LEGIONARY,
        "chariot_archer" => kinds::CHARIOT_ARCHER,
        "horse_archer" => kinds::HORSE_ARCHER,
        "heavy_cavalry" => kinds::HEAVY_CAVALRY,
        "war_elephant" => kinds::WAR_ELEPHANT,
        "stone_thrower" => kinds::STONE_THROWER,
        "catapult" => kinds::CATAPULT,
        "ballista" => kinds::BALLISTA,
        "priest" => kinds::PRIEST,
        "relic" => kinds::RELIC,
        "wonder" => kinds::WONDER,
        "dock" => kinds::DOCK,
        "fishing_boat" => kinds::FISHING_BOAT,
        "transport" => kinds::TRANSPORT,
        "trade_boat" => kinds::TRADE_BOAT,
        "archer_ship" => kinds::ARCHER_SHIP,
        "war_galley" => kinds::WAR_GALLEY,
        "catapult_ship" => kinds::CATAPULT_SHIP,
        "fish" => kinds::FISH,
        _ => return None,
    })
}

/// An indexed-colour drawing surface.
pub struct Canvas {
    w: u32,
    h: u32,
    anchor: (i16, i16),
    px: Vec<u8>,
}

impl Canvas {
    fn new(w: u32, h: u32, anchor: (i16, i16)) -> Canvas {
        Canvas {
            w,
            h,
            anchor,
            px: vec![0; (w * h) as usize],
        }
    }

    fn set(&mut self, x: i32, y: i32, idx: u8) {
        if x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h {
            self.px[(y as u32 * self.w + x as u32) as usize] = idx;
        }
    }

    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, idx: u8) {
        let (x0, x1) = ((cx - rx).floor() as i32, (cx + rx).ceil() as i32);
        let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = (x as f32 + 0.5 - cx) / rx;
                let dy = (y as f32 + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    self.set(x, y, idx);
                }
            }
        }
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, idx: u8) {
        self.ellipse(cx, cy, r, r, idx);
    }

    fn rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, idx: u8) {
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                self.set(x, y, idx);
            }
        }
    }

    /// Fills a convex polygon given in order.
    fn convex(&mut self, pts: &[(f32, f32)], idx: u8) {
        let y0 = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32;
        let y1 = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
        for y in y0..=y1 {
            let sy = y as f32 + 0.5;
            let mut xs: Vec<f32> = Vec::new();
            for i in 0..pts.len() {
                let (ax, ay) = pts[i];
                let (bx, by) = pts[(i + 1) % pts.len()];
                if (ay <= sy && by > sy) || (by <= sy && ay > sy) {
                    xs.push(ax + (sy - ay) / (by - ay) * (bx - ax));
                }
            }
            if xs.len() >= 2 {
                let lo = xs.iter().cloned().fold(f32::MAX, f32::min);
                let hi = xs.iter().cloned().fold(f32::MIN, f32::max);
                for x in lo.floor() as i32..=hi.ceil() as i32 {
                    if (x as f32 + 0.5) >= lo && (x as f32 + 0.5) <= hi {
                        self.set(x, y, idx);
                    }
                }
            }
        }
    }

    fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, idx: u8) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt();
        if len > 0.0 {
            shaft(self, a, (dx / len, dy / len), weapon(len, width, idx, idx));
        }
    }

    fn diamond(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, idx: u8) {
        self.convex(
            &[(cx, cy - hh), (cx + hw, cy), (cx, cy + hh), (cx - hw, cy)],
            idx,
        );
    }
}

/// Screen-space unit vector for an authored facing.
fn facing_dir(facing: u8) -> (f32, f32) {
    // facing8: 0=+x, 1=+x+y, 2=+y, 3=-x+y, 4=-x, 5=-x-y, 6=-y, 7=+x-y
    let (wx, wy) = match facing & 7 {
        0 => (1.0, 0.0),
        1 => (1.0, 1.0),
        2 => (0.0, 1.0),
        3 => (-1.0, 1.0),
        4 => (-1.0, 0.0),
        5 => (-1.0, -1.0),
        6 => (0.0, -1.0),
        _ => (1.0, -1.0),
    };
    iso::direction(wx, wy)
}

/// [`Atlas::variant`] over the tables it reads, which the HUD's pictures
/// ([`push_skin`]) need before the atlas exists.
fn pick_variant(
    variants: &HashMap<(KindId, u8, u8), KindId>,
    stand_ins: &HashMap<KindId, KindId>,
    kind: KindId,
    age: u8,
    arch: u8,
) -> KindId {
    let early = |a: u8| {
        (age < EARLY_UNTIL)
            .then(|| variants.get(&(kind, EARLY, a)).copied())
            .flatten()
    };
    // The architecture's own look, of the latest age it has one for;
    // without one, the first set's. An atlas holding only the early tier of
    // an architecture whose side has just reached the Bronze Age (its late
    // tier still loading, `docs/look/buildings.md`, "Only the tiers in
    // use") draws its early look meanwhile, not another's: the set named
    // without an age is always there beside an early one when both tiers
    // are loaded, so this changes nothing then. (The first architecture's
    // early look stands in the same way through `stand_ins`, built from
    // the sets loaded.)
    if arch > 0 {
        if let Some(id) = (1..=age)
            .rev()
            .find_map(|a| variants.get(&(kind, a, arch)).copied())
            .or_else(|| early(arch))
            .or_else(|| variants.get(&(kind, 0, arch)).copied())
            .or_else(|| variants.get(&(kind, EARLY, arch)).copied())
        {
            return id;
        }
    }
    (1..=age)
        .rev()
        .find_map(|a| variants.get(&(kind, a, 0)).copied())
        .or_else(|| early(0))
        .or_else(|| stand_ins.get(&kind).copied())
        .unwrap_or(kind)
}

/// The id age-styled frames of `kind` are filed under.
pub fn variant_id(kind: KindId, age: u8) -> KindId {
    look_id(kind, age, 0)
}

/// The id the frames of `kind` in an age (or [`EARLY`]) and an
/// architecture are filed under.
pub fn look_id(kind: KindId, age: u8, arch: u8) -> KindId {
    debug_assert!(kind < 500 && age <= EARLY && arch < 4);
    if age == EARLY {
        return EARLY_LOOK_BASE + arch as KindId * 500 + kind;
    }
    AGE_VARIANT_BASE + (arch as KindId * 4 + age as KindId) * 500 + kind
}

/// Kinds whose placeholder changes with the owner's age: what players build,
/// bar the Farm (a field is a field), and the costumes of villagers and
/// infantry (`docs/02` §4: "villager and infantry sprites swap").
fn has_age_variants(kind: KindId) -> bool {
    let k = kinds::info(kind);
    kind == kinds::VILLAGER
        || k.class == kinds::Class::Infantry
        || (k.buildable
            && !k.mobile
            // Iron Age only: its own look is the only one.
            && kind != kinds::WONDER
            && kind != kinds::FARM
            && !kinds::is_wall(kind)
            && kind != kinds::GATE)
}

/// The costume band a foot unit wears at an age: hides, then linen,
/// bronze, iron.
fn costume(age: u8) -> Option<u8> {
    match age {
        0 => None,
        1 => Some(LINEN),
        2 => Some(BRONZE),
        _ => Some(IRON),
    }
}

/// A foot unit's body, shared by the villager and the infantry: shadow,
/// tunic in the player colour, the age's costume band, and a head turned
/// to the facing. Weapons are drawn over it by the caller.
fn foot_body(c: &mut Canvas, dx: f32, dy: f32, age: u8) {
    c.ellipse(20.0, 42.0, 11.0, 5.0, SHADOW);
    c.ellipse(20.0, 30.0, 8.0, 12.0, BLACK);
    c.ellipse(20.0, 30.0, 7.0, 11.0, P_BASE);
    c.ellipse(22.0, 27.0, 3.5, 6.0, P_LIGHT);
    c.ellipse(16.5, 32.0, 3.0, 7.0, P_DARK);
    if let Some(band) = costume(age) {
        c.ellipse(20.0, 34.0, 7.0, 2.0, band);
    }
    c.circle(20.0, 14.0, 7.0, BLACK);
    c.circle(20.0, 14.0, 6.0, SKIN);
    c.circle(20.0 + dx * 5.0, 14.0 + dy * 5.0, 2.0, BLACK);
}

/// A straight weapon: length and width in px, the shaft's colour and the
/// head's.
#[derive(Clone, Copy)]
struct Weapon {
    len: f32,
    w: f32,
    shaft: u8,
    head: u8,
}

const fn weapon(len: f32, w: f32, shaft: u8, head: u8) -> Weapon {
    Weapon {
        len,
        w,
        shaft,
        head,
    }
}

/// A straight weapon held out from the hand along the facing `dir`.
fn shaft(c: &mut Canvas, hand: (f32, f32), dir: (f32, f32), weapon: Weapon) {
    let (hx, hy) = hand;
    let (dx, dy) = dir;
    let Weapon {
        len,
        w,
        shaft: idx,
        head,
    } = weapon;
    // The facing's perpendicular, for the shaft's width.
    let (px, py) = (-dy * w * 0.5, dx * w * 0.5);
    let (ex, ey) = (hx + dx * len, hy + dy * len);
    c.convex(
        &[
            (hx + px, hy + py),
            (ex + px, ey + py),
            (ex - px, ey - py),
            (hx - px, hy - py),
        ],
        idx,
    );
    c.circle(ex, ey, w * 0.5 + 1.0, head);
}

/// The materials a building is drawn in at each age (`docs/05` §3): timber
/// and thatch, mudbrick, dressed limestone, then granite with iron trim.
#[derive(Clone, Copy)]
struct Style {
    /// The lit wall.
    wall: u8,
    /// The wall in shadow.
    wall_dark: u8,
    /// Ridge and edge trim; `None` in the Stone Age, which has no trim.
    trim: Option<u8>,
}

fn style(age: u8) -> Style {
    match age {
        0 => Style {
            wall: BROWN,
            wall_dark: BROWN_DARK,
            trim: None,
        },
        1 => Style {
            wall: MUDBRICK,
            wall_dark: MUDBRICK_DARK,
            trim: Some(THATCH_DARK),
        },
        2 => Style {
            wall: LIMESTONE,
            wall_dark: LIMESTONE_DARK,
            trim: Some(BRONZE),
        },
        _ => Style {
            wall: GREY_LIGHT,
            wall_dark: GREY_DARK,
            trim: Some(IRON),
        },
    }
}

fn draw_kind(kind: KindId, facing: u8) -> Canvas {
    draw_kind_aged(kind, facing, 0)
}

/// A kind's placeholder lying dead: the body along the ground in the
/// player colour, the head at one end, a mount on its side under a rider.
fn draw_fallen(kind: KindId, age: u8) -> Canvas {
    let mounted = kinds::info(kind).class == kinds::Class::Cavalry;
    if mounted {
        let mut c = Canvas::new(56, 32, (28, 26));
        c.ellipse(28.0, 26.0, 22.0, 6.0, SHADOW);
        c.ellipse(28.0, 22.0, 19.0, 7.0, BLACK);
        c.ellipse(28.0, 22.0, 18.0, 6.0, HIDE);
        c.ellipse(14.0, 18.0, 6.0, 4.0, P_BASE);
        c.circle(8.0, 16.0, 4.0, BLACK);
        c.circle(8.0, 16.0, 3.0, SKIN);
        return c;
    }
    let mut c = Canvas::new(40, 24, (20, 20));
    c.ellipse(20.0, 20.0, 15.0, 5.0, SHADOW);
    c.ellipse(22.0, 16.0, 12.0, 5.0, BLACK);
    c.ellipse(22.0, 16.0, 11.0, 4.0, P_DARK);
    if let Some(band) = costume(age) {
        c.ellipse(24.0, 16.0, 3.0, 4.0, band);
    }
    c.circle(8.0, 15.0, 5.0, BLACK);
    c.circle(8.0, 15.0, 4.0, SKIN);
    c
}

/// Keep recognisable weapons outside the body silhouette at normal play zoom.
fn is_military_foot(kind: KindId) -> bool {
    matches!(
        kind,
        kinds::CLUBMAN
            | kinds::AXEMAN
            | kinds::SPEARMAN
            | kinds::SLINGER
            | kinds::BOWMAN
            | kinds::SWORDSMAN
            | kinds::HOPLITE
            | kinds::LEGIONARY
    )
}

fn military_foot(kind: KindId, facing: u8, age: u8, striking: bool) -> Canvas {
    let (dx, dy) = facing_dir(facing);
    let mut c = Canvas::new(64, 64, (32, 56));
    let mut body = Canvas::new(40, 48, (20, 42));
    foot_body(&mut body, dx, dy, age);
    for y in 0..48 {
        for x in 0..40 {
            c.set(x + 12, y + 14, body.px[(y * 40 + x) as usize]);
        }
    }
    let side = if dx < -0.1 { -1.0 } else { 1.0 };
    let (hx, hy) = (32.0 + side * 10.0, 40.0);
    // Idle weapons are held clear of the head. A strike/release extends toward
    // the actual facing for 150 ms, then returns, timed by the reload counter.
    let dir = if striking {
        (dx, dy)
    } else {
        (side * 0.45, -0.89)
    };
    match kind {
        kinds::CLUBMAN | kinds::AXEMAN => {
            // Broad hide shoulders and a club or unmistakable axe blade.
            c.ellipse(32.0, 37.0, 10.0, 4.0, BROWN_DARK);
            c.ellipse(32.0, 37.0, 8.0, 2.0, HIDE);
            shaft(&mut c, (hx, hy), dir, weapon(16.0, 4.0, BLACK, BLACK));
            shaft(&mut c, (hx, hy), dir, weapon(15.0, 2.0, BROWN, BROWN));
            let (ex, ey) = (hx + dir.0 * 15.0, hy + dir.1 * 15.0);
            if kind == kinds::AXEMAN {
                c.ellipse(ex, ey, 6.0, 5.0, BLACK);
                c.ellipse(ex, ey, 5.0, 4.0, GREY_LIGHT);
                c.rect(ex as i32, ey as i32 - 3, 2, 6, WHITE);
            } else {
                c.ellipse(ex, ey, 4.0, 6.0, BLACK);
                c.ellipse(ex, ey, 3.0, 5.0, BROWN);
            }
        }
        kinds::SPEARMAN => {
            shaft(
                &mut c,
                (if striking { 32.0 } else { hx }, hy + 4.0),
                dir,
                weapon(28.0, 4.0, BLACK, BLACK),
            );
            shaft(
                &mut c,
                (if striking { 32.0 } else { hx }, hy + 4.0),
                dir,
                weapon(27.0, 2.0, BROWN, GREY_LIGHT),
            );
            // A small shield on the opposite arm, still carrying team colour.
            c.ellipse(32.0 - side * 9.0, 44.0, 5.0, 8.0, BLACK);
            c.ellipse(32.0 - side * 9.0, 44.0, 4.0, 7.0, P_DARK);
            c.circle(32.0 - side * 9.0, 44.0, 2.0, GREY_LIGHT);
        }
        kinds::SLINGER => {
            c.rect(26, 25, 12, 3, P_DARK);
            c.ellipse(32.0 - side * 8.0, 48.0, 4.0, 5.0, BROWN_DARK);
            let (ex, ey) = if striking {
                (hx + dx * 15.0, hy + dy * 15.0)
            } else {
                (hx, 18.0)
            };
            c.line((hx, hy), (ex, ey), 3.0, BLACK);
            c.line((hx, hy), (ex, ey), 1.0, LINEN);
            c.circle(ex, ey, 4.0, BLACK);
            c.circle(ex, ey, 3.0, GREY_LIGHT);
        }
        kinds::BOWMAN => {
            // A tall curved stave and separate string, plus a quiver.
            c.line(
                (32.0 - side * 7.0, 35.0),
                (32.0 - side * 10.0, 23.0),
                5.0,
                BROWN_DARK,
            );
            let bx = hx + if striking { side * 5.0 } else { 0.0 };
            let top = (bx, hy - 16.0);
            let mid = (bx + side * 7.0, hy);
            let bottom = (bx, hy + 14.0);
            c.line(top, mid, 4.0, BLACK);
            c.line(mid, bottom, 4.0, BLACK);
            c.line(top, mid, 2.0, BROWN);
            c.line(mid, bottom, 2.0, BROWN);
            let string = (bx - if striking { side * 4.0 } else { 0.0 }, hy);
            c.line(top, string, 1.0, LINEN);
            c.line(string, bottom, 1.0, LINEN);
        }
        kinds::SWORDSMAN | kinds::LEGIONARY => {
            // A short broad blade, and the legionary's tall square shield.
            shaft(&mut c, (hx, hy), dir, weapon(13.0, 4.0, BLACK, BLACK));
            shaft(&mut c, (hx, hy), dir, weapon(12.0, 2.0, GREY_LIGHT, WHITE));
            if kind == kinds::LEGIONARY {
                c.rect(32 - (side * 13.0) as i32 - 5, 34, 10, 18, BLACK);
                c.rect(32 - (side * 13.0) as i32 - 4, 35, 8, 16, P_DARK);
                c.rect(32 - (side * 13.0) as i32 - 1, 35, 2, 16, GOLD);
            }
        }
        kinds::HOPLITE => {
            // A long spear over a great round shield.
            shaft(&mut c, (hx, hy + 2.0), dir, weapon(30.0, 4.0, BLACK, BLACK));
            shaft(
                &mut c,
                (hx, hy + 2.0),
                dir,
                weapon(29.0, 2.0, BROWN, BRONZE),
            );
            c.circle(32.0 - side * 9.0, 42.0, 10.0, BLACK);
            c.circle(32.0 - side * 9.0, 42.0, 9.0, BRONZE);
            c.circle(32.0 - side * 9.0, 42.0, 6.0, P_DARK);
        }
        _ => unreachable!(),
    }
    c
}

/// A horse seen from the camera, its head toward the facing, with a rider
/// in the player colour: the shape every mounted placeholder shares.
fn horse_and_rider(dx: f32, dy: f32, coat: u8, rider: u8) -> Canvas {
    let mut c = Canvas::new(56, 56, (28, 50));
    c.ellipse(28.0, 50.0, 19.0, 7.0, SHADOW);
    c.ellipse(28.0, 37.0, 18.0, 10.0, BLACK);
    c.ellipse(28.0, 37.0, 17.0, 9.0, coat);
    c.circle(28.0 + dx * 15.0, 37.0 + dy * 11.0, 5.0, BLACK);
    c.circle(28.0 + dx * 15.0, 37.0 + dy * 11.0, 4.0, BROWN_DARK);
    c.ellipse(28.0, 32.0, 8.0, 5.0, P_BASE);
    c.ellipse(28.0, 24.0, 5.0, 7.0, BLACK);
    c.ellipse(28.0, 24.0, 4.0, 6.0, rider);
    c.ellipse(29.0, 22.0, 2.0, 4.0, P_LIGHT);
    c.circle(28.0, 16.0, 5.0, BLACK);
    c.circle(28.0, 16.0, 4.0, SKIN);
    c
}

/// A bow held up beside a rider or a driver.
fn held_bow(c: &mut Canvas, x: f32, y: f32) {
    c.line((x, y - 10.0), (x + 5.0, y), 3.0, BLACK);
    c.line((x + 5.0, y), (x, y + 10.0), 3.0, BLACK);
    c.line((x, y - 10.0), (x + 5.0, y), 1.0, BROWN);
    c.line((x + 5.0, y), (x, y + 10.0), 1.0, BROWN);
    c.line((x, y - 10.0), (x, y + 10.0), 1.0, LINEN);
}

/// A siege engine on a timber frame: a throwing arm, or a bow laid flat.
fn engine(dx: f32, dy: f32, bolt: bool) -> Canvas {
    let mut c = Canvas::new(56, 48, (28, 42));
    c.ellipse(28.0, 42.0, 20.0, 6.0, SHADOW);
    c.rect(10, 26, 36, 12, BLACK);
    c.rect(11, 27, 34, 10, BROWN);
    c.rect(11, 27, 34, 3, P_BASE);
    for wx in [14.0, 42.0] {
        c.circle(wx, 38.0, 5.0, BLACK);
        c.circle(wx, 38.0, 4.0, BROWN_DARK);
    }
    if bolt {
        c.line(
            (28.0 - dx * 14.0, 24.0),
            (28.0 + dx * 14.0, 24.0 + dy * 6.0),
            3.0,
            BLACK,
        );
        c.line((16.0, 18.0), (40.0, 18.0), 3.0, BLACK);
        c.line((16.0, 18.0), (40.0, 18.0), 1.0, BROWN);
        c.line(
            (28.0, 18.0),
            (28.0 + dx * 16.0, 22.0 + dy * 6.0),
            1.0,
            GREY_LIGHT,
        );
    } else {
        c.line((28.0, 30.0), (28.0 - dx * 8.0, 6.0), 4.0, BLACK);
        c.line((28.0, 30.0), (28.0 - dx * 8.0, 6.0), 2.0, BROWN);
        c.circle(28.0 - dx * 8.0, 6.0, 4.0, BLACK);
        c.circle(28.0 - dx * 8.0, 6.0, 3.0, GREY);
    }
    c
}

/// A kind's placeholder as its owner's age (0 Stone .. 3 Iron) draws it.
fn draw_kind_aged(kind: KindId, facing: u8, age: u8) -> Canvas {
    let (dx, dy) = facing_dir(facing);
    let st = style(age);
    let fp = kinds::info(kind).footprint.max(1) as u32;
    match kind {
        kinds::VILLAGER => {
            let mut c = Canvas::new(40, 48, (20, 42));
            foot_body(&mut c, dx, dy, age);
            c
        }
        k if is_military_foot(k) => military_foot(k, facing, age, false),
        kinds::PRIEST => {
            // A long white robe with a stole of the player colour, and a
            // staff held up beside it.
            let mut c = Canvas::new(40, 48, (20, 42));
            c.ellipse(20.0, 42.0, 11.0, 5.0, SHADOW);
            c.ellipse(20.0, 31.0, 9.0, 13.0, BLACK);
            c.ellipse(20.0, 31.0, 8.0, 12.0, LINEN);
            c.ellipse(16.0, 33.0, 3.0, 9.0, LIMESTONE_DARK);
            c.rect(19, 20, 3, 20, P_BASE);
            c.circle(20.0, 14.0, 7.0, BLACK);
            c.circle(20.0, 14.0, 6.0, SKIN);
            c.circle(20.0 + dx * 5.0, 14.0 + dy * 5.0, 2.0, BLACK);
            let sx = 20.0 + if dx < 0.0 { -10.0 } else { 10.0 };
            c.line((sx, 40.0), (sx, 8.0), 3.0, BLACK);
            c.line((sx, 40.0), (sx, 8.0), 1.5, BROWN);
            c.circle(sx, 7.0, 3.0, BLACK);
            c.circle(sx, 7.0, 2.0, GOLD);
            c
        }
        kinds::LIGHT_CAVALRY => {
            // The scout's horse with a rider in the player colour and a
            // lance: the same silhouette as the scout, armed.
            let mut c = Canvas::new(56, 56, (28, 50));
            c.ellipse(28.0, 50.0, 19.0, 7.0, SHADOW);
            c.ellipse(28.0, 37.0, 18.0, 10.0, BLACK);
            c.ellipse(28.0, 37.0, 17.0, 9.0, HIDE);
            c.circle(28.0 + dx * 15.0, 37.0 + dy * 11.0, 5.0, BLACK);
            c.circle(28.0 + dx * 15.0, 37.0 + dy * 11.0, 4.0, BROWN_DARK);
            c.ellipse(28.0, 32.0, 8.0, 5.0, P_BASE);
            c.ellipse(28.0, 24.0, 5.0, 7.0, BLACK);
            c.ellipse(28.0, 24.0, 4.0, 6.0, P_BASE);
            c.ellipse(29.0, 22.0, 2.0, 4.0, P_LIGHT);
            c.circle(28.0, 16.0, 5.0, BLACK);
            c.circle(28.0, 16.0, 4.0, SKIN);
            shaft(
                &mut c,
                (28.0 + dx * 4.0, 24.0 + dy * 3.0),
                (dx, dy),
                weapon(14.0, 1.5, BROWN, GREY_LIGHT),
            );
            c
        }
        kinds::HEAVY_CAVALRY => {
            // A dark horse, a bronze-capped rider, a heavier lance.
            let mut c = horse_and_rider(dx, dy, BROWN_DARK, P_BASE);
            c.circle(28.0, 14.0, 4.0, BRONZE);
            shaft(
                &mut c,
                (28.0 + dx * 4.0, 24.0 + dy * 3.0),
                (dx, dy),
                weapon(16.0, 2.5, BROWN, GREY_LIGHT),
            );
            c
        }
        kinds::HORSE_ARCHER => {
            let mut c = horse_and_rider(dx, dy, HIDE, P_BASE);
            held_bow(&mut c, 36.0, 24.0);
            c
        }
        kinds::CHARIOT_ARCHER => {
            // A car on two wheels behind a horse, a bowman standing in it.
            let mut c = Canvas::new(64, 56, (32, 50));
            c.ellipse(32.0, 50.0, 24.0, 7.0, SHADOW);
            c.ellipse(32.0 + dx * 14.0, 38.0 + dy * 9.0, 12.0, 7.0, BLACK);
            c.ellipse(32.0 + dx * 14.0, 38.0 + dy * 9.0, 11.0, 6.0, HIDE);
            c.rect(22, 30, 18, 12, BLACK);
            c.rect(23, 31, 16, 10, P_DARK);
            c.circle(31.0, 44.0, 6.0, BLACK);
            c.circle(31.0, 44.0, 5.0, BROWN_DARK);
            c.ellipse(31.0, 24.0, 4.0, 6.0, BLACK);
            c.ellipse(31.0, 24.0, 3.0, 5.0, P_BASE);
            c.circle(31.0, 16.0, 4.0, BLACK);
            c.circle(31.0, 16.0, 3.0, SKIN);
            held_bow(&mut c, 37.0, 22.0);
            c
        }
        kinds::WAR_ELEPHANT => {
            // Grey and huge, a trunk toward the facing, a howdah of the
            // player colour.
            let mut c = Canvas::new(72, 72, (36, 64));
            c.ellipse(36.0, 64.0, 26.0, 9.0, SHADOW);
            for lx in [24.0, 32.0, 40.0, 48.0] {
                c.rect(lx as i32 - 3, 48, 6, 14, BLACK);
                c.rect(lx as i32 - 2, 49, 4, 12, GREY);
            }
            c.ellipse(36.0, 42.0, 24.0, 15.0, BLACK);
            c.ellipse(36.0, 42.0, 23.0, 14.0, GREY);
            let (hx, hy) = (36.0 + dx * 20.0, 38.0 + dy * 12.0);
            c.circle(hx, hy, 9.0, BLACK);
            c.circle(hx, hy, 8.0, GREY_LIGHT);
            c.line((hx, hy + 4.0), (hx + dx * 8.0, hy + 16.0), 4.0, BLACK);
            c.line((hx, hy + 4.0), (hx + dx * 8.0, hy + 16.0), 2.0, GREY_LIGHT);
            c.rect(28, 20, 16, 10, BLACK);
            c.rect(29, 21, 14, 8, P_BASE);
            c.circle(36.0, 14.0, 4.0, BLACK);
            c.circle(36.0, 14.0, 3.0, SKIN);
            c
        }
        kinds::STONE_THROWER | kinds::CATAPULT => engine(dx, dy, false),
        kinds::BALLISTA => engine(dx, dy, true),
        kinds::SCOUT => {
            let mut c = Canvas::new(56, 56, (28, 50));
            c.ellipse(28.0, 50.0, 19.0, 7.0, SHADOW);
            c.ellipse(28.0, 37.0, 18.0, 10.0, BLACK);
            c.ellipse(28.0, 37.0, 17.0, 9.0, BROWN);
            c.circle(28.0 + dx * 15.0, 37.0 + dy * 11.0, 5.0, BLACK);
            c.circle(28.0 + dx * 15.0, 37.0 + dy * 11.0, 4.0, BROWN_DARK);
            c.ellipse(28.0, 32.0, 8.0, 5.0, P_BASE);
            c.ellipse(28.0, 24.0, 5.0, 7.0, BLACK);
            c.ellipse(28.0, 24.0, 4.0, 6.0, P_LIGHT);
            c.circle(28.0, 16.0, 5.0, BLACK);
            c.circle(28.0, 16.0, 4.0, SKIN);
            c
        }
        kinds::GAZELLE => {
            let mut c = Canvas::new(40, 32, (20, 28));
            c.ellipse(20.0, 28.0, 12.0, 4.0, SHADOW);
            c.ellipse(20.0, 18.0, 13.0, 7.0, BLACK);
            c.ellipse(20.0, 18.0, 12.0, 6.0, HIDE);
            c.ellipse(20.0, 16.0, 6.0, 3.0, WHITE);
            c.circle(20.0 + dx * 11.0, 16.0 + dy * 9.0, 3.5, BLACK);
            c.circle(20.0 + dx * 11.0, 16.0 + dy * 9.0, 2.5, BROWN);
            c
        }
        kinds::TREE => {
            let mut c = Canvas::new(64, 64, (32, 58));
            c.ellipse(32.0, 58.0, 15.0, 6.0, SHADOW);
            c.rect(28, 32, 8, 27, BLACK);
            c.rect(29, 33, 6, 25, BROWN_DARK);
            c.circle(32.0, 28.0, 23.0, BLACK);
            c.circle(34.0, 30.0, 21.0, GREEN_DARK);
            c.circle(30.0, 26.0, 19.0, GREEN);
            c.circle(25.0, 20.0, 8.0, GREEN_LIGHT);
            c
        }
        kinds::BERRY_BUSH => {
            let mut c = Canvas::new(48, 40, (24, 34));
            c.ellipse(24.0, 34.0, 16.0, 5.0, SHADOW);
            c.ellipse(24.0, 22.0, 19.0, 13.0, BLACK);
            c.ellipse(24.0, 22.0, 18.0, 12.0, GREEN_DARK);
            c.ellipse(22.0, 20.0, 14.0, 9.0, GREEN);
            for (bx, by) in [
                (14.0, 20.0),
                (22.0, 15.0),
                (30.0, 21.0),
                (19.0, 27.0),
                (28.0, 28.0),
                (35.0, 26.0),
            ] {
                c.circle(bx, by, 2.2, RED);
            }
            c
        }
        kinds::GOLD_MINE | kinds::STONE_MINE => {
            let mut c = Canvas::new(64, 44, (32, 30));
            c.diamond(32.0, 30.0, 30.0, 14.0, SHADOW);
            c.convex(
                &[
                    (4.0, 30.0),
                    (20.0, 8.0),
                    (46.0, 6.0),
                    (60.0, 28.0),
                    (32.0, 42.0),
                ],
                BLACK,
            );
            c.convex(
                &[
                    (6.0, 30.0),
                    (21.0, 10.0),
                    (45.0, 8.0),
                    (58.0, 28.0),
                    (32.0, 40.0),
                ],
                GREY,
            );
            c.convex(
                &[(8.0, 29.0), (21.0, 11.0), (34.0, 12.0), (30.0, 30.0)],
                GREY_LIGHT,
            );
            c.convex(
                &[(34.0, 14.0), (45.0, 10.0), (56.0, 28.0), (36.0, 36.0)],
                GREY_DARK,
            );
            let (a, b) = if kind == kinds::GOLD_MINE {
                (GOLD, GOLD_LIGHT)
            } else {
                (GREY_LIGHT, WHITE)
            };
            for (fx, fy) in [
                (18.0, 24.0),
                (30.0, 18.0),
                (42.0, 26.0),
                (26.0, 33.0),
                (48.0, 16.0),
            ] {
                c.circle(fx, fy, 3.0, a);
                c.circle(fx - 1.0, fy - 1.0, 1.2, b);
            }
            c
        }
        kinds::TOWN_CENTER => building(192, 144, 3, 58.0, true, st),
        kinds::HOUSE => building(128, 96, 2, 34.0, false, st),
        kinds::STOREHOUSE => storehouse(age),
        kinds::FARM => farm(fp),
        kinds::BARRACKS => {
            let mut c = block(fp, 40.0, false, st);
            let (x, y) = wall_point(&c, fp, 0.55);
            c.circle(x, y - 22.0, 7.0, BLACK);
            c.circle(x, y - 22.0, 6.0, RED);
            c.circle(x, y - 22.0, 2.0, WHITE);
            c
        }
        kinds::ARCHERY_RANGE => {
            let mut c = block(fp, 30.0, false, st);
            let (x, y) = (c.w as f32 * 0.82, c.h as f32 - 14.0);
            c.circle(x, y, 8.0, BLACK);
            c.circle(x, y, 7.0, WHITE);
            c.circle(x, y, 5.0, RED);
            c.circle(x, y, 3.0, WHITE);
            c.circle(x, y, 1.2, RED);
            c
        }
        kinds::STABLE => {
            let mut c = block(fp, 28.0, false, st);
            let (x, y) = (c.w as f32 * 0.2, c.h as f32 - 16.0);
            c.ellipse(x, y, 13.0, 6.0, BLACK);
            c.ellipse(x, y, 12.0, 5.0, BROWN);
            c.circle(x + 12.0, y - 6.0, 4.0, BLACK);
            c.circle(x + 12.0, y - 6.0, 3.0, BROWN_DARK);
            c
        }
        kinds::MARKET => {
            let mut c = block(fp, 30.0, false, st);
            let (x, y) = wall_point(&c, fp, 0.5);
            for k in 0..6 {
                let idx = if k % 2 == 0 { RED } else { WHITE };
                c.rect(x as i32 - 15 + k * 5, y as i32 - 26, 5, 6, idx);
            }
            c.rect(x as i32 - 15, y as i32 - 27, 30, 1, BLACK);
            c
        }
        kinds::WATCH_TOWER => {
            let mut c = block(1, 70.0, false, st);
            let (cx, top) = (c.w as f32 / 2.0, c.h as f32 - 16.0 - 70.0);
            for k in [-16.0, -6.0, 4.0, 14.0] {
                c.rect((cx + k) as i32, (top - 20.0) as i32, 3, 7, st.wall_dark);
            }
            c
        }
        kinds::TEMPLE => {
            let mut c = block(fp, 36.0, false, st);
            let (x, y) = wall_point(&c, fp, 0.5);
            for k in 0..4 {
                let px = x as i32 - 18 + k * 12;
                c.rect(px, y as i32 - 32, 4, 30, BLACK);
                c.rect(px + 1, y as i32 - 31, 2, 28, LINEN);
            }
            c
        }
        kinds::ACADEMY => {
            let mut c = block(fp, 34.0, false, st);
            let (x, y) = wall_point(&c, fp, 0.5);
            c.rect(x as i32 - 20, y as i32 - 4, 40, 3, GREY_LIGHT);
            c.rect(x as i32 - 24, y as i32 - 1, 48, 3, GREY);
            c
        }
        kinds::SIEGE_WORKSHOP => {
            let mut c = block(fp, 30.0, false, st);
            let (x, y) = (c.w as f32 * 0.2, c.h as f32 - 18.0);
            c.circle(x, y, 9.0, BLACK);
            c.circle(x, y, 7.0, BROWN);
            c.rect(x as i32 - 7, y as i32 - 1, 14, 2, BLACK);
            c.rect(x as i32 - 1, y as i32 - 7, 2, 14, BLACK);
            c.circle(x, y, 2.0, BLACK);
            c
        }
        kinds::GOVERNMENT_CENTRE => {
            let mut c = block(fp, 44.0, true, st);
            let (x, y) = wall_point(&c, fp, 0.5);
            c.rect(x as i32 - 12, y as i32 - 40, 24, 3, GOLD);
            c
        }
        kinds::WONDER => {
            // Three tiers stepping up from a wide base, a gold capstone.
            let mut c = block(fp, 48.0, true, st);
            let cx = c.w as f32 / 2.0;
            let top = c.h as f32 - fp as f32 * iso::TILE_H / 2.0 - 48.0;
            for (k, (hw, rise)) in [(110.0f32, 30.0f32), (70.0, 26.0), (34.0, 22.0)]
                .into_iter()
                .enumerate()
            {
                let base = top - k as f32 * 26.0;
                let hh = hw / 2.0;
                c.convex(
                    &[
                        (cx - hw, base),
                        (cx, base + hh),
                        (cx, base + hh - rise),
                        (cx - hw, base - rise),
                    ],
                    LIMESTONE,
                );
                c.convex(
                    &[
                        (cx, base + hh),
                        (cx + hw, base),
                        (cx + hw, base - rise),
                        (cx, base + hh - rise),
                    ],
                    LIMESTONE_DARK,
                );
                c.diamond(cx, base - rise, hw, hh, SAND);
            }
            c.diamond(cx, top - 3.0 * 26.0 + 4.0, 12.0, 6.0, GOLD);
            c.rect(
                cx as i32 - 1,
                (top - 3.0 * 26.0 - 22.0) as i32,
                2,
                22,
                BLACK,
            );
            c.rect(
                cx as i32 + 1,
                (top - 3.0 * 26.0 - 22.0) as i32,
                12,
                7,
                P_BASE,
            );
            c
        }
        kinds::RELIC => {
            // A small gilded casket on its stand.
            let mut c = Canvas::new(32, 32, (16, 26));
            c.diamond(16.0, 26.0, 12.0, 6.0, SHADOW);
            c.rect(8, 14, 16, 11, BLACK);
            c.rect(9, 15, 14, 9, GOLD_DARK);
            c.rect(9, 15, 14, 3, GOLD);
            c.rect(7, 11, 18, 4, BLACK);
            c.rect(8, 12, 16, 2, GOLD_LIGHT);
            c.rect(15, 5, 2, 8, BLACK);
            c.rect(12, 7, 8, 2, BLACK);
            c
        }
        kinds::DOCK => {
            // A deck of planks on posts, standing in the water, a bollard
            // at each outer corner and a pennant of the player colour.
            let (w, h) = (64 * fp, 32 * fp + 20);
            let cx = w as f32 / 2.0;
            let cy = h as f32 - 16.0 * fp as f32;
            let mut c = Canvas::new(w, h, (cx as i16, cy as i16));
            let (hw, hh) = (cx - 2.0, 16.0 * fp as f32 - 2.0);
            for (px, py) in [
                (cx - hw + 6.0, cy),
                (cx + hw - 6.0, cy),
                (cx, cy + hh - 4.0),
            ] {
                c.rect(px as i32 - 2, py as i32 - 6, 4, 10, BROWN_DARK);
            }
            c.diamond(cx, cy - 6.0, hw, hh, BLACK);
            c.diamond(cx, cy - 6.0, hw - 1.0, hh - 1.0, BROWN);
            for k in 1..(4 * fp as i32) {
                let t = k as f32 / (4.0 * fp as f32);
                let (sx, sy) = (cx - hw + t * hw, cy - 6.0 + t * hh);
                c.line((sx, sy), (sx + hw, sy - hh), 1.0, BROWN_DARK);
            }
            c.rect(cx as i32 - 1, (cy - hh - 26.0) as i32, 2, 22, BLACK);
            c.rect(cx as i32 + 1, (cy - hh - 26.0) as i32, 10, 6, P_BASE);
            c
        }
        kinds::FISHING_BOAT => {
            // A small hull with a mast and a sail of the player colour.
            let mut c = Canvas::new(48, 44, (24, 36));
            c.ellipse(24.0, 37.0, 18.0, 6.0, SHADOW);
            c.ellipse(24.0 + dx * 2.0, 32.0, 16.0, 7.0, BLACK);
            c.ellipse(24.0 + dx * 2.0, 31.0, 15.0, 6.0, BROWN);
            c.ellipse(24.0 + dx * 2.0, 30.0, 12.0, 3.0, BROWN_DARK);
            c.rect(23, 8, 2, 22, BLACK);
            c.convex(&[(25.0, 9.0), (36.0, 22.0), (25.0, 24.0)], P_BASE);
            c.circle(18.0 - dx * 6.0, 28.0, 3.0, SKIN);
            c
        }
        kinds::ARCHER_SHIP | kinds::WAR_GALLEY | kinds::CATAPULT_SHIP => {
            // A long hull, a square sail of the player colour, and its
            // weapon: a row of archers' heads, or a catapult's arm.
            let big = kind != kinds::ARCHER_SHIP;
            let (hw, w) = if big { (24.0, 64) } else { (19.0, 56) };
            let cx = w as f32 / 2.0;
            let mut c = Canvas::new(w, 56, (cx as i16, 46));
            c.ellipse(cx, 47.0, hw + 2.0, 7.0, SHADOW);
            c.ellipse(cx + dx * 3.0, 41.0, hw, 8.0, BLACK);
            c.ellipse(cx + dx * 3.0, 40.0, hw - 1.0, 7.0, BROWN_DARK);
            c.ellipse(cx + dx * 3.0, 38.0, hw - 4.0, 3.0, BROWN);
            c.rect(cx as i32 - 1, 8, 2, 30, BLACK);
            c.rect(cx as i32 - 10, 10, 20, 14, BLACK);
            c.rect(cx as i32 - 9, 11, 18, 12, P_BASE);
            if kind == kinds::CATAPULT_SHIP {
                c.line((cx - 12.0, 36.0), (cx - 2.0, 24.0), 3.0, BLACK);
                c.line((cx - 12.0, 36.0), (cx - 2.0, 24.0), 1.5, BROWN);
            } else {
                for k in 0..if big { 4 } else { 3 } {
                    c.circle(cx - hw + 10.0 + k as f32 * 8.0, 34.0, 3.0, SKIN);
                }
            }
            c
        }
        kinds::TRANSPORT | kinds::TRADE_BOAT => {
            // A broad hull with a sail of the player colour: open benches
            // for a transport, bales of goods for a trade boat.
            let mut c = Canvas::new(60, 52, (30, 42));
            c.ellipse(30.0, 43.0, 25.0, 8.0, SHADOW);
            c.ellipse(30.0 + dx * 3.0, 37.0, 23.0, 9.0, BLACK);
            c.ellipse(30.0 + dx * 3.0, 36.0, 22.0, 8.0, BROWN);
            c.ellipse(30.0 + dx * 3.0, 34.0, 18.0, 4.0, BROWN_DARK);
            c.rect(29, 6, 2, 28, BLACK);
            c.rect(20, 8, 20, 13, BLACK);
            c.rect(21, 9, 18, 11, P_BASE);
            if kind == kinds::TRADE_BOAT {
                for k in 0..3 {
                    let x = 16 + k * 10;
                    c.rect(x, 28, 8, 6, BLACK);
                    c.rect(x + 1, 29, 6, 4, TAN);
                }
            } else {
                for k in 0..4 {
                    c.rect(14 + k * 9, 33, 6, 2, BROWN_DARK);
                }
            }
            c
        }
        kinds::FISH => {
            // Two fish under rippled water.
            let mut c = Canvas::new(32, 24, (16, 18));
            c.ellipse(16.0, 18.0, 13.0, 5.0, SHADOW);
            c.ellipse(11.0, 16.0, 6.0, 2.5, LIMESTONE_DARK);
            c.convex(&[(5.0, 16.0), (2.0, 13.0), (2.0, 19.0)], LIMESTONE_DARK);
            c.ellipse(21.0, 19.0, 6.0, 2.5, LIMESTONE);
            c.convex(&[(27.0, 19.0), (30.0, 16.0), (30.0, 22.0)], LIMESTONE);
            c
        }
        kinds::PALISADE_WALL => palisade(),
        kinds::STONE_WALL => stone_wall(),
        kinds::GATE => gate(false),
        _ => {
            let mut c = Canvas::new(32, 32, (16, 28));
            c.diamond(16.0, 28.0, 14.0, 7.0, SHADOW);
            c.rect(8, 6, 16, 22, BLACK);
            c.rect(9, 7, 14, 20, P_BASE);
            c
        }
    }
}

/// A one-tile wall segment: a low block filling the tile, `rise` high, in
/// two materials, with a player-colour pennant so an owner can be told.
fn segment(rise: f32, lit: u8, dark: u8, cap: u8) -> Canvas {
    let (w, h) = (64, 32 + rise as u32 + 4);
    let cx = 32.0;
    let base_cy = h as f32 - 16.0;
    let mut c = Canvas::new(w, h, (cx as i16, base_cy as i16));
    let (hw, hh) = (31.0, 15.0);
    c.diamond(cx, base_cy, hw, hh, BLACK);
    let inset = 0.9;
    let (bl, bb, br) = (
        (cx - hw * inset, base_cy),
        (cx, base_cy + hh * inset),
        (cx + hw * inset, base_cy),
    );
    let up = |p: (f32, f32), d: f32| (p.0, p.1 - d);
    c.convex(&[bl, bb, up(bb, rise), up(bl, rise)], BLACK);
    c.convex(&[bb, br, up(br, rise), up(bb, rise)], BLACK);
    c.convex(
        &[
            up(bl, 1.0),
            up(bb, 1.0),
            up(bb, rise - 1.0),
            up(bl, rise - 1.0),
        ],
        lit,
    );
    c.convex(
        &[
            up(bb, 1.0),
            up(br, 1.0),
            up(br, rise - 1.0),
            up(bb, rise - 1.0),
        ],
        dark,
    );
    let top = base_cy - rise;
    c.diamond(cx, top, hw * inset + 1.0, hh * inset + 1.0, BLACK);
    c.diamond(cx, top, hw * inset, hh * inset, cap);
    c.rect(cx as i32 - 1, (top - 10.0) as i32, 2, 10, BLACK);
    c.rect(cx as i32 + 1, (top - 10.0) as i32, 6, 4, P_BASE);
    c
}

/// Sharpened timber, lashed: uprights along the top edge.
fn palisade() -> Canvas {
    let mut c = segment(22.0, BROWN, BROWN_DARK, BROWN_DARK);
    let top = c.h as f32 - 16.0 - 22.0;
    for k in 0..5 {
        let x = 12 + k * 10;
        c.rect(x, (top - 6.0) as i32, 3, 8, BLACK);
        c.rect(x + 1, (top - 5.0) as i32, 1, 6, TAN);
    }
    c
}

/// Dressed stone, with a course line.
fn stone_wall() -> Canvas {
    let mut c = segment(26.0, LIMESTONE, LIMESTONE_DARK, GREY_LIGHT);
    let base_cy = c.h as f32 - 16.0;
    for k in 0..3 {
        let y = (base_cy - 6.0 - k as f32 * 8.0) as i32;
        c.rect(6, y, 52, 1, GREY_DARK);
    }
    c
}

/// A gate: a stone segment with an arch, the doors shut or swung open.
fn gate(open: bool) -> Canvas {
    let mut c = segment(30.0, LIMESTONE, LIMESTONE_DARK, GREY_LIGHT);
    let base_cy = c.h as f32 - 16.0;
    let (cx, cy) = (32.0, base_cy + 6.0);
    // The opening, through the front faces.
    c.convex(
        &[
            (cx - 9.0, cy - 2.0),
            (cx + 9.0, cy - 2.0),
            (cx + 9.0, cy - 22.0),
            (cx - 9.0, cy - 22.0),
        ],
        BLACK,
    );
    if open {
        c.convex(
            &[
                (cx - 8.0, cy - 3.0),
                (cx + 8.0, cy - 3.0),
                (cx + 8.0, cy - 21.0),
                (cx - 8.0, cy - 21.0),
            ],
            SAND,
        );
        // Doors swung back against the posts.
        c.rect(cx as i32 - 11, (cy - 22.0) as i32, 3, 20, BROWN_DARK);
        c.rect(cx as i32 + 8, (cy - 22.0) as i32, 3, 20, BROWN_DARK);
    } else {
        c.convex(
            &[
                (cx - 8.0, cy - 3.0),
                (cx - 1.0, cy - 3.0),
                (cx - 1.0, cy - 21.0),
                (cx - 8.0, cy - 21.0),
            ],
            BROWN,
        );
        c.convex(
            &[
                (cx + 1.0, cy - 3.0),
                (cx + 8.0, cy - 3.0),
                (cx + 8.0, cy - 21.0),
                (cx + 1.0, cy - 21.0),
            ],
            BROWN_DARK,
        );
        c.rect(cx as i32 - 7, (cy - 14.0) as i32, 14, 1, IRON_DARK);
    }
    c
}

/// Rubble over a footprint: a scatter of broken stone and charred timber
/// on a dust-coloured ground, no taller than a unit's knee.
fn draw_rubble(fp: u32) -> Canvas {
    let (w, h) = (64 * fp, 32 * fp + 12);
    let cx = w as f32 / 2.0;
    let cy = h as f32 - 16.0 * fp as f32;
    let mut c = Canvas::new(w, h, (cx as i16, cy as i16));
    let (hw, hh) = (cx - 1.0, 16.0 * fp as f32 - 1.0);
    c.diamond(cx, cy, hw, hh, SHADOW);
    c.diamond(cx, cy, hw - 3.0, hh - 2.0, DIRT);
    // Heaps, placed by a fixed pattern so every footprint reads the same.
    let heaps = [
        (0.0, 0.0, 9.0, 5.0, GREY),
        (-0.45, -0.1, 6.0, 3.0, GREY_DARK),
        (0.4, 0.15, 7.0, 4.0, GREY_LIGHT),
        (-0.15, 0.4, 5.0, 3.0, BROWN_DARK),
        (0.2, -0.45, 6.0, 3.0, GREY),
        (-0.5, 0.3, 4.0, 2.0, GREY_DARK),
        (0.55, -0.2, 5.0, 3.0, BROWN_DARK),
    ];
    for (u, v, rx, ry, idx) in heaps {
        let x = cx + u * hw * 0.9;
        let y = cy + v * hh * 0.9;
        c.ellipse(
            x,
            y,
            rx * fp as f32 * 0.7 + 1.0,
            ry * fp as f32 * 0.7 + 1.0,
            BLACK,
        );
        c.ellipse(x, y - 1.0, rx * fp as f32 * 0.7, ry * fp as f32 * 0.7, idx);
    }
    c
}

/// A point on the right-hand (door-side) wall of a `block` building, `t`
/// of the way along it, at ground level.
fn wall_point(c: &Canvas, fp: u32, t: f32) -> (f32, f32) {
    let cx = c.w as f32 / 2.0;
    let base_cy = c.h as f32 - fp as f32 * iso::TILE_H / 2.0;
    let hw = fp as f32 * iso::TILE_W / 2.0 - 1.0;
    let hh = fp as f32 * iso::TILE_H / 2.0 - 1.0;
    let inset = 0.8;
    let bb = (cx, base_cy + hh * inset);
    let br = (cx + hw * inset, base_cy);
    (bb.0 + (br.0 - bb.0) * t, bb.1 + (br.1 - bb.1) * t)
}

/// A `building` sized from its footprint rather than by hand.
fn block(fp: u32, rise: f32, flag: bool, st: Style) -> Canvas {
    let hh = fp as f32 * iso::TILE_H / 2.0 - 1.0;
    let above = (hh * 0.8).max(if flag { 30.0 } else { 0.0 });
    let w = fp * iso::TILE_W as u32;
    let h = (fp as f32 * iso::TILE_H / 2.0 + rise + above + 2.0).ceil() as u32;
    building(w, h, fp, rise, flag, st)
}

/// A field: tilled earth in furrows, with a row of sprouts. No walls, no
/// age variants, and no player colour but the boundary stakes.
fn farm(fp: u32) -> Canvas {
    let (w, h) = (64 * fp, 32 * fp + 8);
    let cx = w as f32 / 2.0;
    let cy = h as f32 - 16.0 * fp as f32;
    let mut c = Canvas::new(w, h, (cx as i16, cy as i16));
    let (hw, hh) = (cx - 1.0, 16.0 * fp as f32 - 1.0);
    c.diamond(cx, cy, hw, hh, BLACK);
    c.diamond(cx, cy, hw - 1.0, hh - 1.0, DIRT);
    // Furrows run parallel to the left-top edge; a rhombus makes each one
    // exactly one edge-vector long.
    let (lx, ly) = (cx - hw, cy);
    for k in 1..(3 * fp as i32) {
        let t = k as f32 / (3.0 * fp as f32);
        let (sx, sy) = (lx + t * hw, ly + t * hh);
        c.convex(
            &[
                (sx + 2.0, sy),
                (sx + hw - 2.0, sy - hh),
                (sx + hw - 2.0, sy - hh + 2.0),
                (sx + 2.0, sy + 2.0),
            ],
            DIRT_DARK,
        );
        for j in 1..8 {
            let u = j as f32 / 8.0;
            c.circle(sx + u * hw, sy - u * hh - 1.0, 1.5, GREEN);
        }
    }
    for (px, py) in [
        (cx, cy - hh + 2.0),
        (cx + hw - 3.0, cy),
        (cx, cy + hh - 2.0),
        (cx - hw + 3.0, cy),
    ] {
        c.rect(px as i32 - 1, py as i32 - 8, 3, 9, BLACK);
        c.rect(px as i32, py as i32 - 7, 1, 7, P_BASE);
    }
    c
}

/// The storehouse: a low, wide shed with a thatched roof and a player-colour
/// banner, so it reads as "goods go here" rather than "people live here".
fn storehouse(age: u8) -> Canvas {
    let (wall_l, wall_r, roof) = match age {
        0 => (TAN, BROWN, BROWN),
        1 => (MUDBRICK, MUDBRICK_DARK, THATCH),
        2 => (LIMESTONE, LIMESTONE_DARK, GREY),
        _ => (GREY_LIGHT, GREY_DARK, IRON_DARK),
    };
    let (w, h) = (128, 80);
    let cx = 64.0;
    let base_cy = h as f32 - 32.0;
    let mut c = Canvas::new(w, h, (cx as i16, base_cy as i16));
    c.diamond(cx, base_cy, 63.0, 31.0, BLACK);
    c.diamond(cx, base_cy, 62.0, 30.0, SAND);
    let rise = 18.0;
    let inset = 0.85;
    let (bl, bb, br) = (
        (cx - 63.0 * inset, base_cy),
        (cx, base_cy + 31.0 * inset),
        (cx + 63.0 * inset, base_cy),
    );
    let up = |p: (f32, f32), d: f32| (p.0, p.1 - d);
    c.convex(&[bl, bb, up(bb, rise), up(bl, rise)], BLACK);
    c.convex(&[bb, br, up(br, rise), up(bb, rise)], BLACK);
    c.convex(
        &[
            up(bl, 1.0),
            up(bb, 1.0),
            up(bb, rise - 1.0),
            up(bl, rise - 1.0),
        ],
        wall_l,
    );
    c.convex(
        &[
            up(bb, 1.0),
            up(br, 1.0),
            up(br, rise - 1.0),
            up(bb, rise - 1.0),
        ],
        wall_r,
    );
    // Thatch: a diamond roof in browns with a ridge.
    let roof_cy = base_cy - rise;
    c.diamond(cx, roof_cy, 63.0 * inset + 1.0, 31.0 * inset + 1.0, BLACK);
    c.diamond(cx, roof_cy, 63.0 * inset, 31.0 * inset, roof);
    c.diamond(cx - 12.0, roof_cy - 6.0, 30.0, 14.0, TAN);
    c.rect(
        cx as i32 - 1,
        (roof_cy - 31.0 * inset) as i32,
        2,
        (31.0 * inset * 2.0) as i32,
        BROWN_DARK,
    );
    // Sacks and a banner.
    c.ellipse(cx - 30.0, base_cy + 6.0, 7.0, 4.0, BLACK);
    c.ellipse(cx - 30.0, base_cy + 5.0, 6.0, 3.0, GOLD_DARK);
    c.ellipse(cx - 18.0, base_cy + 12.0, 7.0, 4.0, BLACK);
    c.ellipse(cx - 18.0, base_cy + 11.0, 6.0, 3.0, TAN);
    c.rect(cx as i32 + 30, roof_cy as i32 - 22, 2, 30, BLACK);
    c.convex(
        &[
            (cx + 32.0, roof_cy - 22.0),
            (cx + 46.0, roof_cy - 18.0),
            (cx + 32.0, roof_cy - 12.0),
        ],
        BLACK,
    );
    c.convex(
        &[
            (cx + 33.0, roof_cy - 21.0),
            (cx + 43.0, roof_cy - 18.0),
            (cx + 33.0, roof_cy - 14.0),
        ],
        P_BASE,
    );
    c
}

/// A construction site: the footprint pegged out, with corner posts.
fn site(fp: u32) -> Canvas {
    let (w, h) = (64 * fp, 32 * fp + 20);
    let cx = w as f32 / 2.0;
    let base_cy = h as f32 - 16.0 * fp as f32;
    let mut c = Canvas::new(w, h, (cx as i16, base_cy as i16));
    let (hw, hh) = (cx - 1.0, 16.0 * fp as f32 - 1.0);
    c.diamond(cx, base_cy, hw, hh, BLACK);
    c.diamond(cx, base_cy, hw - 1.0, hh - 1.0, BROWN_DARK);
    c.diamond(cx, base_cy, hw - 4.0, hh - 3.0, TAN);
    for (px, py) in [
        (cx, base_cy - hh + 4.0),
        (cx + hw - 6.0, base_cy),
        (cx, base_cy + hh - 4.0),
        (cx - hw + 6.0, base_cy),
    ] {
        c.rect(px as i32 - 2, py as i32 - 18, 4, 20, BLACK);
        c.rect(px as i32 - 1, py as i32 - 17, 2, 18, BROWN);
    }
    c
}

/// A block building: a footprint diamond, two shaded walls, a player-colour
/// roof diamond, and a door. `rise` is wall height in px; `st` picks the
/// wall materials for the owner's age.
fn building(w: u32, h: u32, footprint: u32, rise: f32, flag: bool, st: Style) -> Canvas {
    let cx = w as f32 / 2.0;
    let base_cy = h as f32 - footprint as f32 * iso::TILE_H / 2.0;
    let hw = footprint as f32 * iso::TILE_W / 2.0 - 1.0;
    let hh = footprint as f32 * iso::TILE_H / 2.0 - 1.0;
    let mut c = Canvas::new(w, h, (cx as i16, base_cy as i16));
    // Footprint on the ground.
    c.diamond(cx, base_cy, hw, hh, BLACK);
    c.diamond(cx, base_cy, hw - 1.0, hh - 1.0, TAN);
    // Walls rise from the left, bottom and right base corners; the building
    // block is inset a little from the footprint.
    let inset = 0.8;
    let (bl, bb, br) = (
        (cx - hw * inset, base_cy),
        (cx, base_cy + hh * inset),
        (cx + hw * inset, base_cy),
    );
    let up = |p: (f32, f32)| (p.0, p.1 - rise);
    c.convex(&[bl, bb, up(bb), up(bl)], BLACK);
    c.convex(&[bb, br, up(br), up(bb)], BLACK);
    let ins = |p: (f32, f32), d: f32| (p.0, p.1 - d);
    c.convex(
        &[
            ins(bl, 1.0),
            ins(bb, 1.0),
            ins(up(bb), -1.0),
            ins(up(bl), -1.0),
        ],
        st.wall,
    );
    c.convex(
        &[
            ins(bb, 1.0),
            ins(br, 1.0),
            ins(up(br), -1.0),
            ins(up(bb), -1.0),
        ],
        st.wall_dark,
    );
    // Roof.
    let roof_cy = base_cy - rise;
    c.diamond(cx, roof_cy, hw * inset + 1.0, hh * inset + 1.0, BLACK);
    c.diamond(cx, roof_cy, hw * inset, hh * inset, P_BASE);
    if let Some(trim) = st.trim {
        // A band along the eaves, in the age's material.
        c.diamond(cx, roof_cy, hw * inset, hh * inset, trim);
        c.diamond(cx, roof_cy, hw * inset - 4.0, hh * inset - 2.0, P_BASE);
    }
    c.diamond(
        cx - hw * inset * 0.25,
        roof_cy - hh * inset * 0.25,
        hw * inset * 0.45,
        hh * inset * 0.45,
        P_LIGHT,
    );
    // Door on the right-hand wall.
    let (dx, dy) = ((bb.0 + br.0) * 0.5, (bb.1 + br.1) * 0.5);
    c.convex(
        &[
            (dx - 5.0, dy - 2.0),
            (dx + 5.0, dy - 7.0),
            (dx + 5.0, dy - 7.0 - rise * 0.45),
            (dx - 5.0, dy - 2.0 - rise * 0.45),
        ],
        BLACK,
    );
    if flag {
        // Pole rises from the roof centre; the canvas is sized so it fits.
        let top = roof_cy - 30.0;
        c.rect(cx as i32 - 1, top as i32, 3, 30, BLACK);
        c.convex(
            &[
                (cx + 2.0, top),
                (cx + 20.0, top + 5.0),
                (cx + 2.0, top + 11.0),
            ],
            BLACK,
        );
        c.convex(
            &[
                (cx + 3.0, top + 1.0),
                (cx + 17.0, top + 5.0),
                (cx + 3.0, top + 9.0),
            ],
            P_LIGHT,
        );
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirror_mapping_covers_all_eight_facings() {
        for f in 0..8u8 {
            let (src, flip) = source_facing(f);
            assert!(
                AUTHORED.contains(&src),
                "facing {f} maps to unauthored {src}"
            );
            assert_eq!(flip, matches!(f, 0 | 6 | 7));
        }
        assert_eq!(source_facing(0), (2, true));
        assert_eq!(source_facing(7), (3, true));
        assert_eq!(source_facing(6), (4, true));
    }

    #[test]
    fn placeholder_atlas_has_every_kind_at_spec_sizes() {
        let a = Atlas::placeholder();
        assert_eq!(a.width, ATLAS_WIDTH);
        assert!(a.height <= 1024, "placeholder atlas too tall: {}", a.height);
        for k in kinds::all() {
            for f in 0..8u8 {
                let (frame, flip) = a
                    .frame(k.id, f)
                    .unwrap_or_else(|| panic!("no frame for {}", k.name));
                assert_eq!(frame.kind, k.id);
                if k.mobile {
                    assert_eq!(flip, matches!(f, 0 | 6 | 7));
                } else {
                    assert!(!flip);
                }
                assert!(frame.anchor_x >= 0 && (frame.anchor_x as u16) < frame.w);
                assert!(frame.anchor_y >= 0 && (frame.anchor_y as u16) <= frame.h);
            }
        }
        let (tc, _) = a.frame(kinds::TOWN_CENTER, 0).unwrap();
        assert_eq!((tc.w, tc.h), (192, 144));
        assert_eq!(
            (tc.anchor_x, tc.anchor_y),
            (96, 96),
            "anchor is the footprint centre"
        );
        let (v, _) = a.frame(kinds::VILLAGER, 1).unwrap();
        assert_eq!((v.w, v.h), (40, 48));
        assert!(a.frame(9999, 0).is_none());
    }

    #[test]
    fn frames_do_not_overlap_and_contain_paint() {
        let a = Atlas::placeholder();
        let frames = a.frames();
        for (i, f) in frames.iter().enumerate() {
            let painted = (0..f.h as u32)
                .flat_map(|y| (0..f.w as u32).map(move |x| (x, y)))
                .filter(|&(x, y)| a.index_at(f.page, f.x as u32 + x, f.y as u32 + y) != 0)
                .count();
            if f.kind < UI_RING && f.scale == 1 {
                assert!(
                    painted > (f.w as usize * f.h as usize) / 8,
                    "frame {i} ({}) is nearly empty",
                    f.kind
                );
            } else {
                let space = UI_GLYPH + 36;
                let dark_space = UI_GLYPH_DARK + 36;
                let gold_space = UI_GLYPH_GOLD + 36;
                assert!(
                    painted > 0 || f.kind == space || f.kind == dark_space || f.kind == gold_space,
                    "UI frame {i} ({}) is empty",
                    f.kind
                );
            }
            for g in &frames[i + 1..] {
                let disjoint =
                    f.x + f.w <= g.x || g.x + g.w <= f.x || f.y + f.h <= g.y || g.y + g.h <= f.y;
                assert!(disjoint, "frames overlap: {f:?} {g:?}");
            }
        }
    }

    #[test]
    fn ui_frames_exist() {
        let a = Atlas::placeholder();
        assert_eq!(a.solid(BLACK).w, 4);
        assert!(
            a.glyph('A', false).is_some()
                && a.glyph('7', true).is_some()
                && a.glyph('#', false).is_none()
        );
        let (gw, gh) = (
            a.glyph('A', false).unwrap().w,
            a.glyph('A', false).unwrap().h,
        );
        assert_eq!((gw as u32, gh as u32), (font::GLYPH_W, font::GLYPH_H));
        assert_eq!(a.ring(0).unwrap().w, 40);
        assert_eq!(a.ring(3).unwrap().w, 200);
        assert_eq!(a.footprint(2, true).unwrap().w, 128);
        assert!(a.footprint(2, false).is_some());
        assert_eq!(a.site(3).unwrap().w, 192);
        assert_eq!(a.rubble(3).unwrap().w, 192);
        assert!(
            a.frame_at(kinds::GATE, 0, Anim::Work, 0).is_some(),
            "the gate opens"
        );
        assert!(a.frame(kinds::PALISADE_WALL, 0).is_some());
        assert_eq!(
            a.frame(kinds::STOREHOUSE, 0).unwrap().0.w,
            128,
            "storehouse has its own sprite"
        );
        // A glyph is drawn in its colour only.
        let g = a.glyph('I', false).unwrap();
        let mut seen = std::collections::HashSet::new();
        for y in 0..g.h as u32 {
            for x in 0..g.w as u32 {
                seen.insert(a.index_at(g.page, g.x as u32 + x, g.y as u32 + y));
            }
        }
        assert_eq!(seen, [TRANSPARENT, WHITE].into_iter().collect());
    }

    #[test]
    fn frames_that_do_not_fit_a_page_go_on_the_next() {
        // 10 x 10 frames on 32 x 24 pages: three to a shelf (a pixel apart),
        // two shelves to a page, so eight frames fill a page and a third.
        let entries = (0..8)
            .map(|k| {
                let mut canvas = Canvas::new(10, 10, (5, 9));
                canvas.set(0, 0, 7 + k as u8);
                Entry {
                    kind: k,
                    facing: 0,
                    anim: Anim::Idle,
                    index: 0,
                    scale: 1,
                    canvas,
                }
            })
            .collect();
        let a = pack(entries, 32, 24);
        assert_eq!((a.pages, a.height), (2, 24));
        assert_eq!(a.indices.len(), 32 * 24 * 2);
        assert_eq!(a.frames().iter().filter(|f| f.page == 1).count(), 2);
        for f in a.frames() {
            assert_eq!(a.index_at(f.page, f.x as u32, f.y as u32), 7 + f.kind as u8);
        }
        // One page is only as tall as it needs.
        let one = pack(
            vec![Entry {
                kind: 0,
                facing: 0,
                anim: Anim::Idle,
                index: 0,
                scale: 1,
                canvas: Canvas::new(10, 10, (5, 9)),
            }],
            32,
            24,
        );
        assert_eq!((one.pages, one.height), (1, 16));
    }

    /// A colour set replaces the indexed set of its name: its frames go on
    /// a colour page, trimmed to what they cover (a shadow included) with
    /// the anchor moved by the trim, the mask beside them. The kind's
    /// indexed sets of later ages go too (`docs/look/buildings.md`).
    #[test]
    fn a_colour_set_replaces_the_indexed_set_of_its_name() {
        use crate::sheets::fixture;
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sprites");
        let (mut sheets, _) = crate::sheets::load_all(&dir);
        let indexed = Atlas::with_sheets(&sheets);
        assert_eq!(indexed.colour_pages, 0);
        assert!(indexed.colour.is_empty() && indexed.mask.is_empty());
        let (old, _) = indexed.frame(kinds::HOUSE, 0).unwrap();
        assert_eq!(old.page & COLOUR_PAGE, 0);

        sheets.push(fixture::house("atlas"));
        let a = Atlas::with_sheets(&sheets);
        assert_eq!(
            a.loaded_sets.iter().filter(|s| *s == "house").count(),
            1,
            "the indexed house is replaced, not drawn as well"
        );
        assert_eq!(a.colour_pages, 1);
        let area = (a.colour_width * a.colour_height) as usize;
        assert_eq!(a.colour.len(), area * 4);
        assert_eq!(a.mask.len(), area);
        let (f, flip) = a.frame(kinds::HOUSE, 3).unwrap();
        assert!(!flip);
        assert_eq!(f.page, COLOUR_PAGE);
        // The 4 x 2 block at (2, 2) of the 8 x 6 cell, anchored at (4, 5).
        assert_eq!((f.w, f.h, f.scale), (4, 2, 2));
        assert_eq!((f.anchor_x, f.anchor_y), (2, 3));
        let (x, y) = (f.x as u32, f.y as u32);
        assert_eq!(a.rgba_at(f.page, x, y), fixture::CLOTH);
        assert_eq!(a.rgba_at(f.page, x + 2, y), fixture::SHADOW);
        assert_eq!(a.rgba_at(f.page, x, y + 1), fixture::GREEN);
        assert_eq!(a.mask_at(f.page, x, y), 255);
        assert_eq!(a.mask_at(f.page, x + 3, y), 128);
        assert_eq!(a.mask_at(f.page, x + 1, y), 0);
        assert_eq!(a.index_at(f.page, x, y), 0, "no index on a colour page");
        assert_eq!(a.rgba_at(0, x, y), [0; 4], "no colour on an indexed page");
        // Picking takes the thing and not its shadow.
        assert!(a.solid_at(f.page, x, y));
        assert!(!a.solid_at(f.page, x + 2, y));
        // The later ages are the colour set's too, not the indexed sets'.
        assert_eq!(a.variant(kinds::HOUSE, 2, 0), kinds::HOUSE);
        let (bronze, _) = a.frame(a.variant(kinds::HOUSE, 2, 0), 0).unwrap();
        assert_eq!(bronze.page, COLOUR_PAGE);
        // The indexed pages are as wide as they were, and no more of them:
        // the house's later ages have left them.
        assert_eq!(a.width, indexed.width);
        assert!(a.pages <= indexed.pages);
    }

    /// Colour pages are sized by their own frames, whatever the indexed
    /// pages are: a power of two wide, about square, a multiple of 64 tall;
    /// all alike, and the indexed page untouched.
    #[test]
    fn colour_pages_are_sized_by_their_own_frames() {
        let mut canvas = Canvas::new(10, 10, (5, 9));
        canvas.set(0, 0, 7);
        let mut a = pack(
            vec![Entry {
                kind: 1,
                facing: 0,
                anim: Anim::Idle,
                index: 0,
                scale: 1,
                canvas,
            }],
            32,
            64,
        );
        assert_eq!((a.width, a.height), (32, 16));
        let mut c = ColourCanvas::new(8, 20, (4, 19));
        c.rgba[..4].copy_from_slice(&[1, 2, 3, 4]);
        c.mask[0] = 9;
        pack_colour(
            &mut a,
            vec![ColourEntry {
                kind: 2,
                facing: 0,
                anim: Anim::Idle,
                index: 0,
                scale: 2,
                canvas: c,
                shadow: false,
            }],
            Vec::new(),
            256,
        );
        assert_eq!((a.width, a.height, a.pages), (32, 16, 1));
        assert_eq!(a.indices.len(), 32 * 16);
        assert_eq!(a.index_at(0, 0, 0), 7);
        assert_eq!(
            (a.colour_width, a.colour_height, a.colour_pages),
            (32, 64, 1) // 8 wide holds the frame, not about a square
        );
        assert_eq!(a.colour.len(), 32 * 64 * 4);
        assert_eq!(a.mask.len(), 32 * 64);
        let (f, _) = a.frame(2, 0).unwrap();
        assert_eq!((f.page, f.w, f.h), (COLOUR_PAGE, 8, 20));
        assert_eq!(a.rgba_at(f.page, f.x as u32, f.y as u32), [1, 2, 3, 4]);
        assert_eq!(a.mask_at(f.page, f.x as u32, f.y as u32), 9);
        assert_eq!(a.rgba_at(f.page, 32, 0), [0; 4], "outside the page");
    }

    /// The colour size rule: the width grows (to the largest side) before a
    /// page is added, the height is the used height to a multiple of 64,
    /// and only when one full page is not enough are there more.
    #[test]
    fn colour_size_grows_wide_before_it_adds_pages() {
        // One frame: its width to a power of two, its height to 64.
        assert_eq!(colour_size(&[(100, 70)], 1024, skyline), (128, 128, 1));
        // 40 frames of 100 x 100 in a row of 128 would be 4000 tall; the
        // width grows until the page is no taller than wide.
        let sizes = vec![(100, 100); 40];
        let (w, h, n) = colour_size(&sizes, 1024, skyline);
        assert_eq!(n, 1);
        assert!(w.is_power_of_two() && w >= 100 && h <= w && h % 64 == 0);
        assert!(w * h < 2 * 40 * 100 * 100, "{w}x{h}");
        // More than one 128 x 128 page of frames: all pages full size.
        assert_eq!(colour_size(&[(100, 100); 3], 128, skyline), (128, 128, 3));
    }

    /// Only a small colour set loaded: its page is small, not a full
    /// indexed page, and the indexed pages keep their size.
    #[test]
    fn a_small_colour_set_makes_a_small_page() {
        use crate::sheets::fixture;
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sprites");
        let (mut sheets, _) = crate::sheets::load_all(&dir);
        let indexed = Atlas::with_sheets(&sheets);
        sheets.push(fixture::house("small"));
        let a = Atlas::with_sheets(&sheets);
        assert_eq!(a.colour_pages, 1);
        assert!(a.colour.len() < 1 << 20, "{} bytes", a.colour.len());
        assert!(a.colour_width <= 64 && a.colour_height <= 64);
        assert_eq!(a.width, indexed.width);
        assert!(a.pages <= indexed.pages);
    }

    /// The new art's rule (`docs/look/buildings.md`, "Which look"): a kind
    /// with any colour set is drawn from colour sets in every age and
    /// architecture, the architecture's own if it has one, else the first
    /// architecture's; a colour set named for an age wins from that age
    /// on; a kind with no colour set keeps its old art. Without colour
    /// sets nothing changes.
    #[test]
    fn with_the_new_art_a_kind_with_a_colour_set_never_falls_back_to_old_art() {
        use crate::sheets::fixture;
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sprites");
        let (indexed, _) = crate::sheets::load_all(&dir);
        assert!(indexed.iter().any(|s| s.name == "barracks_egyptian_bronze"));
        let old = Atlas::with_sheets(&indexed);
        let colour = |a: &Atlas, kind| a.frame(kind, 0).unwrap().0.page & COLOUR_PAGE != 0;

        let mut sheets = indexed.clone();
        sheets.push(fixture::building("rule", "barracks"));
        sheets.push(fixture::building("rule", "barracks_egyptian"));
        let a = Atlas::with_sheets(&sheets);
        for age in 0..4 {
            for arch in 0..4 {
                let look = a.variant(kinds::BARRACKS, age, arch);
                let want = if arch == 1 {
                    look_id(kinds::BARRACKS, 0, 1)
                } else {
                    kinds::BARRACKS
                };
                assert_eq!(look, want, "age {age}, architecture {arch}");
                assert!(colour(&a, look), "age {age}, architecture {arch}");
                assert!(a.stage_frame(look, 2).is_some() && a.own_rubble(look).is_some());
            }
        }
        // No indexed barracks of any age or architecture is in the atlas.
        let barracks: Vec<_> = a
            .loaded_sets
            .iter()
            .filter(|s| set_target(s).is_some_and(|(k, _, _)| k == kinds::BARRACKS))
            .collect();
        assert_eq!(barracks, ["barracks", "barracks_egyptian"]);
        // A kind with no colour set keeps its old art, ages and all.
        for age in 0..4 {
            for arch in 0..4 {
                let look = a.variant(kinds::HOUSE, age, arch);
                assert_eq!(look, old.variant(kinds::HOUSE, age, arch));
                assert!(!colour(&a, look));
            }
        }

        // A colour set named for an age wins from that age on, behind the
        // architecture's own look as an indexed one does.
        sheets.push(fixture::building("rule", "barracks_iron"));
        let a = Atlas::with_sheets(&sheets);
        assert_eq!(a.variant(kinds::BARRACKS, 2, 0), kinds::BARRACKS);
        assert_eq!(
            a.variant(kinds::BARRACKS, 3, 0),
            look_id(kinds::BARRACKS, 3, 0)
        );
        assert_eq!(
            a.variant(kinds::BARRACKS, 3, 2),
            look_id(kinds::BARRACKS, 3, 0)
        );
        assert_eq!(
            a.variant(kinds::BARRACKS, 3, 1),
            look_id(kinds::BARRACKS, 0, 1)
        );
        assert!(colour(&a, look_id(kinds::BARRACKS, 3, 0)));

        // Only another architecture's colour set: it stands in for the
        // first architecture's, in every age.
        let mut sheets = indexed.clone();
        sheets.push(fixture::building("rule", "temple_egyptian"));
        let a = Atlas::with_sheets(&sheets);
        for age in 0..4 {
            for arch in 0..4 {
                let look = a.variant(kinds::TEMPLE, age, arch);
                assert_eq!(look, look_id(kinds::TEMPLE, 0, 1));
                assert!(colour(&a, look));
            }
        }

        // The new art off: no colour set is loaded, and the rule is inert.
        let (off, _) = crate::sheets::load_art(Some(&dir), None, false);
        let a = Atlas::with_sheets(&off);
        for kind in [kinds::BARRACKS, kinds::TEMPLE, kinds::HOUSE] {
            for age in 0..4 {
                for arch in 0..4 {
                    assert_eq!(a.variant(kind, age, arch), old.variant(kind, age, arch));
                }
            }
        }
        assert_eq!(a.loaded_sets, old.loaded_sets);
    }

    /// The HUD's look slots are the ids' own: the kind itself 0, an age of
    /// an architecture `architecture * 5 + age`, the early look `+ 4`.
    #[test]
    fn a_looks_hud_slot_is_its_architecture_and_age() {
        assert_eq!(hud_slot(kinds::HOUSE), Some((kinds::HOUSE, 0)));
        for arch in 0..4u8 {
            assert_eq!(
                hud_slot(look_id(kinds::TEMPLE, EARLY, arch)),
                Some((kinds::TEMPLE, arch * 5 + EARLY))
            );
            for age in 0..4u8 {
                if arch + age > 0 {
                    assert_eq!(
                        hud_slot(look_id(kinds::BARRACKS, age, arch)),
                        Some((kinds::BARRACKS, arch * 5 + age))
                    );
                }
            }
        }
        assert_eq!(hud_slot(TREE_LOOK + 3), None);
        // Every slot is a frame index's high bits, with room for the picture.
        const { assert!(3 * 5 + EARLY < 64) };
    }

    /// An early look (`docs/look/buildings.md`, "Which look"): a colour set
    /// named `<kind>[_<arch>]_early` draws the kind for its architecture in
    /// the Stone and Tool Ages, the set named without an age from the
    /// Bronze Age on; an architecture without one of its own keeps its own
    /// set in every age before falling back on the first architecture's
    /// early look. Frames, stages and rubble are its own.
    #[test]
    fn an_early_look_draws_its_kind_before_the_bronze_age() {
        use crate::sheets::fixture;
        let mut sheets = vec![
            fixture::building("rule", "house"),
            fixture::building("rule", "house_early"),
            fixture::building("rule", "house_egyptian"),
            fixture::building("rule", "house_egyptian_early"),
            fixture::building("rule", "house_asian"),
            fixture::building("rule", "barracks"),
        ];
        let a = Atlas::with_sheets(&sheets);
        let early = |arch| look_id(kinds::HOUSE, EARLY, arch);
        for age in 0..4u8 {
            let before = age < EARLY_UNTIL;
            let want = |early_look, late| if before { early_look } else { late };
            assert_eq!(
                a.variant(kinds::HOUSE, age, 0),
                want(early(0), kinds::HOUSE),
                "age {age}"
            );
            assert_eq!(
                a.variant(kinds::HOUSE, age, 1),
                want(early(1), look_id(kinds::HOUSE, 0, 1)),
                "age {age}"
            );
            // The Asian has a house of its own but no early one: its own.
            assert_eq!(a.variant(kinds::HOUSE, age, 3), look_id(kinds::HOUSE, 0, 3));
            // No set at all: the first architecture's, early look and all.
            assert_eq!(
                a.variant(kinds::HOUSE, age, 2),
                want(early(0), kinds::HOUSE)
            );
            // A kind without an early look is the same in every age.
            assert_eq!(a.variant(kinds::BARRACKS, age, 0), kinds::BARRACKS);
        }
        for arch in [0, 1] {
            let look = early(arch);
            assert!((EARLY_LOOK_BASE..AGE_VARIANT_BASE).contains(&look));
            assert_ne!(a.frame(look, 0).unwrap().0.page & COLOUR_PAGE, 0);
            assert!(a.stage_frame(look, 2).is_some() && a.own_rubble(look).is_some());
        }
        // A set named for the Tool Age still wins in it.
        sheets.push(fixture::building("rule", "house_tool"));
        let a = Atlas::with_sheets(&sheets);
        assert_eq!(a.variant(kinds::HOUSE, 0, 0), early(0));
        assert_eq!(a.variant(kinds::HOUSE, 1, 0), look_id(kinds::HOUSE, 1, 0));
        assert_eq!(a.variant(kinds::HOUSE, 1, 1), early(1));
        // Kept for a match as the architecture's other sets are.
        let sets = [
            ("house", true),
            ("house_early", true),
            ("house_egyptian", true),
            ("house_egyptian_early", true),
            ("house_asian_early", true),
            ("house_asian", true),
        ];
        let two = Loadout::of_civs(&[Some(sim::Civ::Greeks), Some(sim::Civ::Egyptians)]);
        assert_eq!(
            worth_decoding(&sets, two),
            [true, true, true, true, false, false]
        );
    }

    /// Only the tiers in use (`docs/look/buildings.md`, "Memory"): a
    /// match's atlas holds an architecture's early looks while a side of it
    /// is before the Bronze Age and its late looks once one is in it (or
    /// about to be); a set drawn in both tiers (a kind with no early look:
    /// the temple, the Egyptian farm) is loaded with either. A load that
    /// does not know the ages (`mapview`, the editor) has both.
    #[test]
    fn a_match_loads_only_the_tiers_in_use() {
        use sim::Civ;
        let sets = [
            ("house", true),
            ("house_early", true),
            ("house_egyptian", true),
            ("house_egyptian_early", true),
            ("farm", true),
            ("farm_early", true),
            ("farm_egyptian", true),
            ("temple", true),
            ("temple_egyptian", true),
            ("house_asian_early", true),
        ];
        let two = Loadout::of_civs(&[Some(Civ::Greeks), Some(Civ::Egyptians)]);
        let tiers = |sides: &[(Civ, u8)]| {
            let sides: Vec<(Option<Civ>, u8)> = sides.iter().map(|&(c, a)| (Some(c), a)).collect();
            two.with_tiers(Tiers::of_sides(&sides))
        };
        let (g, e) = (Civ::Greeks, Civ::Egyptians);
        // Both in the Stone Age.
        assert_eq!(
            worth_decoding(&sets, tiers(&[(g, 0), (e, 1)])),
            [false, true, false, true, false, true, true, true, true, false]
        );
        // The Greeks in the Bronze Age, the Egyptians not.
        assert_eq!(
            worth_decoding(&sets, tiers(&[(g, 2), (e, 0)])),
            [true, false, false, true, true, false, true, true, true, false]
        );
        // A Greek side in each tier: both of theirs.
        assert_eq!(
            worth_decoding(&sets, tiers(&[(g, 3), (g, 0), (e, 3)])),
            [true, true, true, false, true, true, true, true, true, false]
        );
        // Not knowing the ages: everything of theirs.
        assert_eq!(
            worth_decoding(&sets, two),
            [true, true, true, true, true, true, true, true, true, false]
        );
        assert_eq!(two.tiers, Tiers::BOTH.of(two.archs));
        assert!(two.covers(tiers(&[(g, 0), (e, 3)])));
        assert!(!tiers(&[(g, 0), (e, 3)]).covers(tiers(&[(g, 2), (e, 3)])));
        // Sets named for an age: each tier holds those its ages draw.
        let aged = [
            ("house", true),
            ("house_early", true),
            ("house_tool", true),
            ("house_bronze", true),
        ];
        let greek = Loadout::of_civs(&[Some(g)]);
        assert_eq!(
            worth_decoding(&aged, greek.with_tiers(Tiers::EARLY)),
            [false, true, true, false]
        );
        assert_eq!(
            worth_decoding(&aged, greek.with_tiers(Tiers::LATE)),
            [false, false, false, true]
        );
        assert_eq!(
            worth_decoding(&aged[..3], greek.with_tiers(Tiers::LATE)),
            [false, false, true]
        );
    }

    /// While an architecture's late tier is not loaded yet (its side has
    /// just reached the Bronze Age and the atlas with it is still being
    /// built), its buildings are drawn in its early look, never another
    /// architecture's nor nothing; and the other way about. With both
    /// tiers loaded nothing changes (`an_early_look_draws_...`).
    #[test]
    fn a_look_falls_back_to_the_tier_loaded() {
        use crate::sheets::fixture;
        let house = kinds::HOUSE;
        let early = |arch| look_id(house, EARLY, arch);
        // The Greeks in both tiers, the Egyptians in the early only.
        let a = Atlas::with_sheets(&[
            fixture::building("fallback", "house"),
            fixture::building("fallback", "house_early"),
            fixture::building("fallback", "house_egyptian_early"),
        ]);
        for age in 0..4u8 {
            let id = a.variant(house, age, 1);
            assert_eq!(
                id,
                early(1),
                "the Egyptians' own, not the Greek, in age {age}"
            );
            assert!(a.frame(id, 0).is_some());
        }
        assert_eq!(a.variant(house, 2, 0), house);
        // Early only, both: each its own early look in every age.
        let a = Atlas::with_sheets(&[
            fixture::building("fallback", "house_early"),
            fixture::building("fallback", "house_egyptian_early"),
        ]);
        for age in 0..4u8 {
            for arch in [0, 1] {
                let id = a.variant(house, age, arch);
                assert_eq!(id, early(arch), "{arch} in age {age}");
                assert!(a.frame(id, 0).is_some());
            }
        }
        // Late only (a replay's viewer gone back, a save): the late looks.
        let a = Atlas::with_sheets(&[
            fixture::building("fallback", "house"),
            fixture::building("fallback", "house_egyptian"),
        ]);
        for age in 0..4u8 {
            assert_eq!(a.variant(house, age, 0), house);
            assert_eq!(a.variant(house, age, 1), look_id(house, 0, 1));
            assert!(a.frame(a.variant(house, age, 1), 0).is_some());
        }
    }

    /// The new units (`docs/look/units.md`): with their colour sets in, a
    /// villager and a hoplite are drawn from them in every age and
    /// architecture (the old `villager_tool`, `hoplite_iron`, ... are left
    /// out), in every one of the eight facings (the three unauthored ones
    /// mirrored from SW, W and NW), every animation at every moment of it,
    /// on colour pages with the owner's colour in them.
    #[test]
    fn the_new_units_are_drawn_from_their_colour_sets_in_every_facing() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (mut sheets, _) = crate::sheets::load_all(&root.join("assets/sprites"));
        let units = [("villager", kinds::VILLAGER), ("hoplite", kinds::HOPLITE)];
        for (name, _) in units {
            let path = root
                .join("assets/look")
                .join(name)
                .join(format!("{name}.ron"));
            sheets.push(crate::sheets::Sheet::load(&path).unwrap());
        }
        let a = Atlas::with_sheets(&sheets);
        for (name, kind) in units {
            let sets: Vec<_> = a
                .loaded_sets
                .iter()
                .filter(|s| set_target(s).is_some_and(|(k, _, _)| k == kind))
                .collect();
            assert_eq!(sets, [name], "no old {name} of any age");
            for age in 0..4 {
                for arch in 0..4 {
                    assert_eq!(a.variant(kind, age, arch), kind);
                }
            }
            let sheet = sheets.iter().find(|s| s.name == name && s.colour).unwrap();
            let mut owned = false;
            for animation in &sheet.animations {
                let anim = Anim::from_name(&animation.name).unwrap();
                let info = a.anim_info(kind, anim).unwrap();
                assert_eq!(
                    (info.frames, info.frame_ms, info.loops),
                    (animation.frames, animation.frame_ms, animation.loops)
                );
                // A synthesised decay has no frames: it is the death's last.
                let (shown, shown_index) =
                    if sheet.decay == crate::sheets::Decay::Synth && anim == Anim::Decay {
                        let death = sheet.animations.iter().find(|d| d.name == "death");
                        (Anim::Death, death.unwrap().frames - 1)
                    } else {
                        (anim, 0)
                    };
                for facing8 in 0..8u8 {
                    for index in 0..info.frames {
                        let t = index * info.frame_ms + info.frame_ms / 2;
                        let (f, flip) = a.frame_at(kind, facing8, anim, t).unwrap();
                        let (authored, mirrored) = source_facing(facing8);
                        let want_index = if shown == anim { index } else { shown_index };
                        assert_eq!(
                            (f.anim, f.index as u32, f.facing, flip),
                            (shown, want_index, authored, mirrored),
                            "{name} {} facing {facing8} frame {index}",
                            animation.name
                        );
                        assert!(f.page & COLOUR_PAGE != 0);
                        let page = f.page;
                        owned = owned
                            || (0..f.h as u32).any(|y| {
                                (0..f.w as u32)
                                    .any(|x| a.mask_at(page, f.x as u32 + x, f.y as u32 + y) > 128)
                            });
                    }
                }
            }
            assert!(owned, "{name} wears its owner's colour");
        }
    }

    /// A colour building's three construction stages and its rubble are
    /// filed as an indexed set's are, on colour pages, each trimmed with
    /// its anchor moved by the trim so all land on one ground point.
    #[test]
    fn a_colour_building_brings_its_stages_and_rubble() {
        use crate::sheets::fixture;
        let a = Atlas::with_sheets(&[fixture::building("stages", "house")]);
        for stage in 0..3u8 {
            let f = a.stage_frame(kinds::HOUSE, stage).unwrap();
            assert_eq!(
                (f.anim, f.index, f.page),
                (Anim::Construction, stage, COLOUR_PAGE)
            );
            // A row of stage + 1 pixels at (2, 4): trimmed to (2, 4), the
            // anchor (4, 5) moves to (2, 1); the width rounds to the scale.
            assert_eq!((f.anchor_x, f.anchor_y), (2, 1));
            assert_eq!(
                a.rgba_at(f.page, f.x as u32, f.y as u32),
                fixture::stage_colour(stage as u32)
            );
        }
        let r = a.own_rubble(kinds::HOUSE).unwrap();
        assert_eq!((r.anim, r.page), (Anim::Rubble, COLOUR_PAGE));
        assert_eq!((r.anchor_x, r.anchor_y), (2, 1));
        assert_eq!(
            a.rgba_at(r.page, r.x as u32 + 1, r.y as u32),
            fixture::RUBBLE
        );
        let (idle, _) = a.frame(kinds::HOUSE, 0).unwrap();
        assert_eq!(
            (idle.anim, idle.anchor_x, idle.anchor_y),
            (Anim::Idle, 2, 3)
        );
        assert_eq!(a.mask_at(idle.page, idle.x as u32, idle.y as u32), 255);
        let c = a.anim_info(kinds::HOUSE, Anim::Construction).unwrap();
        assert_eq!((c.frames, c.loops), (3, false));
    }

    #[test]
    fn rendered_sets_replace_placeholders_and_animate() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sprites");
        let (sheets, errors) = crate::sheets::load_all(&dir);
        assert!(errors.is_empty(), "{errors:?}");
        let a = Atlas::with_sheets(&sheets);
        assert!(a.loaded_sets.contains(&"villager".to_string()));
        for set in &a.loaded_sets {
            assert!(set_target(set).is_some(), "{set} draws no kind");
        }
        assert!(
            a.width == ATLAS_WIDTH && a.height <= 8192,
            "{}x{}",
            a.width,
            a.height
        );
        let (idle, flip) = a.frame(kinds::VILLAGER, 1).unwrap();
        assert!(!flip);
        // Trimmed to the figure inside its 80 x 96 cell, the anchor at its
        // feet still.
        assert_eq!(idle.scale, 2);
        assert!(idle.w < 80 && idle.h < 96, "{}x{}", idle.w, idle.h);
        assert!((0..idle.w as i16).contains(&idle.anchor_x));
        assert!((idle.h as i16 - 8..=idle.h as i16).contains(&idle.anchor_y));
        let walk = a.anim_info(kinds::VILLAGER, Anim::Walk).unwrap();
        assert_eq!((walk.frames, walk.frame_ms, walk.loops), (8, 100, true));
        let (f0, _) = a.frame_at(kinds::VILLAGER, 2, Anim::Walk, 0).unwrap();
        let (f2, _) = a.frame_at(kinds::VILLAGER, 2, Anim::Walk, 250).unwrap();
        let (f9, _) = a.frame_at(kinds::VILLAGER, 2, Anim::Walk, 950).unwrap();
        assert_eq!((f0.anim, f0.index), (Anim::Walk, 0));
        assert_eq!((f2.anim, f2.index), (Anim::Walk, 2));
        assert_eq!(f9.index, 1, "walk loops");
        let (d, _) = a.frame_at(kinds::VILLAGER, 1, Anim::Death, 10_000).unwrap();
        assert_eq!(d.index, 7, "death holds its last frame");
        let (e, flip) = a.frame_at(kinds::VILLAGER, 7, Anim::Idle, 0).unwrap();
        assert!(flip && e.facing == 3, "east mirrors west");
        // Every kind the simulation has is drawn from its rendered set, and
        // the UI frames still exist.
        for k in kinds::all() {
            let rendered = a.frame(k.id, 1).unwrap().0.scale == 2;
            assert!(rendered, "{} has no rendered set", k.name);
        }
        // The later ages' soldiers and the priest walk, strike and fall.
        for k in [
            kinds::SWORDSMAN,
            kinds::HOPLITE,
            kinds::LEGIONARY,
            kinds::CHARIOT_ARCHER,
            kinds::HORSE_ARCHER,
            kinds::HEAVY_CAVALRY,
            kinds::WAR_ELEPHANT,
            kinds::STONE_THROWER,
            kinds::CATAPULT,
            kinds::BALLISTA,
            kinds::PRIEST,
        ] {
            for anim in [Anim::Walk, Anim::Work, Anim::Death] {
                assert!(
                    a.anim_info(k, anim).is_some(),
                    "{} has no {anim:?}",
                    kinds::info(k).name
                );
            }
        }
        // The Wonder rises through its stages to its own rubble.
        assert!(a.stage_frame(kinds::WONDER, 2).is_some());
        assert!(a.own_rubble(kinds::WONDER).is_some());
        assert!(a.glyph('A', false).is_some());
        // A wall has an arm toward each of its eight neighbours; the gate
        // stands shut and open in four orientations.
        for wall in [kinds::PALISADE_WALL, kinds::STONE_WALL] {
            assert!((0..8).all(|k| a.wall_arm(wall, k).is_some()));
            assert!(a.wall_arm(wall, 8).is_none());
        }
        for open in [false, true] {
            assert!((0..4).all(|o| a.gate_frame(kinds::GATE, o, open).is_some()));
        }
        assert!(a.wall_arm(kinds::HOUSE, 0).is_none());
        // A rendered building brings its own construction stages and rubble;
        // a placeholder does not, and the scene falls back to the generic ones.
        for stage in 0..3 {
            let f = a.stage_frame(kinds::TOWN_CENTER, stage).unwrap();
            assert_eq!((f.anim, f.index), (Anim::Construction, stage));
        }
        assert_eq!(a.own_rubble(kinds::TOWN_CENTER).unwrap().anim, Anim::Rubble);
        assert!(a.stage_frame(kinds::PALISADE_WALL, 2).is_some());
        assert!(a.own_rubble(kinds::GATE).is_some());
        // A kind without an animation falls back to its standing frame.
        let (g, _) = a.frame_at(kinds::HOUSE, 1, Anim::Walk, 500).unwrap();
        assert_eq!((g.anim, g.index), (Anim::Idle, 0));
        // The herd has its own walk now.
        let (g, _) = a.frame_at(kinds::GAZELLE, 1, Anim::Walk, 500).unwrap();
        assert_eq!(g.anim, Anim::Walk);
        // The settlement and its people wear their owner's age; what has no
        // set for an age keeps the look of the latest age before it.
        for kind in [
            kinds::HOUSE,
            kinds::TOWN_CENTER,
            kinds::VILLAGER,
            kinds::CLUBMAN,
        ] {
            for age in 1..=3 {
                assert_eq!(
                    a.variant(kind, age, 0),
                    variant_id(kind, age),
                    "{kind} {age}"
                );
            }
        }
        assert_eq!(a.variant(kinds::HOUSE, 0, 0), kinds::HOUSE);
        assert_eq!(a.variant(kinds::TEMPLE, 2, 0), kinds::TEMPLE);
        assert_eq!(a.variant(kinds::TEMPLE, 3, 0), variant_id(kinds::TEMPLE, 3));
        assert_eq!(a.variant(kinds::SLINGER, 3, 0), kinds::SLINGER);
        assert_eq!(a.variant(kinds::FARM, 2, 0), kinds::FARM);
        let iron = a.variant(kinds::VILLAGER, 3, 0);
        let (chop, _) = a.frame_at(iron, 2, Anim::Chop, 0).unwrap();
        assert_eq!(chop.anim, Anim::Chop, "an Iron Age villager still works");
        assert_ne!(
            a.frame(kinds::HOUSE, 0).unwrap().0.x,
            a.frame(a.variant(kinds::HOUSE, 2, 0), 0).unwrap().0.x,
            "a Bronze Age house is its own frame"
        );
        assert!(a.stage_frame(variant_id(kinds::HOUSE, 1), 0).is_some());
    }

    #[test]
    fn a_set_named_for_an_age_draws_its_kind_in_that_age() {
        assert_eq!(set_target("house"), Some((kinds::HOUSE, 0, 0)));
        assert_eq!(set_target("house_tool"), Some((kinds::HOUSE, 1, 0)));
        assert_eq!(
            set_target("town_center_bronze"),
            Some((kinds::TOWN_CENTER, 2, 0))
        );
        assert_eq!(set_target("temple_iron"), Some((kinds::TEMPLE, 3, 0)));
        // Not every name with an age's word in it is an age's set.
        assert_eq!(set_target("stone_wall"), Some((kinds::STONE_WALL, 0, 0)));
        assert_eq!(set_target("palace_iron"), None);
        assert_eq!(set_target("iron"), None);
        // The look before the Bronze Age.
        assert_eq!(set_target("house_early"), Some((kinds::HOUSE, EARLY, 0)));
        assert_eq!(
            set_target("town_center_asian_early"),
            Some((kinds::TOWN_CENTER, EARLY, 3))
        );
        assert_eq!(set_target("house_early_egyptian"), None);
        assert_eq!(set_target("early"), None);
    }

    #[test]
    fn a_set_named_for_an_architecture_draws_its_kind_in_it() {
        assert_eq!(set_target("house_egyptian"), Some((kinds::HOUSE, 0, 1)));
        assert_eq!(
            set_target("town_center_mesopotamian_bronze"),
            Some((kinds::TOWN_CENTER, 2, 2))
        );
        assert_eq!(set_target("temple_asian_iron"), Some((kinds::TEMPLE, 3, 3)));
        // The architecture's word comes before the age's, never after.
        assert_eq!(set_target("house_tool_egyptian"), None);
        assert_eq!(set_target("egyptian"), None);
        use sim::civs::Civ;
        let arch = |c: Civ| arch_index(c.info().architecture);
        assert_eq!(arch(Civ::Greeks), 0);
        assert_eq!(arch(Civ::Egyptians), 1);
        assert_eq!(arch(Civ::Babylonians), 2);
        assert_eq!(arch(Civ::Shang), 3);
    }

    #[test]
    fn an_architecture_draws_its_own_look_and_the_first_sets_where_it_has_none() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sprites");
        let (mut sheets, _) = crate::sheets::load_all(&dir);
        // The first architecture's sets only, whatever else is rendered.
        sheets.retain(|s| set_target(&s.name).is_some_and(|(_, _, arch)| arch == 0));
        let named = |name: &str, sheets: &[crate::sheets::Sheet]| {
            sheets.iter().find(|s| s.name == name).cloned().unwrap()
        };
        // Stand-ins: an Egyptian house for the Stone and Bronze Ages, cut
        // from the Tool and Iron Ages' sheets so their frames differ.
        let mut stone = named("house_tool", &sheets);
        stone.name = "house_egyptian".into();
        let mut bronze = named("house_iron", &sheets);
        bronze.name = "house_egyptian_bronze".into();
        sheets.push(stone);
        sheets.push(bronze);
        let a = Atlas::with_sheets(&sheets);
        let x = |kind| a.frame(kind, 0).unwrap().0.x;
        let page = |kind| a.frame(kind, 0).unwrap().0.page;
        let egyptian = |age| a.variant(kinds::HOUSE, age, 1);
        assert_eq!(egyptian(0), look_id(kinds::HOUSE, 0, 1));
        assert_eq!(
            egyptian(1),
            look_id(kinds::HOUSE, 0, 1),
            "the latest age it has"
        );
        assert_eq!(egyptian(2), look_id(kinds::HOUSE, 2, 1));
        assert_eq!(egyptian(3), look_id(kinds::HOUSE, 2, 1));
        assert_ne!(
            (page(egyptian(0)), x(egyptian(0))),
            (page(kinds::HOUSE), x(kinds::HOUSE))
        );
        // Without its own set of a kind, the first set's in that age.
        assert_eq!(a.variant(kinds::TEMPLE, 3, 1), variant_id(kinds::TEMPLE, 3));
        assert_eq!(a.variant(kinds::HOUSE, 2, 3), variant_id(kinds::HOUSE, 2));
        assert_eq!(a.variant(kinds::HOUSE, 0, 2), kinds::HOUSE);
    }

    #[test]
    fn arrow_heads_point_forward_in_all_eight_facings() {
        let atlas = Atlas::placeholder();
        for facing in 0..8 {
            let (frame, flip) = atlas.arrow(facing).unwrap();
            let (dx, dy) = facing_dir(facing);
            let mut heads = Vec::new();
            let mut tails = Vec::new();
            for y in 0..frame.h as u32 {
                for x in 0..frame.w as u32 {
                    let index = atlas.index_at(frame.page, frame.x as u32 + x, frame.y as u32 + y);
                    let sx = if flip {
                        frame.w as f32 - 1.0 - x as f32
                    } else {
                        x as f32
                    };
                    let along = (sx - 15.5) * dx + (y as f32 - 15.5) * dy;
                    if index == WHITE {
                        heads.push(along);
                    }
                    if index == P_BASE {
                        tails.push(along);
                    }
                }
            }
            assert!(
                !heads.is_empty() && heads.iter().all(|x| *x > 0.0),
                "head {facing}"
            );
            assert!(
                !tails.is_empty() && tails.iter().all(|x| *x < 0.0),
                "tail {facing}"
            );
        }
    }

    #[test]
    fn facings_differ_from_each_other() {
        let a = Atlas::placeholder();
        let pixels = |facing: u8| {
            let (f, _) = a.frame(kinds::VILLAGER, facing).unwrap();
            (0..f.h as u32)
                .flat_map(|y| (0..f.w as u32).map(move |x| (x, y)))
                .map(|(x, y)| a.index_at(f.page, f.x as u32 + x, f.y as u32 + y))
                .collect::<Vec<_>>()
        };
        assert_ne!(pixels(1), pixels(3));
        assert_ne!(pixels(2), pixels(5));
    }

    /// The committed tree sets give a forest a mix of looks, the same for a
    /// tile every time, each a little off its tile's centre; with only the
    /// old tree, every tree is it, at the centre.
    #[test]
    fn a_forest_is_a_mix_of_tree_looks() {
        let look = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/look");
        let sheets: Vec<_> = crate::sheets::find_sets(&look)
            .into_iter()
            .filter(|p| {
                let n = p.file_stem().unwrap().to_string_lossy().to_string();
                n == "tree" || tree_id_for_set(&n).is_some()
            })
            .map(|p| crate::sheets::Sheet::load(&p).unwrap())
            .collect();
        let atlas = Atlas::with_sheets(&sheets);
        assert_eq!(tree_id_for_set("tree_3"), Some(TREE_LOOK + 3));
        assert_eq!(tree_id_for_set("tree"), None);
        assert_eq!(tree_id_for_set("tree_iron"), None);
        assert!(atlas.tree_looks().len() >= 4, "{:?}", atlas.tree_looks());
        assert_eq!(atlas.tree_looks()[0], kinds::TREE);
        let mut seen = std::collections::HashMap::new();
        for y in 0..20 {
            for x in 0..20 {
                let id = atlas.tree_look(x, y);
                assert_eq!(id, atlas.tree_look(x, y));
                assert!(atlas.frame(id, 0).is_some());
                *seen.entry(id).or_insert(0) += 1;
                let (ox, oy) = atlas.tree_offset(x, y);
                assert!(ox.abs() <= TREE_JITTER && oy.abs() <= TREE_JITTER);
            }
        }
        assert_eq!(seen.len(), atlas.tree_looks().len(), "every look is used");
        assert!(seen
            .values()
            .all(|&n| n > 400 / atlas.tree_looks().len() / 3));
        let moved = (0..50)
            .filter(|&i| atlas.tree_offset(i, 7).0.abs() > 0.02)
            .count();
        assert!(moved > 30, "rows do not line up");
        let old = Atlas::placeholder();
        assert_eq!(old.tree_look(3, 4), kinds::TREE);
        assert_eq!(old.tree_offset(3, 4), (0.0, 0.0));
    }

    /// The building kinds the new art draws, by their sets' plain names.
    const BUILDING_SETS: [&str; 18] = [
        "academy",
        "archery_range",
        "barracks",
        "dock",
        "farm",
        "gate",
        "government_centre",
        "house",
        "market",
        "palisade_wall",
        "siege_workshop",
        "stable",
        "stone_wall",
        "storehouse",
        "temple",
        "town_center",
        "watch_tower",
        "wonder",
    ];

    /// A look directory with every building kind in every architecture,
    /// and a tree, as tiny fixtures.
    fn four_architectures(test: &str) -> std::path::PathBuf {
        let dir = crate::sheets::fixture::scratch(test);
        for base in BUILDING_SETS {
            for suffix in ["", "_egyptian", "_mesopotamian", "_asian"] {
                crate::sheets::fixture::write_building(&dir, &format!("{base}{suffix}"));
            }
        }
        crate::sheets::fixture::write_set(&dir, "tree_1");
        dir
    }

    /// The atlas a match between `civs` gets, from the fixtures in `look`.
    fn match_atlas(look: &std::path::Path, civs: &[sim::Civ]) -> Atlas {
        let archs = Architectures::of_civs(civs.iter().copied());
        let (sheets, errors) = crate::sheets::load_art_for(None, Some(look), true, archs);
        assert!(errors.is_empty(), "{errors:?}");
        Atlas::with_sheets(&sheets)
    }

    /// Whether the atlas has any frame of a look of architecture `arch`.
    fn holds_architecture(atlas: &Atlas, arch: u8) -> bool {
        atlas.frames().iter().any(|f| {
            BUILDING_SETS.iter().any(|b| {
                let k = kind_for_set(b).unwrap();
                // The first architecture's first look is the kind itself.
                (arch == 0 && f.kind == k) || (0..4).any(|age| f.kind == look_id(k, age, arch))
            })
        })
    }

    /// Per-match loading (`docs/look/buildings.md`, "Memory"): a Greek
    /// against an Egyptian holds the Greek and Egyptian buildings and no
    /// Mesopotamian or Asian ones, never decoded; every kind resolves for
    /// both sides to its own architecture's colour frames; the trees are
    /// there whoever plays.
    #[test]
    fn a_match_holds_only_the_buildings_of_its_architectures() {
        use sim::Civ;
        let look = four_architectures("per-match");
        let atlas = match_atlas(&look, &[Civ::Greeks, Civ::Egyptians]);
        assert!(atlas
            .loaded_sets
            .iter()
            .all(|n| !n.ends_with("_mesopotamian") && !n.ends_with("_asian")));
        assert_eq!(atlas.loaded_sets.len(), 18 * 2 + 1);
        assert!(!holds_architecture(&atlas, 2) && !holds_architecture(&atlas, 3));
        assert!(holds_architecture(&atlas, 1));
        assert!(atlas.frame(TREE_LOOK + 1, 0).is_some());
        for base in BUILDING_SETS {
            let kind = kind_for_set(base).unwrap();
            for civ in [Civ::Greeks, Civ::Egyptians] {
                let arch = arch_index(civ.info().architecture);
                for age in 0..4 {
                    let id = atlas.variant(kind, age, arch);
                    let want = if arch == 0 {
                        kind
                    } else {
                        look_id(kind, 0, arch)
                    };
                    assert_eq!(id, want, "{base} for the {civ:?} in age {age}");
                    for anim in [Anim::Idle, Anim::Construction, Anim::Rubble] {
                        let (f, _) = atlas.frame_at(id, 0, anim, 0).unwrap();
                        assert!(f.page & COLOUR_PAGE != 0, "{base} {anim:?}");
                        assert_eq!(f.anim, anim, "{base} for the {civ:?}");
                    }
                }
            }
        }
        // The colour pages hold about half of what all four would.
        let all = match_atlas(&look, &Civ::ALL);
        assert!(
            atlas.colour.len() < all.colour.len() * 3 / 4,
            "{} of {}",
            atlas.colour.len(),
            all.colour.len()
        );
        let _ = std::fs::remove_dir_all(&look);
    }

    /// Another match's atlas swaps the sets: what the last match had and
    /// this one has not is gone, what it has is there. A match of all four
    /// architectures holds them all, and a side with no civilisation
    /// builds in the first.
    #[test]
    fn switching_matches_swaps_the_architectures_loaded() {
        use sim::Civ;
        let look = four_architectures("switch");
        let first = match_atlas(&look, &[Civ::Greeks, Civ::Shang]);
        assert!(holds_architecture(&first, 3) && !holds_architecture(&first, 1));
        let second = match_atlas(&look, &[Civ::Babylonians, Civ::Egyptians]);
        assert!(!holds_architecture(&second, 3));
        assert!(holds_architecture(&second, 1) && holds_architecture(&second, 2));
        // Both have every building of their own: no Greek one is needed
        // as a fallback, so none is loaded, and an owner of another
        // architecture (none here) would be drawn by the stand-in.
        assert!(!holds_architecture(&second, 0));
        let house = kinds::HOUSE;
        assert_eq!(second.variant(house, 0, 2), look_id(house, 0, 2));
        assert_eq!(
            second.variant(house, 0, 3),
            look_id(house, 0, 1),
            "a stand-in"
        );
        assert_eq!(
            second.variant(house, 0, 0),
            look_id(house, 0, 1),
            "a stand-in"
        );
        // Where an architecture lacks a look (the Shang a house; a temple
        // before the Iron Age), the first's comes as its fallback.
        let sets = [
            ("house", true),
            ("house_egyptian", true),
            ("temple", true),
            ("temple_asian_iron", true),
            ("barracks", true),
            ("barracks_asian", true),
        ];
        let shang = Loadout::of_civs(&[Some(Civ::Shang)]);
        assert_eq!(
            worth_decoding(&sets, shang),
            [true, false, true, true, false, true]
        );
        let only_egyptian = [("temple_egyptian", true), ("temple_asian_iron", true)];
        assert_eq!(
            worth_decoding(&only_egyptian, Loadout::of_civs(&[Some(Civ::Babylonians)])),
            [true, false],
            "the stand-in"
        );
        assert_eq!(first.variant(house, 0, 3), look_id(house, 0, 3));

        let all = match_atlas(
            &look,
            &[Civ::Greeks, Civ::Egyptians, Civ::Babylonians, Civ::Shang],
        );
        assert_eq!(all.loaded_sets.len(), 18 * 4 + 1);
        assert!((0..4).all(|a| holds_architecture(&all, a)));
        assert_eq!(Architectures::of_civs(Civ::ALL), Architectures::ALL);
        assert_eq!(Architectures::of_civs([]), Architectures::FIRST);
        assert_eq!(
            Architectures::of_civs([Civ::Persians, Civ::Assyrians]).to_string(),
            "Mesopotamian"
        );
        assert_eq!(
            Architectures::of_sides(&[Some(Civ::Persians), None]).to_string(),
            "Greek, Mesopotamian",
            "a side with no civilisation builds in the first"
        );
        assert!(Architectures::ALL.covers(Architectures::FIRST.with(2)));
        assert!(!Architectures::FIRST.covers(Architectures::FIRST.with(1)));
        // The sides of a match, from its configuration.
        let sim = sim::Simulation::new(
            1,
            sim::SimConfig {
                civs: vec![Civ::Phoenicians, Civ::Egyptians],
                ..sim::SimConfig::default()
            },
        );
        assert_eq!(
            Architectures::of_match(&sim),
            Architectures::FIRST.with(1),
            "the Phoenicians build as the Greeks do"
        );
        let none = sim::Simulation::new(1, sim::SimConfig::default());
        assert_eq!(Architectures::of_match(&none), Architectures::FIRST);
        let _ = std::fs::remove_dir_all(&look);
    }

    /// A colour wall's shadow on the ground is cut apart from it, the same
    /// pixels at the same place against its anchor, so the scene can lay it
    /// under the wall's other pieces; any other building keeps its shadow.
    #[test]
    fn a_colour_wall_casts_its_shadow_apart() {
        use crate::sheets::fixture;
        let wall = fixture::building("shadow", "stone_wall");
        let house = fixture::building("shadow", "house");
        let a = Atlas::with_sheets(&[wall, house]);
        // Every drawn pixel of a frame, against its anchor.
        let drawn = |f: &Frame| -> Vec<((i32, i32), [u8; 4])> {
            let mut out = Vec::new();
            for y in 0..f.h as u32 {
                for x in 0..f.w as u32 {
                    let p = a.rgba_at(f.page, f.x as u32 + x, f.y as u32 + y);
                    if p[3] != 0 {
                        let at = (x as i32 - f.anchor_x as i32, y as i32 - f.anchor_y as i32);
                        out.push((at, p));
                    }
                }
            }
            out
        };
        let (post, _) = a.frame(kinds::STONE_WALL, 0).unwrap();
        let body = drawn(post);
        assert!(body.iter().all(|&(_, p)| p != fixture::SHADOW));
        assert!(body.iter().any(|&(_, p)| p == fixture::CLOTH));
        let shadow = a.shadow_of(post).expect("the post casts a shadow");
        let (house, _) = a.frame(kinds::HOUSE, 0).unwrap();
        let whole = drawn(house);
        let cast: Vec<_> = whole
            .iter()
            .filter(|&&(_, p)| p == fixture::SHADOW)
            .copied()
            .collect();
        assert_eq!(drawn(shadow), cast, "the same shadow, at the same place");
        assert_eq!(body.len() + cast.len(), whole.len());
        assert!(a.shadow_of(house).is_none());
        // A stage with no shadow has none apart.
        let site = a.stage_frame(kinds::STONE_WALL, 0).unwrap();
        assert!(a.shadow_of(site).is_none());
    }

    /// The hoplite's colour set as exported now (`decay: Synth`), and the
    /// same with decay rows of its own, as the exporter drew them before:
    /// the set to compare it with, since no exported set has them now.
    fn hoplite_with_and_without_decay() -> (crate::sheets::Sheet, crate::sheets::Sheet) {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let synth =
            crate::sheets::Sheet::load(&root.join("assets/look/hoplite/hoplite.ron")).unwrap();
        (synth.with_decay_frames(), synth)
    }

    /// A unit set without decay frames (`docs/look/units.md`, "Memory")
    /// loads and keeps its decay's timing; its corpse is the death's last
    /// frame the whole decay long, faded and sunk step by step as the
    /// exporter drew the frames; everything else is as the same set with
    /// decay rows draws it. A set with them is drawn from them.
    #[test]
    fn a_unit_without_decay_frames_decays_from_its_deaths_last_frame() {
        let (full, synth) = hoplite_with_and_without_decay();
        assert_eq!(synth.decay, crate::sheets::Decay::Synth, "as exported");
        assert_eq!(full.decay, crate::sheets::Decay::Frames);
        assert_eq!(synth.animations, full.animations, "the same timing");
        assert_eq!(synth.height * 5, full.height * 4, "no decay rows");
        // Cutting the rows again gives the set back; cutting none is a no-op.
        let cut = full.without_decay_frames();
        assert_eq!(
            (cut.decay, cut.height, &cut.rgba, &cut.mask),
            (synth.decay, synth.height, &synth.rgba, &synth.mask)
        );
        assert_eq!(synth.without_decay_frames().rgba, synth.rgba);
        assert_eq!(synth.without_decay_frames().height, synth.height);
        let (a, b) = (Atlas::with_sheets(&[full]), Atlas::with_sheets(&[synth]));
        let h = kinds::HOPLITE;
        let decay = b.anim_info(h, Anim::Decay).unwrap();
        assert_eq!(Some(decay), a.anim_info(h, Anim::Decay));
        assert!(b
            .frames()
            .iter()
            .all(|f| f.kind != h || f.anim != Anim::Decay));
        assert!(a
            .frames()
            .iter()
            .any(|f| f.kind == h && f.anim == Anim::Decay));
        // Every frame but the decay's draws the same pixels.
        let pixels = |atlas: &Atlas, f: &Frame| -> Vec<[u8; 5]> {
            (0..f.h as u32)
                .flat_map(|y| (0..f.w as u32).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let (px, py) = (f.x as u32 + x, f.y as u32 + y);
                    let c = atlas.rgba_at(f.page, px, py);
                    [c[0], c[1], c[2], c[3], atlas.mask_at(f.page, px, py)]
                })
                .collect()
        };
        for f in a
            .frames()
            .iter()
            .filter(|f| f.kind == h && f.anim != Anim::Decay)
        {
            let g = b
                .lookup
                .get(&(f.kind, f.facing, f.anim, f.index))
                .map(|&i| &b.frames[i])
                .unwrap();
            assert_eq!(
                (g.w, g.h, g.anchor_x, g.anchor_y),
                (f.w, f.h, f.anchor_x, f.anchor_y)
            );
            assert!(
                pixels(&a, f) == pixels(&b, g),
                "{:?} {} {}",
                f.anim,
                f.facing,
                f.index
            );
        }
        // With its own frames a set is drawn from them, not synthesised.
        assert_eq!(a.decay_look(h, 0), None, "its own frames");
        for facing8 in 0..8 {
            let (real, _) = a.frame_at(h, facing8, Anim::Decay, 0).unwrap();
            assert_eq!(real.anim, Anim::Decay);
        }
        for facing8 in 0..8 {
            let last = b.frame_at(h, facing8, Anim::Death, u32::MAX).unwrap();
            assert_eq!(last.0.index, 7);
            for k in 0..decay.frames {
                let t = k * decay.frame_ms + decay.frame_ms / 2;
                assert_eq!(b.frame_at(h, facing8, Anim::Decay, t), Some(last));
                let look = b.decay_look(h, t).unwrap();
                let step = k as f32 / 3.0;
                assert_eq!(look.fade, (9.0 * step).round() as u8);
                assert!((look.sink - DECAY_SINK * step).abs() < 1e-6);
            }
        }
        assert_eq!(b.decay_look(h, 0), Some(DecayLook { fade: 0, sink: 0.0 }));
        assert_eq!(
            b.decay_look(h, u32::MAX),
            Some(DecayLook {
                fade: 9,
                sink: DECAY_SINK
            })
        );
        // Faded nine twentieths: the exporter's 55% on the last frame.
        assert!((1.0 - 9.0 / f32::from(DECAY_FADE_STEPS) - DECAY_FADE).abs() < 1e-6);
    }

    /// A match's sides can have only the units their civilisations are not
    /// denied; a side with none, every unit. What a loadout keeps follows,
    /// and nothing but optional units is ever left out.
    #[test]
    fn a_loadout_holds_the_units_its_sides_can_have() {
        use sim::Civ;
        let greek = Loadout::of_civs(&[Some(Civ::Greeks), Some(Civ::Greeks)]);
        assert_eq!(greek.archs, Architectures::FIRST);
        for k in [kinds::CHARIOT_ARCHER, kinds::HORSE_ARCHER] {
            assert!(!greek.units.contains(k));
            assert!(!greek.keeps(
                kinds::info(k)
                    .name
                    .to_lowercase()
                    .replace(' ', "_")
                    .as_str()
            ));
        }
        for k in [
            kinds::HOPLITE,
            kinds::VILLAGER,
            kinds::GAZELLE,
            kinds::FISH,
            kinds::RELIC,
            kinds::HOUSE,
            kinds::TREE,
        ] {
            assert!(greek.units.contains(k), "{k}");
        }
        assert!(greek.keeps("hoplite") && greek.keeps("house") && !greek.keeps("house_egyptian"));
        assert!(
            !greek.keeps("chariot_archer") && greek.keeps("tree_2") && greek.keeps("decor_rock_1")
        );
        let two = Loadout::of_civs(&[Some(Civ::Greeks), Some(Civ::Egyptians)]);
        assert_eq!(two.units, Units::of_civ(None), "between them, every unit");
        assert!(two.covers(greek) && !greek.covers(two));
        assert_eq!(Loadout::of_civs(&[None]).units, Units::of_civ(None));
        assert!(Loadout::ALL.covers(two) && Units::ALL.covers(Units::of_civ(None)));
        assert_eq!(
            greek
                .units
                .with(kinds::CHARIOT_ARCHER)
                .with(kinds::HORSE_ARCHER),
            Units::of_civ(None)
        );
        assert_eq!(
            greek.units.with(kinds::TOWN_CENTER),
            greek.units,
            "a building is always there"
        );
        assert_eq!(
            format!("{greek}"),
            "Greek buildings, 24 of 26 units"
                .replace("24", &(Units::of_civ(None).len() - 2).to_string())
                .replace("26", &Units::of_civ(None).len().to_string())
        );
    }

    /// With the new art on, an indexed set is decoded only if it is still
    /// drawn: never one of a kind some kept colour set draws, of any age or
    /// architecture, nor one of a unit left out; a colour set only if the
    /// loadout keeps it. With no colour sets (the new art off), every
    /// indexed set as before.
    #[test]
    fn only_what_is_drawn_is_decoded() {
        let sets = [
            ("house", false),
            ("house_tool", false),
            ("house_egyptian_iron", false),
            ("chariot_archer", false),
            ("hoplite", false),
            ("scout", false),
            ("house", true),
            ("house_egyptian", true),
            ("hoplite", true),
            ("chariot_archer", true),
        ];
        let greek = Loadout::of_civs(&[Some(sim::Civ::Greeks)]);
        assert_eq!(
            worth_decoding(&sets, greek),
            [false, false, false, false, false, true, true, false, true, false]
        );
        assert_eq!(
            worth_decoding(&sets, Loadout::ALL),
            [false, false, false, false, false, true, true, true, true, true]
        );
        let off: Vec<_> = sets.iter().copied().filter(|s| !s.1).collect();
        assert!(worth_decoding(&off, greek).iter().all(|&d| d));
    }

    /// A GPU that allows smaller textures gets an atlas of smaller pages,
    /// more of them, with every frame the same: the same size, anchor and
    /// pixels. At 8192, the atlas is the one the game has always built.
    #[test]
    fn a_smaller_texture_limit_packs_the_same_frames_onto_smaller_pages() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (sheets, errors) = crate::sheets::load_art_for(
            Some(&root.join("assets/sprites")),
            Some(&root.join("assets/look")),
            true,
            Loadout::of_civs(&[Some(sim::Civ::Greeks)]),
        );
        assert!(errors.is_empty(), "{errors:?}");
        let big = Atlas::with_sheets(&sheets);
        let small = Atlas::with_sheets_max(&sheets, 2048);
        assert!(big.largest_side() > 2048, "a big atlas to start with");
        assert!(small.largest_side() <= 2048);
        assert!(small.colour_pages > 1);
        assert_eq!(big.frames().len(), small.frames().len());
        let at = |atlas: &Atlas, f: &Frame, x: u32, y: u32| {
            let (px, py) = (f.x as u32 + x, f.y as u32 + y);
            (
                atlas.rgba_at(f.page, px, py),
                atlas.mask_at(f.page, px, py),
                atlas.index_at(f.page, px, py),
            )
        };
        for (n, f) in big.frames().iter().enumerate() {
            let key = (f.kind, f.facing, f.anim, f.index);
            // Each frame is filed as the frame of its key, or as the
            // shadow cut from it; the smaller atlas files it the same.
            let i = if big.lookup.get(&key) == Some(&n) {
                small.lookup[&key]
            } else {
                assert_eq!(big.shadows.get(&key), Some(&n));
                small.shadows[&key]
            };
            let g = &small.frames[i];
            assert_eq!(
                (g.w, g.h, g.anchor_x, g.anchor_y, g.scale),
                (f.w, f.h, f.anchor_x, f.anchor_y, f.scale)
            );
            assert_eq!(g.page & COLOUR_PAGE, f.page & COLOUR_PAGE);
            for y in (0..f.h as u32).step_by(3) {
                for x in (0..f.w as u32).step_by(3) {
                    assert_eq!(at(&big, f, x, y), at(&small, g, x, y));
                }
            }
        }
        // Off, at 8192, exactly as before: two full pages 8192 wide.
        let (old, _) = crate::sheets::load_art(Some(&root.join("assets/sprites")), None, false);
        let old = Atlas::with_sheets(&old);
        assert_eq!(
            (old.width, old.height, old.colour_pages),
            (ATLAS_WIDTH, ATLAS_PAGE_HEIGHT, 0)
        );
    }

    /// The skyline packer lays every rectangle inside its page, a pixel
    /// clear of every other; pages past the first are no taller than they
    /// need be. (On the game's frames it packs about 8% tighter than
    /// shelves: `tests/atlas_memory.rs`.)
    #[test]
    fn skyline_packs_without_overlap() {
        let mut sizes = Vec::new();
        let mut r = 7u32;
        for _ in 0..400 {
            r = r.wrapping_mul(1_103_515_245).wrapping_add(12345);
            sizes.push((8 + (r >> 8) % 120, 8 + (r >> 20) % 90));
        }
        sizes.sort_by_key(|s| std::cmp::Reverse(s.1));
        let (spots, pages, _) = skyline(&mut sizes.iter().copied(), 512, 512);
        for (i, (&(w, h), &(p, x, y))) in sizes.iter().zip(&spots).enumerate() {
            assert!(x + w <= 512 && y + h <= 512 && p < pages);
            for (&(w2, h2), &(p2, x2, y2)) in sizes.iter().zip(&spots).skip(i + 1) {
                let apart = p != p2 || x + w < x2 || x2 + w2 < x || y + h < y2 || y2 + h2 < y;
                assert!(
                    apart,
                    "{:?} and {:?} touch",
                    (p, x, y, w, h),
                    (p2, x2, y2, w2, h2)
                );
            }
        }
        // Pages past the first are as short as still fit the frames.
        let (w, h, n) = colour_size(&sizes, 256, skyline);
        assert!(n > 1 && w == 256 && h <= 256 && h % 64 == 0);
        assert!(skyline(&mut sizes.iter().copied(), w, h).1 == n);
        assert!(h == 64 || skyline(&mut sizes.iter().copied(), w, h - 64).1 > n);
    }

    /// What the atlas will cost once the units are exported without decay
    /// frames (`docs/look/units.md`, "Memory"): a report, run by hand
    /// beside `tests/atlas_memory.rs`:
    /// `cargo test --release -p view projected_memory -- --ignored --nocapture`.
    #[test]
    #[ignore = "a report on the real art; run by hand"]
    fn projected_memory_without_decay_frames() {
        use sim::Civ;
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mib = |b: usize| b as f64 / (1024.0 * 1024.0);
        for (label, loadout) in [
            ("title / diorama", Loadout::FIRST),
            ("Greeks only", Loadout::of_civs(&[Some(Civ::Greeks)])),
            (
                "Greeks v Egyptians",
                Loadout::of_civs(&[Some(Civ::Greeks), Some(Civ::Egyptians)]),
            ),
            (
                "Egyptians v Shang",
                Loadout::of_civs(&[Some(Civ::Egyptians), Some(Civ::Shang)]),
            ),
            (
                "four architectures",
                Loadout::of_civs(&[
                    Some(Civ::Greeks),
                    Some(Civ::Egyptians),
                    Some(Civ::Assyrians),
                    Some(Civ::Shang),
                ]),
            ),
        ] {
            let (sheets, _) = crate::sheets::load_art_for(
                Some(&root.join("assets/sprites")),
                Some(&root.join("assets/look")),
                true,
                loadout,
            );
            let sheets: Vec<_> = sheets
                .into_iter()
                .map(|s| {
                    if s.colour
                        && s.decay == crate::sheets::Decay::Frames
                        && s.animations.iter().any(|a| a.name == "decay")
                    {
                        s.without_decay_frames()
                    } else {
                        s
                    }
                })
                .collect();
            for max in [8192, 4096] {
                let a = Atlas::with_sheets_max(&sheets, max);
                println!(
                    "| {label:<20} max {max} | {}x{}x{} {:.1} | {}x{}x{} {:.1} | {:.1} |",
                    a.width,
                    a.height,
                    a.pages,
                    mib(a.indices.len()),
                    a.colour_width,
                    a.colour_height,
                    a.colour_pages,
                    mib(a.colour.len() + a.mask.len()),
                    mib(a.indices.len() + a.colour.len() + a.mask.len()),
                );
            }
        }
    }

    /// The fixture sets the HUD's pictures are tested on: a town centre
    /// and a house in the first and the Egyptian architectures, each with
    /// an early look, a barracks of the first, and a villager.
    fn hud_sheets(test: &str) -> Vec<crate::sheets::Sheet> {
        use crate::sheets::fixture;
        let mut sheets: Vec<_> = ["town_center", "house"]
            .iter()
            .flat_map(|k| {
                ["", "_early", "_egyptian", "_egyptian_early"]
                    .map(|a| fixture::building(test, &format!("{k}{a}")))
            })
            .collect();
        sheets.push(fixture::building(test, "barracks"));
        sheets.push(fixture::building(test, "villager"));
        sheets
    }

    /// The device scales the picture tests bake for, the Egyptians' buttons.
    fn egyptian_spec(scale: f32) -> SkinSpec {
        SkinSpec::at_scale(scale, Architectures::of_sides(&[Some(sim::Civ::Egyptians)]))
    }

    /// The bucket a frame of the pictures is filed at.
    fn bucket_of(f: &Frame) -> u8 {
        f.facing & 3
    }

    /// The portraits and icons of `a`: (kind, facing, index, pixels).
    fn pictures_of(a: &Atlas) -> Vec<(KindId, u8, u8, Vec<u8>)> {
        let mut out: Vec<_> = a
            .frames()
            .iter()
            .filter(|f| f.page & COLOUR_PAGE != 0 && crate::skin::is_picture(f.kind))
            .map(|f| {
                let mut px = Vec::new();
                for y in 0..f.h as u32 {
                    for x in 0..f.w as u32 {
                        px.extend(a.rgba_at(f.page, f.x as u32 + x, f.y as u32 + y));
                        px.push(a.mask_at(f.page, f.x as u32 + x, f.y as u32 + y));
                    }
                }
                (f.kind, f.facing, f.index, px)
            })
            .collect();
        out.sort();
        out
    }

    /// A colour frame's key, page, place and pixels.
    type Placed = (KindId, u8, u8, u8, u16, u16, Vec<u8>);

    /// Every other colour frame of `a`, with its place: what a rebake must
    /// not disturb.
    fn others_of(a: &Atlas) -> Vec<Placed> {
        let mut out: Vec<_> = a
            .frames()
            .iter()
            .filter(|f| f.page & COLOUR_PAGE != 0 && !crate::skin::is_picture(f.kind))
            .map(|f| {
                let mut px = Vec::new();
                for y in 0..f.h as u32 {
                    for x in 0..f.w as u32 {
                        px.extend(a.rgba_at(f.page, f.x as u32 + x, f.y as u32 + y));
                    }
                }
                (f.kind, f.facing, f.index, f.page, f.x, f.y, px)
            })
            .collect();
        out.sort();
        out
    }

    /// Pictures are baked at the one size the window draws at, and only the
    /// ones something draws (`docs/look/ui.md`, "Pictures: size"): no
    /// other scale's, no stage's but the portrait, no button picture for a
    /// look only the enemy has, no queue picture for a building.
    #[test]
    fn pictures_are_baked_for_the_scale_in_use_and_what_is_drawn() {
        use crate::skin::{Look, BIG, PANEL, PORTRAIT_ID, SMALL_CROP, STATE_STAGE};
        let sheets = hud_sheets("pictures-wanted");
        let spec = egyptian_spec(1.25);
        assert_eq!(spec.pictures, crate::skin::Pictures::At(1));
        let a = Atlas::with_sheets_spec(&sheets, ATLAS_PAGE_HEIGHT, Some(spec));
        let every = Atlas::with_sheets_skinned(&sheets, ATLAS_PAGE_HEIGHT, true);
        assert_eq!(a.skin_spec(), Some(spec));
        let pics = |a: &Atlas| {
            a.frames()
                .iter()
                .filter(|f| crate::skin::is_picture(f.kind))
                .count()
        };
        assert!(
            pics(&a) > 0 && pics(&a) * 3 < pics(&every),
            "{} of {}",
            pics(&a),
            pics(&every)
        );
        for f in a
            .frames()
            .iter()
            .filter(|f| crate::skin::is_picture(f.kind))
        {
            assert_eq!(bucket_of(f), 1, "{f:?}");
        }
        let has = |kind: KindId, slot: u8, state: u8, pic: u8| {
            a.frame_exact(
                PORTRAIT_ID + kind,
                Look { slot, state }.facing(1),
                Look { slot, state }.index(pic),
            )
            .is_some()
        };
        // The slots: 4 and 0 the first architecture's early and late look,
        // 9 and 5 the Egyptians'. The player is Egyptian.
        for slot in [9, 5] {
            for pic in [BIG, SMALL_CROP, PANEL] {
                assert!(
                    has(kinds::HOUSE, slot, 0, pic),
                    "slot {slot}, picture {pic}"
                );
            }
        }
        for slot in [4, 0] {
            assert!(
                !has(kinds::HOUSE, slot, 0, BIG),
                "an enemy-only look has no button picture"
            );
            for pic in [SMALL_CROP, PANEL] {
                assert!(
                    has(kinds::HOUSE, slot, 0, pic),
                    "slot {slot}, picture {pic}"
                );
            }
        }
        // A building's stages: the portrait only, in every look.
        for slot in [9, 5, 4, 0] {
            for stage in 0..3 {
                let state = STATE_STAGE + stage;
                assert!(
                    has(kinds::HOUSE, slot, state, PANEL),
                    "slot {slot}, stage {stage}"
                );
                for pic in [0, BIG, SMALL_CROP] {
                    assert!(!has(kinds::HOUSE, slot, state, pic));
                }
            }
        }
        // The queue shows trained units, not buildings.
        assert!(has(kinds::VILLAGER, 0, 0, 0));
        assert!(!has(kinds::HOUSE, 9, 0, 0));
        // Units do not stand at a stage.
        assert!(!has(kinds::VILLAGER, 0, STATE_STAGE, PANEL));
        // The resource bar's icons, at the one size too.
        assert!(a
            .frames()
            .iter()
            .all(
                |f| !(crate::skin::ICON_ID..crate::skin::ICON_ID + 4).contains(&f.kind)
                    || bucket_of(f) == 1
            ));
    }

    /// The HUD can ask for a picture of any look an owner of any
    /// architecture in any age wears (the panel, the chips), and of the
    /// local player's (the buttons, the queue), in any state a site is in:
    /// every one asked for at the baked size is there, and none needs
    /// another size (`Atlas::picture_misses`).
    #[test]
    fn every_picture_the_hud_can_ask_for_is_baked() {
        use crate::skin::{BIG, PANEL, PORTRAIT_ID, SMALL_CROP, STATE_STAGE, STATE_STANDING};
        let sheets = hud_sheets("pictures-asked");
        for (scale, archs) in [
            (1.25, [Some(sim::Civ::Egyptians)]),
            (2.0, [Some(sim::Civ::Greeks)]),
        ] {
            let spec = SkinSpec::at_scale(scale, Architectures::of_sides(&archs));
            let a = Atlas::with_sheets_spec(&sheets, ATLAS_PAGE_HEIGHT, Some(spec));
            let b = crate::skin::Pictures::bucket_for(scale);
            let mut checked = 0;
            for kind in crate::skin::source_kinds() {
                // The kinds the fixtures have sets of.
                if ![
                    kinds::HOUSE,
                    kinds::TOWN_CENTER,
                    kinds::BARRACKS,
                    kinds::VILLAGER,
                ]
                .contains(&kind)
                {
                    continue;
                }
                checked += 1;
                let info = kinds::info(kind);
                let site = info.buildable && !info.mobile;
                for arch in 0..4u8 {
                    for age in 0..4u8 {
                        let look = a.hud_look(kind, age, arch, STATE_STANDING);
                        let pic = |look, pic| a.picture(PORTRAIT_ID + kind, look, pic, b);
                        assert!(pic(look, PANEL).is_some(), "{kind} {age} {arch}: panel");
                        assert!(pic(look, SMALL_CROP).is_some(), "{kind} {age} {arch}: chip");
                        if spec.buttons.contains(arch)
                            && (info.buildable || info.trained_at.is_some())
                        {
                            assert!(pic(look, BIG).is_some(), "{kind} {age} {arch}: button");
                            if info.mobile {
                                assert!(pic(look, 0).is_some(), "{kind} {age} {arch}: queue");
                            }
                        }
                        if site {
                            for stage in 0..3 {
                                let look = a.hud_look(kind, age, arch, STATE_STAGE + stage);
                                assert!(
                                    pic(look, PANEL).is_some(),
                                    "{kind} {age} {arch}: stage {stage}"
                                );
                            }
                        }
                    }
                }
            }
            assert_eq!(checked, 4);
            assert_eq!(a.picture_misses(), 0, "scale {scale}");
        }
    }

    /// A picture asked for at a size that was not baked is drawn at the
    /// size that was, and counted; one the kind has none of at all is not.
    #[test]
    fn a_picture_at_another_size_falls_back_to_the_baked_one_and_is_counted() {
        use crate::skin::{Look, PANEL, PORTRAIT_ID};
        let sheets = hud_sheets("pictures-fallback");
        let a = Atlas::with_sheets_spec(&sheets, ATLAS_PAGE_HEIGHT, Some(egyptian_spec(1.25)));
        let look = a.hud_look(kinds::HOUSE, 0, 1, 0);
        let at = |bucket| {
            a.picture(PORTRAIT_ID + kinds::HOUSE, look, PANEL, bucket)
                .copied()
        };
        let baked = at(1).expect("baked");
        assert_eq!(a.picture_misses(), 0);
        assert_eq!(at(3), Some(baked), "the baked size stands in");
        assert_eq!(a.picture_misses(), 1);
        assert!(a
            .picture(PORTRAIT_ID + kinds::MARKET, Look::default(), PANEL, 3)
            .is_none());
        assert_eq!(a.picture_misses(), 1, "no picture is no miss");
    }

    /// Changing the scale bakes the new size and takes the old away, in
    /// place: every other frame is where it was and unchanged, and the
    /// pictures are the ones a fresh atlas for that scale has; with the
    /// pages laid afresh, the same pictures and the same frames.
    #[test]
    fn rebaking_for_another_scale_gives_the_pictures_a_fresh_atlas_has() {
        let sheets = hud_sheets("pictures-rebake");
        let a = |spec| Atlas::with_sheets_spec(&sheets, ATLAS_PAGE_HEIGHT, Some(spec));
        let (s125, s2, s15) = (egyptian_spec(1.25), egyptian_spec(2.0), egyptian_spec(1.5));
        let mut atlas = a(s125);
        let before = others_of(&atlas);
        assert_eq!(
            atlas.rebake_pictures(s125, ATLAS_PAGE_HEIGHT),
            Rebaked::Unchanged
        );
        assert_eq!(
            atlas.rebake_pictures(s2, ATLAS_PAGE_HEIGHT),
            Rebaked::InPlace
        );
        assert_eq!(atlas.skin_spec(), Some(s2));
        assert_eq!(pictures_of(&atlas), pictures_of(&a(s2)));
        assert!(atlas
            .frames()
            .iter()
            .filter(|f| crate::skin::is_picture(f.kind))
            .all(|f| bucket_of(f) == 3));
        assert_eq!(others_of(&atlas), before, "nothing else moved");
        // The pages are no taller than a fresh atlas's need be.
        assert!(atlas.colour.len() <= a(s2).colour.len() * 2);
        // Back, and to a bucket none of the sources has pictures for yet.
        assert_eq!(
            atlas.rebake_pictures(s125, ATLAS_PAGE_HEIGHT),
            Rebaked::InPlace
        );
        assert_eq!(pictures_of(&atlas), pictures_of(&a(s125)));
        assert_eq!(
            atlas.rebake_pictures(s15, ATLAS_PAGE_HEIGHT),
            Rebaked::InPlace
        );
        assert_eq!(pictures_of(&atlas), pictures_of(&a(s15)));
        // The local player's architecture alone changes what is baked.
        let greek = SkinSpec::at_scale(1.5, Architectures::FIRST);
        assert_eq!(
            atlas.rebake_pictures(greek, ATLAS_PAGE_HEIGHT),
            Rebaked::InPlace
        );
        assert_eq!(pictures_of(&atlas), pictures_of(&a(greek)));
        assert_eq!(others_of(&atlas), before);
        // Laid afresh: the same frames and the same pictures, wherever.
        assert_eq!(atlas.rebake(s2, ATLAS_PAGE_HEIGHT, false), Rebaked::Moved);
        assert_eq!(pictures_of(&atlas), pictures_of(&a(s2)));
        let strip = |v: Vec<Placed>| -> Vec<_> {
            v.into_iter()
                .map(|(k, f, i, _, _, _, px)| (k, f, i, px))
                .collect()
        };
        assert_eq!(strip(others_of(&atlas)), strip(before));
        assert_eq!(atlas.skin_spec(), Some(s2));
        // And the atlas still rebakes in place afterwards.
        assert_eq!(
            atlas.rebake_pictures(s125, ATLAS_PAGE_HEIGHT),
            Rebaked::InPlace
        );
        assert_eq!(pictures_of(&atlas), pictures_of(&a(s125)));
        // Without the skin there is nothing to bake.
        let mut plain = Atlas::with_sheets(&sheets);
        assert_eq!(
            plain.rebake_pictures(s2, ATLAS_PAGE_HEIGHT),
            Rebaked::Unchanged
        );
    }
}
