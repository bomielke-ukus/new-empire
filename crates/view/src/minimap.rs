//! The top-down minimap image: one pixel per tile.

use sim::kinds;
use sim::{KindId, PlayerId, Simulation, Visibility};

use crate::camera::Camera;
use crate::fog;
use crate::palette::{self, PLAYER_COLOURS};
use crate::terrain::terrain_colour;

/// An RGBA image, one pixel per tile.
#[derive(Clone, PartialEq, Debug)]
pub struct Minimap {
    /// Width in tiles.
    pub width: u32,
    /// Height in tiles.
    pub height: u32,
    /// RGBA pixels, row-major.
    pub pixels: Vec<[u8; 4]>,
}

/// The mark a thing leaves on the minimap: its owner's colour, or a
/// resource's.
fn mark(kind: KindId, owner: PlayerId) -> [u8; 4] {
    if owner != kinds::GAIA && (owner as usize) < PLAYER_COLOURS.len() {
        let c = PLAYER_COLOURS[owner as usize];
        return [c[0], c[1], c[2], 255];
    }
    let base = palette::base();
    match kind {
        kinds::TREE => base[palette::GREEN_DARK as usize],
        kinds::BERRY_BUSH => base[palette::GREEN_LIGHT as usize],
        kinds::GOLD_MINE => base[palette::GOLD as usize],
        kinds::STONE_MINE => base[palette::GREY_LIGHT as usize],
        _ => base[palette::HIDE as usize],
    }
}

/// Ground never seen on the minimap: black.
pub const UNSEEN: [u8; 4] = [0, 0, 0, 255];
/// Ground never seen on the minimap with the new look's skin: the haze's
/// ink blue ([`crate::atmosphere::HAZE_DARK`]), so the minimap's unknown
/// is the world's, set in its dark well.
pub const UNSEEN_HAZE: [u8; 4] = [43, 48, 66, 255];
/// The map's edge on the minimap with the skin: its bronze
/// ([`crate::skin::BRONZE`]).
pub const EDGE: [u8; 4] = crate::skin::BRONZE;

/// A mark drawn over the minimap: the flash of an attack, the ping of a
/// loss (`docs/03` §6.3).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark {
    /// Tile.
    pub x: i32,
    /// Tile.
    pub y: i32,
    /// RGBA.
    pub colour: [u8; 4],
    /// Side of the square, in tiles.
    pub size: i32,
}

impl Minimap {
    /// Renders terrain, scenery and units, all of them: the view with no
    /// fog.
    pub fn render(sim: &Simulation) -> Minimap {
        Minimap::render_for(sim, None)
    }

    /// Renders the map as `viewer` knows it (`GD-FOG-01`): ground never
    /// seen black, ground seen once dimmed with what was remembered on
    /// it, ground in sight live. `None` shows everything.
    pub fn render_for(sim: &Simulation, viewer: Option<u8>) -> Minimap {
        Minimap::render_marked(sim, viewer, &[])
    }

    /// [`Minimap::render_for`] with marks drawn over it, each a square
    /// centred on its tile.
    pub fn render_marked(sim: &Simulation, viewer: Option<u8>, marks: &[Mark]) -> Minimap {
        Minimap::render_marked_in(sim, viewer, marks, false)
    }

    /// [`Minimap::render_marked`], with the new look's skin if `skin`
    /// (`docs/look/ui.md`): ground never seen is the world's haze
    /// ([`UNSEEN_HAZE`]) rather than black, and the map's edge is a thin
    /// bronze line ([`EDGE`]), so the diamond reads against its dark well
    /// and, at its top point, against the haze over the world.
    pub fn render_marked_in(
        sim: &Simulation,
        viewer: Option<u8>,
        marks: &[Mark],
        skin: bool,
    ) -> Minimap {
        let unseen = if skin { UNSEEN_HAZE } else { UNSEEN };
        let mut m = Minimap::render_plain(sim, viewer, unseen);
        for mark in marks {
            let r = (mark.size.max(1) - 1) / 2;
            for dy in -r..=mark.size.max(1) - 1 - r {
                for dx in -r..=mark.size.max(1) - 1 - r {
                    let (x, y) = (mark.x + dx, mark.y + dy);
                    if x >= 0 && y >= 0 && (x as u32) < m.width && (y as u32) < m.height {
                        m.pixels[(y as u32 * m.width + x as u32) as usize] = mark.colour;
                    }
                }
            }
        }
        if skin {
            let (w, h) = (m.width, m.height);
            for y in 0..h {
                for x in 0..w {
                    if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                        m.pixels[(y * w + x) as usize] = EDGE;
                    }
                }
            }
        }
        m
    }

    fn render_plain(sim: &Simulation, viewer: Option<u8>, unseen: [u8; 4]) -> Minimap {
        let map = sim.map();
        let fog = viewer.and_then(|p| sim.fog(p));
        let (w, h) = (map.width() as u32, map.height() as u32);
        let mut pixels = vec![[0u8; 4]; (w * h) as usize];
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let state = fog.map_or(Visibility::Visible, |f| f.state(x, y));
                if state == Visibility::Unexplored {
                    pixels[(y as u32 * w + x as u32) as usize] = unseen;
                    continue;
                }
                let c = terrain_colour(map.terrain(x, y));
                let shade = (0.82 + 0.06 * map.elevation(x, y) as f32)
                    * fog::tile_light(state) as f32
                    / 255.0;
                let px = |v: f32| (v * shade * 255.0).min(255.0) as u8;
                pixels[(y as u32 * w + x as u32) as usize] = [px(c[0]), px(c[1]), px(c[2]), 255];
            }
        }
        let world = sim.world();
        let mut put = |x: i32, y: i32, c: [u8; 4], seen: Visibility| {
            if x >= 0
                && y >= 0
                && (x as u32) < w
                && (y as u32) < h
                && fog.is_none_or(|f| f.state(x, y) >= seen)
            {
                pixels[(y as u32 * w + x as u32) as usize] = c;
            }
        };
        let stamp = |put: &mut dyn FnMut(i32, i32, [u8; 4], Visibility),
                     x: i32,
                     y: i32,
                     fp: i32,
                     c: [u8; 4],
                     seen: Visibility| {
            if fp > 1 {
                let half = fp / 2;
                for dy in -half..fp - half {
                    for dx in -half..fp - half {
                        put(x + dx, y + dy, c, seen);
                    }
                }
            } else {
                put(x, y, c, seen);
            }
        };
        // What was seen once, where the ground was seen once.
        if let Some(f) = fog {
            for ((x, y), m) in f.memories() {
                let fp = kinds::info(m.kind).footprint as i32;
                let centre = sim::nav::building_centre(x, y, fp);
                stamp(
                    &mut put,
                    centre.x.floor(),
                    centre.y.floor(),
                    fp,
                    mark(m.kind, m.owner),
                    Visibility::Explored,
                );
            }
        }
        // Scenery first, units on top; only where in sight.
        for pass in 0..2 {
            for slot in world.slots() {
                let i = slot.index();
                let kind = world.kind[i];
                let info = kinds::info(kind);
                if (pass == 0) == info.mobile {
                    continue;
                }
                stamp(
                    &mut put,
                    world.pos[i].x.floor(),
                    world.pos[i].y.floor(),
                    info.footprint as i32,
                    mark(kind, world.owner[i]),
                    Visibility::Visible,
                );
            }
        }
        Minimap {
            width: w,
            height: h,
            pixels,
        }
    }
}

/// Where the minimap diamond sits on screen, in window pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MinimapRect {
    /// Centre.
    pub cx: f32,
    /// Centre.
    pub cy: f32,
    /// Full diamond width.
    pub w: f32,
    /// Full diamond height.
    pub h: f32,
}

impl MinimapRect {
    /// A diamond of the given width anchored to the bottom-right of a window,
    /// with `margin` px of padding.
    pub fn bottom_right(viewport: (f32, f32), width: f32, margin: f32) -> MinimapRect {
        let h = width * 0.5;
        MinimapRect {
            cx: viewport.0 - margin - width * 0.5,
            cy: viewport.1 - margin - h * 0.5,
            w: width,
            h,
        }
    }

    /// The four corners `[top, right, bottom, left]` with their texture
    /// coordinates: the map's `(0,0)` corner is the top point.
    pub fn corners(&self) -> [((f32, f32), (f32, f32)); 4] {
        let (hw, hh) = (self.w * 0.5, self.h * 0.5);
        [
            ((self.cx, self.cy - hh), (0.0, 0.0)),
            ((self.cx + hw, self.cy), (1.0, 0.0)),
            ((self.cx, self.cy + hh), (1.0, 1.0)),
            ((self.cx - hw, self.cy), (0.0, 1.0)),
        ]
    }

    /// Map fraction `(u, v)` → window pixel: the inverse of
    /// [`MinimapRect::to_uv`], for any `(u, v)` (outside the map it lands
    /// outside the diamond).
    pub fn from_uv(&self, u: f32, v: f32) -> (f32, f32) {
        (
            self.cx + (u - v) * self.w * 0.5,
            self.cy + (u + v - 1.0) * self.h * 0.5,
        )
    }

    /// Window pixel → map fraction `(u, v)` in `[0, 1]`, or `None` outside
    /// the diamond.
    pub fn to_uv(&self, px: f32, py: f32) -> Option<(f32, f32)> {
        let lx = (px - self.cx) / (self.w * 0.5);
        let ly = (py - self.cy) / (self.h * 0.5);
        let u = (lx + ly + 1.0) * 0.5;
        let v = (ly - lx + 1.0) * 0.5;
        ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then_some((u, v))
    }
}

/// The four corners of what `camera` sees of the ground, top left, top
/// right, bottom right and bottom left of the window, as fractions `(u, v)`
/// of a `map`-tile map (outside `[0, 1]` where the window sees past the
/// map's edge).
pub fn view_corners(camera: &Camera, map: (i32, i32)) -> [(f32, f32); 4] {
    let (w, h) = camera.viewport;
    [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(px, py)| {
        let (tx, ty) = camera.window_to_world(px, py);
        (tx / map.0.max(1) as f32, ty / map.1.max(1) as f32)
    })
}

/// A line segment between two window pixels.
pub type Segment = ((f32, f32), (f32, f32));

/// The part of the segment `a`-`b` inside the unit square, if any
/// (Liang-Barsky).
fn clip_unit(a: (f32, f32), b: (f32, f32)) -> Option<Segment> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [(-dx, a.0), (dx, 1.0 - a.0), (-dy, a.1), (dy, 1.0 - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    (t0 < t1).then_some((
        (a.0 + dx * t0, a.1 + dy * t0),
        (a.0 + dx * t1, a.1 + dy * t1),
    ))
}

/// The camera's view box on the minimap `rect` (`docs/look/ui.md`): the
/// four sides of the window's ground, as segments between window pixels,
/// each cut to what lies on the map, so none strays outside the diamond.
/// On a square map the iso projection makes the box an upright rectangle
/// on the 2:1 diamond; a corner off the map cuts the sides short.
pub fn view_box(camera: &Camera, map: (i32, i32), rect: MinimapRect) -> Vec<Segment> {
    let c = view_corners(camera, map);
    (0..4)
        .filter_map(|i| clip_unit(c[i], c[(i + 1) % 4]))
        .map(|(a, b)| (rect.from_uv(a.0, a.1), rect.from_uv(b.0, b.1)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::SimConfig;

    #[test]
    fn diamond_mapping_round_trips() {
        let r = MinimapRect::bottom_right((1280.0, 720.0), 256.0, 16.0);
        assert_eq!(r.to_uv(r.cx, r.cy), Some((0.5, 0.5)));
        for (p, uv) in r.corners() {
            let got = r.to_uv(p.0, p.1).unwrap();
            assert!(
                (got.0 - uv.0).abs() < 1e-4 && (got.1 - uv.1).abs() < 1e-4,
                "{p:?} -> {got:?} != {uv:?}"
            );
        }
        assert_eq!(
            r.to_uv(r.cx - r.w * 0.5, r.cy - r.h * 0.5),
            None,
            "outside the diamond"
        );
        assert_eq!(r.to_uv(0.0, 0.0), None);
    }

    /// The extent `(min_x, min_y, max_x, max_y)` of a view box's ends.
    fn extent(sides: &[Segment]) -> (f32, f32, f32, f32) {
        let pts = sides.iter().flat_map(|&(a, b)| [a, b]);
        pts.fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |e, p| {
            (e.0.min(p.0), e.1.min(p.1), e.2.max(p.0), e.3.max(p.1))
        })
    }

    /// The camera's view box (`docs/look/ui.md`): its corners are the
    /// window's corners' ground points on the diamond, so each goes back
    /// through the map to the window's own corner; on a square map the
    /// iso projection makes them an upright rectangle.
    #[test]
    fn the_view_box_corners_are_the_cameras_view_corners() {
        let rect = MinimapRect::bottom_right((1280.0, 720.0), 256.0, 16.0);
        let mut cam = Camera::new(128, 128, (1280.0, 720.0));
        cam.set_zoom_index(2);
        cam.look_at_tile(60.0, 66.0);
        let sides = view_box(&cam, (128, 128), rect);
        assert_eq!(sides.len(), 4, "all of it is on the map");
        let window = [(0.0, 0.0), (1280.0, 0.0), (1280.0, 720.0), (0.0, 720.0)];
        for (i, &(a, b)) in sides.iter().enumerate() {
            // Each side starts where the last ended.
            assert_eq!(b, sides[(i + 1) % 4].0);
            // Its start, taken off the minimap and through the world,
            // is the window's corner.
            let (u, v) = rect.to_uv(a.0, a.1).expect("on the diamond");
            let (sx, sy) = crate::iso::project(u * 128.0, v * 128.0, 0.0);
            let (wx, wy) = cam.to_window(sx, sy);
            assert!(
                (wx - window[i].0).abs() < 0.5 && (wy - window[i].1).abs() < 0.5,
                "corner {i}: {wx},{wy}"
            );
            // And the side is a row or a column of the minimap.
            assert!(
                (a.0 - b.0).abs() < 0.01 || (a.1 - b.1).abs() < 0.01,
                "side {i}: {a:?} {b:?}"
            );
        }
        // Its middle is where the camera looks.
        let (x0, y0, x1, y1) = extent(&sides);
        let (cx, cy) = rect.from_uv(60.0 / 128.0, 66.0 / 128.0);
        assert!(((x0 + x1) / 2.0 - cx).abs() < 0.5 && ((y0 + y1) / 2.0 - cy).abs() < 0.5);
    }

    /// Zooming in shows less ground, so the box shrinks, level by level.
    #[test]
    fn the_view_box_shrinks_as_the_camera_zooms_in() {
        let rect = MinimapRect::bottom_right((1280.0, 720.0), 256.0, 16.0);
        let mut cam = Camera::new(128, 128, (1280.0, 720.0));
        cam.set_zoom_index(0);
        let mut last = f32::MAX;
        for zoom in 0..crate::camera::ZOOM_LEVELS.len() {
            cam.set_zoom_index(zoom);
            let (x0, y0, x1, y1) = extent(&view_box(&cam, (128, 128), rect));
            let area = (x1 - x0) * (y1 - y0);
            assert!(area < last, "zoom {zoom}: {area} >= {last}");
            last = area;
        }
    }

    /// Wherever the camera looks, at any zoom and size of window, no part
    /// of the box leaves the diamond.
    #[test]
    fn the_view_box_stays_on_the_minimap() {
        let rect = MinimapRect::bottom_right((1280.0, 720.0), 256.0, 16.0);
        let inside = |p: (f32, f32)| {
            let (lx, ly) = (
                (p.0 - rect.cx) / (rect.w / 2.0),
                (p.1 - rect.cy) / (rect.h / 2.0),
            );
            lx.abs() + ly.abs() <= 1.0 + 1e-3
        };
        let mut seen_cut = false;
        for viewport in [(1280.0, 720.0), (3840.0, 2160.0), (400.0, 300.0)] {
            for zoom in 0..crate::camera::ZOOM_LEVELS.len() {
                for (x, y) in [
                    (0.0, 0.0),
                    (127.0, 0.0),
                    (0.0, 127.0),
                    (127.0, 127.0),
                    (64.0, 3.0),
                    (64.0, 64.0),
                ] {
                    let mut cam = Camera::new(128, 128, viewport);
                    cam.set_zoom_index(zoom);
                    cam.look_at_tile(x, y);
                    let sides = view_box(&cam, (128, 128), rect);
                    assert!(!sides.is_empty(), "something of the map is in view");
                    seen_cut |= sides.len() != 4
                        || sides
                            .iter()
                            .zip(view_corners(&cam, (128, 128)))
                            .any(|(s, c)| {
                                let p = rect.from_uv(c.0, c.1);
                                (s.0 .0 - p.0).abs() > 0.5 || (s.0 .1 - p.1).abs() > 0.5
                            });
                    for &(a, b) in &sides {
                        assert!(
                            inside(a) && inside(b),
                            "{viewport:?} z{zoom} {x},{y}: {a:?} {b:?}"
                        );
                    }
                }
            }
        }
        assert!(seen_cut, "some view reaches past the map's edge");
    }

    /// With the skin (`docs/look/ui.md`), ground never seen is the
    /// haze's blue rather than black, the map's edge a bronze line, and the
    /// rest as without it.
    #[test]
    fn the_skins_minimap_is_hazed_and_edged() {
        let sim = Simulation::new(3, SimConfig::default());
        let (plain, skinned) = (
            Minimap::render_for(&sim, Some(0)),
            Minimap::render_marked_in(&sim, Some(0), &[], true),
        );
        let fog = sim.fog(0).unwrap();
        let (w, h) = (plain.width, plain.height);
        let mut unseen = 0;
        for y in 0..h {
            for x in 0..w {
                let (a, b) = (
                    plain.pixels[(y * w + x) as usize],
                    skinned.pixels[(y * w + x) as usize],
                );
                if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                    assert_eq!(b, EDGE);
                } else if fog.state(x as i32, y as i32) == Visibility::Unexplored {
                    assert_eq!((a, b), (UNSEEN, UNSEEN_HAZE));
                    unseen += 1;
                } else {
                    assert_eq!(a, b);
                }
            }
        }
        assert!(unseen > 1000);
    }

    /// REQ: GD-FOG-01
    #[test]
    fn a_fogged_minimap_is_black_dimmed_or_live_and_marks_what_is_remembered() {
        let mut sim = Simulation::new(
            3,
            SimConfig {
                map: sim::MapSpec {
                    kind: sim::MapKind::Flat,
                    size: 64,
                    players: 2,
                },
                wander: false,
                ..SimConfig::default()
            },
        );
        let spawn = |sim: &mut Simulation, player: u8, kind, x: i32, y: i32| {
            sim.issue(sim::Command {
                player,
                kind: sim::CommandKind::Spawn {
                    kind,
                    pos: sim::nav::centre((x, y)),
                },
            });
        };
        spawn(&mut sim, 0, kinds::CLUBMAN, 10, 10);
        spawn(&mut sim, 1, kinds::CLUBMAN, 40, 40);
        spawn(&mut sim, 1, kinds::HOUSE, 12, 12);
        for _ in 0..3 {
            sim.step();
        }
        let all = Minimap::render(&sim);
        let mine = Minimap::render_for(&sim, Some(0));
        let at = |m: &Minimap, x: i32, y: i32| m.pixels[(y as u32 * m.width + x as u32) as usize];
        let red = PLAYER_COLOURS[1];
        assert_eq!(at(&all, 40, 40), [red[0], red[1], red[2], 255]);
        assert_eq!(at(&mine, 40, 40), [0, 0, 0, 255], "never seen: black");
        assert_eq!(at(&mine, 50, 20), [0, 0, 0, 255]);
        assert_eq!(at(&mine, 10, 10), at(&all, 10, 10), "in sight: live");
        assert_eq!(
            at(&mine, 12, 12),
            [red[0], red[1], red[2], 255],
            "their house, in sight"
        );

        let me = sim
            .world()
            .slots()
            .find(|s| sim.world().owner[s.index()] == 0)
            .map(|s| sim.world().id_at(s))
            .unwrap();
        sim.issue(sim::Command {
            player: 0,
            kind: sim::CommandKind::Move {
                ids: vec![me],
                target: sim::nav::centre((30, 10)),
            },
        });
        for _ in 0..300 {
            sim.step();
        }
        let later = Minimap::render_for(&sim, Some(0));
        let ground = at(&all, 8, 8);
        let dim = at(&later, 8, 8);
        assert!(
            dim[0] < ground[0] && dim[1] < ground[1] && dim != [0, 0, 0, 255],
            "seen once: dimmed ground, {dim:?} vs {ground:?}"
        );
        assert_eq!(
            at(&later, 12, 12),
            [red[0], red[1], red[2], 255],
            "the house is remembered where it stood"
        );
        assert_eq!(
            at(&later, 30, 10),
            at(&all, 30, 10),
            "where I stand now: live"
        );
    }

    #[test]
    fn minimap_shows_starts_in_player_colours() {
        let sim = Simulation::new(9, SimConfig::default());
        let m = Minimap::render(&sim);
        assert_eq!((m.width, m.height), (128, 128));
        for (p, &(sx, sy)) in sim.starts().iter().enumerate() {
            let c = PLAYER_COLOURS[p];
            assert_eq!(
                m.pixels[(sy as u32 * m.width + sx as u32) as usize],
                [c[0], c[1], c[2], 255]
            );
        }
        let greens = m
            .pixels
            .iter()
            .filter(|p| **p == palette::base()[palette::GREEN_DARK as usize])
            .count();
        assert!(greens > 100, "trees should show: {greens}");
    }
}
