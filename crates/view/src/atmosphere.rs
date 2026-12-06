//! The atmosphere (`docs/look/atmosphere.md`): with the new art on, the
//! touches that make the picture one sunlit place rather than sprites on a
//! texture. Never-seen ground is a dark ink-blue haze with a feathered,
//! wobbling edge; ground seen once and out of sight is a cool, faded
//! memory of itself; past the map's edge the ground fades into the haze;
//! soft cloud shadows drift over ground and sprites alike; a gentle grade
//! warms the highlights, cools the shadows and darkens the corners a
//! touch; and glints sparkle on deep water.
//!
//! This module is the reference: both renderers do these sums in this
//! order, the software rasteriser by calling these functions, the GPU in
//! `crates/render/src/shaders/` (`common.wgsl`, `ground.wgsl`,
//! `sprites.wgsl`). Everything is a function of world position, the
//! window position (the grade's vignette) and the renderers' clock, which
//! wraps at [`crate::ground::PERIOD`] with every drift a whole number of
//! cycles in it: no randomness, no wall clock.
//!
//! Nothing here can show what the fog hides: the haze takes over wherever
//! the fog's light is zero, and the feather only ever pushes the haze
//! further onto ground the player knows, never back off ground they do
//! not (see [`fog_tone`]).

use crate::ground::{noise_at, smoothstep, NOISE_PER_TILE};

/// The haze's darker colour, sRGB 0 to 1: ink blue.
pub const HAZE_DARK: [f32; 3] = [0.17, 0.19, 0.26];
/// The haze's lighter colour: a dusky parchment grey.
pub const HAZE_LIGHT: [f32; 3] = [0.25, 0.25, 0.29];
/// The noise scales the haze is mottled at, multiples of
/// [`NOISE_PER_TILE`]: about 20 and 6 tiles across.
pub const HAZE_SCALES: [f32; 2] = [0.4, 1.3];
/// How much of the haze's mottle shows zoomed all the way out (zoom
/// level 0.5), where its clouds would otherwise crowd the window and read
/// as a storm; it rises to all of it at zoom level 1 ([`haze_contrast`]).
pub const HAZE_CALM: f32 = 0.4;
/// The feather: how far, in fog light, the noise pushes the haze onto
/// known ground, at most.
pub const FEATHER: f32 = 0.4;
/// The feather's noise scales: about 3 tiles and 1 across.
pub const FEATHER_SCALES: [f32; 2] = [2.5, 7.0];
/// The light over which known ground rises out of the haze: from 0 to this.
pub const KNOWN_RAMP: f32 = 0.5;
/// How much colour a memory keeps: 0 is grey, 1 all of it.
pub const MEMORY_SATURATION: f32 = 0.4;
/// A memory's light per channel: dimmer, and cool.
pub const MEMORY_TINT: [f32; 3] = [0.55, 0.59, 0.71];
/// The cloud shadows' noise scales: about 32 and 40 tiles across, so the
/// two together repeat only every 160.
pub const CLOUD_SCALES: [f32; 2] = [0.25, 0.2];
/// How fast the clouds' noise drifts, texels a second: half a texel, so
/// each comes back to where it started after [`crate::ground::PERIOD`].
/// Toward the world's -x, up and to the left on screen, 0.06 and 0.08
/// tiles a second.
pub const CLOUD_DRIFT: f32 = 0.5;
/// How much a cloud's shadow darkens, at its thickest: enough that, as
/// the clouds drift, a stretch of grass or a white marble temple goes
/// darker or lighter by 8% and more over a couple of minutes (subtle in a
/// still, seen in motion); at most 18%.
pub const CLOUD_DEPTH: f32 = 0.17;
/// The share of the sky in cloud: the noise over which the shadow rises.
pub const CLOUD_EDGES: [f32; 2] = [0.54, 0.68];
/// The grade's extra saturation at mid-grey (none at black or white).
pub const GRADE_SATURATION: f32 = 0.14;
/// The highlights' warmth: a factor per channel at full.
pub const GRADE_WARM: [f32; 3] = [0.035, 0.01, -0.045];
/// The shadows' coolness: a factor per channel at full.
pub const GRADE_COOL: [f32; 3] = [-0.04, 0.0, 0.06];
/// How much the corners are darkened.
pub const VIGNETTE: f32 = 0.06;
/// How far past the map's edge the ground fades out, tiles.
pub const EDGE_FADE: f32 = 1.6;
/// The glints' two fine noise scales: the noise 0.6 and 0.85 tiles across.
pub const GLINT_SCALES: [f32; 2] = [13.7, 9.3];
/// The glints' drift, texels a second; whole halves, so they wrap.
pub const GLINT_DRIFT: [f32; 2] = [2.0, -1.5];
/// How bright a glint is at most.
pub const GLINT_MAX: f32 = 0.55;

/// Rec. 601 luma, as the colour sets' tint reads it.
#[inline]
pub fn luma(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

#[inline]
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// How much of the haze's mottle shows at zoom level `zoom_level` (the
/// player's, display scale aside): [`HAZE_CALM`] at 0.5, rising to all of
/// it at 1 and above.
#[inline]
pub fn haze_contrast(zoom_level: f32) -> f32 {
    (HAZE_CALM + (1.0 - HAZE_CALM) * (zoom_level - 0.5) * 2.0).clamp(HAZE_CALM, 1.0)
}

/// The haze over never-seen ground at world `(x, y)` (tiles): ink blue,
/// mottled lighter over tens of tiles, the mottle's contrast `contrast`
/// (from [`haze_contrast`]) about its middle.
pub fn haze(noise: &[u8], x: f32, y: f32, contrast: f32) -> [f32; 3] {
    let a = HAZE_SCALES[0] * NOISE_PER_TILE;
    let b = HAZE_SCALES[1] * NOISE_PER_TILE;
    let n = noise_at(noise, x * a + 59.0, y * a + 173.0) * 0.7
        + noise_at(noise, y * b + 211.0, x * b + 7.0) * 0.3;
    let t = smoothstep(0.3, 0.7, n);
    let t = if contrast >= 1.0 {
        t
    } else {
        0.5 + (t - 0.5) * contrast
    };
    mix3(HAZE_DARK, HAZE_LIGHT, t)
}

/// How far the haze reaches onto known ground at world `(x, y)`, in fog
/// light: 0 to [`FEATHER`], never less than 0.
pub fn feather(noise: &[u8], x: f32, y: f32) -> f32 {
    let a = FEATHER_SCALES[0] * NOISE_PER_TILE;
    let b = FEATHER_SCALES[1] * NOISE_PER_TILE;
    let n = noise_at(noise, x * a + 31.0, y * a + 97.0) * 0.65
        + noise_at(noise, y * b + 143.0, x * b + 61.0) * 0.35;
    n * FEATHER
}

/// What a colour looks like from memory: faded toward its grey, dimmer
/// and cool.
#[inline]
pub fn remembered(c: [f32; 3]) -> [f32; 3] {
    let l = luma(c);
    let d = mix3([l; 3], c, MEMORY_SATURATION);
    [
        d[0] * MEMORY_TINT[0],
        d[1] * MEMORY_TINT[1],
        d[2] * MEMORY_TINT[2],
    ]
}

/// A colour `c` (already in the cloud's shadow) seen through the fog at
/// light `light` (0 to 1, as `crate::fog` gives it, interpolated):
///
/// - in sight (1): itself;
/// - seen once (0.5): [`remembered`];
/// - never seen (0): the haze.
///
/// Between, it rises out of the haze over light 0 to [`KNOWN_RAMP`],
/// with the feather (0 to [`FEATHER`]) taken off the light first, so the
/// haze's edge wobbles onto known ground. Where the light is 0 this is the
/// haze exactly, whatever the feather: nothing of the ground shows. The
/// haze and the feather are only read where they can matter (`haze` and
/// `feather` give them), as the GPU reads them.
pub fn fog_tone(
    c: [f32; 3],
    light: f32,
    feather: impl FnOnce() -> f32,
    haze: impl FnOnce() -> [f32; 3],
) -> [f32; 3] {
    if light <= 0.0 {
        return haze();
    }
    let seen = if light >= 1.0 {
        c
    } else {
        mix3(remembered(c), c, smoothstep(0.5, 1.0, light))
    };
    if light >= KNOWN_RAMP + FEATHER {
        return seen;
    }
    let known = smoothstep(0.0, KNOWN_RAMP, light - feather().max(0.0));
    mix3(haze(), seen, known)
}

/// The cloud shadows at world `(x, y)` at `time` seconds: a factor from
/// `1 - CLOUD_DEPTH` (under the thickest cloud) to 1 (open sky). Two
/// reads of the noise, broad, drifting the same way at a little different
/// speeds so the clouds change shape as they go.
pub fn cloud(noise: &[u8], x: f32, y: f32, time: f32) -> f32 {
    let a = CLOUD_SCALES[0] * NOISE_PER_TILE;
    let b = CLOUD_SCALES[1] * NOISE_PER_TILE;
    let drift = CLOUD_DRIFT * time;
    let n = noise_at(noise, x * a + drift + 13.0, y * a + 71.0) * 0.55
        + noise_at(noise, y * b + 5.0, x * b + drift + 191.0) * 0.45;
    1.0 - CLOUD_DEPTH * smoothstep(CLOUD_EDGES[0], CLOUD_EDGES[1], n)
}

/// The cloud as it falls on what stands at the light `light`: all of it
/// in sight, none on a memory, as the fog has it.
#[inline]
pub fn cloud_in(cloud: f32, light: f32) -> f32 {
    1.0 - (1.0 - cloud) * smoothstep(0.5, 1.0, light)
}

/// How much finer the glints' noise is read at zoom level `zoom_level`:
/// 1 up to zoom level 1, then the zoom, so a glint stays the same few
/// pixels across on screen however close the camera comes, instead of
/// swelling into a blob.
#[inline]
pub fn glint_scale(zoom_level: f32) -> f32 {
    zoom_level.max(1.0)
}

/// The glints on deep water at world `(x, y)` at `time`, seen at zoom
/// level `zoom_level`: how much of a glint is laid over, 0 to
/// [`GLINT_MAX`], where `deep` of the blend is deep water. Small and
/// sparse: two fine reads of the noise at scales that do not divide each
/// other (finer when zoomed in, [`glint_scale`]), drifting different ways
/// with the water, must both be high, and a broad one too, so the glints
/// neither line up in a lattice nor fill the sea.
pub fn glint(noise: &[u8], x: f32, y: f32, time: f32, deep: f32, zoom_level: f32) -> f32 {
    if deep <= 0.0 {
        return 0.0;
    }
    let fine = glint_scale(zoom_level);
    let a = GLINT_SCALES[0] * NOISE_PER_TILE * fine;
    let b = GLINT_SCALES[1] * NOISE_PER_TILE * fine;
    let f = noise_at(
        noise,
        x * a + GLINT_DRIFT[0] * time + 3.0,
        y * a + GLINT_DRIFT[1] * time + 89.0,
    );
    let g = noise_at(
        noise,
        y * b - GLINT_DRIFT[1] * time + 151.0,
        x * b + GLINT_DRIFT[0] * time + 47.0,
    );
    let sparse = noise_at(
        noise,
        y * (NOISE_PER_TILE * 1.1) + 17.0,
        x * (NOISE_PER_TILE * 1.1) + 233.0,
    );
    smoothstep(0.8, 0.9, f)
        * smoothstep(0.78, 0.88, g)
        * smoothstep(0.5, 0.75, sparse)
        * deep
        * GLINT_MAX
}

/// The grade, on a colour of the world at window pixel `(px, py)` (its
/// centre) of a `viewport`-sized window: a little more colour in the
/// mid-tones, warm highlights, cool shadows (by factors, so black stays
/// black and white is not pushed past white), and the corners darkened by
/// [`VIGNETTE`] at most. Never on the UI.
pub fn grade(c: [f32; 3], px: f32, py: f32, viewport: (f32, f32)) -> [f32; 3] {
    let l = luma(c);
    let mid = 1.0 - (2.0 * l - 1.0).abs();
    let s = 1.0 + GRADE_SATURATION * mid;
    let hi = smoothstep(0.5, 0.95, l);
    let lo = 1.0 - smoothstep(0.04, 0.4, l);
    let dx = (px / viewport.0.max(1.0) - 0.5) * 2.0;
    let dy = (py / viewport.1.max(1.0) - 0.5) * 2.0;
    let r2 = (dx * dx + dy * dy) * 0.5;
    let v = 1.0 - VIGNETTE * smoothstep(0.3, 1.0, r2);
    let mut out = [0.0; 3];
    for k in 0..3 {
        let sat = l + (c[k] - l) * s;
        let toned = sat * (1.0 + GRADE_WARM[k] * hi + GRADE_COOL[k] * lo);
        out[k] = (toned * v).clamp(0.0, 1.0);
    }
    out
}

/// How much of the ground shows at world `(x, y)` past the edge of a
/// `w` x `h` map: 1 on the map, fading to 0 over [`EDGE_FADE`] tiles out,
/// the distance stretched by the noise so the fade's edge is ragged.
pub fn edge_fade(noise: &[u8], x: f32, y: f32, w: f32, h: f32) -> f32 {
    let ox = (-x).max(x - w).max(0.0);
    let oy = (-y).max(y - h).max(0.0);
    let d = (ox * ox + oy * oy).sqrt();
    if d <= 0.0 {
        return 1.0;
    }
    let s = NOISE_PER_TILE * 1.2;
    let n = noise_at(noise, x * s + 113.0, y * s + 29.0);
    1.0 - smoothstep(0.0, EDGE_FADE, d * (0.6 + 0.8 * n))
}

/// The point of a `w` x `h` map nearest world `(x, y)`.
#[inline]
pub fn clamp_to_map(x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    (x.clamp(0.0, w), y.clamp(0.0, h))
}

/// The world point (tiles, on the ground plane) a sprite's light is read
/// at: the middle of its box's bottom edge, `(x, y, w, h)` in
/// world-screen px, where it meets the ground.
#[inline]
pub fn sprite_ground(x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    crate::iso::unproject(x + w * 0.5, y + h)
}

/// The cloud on a world sprite at `(x, y, w, h)` lit `light` (out of
/// 255), at `time`: a byte, 255 for none. Both renderers take it from
/// here, so a sprite is in the same shadow on both.
pub fn sprite_cloud(noise: &[u8], rect: (f32, f32, f32, f32), light: u8, time: f32) -> u8 {
    let (gx, gy) = sprite_ground(rect.0, rect.1, rect.2, rect.3);
    let c = cloud_in(cloud(noise, gx, gy, time), f32::from(light) / 255.0);
    (c * 255.0).round().clamp(0.0, 255.0) as u8
}

/// How much of a world sprite always shows against the haze, at least:
/// what stands on known ground is never lost in it.
pub const SPRITE_VEIL_MIN: f32 = 0.3;
/// How much of itself a world sprite shows at most, from where it stands,
/// over ground never seen behind it ([`SpriteFog::veil`]): a tall sprite on
/// known ground stands in front of the haze, softened.
pub const SPRITE_STAND: f32 = 0.45;
/// How far above its foot (world-screen px) a world sprite is clear of its
/// foot's haze: from its foot, where all of it stands in the haze the
/// ground there is in, the haze thins to only the ground behind its pixel
/// by this height ([`SpriteFog::veil`]).
pub const SPRITE_RISE: f32 = 96.0;
/// The darkest a pixel can be and still be a shadow on the ground when it
/// is translucent ([`is_shadow`]), in bytes out of 255 (exclusive).
pub const SHADOW_BLACK: u8 = 16;

/// Whether a sprite pixel `[r, g, b, a]` (bytes) is a shadow on the ground:
/// translucent and black or nearly (the palette's shadow, the colour
/// sets' baked ones). It fades with the ground it lies on ([`shadow_alpha`]).
#[inline]
pub fn is_shadow(c: [u8; 4]) -> bool {
    c[3] < 255 && c[0].max(c[1]).max(c[2]) < SHADOW_BLACK
}

/// How far ground at world `(x, y)` lit `light` (0 to 1, interpolated)
/// rises out of the haze: 0 all haze, 1 none, as [`fog_tone`] mixes it,
/// with the same feather.
pub fn known(noise: &[u8], light: f32, x: f32, y: f32) -> f32 {
    if light <= 0.0 {
        0.0
    } else if light >= KNOWN_RAMP + FEATHER {
        1.0
    } else {
        smoothstep(0.0, KNOWN_RAMP, light - feather(noise, x, y).max(0.0))
    }
}

/// How far the ground at world-screen `(sx, sy)` (taken down to the ground
/// plane) rises out of the haze in the fog's lights `fog`: [`known`] of
/// their bilinear light there. What the ground shows at that point of the
/// window, so a sprite fades by it pixel by pixel, in step with the ground.
pub fn ground_known(noise: &[u8], fog: &crate::fog::FogLights, sx: f32, sy: f32) -> f32 {
    let (x, y) = crate::iso::unproject(sx, sy);
    known(noise, fog.bilinear(x, y), x, y)
}

/// The fog as it falls on a world sprite, worked once per sprite on the
/// CPU and handed to both renderers (the GPU in its instance data,
/// [`SpriteFog::pack`]); the rest, how far the ground under each pixel
/// rises out of the haze ([`ground_known`]), each renderer reads per pixel
/// from the fog's lights and the noise.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SpriteFog {
    /// Whether the fog touches the sprite at all: not if the ground under
    /// its whole box is clear of the haze. Then it is drawn as if there
    /// were no fog on it.
    pub on: bool,
    /// How far the ground where it stands (its foot, or its building's
    /// for an effect) rises out of the haze ([`known`]), out of 255.
    pub stand: u8,
    /// The haze at its foot, sRGB bytes.
    pub haze: [u8; 3],
}

impl SpriteFog {
    /// No fog on it at all.
    pub const CLEAR: SpriteFog = SpriteFog {
        on: false,
        stand: 255,
        haze: [0; 3],
    };

    /// As the GPU's one word of the sprite instance: the haze's three
    /// bytes from the lowest, then how far it stands out of it; 0 for
    /// [`SpriteFog::CLEAR`] (the haze is never black).
    pub fn pack(&self) -> u32 {
        if !self.on {
            return 0;
        }
        let [r, g, b] = self.haze.map(u32::from);
        r | g << 8 | b << 16 | u32::from(self.stand) << 24
    }

    /// How much of the sprite shows at a pixel `above` world-screen px over
    /// its bottom edge, over ground that rises `ground` out of the haze
    /// ([`ground_known`]): no more than that ground shows, and no more
    /// than where it stands lets it show at its foot, thinning linearly to
    /// no limit [`SPRITE_RISE`] up (so it fades from its foot up, smoothly,
    /// not all of it by one number); but over ground never seen, at least
    /// [`SPRITE_STAND`] of it where it stands in the clear, and never less
    /// than [`SPRITE_VEIL_MIN`]: what stands on known ground is never
    /// lost. Neighbours fade as the ground under them does, and differ
    /// only by their feet. 1 (exactly) where the fog does not touch the
    /// sprite.
    pub fn veil(&self, ground: f32, above: f32) -> f32 {
        if !self.on {
            return 1.0;
        }
        let stand = f32::from(self.stand) / 255.0;
        let cap = stand + (1.0 - stand) * (above / SPRITE_RISE).clamp(0.0, 1.0);
        ground
            .min(cap)
            .max(stand.min(SPRITE_STAND))
            .max(SPRITE_VEIL_MIN)
    }
}

/// How much of a shadow pixel of alpha `alpha` (0 to 1) over ground that
/// rises `ground` out of the haze is left: all of it over ground in sight,
/// none over the haze, as the ground's own colour fades; a translucent
/// pixel that is not a shadow keeps its alpha.
#[inline]
pub fn shadow_alpha(alpha: f32, ground: f32) -> f32 {
    alpha * ground
}

/// The fog on a world sprite at `(x, y, w, h)` (world-screen px), standing
/// at `stand` (world-screen px, on the ground; none: the middle of its
/// box's bottom edge), in the fog's lights `fog` (none:
/// [`SpriteFog::CLEAR`]), seen at zoom level `zoom_level` (the haze's
/// mottle, [`haze_contrast`]).
pub fn sprite_fog(
    noise: &[u8],
    fog: Option<&crate::fog::FogLights>,
    rect: (f32, f32, f32, f32),
    stand: Option<(f32, f32)>,
    zoom_level: f32,
) -> SpriteFog {
    let Some(fog) = fog else {
        return SpriteFog::CLEAR;
    };
    let (x, y, w, h) = rect;
    let (gx, gy) = sprite_ground(x, y, w, h);
    let (sx, sy) = stand.map_or((gx, gy), |(sx, sy)| crate::iso::unproject(sx, sy));
    // Clear of the haze everywhere under the box and at its foot, if the
    // lights at every tile corner the box's ground covers are clear of the
    // feather: the bilinear light is never lower than the lowest of them.
    let corners = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)]
        .map(|(cx, cy)| crate::iso::unproject(cx, cy));
    let (mut x0, mut x1, mut y0, mut y1) = (sx, sx, sy, sy);
    for &(cx, cy) in &corners {
        x0 = x0.min(cx);
        x1 = x1.max(cx);
        y0 = y0.min(cy);
        y1 = y1.max(cy);
    }
    let clear_light = ((KNOWN_RAMP + FEATHER) * 255.0).ceil() as u8 + 1;
    let (i0, i1) = (x0.floor() as i32, x1.floor() as i32 + 1);
    let (j0, j1) = (y0.floor() as i32, y1.floor() as i32 + 1);
    let all_clear = (j0..=j1).all(|j| {
        (i0..=i1).all(|i| {
            fog.at(
                i.clamp(0, fog.width as i32 - 1),
                j.clamp(0, fog.height as i32 - 1),
            ) >= clear_light
        })
    });
    if all_clear {
        return SpriteFog::CLEAR;
    }
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    SpriteFog {
        on: true,
        stand: byte(known(noise, fog.bilinear(sx, sy), sx, sy)),
        haze: haze(noise, gx, gy, haze_contrast(zoom_level)).map(byte),
    }
}

/// A world sprite's colour (sRGB 0 to 1, already tinted) as the
/// atmosphere draws it at window pixel `(px, py)`: in its cloud
/// (`shade`, a byte from [`sprite_cloud`]), toned by its light as the fog
/// tones the ground (a memory is faded and cool, not merely dim), faded
/// into `haze` (sRGB bytes) to show only `veil` of itself
/// ([`SpriteFog::veil`]), and graded.
#[allow(clippy::too_many_arguments)]
pub fn sprite_colour(
    c: [f32; 3],
    light: u8,
    shade: u8,
    veil: f32,
    haze: [u8; 3],
    px: f32,
    py: f32,
    viewport: (f32, f32),
) -> [f32; 3] {
    let k = f32::from(shade) / 255.0;
    let lit = [c[0] * k, c[1] * k, c[2] * k];
    let toned = fog_tone(lit, f32::from(light) / 255.0, || 0.0, || [0.0; 3]);
    let toned = if veil >= 1.0 {
        toned
    } else {
        mix3(haze.map(|v| f32::from(v) / 255.0), toned, veil)
    };
    grade(toned, px, py, viewport)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::tests::committed_art;

    /// Where the fog's light is zero, the haze and nothing else, whatever
    /// the colour under it and however the feather falls; where it is
    /// full, the colour itself.
    #[test]
    fn the_unseen_is_haze_and_the_seen_is_itself() {
        let haze = [0.1, 0.1, 0.15];
        for c in [[0.0; 3], [1.0; 3], [0.9, 0.2, 0.1]] {
            for f in [0.0, 0.1, FEATHER] {
                assert_eq!(fog_tone(c, 0.0, || f, || haze), haze);
                assert_eq!(fog_tone(c, 1.0, || f, || haze), c);
            }
        }
        // A memory: dimmer, greyer and cooler, not black.
        let grass = [0.35, 0.55, 0.2];
        let m = fog_tone(grass, 128.0 / 255.0, || 0.0, || haze);
        assert!(m[1] < grass[1] * 0.7 && m[1] > 0.15, "{m:?}");
        assert!(m[2] / m[1] > grass[2] / grass[1], "cooler: {m:?}");
        assert!((m[1] - m[0]) < (grass[1] - grass[0]) * 0.6, "greyer: {m:?}");
    }

    #[test]
    fn the_haze_and_the_feather_are_bounded_and_deterministic() {
        let art = committed_art();
        let (mut lo, mut hi) = (1.0f32, 0.0f32);
        for i in 0..4000 {
            let (x, y) = (i as f32 * 0.173 - 40.0, i as f32 * 0.091 - 20.0);
            let f = feather(&art.noise, x, y);
            assert!((0.0..=FEATHER).contains(&f), "{f}");
            assert_eq!(f, feather(&art.noise, x, y));
            lo = lo.min(f);
            hi = hi.max(f);
            let h = haze(&art.noise, x, y, 1.0);
            for k in 0..3 {
                assert!(h[k] >= HAZE_DARK[k] - 1e-6 && h[k] <= HAZE_LIGHT[k].max(HAZE_DARK[k]));
            }
        }
        assert!(
            hi - lo > FEATHER * 0.4,
            "the feather should wobble: {lo}..{hi}"
        );
    }

    /// The cloud shadows: within their depth, a function of place and time
    /// alone, moving with time, and the same when the clock wraps.
    #[test]
    fn cloud_shadows_are_bounded_deterministic_and_drift() {
        let art = committed_art();
        let n = &art.noise;
        let (mut lo, mut hi) = (1.0f32, 0.0f32);
        let mut moved = 0;
        for i in 0..5000 {
            let (x, y) = (i as f32 * 0.37 % 160.0, i as f32 * 0.23 % 140.0);
            let c = cloud(n, x, y, 0.0);
            assert!((1.0 - CLOUD_DEPTH - 1e-6..=1.0).contains(&c), "{c}");
            assert_eq!(c, cloud(n, x, y, 0.0));
            let later = cloud(n, x, y, 20.0);
            moved += usize::from((later - c).abs() > 1e-3);
            let wrapped = cloud(n, x, y, crate::ground::PERIOD);
            assert!((wrapped - c).abs() < 1e-3, "{c} {wrapped}");
            lo = lo.min(c);
            hi = hi.max(c);
        }
        assert!(hi == 1.0 && lo < 1.0 - CLOUD_DEPTH * 0.9, "{lo}..{hi}");
        assert!(moved > 500, "the clouds drift: {moved}");
        // On a sprite in sight, the same as on the ground at its foot; on
        // a memory, none.
        let rect = (100.0, 300.0, 40.0, 60.0);
        let (gx, gy) = sprite_ground(rect.0, rect.1, rect.2, rect.3);
        let want = (cloud(n, gx, gy, 3.0) * 255.0).round() as u8;
        assert_eq!(sprite_cloud(n, rect, 255, 3.0), want);
        assert_eq!(sprite_cloud(n, rect, 128, 3.0), 255);
    }

    /// The clouds are seen in motion: over a strip of four frames 40
    /// seconds apart, a good share of the ground goes 8% darker or lighter
    /// (on grass and on white marble alike, the shadow being a factor),
    /// while no stretch ever darkens by more than the depth.
    #[test]
    fn cloud_shadows_are_perceptible_in_motion() {
        const { assert!(CLOUD_DEPTH <= 0.18) };
        let art = committed_art();
        let (mut moved, mut n) = (0, 0);
        for i in 0..2000 {
            let (x, y) = (i as f32 * 0.53 % 120.0, i as f32 * 0.29 % 110.0);
            let k: Vec<f32> = [0.0, 40.0, 80.0, 120.0]
                .iter()
                .map(|&t| cloud(&art.noise, x, y, t))
                .collect();
            let (lo, hi) = k
                .iter()
                .fold((1.0f32, 0.0f32), |(a, b), &v| (a.min(v), b.max(v)));
            assert!(1.0 - lo / hi <= CLOUD_DEPTH + 1e-6);
            moved += usize::from(1.0 - lo / hi >= 0.08);
            n += 1;
        }
        let share = moved as f32 / n as f32;
        assert!(
            share > 0.2,
            "{share} of the ground changes by 8% over the strip"
        );
    }

    /// The grade is gentle: black stays black, white stays white in the
    /// middle of the window, mid-tones gain a little colour, and the
    /// corners darken by the vignette at most.
    #[test]
    fn the_grade_is_gentle() {
        let vp = (1280.0, 720.0);
        assert_eq!(grade([0.0; 3], 640.0, 360.0, vp), [0.0; 3]);
        let w = grade([1.0; 3], 640.0, 360.0, vp);
        assert!(w.iter().all(|&v| v >= 0.94), "{w:?}");
        let mid = [0.55, 0.45, 0.3];
        let g = grade(mid, 640.0, 360.0, vp);
        assert!(g[0] - g[2] > mid[0] - mid[2], "more colour: {g:?}");
        for c in [[0.2, 0.3, 0.4], mid, [0.8, 0.8, 0.75]] {
            let centre = grade(c, 640.0, 360.0, vp);
            let corner = grade(c, 0.5, 0.5, vp);
            for k in 0..3 {
                let r = corner[k] / centre[k];
                assert!((1.0 - VIGNETTE - 0.01..=1.0).contains(&r), "{r}");
            }
        }
    }

    #[test]
    fn the_ground_fades_past_the_edge() {
        let art = committed_art();
        let n = &art.noise;
        assert_eq!(edge_fade(n, 3.0, 4.0, 10.0, 10.0), 1.0);
        assert_eq!(edge_fade(n, 0.0, 10.0, 10.0, 10.0), 1.0);
        assert!(edge_fade(n, -0.3, 5.0, 10.0, 10.0) > 0.4);
        assert_eq!(edge_fade(n, -5.0, 5.0, 10.0, 10.0), 0.0);
        assert_eq!(edge_fade(n, 5.0, 15.0, 10.0, 10.0), 0.0);
    }

    /// A sprite fades into the haze as the ground under each of its pixels
    /// does: not at all with no fog or in the open, never all the way, no
    /// more than the ground shows over ground never seen but where it
    /// stands in the clear, thinning from its foot up.
    #[test]
    fn sprites_fade_into_the_haze_as_the_ground_under_their_pixels() {
        use crate::fog::FogLights;
        let art = committed_art();
        let n = &art.noise;
        // A tree's box standing on tile (4, 4).
        let (fx, fy) = crate::iso::project(4.5, 4.5, 0.0);
        let rect = (fx - 20.0, fy - 70.0, 40.0, 72.0);
        assert_eq!(sprite_fog(n, None, rect, None, 1.0), SpriteFog::CLEAR);
        let lit = FogLights::lit(10, 10);
        let clear = sprite_fog(n, Some(&lit), rect, None, 1.0);
        assert_eq!(clear, SpriteFog::CLEAR);
        assert_eq!(clear.pack(), 0);
        assert_eq!(clear.veil(0.0, 0.0), 1.0, "no fog on it: all of it");
        // All around it never seen: as faded as a sprite gets.
        let mut fog = sim::Fog::new(10, 10);
        fog.see(4, 4);
        let lights = FogLights::from_fog(&fog);
        let lone = sprite_fog(n, Some(&lights), rect, None, 1.0);
        assert!(lone.on && lone.stand < 40, "{lone:?}");
        assert_eq!(lone.veil(0.0, 0.0), SPRITE_VEIL_MIN);
        assert_eq!(lone.veil(0.0, 72.0), SPRITE_VEIL_MIN);
        // Known ground in front, never seen behind (the top of the
        // window): the foot shows in full, the top over the unseen ground
        // behind it is softened, and a pixel over ground in the clear
        // shows in full all the way up.
        let mut fog = sim::Fog::new(10, 10);
        for y in 0..10 {
            for x in 0..10 {
                if x + y >= 6 {
                    fog.see(x, y);
                }
            }
        }
        let back = sprite_fog(n, Some(&FogLights::from_fog(&fog)), rect, None, 1.0);
        assert_eq!(back.stand, 255, "{back:?}");
        assert_eq!(back.veil(1.0, 0.0), 1.0);
        assert_eq!(back.veil(1.0, 72.0), 1.0);
        let top = back.veil(0.0, 72.0);
        assert!((SPRITE_VEIL_MIN..=SPRITE_STAND).contains(&top), "{top}");
        assert_eq!(top, SPRITE_STAND, "it stands in the clear: that much");
        // Always within its bounds; it fades from its foot up and with the
        // ground under the pixel, never the other way.
        for f in [lone, back] {
            for i in 0..=10 {
                for j in 0..=10 {
                    let (g, h) = (i as f32 / 10.0, j as f32 * 7.2);
                    let k = f.veil(g, h);
                    assert!((SPRITE_VEIL_MIN..=1.0).contains(&k), "{k}");
                    assert!(k >= f.veil(g * 0.5, h) - 1e-6, "more ground, more sprite");
                    assert!(k >= f.veil(g, h * 0.5) - 1e-6, "thins with height");
                }
            }
        }
        // Over ground never seen, never more than the stand's share.
        for h in [0.0, 20.0, 40.0, 80.0] {
            assert!(back.veil(0.0, h) <= SPRITE_STAND + 1e-6);
            assert!(lone.veil(0.0, h) <= SPRITE_STAND + 1e-6);
        }
        // A tree whose foot is in the feather, its canopy over clear
        // ground: hazed at the base, clear at the top, nothing in between
        // a step.
        let hazed = SpriteFog {
            on: true,
            stand: 51,
            haze: [60, 60, 70],
        };
        let column: Vec<f32> = (0..=96).map(|h| hazed.veil(1.0, h as f32)).collect();
        assert!(column[0] < 0.31 && column[96] > 0.99, "{column:?}");
        for w in column.windows(2) {
            assert!(w[1] >= w[0] && w[1] - w[0] < 0.03, "smooth: {w:?}");
        }
        // The GPU's word carries it all, and the haze is never black.
        let w = back.pack();
        assert_eq!(
            w.to_le_bytes(),
            [back.haze[0], back.haze[1], back.haze[2], back.stand]
        );
        assert!(back.haze.iter().all(|&c| c > 0));
    }

    /// Trees side by side across the haze's edge fade as one: at any pixel
    /// two neighbours' veils differ by little, where flat per-foot veils
    /// stepped from the floor to all of it from one to the next.
    #[test]
    fn neighbouring_sprites_fade_alike() {
        use crate::fog::FogLights;
        let art = committed_art();
        let n = &art.noise;
        // A fog edge running across the map: seen from x + y = 9 on.
        let mut fog = sim::Fog::new(20, 20);
        for y in 0..20 {
            for x in 0..20 {
                if x + y >= 14 {
                    fog.see(x, y);
                }
            }
        }
        let lights = FogLights::from_fog(&fog);
        let tree = |tx: f32, ty: f32| {
            let (fx, fy) = crate::iso::project(tx, ty, 0.0);
            (fx - 24.0, fy - 112.0, 48.0, 112.0)
        };
        let mut worst = 0.0f32;
        let mut stepped = 0.0f32;
        for k in 0..40 {
            // A tree and its neighbour a step further along the map's diagonal
            // or across it.
            let t = 3.0 + k as f32 * 0.25;
            for (dx, dy) in [(1.0, 0.0), (0.0, 1.0), (0.7, 0.7)] {
                let (a, b) = (tree(8.0, t), tree(8.0 + dx, t + dy));
                let (fa, fb) = (
                    sprite_fog(n, Some(&lights), a, None, 1.0),
                    sprite_fog(n, Some(&lights), b, None, 1.0),
                );
                // Every window point both boxes cover.
                let (x0, x1) = (a.0.max(b.0), (a.0 + a.2).min(b.0 + b.2));
                let (y0, y1) = (a.1.max(b.1), (a.1 + a.3).min(b.1 + b.3));
                let mut sy = y0;
                while sy < y1 {
                    let mut sx = x0;
                    while sx < x1 {
                        let ground = ground_known(n, &lights, sx, sy);
                        let va = fa.veil(ground, a.1 + a.3 - sy);
                        let vb = fb.veil(ground, b.1 + b.3 - sy);
                        worst = worst.max((va - vb).abs());
                        // As one number to a sprite from its foot, as it was.
                        let (fa, fb) = (f32::from(fa.stand) / 255.0, f32::from(fb.stand) / 255.0);
                        stepped =
                            stepped.max((fa.max(SPRITE_VEIL_MIN) - fb.max(SPRITE_VEIL_MIN)).abs());
                        sx += 3.0;
                    }
                    sy += 3.0;
                }
            }
        }
        eprintln!("neighbours differ by {worst} at most; flat feet by {stepped}");
        assert!(worst < 0.2, "{worst}");
        assert!(worst < stepped, "{worst} vs {stepped}");
    }

    /// An effect on a building takes the fog at its building's foot, not at
    /// its own box's: smoke high over a hazed corner is not dimmed by it.
    #[test]
    fn an_effect_is_hazed_as_its_building_is() {
        use crate::fog::FogLights;
        let art = committed_art();
        let n = &art.noise;
        let mut fog = sim::Fog::new(12, 12);
        for y in 0..12 {
            for x in 0..12 {
                if x + y >= 14 {
                    fog.see(x, y);
                }
            }
        }
        fog.clear_visible();
        for y in 0..12 {
            for x in 0..12 {
                if x + y >= 16 {
                    fog.see(x, y);
                }
            }
        }
        let lights = FogLights::from_fog(&fog);
        // A building in sight at (9, 9); its smoke 90 px above its foot.
        let (gx, gy) = crate::iso::project(9.5, 9.5, 0.0);
        let smoke = (gx - 8.0, gy - 98.0, 16.0, 24.0);
        let own = sprite_fog(n, Some(&lights), smoke, None, 1.0);
        let its = sprite_fog(n, Some(&lights), smoke, Some((gx, gy)), 1.0);
        assert!(own.stand < its.stand, "{own:?} {its:?}");
        assert_eq!(its.stand, 255);
        assert!(its.veil(0.0, 0.0) > own.veil(0.0, 0.0));
        assert_eq!(its.veil(0.0, 0.0), SPRITE_STAND);
    }

    /// A shadow is the translucent near-black the palette and the colour
    /// sets bake, and it goes with the ground it lies on.
    #[test]
    fn shadows_are_translucent_and_black_and_fade_with_the_ground() {
        assert!(is_shadow([0, 0, 0, 100]));
        assert!(is_shadow([12, 9, 15, 200]));
        assert!(!is_shadow([0, 0, 0, 255]), "opaque black is not a shadow");
        assert!(!is_shadow([16, 0, 0, 100]));
        assert!(!is_shadow([200, 180, 160, 100]), "smoke is not a shadow");
        assert_eq!(shadow_alpha(0.4, 1.0), 0.4);
        assert_eq!(shadow_alpha(0.4, 0.0), 0.0);
        assert!((shadow_alpha(0.4, 0.5) - 0.2).abs() < 1e-6);
    }

    /// Zoomed out, the haze's mottle is calmer (`HAZE_CALM`), so it does
    /// not crowd the window like a storm; at zoom 1 and in, all of it.
    #[test]
    fn the_haze_calms_zoomed_out() {
        let art = committed_art();
        assert_eq!(haze_contrast(0.5), HAZE_CALM);
        assert_eq!(haze_contrast(1.0), 1.0);
        assert_eq!(haze_contrast(3.0), 1.0);
        assert!(haze_contrast(0.75) > HAZE_CALM && haze_contrast(0.75) < 1.0);
        let spread = |contrast: f32| {
            let (mut lo, mut hi) = (1.0f32, 0.0f32);
            for i in 0..4000 {
                let (x, y) = (i as f32 * 0.31 % 90.0, i as f32 * 0.17 % 70.0);
                let l = luma(haze(&art.noise, x, y, contrast));
                lo = lo.min(l);
                hi = hi.max(l);
            }
            hi - lo
        };
        let (calm, full) = (spread(haze_contrast(0.5)), spread(1.0));
        assert!(calm <= full * (HAZE_CALM + 0.02), "{calm} vs {full}");
        // About the same middle, so the haze is the same colour, quieter.
        let mid = |c: f32| luma(haze(&art.noise, 10.0, 20.0, c));
        assert!((mid(0.0) - luma(mix3(HAZE_DARK, HAZE_LIGHT, 0.5))).abs() < 1e-6);
    }

    /// A glint is a few screen pixels across at every zoom: zoomed in, the
    /// noise is read finer so it does not swell with the water.
    #[test]
    fn glints_stay_small_on_screen_zoomed_in() {
        let art = committed_art();
        // Mean run of lit pixels along window rows, at zoom level `z`:
        // a window pixel to the right is 1/64/z of a tile along x, back
        // along y.
        let run = |z: f32| {
            let (mut lit, mut runs) = (0usize, 0usize);
            for row in 0..60 {
                let (x0, y0) = (row as f32 * 0.37, 3.0 + row as f32 * 0.29);
                let mut on = false;
                for t in 0..(4000.0 * z) as usize {
                    let d = t as f32 / (64.0 * z);
                    let g = glint(&art.noise, x0 + d, y0 - d, 2.0, 1.0, z) > 0.05;
                    lit += usize::from(g);
                    runs += usize::from(g && !on);
                    on = g;
                }
            }
            lit as f32 / runs.max(1) as f32
        };
        let one = run(1.0);
        assert!(one > 1.0, "{one}");
        for z in [2.0, 3.0] {
            let r = run(z);
            assert!(r < one * 1.4, "zoom {z}: runs of {r} px against {one}");
        }
    }

    #[test]
    fn glints_are_sparse_and_only_on_deep_water() {
        let art = committed_art();
        let n = &art.noise;
        let mut lit = 0;
        for i in 0..10_000 {
            let (x, y) = (i as f32 * 0.0137 % 20.0, i as f32 * 0.0291 % 17.0);
            assert_eq!(glint(n, x, y, 1.0, 0.0, 1.0), 0.0);
            let g = glint(n, x, y, 1.0, 1.0, 1.0);
            assert!((0.0..=GLINT_MAX).contains(&g));
            lit += usize::from(g > 0.05);
        }
        assert!((10..1500).contains(&lit), "{lit} of 10000 glint");
    }
}
