//! Golden-image tests: render fixed scenes and compare against committed PNGs.
//!
//! These drive the `mapview` binary itself rather than calling the rendering
//! library, because the command line is what CI invokes and what a developer
//! types — so the thing under test is the whole pipeline, including argument
//! handling, not a parallel path that happens to share some code.
//!
//! `mapview` renders through the software rasteriser in `crates/view`, which
//! is a deliberate advantage here over a GPU or even a software Vulkan
//! driver: there is no driver to vary between runners, so a pixel difference
//! means the renderer changed rather than that the machine did.
//!
//! **Tolerance.** The rasteriser uses floating point (it is presentation, not
//! simulation), so exact equality is not promised across architectures. The
//! comparison allows a small per-channel difference on a small fraction of
//! pixels — tight enough to catch a real change, loose enough that a test
//! failing on a different CPU trains nobody to ignore it.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A pixel may differ by this much per channel without counting as different.
const CHANNEL_TOLERANCE: u8 = 2;
/// And at most this fraction of pixels may differ at all.
const MAX_DIFFERING_FRACTION: f64 = 0.002;

/// The scenes pinned here. Small enough to commit and diff by eye, large
/// enough that a layout regression is visible.
struct Scene {
    name: &'static str,
    args: &'static [&'static str],
}

const SCENES: &[Scene] = &[
    Scene {
        // The title screen over the diorama, twenty seconds in, the
        // cursor on NEW GAME.
        name: "title-screen",
        args: &[
            "--screen", "title", "--ticks", "400", "--width", "960", "--height", "540", "--hover",
            "480,222",
        ],
    },
    Scene {
        // The setup screen with a Standard and a Hardest opponent, the
        // declared bonus beside the second, the seed's map previewed,
        // the cursor on START.
        name: "setup-screen",
        args: &[
            "--screen",
            "setup",
            "--seed",
            "1",
            "--size",
            "128",
            "--difficulty",
            "standard,hardest",
            "--width",
            "960",
            "--height",
            "540",
            "--hover",
            "794,373",
        ],
    },
    Scene {
        // The load screen with two saves listed, the cursor on the first.
        name: "load-screen",
        args: &[
            "--screen", "load", "--width", "960", "--height", "540", "--hover", "316,234",
        ],
    },
    Scene {
        // The campaigns over the diorama, twenty seconds in: both towns
        // raided either side of the panel, a locked scenario saying so
        // inside its row.
        name: "campaigns-screen",
        args: &[
            "--screen",
            "campaigns",
            "--ticks",
            "400",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The settings screen with the default keys, the cursor on the
        // first CHANGE button.
        name: "settings-screen",
        args: &[
            "--screen", "settings", "--width", "960", "--height", "540", "--hover", "639,144",
        ],
    },
    Scene {
        // The settings screen's second page (`GD-A11Y-02`): every panel
        // letter with the key it answers to and a CHANGE button.
        name: "settings-letters",
        args: &[
            "--screen",
            "settings-letters",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The actual acceptance replay, during contact between the two armies.
        name: "battle-40v40",
        args: &[
            "--replay",
            "crates/sim/tests/corpus/battle-40v40.ron",
            "--ticks",
            "200",
            "--at",
            "32,34",
            "--zoom",
            "1",
            "--select-kind",
            "bowman",
            "--hud",
            "1",
            "--width",
            "1280",
            "--height",
            "720",
        ],
    },
    Scene {
        // Terrain, elevation shading and scenery, with no units acting and
        // no fog: the map as generated.
        name: "inland-start",
        args: &[
            "--seed",
            "1",
            "--size",
            "96",
            "--players",
            "2",
            "--ticks",
            "0",
            "--start",
            "0",
            "--fog",
            "0",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The three states of the fog (`GD-FOG-01`), zoomed out: the
        // settlement in sight, the scout's trail seen once and dimmed with
        // their house remembered on it, the scout at its end in its own
        // circle of sight, and black beyond; the minimap fogged the same.
        name: "fog-scout",
        args: &[
            "--seed",
            "1",
            "--size",
            "96",
            "--players",
            "2",
            "--scenario",
            "scout",
            "--ticks",
            "400",
            "--zoom",
            "0.5",
            "--at",
            "48,19",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The scenario CI already renders: villagers gathering, a rally
        // point, production queued, the HUD drawn over it.
        name: "gather-hud",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "gather",
            "--ticks",
            "600",
            "--select",
            "3",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // A placement ghost, which is its own sprite path.
        name: "build-ghost",
        args: &[
            "--seed",
            "2",
            "--scenario",
            "build",
            "--ticks",
            "200",
            "--ghost",
            "house",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // Zoomed out: a different terrain chunk path and sprite scale. On
        // another player's start, so without fog: through player 0's eyes
        // it is ground never seen, and the frame was black.
        name: "zoomed-out",
        args: &[
            "--seed",
            "1",
            "--size",
            "96",
            "--players",
            "4",
            "--ticks",
            "300",
            "--zoom",
            "0.5",
            "--start",
            "1",
            "--fog",
            "0",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The Tool Age just arrived and a villager selected: the build
        // grid rings the buildings it opened, and DEFENCES for the tower
        // (`docs/03` §6.3).
        name: "ages-fresh-hud",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "ages",
            "--stockpile",
            "5000",
            "--ticks",
            "100",
            "--select",
            "1",
            "--fresh",
            "1",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The Tool Age settlement: mudbrick buildings, the Town Center
        // selected with the Bronze Age button and its gate on the grid, a
        // technology queued, the farm in the field.
        name: "ages-tool-hud",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "ages",
            "--stockpile",
            "5000",
            "--ticks",
            "100",
            "--select-tc",
            "1",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The Bronze Age has just landed: limestone buildings, the light
        // sweep part-way across the settlement, the banner up.
        name: "ages-bronze-sweep",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "ages",
            "--stockpile",
            "5000",
            "--ticks",
            "1900",
            "--sweep",
            "700",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The Tool Age garrison: every soldier of the slice in a line, the
        // Barracks selected with its roster on the grid (the Axeman greyed
        // for the Axe), two units queued.
        name: "army-hud",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "army",
            "--stockpile",
            "5000",
            "--ticks",
            "40",
            "--select-kind",
            "barracks",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // Two lines fighting in front of the Town Center: arrows in the
        // air, the first corpses down, a bowman selected with its stance
        // and formation on the panel.
        name: "battle-hud",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "battle",
            "--ticks",
            "140",
            "--select-kind",
            "bowman",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The same fight with the players' symbols over everything
        // (`GD-A11Y-03`): blue circles against red squares, readable
        // without the colours.
        name: "battle-symbols",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "battle",
            "--ticks",
            "140",
            "--symbols",
            "always",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // A siege: their column bunched at the shut gate of a palisade that
        // seals the map, the Watch Tower behind it shooting with two bowmen
        // inside, and the tower's panel showing its garrison and its job.
        name: "siege-hud",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "siege",
            "--ticks",
            "262",
            "--select-kind",
            "watch_tower",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // Walls joined into runs (`crates/view/src/walls.rs`): a palisade
        // turning a corner with a T off it and a gate in it, a stone wall
        // on each diagonal with a gate across it, one along x whose gate a
        // soldier of theirs keeps shut, and a lone tile, its post alone.
        name: "walls",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "walls",
            "--ticks",
            "5",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The tooltip (`UX-TIP-01`): the barracks selected and the clubman's
        // button hovered, its cost, time, counters and key in a box above
        // the panel.
        name: "tooltip-hud",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "army",
            "--stockpile",
            "5000",
            "--ticks",
            "40",
            "--select-kind",
            "barracks",
            "--hover-button",
            "CLUBMAN",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // A first-time hint (`docs/03` §7): the side is housed, and the line
        // says what to do about it, centred above the panel.
        name: "hint-hud",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "gather",
            "--ticks",
            "600",
            "--select",
            "3",
            "--hud",
            "1",
            "--hint",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // Waypoints (`UX-CMD-11`): a villager on its way with a gather and a
        // build queued, the dotted line through its points and a flag at
        // each queued one, the house's site already at its pegs.
        name: "waypoints",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "waypoints",
            "--ticks",
            "30",
            "--select",
            "1",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The performance readout (`F4`) with fixed sample numbers: the
        // frame, the tick, its phases and the budgets of `docs/04` §12.
        name: "perf-readout",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "gather",
            "--ticks",
            "200",
            "--hud",
            "1",
            "--perf",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // Two sites rising (`docs/03` §6.2): the storehouse at its pegs, the
        // house's lower half up with its builders hammering.
        name: "site-stages",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "build",
            "--ticks",
            "450",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // Nodes giving out: the tree mid-fall toward the villagers who
        // felled it, the berry bush thinned and the gold vein shrunk.
        name: "felled-tree",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "fell",
            "--ticks",
            "1066",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The battle out of view: the camera up and right of the town, and
        // the red chevron at the edge where the player's own are being hit.
        name: "edge-mark",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "battle",
            "--ticks",
            "150",
            "--at",
            "54,22",
            "--fog",
            "1",
            "--hud",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The F1 controls overlay over a fresh match, with the resource bar
        // still carrying its first-minute hint.
        name: "controls-overlay",
        args: &[
            "--seed",
            "1",
            "--ticks",
            "0",
            "--hud",
            "1",
            "--controls",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The gather scene on a 2x display: the same window in device
        // pixels is twice as large, and the world and HUD must come out at
        // the same apparent size, not at half.
        name: "retina-hud",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "gather",
            "--ticks",
            "600",
            "--select",
            "3",
            "--hud",
            "1",
            "--width",
            "1280",
            "--height",
            "720",
            "--dpi",
            "2",
        ],
    },
    Scene {
        // Once a characterisation scene for a defect: below roughly 960px the
        // resource bar used to run `GOLD` into `POP` and both into the
        // status text. `docs/03` §1 says the layout reflows, and since M3 it
        // does: the worker counts go first, then the text shrinks, then the
        // status. The name is kept so the history of the image reads as one
        // scene.
        name: "narrow-hud-overlap",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "gather",
            "--ticks",
            "600",
            "--hud",
            "1",
            "--width",
            "640",
            "--height",
            "360",
        ],
    },
    Scene {
        // The new art's ground (`docs/look/ground.md`): meadow, dirt, a
        // forest's floor and a beach blending along wobbling edges, the
        // sea drifting and foaming at the shore two and a half seconds in,
        // scenery scattered over it and left out under the trees.
        name: "look-coast",
        args: &[
            "--seed", "1", "--map", "coastal", "--size", "96", "--look", "1", "--zoom", "1",
            "--fog", "0", "--at", "70,40", "--time", "2.5", "--width", "960", "--height", "540",
        ],
    },
    Scene {
        // The battle on the new art's ground, through player 0's eyes:
        // scenery among the fighters, dimmed on ground seen once, none on
        // ground never seen, none under the Town Center.
        name: "look-battle",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "battle",
            "--ticks",
            "140",
            "--look",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The same battle without the new art's atmosphere (`--atmo 0`,
        // `docs/look/atmosphere.md`): the fog black and dimmed, the map's
        // edge cut, no clouds, no grade, as it was drawn before it.
        name: "look-battle-flat",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "battle",
            "--ticks",
            "140",
            "--look",
            "1",
            "--atmo",
            "0",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The new art's ground zoomed out: the textures read from their
        // smaller levels, not shimmering.
        name: "look-zoomed-out",
        args: &[
            "--seed",
            "1",
            "--size",
            "96",
            "--players",
            "4",
            "--ticks",
            "300",
            "--zoom",
            "0.5",
            "--start",
            "1",
            "--fog",
            "0",
            "--look",
            "1",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // A building's life in the new art (`docs/look/buildings.md`): a
        // house site at its pegs, one a third built in its scaffold, one
        // two thirds built with its roof not yet on, a finished house, and
        // theirs fallen to its own rubble on its footprint.
        name: "look-stages",
        args: &[
            "--seed",
            "1",
            "--scenario",
            "stages",
            "--ticks",
            "0",
            "--look",
            "1",
            "--fog",
            "0",
            "--at",
            "45,32",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // Every Greek building in the new art, finished (`--scenario
        // town`): the Wonder, the Town Center and the tall buildings at the
        // back, the training buildings, farms, a Watch Tower, a stone wall
        // turning a corner with a gate in it, a palisade and a Dock on the
        // water, with villagers and soldiers for scale. Only the Greek
        // buildings are loaded (`docs/look/buildings.md`, "Memory"). The
        // art is still being made: expect to re-record this as it changes.
        name: "look-town",
        args: &[
            "--scenario",
            "town",
            "--civ",
            "Greeks",
            "--look",
            "1",
            "--fog",
            "0",
            "--zoom",
            "1",
            "--width",
            "1600",
            "--height",
            "900",
        ],
    },
    Scene {
        // The Greek town in the Tool Age (`--age tool`): only what that
        // age can build, and the buildings a player has before the Bronze
        // Age in their early looks (`docs/look/buildings.md`, "Which
        // look"): the megaron, thatched huts, a palisaded drill yard, a
        // log tower, a wattle-fenced field, a log jetty; the range, stable
        // and market keep their one look.
        name: "look-town-early",
        args: &[
            "--scenario",
            "town",
            "--civ",
            "Greeks",
            "--age",
            "tool",
            "--look",
            "1",
            "--fog",
            "0",
            "--zoom",
            "1",
            "--width",
            "1600",
            "--height",
            "900",
        ],
    },
    Scene {
        // The new art's units (`docs/look/units.md`): two ranks of
        // hoplites closing and fighting in front of the Greek Town Center,
        // blue against red, facings mirrored, a body down, and villagers
        // foraging and walking in their colour sets.
        name: "look-phalanx",
        args: &[
            "--seed",
            "3",
            "--scenario",
            "phalanx",
            "--ticks",
            "200",
            "--civ",
            "Greeks",
            "--look",
            "1",
            "--fog",
            "0",
            "--zoom",
            "1.5",
            "--at",
            "90,33",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The new art's smoke and fire (`docs/look/buildings.md`, "Smoke,
        // flags and fire"): the Egyptian town with some buildings hurt by
        // the simulation's own axemen (`--scenario burning`), the hearths
        // smoking and the hurt burning at their fire points, more and
        // larger as they are worse, at a moment of the renderers' clock.
        name: "look-burning",
        args: &[
            "--scenario",
            "burning",
            "--civ",
            "Egyptians",
            "--look",
            "1",
            "--fog",
            "0",
            "--zoom",
            "1.5",
            "--at",
            "27,31",
            "--time",
            "0.7",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The new look's UI (`docs/look/ui.md`): the parchment resource
        // bar with the resources' own pictures, three villagers selected,
        // the build grid with each building's own picture and its key on a
        // key cap, a tooltip over HOUSE, one notice of each kind with the
        // food flashed, and the minimap in its well.
        name: "look-hud",
        args: &[
            "--seed",
            "3",
            "--look",
            "1",
            "--hud",
            "1",
            "--select",
            "6",
            "--notices",
            "1",
            "--hover-button",
            "HOUSE",
            "--width",
            "960",
            "--height",
            "540",
        ],
    },
    Scene {
        // The title screen in the new look's skin: the serif title, the
        // menu's stone buttons on a parchment panel over the diorama, the
        // cursor on NEW GAME.
        name: "look-title-screen",
        args: &[
            "--screen", "title", "--look", "1", "--ticks", "400", "--width", "960", "--height",
            "540", "--hover", "480,222",
        ],
    },
    Scene {
        // The setup screen in the new look's skin at a display scale of
        // 1.5, where the type and the frames are drawn at their own pixel
        // size rather than scaled: a Hardest opponent's bonus declared,
        // the preview in its well, the cursor on START.
        name: "look-setup-screen",
        args: &[
            "--screen",
            "setup",
            "--look",
            "1",
            "--seed",
            "1",
            "--difficulty",
            "standard,hardest",
            "--dpi",
            "1.5",
            "--width",
            "1280",
            "--height",
            "720",
            "--hover",
            "1110,536",
        ],
    },
];

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden-images")
}

/// Where failure artefacts go, so CI can upload them.
fn artefact_dir() -> PathBuf {
    std::env::var_os("MAPVIEW_ARTEFACT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("new-empire-golden-failures"))
}

fn updating() -> bool {
    std::env::var("UPDATE_GOLDEN").is_ok_and(|v| v == "1")
}

fn render(scene: &Scene, out: &Path) {
    let status = Command::new(env!("CARGO_BIN_EXE_mapview"))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(scene.args)
        .arg("--out")
        .arg(out)
        .output()
        .unwrap_or_else(|e| panic!("could not run mapview for `{}`: {e}", scene.name));
    assert!(
        status.status.success(),
        "mapview failed for `{}`:\n{}\n{}",
        scene.name,
        String::from_utf8_lossy(&status.stdout),
        String::from_utf8_lossy(&status.stderr),
    );
}

fn read_rgba(path: &Path) -> (u32, u32, Vec<u8>) {
    let img = image::open(path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()))
        .to_rgba8();
    (img.width(), img.height(), img.into_raw())
}

struct Difference {
    differing: usize,
    total: usize,
    worst_channel: u8,
    first_at: Option<(u32, u32)>,
}

fn compare(width: u32, got: &[u8], want: &[u8]) -> Difference {
    let mut d = Difference {
        differing: 0,
        total: got.len() / 4,
        worst_channel: 0,
        first_at: None,
    };
    for (i, (g, w)) in got
        .as_chunks::<4>()
        .0
        .iter()
        .zip(want.as_chunks::<4>().0)
        .enumerate()
    {
        let delta = g
            .iter()
            .zip(w)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        d.worst_channel = d.worst_channel.max(delta);
        if delta > CHANNEL_TOLERANCE {
            d.differing += 1;
            if d.first_at.is_none() {
                d.first_at = Some((i as u32 % width, i as u32 / width));
            }
        }
    }
    d
}

/// Writes what was rendered and an amplified difference, so a CI failure
/// comes with something a person can look at.
fn save_artefacts(name: &str, rendered: &Path, got: &[u8], want: &[u8], w: u32, h: u32) -> PathBuf {
    let dir = artefact_dir();
    std::fs::create_dir_all(&dir).expect("could not create the artefact directory");
    let _ = std::fs::copy(rendered, dir.join(format!("{name}.actual.png")));

    let mut diff = Vec::with_capacity(got.len());
    for (g, wp) in got.as_chunks::<4>().0.iter().zip(want.as_chunks::<4>().0) {
        let delta = g
            .iter()
            .zip(wp)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        // Amplified, so a one-value difference is visible rather than a
        // shade of black nobody notices.
        let v = delta.saturating_mul(32);
        diff.extend_from_slice(&[v, 0, 0, 255]);
    }
    let buf: image::RgbaImage = image::ImageBuffer::from_raw(w, h, diff).expect("diff buffer");
    let _ = buf.save(dir.join(format!("{name}.diff.png")));
    dir
}

#[test]
fn scenes_match_their_golden_images() {
    let tmp = std::env::temp_dir().join("new-empire-mapview-golden");
    std::fs::create_dir_all(&tmp).expect("scratch directory");
    let mut failures = Vec::new();

    for scene in SCENES {
        let rendered = tmp.join(format!("{}.png", scene.name));
        render(scene, &rendered);

        let golden = golden_dir().join(format!("{}.png", scene.name));
        if updating() || !golden.exists() {
            std::fs::create_dir_all(golden_dir()).expect("golden directory");
            std::fs::copy(&rendered, &golden).expect("could not write the golden");
            eprintln!("wrote golden {}", golden.display());
            continue;
        }

        let (gw, gh, got) = read_rgba(&rendered);
        let (ww, wh, want) = read_rgba(&golden);
        if (gw, gh) != (ww, wh) {
            failures.push(format!(
                "{}: golden is {ww}x{wh}, the render is {gw}x{gh}",
                scene.name
            ));
            continue;
        }

        let d = compare(gw, &got, &want);
        let fraction = d.differing as f64 / d.total as f64;
        if fraction > MAX_DIFFERING_FRACTION {
            let dir = save_artefacts(scene.name, &rendered, &got, &want, gw, gh);
            failures.push(format!(
                "{}: {} of {} pixels differ ({:.3}%, budget {:.3}%), worst channel \
                 delta {}, first at {:?}. Images in {}",
                scene.name,
                d.differing,
                d.total,
                fraction * 100.0,
                MAX_DIFFERING_FRACTION * 100.0,
                d.worst_channel,
                d.first_at,
                dir.display(),
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "the renderer no longer produces the committed images:\n  {}\n\n\
         If the change was intended, re-record with\n    \
         UPDATE_GOLDEN=1 cargo test -p mapview --test golden_images\n\
         and put the new images in the same commit so they are reviewed.",
        failures.join("\n  ")
    );
}

/// The renderer must be deterministic run to run, or a golden test is a coin
/// toss. Cheaper to assert than to discover from a flaky CI job.
#[test]
fn rendering_is_reproducible() {
    let tmp = std::env::temp_dir().join("new-empire-mapview-repro");
    std::fs::create_dir_all(&tmp).expect("scratch directory");
    let scene = &SCENES[1];
    let a = tmp.join("a.png");
    let b = tmp.join("b.png");
    render(scene, &a);
    render(scene, &b);
    assert_eq!(
        std::fs::read(&a).unwrap(),
        std::fs::read(&b).unwrap(),
        "two renders of `{}` differ byte for byte",
        scene.name
    );
}

/// The comparison must be able to fail. A golden test that passes against any
/// input is the most expensive kind of no test at all.
#[test]
fn the_comparison_rejects_a_different_image() {
    let a = vec![10u8, 20, 30, 255, 10, 20, 30, 255];
    let b = vec![10u8, 20, 30, 255, 200, 20, 30, 255];
    let d = compare(2, &a, &b);
    assert_eq!(d.differing, 1);
    assert_eq!(d.first_at, Some((1, 0)));
    assert_eq!(d.worst_channel, 190);

    // And must tolerate rasteriser noise inside the budget.
    let c = vec![10u8, 20, 30, 255, 11, 21, 31, 255];
    let d = compare(2, &a, &c);
    assert_eq!(d.differing, 0, "a one-value difference is not a regression");
}

/// A golden file with no scene behind it is dead weight nobody notices.
#[test]
fn every_golden_file_belongs_to_a_scene() {
    let dir = golden_dir();
    if !dir.exists() {
        return;
    }
    let names: Vec<&str> = SCENES.iter().map(|s| s.name).collect();
    for entry in std::fs::read_dir(&dir).expect("unreadable golden directory") {
        let path = entry.expect("unreadable entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("png") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        assert!(
            names.contains(&stem),
            "{} has no matching scene; delete it or restore the scene",
            path.display()
        );
    }
}
