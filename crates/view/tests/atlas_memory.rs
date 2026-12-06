//! What the sprite textures cost with the real art, for the memory budget
//! (`docs/look/colour-sets.md`, "In the atlas"). Not a check: a report,
//! run by hand (it reads every set under `assets`):
//!
//! ```sh
//! cargo test --release -p view --test atlas_memory -- --ignored --nocapture
//! ```

use std::time::Instant;

use sim::Civ;
use view::sheets;
use view::skin;
use view::sprites::{Architectures, Atlas, Loadout, SkinSpec, Tiers};

/// The default HUD size (125 %) on a 1x display, which the report bakes the
/// HUD's pictures for.
const DEFAULT_DEVICE_SCALE: f32 = 1.25;

/// The scale the report bakes for: [`DEFAULT_DEVICE_SCALE`], or
/// `ATLAS_SCALE` (a device scale, such as 2 for a 200 % HUD size).
fn device_scale() -> f32 {
    std::env::var("ATLAS_SCALE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_DEVICE_SCALE)
}

/// The most the HUD's pictures may take of the colour pages in a match of two
/// architectures, at any one scale (`docs/look/ui.md`, "Pictures: size").
const PICTURES_BOUND_MIB: f64 = 8.0;

/// What the skin's frames take of the colour pages, MiB: the pictures
/// (icons and portraits) and all of it (the type and the boxes too).
fn skin_share(atlas: &Atlas) -> (f64, f64) {
    let (mut all, mut pictures) = (0usize, 0usize);
    for f in atlas.frames() {
        if f.page & view::sprites::COLOUR_PAGE == 0 || f.kind < skin::FONT_ID {
            continue;
        }
        let bytes = f.w as usize * f.h as usize * 5;
        all += bytes;
        if skin::is_picture(f.kind) {
            pictures += bytes;
        }
    }
    (mib(all), mib(pictures))
}

fn mib(bytes: usize) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// The loadout and the architectures of the local player's buttons for a
/// match of `civs`, the first of whom plays; the editor (`None` and
/// `editor`) has everything.
fn loadout_of(civs: Option<&[Civ]>, editor: bool) -> (Loadout, Architectures) {
    if editor {
        return (Loadout::ALL, Architectures::ALL);
    }
    let Some(c) = civs else {
        return (Loadout::FIRST, Architectures::FIRST);
    };
    let sides: Vec<Option<Civ>> = c.iter().map(|&c| Some(c)).collect();
    (
        Loadout::of_civs(&sides),
        Architectures::of_sides(&sides[..1]),
    )
}

/// The loadout and the buttons' architectures for a match of `sides`, each
/// a civilisation in an age (by `sim::Age::index`), the first of whom plays:
/// only the tiers of their ages (`docs/look/buildings.md`, "Only the tiers
/// in use").
fn tiered(sides: &[(Civ, u8)]) -> (Loadout, Architectures) {
    let civs: Vec<Option<Civ>> = sides.iter().map(|&(c, _)| Some(c)).collect();
    let ages: Vec<(Option<Civ>, u8)> = sides.iter().map(|&(c, a)| (Some(c), a)).collect();
    (
        Loadout::of_civs(&civs).with_tiers(Tiers::of_sides(&ages)),
        Architectures::of_sides(&civs[..1]),
    )
}

fn report(label: &str, new_art: bool, civs: Option<&[Civ]>, editor: bool) {
    report_for(label, new_art, loadout_of(civs, editor));
}

fn report_for(label: &str, new_art: bool, (archs, buttons): (Loadout, Architectures)) {
    let sprites = sheets::default_dir();
    let look = new_art.then(sheets::look_dir).flatten();
    let spec = SkinSpec::at_scale(device_scale(), buttons);
    // The median of three loads' times.
    let mut runs = Vec::new();
    let mut atlas = None;
    for _ in 0..3 {
        let started = Instant::now();
        let (sheets, errors) =
            sheets::load_art_for(sprites.as_deref(), look.as_deref(), new_art, archs);
        assert!(errors.is_empty(), "{errors:?}");
        let decoded = started.elapsed();
        let built = Atlas::with_sheets_spec(
            &sheets,
            view::sprites::ATLAS_PAGE_HEIGHT,
            new_art.then_some(spec),
        );
        runs.push((decoded, started.elapsed() - decoded));
        atlas = Some(built);
    }
    let mut atlas = atlas.unwrap();
    runs.sort_by_key(|r| r.0 + r.1);
    let (decoded, packed) = runs[1];
    let indexed = atlas.indices.len();
    let colour = atlas.colour.len() + atlas.mask.len();
    let used: usize = atlas
        .frames()
        .iter()
        .filter(|f| f.page & view::sprites::COLOUR_PAGE != 0)
        .map(|f| f.w as usize * f.h as usize * 5)
        .sum();
    let (skin_all, pictures) = skin_share(&atlas);
    println!(
        "| {label:<26} | {}x{}x{} {:>6.1} | {}x{}x{} {:>6.1} (frames {:>5.1}) | {:>6.1} | {:>5.1} | {:>5.1} | {:>4} ms | {:>4} ms |",
        atlas.width,
        atlas.height,
        atlas.pages,
        mib(indexed),
        atlas.colour_width,
        atlas.colour_height,
        atlas.colour_pages,
        mib(colour),
        mib(used),
        mib(indexed + colour),
        skin_all,
        pictures,
        decoded.as_millis(),
        packed.as_millis(),
    );
    // What the game's thread pays when an atlas built in the background is
    // swapped in, beside its upload: the scenery made again (its sprites
    // point into the pages), on the largest map, and the old atlas freed
    // (which the game does on another thread).
    if new_art && std::env::var_os("ATLAS_SWAP").is_some() {
        let sim = sim::Simulation::new(
            1,
            sim::SimConfig {
                map: sim::MapSpec {
                    kind: sim::MapKind::Continental,
                    size: 240,
                    players: 2,
                },
                ..sim::SimConfig::default()
            },
        );
        let started = Instant::now();
        let scenery = view::scenery::Scenery::new(sim.map(), sim.seed(), &atlas);
        let made = started.elapsed();
        let copy = Atlas::with_sheets_spec(&[], view::sprites::ATLAS_PAGE_HEIGHT, None);
        let old = std::mem::replace(&mut atlas, copy);
        let started = Instant::now();
        drop(old);
        println!(
            "    swap: scenery on 240x240 ({} pieces) {:.1} ms; freeing the old atlas {:.1} ms",
            scenery.len(),
            made.as_secs_f64() * 1000.0,
            started.elapsed().as_secs_f64() * 1000.0
        );
        return;
    }
    // The cost of the UI scale changing: the pictures baked again for 2x.
    if new_art {
        let again = SkinSpec::at_scale(2.0 * device_scale(), buttons);
        let started = Instant::now();
        let how = atlas.rebake_pictures(again, view::sprites::ATLAS_PAGE_HEIGHT);
        println!(
            "    rebaked for {:?}: {how:?} in {} ms, pictures {:.1} MiB",
            again.pictures,
            started.elapsed().as_millis(),
            skin_share(&atlas).1
        );
    }
    if std::env::var_os("ATLAS_BREAKDOWN").is_some() {
        // Where the colour frames' area goes: units by animation, the rest.
        let mut by: std::collections::BTreeMap<String, usize> = Default::default();
        for f in atlas.frames() {
            if f.page & view::sprites::COLOUR_PAGE == 0 {
                continue;
            }
            let unit = sim::kinds::all().iter().any(|k| k.mobile && k.id == f.kind);
            let key = if unit {
                format!("unit {:?}", f.anim)
            } else {
                "other".into()
            };
            *by.entry(key).or_default() += f.w as usize * f.h as usize * 5;
        }
        let masked: usize = atlas
            .frames()
            .iter()
            .filter(|f| f.page & view::sprites::COLOUR_PAGE != 0)
            .filter(|f| {
                (0..f.h as u32).any(|y| {
                    (0..f.w as u32)
                        .any(|x| atlas.mask_at(f.page, f.x as u32 + x, f.y as u32 + y) != 0)
                })
            })
            .map(|f| f.w as usize * f.h as usize * 5)
            .sum();
        println!("    frames with any mask    {:>6.1} MiB", mib(masked));
        // The HUD's pictures by what they are.
        let mut pics: std::collections::BTreeMap<String, usize> = Default::default();
        for f in atlas.frames() {
            if f.page & view::sprites::COLOUR_PAGE == 0 || !skin::is_picture(f.kind) {
                continue;
            }
            let what = if f.kind < skin::PORTRAIT_ID {
                "resource icons"
            } else if f.facing >> 2 != 0 {
                "construction stages' portraits"
            } else {
                ["queue", "big button", "panel portrait", "small/chip"][(f.index & 3) as usize]
            };
            *pics.entry(what.into()).or_default() += f.w as usize * f.h as usize * 5;
        }
        for (k, v) in pics {
            println!("    pictures: {k:<30} {:>6.2} MiB", mib(v));
        }
        for (k, v) in by {
            println!("    {k:<24} {:>6.1} MiB", mib(v));
        }
    }
}

#[test]
#[ignore = "a report on the real art; run by hand"]
fn atlas_memory_report() {
    println!(
        "| load | indexed pages MiB | colour pages MiB | total MiB | skin MiB | pictures MiB | decode | pack |"
    );
    report("new art off", false, None, false);
    report("title / diorama", true, None, false);
    report("Greeks only", true, Some(&[Civ::Greeks]), false);
    report(
        "Greeks v Egyptians",
        true,
        Some(&[Civ::Greeks, Civ::Egyptians]),
        false,
    );
    report(
        "Egyptians v Shang",
        true,
        Some(&[Civ::Egyptians, Civ::Shang]),
        false,
    );
    report(
        "four architectures",
        true,
        Some(&[Civ::Greeks, Civ::Egyptians, Civ::Assyrians, Civ::Shang]),
        false,
    );
    report("all four (editor)", true, None, true);
    // Only the tiers in use: a match's atlas in the common states.
    let (g, e) = (Civ::Greeks, Civ::Egyptians);
    report_for("G v E, Stone (early)", true, tiered(&[(g, 0), (e, 0)]));
    report_for("G v E, G Bronze, E Tool", true, tiered(&[(g, 2), (e, 1)]));
    report_for(
        "  .. G early still kept",
        true,
        tiered(&[(g, 2), (g, 0), (e, 1)]),
    );
    report_for(
        "  .. both G tiers + E late",
        true,
        tiered(&[(g, 2), (g, 0), (e, 1), (e, 2)]),
    );
    report_for("G v E, both Bronze", true, tiered(&[(g, 2), (e, 2)]));
    report_for(
        "  .. E early remembered",
        true,
        tiered(&[(g, 2), (e, 2), (e, 0)]),
    );
    report_for("Greeks only, Stone", true, tiered(&[(g, 0), (g, 0)]));
    report_for("Greeks only, Bronze", true, tiered(&[(g, 2), (g, 2)]));
    let four = [g, e, Civ::Assyrians, Civ::Shang];
    let at = |age: u8| four.iter().map(|&c| (c, age)).collect::<Vec<_>>();
    report_for("four archs, Stone", true, tiered(&at(0)));
    report_for("four archs, Bronze", true, tiered(&at(2)));
}

/// The HUD's pictures at the default scale take a few MiB of the colour
/// pages in a match of two architectures, not the tens they did when they
/// were baked at every scale and for every look (`docs/look/ui.md`,
/// "Pictures: size"), and bring the same for the title and the editor in
/// proportion. Needs the real art; passes without it, having nothing to
/// measure.
#[test]
fn the_huds_pictures_stay_small() {
    let (Some(sprites), Some(look)) = (sheets::default_dir(), sheets::look_dir()) else {
        return;
    };
    let civs = [Some(Civ::Greeks), Some(Civ::Egyptians)];
    let loadout = Loadout::of_civs(&civs);
    let (sheets, errors) = sheets::load_art_for(Some(&sprites), Some(&look), true, loadout);
    assert!(errors.is_empty(), "{errors:?}");
    let spec = SkinSpec::at_scale(DEFAULT_DEVICE_SCALE, Architectures::of_sides(&civs[1..]));
    let atlas = Atlas::with_sheets_spec(&sheets, view::sprites::ATLAS_PAGE_HEIGHT, Some(spec));
    let (_, pictures) = skin_share(&atlas);
    assert!(
        pictures <= PICTURES_BOUND_MIB,
        "the pictures take {pictures:.1} MiB of colour page"
    );
}
