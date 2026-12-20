// Sprites, instanced. An indexed page's index 0 is transparent and the
// owning player's palette row supplies the colour, so one atlas serves all
// players. A colour page (bit 7 of the page) is full colour with straight
// alpha, the owner's colour laid on through its mask
// (`docs/look/colour-sets.md`), as `view::raster::tint` does it.

@group(1) @binding(0) var atlas: texture_2d_array<u32>;
@group(1) @binding(1) var palette: texture_2d<f32>;
@group(1) @binding(2) var colour: texture_2d_array<f32>;
@group(1) @binding(3) var mask: texture_2d_array<f32>;
// The fog's light per tile corner (`view::fog::FogLights`), and the
// ground's noise with its sampler, which a world sprite in the atmosphere
// reads to fade by the ground under each of its pixels
// (`view::atmosphere::ground_known`).
@group(2) @binding(0) var fog: texture_2d<f32>;
@group(3) @binding(0) var noise: texture_2d<f32>;
@group(3) @binding(1) var samp: sampler;

// The page bit that marks a colour page (`view::sprites::COLOUR_PAGE`).
const COLOUR_PAGE: u32 = 0x80u;
// The first of the eight player-ramp indices, dark to light.
const RAMP: i32 = 240;

struct Inst {
    // x, y, w, h in world-screen px
    @location(0) rect: vec4<f32>,
    // u, v, uw, vh in atlas px
    @location(1) uv: vec4<f32>,
    // palette row (low four bits; above them a fade in twentieths of the
    // opacity, `view::SpriteInstance::opacity`), flip (bit 0) and atlas
    // page (above it), screen-space flag (bit 0; above it in the
    // atmosphere, the cloud's shadow on it out of 255), light out of 255
    @location(2) misc: vec4<u32>,
    // In the atmosphere, the fog on a world sprite
    // (`view::atmosphere::SpriteFog::pack`): the haze at its foot (sRGB
    // bytes) and, in the top byte, how far the ground where it stands rises
    // out of it; 0 where the fog does not touch it.
    @location(3) fog: u32,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) row: u32,
    @location(2) @interpolate(flat) light: u32,
    @location(3) @interpolate(flat) page: u32,
    @location(4) @interpolate(flat) opacity: f32,
    // In the atmosphere, a world sprite's cloud out of 255; 0 for none
    // (the UI, or the atmosphere off).
    @location(5) @interpolate(flat) cloud: u32,
    // Where the pixel lies across the box, 0 to 1 from its top left.
    @location(6) local: vec2<f32>,
    @location(7) @interpolate(flat) fog: u32,
    // Its box's height, world-screen px.
    @location(8) @interpolate(flat) height: f32,
    // The pixel's world-screen position, px.
    @location(9) world: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Inst) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let c = corners[vi];
    var out: VsOut;
    let corner = inst.rect.xy + c * inst.rect.zw;
    out.cloud = 0u;
    if ((inst.misc.z & 1u) == 1u) {
        out.clip = screen_to_clip(corner);
    } else {
        out.clip = world_to_clip(corner);
        if (atmosphere_on()) {
            out.cloud = (inst.misc.z >> 8u) + 1u;
        }
    }
    var u = c.x;
    if ((inst.misc.y & 1u) == 1u) {
        u = 1.0 - u;
    }
    out.uv = inst.uv.xy + vec2<f32>(u, c.y) * inst.uv.zw;
    out.row = inst.misc.x & 15u;
    out.opacity = 1.0 - f32(inst.misc.x >> 4u) / 20.0;
    out.light = inst.misc.w;
    out.page = inst.misc.y >> 1u;
    out.local = c;
    out.fog = inst.fog;
    out.height = inst.rect.w;
    out.world = corner;
    return out;
}

// `atmosphere::SPRITE_VEIL_MIN`, `SPRITE_STAND`, `SPRITE_RISE`,
// `SHADOW_BLACK`, and the ground's `FEATHER`, `KNOWN_RAMP`.
const SPRITE_VEIL_MIN: f32 = 0.3;
const SPRITE_STAND: f32 = 0.45;
const SPRITE_RISE: f32 = 96.0;
const SHADOW_BLACK: f32 = 16.0;
const FEATHER: f32 = 0.4;
const FEATHER_SCALE_A: f32 = 2.5;
const FEATHER_SCALE_B: f32 = 7.0;
const KNOWN_RAMP: f32 = 0.5;
const NOISE_PER_TILE: f32 = 32.0;
const NOISE_SIZE: f32 = 256.0;

fn byte(w: u32, k: u32) -> f32 {
    return f32((w >> (8u * k)) & 255u) / 255.0;
}

fn noise_at(t: vec2<f32>) -> f32 {
    return textureSampleLevel(noise, samp, t / NOISE_SIZE, 0.0).r;
}

// `atmosphere::feather`.
fn feather(w: vec2<f32>) -> f32 {
    let a = FEATHER_SCALE_A * NOISE_PER_TILE;
    let b = FEATHER_SCALE_B * NOISE_PER_TILE;
    let n = noise_at(vec2<f32>(w.x * a + 31.0, w.y * a + 97.0)) * 0.65
        + noise_at(vec2<f32>(w.y * b + 143.0, w.x * b + 61.0)) * 0.35;
    return n * FEATHER;
}

// `view::fog::FogLights::bilinear`: the fog's light at a point on the map.
fn fog_bilinear(p: vec2<f32>) -> f32 {
    let last = vec2<i32>(textureDimensions(fog)) - vec2<i32>(1, 1);
    let p0 = floor(p);
    let f = p - p0;
    let i = vec2<i32>(p0);
    let a = textureLoad(fog, clamp(i, vec2<i32>(0), last), 0).r;
    let b = textureLoad(fog, clamp(i + vec2<i32>(1, 0), vec2<i32>(0), last), 0).r;
    let c = textureLoad(fog, clamp(i + vec2<i32>(0, 1), vec2<i32>(0), last), 0).r;
    let d = textureLoad(fog, clamp(i + vec2<i32>(1, 1), vec2<i32>(0), last), 0).r;
    let top = a + (b - a) * f.x;
    let bottom = c + (d - c) * f.x;
    return top + (bottom - top) * f.y;
}

// `atmosphere::ground_known`: how far the ground under world-screen `ws`
// rises out of the haze (`atmosphere::known`).
fn ground_known(ws: vec2<f32>) -> f32 {
    let a = ws.x / 32.0;
    let b = ws.y / 16.0;
    let w = vec2<f32>((a + b) * 0.5, (b - a) * 0.5);
    let light = fog_bilinear(w);
    if (light <= 0.0) {
        return 0.0;
    }
    if (light >= KNOWN_RAMP + FEATHER) {
        return 1.0;
    }
    return smoothstep(0.0, KNOWN_RAMP, light - max(feather(w), 0.0));
}

// `atmosphere::SpriteFog::veil`: how much of the sprite shows at a pixel
// over ground that rises `ground` out of the haze.
fn veil(in: VsOut, ground: f32) -> f32 {
    let stand = byte(in.fog, 3u);
    let above = (1.0 - in.local.y) * in.height;
    let cap = stand + (1.0 - stand) * clamp(above / SPRITE_RISE, 0.0, 1.0);
    return max(max(min(ground, cap), min(stand, SPRITE_STAND)), SPRITE_VEIL_MIN);
}

// The colour `rgb` (0 to 1, tinted) and alpha `alpha` (before any fade) of
// a sprite lit `light`: scaled by it, or in the atmosphere for a world
// sprite, `atmosphere::sprite_colour`: in its cloud, toned by its light,
// faded into the haze by the ground under the pixel, graded; a shadow
// fades with that ground instead (`atmosphere::shadow_alpha`).
fn shade(rgb: vec3<f32>, alpha: f32, light: f32, in: VsOut) -> vec4<f32> {
    if (in.cloud == 0u) {
        return vec4<f32>(rgb * light, alpha * in.opacity);
    }
    let lit = rgb * (f32(in.cloud - 1u) / 255.0);
    var toned = mix(vec3<f32>(0.0), seen_at(lit, light), smoothstep(0.0, 0.5, light));
    var a = alpha;
    if (in.fog != 0u) {
        let ground = ground_known(in.world);
        let shadow = alpha < 1.0 && max(rgb.r, max(rgb.g, rgb.b)) < (SHADOW_BLACK - 0.5) / 255.0;
        if (shadow) {
            a = alpha * ground;
        } else {
            let v = veil(in, ground);
            let haze = vec3<f32>(byte(in.fog, 0u), byte(in.fog, 1u), byte(in.fog, 2u));
            toned = mix(haze, toned, v);
        }
    }
    return vec4<f32>(grade(toned, in.clip.xy), a * in.opacity);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Clamp inside the frame so a mirrored edge never samples a neighbour.
    let texel = vec2<i32>(in.uv);
    let light = f32(in.light) / 255.0;
    if ((in.page & COLOUR_PAGE) != 0u) {
        let layer = i32(in.page & (COLOUR_PAGE - 1u));
        let c = textureLoad(colour, texel, layer, 0);
        if (c.a == 0.0) {
            discard;
        }
        // Where the mask is set, the pixel's grey picks a step of the
        // owner's ramp by its luma, lerped toward the next.
        let m = textureLoad(mask, texel, layer, 0).r;
        var rgb = c.rgb;
        if (m > 0.0) {
            let t = clamp(dot(c.rgb, vec3<f32>(0.299, 0.587, 0.114)), 0.0, 1.0) * 7.0;
            let i = min(i32(floor(t)), 7);
            let row = i32(in.row);
            let lo = textureLoad(palette, vec2<i32>(RAMP + i, row), 0).rgb;
            let hi = textureLoad(palette, vec2<i32>(RAMP + min(i + 1, 7), row), 0).rgb;
            rgb = mix(rgb, mix(lo, hi, t - f32(i)), m);
        }
        return shade(rgb, c.a, light, in);
    }
    let idx = textureLoad(atlas, texel, i32(in.page), 0).r;
    if (idx == 0u) {
        discard;
    }
    // Shadow (index 239, the palette's "shadow" special) is the same
    // translucent black on every row; its alpha lives in the palette texture.
    var row = i32(in.row);
    if (idx == 239u) {
        row = 0;
    }
    // Drawn from memory: dimmed to the explored light (`GD-FOG-01`).
    let c = textureLoad(palette, vec2<i32>(i32(idx), row), 0);
    return shade(c.rgb, c.a, light, in);
}
