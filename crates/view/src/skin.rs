//! The new look's UI skin (`docs/look/ui.md`): a painted, sunlit
//! parchment-and-bronze dress for the same HUD and screens, drawn with the
//! new art on (`Settings::new_art`). Off, nothing here is used and the UI is
//! the old one to the pixel.
//!
//! Everything the skin draws is a frame on the atlas's colour pages, so the
//! GPU renderer and the software rasteriser draw it exactly as they draw the
//! new art: no shader or pipeline of its own. The frames are made when the
//! atlas is built ([`frames`]):
//!
//! - **Text**: glyphs of two open-licensed faces (`assets/ui/OFL.txt`),
//!   baked by `tools/look/ui_font.py` into a coverage atlas at every cap
//!   height the UI asks for, coloured here with the skin's inks. Text is
//!   always drawn at a bake's own pixel size, so it is crisp at any UI
//!   scale ([`Font`]).
//! - **Boxes**: panels, buttons, chips, troughs and plates as nine-slice
//!   pieces, rendered for each of a few device scales ([`BUCKETS`]) so their
//!   rounded corners and lines land on whole device pixels; and their soft
//!   drop shadow, the sheen that bevels them and the parchment's grain.
//! - **Icons**: the resources' and the units' and buildings' own new art,
//!   area-filtered down to icon size at the same device scales.
//!
//! The UI is laid out in HUD pixels as before; only how a box or a line of
//! text is painted changes, so every hit box is the old one.

use std::collections::HashMap;
use std::sync::LazyLock;

use sim::entity::KindId;

/// An sRGB colour with straight alpha.
pub type Rgba = [u8; 4];

// ----- palette (`docs/look/ui.md`, "Palette"), from the buildings'
// pigments in `tools/look/lib.py` `PAL` -----------------------------------

/// The panels' parchment: `PAL["plaster"]`, warmed.
pub const PARCHMENT: Rgba = [241, 229, 199, 255];
/// A button at rest: `PAL["limestone"]` lifted toward the parchment.
pub const STONE: Rgba = [228, 207, 160, 255];
/// A hovered button: the lit side of the limestone.
pub const STONE_LIT: Rgba = [247, 232, 190, 255];
/// A greyed button: the parchment with the colour drained.
pub const STONE_DIM: Rgba = [204, 196, 180, 255];
/// The deep ink the text is in: `PAL["wood_dark"]` toward black.
pub const INK: Rgba = [44, 28, 18, 255];
/// Headings and the gold role on parchment: `PAL["tile_dark"]` deepened,
/// a rubric.
pub const RUBRIC: Rgba = [128, 42, 20, 255];
/// Text on a dark chip: `PAL["linen"]`.
pub const CREAM: Rgba = [250, 243, 226, 255];
/// Text on a greyed button.
pub const MUTED: Rgba = [84, 74, 62, 255];
/// The frames' outer edge: `PAL["bronze"]` in shadow.
pub const BRONZE_DARK: Rgba = [96, 60, 26, 255];
/// The frames' bronze: `PAL["bronze"]`.
pub const BRONZE: Rgba = [204, 143, 61, 255];
/// The thin gold line inside a panel's edge: `PAL["gold"]`, a touch deeper.
pub const GOLD_LINE: Rgba = [222, 172, 62, 255];
/// The accent: `PAL["lapis"]`.
pub const LAPIS: Rgba = [31, 56, 158, 255];
/// Warnings: `PAL["terracotta"]` deepened so cream text reads on it.
pub const TERRACOTTA: Rgba = [166, 60, 32, 255];
/// A softer warning wash, for a flashed resource.
pub const TERRACOTTA_LIGHT: Rgba = [236, 178, 150, 255];
/// The gold chip (the idle count, the controls hint): `PAL["yellow_ochre"]`.
pub const OCHRE: Rgba = [236, 190, 92, 255];
/// Health, full: `PAL["malachite"]`.
pub const MALACHITE: Rgba = [46, 150, 84, 255];
/// Health, low: `PAL["red_ochre"]`.
pub const RED_OCHRE: Rgba = [196, 58, 38, 255];
/// Progress: `PAL["gold"]`.
pub const GOLD: Rgba = [240, 180, 48, 255];
/// A bar's trough, the minimap's well: `PAL["wood_dark"]`.
pub const TROUGH: Rgba = [66, 44, 26, 255];
/// A grey for what is lost: `PAL["iron"]` warmed.
pub const PEWTER: Rgba = [150, 140, 126, 255];
/// A light grey.
pub const PEWTER_LIGHT: Rgba = [200, 192, 178, 255];
/// A deep green.
pub const MALACHITE_DARK: Rgba = [30, 100, 56, 255];
/// The backdrop behind a screen with no world behind it.
pub const BACKDROP: Rgba = [34, 26, 20, 255];
/// A warm dark laid over the menu diorama behind a screen that is a
/// panel on its own (setup, load, settings): the world stays in sight but
/// the panel reads.
pub const DIM: Rgba = [24, 16, 10, 112];
/// One step of the vignette, laid in nested bands towards the window's
/// edge.
pub const VIGNETTE: Rgba = [24, 16, 10, 9];

/// The text-on-surface pairs the skin draws, each of which must meet WCAG
/// AA (4.5:1): `(text, surface, what)`.
pub const TEXT_PAIRS: [(Rgba, Rgba, &str); 14] = [
    (INK, PARCHMENT, "text on a panel"),
    (RUBRIC, PARCHMENT, "a heading on a panel"),
    (INK, STONE, "a button's label"),
    (INK, STONE_LIT, "a hovered button's label"),
    (MUTED, STONE_DIM, "a greyed button's label"),
    (CREAM, TERRACOTTA, "a warning"),
    (INK, TERRACOTTA_LIGHT, "a flashed resource"),
    (INK, OCHRE, "a gold chip"),
    (RUBRIC, STONE, "a heading on a button"),
    (CREAM, LAPIS, "text on the accent"),
    (INK, GOLD, "a value on a progress bar"),
    (CREAM, TROUGH, "a key on its key cap"),
    (RUBRIC, STONE_DIM, "LOCKED on a greyed button"),
    (MUTED, PARCHMENT, "the controls hint on the resource bar"),
];

/// WCAG 2 contrast ratio of two opaque sRGB colours.
pub fn contrast(a: Rgba, b: Rgba) -> f32 {
    let lum = |c: Rgba| {
        let ch = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c[0]) + 0.7152 * ch(c[1]) + 0.0722 * ch(c[2])
    };
    let (la, lb) = (lum(a), lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

// ----- inks ---------------------------------------------------------------

/// The colours text is baked in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    /// [`INK`], on parchment and stone.
    Ink = 0,
    /// [`RUBRIC`], headings and the old gold.
    Rubric = 1,
    /// [`CREAM`], on a dark chip.
    Cream = 2,
    /// [`MUTED`], on a greyed button.
    Muted = 3,
}

impl Ink {
    /// Every ink, in frame order.
    pub const ALL: [Ink; 4] = [Ink::Ink, Ink::Rubric, Ink::Cream, Ink::Muted];

    /// Its colour.
    pub const fn rgba(self) -> Rgba {
        match self {
            Ink::Ink => INK,
            Ink::Rubric => RUBRIC,
            Ink::Cream => CREAM,
            Ink::Muted => MUTED,
        }
    }
}

// ----- the font -----------------------------------------------------------

/// Which face.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    /// Carlito Bold: the HUD's text.
    Sans = 0,
    /// Caladea Bold: headings and titles.
    Serif = 1,
}

/// One glyph of a bake, in device pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct Glyph {
    /// Its rectangle in `assets/ui/font.png`; `w == 0` for a blank.
    pub x: u16,
    /// Atlas rectangle.
    pub y: u16,
    /// Atlas rectangle.
    pub w: u16,
    /// Atlas rectangle.
    pub h: u16,
    /// Its top left from the pen on the baseline.
    pub bx: i16,
    /// Its top left from the pen on the baseline.
    pub by: i16,
    /// How far the pen moves.
    pub advance: f32,
}

/// A face at one cap height.
#[derive(Clone, Debug)]
pub struct Bake {
    /// Which face.
    pub face: Face,
    /// The cap height it was baked for, device px.
    pub cap: u16,
    /// The height its capitals are drawn, device px.
    pub drawn: u16,
    /// Its size in px (the em).
    pub size: f32,
    /// Only the title set: no lower punctuation, two inks.
    pub title: bool,
    /// Glyphs by ASCII code; `None` where not baked.
    pub glyphs: Vec<Option<Glyph>>,
}

/// The two faces' metrics and every bake (`assets/ui/font.txt`).
#[derive(Debug)]
pub struct Font {
    /// Tracking, em, by [`Face`].
    pub tracking: [f32; 2],
    /// Kerning, em, by face and pair of ASCII codes.
    pub kern: [HashMap<(u8, u8), f32>; 2],
    /// Every bake, in file order.
    pub bakes: Vec<Bake>,
}

/// The baked metrics.
pub const FONT_TXT: &str = include_str!("../../../assets/ui/font.txt");
/// The baked coverage.
pub const FONT_PNG: &[u8] = include_bytes!("../../../assets/ui/font.png");

/// The font, parsed once.
pub static FONT: LazyLock<Font> = LazyLock::new(|| Font::parse(FONT_TXT));

impl Font {
    /// Parses the metrics file `tools/look/ui_font.py` writes.
    pub fn parse(text: &str) -> Font {
        let mut font = Font {
            tracking: [0.0; 2],
            kern: [HashMap::new(), HashMap::new()],
            bakes: Vec::new(),
        };
        let mut face = Face::Sans;
        let face_of = |s: &str| {
            if s == "serif" {
                Face::Serif
            } else {
                Face::Sans
            }
        };
        for line in text.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let num = |i: usize| f.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
            match f.first().copied() {
                Some("face") => {
                    face = face_of(f[1]);
                    font.tracking[face as usize] = num(2);
                }
                Some("kern") => {
                    font.kern[face as usize].insert((num(1) as u8, num(2) as u8), num(3));
                }
                Some("bake") => font.bakes.push(Bake {
                    face: face_of(f[1]),
                    cap: num(2) as u16,
                    size: num(3),
                    drawn: num(5) as u16,
                    title: false,
                    glyphs: vec![None; 128],
                }),
                Some("glyph") => {
                    if let Some(b) = font.bakes.last_mut() {
                        let code = num(1) as usize;
                        if code < 128 {
                            b.glyphs[code] = Some(Glyph {
                                x: num(2) as u16,
                                y: num(3) as u16,
                                w: num(4) as u16,
                                h: num(5) as u16,
                                bx: num(6) as i16,
                                by: num(7) as i16,
                                advance: num(8),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        for b in &mut font.bakes {
            b.title = b.glyphs[b';' as usize].is_none();
        }
        font
    }

    /// The bake of `face` nearest `cap` device px that has `ink`: the one
    /// whose drawn capitals are closest by ratio. Its index.
    pub fn pick(&self, face: Face, cap: f32, ink: Ink) -> Option<usize> {
        self.pick_in(face, cap, ink)
            .or_else(|| self.pick_in(Face::Sans, cap, ink))
    }

    fn pick_in(&self, face: Face, cap: f32, ink: Ink) -> Option<usize> {
        self.bakes
            .iter()
            .enumerate()
            .filter(|(_, b)| b.face == face && has_ink(b, ink))
            .min_by(|(_, a), (_, b)| {
                let d = |x: &Bake| (x.drawn as f32 / cap.max(1.0)).ln().abs();
                d(a).total_cmp(&d(b))
            })
            .map(|(i, _)| i)
    }

    /// The tracking between two letters of a bake, whole device px. The
    /// sans is set tight: rounded to the nearest pixel a 10.5 px cap would
    /// take a whole pixel a letter, 5% wider than the same words at 1x
    /// and enough to cut a label that fits its button at 1x; so it is
    /// rounded down, and a pixel comes only where the type is large.
    /// The serif, which is for headings, rounds to the nearest.
    pub fn track_px(&self, b: &Bake) -> f32 {
        let t = self.tracking[b.face as usize] * b.size;
        match b.face {
            Face::Sans => t.floor(),
            Face::Serif => t.round(),
        }
    }

    /// The pen positions of `text` set in bake `bake`: each character's
    /// ASCII code (upper case) and its pen x in whole device px from the
    /// start, and the whole run's advance. Characters the bake lacks take
    /// a space's room.
    pub fn layout(&self, bake: usize, text: &str) -> (Vec<(u8, i32)>, f32) {
        let b = &self.bakes[bake];
        let face = b.face as usize;
        // The pen is fractional (the face's own advances); each glyph lands
        // on the nearest whole pixel.
        let track = self.track_px(b);
        // Capitals want a wider word space than the face's own.
        let space = b.glyphs[b' ' as usize]
            .map_or(0.0, |g| g.advance)
            .max((b.size * 0.3).round());
        let mut out = Vec::with_capacity(text.len());
        let mut pen = 0.0f32;
        let mut prev: Option<u8> = None;
        for ch in text.chars() {
            let c = ch.to_ascii_uppercase();
            let code = if c.is_ascii() { c as u8 } else { b'?' };
            let g = b.glyphs.get(code as usize).copied().flatten();
            if let (Some(p), Some(_)) = (prev, g) {
                pen += (self.kern[face].get(&(p, code)).copied().unwrap_or(0.0) * b.size).round();
            }
            out.push((code, pen.round() as i32));
            pen += match g {
                Some(_) if code == b' ' => space,
                Some(g) => g.advance,
                None => space,
            } + track;
            prev = g.map(|_| code);
        }
        let width = if out.is_empty() { 0.0 } else { pen - track };
        (out, width.max(0.0))
    }
}

/// Whether bake `b` was coloured in `ink`, to spare the atlas what is
/// never drawn: the sans in every ink, the serif's headings in ink and
/// rubric (and cream, for a warning in the resource bar), its title sizes
/// (the title and the banner) in rubric only.
/// Text in an ink a size lacks is set in the nearest size that has it.
pub fn has_ink(b: &Bake, ink: Ink) -> bool {
    match (b.face, b.title) {
        (Face::Sans, _) => true,
        (Face::Serif, false) => ink != Ink::Muted,
        (Face::Serif, true) => ink == Ink::Rubric,
    }
}

/// The face a text scale is set in: headings (twice the HUD's text and
/// up) in the serif, the rest in the sans. ([`Font::pick`] falls back to
/// the sans for an ink the serif is not baked in.)
pub fn face_for(scale: f32) -> Face {
    if scale >= 1.75 {
        Face::Serif
    } else {
        Face::Sans
    }
}

// ----- frame ids ----------------------------------------------------------

/// Glyphs: `FONT + bake`, facing the [`Ink`], index the ASCII code.
pub const FONT_ID: KindId = 64_000;
/// Box pieces: `BOX + style * 8 + bucket`, facing the [`Piece`].
pub const BOX_ID: KindId = 64_100;
/// Drop shadows: `SHADOW + bucket`, facing the [`Piece`].
pub const SHADOW_ID: KindId = 64_300;
/// Fills, the sheen and the grain: facing a [`Misc`].
pub const MISC_ID: KindId = 64_320;
/// Flat colours: `SOLID`, facing the colour's index in [`SOLIDS`].
pub const SOLID_ID: KindId = 64_330;
/// Resource icons: `ICON + resource index`, facing the bucket.
pub const ICON_ID: KindId = 64_340;
/// A kind's portrait: `PORTRAIT + kind`, facing the bucket. Kinds stay
/// under 1000.
pub const PORTRAIT_ID: KindId = 64_400;

/// The device scales the skin's pieces and icons are made for; a UI scale
/// between them uses the nearest.
pub const BUCKETS: [f32; 7] = [1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0];

/// The icons and portraits are made for the buckets up to this one (2x):
/// above it they are drawn at 2x's size, smaller than the layout's room
/// for them but crisp, to spare the atlas.
pub const ICON_BUCKETS: usize = 4;

/// The bucket nearest a device scale.
pub fn bucket(s: f32) -> usize {
    (0..BUCKETS.len())
        .min_by(|&a, &b| {
            let d = |i: usize| (BUCKETS[i] / s.max(0.1)).ln().abs();
            d(a).total_cmp(&d(b))
        })
        .unwrap_or(0)
}

/// Which device scales the HUD's pictures (icons, button pictures,
/// portraits, chips) are baked at (`docs/look/ui.md`, "Pictures: size"). The
/// painter draws every picture at the one icon bucket its device scale
/// (UI scale x display density) is nearest to, so an atlas holds that bucket's
/// and no other's, and is baked again when the scale moves to another
/// (`crate::sprites::Atlas::rebake_pictures`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pictures {
    /// At every icon bucket: for tests and tools that draw at several
    /// scales from one atlas.
    Every,
    /// At this icon bucket alone (below [`ICON_BUCKETS`]).
    At(u8),
}

impl Pictures {
    /// The bucket the painter draws pictures at for a device scale: the
    /// skin's nearest, no larger than the icon buckets go.
    pub fn bucket_for(device_scale: f32) -> u8 {
        bucket(device_scale).min(ICON_BUCKETS - 1) as u8
    }

    /// The pictures a window drawing at `device_scale` (device px per HUD
    /// px) needs.
    pub fn at_scale(device_scale: f32) -> Pictures {
        Pictures::At(Pictures::bucket_for(device_scale))
    }

    /// The icon buckets baked.
    pub fn buckets(self) -> std::ops::Range<usize> {
        match self {
            Pictures::Every => 0..ICON_BUCKETS,
            Pictures::At(b) => b as usize..b as usize + 1,
        }
    }

    /// The bucket the HUD's probes ask about, one that is baked.
    pub fn probe(self) -> u8 {
        match self {
            Pictures::Every => 0,
            Pictures::At(b) => b,
        }
    }
}

/// The flat colours the skin fills with, by index.
pub const SOLIDS: [Rgba; 27] = [
    PARCHMENT,
    STONE,
    STONE_LIT,
    STONE_DIM,
    INK,
    RUBRIC,
    CREAM,
    MUTED,
    BRONZE_DARK,
    BRONZE,
    GOLD_LINE,
    LAPIS,
    TERRACOTTA,
    TERRACOTTA_LIGHT,
    OCHRE,
    MALACHITE,
    RED_OCHRE,
    GOLD,
    TROUGH,
    BACKDROP,
    PEWTER,
    PEWTER_LIGHT,
    MALACHITE_DARK,
    [0, 0, 0, 96],
    [255, 255, 255, 255],
    DIM,
    VIGNETTE,
];

/// The index of a colour in [`SOLIDS`], if it is one.
pub fn solid_index(c: Rgba) -> Option<u8> {
    SOLIDS.iter().position(|s| *s == c).map(|i| i as u8)
}

/// The skin colour an old palette index paints as, for the rectangles the
/// UI still draws one by one; `None` keeps the palette's (a player's
/// colour, laid on by its row).
pub fn remap(idx: u8) -> Option<Rgba> {
    use crate::palette as p;
    Some(match idx {
        p::BLACK => BRONZE_DARK,
        p::BROWN_DARK | p::SAND => PARCHMENT,
        p::BROWN => STONE,
        p::TAN => STONE_LIT,
        p::GREY_DARK => STONE_DIM,
        p::GREY => PEWTER,
        p::GREY_LIGHT => PEWTER_LIGHT,
        p::GOLD_DARK => OCHRE,
        p::GOLD => GOLD,
        p::GOLD_LIGHT => GOLD_LINE,
        p::RED => RED_OCHRE,
        p::RED_DARK => TERRACOTTA,
        p::GREEN_LIGHT | p::GREEN => MALACHITE,
        p::GREEN_DARK => MALACHITE_DARK,
        p::WHITE => CREAM,
        _ => return None,
    })
}

/// The look of a box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// A panel: parchment in a bronze frame with a thin gold line inside.
    Panel = 0,
    /// A button at rest: limestone, bevelled, a bronze edge.
    Button = 1,
    /// A hovered button: lit, a gold edge.
    Hover = 2,
    /// A greyed button: drained, a soft edge.
    Disabled = 3,
    /// A warning chip: terracotta.
    Warn = 4,
    /// A gold chip.
    Gold = 5,
    /// A sunken trough, for a bar or the minimap.
    Trough = 6,
    /// A plate: a tooltip, a notice, a line of text over the world.
    Plate = 7,
    /// A soft warning wash: a flashed resource.
    Flash = 8,
    /// The accent: the chosen one of a row.
    Accent = 9,
}

impl Style {
    /// Every style, in id order.
    pub const ALL: [Style; 10] = [
        Style::Panel,
        Style::Button,
        Style::Hover,
        Style::Disabled,
        Style::Warn,
        Style::Gold,
        Style::Trough,
        Style::Plate,
        Style::Flash,
        Style::Accent,
    ];

    /// The ink text on it is in.
    pub const fn ink(self) -> Ink {
        match self {
            Style::Warn | Style::Accent => Ink::Cream,
            Style::Disabled => Ink::Muted,
            Style::Trough => Ink::Cream,
            _ => Ink::Ink,
        }
    }
}

/// The nine pieces of a box, and the frames a shadow is cut into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    /// Corner.
    TopLeft = 0,
    /// Edge, stretched across.
    Top = 1,
    /// Corner.
    TopRight = 2,
    /// Edge, stretched down.
    Left = 3,
    /// Fill.
    Fill = 4,
    /// Edge, stretched down.
    Right = 5,
    /// Corner.
    BottomLeft = 6,
    /// Edge, stretched across.
    Bottom = 7,
    /// Corner.
    BottomRight = 8,
}

/// The misc frames.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Misc {
    /// A vertical light-to-shade wash, laid over a box's inside.
    Sheen = 0,
    /// Parchment grain, tiled 1:1 in device px.
    Grain = 1,
}

/// The grain tile's side, device px.
pub const GRAIN: u32 = 96;

/// The tallest sheen baked to its own height ([`Misc::Sheen`], index
/// the height in device px); a taller box stretches index 0.
pub const SHEEN_EXACT: u32 = 96;

/// A box's corner piece size at bucket `b`, device px: the radius and the
/// lines inside it.
pub fn corner(style: Style, b: usize) -> u32 {
    let s = BUCKETS[b];
    let r = match style {
        Style::Panel => 6.0,
        Style::Plate | Style::Button | Style::Hover | Style::Disabled | Style::Accent => 4.0,
        _ => 3.0,
    };
    (r * s).round().max(2.0) as u32
}

/// A drop shadow's reach beyond its box, device px, at bucket `b`.
pub fn shadow_reach(b: usize) -> u32 {
    (4.0 * BUCKETS[b]).round() as u32
}

/// How far a drop shadow falls below its box, device px.
pub fn shadow_drop(b: usize) -> f32 {
    (2.0 * BUCKETS[b]).round()
}

/// Coverage of a pixel by a rounded rectangle `[0, w) x [0, h)` of corner
/// radius `r` inset by `k` px, 4 x 4 samples.
fn cover(px: u32, py: u32, w: f32, h: f32, r: f32, k: f32) -> f32 {
    let (x0, y0, x1, y1) = (k, k, w - k, h - k);
    let r = (r - k).max(0.0);
    let mut n = 0;
    for sy in 0..4 {
        for sx in 0..4 {
            let x = px as f32 + (sx as f32 + 0.5) / 4.0;
            let y = py as f32 + (sy as f32 + 0.5) / 4.0;
            if x < x0 || x >= x1 || y < y0 || y >= y1 {
                continue;
            }
            let cx = x.clamp(x0 + r, x1 - r);
            let cy = y.clamp(y0 + r, y1 - r);
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy <= r * r {
                n += 1;
            }
        }
    }
    n as f32 / 16.0
}

/// `top` over `under`, straight alpha.
fn over(top: [f32; 4], under: [f32; 4]) -> [f32; 4] {
    let a = top[3] + under[3] * (1.0 - top[3]);
    if a <= 0.0 {
        return [0.0; 4];
    }
    let ch = |i: usize| (top[i] * top[3] + under[i] * under[3] * (1.0 - top[3])) / a;
    [ch(0), ch(1), ch(2), a]
}

fn f(c: Rgba) -> [f32; 4] {
    [c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32 / 255.0]
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let ch = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    [ch(0), ch(1), ch(2), ch(3)]
}

/// A style's layers, outside in: `(inset in device px, colour)`; each
/// covers the rounded rectangle at its inset. The last is the fill.
fn layers(style: Style, s: f32) -> Vec<(f32, Rgba)> {
    let px = |v: f32| (v * s).round().max(1.0);
    let edge = |c: Rgba, fill: Rgba| {
        vec![
            (0.0, c),
            // A bevel: a lit line inside the edge, then the fill.
            (px(1.0), mix(fill, [255, 255, 255, 255], 0.45)),
            (px(1.0) + px(1.0).min(1.0 * s), fill),
        ]
    };
    match style {
        Style::Panel => vec![
            (0.0, BRONZE_DARK),
            (px(1.0), BRONZE),
            (px(2.0), PARCHMENT),
            (px(3.0), GOLD_LINE),
            (px(3.0) + px(1.0), PARCHMENT),
        ],
        Style::Button => edge(BRONZE_DARK, STONE),
        Style::Hover => vec![
            (0.0, BRONZE_DARK),
            (px(1.0), GOLD_LINE),
            (px(2.0), STONE_LIT),
        ],
        Style::Disabled => edge(PEWTER, STONE_DIM),
        Style::Warn => edge([110, 36, 18, 255], TERRACOTTA),
        Style::Gold => edge(BRONZE_DARK, OCHRE),
        Style::Trough => vec![(0.0, BRONZE_DARK), (px(1.0), TROUGH)],
        Style::Plate => vec![
            (0.0, BRONZE_DARK),
            (px(1.0), mix(PARCHMENT, [255, 255, 255, 255], 0.5)),
            (px(2.0), PARCHMENT),
        ],
        Style::Flash => edge(TERRACOTTA, TERRACOTTA_LIGHT),
        Style::Accent => edge([16, 28, 90, 255], LAPIS),
    }
}

/// A frame the skin adds to the atlas: RGBA with straight alpha, and the
/// player-colour mask (zero but on portraits).
pub struct SkinFrame {
    /// Filed under.
    pub kind: KindId,
    /// Filed under.
    pub facing: u8,
    /// Filed under.
    pub index: u8,
    /// Size.
    pub w: u32,
    /// Size.
    pub h: u32,
    /// RGBA8, straight alpha.
    pub rgba: Vec<u8>,
    /// The owner's colour, a byte a pixel.
    pub mask: Vec<u8>,
}

impl SkinFrame {
    fn new(kind: KindId, facing: u8, index: u8, w: u32, h: u32) -> SkinFrame {
        SkinFrame {
            kind,
            facing,
            index,
            w,
            h,
            rgba: vec![0; (w * h * 4) as usize],
            mask: vec![0; (w * h) as usize],
        }
    }

    fn set(&mut self, x: u32, y: u32, c: Rgba) {
        let i = ((y * self.w + x) * 4) as usize;
        self.rgba[i..i + 4].copy_from_slice(&c);
    }

    fn get(&self, x: u32, y: u32) -> Rgba {
        let i = ((y * self.w + x) * 4) as usize;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// The `(x, y, w, h)` part of it, filed under another key.
    fn cut(&self, key: (KindId, u8), x: u32, y: u32, w: u32, h: u32) -> SkinFrame {
        let mut out = SkinFrame::new(key.0, key.1, 0, w.max(1), h.max(1));
        for yy in 0..h {
            for xx in 0..w {
                out.set(xx, yy, self.get(x + xx, y + yy));
            }
        }
        out
    }
}

/// A box drawn whole at `w` x `h` device px in `style` at device scale `s`,
/// for cutting into its nine pieces (and for tests).
pub fn render_box(style: Style, s: f32, r: f32, w: u32, h: u32) -> SkinFrame {
    let mut img = SkinFrame::new(0, 0, 0, w, h);
    let ls = layers(style, s);
    for y in 0..h {
        for x in 0..w {
            let mut c = [0.0f32; 4];
            for &(k, col) in &ls {
                let a = cover(x, y, w as f32, h as f32, r, k);
                if a > 0.0 {
                    let mut l = f(col);
                    l[3] *= a;
                    c = over(l, c);
                }
            }
            img.set(
                x,
                y,
                [
                    c[0].round() as u8,
                    c[1].round() as u8,
                    c[2].round() as u8,
                    (c[3] * 255.0).round() as u8,
                ],
            );
        }
    }
    img
}

/// A box's nine pieces, filed under `kind`, from a whole box `2c + 1`
/// square: the corners `c` square, the edges a pixel thick, the fill one
/// pixel.
fn nine(whole: &SkinFrame, kind: KindId, c: u32) -> Vec<SkinFrame> {
    let t = 2 * c + 1;
    debug_assert_eq!(whole.w, t);
    let k = |p: Piece| (kind, p as u8);
    vec![
        whole.cut(k(Piece::TopLeft), 0, 0, c, c),
        whole.cut(k(Piece::Top), c, 0, 1, c),
        whole.cut(k(Piece::TopRight), c + 1, 0, c, c),
        whole.cut(k(Piece::Left), 0, c, c, 1),
        whole.cut(k(Piece::Fill), c, c, 1, 1),
        whole.cut(k(Piece::Right), c + 1, c, c, 1),
        whole.cut(k(Piece::BottomLeft), 0, c + 1, c, c),
        whole.cut(k(Piece::Bottom), c, c + 1, 1, c),
        whole.cut(k(Piece::BottomRight), c + 1, c + 1, c, c),
    ]
}

/// A soft shadow `t` square: a rounded rectangle inset by `reach`, blurred
/// out to the edge.
fn shadow_whole(b: usize) -> (SkinFrame, u32) {
    let reach = shadow_reach(b);
    let c = reach * 2 + corner(Style::Panel, b);
    let t = 2 * c + 1;
    let mut img = SkinFrame::new(0, 0, 0, t, t);
    let r = corner(Style::Panel, b) as f32;
    for y in 0..t {
        for x in 0..t {
            // Distance outside the inner rounded rectangle.
            let (x0, x1) = (reach as f32 + r, t as f32 - reach as f32 - r);
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (x0 - px).max(px - x1).max(0.0);
            let dy = (x0 - py).max(py - x1).max(0.0);
            let d = (dx * dx + dy * dy).sqrt() - r;
            let t = (1.0 - (d / reach as f32).clamp(-1.0, 1.0)) * 0.5;
            let a = t * t * (3.0 - 2.0 * t);
            img.set(x, y, [24, 14, 6, (a * 110.0).round() as u8]);
        }
    }
    (img, c)
}

/// The resources, in [`sim::kinds::Resource::ALL`] order, by the kind whose
/// new art draws each one's icon.
pub const RESOURCE_ART: [KindId; 4] = [
    sim::kinds::BERRY_BUSH,
    sim::kinds::TREE,
    sim::kinds::STONE_MINE,
    sim::kinds::GOLD_MINE,
];

/// A resource icon's height, HUD px.
pub const ICON_H: f32 = 16.0;
/// A portrait's height, HUD px.
pub const PORTRAIT_H: f32 = 22.0;
/// A command button's picture: the portrait filed with this index, the
/// button's height less a margin (and a little wider than the queue's).
pub const BIG_H: f32 = 26.0;
/// The frame index of a command button's picture.
pub const BIG: u8 = 1;
/// The selection panel's portrait (`docs/look/ui.md`): the whole
/// figure or building, at most this tall, HUD px...
pub const PANEL_H: f32 = 50.0;
/// ...and this wide.
pub const PANEL_W: f32 = 60.0;
/// The frame index of the selection panel's portrait.
pub const PANEL: u8 = 2;
/// The frame index of the small picture cropped as a command button's
/// ([`crop_box`]): [`PORTRAIT_H`] tall at most and 26 HUD px wide, for a
/// button too narrow for the big one and the panel's chips.
pub const SMALL_CROP: u8 = 3;

/// The part of a unit's frame a command button shows
/// (`docs/look/ui.md`), as a box in the frame's px: a figure on foot from
/// the top of its head (the first row near its anchor wider than a
/// spear's shaft) down to about its waist, a rider and the horse's
/// shoulders, as wide as the button's picture is for that height, over
/// its anchor. A building, a ship or an engine of war is shown whole
/// (`None`).
pub fn crop_box(src: &Source) -> Option<(u32, u32, u32, u32)> {
    use sim::kinds::Class;
    let depth = match sim::kinds::info(src.kind).class {
        Class::Villager | Class::Infantry | Class::Ranged | Class::Other => 0.56,
        Class::Cavalry => 0.6,
        _ => return None,
    };
    if !sim::kinds::info(src.kind).mobile {
        return None;
    }
    let solid = |x: u32, y: u32| src.rgba[((y * src.w + x) * 4 + 3) as usize] > 160;
    let (ax, ay) = (
        (src.anchor.0.max(0) as u32).min(src.w.saturating_sub(1)),
        (src.anchor.1.max(0) as u32).min(src.h),
    );
    // The figure's top: the first row with any of it near the anchor.
    let top = (0..ay).find(|&y| (0..src.w).any(|x| solid(x, y)))?;
    let tall = (ay - top) as f32;
    if tall < 8.0 {
        return None;
    }
    // Its head: the first row whose run of solid px about the middle of
    // the figure is wider than a shaft.
    let near = (tall * 0.3) as u32;
    let (lo, hi) = (ax.saturating_sub(near), (ax + near).min(src.w - 1));
    let shaft = (tall * 0.09).max(3.0) as u32;
    let head = (top..ay)
        .find(|&y| (lo..=hi).filter(|&x| solid(x, y)).count() as u32 > shaft)
        .unwrap_or(top);
    let h = (tall - (head - top) as f32) * depth;
    let w = h * (36.0 / BIG_H);
    // Centred over the figure's middle in the rows kept.
    let (y0, y1) = (
        head.saturating_sub(1),
        ((head as f32 + h) as u32).min(src.h),
    );
    let (mut sum, mut n) = (0u64, 0u64);
    for y in y0..y1 {
        for x in lo..=hi {
            if solid(x, y) {
                sum += x as u64;
                n += 1;
            }
        }
    }
    let cx = if n > 0 {
        sum as f32 / n as f32
    } else {
        ax as f32
    };
    let x0 = (cx - w / 2.0).max(0.0) as u32;
    let x1 = ((cx + w / 2.0) as u32).min(src.w);
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
}

/// A shape drawn into a dedicated icon: a convex polygon in a 24 x 16
/// unit square, filled and edged.
struct Poly {
    pts: [(f32, f32); 4],
    fill: Rgba,
}

/// A prism seen from above and to one side, as a block of stone or an ingot
/// of gold: its top, left and right faces, `(cx, cy)` the middle of the
/// top, `a` and `b` the top's half width and half height, `c` the height.
fn prism(cx: f32, cy: f32, a: f32, b: f32, c: f32, tones: [Rgba; 3]) -> [Poly; 3] {
    [
        Poly {
            pts: [
                (cx - a, cy),
                (cx, cy + b),
                (cx, cy + b + c),
                (cx - a, cy + c),
            ],
            fill: tones[1],
        },
        Poly {
            pts: [
                (cx, cy + b),
                (cx + a, cy),
                (cx + a, cy + c),
                (cx, cy + b + c),
            ],
            fill: tones[2],
        },
        Poly {
            pts: [(cx, cy - b), (cx + a, cy), (cx, cy + b), (cx - a, cy)],
            fill: tones[0],
        },
    ]
}

/// Whether `(x, y)` is inside the convex polygon, and its distance to the
/// polygon's nearest edge.
fn in_face(f: &Poly, x: f32, y: f32) -> (bool, f32) {
    let (mut inside, mut near) = (true, f32::MAX);
    for i in 0..4 {
        let (x0, y0) = f.pts[i];
        let (x1, y1) = f.pts[(i + 1) % 4];
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let side = (dx * (y - y0) - dy * (x - x0)) / len;
        // The points run clockwise on screen: inside is on the right.
        if side < 0.0 {
            inside = false;
        }
        let t = (((x - x0) * dx + (y - y0) * dy) / (len * len)).clamp(0.0, 1.0);
        let (px, py) = (x0 + t * dx - x, y0 + t * dy - y);
        near = near.min((px * px + py * py).sqrt());
    }
    (inside, near)
}

/// A dedicated icon for a resource whose own art does not read at icon
/// size: stacked cut stone, or a heap of gold ingots. Drawn at `w` x `h`
/// device px, each pixel the mean of 6 x 6 samples, so it is crisp at
/// every scale and never resampled afterwards.
fn drawn_icon(resource: usize, key: (KindId, u8), w: u32, h: u32) -> SkinFrame {
    let edge: Rgba = [62, 44, 30, 255];
    let faces: Vec<Poly> = if resource == 2 {
        let tones = [
            [232, 226, 210, 255],
            [178, 170, 152, 255],
            [124, 116, 102, 255],
        ];
        let (a, b, c) = (5.2, 2.6, 4.6);
        let mut v = Vec::new();
        v.extend(prism(7.0, 8.6, a, b, c, tones));
        v.extend(prism(17.0, 8.6, a, b, c, tones));
        v.extend(prism(12.0, 3.9, a, b, c, tones));
        v
    } else {
        let tones = [
            [255, 236, 130, 255],
            [236, 178, 44, 255],
            [176, 112, 20, 255],
        ];
        let (a, b, c) = (5.8, 2.3, 3.0);
        let mut v = Vec::new();
        v.extend(prism(6.5, 12.2, a, b, c, tones));
        v.extend(prism(17.5, 12.2, a, b, c, tones));
        v.extend(prism(12.0, 7.4, a, b, c, tones));
        v
    };
    let mut out = SkinFrame::new(key.0, key.1, 0, w, h);
    let n = 6;
    // Fit the unit square's drawn part in the frame, keeping its shape.
    let k = (w as f32 / 24.0).min(h as f32 / 16.0);
    let (ox, oy) = ((w as f32 - 24.0 * k) / 2.0, (h as f32 - 16.0 * k) / 2.0);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for sy in 0..n {
                for sx in 0..n {
                    let px = (x as f32 + (sx as f32 + 0.5) / n as f32 - ox) / k;
                    let py = (y as f32 + (sy as f32 + 0.5) / n as f32 - oy) / k;
                    // The last face drawn that holds the sample wins; its
                    // rim, half a device pixel and up, is the outline.
                    let rim = (0.55 / k).max(0.28);
                    let mut hit: Option<Rgba> = None;
                    for f in faces.iter().rev() {
                        let (inside, near) = in_face(f, px, py);
                        if inside {
                            hit = Some(if near < rim { edge } else { f.fill });
                            break;
                        }
                    }
                    if let Some(c) = hit {
                        for (i, v) in acc.iter_mut().take(3).enumerate() {
                            *v += c[i] as f32;
                        }
                        acc[3] += 1.0;
                    }
                }
            }
            if acc[3] > 0.0 {
                out.set(
                    x,
                    y,
                    [
                        (acc[0] / acc[3]).round() as u8,
                        (acc[1] / acc[3]).round() as u8,
                        (acc[2] / acc[3]).round() as u8,
                        (acc[3] / (n * n) as f32 * 255.0).round() as u8,
                    ],
                );
            }
        }
    }
    out
}

/// Which look of a kind a picture shows (`docs/look/ui.md`, "Pictures"):
/// the building's architecture and age ([`Look::slot`]) and, for a
/// building going up, which stage of it ([`Look::state`]). The
/// default is the kind itself, standing (what units and the first look
/// are filed under).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Look {
    /// `architecture * 5 + age code` (0 to 3 the age sets', 4
    /// [`crate::sprites::EARLY`]): 0 is the kind's own, first set.
    pub slot: u8,
    /// [`STATE_STANDING`] or a site's stage ([`STATE_STAGE`] plus 0 to 2).
    pub state: u8,
}

/// A building standing.
pub const STATE_STANDING: u8 = 0;
/// A construction site's first stage; the next two follow it.
pub const STATE_STAGE: u8 = 1;

impl Look {
    /// The index a picture of this look is filed under: `pic` ([`BIG`],
    /// [`PANEL`], [`SMALL_CROP`], or 0) with the slot above it.
    pub const fn index(self, pic: u8) -> u8 {
        pic | self.slot << 2
    }

    /// The facing it is filed under at icon bucket `bucket`.
    pub const fn facing(self, bucket: u8) -> u8 {
        bucket | self.state << 2
    }
}

/// A colour frame the icons are made from: a kind's own new art.
pub struct Source {
    /// Whose.
    pub kind: KindId,
    /// Which of its looks, and in which state: a state other than standing
    /// makes only the selection panel's picture.
    pub look: Look,
    /// Size.
    pub w: u32,
    /// Size.
    pub h: u32,
    /// Where it stands on the ground, px from its top left.
    pub anchor: (i16, i16),
    /// RGBA8, straight alpha.
    pub rgba: Vec<u8>,
    /// The owner's colour.
    pub mask: Vec<u8>,
    /// Which of its pictures anything draws ([`WANT_QUEUE`] and the rest):
    /// only these are made.
    pub wants: u8,
}

/// A picture the queue's box shows: [`Look::index`] 0.
pub const WANT_QUEUE: u8 = 1;
/// A command button's big picture ([`BIG`]).
pub const WANT_BIG: u8 = 2;
/// The selection panel's portrait ([`PANEL`]).
pub const WANT_PANEL: u8 = 4;
/// The small cropped picture ([`SMALL_CROP`]): a chip, or a narrow button.
pub const WANT_CROP: u8 = 8;
/// All four.
pub const WANT_ALL: u8 = 15;

/// The kinds whose art the icons and portraits are made from: the
/// resources', and every kind that can be built or trained.
pub fn source_kinds() -> Vec<KindId> {
    let mut out: Vec<KindId> = RESOURCE_ART.to_vec();
    for k in sim::kinds::all() {
        if (k.buildable || k.trained_at.is_some()) && !out.contains(&k.id) && k.id < 1000 {
            out.push(k.id);
        }
    }
    out
}

/// `src` area-filtered into a frame no larger than `tw` x `th`, its
/// aspect kept, colour averaged by coverage, the mask with it; trimmed of
/// the shadow on the ground (nearly black and see-through).
fn shrink(src: &Source, key: (KindId, u8), tw: u32, th: u32) -> SkinFrame {
    shrink_in(src, key, tw, th, None)
}

/// [`shrink`], of only the part of `src` inside `clip` (px, `(x0, y0,
/// x1, y1)`) if given.
fn shrink_in(
    src: &Source,
    key: (KindId, u8),
    tw: u32,
    th: u32,
    clip: Option<(u32, u32, u32, u32)>,
) -> SkinFrame {
    let solid = solid_mask(src);
    shrink_box(src, &solid, trim(src, &solid, clip), key, tw, th)
}

/// Which of `src`'s px are drawn and not shadow: what a picture is
/// trimmed to.
fn solid_mask(src: &Source) -> Vec<bool> {
    src.rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[3] > 160 || (p[3] > 24 && (p[0] as u32 + p[1] as u32 + p[2] as u32) > 60))
        .collect()
}

/// The box (`(x0, y0, x1, y1)`, px) of `src`'s `solid` px inside `clip`,
/// if any.
fn trim(
    src: &Source,
    solid: &[bool],
    clip: Option<(u32, u32, u32, u32)>,
) -> Option<(u32, u32, u32, u32)> {
    let (cx0, cy0, cx1, cy1) = clip.unwrap_or((0, 0, src.w, src.h));
    let (mut x0, mut y0, mut x1, mut y1) = (src.w, src.h, 0, 0);
    for y in cy0..cy1.min(src.h) {
        for x in cx0..cx1.min(src.w) {
            if solid[(y * src.w + x) as usize] {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
}

/// [`shrink_in`] with the `solid` px and the box trimmed to them worked
/// out already, so a source shrunk to several sizes is scanned once.
fn shrink_box(
    src: &Source,
    solid: &[bool],
    bbox: Option<(u32, u32, u32, u32)>,
    key: (KindId, u8),
    tw: u32,
    th: u32,
) -> SkinFrame {
    let solid = |x: u32, y: u32| solid[(y * src.w + x) as usize];
    let Some((x0, y0, x1, y1)) = bbox else {
        return SkinFrame::new(key.0, key.1, 0, 1, 1);
    };
    let (sw, sh) = ((x1 - x0) as f32, (y1 - y0) as f32);
    let k = (tw as f32 / sw).min(th as f32 / sh);
    let (dw, dh) = (
        (sw * k).round().max(1.0) as u32,
        (sh * k).round().max(1.0) as u32,
    );
    let mut out = SkinFrame::new(key.0, key.1, 0, dw, dh);
    for dy in 0..dh {
        for dx in 0..dw {
            let (fx0, fx1) = (x0 as f32 + dx as f32 / k, x0 as f32 + (dx + 1) as f32 / k);
            let (fy0, fy1) = (y0 as f32 + dy as f32 / k, y0 as f32 + (dy + 1) as f32 / k);
            let mut acc = [0.0f32; 5];
            let mut wsum = 0.0;
            let mut y = fy0.floor() as u32;
            while (y as f32) < fy1 && y < y1 {
                let wy = (fy1.min(y as f32 + 1.0) - fy0.max(y as f32)).max(0.0);
                let mut x = fx0.floor() as u32;
                while (x as f32) < fx1 && x < x1 {
                    let wx = (fx1.min(x as f32 + 1.0) - fx0.max(x as f32)).max(0.0);
                    let w = wx * wy;
                    let i = (y * src.w + x) as usize;
                    let a = src.rgba[i * 4 + 3] as f32 / 255.0;
                    let a = if solid(x, y) { a } else { 0.0 };
                    for (c, v) in acc.iter_mut().take(3).enumerate() {
                        *v += src.rgba[i * 4 + c] as f32 * a * w;
                    }
                    acc[3] += a * w;
                    acc[4] += src.mask[i] as f32 * a * w;
                    wsum += w;
                    x += 1;
                }
                y += 1;
            }
            if acc[3] > 0.0 && wsum > 0.0 {
                let a = acc[3] / wsum;
                out.set(
                    dx,
                    dy,
                    [
                        (acc[0] / acc[3]).round() as u8,
                        (acc[1] / acc[3]).round() as u8,
                        (acc[2] / acc[3]).round() as u8,
                        (a * 255.0).round() as u8,
                    ],
                );
                out.mask[(dy * dw + dx) as usize] = (acc[4] / acc[3]).round() as u8;
            }
        }
    }
    out
}

/// The pictures of one source at the icon scales `pictures` asks for: of
/// the portrait, the command button's, the selection panel's and the small
/// cropped one (`Look::index`) those `src.wants` names, for a look that
/// stands; the selection panel's alone for a site's stage. Filed under
/// `PORTRAIT_ID + kind` at the source's [`Look`].
fn portraits(src: &Source, pictures: Pictures) -> Vec<SkinFrame> {
    let solid = solid_mask(src);
    let whole = trim(src, &solid, None);
    let standing = src.look.state == STATE_STANDING;
    let wants = |w: u8| src.wants & w != 0;
    let cropped = (standing && (wants(WANT_BIG) || wants(WANT_CROP)))
        .then(|| trim(src, &solid, crop_box(src)))
        .flatten();
    let mut out = Vec::new();
    for bi in pictures.buckets() {
        let s = BUCKETS[bi];
        let key = (PORTRAIT_ID + src.kind, src.look.facing(bi as u8));
        let mut push = |mut f: SkinFrame, pic: u8| {
            f.index = src.look.index(pic);
            out.push(f);
        };
        let h = (PORTRAIT_H * s).round() as u32;
        let (pw, ph) = ((PANEL_W * s).round() as u32, (PANEL_H * s).round() as u32);
        if standing && wants(WANT_QUEUE) {
            push(shrink_box(src, &solid, whole, key, h * 2, h), 0);
        }
        if standing && wants(WANT_BIG) {
            let hb = (BIG_H * s).round() as u32;
            let big = shrink_box(src, &solid, cropped, key, (36.0 * s).round() as u32, hb);
            push(big, BIG);
        }
        if wants(WANT_PANEL) {
            push(shrink_box(src, &solid, whole, key, pw, ph), PANEL);
        }
        if standing && wants(WANT_CROP) {
            let small = shrink_box(src, &solid, cropped, key, (26.0 * s).round() as u32, h);
            push(small, SMALL_CROP);
        }
    }
    out
}

/// The frames that change with the icon scale: the resource icons and the
/// portraits made from `sources`, at the buckets `pictures` names. A source
/// at a time on every core.
pub fn pictures(sources: &[Source], pictures: Pictures) -> Vec<SkinFrame> {
    let mut out = Vec::new();
    for bi in pictures.buckets() {
        let s = BUCKETS[bi];
        for (ri, &k) in RESOURCE_ART.iter().enumerate() {
            if let Some(src) = sources
                .iter()
                .find(|x| x.kind == k && x.look == Look::default())
            {
                let h = (ICON_H * s).round() as u32;
                // Stone and gold are drawn: the mines' own art is a pale
                // cloud and a dark rock at icon size.
                if ri >= 2 {
                    out.push(drawn_icon(
                        ri,
                        (ICON_ID + ri as KindId, bi as u8),
                        h + h / 4,
                        h,
                    ));
                    continue;
                }
                out.push(shrink(
                    src,
                    (ICON_ID + ri as KindId, bi as u8),
                    h + h / 3,
                    h,
                ));
            }
        }
    }
    let made = crate::sheets::par_map(sources, |src| portraits(src, pictures));
    out.extend(made.into_iter().flatten());
    out
}

/// Whether a frame's kind is one of [`pictures`]': a resource icon or a
/// portrait.
pub fn is_picture(kind: KindId) -> bool {
    (ICON_ID..ICON_ID + 4).contains(&kind) || (PORTRAIT_ID..PORTRAIT_ID + 1000).contains(&kind)
}

/// Every frame the skin adds to the atlas but the pictures ([`pictures`]):
/// the glyphs in every ink, the boxes' pieces and shadows at every bucket,
/// the flat colours, the sheen and the grain.
pub fn frames() -> Vec<SkinFrame> {
    let mut out = Vec::new();
    // Glyphs.
    let decoder = png::Decoder::new(std::io::Cursor::new(FONT_PNG));
    let mut reader = decoder.read_info().expect("assets/ui/font.png decodes");
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .expect("assets/ui/font.png decodes");
    let (aw, chans) = (info.width, info.color_type.samples() as u32);
    let cov = |x: u32, y: u32| buf[((y * aw + x) * chans) as usize];
    for (bi, b) in FONT.bakes.iter().enumerate() {
        for ink in Ink::ALL.into_iter().filter(|&i| has_ink(b, i)) {
            let rgb = ink.rgba();
            for (code, g) in b.glyphs.iter().enumerate() {
                let Some(g) = g.filter(|g| g.w > 0) else {
                    continue;
                };
                let mut fr = SkinFrame::new(
                    FONT_ID + bi as KindId,
                    ink as u8,
                    code as u8,
                    g.w as u32,
                    g.h as u32,
                );
                for y in 0..g.h as u32 {
                    for x in 0..g.w as u32 {
                        let a = cov(g.x as u32 + x, g.y as u32 + y);
                        fr.set(x, y, [rgb[0], rgb[1], rgb[2], a]);
                    }
                }
                out.push(fr);
            }
        }
    }
    // Boxes and shadows.
    for (bi, &s) in BUCKETS.iter().enumerate() {
        for style in Style::ALL {
            let c = corner(style, bi);
            let whole = render_box(style, s, c as f32, 2 * c + 1, 2 * c + 1);
            out.extend(nine(&whole, BOX_ID + style as KindId * 8 + bi as KindId, c));
        }
        let (whole, c) = shadow_whole(bi);
        out.extend(nine(&whole, SHADOW_ID + bi as KindId, c));
    }
    // Flat colours.
    for (i, &c) in SOLIDS.iter().enumerate() {
        let mut fr = SkinFrame::new(SOLID_ID, i as u8, 0, 2, 2);
        for y in 0..2 {
            for x in 0..2 {
                fr.set(x, y, c);
            }
        }
        out.push(fr);
    }
    // The sheen: light at the top fading out by a third, shade gathering
    // over the last third. Index 0 is a tall one to stretch; index `h`
    // (up to [`SHEEN_EXACT`]) is `h` device px tall, laid texel for pixel
    // so that a short box's sheen is not a resampling of the tall one's
    // (which the GPU, sampling at pixel centres, and the rasteriser,
    // at pixel corners, would pick differently).
    let wash = |t: f32| -> Rgba {
        if t < 0.35 {
            let a = (1.0 - t / 0.35).powf(1.5) * 70.0;
            [255, 252, 240, a.round() as u8]
        } else if t > 0.6 {
            let a = ((t - 0.6) / 0.4).powf(1.3) * 34.0;
            [90, 56, 20, a.round() as u8]
        } else {
            [0, 0, 0, 0]
        }
    };
    for index in 0..=SHEEN_EXACT as u8 {
        let h = if index == 0 { 64 } else { index as u32 };
        let mut sheen = SkinFrame::new(MISC_ID, Misc::Sheen as u8, index, 1, h);
        for y in 0..h {
            sheen.set(0, y, wash((y as f32 + 0.5) / h as f32));
        }
        out.push(sheen);
    }
    // The grain: soft fibres and specks, a hash of the pixel, tiling.
    let mut grain = SkinFrame::new(MISC_ID, Misc::Grain as u8, 0, GRAIN, GRAIN);
    for y in 0..GRAIN {
        for x in 0..GRAIN {
            let h = hash(x, y);
            // Fibres run across: a slow wave along x, a quick one down.
            let fibre = ((x as f32 * 0.21 + (hash(x / 7, y) % 7) as f32).sin()
                * (y as f32 * 1.7).sin())
            .abs();
            let speck = if h.is_multiple_of(61) { 26.0 } else { 0.0 };
            let a = (fibre * 9.0 + (h % 9) as f32 + speck).min(40.0);
            grain.set(x, y, [120, 84, 40, a.round() as u8]);
        }
    }
    out.push(grain);
    out
}

fn hash(x: u32, y: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every text-on-surface pair the skin draws meets WCAG AA (4.5:1).
    #[test]
    fn every_text_pair_meets_wcag_aa() {
        for (text, surface, what) in TEXT_PAIRS {
            let r = contrast(text, surface);
            assert!(r >= 4.5, "{what}: {r:.2}:1");
        }
        // The reference values: black on white is 21:1.
        assert!((contrast([0, 0, 0, 255], [255, 255, 255, 255]) - 21.0).abs() < 0.01);
        // Every style's own ink reads on its own fill.
        for style in Style::ALL {
            let fill = layers(style, 1.0).last().unwrap().1;
            let r = contrast(style.ink().rgba(), fill);
            assert!(r >= 4.5, "{style:?}: {r:.2}:1");
        }
    }

    /// The font parses, both faces are baked at the HUD's sizes, and the
    /// text the UI draws is covered.
    #[test]
    fn the_font_covers_the_ui() {
        let f = &*FONT;
        assert!(f.bakes.len() >= 10);
        for face in [Face::Sans, Face::Serif] {
            assert!(f.bakes.iter().any(|b| b.face == face && !b.title));
        }
        let sans7 = f.pick(Face::Sans, 7.0, Ink::Ink).unwrap();
        assert_eq!(f.bakes[sans7].drawn, 7);
        for c in crate::font::CHARS.chars() {
            assert!(
                f.bakes[sans7].glyphs[c as usize].is_some(),
                "{c:?} is not baked"
            );
        }
        // The title sizes carry the title.
        let big = f.pick(Face::Serif, 56.0, Ink::Rubric).unwrap();
        assert!(f.bakes[big].title);
        for c in crate::shell::TITLE.chars() {
            assert!(f.bakes[big].glyphs[c as usize].is_some(), "{c:?}");
        }
        // A title bake is rubric only; ink falls back to the largest
        // heading size, and the serif has no cream at all.
        let ink = f.pick(Face::Serif, 56.0, Ink::Ink).unwrap();
        assert!(!f.bakes[ink].title && f.bakes[ink].drawn >= 28);
        let muted = f.pick(Face::Serif, 14.0, Ink::Muted).unwrap();
        assert_eq!(f.bakes[muted].face, Face::Sans, "falls back to the sans");
        assert!(f.pick(Face::Sans, 7.0, Ink::Cream).is_some());
    }

    /// Setting text: pens move right, kerning pulls AV together, lower
    /// case is set as capitals, and a doubled string is a little over
    /// twice as wide (the tracking between them).
    #[test]
    fn layout_measures_and_kerns() {
        let f = &*FONT;
        let b = f.pick(Face::Sans, 14.0, Ink::Ink).unwrap();
        let (pens, w) = f.layout(b, "FOOD 200");
        assert_eq!(pens.len(), 8);
        assert!(pens.windows(2).all(|p| p[1].1 > p[0].1));
        assert!(w > 0.0);
        assert_eq!(f.layout(b, "food 200"), f.layout(b, "FOOD 200"));
        let (_, one) = f.layout(b, "AB");
        let (_, two) = f.layout(b, "ABAB");
        assert!(
            two > 2.0 * one - 3.0 && two < 2.0 * one + 3.0,
            "{one} {two}"
        );
        let (_, av) = f.layout(b, "AV");
        let (_, a) = f.layout(b, "A");
        let (_, v) = f.layout(b, "V");
        let track = f.track_px(&f.bakes[b]);
        assert!(
            av < a + v + track,
            "AV is kerned: {av} vs {}",
            a + v + track
        );
        assert_eq!(f.layout(b, "").1, 0.0);
    }

    /// An atlas with the skin and none of the new art: what the shell's
    /// screens draw on before a match, and enough for the HUD.
    static SKINNED: LazyLock<crate::Atlas> = LazyLock::new(|| {
        crate::Atlas::with_sheets_skinned(&[], crate::sprites::ATLAS_PAGE_HEIGHT, true)
    });

    /// The painter's text: drawn as wide as it measures, a fitted line
    /// within its width, crisp (every glyph on whole device pixels at any
    /// scale), and without the skin exactly the old font's arithmetic.
    #[test]
    fn the_painter_measures_fits_and_sets_text_on_the_pixel_grid() {
        use crate::hud::Painter;
        let old = crate::Atlas::placeholder();
        assert!(SKINNED.has_skin() && !old.has_skin());
        for s in [1.0, 1.25, 1.5, 2.0, 3.0] {
            let mut p = Painter::scaled(&SKINNED, s);
            let line = "ATTACK 5 PIERCE, RANGE 5";
            let w = p.measure(line, 1.0);
            assert!(w > 0.0);
            let drawn = p.type_in(10.0, 10.0, line, Ink::Ink, 1.0);
            assert!((drawn - w).abs() < 1e-3, "{drawn} {w}");
            for sp in &p.out {
                for v in [sp.x * s, sp.y * s, sp.w * s, sp.h * s] {
                    assert!((v - v.round()).abs() < 1e-3, "off the grid at {s}: {v}");
                }
            }
            // Headings are larger, and set in the serif.
            assert!(p.measure("SKIRMISH", 2.0) > p.measure("SKIRMISH", 1.0) * 1.5);
            // Fitting: within the width, a prefix, and whole when it fits.
            let fitted = p.fit(line, 60.0);
            assert!(p.measure(&fitted, 1.0) <= 60.0 && line.starts_with(&fitted));
            assert!(fitted.len() < line.len());
            assert_eq!(p.fit(line, w + 1.0), line);
        }
        // The skin's text is no wider than the old font's for the HUD's
        // words, so what fitted a box still fits it.
        let q = Painter::scaled(&old, 1.0);
        for word in [
            "VILLAGER",
            "TOWN CENTER",
            "STONE AGE: 0/2 BUILDINGS",
            "400F 200W",
            "RESEED ON",
            "BARRACKS",
            "ATTACK 5 PIERCE, RANGE 5",
        ] {
            // At every UI scale, not only 1: a baked size is the next
            // whole cap above 7 x scale, and still no wider than the old.
            for s in [1.0, 1.25, 1.5, 2.0, 2.5] {
                let p = Painter::scaled(&SKINNED, s);
                let slack = if s == 1.0 { 1.0 } else { 1.08 };
                assert!(
                    p.measure(word, 1.0) <= q.measure(word, 1.0) * slack,
                    "{word} at x{s}: {} vs {}",
                    p.measure(word, 1.0),
                    q.measure(word, 1.0)
                );
            }
            assert_eq!(q.measure(word, 1.0), crate::font::width(word) as f32);
            assert_eq!(q.fit(word, 30.0), crate::hud::fit(word, 30.0));
        }
    }

    /// The skin changes only how things look: every button of the HUD
    /// and of every shell screen is where it was and does what it did, at
    /// every UI scale.
    #[test]
    fn hit_boxes_are_the_same_in_both_skins() {
        use crate::hud::{Hud, HudInput};
        use crate::shell::{self, ShellInput};
        use sim::{SimConfig, Simulation};
        let old = crate::Atlas::placeholder();
        let sim = Simulation::new(5, SimConfig::default());
        let settings = crate::Settings::default();
        let mine: Vec<u32> = sim
            .world()
            .slots()
            .filter(|s| sim.world().owner[s.index()] == 0)
            .map(|s| s.index() as u32)
            .collect();
        let notices = [crate::Notice {
            kind: crate::NoticeKind::Attack,
            text: "YOUR TOWN IS UNDER ATTACK".into(),
            tile: Some((10.0, 10.0)),
            tick: 0,
        }];
        for (w, h, scale) in [
            (1280.0, 720.0, 1.0),
            (2560.0, 1440.0, 2.0),
            (1920.0, 1080.0, 1.5),
        ] {
            let camera = crate::Camera::new(sim.map().width(), sim.map().height(), (w, h));
            for selected in [&mine[..1], &mine[..], &[]] {
                let input = HudInput {
                    sim: &sim,
                    player: 0,
                    camera: &camera,
                    selected,
                    build_mode: None,
                    fps: 60.0,
                    paused: false,
                    speed: 1.0,
                    status: "T0",
                    hover: Some((w * 0.3, h - 100.0 * scale)),
                    banner: Some(crate::hud::Banner::Victory),
                    ui_scale: scale,
                    help: false,
                    targeting: false,
                    defences: false,
                    settings: &settings,
                    notices: &notices,
                    hint: Some("VILLAGERS ARE IDLE"),
                    narration: None,
                    flash: [true, false, false, false],
                    perf: None,
                    fresh: &[],
                };
                let (a, b) = (Hud::build(&old, &input), Hud::build(&SKINNED, &input));
                assert!(!a.buttons.is_empty());
                assert_eq!(a.buttons, b.buttons, "the HUD at {w}x{h} x{scale}");
                assert_ne!(a.sprites, b.sprites, "the skin paints");
            }
            let input = ShellInput {
                viewport: (w, h),
                ui_scale: scale,
                hover: Some((w / 2.0, h / 2.0)),
                world_behind: false,
            };
            let setup = shell::Setup::new(3);
            let screens = |atlas: &crate::Atlas| {
                vec![
                    shell::title(atlas, &input),
                    shell::setup(atlas, &input, &setup, Some("too many players")),
                    shell::settings_screen(
                        atlas,
                        &input,
                        &settings,
                        shell::SettingsPage::Keys,
                        None,
                        Some("that key is taken"),
                    ),
                    shell::load_screen(atlas, &input, &[], None, false),
                    shell::pause_menu(atlas, &input, false, None, None, false, false),
                ]
            };
            for (a, b) in screens(&old).iter().zip(screens(&SKINNED).iter()) {
                assert_eq!(a.buttons, b.buttons, "a screen at {w}x{h} x{scale}");
                assert_eq!(a.preview, b.preview);
            }
            // A world behind the setup, load and settings screens (dimmed)
            // moves nothing, and the dim is painted.
            let behind = ShellInput {
                world_behind: true,
                ..input
            };
            let (flat, over) = (
                shell::setup(&SKINNED, &input, &setup, None),
                shell::setup(&SKINNED, &behind, &setup, None),
            );
            assert_eq!(flat.buttons, over.buttons);
            assert_ne!(flat.sprites, over.sprites, "the dim is painted");
            let (flat, over) = (
                shell::load_screen(&SKINNED, &input, &[], None, false),
                shell::load_screen(&SKINNED, &behind, &[], None, false),
            );
            assert_eq!(flat.buttons, over.buttons);
        }
    }

    /// A train button's picture of a unit is its head and shoulders
    /// (`docs/look/ui.md`): the crop starts at the head, not at the tip of
    /// a spear held above it, keeps about the upper half of the figure,
    /// sits over the figure, and has the button picture's shape; a
    /// building is shown whole.
    #[test]
    fn a_units_button_picture_is_its_head_and_shoulders() {
        // A figure 40 px tall standing at (20, 50): a spear's shaft from
        // y 2, a head 8 wide from y 10, a body 14 wide below.
        let (w, h) = (40u32, 56u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let mut put = |x: u32, y: u32| {
            let i = ((y * w + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[120, 90, 60, 255]);
        };
        for y in 2..50 {
            put(27, y);
        }
        for y in 10..18 {
            for x in 16..24 {
                put(x, y);
            }
        }
        for y in 18..50 {
            for x in 13..27 {
                put(x, y);
            }
        }
        let src = Source {
            kind: sim::kinds::SPEARMAN,
            look: Look::default(),
            w,
            h,
            anchor: (20, 50),
            rgba,
            mask: vec![0; (w * h) as usize],
            wants: WANT_ALL,
        };
        let (x0, y0, x1, y1) = crop_box(&src).expect("a figure is cropped");
        assert!((9..=10).contains(&y0), "from the head: {y0}");
        let kept = (y1 - y0) as f32 / 40.0;
        assert!((0.4..0.65).contains(&kept), "the upper half: {kept}");
        let aspect = (x1 - x0) as f32 / (y1 - y0) as f32;
        assert!((aspect - 36.0 / BIG_H).abs() < 0.2, "{aspect}");
        assert!(x0 < 16 && x1 > 24, "over the head: {x0}..{x1}");
        let house = Source {
            kind: sim::kinds::HOUSE,
            ..src
        };
        assert_eq!(crop_box(&house), None);
    }

    /// Stone and gold are drawn icons, not the mines' art: at every icon
    /// scale they are blocks and ingots, opaque in the middle, clear at
    /// the corners and not the mines' frame.
    #[test]
    fn stone_and_gold_are_drawn_icons() {
        let src = |kind: KindId| Source {
            kind,
            look: Look::default(),
            w: 8,
            h: 8,
            anchor: (4, 8),
            rgba: vec![255; 8 * 8 * 4],
            mask: vec![0; 64],
            wants: WANT_ALL,
        };
        let sources: Vec<Source> = RESOURCE_ART.iter().map(|&k| src(k)).collect();
        let all = pictures(&sources, Pictures::Every);
        for (bi, &s) in BUCKETS.iter().take(ICON_BUCKETS).enumerate() {
            for ri in [2usize, 3] {
                let f = all
                    .iter()
                    .find(|f| f.kind == ICON_ID + ri as KindId && f.facing == bi as u8)
                    .expect("an icon");
                assert_eq!(f.h, (ICON_H * s).round() as u32);
                let a = |x: u32, y: u32| f.rgba[((y * f.w + x) * 4 + 3) as usize];
                assert_eq!(a(0, 0), 0, "the corner is clear");
                assert!(a(f.w / 2, f.h / 2) > 200, "the middle is drawn");
                // Not a flat copy of the source (white): it has shading.
                let lum: Vec<u8> = (0..f.w)
                    .map(|x| f.rgba[((f.h / 2 * f.w + x) * 4) as usize])
                    .collect();
                assert!(lum.iter().max() != lum.iter().min());
            }
        }
    }

    /// The command grid's words fit their buttons at every device scale
    /// and in the HUD sizes the window gives (1280 x 720 HUD px at a UI
    /// scale of 1 on a 2x display, and 1024 x 576 at 1.25 on a 1x one),
    /// except the Wonder's cost, which is longer than any button
    /// (the tooltip has it whole).
    #[test]
    fn command_buttons_hold_their_words_at_every_scale() {
        use crate::hud::{Action, Hud, HudInput};
        use sim::{SimConfig, Simulation};
        let sim = Simulation::new(5, SimConfig::default());
        let settings = crate::Settings::default();
        let by = |kind: u16| -> Vec<u32> {
            sim.world()
                .slots()
                .filter(|s| {
                    sim.world().owner[s.index()] == 0 && sim.world().kind[s.index()] == kind
                })
                .map(|s| s.index() as u32)
                .take(1)
                .collect()
        };
        let (vil, tc) = (by(sim::kinds::VILLAGER), by(sim::kinds::TOWN_CENTER));
        let mut checked = 0;
        for scale in [1.0, 1.25, 1.5, 2.0, 2.5] {
            for (hw, hh) in [(1280.0, 720.0), (1024.0, 576.0)] {
                let camera = crate::Camera::new(
                    sim.map().width(),
                    sim.map().height(),
                    (hw * scale, hh * scale),
                );
                for selected in [&vil, &tc] {
                    let input = HudInput {
                        sim: &sim,
                        player: 0,
                        camera: &camera,
                        selected,
                        build_mode: None,
                        fps: 60.0,
                        paused: false,
                        speed: 1.0,
                        status: "T0",
                        hover: None,
                        banner: None,
                        ui_scale: scale,
                        help: false,
                        targeting: false,
                        defences: false,
                        settings: &settings,
                        notices: &[],
                        hint: None,
                        narration: None,
                        flash: [false; 4],
                        perf: None,
                        fresh: &[],
                    };
                    let hud = Hud::build(&SKINNED, &input);
                    let p = crate::hud::Painter::scaled(&SKINNED, scale);
                    for b in &hud.buttons {
                        let wonder =
                            matches!(b.action, Action::Build(k) if k == sim::kinds::WONDER);
                        if wonder || !matches!(b.action, Action::Build(_) | Action::Train(_)) {
                            continue;
                        }
                        let key = if b.hotkey == ' ' {
                            String::new()
                        } else {
                            b.hotkey.to_string()
                        };
                        assert!(
                            p.button_text_fits(b, &key),
                            "{:?} {:?} at x{scale} in {hw}x{hh}",
                            b.label,
                            b.cost
                        );
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 40, "{checked}");
    }

    /// The nine pieces of a box put back together are the box.
    #[test]
    fn nine_pieces_rebuild_the_box() {
        for style in [Style::Panel, Style::Button, Style::Warn] {
            let b = bucket(1.5);
            let c = corner(style, b);
            let t = 2 * c + 1;
            let whole = render_box(style, 1.5, c as f32, t, t);
            let pieces = nine(&whole, 1, c);
            assert_eq!(pieces.len(), 9);
            assert_eq!(pieces[Piece::TopLeft as usize].get(0, 0)[3], 0, "rounded");
            let fill = pieces[Piece::Fill as usize].get(0, 0);
            assert_eq!(fill[3], 255);
            assert_eq!(
                pieces[Piece::BottomRight as usize].get(c - 1, c - 1),
                whole.get(t - 1, t - 1)
            );
        }
        assert_eq!(bucket(1.0), 0);
        assert_eq!(bucket(1.5), 2);
        assert_eq!(bucket(2.0), 3);
        assert_eq!(BUCKETS[bucket(1.875)], 2.0);
    }
}
