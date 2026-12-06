//! ```text
//! mapview [--seed N] [--size N] [--players N] [--ticks N] [--stockpile N]
//!         [--zoom 0.5|1|1.5|2] [--width W] [--height H]
//!         [--at X,Y | --start P] [--out frame.png] [--minimap mini.png] [--atlas atlas.png]
//!         [--scenario gather|build|stages|ages|army|battle|phalanx|siege|walls|scout|town|burning]
//!         [--civ NAME] [--enemy-civ NAME] [--age stone|tool|bronze|iron] [--select N] [--select-tc 1] [--select-kind NAME] [--hud 1] [--symbols off|selected|always]
//!         [--ghost house|store|<kind>] [--sweep MS] [--hover X,Y] [--assets DIR]
//!         [--replay FILE] (render at --ticks, or at the end if omitted)
//!         [--dpi N] [--ui-scale N] [--controls 1] [--fog 0] [--look 1] [--time SECS] [--atmo 0]
//!         [--screen title|setup|load|settings|pause|results|editor] [--notices 1]
//!         [--difficulty easy,standard,hard,hardest]
//! mapview --keys KEYS.md
//! ```
//!
//! Generates a map, runs it for `--ticks`, and writes a frame rendered by the
//! same code path the game uses, minus the GPU. The frame is player 0's:
//! their fog applies (`GD-FOG-01`) unless `--fog 0` shows the whole map.
//! `--screen` renders one of the shell's screens instead, as the game
//! shows it: the setup screen for `--seed`, `--size` and one opponent per
//! `--difficulty` entry. `--keys` writes the controls overlay's two
//! columns, as the default settings have them, as Markdown for the
//! playtest release notes (`packaging/macos/KEYS.md`, checked by
//! `scripts/check-generated.sh`). `--look 1` draws with the new art on:
//! the colour sets under `assets/look` (beside `--assets`, if given)
//! replace the indexed sets of their names (`docs/look/colour-sets.md`),
//! the ground is painted from its textures under `look/terrain` and
//! the UI wears the new look's skin (`docs/look/ui.md`), and
//! scattered with scenery (`docs/look/ground.md`); `--time` is the
//! ground's clock in seconds (the water's drift and the foam's breath),
//! 0 by default, which the cloud shadows drift by too; `--atmo 0` draws
//! the new art without its atmosphere (`docs/look/atmosphere.md`): the
//! haze, the cloud shadows and the grade. `--civ` gives player 0 a civilisation by the sim's name
//! (`Greeks`, `Egyptians`, `Shang`, ...) and `--enemy-civ` player 1, in a
//! plain start and in every `--scenario`; with either, `--look 1` loads
//! only the buildings of their architectures, as a match in the game does
//! (`docs/look/buildings.md`, "Memory"). `--scenario town` lays out one of
//! every building, finished, for player 0 on a drawn map with a shore:
//! `--look 1 --fog 0 --zoom 1 --width 1600 --height 900` shows it whole.
//! `--age` sets the town's age (the Iron Age by default) and leaves out
//! what that age cannot build yet, so `--age stone` is a Stone Age town in
//! the buildings' early looks (`docs/look/buildings.md`, "Which look").
//! `--scenario burning` is the town with some of its buildings hurt, by
//! axemen of player 1's set on them and taken away again, so the new art's
//! fires show (`docs/look/buildings.md`, "Smoke, flags and fire"); `--time`
//! moves the smoke and the flames too. `--scenario phalanx` sends two ranks
//! of hoplites, ours and theirs, into each other while our villagers
//! gather, for the new art's units (`docs/look/units.md`):
//! `--seed 3 --look 1 --fog 0 --at 90,33 --ticks 200`.

use sim::kinds;
use std::process::ExitCode;
use view::camera::ZOOM_LEVELS;
use view::minimap::{Minimap, MinimapRect};
use view::shell::{self, Difficulty, MapSize, ShellInput};
use view::{
    raster, Atlas, Camera, FogLights, Ghost, Hud, HudInput, Scene, SceneOptions, Settings, Setup,
    Sweep,
};

struct Args {
    seed: u64,
    /// The map type (`--map coastal`).
    map: sim::MapKind,
    size: u16,
    players: u8,
    ticks: u64,
    replay: Option<String>,
    ticks_set: bool,
    zoom: usize,
    width: u32,
    height: u32,
    at: Option<(f32, f32)>,
    start: Option<usize>,
    out: String,
    minimap: Option<String>,
    atlas: Option<String>,
    scenario: Option<String>,
    /// A campaign scenario file to play instead of a generated match.
    campaign: Option<String>,
    select: usize,
    hud: bool,
    /// Where the players' symbols show (`GD-A11Y-03`).
    symbols: view::symbols::PlayerSymbols,
    ghost: Option<String>,
    assets: Option<std::path::PathBuf>,
    /// Draw with the new art's colour sets (`Settings::new_art`).
    look: bool,
    /// The ground's clock, seconds (`--time`).
    time: f32,
    /// With the new art, its atmosphere (`--atmo`, on by default:
    /// `Settings::atmosphere`).
    atmo: bool,
    stockpile: Option<i32>,
    select_tc: bool,
    select_kind: Option<String>,
    sweep: Option<u32>,
    hover: Option<(f32, f32)>,
    /// Hover the middle of the button with this label, for a tooltip.
    hover_button: Option<String>,
    /// Show the first-time hint the moment would bring up.
    hint: bool,
    /// Put a sample of every kind of notice on the stack, and flash the
    /// food as a refused click does (`--notices 1`).
    notices: bool,
    /// Show the performance readout with fixed sample numbers.
    perf: bool,
    /// Ring what the side's technologies opened, as if each had just
    /// finished (`docs/03` §6.3).
    fresh: bool,
    dpi: f32,
    ui_scale: f32,
    controls: bool,
    fog: bool,
    screen: Option<String>,
    difficulty: Option<String>,
    /// Write the controls as Markdown here, and nothing else.
    keys: Option<String>,
    /// Player 0's civilisation (`--civ`).
    civ: Option<sim::Civ>,
    /// Player 1's (`--enemy-civ`).
    enemy_civ: Option<sim::Civ>,
    /// The town's age (`--age`, `--scenario town`): the Iron Age if none.
    age: Option<sim::Age>,
}

/// An age by its first word (`stone`, `tool`, `bronze`, `iron`), any case.
fn age_named(name: &str) -> Result<sim::Age, String> {
    (0..4)
        .map(sim::Age::from_index)
        .find(|age| {
            age.name()
                .split(' ')
                .next()
                .is_some_and(|w| w.eq_ignore_ascii_case(name))
        })
        .ok_or_else(|| format!("--age: stone, tool, bronze or iron, not {name}"))
}

/// A civilisation by its name in `sim::civs`, any case.
fn civ_named(flag: &str, name: &str) -> Result<sim::Civ, String> {
    sim::Civ::ALL
        .into_iter()
        .find(|c| c.name().eq_ignore_ascii_case(name))
        .ok_or_else(|| {
            let names: Vec<&str> = sim::Civ::ALL.iter().map(|c| c.name()).collect();
            format!(
                "{flag}: no civilisation called {name}; one of {}",
                names.join(", ")
            )
        })
}

impl Args {
    /// Each player's civilisation as `--civ` and `--enemy-civ` give them:
    /// none without either; player 0 a Greek if only the enemy's is given.
    fn civs(&self) -> Vec<sim::Civ> {
        match (self.civ, self.enemy_civ) {
            (None, None) => Vec::new(),
            (Some(c), None) => vec![c],
            (c, Some(e)) => vec![c.unwrap_or(sim::Civ::Greeks), e],
        }
    }
}

fn parse() -> Result<Args, String> {
    let mut a = Args {
        seed: 1,
        size: 128,
        players: 2,
        ticks: 0,
        replay: None,
        ticks_set: false,
        zoom: view::camera::DEFAULT_ZOOM_INDEX,
        width: 1280,
        height: 720,
        at: None,
        start: Some(0),
        out: "frame.png".into(),
        minimap: None,
        atlas: None,
        scenario: None,
        campaign: None,
        select: 0,
        hud: false,
        symbols: view::symbols::PlayerSymbols::Selected,
        ghost: None,
        assets: None,
        look: false,
        time: 0.0,
        atmo: true,
        stockpile: None,
        select_tc: false,
        select_kind: None,
        sweep: None,
        hover: None,
        hover_button: None,
        hint: false,
        notices: false,
        perf: false,
        fresh: false,
        dpi: 1.0,
        ui_scale: 1.0,
        controls: false,
        fog: true,
        screen: None,
        difficulty: None,
        keys: None,
        map: sim::MapKind::Inland,
        civ: None,
        enemy_civ: None,
        age: None,
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let key = &args[i];
        let val = args
            .get(i + 1)
            .ok_or_else(|| format!("{key} needs a value"))?;
        let num = |v: &str| v.parse::<f32>().map_err(|e| format!("{key}: {e}"));
        match key.as_str() {
            "--seed" => a.seed = val.parse().map_err(|e| format!("{key}: {e}"))?,
            "--map" => {
                a.map = sim::MapKind::PLAYABLE
                    .into_iter()
                    .find(|k| k.name().eq_ignore_ascii_case(val))
                    .ok_or_else(|| format!("--map: no map called {val}"))?
            }
            "--size" => a.size = val.parse().map_err(|e| format!("{key}: {e}"))?,
            "--players" => a.players = val.parse().map_err(|e| format!("{key}: {e}"))?,
            "--ticks" => {
                a.ticks = val.parse().map_err(|e| format!("{key}: {e}"))?;
                a.ticks_set = true;
            }
            "--replay" => a.replay = Some(val.clone()),
            "--zoom" => {
                let z = num(val)?;
                a.zoom = ZOOM_LEVELS
                    .iter()
                    .position(|&l| (l - z).abs() < 1e-3)
                    .ok_or(format!("--zoom must be one of {ZOOM_LEVELS:?}"))?;
            }
            "--width" => a.width = val.parse().map_err(|e| format!("{key}: {e}"))?,
            "--height" => a.height = val.parse().map_err(|e| format!("{key}: {e}"))?,
            "--at" => {
                let (x, y) = val.split_once(',').ok_or("--at wants X,Y")?;
                a.at = Some((num(x)?, num(y)?));
                a.start = None;
            }
            "--start" => a.start = Some(val.parse().map_err(|e| format!("{key}: {e}"))?),
            "--out" => a.out = val.clone(),
            "--minimap" => a.minimap = Some(val.clone()),
            "--atlas" => a.atlas = Some(val.clone()),
            "--scenario" => a.scenario = Some(val.clone()),
            "--campaign" => a.campaign = Some(val.clone()),
            "--select" => a.select = val.parse().map_err(|e| format!("{key}: {e}"))?,
            "--hud" => a.hud = val == "1" || val == "true",
            "--symbols" => {
                a.symbols = view::symbols::PlayerSymbols::ALL
                    .into_iter()
                    .find(|p| p.label().eq_ignore_ascii_case(val))
                    .ok_or_else(|| format!("{key}: off, selected or always"))?
            }
            "--ghost" => a.ghost = Some(val.clone()),
            "--assets" => a.assets = Some(std::path::PathBuf::from(val)),
            "--look" => a.look = val == "1" || val == "true",
            "--time" => a.time = num(val)?,
            "--atmo" => a.atmo = val == "1" || val == "true",
            "--stockpile" => a.stockpile = Some(val.parse().map_err(|e| format!("{key}: {e}"))?),
            "--select-tc" => a.select_tc = val == "1" || val == "true",
            "--select-kind" => a.select_kind = Some(val.clone()),
            "--sweep" => a.sweep = Some(val.parse().map_err(|e| format!("{key}: {e}"))?),
            "--hover-button" => a.hover_button = Some(val.clone()),
            "--notices" => a.notices = val == "1" || val == "true",
            "--hint" => a.hint = val == "1" || val == "true",
            "--perf" => a.perf = val == "1" || val == "true",
            "--fresh" => a.fresh = val == "1" || val == "true",
            "--keys" => a.keys = Some(val.clone()),
            "--hover" => {
                let (x, y) = val.split_once(',').ok_or("--hover wants X,Y")?;
                a.hover = Some((num(x)?, num(y)?));
            }
            // A Retina window: `--width`/`--height` stay device pixels, and
            // the world and HUD draw at this many device pixels per pixel.
            "--dpi" => a.dpi = num(val)?,
            "--ui-scale" => a.ui_scale = num(val)?,
            "--controls" => a.controls = val == "1" || val == "true",
            "--fog" => a.fog = val == "1" || val == "true",
            "--screen" => a.screen = Some(val.clone()),
            "--difficulty" => a.difficulty = Some(val.clone()),
            "--civ" => a.civ = Some(civ_named(key, val)?),
            "--enemy-civ" => a.enemy_civ = Some(civ_named(key, val)?),
            "--age" => a.age = Some(age_named(val)?),
            _ => return Err(format!("unknown flag {key}")),
        }
        i += 2;
    }
    Ok(a)
}

/// The rendered sets to draw with: `--assets` (or the checkout's
/// `assets/sprites`), and with `--look 1` the colour sets in `look` beside
/// it, as the game loads them with the new art on: of the architectures
/// `archs` only.
fn load_sheets(
    a: &Args,
    archs: view::sprites::Architectures,
) -> (Vec<view::sheets::Sheet>, Vec<String>) {
    let sprites = a.assets.clone().or_else(view::sheets::default_dir);
    view::sheets::load_art_for(sprites.as_deref(), look_dir(a).as_deref(), a.look, archs)
}

/// The atlas from `sheets`, with the new look's UI skin when `look`
/// (`docs/look/ui.md`), as the game builds it with the new art on: its
/// pictures baked for the scale `--dpi` and `--ui-scale` draw at, as the
/// game bakes them for its window's.
fn skinned(a: &Args, sheets: &[view::sheets::Sheet]) -> Atlas {
    let spec =
        view::sprites::SkinSpec::at_scale(a.dpi * a.ui_scale, view::sprites::Architectures::ALL);
    Atlas::with_sheets_spec(
        sheets,
        view::sprites::ATLAS_PAGE_HEIGHT,
        a.look.then_some(spec),
    )
}

/// The new art's directory: `look` beside `--assets`, or the checkout's.
fn look_dir(a: &Args) -> Option<std::path::PathBuf> {
    match &a.assets {
        Some(d) => d.parent().map(|p| p.join("look")),
        None => view::sheets::look_dir(),
    }
}

/// The ground's textures with `--look 1`, if they load (`docs/look/ground.md`).
fn ground_art(a: &Args) -> Option<view::ground::GroundArt> {
    a.look
        .then(|| view::ground::GroundArt::find(look_dir(a).as_deref()))
        .flatten()
}

/// Draws a map's ground: from the textures if there are any, else the
/// flat colours and their grain as before; with the textures and `atmo`,
/// in the atmosphere (`docs/look/atmosphere.md`), its backdrop first.
#[allow(clippy::too_many_arguments)]
fn draw_ground(
    img: &mut raster::Image,
    cam: &Camera,
    map: &sim::TileMap,
    lights: Option<&FogLights>,
    art: Option<&view::ground::GroundArt>,
    detail: &view::detail::Detail,
    time: f32,
    atmo: bool,
) {
    match art {
        Some(art) => {
            let chunks = view::terrain::build_all_textured(map);
            let types = view::ground::TypeMap::from_map(map);
            let ground = view::ground::Ground { art, types: &types };
            if atmo {
                let relief = view::terrain::Relief::from_map(map);
                raster::draw_ground_in_atmosphere(
                    img,
                    cam,
                    &chunks,
                    lights,
                    ground,
                    Some(&relief),
                    time,
                );
            } else {
                raster::draw_ground_with(img, cam, &chunks, lights, ground, time, false);
            }
        }
        None => {
            let chunks = view::terrain::build_all(map);
            raster::draw_terrain(img, cam, &chunks, lights, detail);
        }
    }
}

/// The atmosphere the world's sprites are drawn in: with the ground's
/// textures and `--atmo` on.
fn atmosphere<'a>(
    a: &Args,
    art: Option<&'a view::ground::GroundArt>,
    fog: Option<&'a FogLights>,
) -> Option<raster::Atmosphere<'a>> {
    art.filter(|_| a.atmo).map(|art| raster::Atmosphere {
        noise: &art.noise,
        time: a.time,
        fog,
    })
}

fn save(path: &str, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    image::save_buffer(path, rgba, width, height, image::ColorType::Rgba8)
        .map_err(|e| format!("{path}: {e}"))
}

/// Renders a shell screen (`--screen`) as the game shows it, with no
/// match behind it: the title, or the setup screen with its preview.
fn render_screen(a: &Args, name: &str) -> Result<(), String> {
    // The title, the campaigns and a briefing stand over the diorama (`view::diorama`),
    // drawn with the rendered sets as the game draws it; `--ticks` plays
    // it on that far.
    // With `--look 1` the setup, load and settings screens stand over it too,
    // dimmed, as the game has them.
    let behind = matches!(name, "title" | "campaigns" | "briefing")
        || (a.look && matches!(name, "setup" | "load" | "settings" | "settings-letters"));
    let sheet_dir = a.assets.clone().or_else(view::sheets::default_dir);
    let atlas = if behind {
        let (sheets, _) = load_sheets(a, view::sprites::Architectures::ALL);
        skinned(a, &sheets)
    } else {
        skinned(a, &[])
    };
    let input = ShellInput {
        viewport: (a.width as f32, a.height as f32),
        ui_scale: a.dpi * a.ui_scale,
        hover: a.hover,
        world_behind: behind,
    };
    let (screen, preview) = match name {
        "title" => (shell::title(&atlas, &input), None),
        "load" => {
            // Two saves as the app would list them, for the golden image.
            let rows = [
                shell::LoadRow {
                    title: "SEED 42 AT 18:30".into(),
                    detail: "2026-09-19 19:05 UTC - 3 PLAYERS".into(),
                },
                shell::LoadRow {
                    title: "SEED 1 AT 2:15".into(),
                    detail: "2026-09-18 22:40 UTC - 2 PLAYERS".into(),
                },
            ];
            (shell::load_screen(&atlas, &input, &rows, None, false), None)
        }
        "setup" => {
            let mut setup = Setup::new(a.seed);
            setup.size = MapSize::from_tiles(a.size)
                .ok_or_else(|| format!("--size {}: not a size the setup screen offers", a.size))?;
            if let Some(list) = &a.difficulty {
                setup.opponents = list
                    .split(',')
                    .map(|n| {
                        Difficulty::from_name(n)
                            .ok_or_else(|| format!("--difficulty: no level called {n}"))
                    })
                    .collect::<Result<_, _>>()?;
            }
            let error = setup.validate().err().map(|e| e.to_string());
            let sim = sim::Simulation::new(setup.seed, setup.config());
            (
                shell::setup(&atlas, &input, &setup, error.as_deref()),
                Some(Minimap::render(&sim)),
            )
        }
        "settings" => (
            shell::settings_screen(
                &atlas,
                &input,
                // With `--look 1`, as the new art's settings have it.
                &Settings {
                    new_art: a.look,
                    ..Settings::default()
                },
                shell::SettingsPage::Keys,
                None,
                None,
            ),
            None,
        ),
        "settings-letters" => (
            shell::settings_screen(
                &atlas,
                &input,
                &Settings::default(),
                shell::SettingsPage::Letters,
                None,
                None,
            ),
            None,
        ),
        "campaigns" => {
            let scenario = |title: &str, won, open| shell::ScenarioEntry {
                title: title.into(),
                won,
                open,
            };
            let entries = [
                shell::CampaignEntry {
                    title: "The Gift of the River".into(),
                    about: "Learn to build, grow and fight along the Nile.".into(),
                    scenarios: vec![
                        scenario("Hunters on the Bank", true, true),
                        scenario("The Granary", false, true),
                        scenario("Bronze", false, false),
                    ],
                },
                shell::CampaignEntry {
                    title: "Sargon of Akkad".into(),
                    about: "From cupbearer to king of the four quarters.".into(),
                    scenarios: vec![scenario("The Cupbearer", false, true)],
                },
            ];
            (
                shell::campaigns_screen(&atlas, &input, &entries, None),
                None,
            )
        }
        "briefing" => {
            let b = shell::Briefing {
                campaign: "The Gift of the River".into(),
                title: "The Granary".into(),
                paragraphs: vec![
                    "The river has flooded and gone back. The fields are black and wet, and the people are hungry.".into(),
                    "Build a granary near the fields and farms around it. A full store will carry us through the dry months.".into(),
                ],
                objectives: vec![
                    "Build a Granary".into(),
                    "Have six farms".into(),
                    "Gather 400 food".into(),
                ],
            };
            (shell::briefing_screen(&atlas, &input, &b), None)
        }
        "pause" => (
            shell::pause_menu(&atlas, &input, false, None, Some("SAVED"), false, false),
            None,
        ),
        "results" => {
            let side = |player: u8, name: &str, score: u64, standing: bool| shell::Side {
                player,
                name: name.into(),
                score,
                standing,
            };
            let r = shell::Results {
                heading: "VICTORY".into(),
                why: "EVERY OTHER SIDE IS OUT".into(),
                sides: vec![side(0, "YOU", 1460, true), side(1, "HARD", 820, false)],
                scenario: None,
            };
            (shell::results(&atlas, &input, &r), None)
        }
        "editor" => {
            use view::editor::{Chip, EditorAction, Item, Panel, Tool};
            let panel = Panel {
                tool: Tool::Triggers,
                file: "nile.ron".into(),
                dirty: true,
                status: "2 problems: trigger 1: no objective \"x\"".into(),
                palette: vec![vec![
                    Item {
                        label: "ADD A TRIGGER".into(),
                        action: EditorAction::Chip(0, 0),
                        active: true,
                    },
                    Item {
                        label: "REMOVE".into(),
                        action: EditorAction::Chip(0, 1),
                        active: false,
                    },
                ]],
                rows: (0..12)
                    .map(|r| {
                        vec![
                            Chip::words(format!("WHEN {r}")),
                            Chip {
                                label: "HAS SIDE 2 CLUBMAN AT LEAST 5".into(),
                                action: Some(EditorAction::Chip(r, 1)),
                                active: r == 1,
                            },
                            Chip {
                                label: "X".into(),
                                action: Some(EditorAction::Chip(r, 2)),
                                active: false,
                            },
                        ]
                    })
                    .collect(),
                top: 0,
                typing: Some(("the title".into(), "The Granary".into())),
                prompt: None,
                confirm_exit: false,
            };
            (view::editor::editor_screen(&atlas, &input, &panel), None)
        }
        other => {
            return Err(format!(
                "--screen {other}: title, setup, load, settings, campaigns, briefing, pause, \
                 results or editor"
            ))
        }
    };
    let mut img = raster::Image::new(a.width, a.height, [12, 10, 14, 255]);
    let palette = view::palette::texture();
    if behind {
        let mut d = view::diorama::Diorama::new()?;
        for _ in 0..a.ticks {
            d.tick();
        }
        let cam = d.camera((a.width as f32, a.height as f32), a.dpi);
        let detail = sheet_dir
            .as_ref()
            .and_then(|d| d.parent())
            .map(|assets| assets.join("terrain").join("detail.png"))
            .filter(|p| p.exists())
            .and_then(|p| view::detail::Detail::load(&p).ok())
            .unwrap_or_else(view::detail::Detail::flat);
        let art = ground_art(a);
        let time = a.time;
        draw_ground(
            &mut img,
            &cam,
            d.sim().map(),
            None,
            art.as_ref(),
            &detail,
            time,
            a.atmo,
        );
        let mut scene = d.scene(&atlas, a.time);
        view::scenery::Scenery::new(d.sim().map(), d.sim().seed(), &atlas).decorate(
            &mut scene,
            d.sim(),
            None,
            Some(&cam),
        );
        let atmo = atmosphere(a, art.as_ref(), None);
        raster::draw_sprites_with(&mut img, &cam, &atlas, &palette, &scene.sprites, atmo);
    }
    let cam = Camera::new(1, 1, (a.width as f32, a.height as f32));
    raster::draw_sprites(&mut img, &cam, &atlas, &palette, &screen.sprites);
    if let (Some(m), Some(rect)) = (preview, screen.preview) {
        raster::draw_minimap(&mut img, &m, rect);
    }
    save(&a.out, img.width, img.height, &img.to_bytes())?;
    println!(
        "wrote {} ({}x{}, the {name} screen, {} buttons)",
        a.out,
        a.width,
        a.height,
        screen.buttons.len()
    );
    Ok(())
}

fn run() -> Result<(), String> {
    let a = parse()?;
    if let Some(path) = &a.keys {
        let text = keys_markdown(&view::Settings::default());
        return std::fs::write(path, text).map_err(|e| format!("{path}: {e}"));
    }
    if let Some(name) = &a.screen {
        return render_screen(&a, name);
    }
    let config = sim::SimConfig {
        map: sim::MapSpec {
            kind: a.map,
            size: a.size,
            players: a.players,
        },
        starting_stockpile: a.stockpile.map_or(sim::DEFAULT_STOCKPILE, |n| [n; 4]),
        civs: a.civs(),
        ..sim::SimConfig::default()
    };
    // This is the front door a setup screen would use, so it runs the
    // setup screen's check.
    config.validate().map_err(|e| format!("match setup: {e}"))?;
    let mut feedback = view::feedback::CombatFeedback::default();
    // The narrator's last line, in a campaign scenario.
    let mut narration: Option<String> = None;
    let (sim, seed) = if let Some(path) = &a.replay {
        if a.scenario.is_some() {
            return Err("--replay and --scenario are mutually exclusive".into());
        }
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let mut replay: sim::Replay = ron::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        replay.validate().map_err(|e| format!("{path}: {e}"))?;
        replay
            .config
            .validate()
            .map_err(|e| format!("{path}: {e}"))?;
        if a.ticks_set {
            if a.ticks > replay.ticks {
                return Err("--ticks exceeds the replay's end".into());
            }
            replay.ticks = a.ticks;
            replay.commands.retain(|(tick, _)| *tick <= a.ticks);
        }
        let seed = replay.seed;
        (feedback.replay(&replay).map_err(|e| e.to_string())?, seed)
    } else if let Some(path) = &a.campaign {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let sc: sim::Scenario = ron::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        let problems = sc.problems();
        if !problems.is_empty() {
            return Err(format!("{path}: {}", problems.join("; ")));
        }
        let seed = sc.match_seed();
        let mut sim = sim::Simulation::new(seed, sc.config());
        for _ in 0..a.ticks {
            sim.step();
            feedback.observe(&sim);
            for e in sim.events() {
                if let sim::Event::Said { trigger, action } = *e {
                    narration = sim.line(trigger, action).map(str::to_string);
                }
            }
        }
        (sim, seed)
    } else if matches!(a.scenario.as_deref(), Some("town" | "burning")) {
        let sc = town(&a)?;
        let mut sim = sim::Simulation::new(a.seed, sc.config());
        if a.scenario.as_deref() == Some("burning") {
            burn(&mut sim)?;
        }
        for _ in 0..a.ticks {
            sim.step();
            feedback.observe(&sim);
        }
        (sim, a.seed)
    } else {
        let mut sim = sim::Simulation::new(a.seed, config);
        if let Some(name) = &a.scenario {
            scenario(&mut sim, name)?;
        }
        for _ in 0..a.ticks {
            sim.step();
            feedback.observe(&sim);
            // A note for whoever is picking a golden's tick.
            if sim
                .events()
                .iter()
                .any(|e| matches!(e, sim::Event::Felled { .. }))
            {
                eprintln!("felled at tick {}", sim.tick());
            }
        }
        (sim, a.seed)
    };
    let map = sim.map();
    let hist = map.terrain_histogram();
    println!(
        "seed {} size {} players {}: {} entities, terrain {:?}, starts {:?}",
        seed,
        map.width(),
        sim.players().len(),
        sim.world().len(),
        hist,
        sim.starts()
    );

    // Rendered sprite sets replace placeholders wherever they exist.
    let sheet_dir = a.assets.clone().or_else(view::sheets::default_dir);
    // The ground's grain, beside the sprites (`view::detail`).
    let detail = sheet_dir
        .as_ref()
        .and_then(|d| d.parent())
        .map(|assets| assets.join("terrain").join("detail.png"))
        .filter(|p| p.exists())
        .map(|p| {
            view::detail::Detail::load(&p).unwrap_or_else(|e| {
                eprintln!("warning: {e}");
                view::detail::Detail::flat()
            })
        })
        .unwrap_or_else(view::detail::Detail::flat);
    // Everything, unless the civilisations are named: then only their
    // architectures' buildings, as the game loads a match's.
    let archs = if a.civ.is_some() || a.enemy_civ.is_some() {
        view::sprites::Architectures::of_match(&sim)
    } else {
        view::sprites::Architectures::ALL
    };
    let (sheets, errors) = load_sheets(&a, archs);
    for e in &errors {
        eprintln!("warning: {e}");
    }
    let atlas = skinned(&a, &sheets);
    if !atlas.loaded_sets.is_empty() {
        println!("rendered sprite sets: {}", atlas.loaded_sets.join(", "));
    }
    if let Some(path) = &a.atlas {
        let pal = view::palette::texture();
        let rgba: Vec<u8> = atlas
            .indices
            .iter()
            .flat_map(|&i| pal[256 + i as usize]) // player 0's row so the ramp shows
            .collect();
        // The pages one under another.
        save(path, atlas.width, atlas.height * atlas.pages, &rgba)?;
        println!(
            "wrote atlas {path} ({}x{}, {} page(s), {} frames)",
            atlas.width,
            atlas.height,
            atlas.pages,
            atlas.frames().len()
        );
        if atlas.colour_pages > 0 {
            // The colour pages are their own size, so their own file.
            let colour = std::path::Path::new(path).with_extension("colour.png");
            let colour = colour.to_string_lossy();
            save(
                &colour,
                atlas.colour_width,
                atlas.colour_height * atlas.colour_pages,
                &atlas.colour,
            )?;
            println!(
                "wrote colour pages {colour} ({}x{}, {} page(s), {} KiB with masks)",
                atlas.colour_width,
                atlas.colour_height,
                atlas.colour_pages,
                (atlas.colour.len() + atlas.mask.len()) / 1024
            );
        }
    }

    let art = ground_art(&a);
    // What to select: the first own building of `--select-kind`
    // (`barracks`, `light_cavalry`, ...), the Town Center, or the first
    // `--select` villagers.
    let (want, take) = match (&a.select_kind, a.select_tc) {
        (Some(name), _) => {
            let kind = kinds::all()
                .iter()
                .find(|k| k.name.to_lowercase().replace(' ', "_") == *name)
                .map(|k| k.id)
                .ok_or_else(|| format!("--select-kind: no kind called {name}"))?;
            (kind, 1)
        }
        (None, true) => (kinds::TOWN_CENTER, 1),
        (None, false) => (kinds::VILLAGER, a.select),
    };
    let selected: Vec<u32> = sim
        .world()
        .slots()
        .filter(|s| sim.world().owner[s.index()] == 0 && sim.world().kind[s.index()] == want)
        .take(take)
        .map(|s| s.index() as u32)
        .collect();
    let (gx, gy) = sim
        .starts()
        .first()
        .copied()
        .unwrap_or((map.width() / 2, map.height() / 2));
    let age = sim.player(0).map_or(0, |p| p.age.index() as u8);
    let ghost = match a.ghost.as_deref() {
        None => None,
        Some(g) => {
            let kind = match g {
                "store" => kinds::STOREHOUSE,
                "house" => kinds::HOUSE,
                name => kinds::all()
                    .iter()
                    .find(|k| k.name.to_lowercase().replace(' ', "_") == name)
                    .map(|k| k.id)
                    .ok_or(format!("no such kind {name}"))?,
            };
            Some(Ghost {
                kind,
                x: gx + 4,
                y: gy + 1,
                ok: sim.can_place(0, kind, gx + 4, gy + 1).is_ok(),
                row: 1,
                player: 0,
                age,
                run: None,
            })
        }
    };
    let sweep = a.sweep.map(|elapsed_ms| Sweep {
        player: 0,
        elapsed_ms,
    });
    let banner = a
        .sweep
        .and_then(|_| sim.player(0))
        .map(|p| view::hud::Banner::AgeUp(p.age));
    let viewer = a.fog.then_some(0);
    let mut scene = Scene::build_full(
        &sim,
        &atlas,
        None,
        0.0,
        &SceneOptions {
            selected: &selected,
            ghost,
            sweep,
            viewer,
            symbols: a.symbols,
            time: a.time,
        },
    );
    feedback.decorate(&mut scene, &sim, &atlas, viewer);
    let mut cam = Camera::new(map.width(), map.height(), (a.width as f32, a.height as f32));
    cam.set_zoom_index(a.zoom);
    cam.dpi = a.dpi;
    if let Some((x, y)) = a.at {
        cam.look_at_tile(x, y);
    } else if let Some(p) = a.start {
        let (sx, sy) = if sim.starts().is_empty() && p == 0 {
            (map.width() / 2, map.height() / 2)
        } else {
            *sim.starts().get(p).ok_or(format!("no start {p}"))?
        };
        cam.look_at_tile(sx as f32 + 0.5, sy as f32 + 0.5);
    }
    // Scenery over the ground, with the new art (`docs/look/ground.md`).
    view::scenery::Scenery::new(map, sim.seed(), &atlas).decorate(
        &mut scene,
        &sim,
        viewer,
        Some(&cam),
    );
    if a.hud {
        let settings = Settings::default();
        // The hint the moment would bring up, given the idle wait.
        let hint = a.hint.then(|| {
            let villager_selected = selected.iter().any(|s| {
                let w = sim.world();
                w.owner[*s as usize] == 0 && w.kind[*s as usize] == kinds::VILLAGER
            });
            let c = view::hints::conditions(&sim, 0, villager_selected, false);
            let mut hints = view::Hints::new(true, &std::collections::BTreeMap::new());
            let last = view::hints::IDLE_TICKS + 1;
            for t in 0..=last {
                hints.update(&c, t);
            }
            hints
                .showing(last)
                .map(|h| h.text(&view::hints::Keys::default()))
        });
        let hint = hint.flatten();
        let perf = a.perf.then(view::Readout::sample);
        let status = format!("TICK {}", sim.tick());
        let fresh: Vec<(sim::tech::TechId, u64)> = sim
            .player(0)
            .filter(|_| a.fresh)
            .map_or_else(Vec::new, |p| {
                p.researched.iter().map(|t| (*t, sim.tick())).collect()
            });
        // One of each kind, the newest last, as `--notices 1` asks.
        let notices: Vec<view::Notice> = if a.notices {
            use view::NoticeKind as K;
            [
                (K::Research, "BOWS RESEARCHED", None),
                (K::Age, "TOOL AGE REACHED", None),
                (K::Loss, "A VILLAGER WAS KILLED", Some((20.0, 20.0))),
                (K::Cheat, "CHEAT: 1000 FOOD", None),
                (K::Attack, "YOUR TOWN IS UNDER ATTACK", Some((30.0, 30.0))),
            ]
            .into_iter()
            .map(|(kind, text, tile)| view::Notice {
                kind,
                text: text.into(),
                tile,
                tick: sim.tick(),
            })
            .collect()
        } else {
            Vec::new()
        };
        let input = |hover: Option<(f32, f32)>| HudInput {
            sim: &sim,
            player: 0,
            camera: &cam,
            selected: &selected,
            build_mode: ghost.map(|g| g.kind),
            fps: 60.0,
            paused: false,
            speed: 1.0,
            status: &status,
            hover,
            banner,
            ui_scale: a.dpi * a.ui_scale,
            help: a.controls,
            targeting: false,
            defences: false,
            settings: &settings,
            notices: &notices,
            hint: hint.as_deref(),
            narration: narration.as_deref(),
            flash: [a.notices, false, false, false],
            perf: perf.as_ref(),
            fresh: &fresh,
        };
        let mut hover = a.hover;
        if let Some(label) = &a.hover_button {
            // Build once to find the button, then hover its middle.
            let first = Hud::build(&atlas, &input(None));
            let b = first
                .buttons
                .iter()
                .find(|b| &b.label == label)
                .ok_or_else(|| format!("no button labelled {label}"))?;
            let s = a.dpi * a.ui_scale;
            hover = Some(((b.x + b.w * 0.5) * s, (b.y + b.h * 0.5) * s));
        }
        let hud = Hud::build(&atlas, &input(hover));
        scene.ui = hud.sprites;
        scene.over = hud.over;
        // The marks at the screen's edge for an attack out of view.
        scene
            .ui
            .extend(feedback.edge_indicators(&sim, &atlas, &cam, viewer, a.dpi * a.ui_scale));
    }
    let mut img = raster::Image::new(a.width, a.height, [12, 10, 14, 255]);
    let lights = viewer.and_then(|p| sim.fog(p)).map(FogLights::from_fog);
    draw_ground(
        &mut img,
        &cam,
        map,
        lights.as_ref(),
        art.as_ref(),
        &detail,
        a.time,
        a.atmo,
    );
    let palette = view::palette::texture();
    let atmo = atmosphere(&a, art.as_ref(), lights.as_ref());
    raster::draw_sprites_with(&mut img, &cam, &atlas, &palette, &scene.sprites, atmo);
    raster::draw_sprites(&mut img, &cam, &atlas, &palette, &scene.ui);
    if a.hud {
        // In the panel's reserved corner, as the game draws it.
        let s = a.dpi * a.ui_scale;
        let rect =
            MinimapRect::bottom_right((a.width as f32, a.height as f32), 256.0 * s, 16.0 * s);
        let marks = feedback.minimap_marks(&sim, viewer);
        // With the new look's skin, in the haze's blue, edged in bronze.
        raster::draw_minimap(
            &mut img,
            &Minimap::render_marked_in(&sim, viewer, &marks, a.look),
            rect,
        );
        // The camera's view box (the new look's skin), over the minimap.
        raster::draw_sprites(&mut img, &cam, &atlas, &palette, &scene.over);
    }
    save(&a.out, img.width, img.height, &img.to_bytes())?;
    println!(
        "wrote {} ({}x{} at {}x, {} sprites)",
        a.out,
        a.width,
        a.height,
        cam.zoom(),
        scene.sprites.len()
    );

    if let Some(path) = &a.minimap {
        let m = Minimap::render_for(&sim, viewer);
        let scale = 4;
        let mut big = Vec::with_capacity((m.width * m.height * scale * scale * 4) as usize);
        for y in 0..m.height * scale {
            for x in 0..m.width * scale {
                big.extend_from_slice(&m.pixels[((y / scale) * m.width + x / scale) as usize]);
            }
        }
        save(path, m.width * scale, m.height * scale, &big)?;
        println!("wrote minimap {path}");
    }
    Ok(())
}

/// How hurt `--scenario burning` leaves some of the town: each kind (its
/// first building of player 0) at this share of its health, one for each
/// step of the fires (`view::scene::BURNS_BELOW`).
const BURNING: [(&str, f32); 5] = [
    ("House", 0.6),
    ("Barracks", 0.45),
    ("Town Center", 0.3),
    ("Temple", 0.1),
    ("Siege Workshop", 0.25),
];

/// Hurts the town's buildings as [`BURNING`] says, by the simulation's own
/// means: player 1's axemen are spawned beside each, set on it until it is
/// down to its share, and taken away again, with whatever they left lying.
fn burn(sim: &mut sim::Simulation) -> Result<(), String> {
    use sim::{Command, CommandKind};
    for (name, share) in BURNING {
        let kind = kinds::by_name(name).ok_or_else(|| format!("burning: no kind {name}"))?;
        let w = sim.world();
        let slot = w
            .slots()
            .find(|s| w.kind[s.index()] == kind && w.owner[s.index()] == 0)
            .ok_or_else(|| format!("burning: no {name} in the town"))?;
        let (i, target) = (slot.index(), w.id_at(slot));
        let want = sim::Fx::from_int((sim.max_health_of(0, kind) as f32 * share) as i32);
        let at = w.pos[i];
        let reach = kinds::info(kind).footprint as i32 / 2 + 1;
        let mut axes: Vec<sim::EntityId> = Vec::new();
        for _ in 0..20_000 {
            let w = sim.world();
            if w.health[i] <= want {
                break;
            }
            axes.retain(|&a| w.slot(a).is_some_and(|s| w.dying[s.index()] == 0));
            if axes.is_empty() {
                // Three more on the building's near side.
                let before: Vec<sim::EntityId> = w.slots().map(|s| w.id_at(s)).collect();
                for k in 0..3 {
                    let (x, y) = sim::nav::tile_of(at);
                    sim.issue(Command {
                        player: 1,
                        kind: CommandKind::Spawn {
                            kind: kinds::AXEMAN,
                            pos: sim::nav::centre((x + reach, y - 1 + k)),
                        },
                    });
                }
                // Commands land `COMMAND_DELAY` ticks after they are issued.
                for _ in 0..=sim::COMMAND_DELAY {
                    sim.step();
                }
                let w = sim.world();
                axes = w
                    .slots()
                    .map(|s| w.id_at(s))
                    .filter(|id| !before.contains(id))
                    .collect();
                sim.issue(Command {
                    player: 1,
                    kind: CommandKind::Attack {
                        ids: axes.clone(),
                        target,
                    },
                });
            }
            sim.step();
        }
        if sim.world().health[i] > want {
            return Err(format!("burning: the {name} would not come down"));
        }
        for id in axes {
            sim.issue(Command {
                player: 1,
                kind: CommandKind::Despawn { id },
            });
        }
        for _ in 0..=sim::COMMAND_DELAY {
            sim.step();
        }
    }
    // The fallen lie a while: wait until they are gone.
    for _ in 0..5_000 {
        let w = sim.world();
        if !w
            .slots()
            .any(|s| w.owner[s.index()] == 1 && kinds::info(w.kind[s.index()]).mobile)
        {
            break;
        }
        sim.step();
    }
    Ok(())
}

/// The town (`--scenario town`): one of every building player 0 can
/// have, finished, on a drawn map of meadow with the sea along one side,
/// laid in rows across the screen so the whole of it fits 1600 x 900 at
/// zoom 1: the Wonder, the Town Center and the tall buildings at the back,
/// the training buildings in the middle, and in front the farms, a Watch
/// Tower, a run of stone wall turning a corner with a gate in it, a run of
/// palisade, and a Dock on the water; villagers and soldiers about them for
/// scale. Player 1 has a house off in a corner. `--civ` and `--enemy-civ`
/// pick their civilisations, so their architectures.
fn town(a: &Args) -> Result<sim::Scenario, String> {
    use sim::scenario::{Control, DrawnMap, Goal, Objective, Placement, ScenarioMap, Side};
    let age = a.age.unwrap_or(sim::Age::Iron);
    const SIZE: i32 = 72;
    /// Where the sea begins: tiles with `x - y` at least this.
    const SHORE: i32 = 14;
    /// The town's offset from the map's corner, so no edge of the map is in
    /// the picture.
    const AT: i32 = 12;
    let terrain: Vec<String> = (0..SIZE)
        .map(|y| {
            (0..SIZE)
                .map(|x| match x - y {
                    d if d >= SHORE + 4 => 'W',
                    d if d >= SHORE => 'w',
                    _ => 'g',
                })
                .collect()
        })
        .collect();
    // Screen coordinates to tiles: `u` across the screen (x - y), `v` down
    // it (x + y), a building's anchor tile as `Placement::at` takes it.
    let tile = |u: i32, v: i32| (AT + (u + v).div_euclid(2), AT + (v - u).div_euclid(2));
    let mut placements: Vec<Placement> = Vec::new();
    let mut taken: std::collections::HashSet<(i32, i32)> = Default::default();
    let mut put = |kind: &str, owner: u8, at: (i32, i32), count: u16| -> Result<(), String> {
        let id = kinds::by_name(kind).ok_or_else(|| format!("town: no kind {kind}"))?;
        let info = kinds::info(id);
        if info.age > age {
            // Not yet: the town as it can be in its age.
            return Ok(());
        }
        if !info.mobile {
            // The footprint as the sim lays it from its anchor
            // (`sim::nav::building_centre`): on its own ground, the Dock's
            // all water and everything else's all land.
            let fp = info.footprint.max(1) as i32;
            let (x0, y0) = (at.0 - fp / 2, at.1 - fp / 2);
            for y in y0..y0 + fp {
                for x in x0..x0 + fp {
                    let water = x - y >= SHORE;
                    if !(0..SIZE).contains(&x) || !(0..SIZE).contains(&y) {
                        return Err(format!("town: {kind} at {at:?} is off the map"));
                    }
                    if water != info.naval {
                        return Err(format!("town: {kind} at {at:?} is not on its ground"));
                    }
                    if !taken.insert((x, y)) {
                        return Err(format!("town: {kind} at {at:?} overlaps"));
                    }
                }
            }
        }
        placements.push(Placement {
            kind: kind.into(),
            owner,
            at,
            count,
            tag: None,
        });
        Ok(())
    };
    // The back row: the tall buildings.
    for (kind, u) in [
        ("Wonder", -22),
        ("Town Center", -12),
        ("Government Centre", -6),
        ("Temple", -1),
        ("Academy", 4),
        ("Market", 9),
    ] {
        put(kind, 0, tile(u, 32), 1)?;
    }
    // The middle row: where soldiers and goods are made.
    for (kind, u) in [
        ("Barracks", -20),
        ("Archery Range", -14),
        ("Stable", -8),
        ("Siege Workshop", -2),
        ("Storehouse", 4),
        ("House", 10),
    ] {
        put(kind, 0, tile(u, 42), 1)?;
    }
    // The front: fields and a tower, then the walls.
    put("Farm", 0, tile(-26, 52), 1)?;
    put("Farm", 0, tile(-21, 52), 1)?;
    put("Watch Tower", 0, tile(-16, 50), 1)?;
    // A stone wall along x turning a corner down y, a gate in its first leg.
    let (wx, wy) = tile(-12, 50);
    for i in 0..6 {
        let kind = if i == 3 { "Gate" } else { "Stone Wall" };
        put(kind, 0, (wx + i, wy), 1)?;
    }
    for j in 1..4 {
        put("Stone Wall", 0, (wx + 5, wy + j), 1)?;
    }
    // A palisade along y.
    let (px, py) = tile(8, 50);
    for j in 0..6 {
        put("Palisade Wall", 0, (px, py + j), 1)?;
    }
    // The dock just off the shore.
    put("Dock", 0, tile(16, 47), 1)?;
    // People for scale: villagers by the fields and the store, soldiers by
    // the walls.
    put("Villager", 0, tile(-20, 48), 3)?;
    put("Villager", 0, tile(2, 47), 2)?;
    put("Clubman", 0, tile(-8, 57), 2)?;
    put("Bowman", 0, tile(-3, 58), 2)?;
    put("Spearman", 0, tile(3, 55), 2)?;
    // Theirs, out of the picture.
    put("House", 1, (3, 3), 1)?;
    let side = |name: &str, control, civ| Side {
        name: name.into(),
        control,
        civ,
        age,
        stockpile: sim::DEFAULT_STOCKPILE,
        techs: Vec::new(),
        start: None,
    };
    let civs = a.civs();
    let mut player = side("Town", Control::Player, civs.first().copied());
    player.start = Some(tile(-4, 38));
    let sc = sim::Scenario {
        title: "Town".into(),
        briefing: Vec::new(),
        id: "mapview/town".into(),
        seed: Some(a.seed),
        map: ScenarioMap::Drawn(DrawnMap {
            terrain,
            heights: Vec::new(),
        }),
        sides: vec![
            player,
            side("Neighbours", Control::Scripted, civs.get(1).copied()),
        ],
        standard_start: false,
        placements,
        // Something to do, as a scenario must have.
        objectives: vec![Objective {
            id: "look".into(),
            text: "Look around".into(),
            goal: Goal::Scripted,
            hidden: false,
            optional: false,
        }],
        triggers: Vec::new(),
        skirmish_victories: false,
    };
    let problems = sc.problems();
    if !problems.is_empty() {
        return Err(format!("town: {}", problems.join("; ")));
    }
    Ok(sc)
}

/// Canned command sets so frames show the economy in motion.
fn scenario(sim: &mut sim::Simulation, name: &str) -> Result<(), String> {
    use sim::{Command, CommandKind};
    let (sx, sy) = sim.starts()[0];
    // A note for whoever is picking a golden's camera.
    eprintln!("start ({sx}, {sy})");
    let tc_pos = sim::nav::centre((sx, sy));
    let world = sim.world();
    let villagers: Vec<_> = world
        .slots()
        .filter(|s| world.owner[s.index()] == 0 && world.kind[s.index()] == kinds::VILLAGER)
        .map(|s| world.id_at(s))
        .collect();
    let nearest = |kind| {
        world
            .slots()
            .filter(|s| world.kind[s.index()] == kind)
            .min_by_key(|s| (tc_pos.distance_sq_raw(world.pos[s.index()]), s.index()))
            .map(|s| world.id_at(s))
    };
    let tc = world
        .slots()
        .find(|s| world.owner[s.index()] == 0 && world.kind[s.index()] == kinds::TOWN_CENTER)
        .map(|s| world.id_at(s))
        .ok_or("no town center")?;
    let cmd = |kind| Command { player: 0, kind };
    match name {
        "gather" => {
            let bush = nearest(kinds::BERRY_BUSH).ok_or("no bush")?;
            let tree = nearest(kinds::TREE).ok_or("no tree")?;
            sim.issue(cmd(CommandKind::Gather {
                ids: villagers[..2].to_vec(),
                node: bush,
            }));
            sim.issue(cmd(CommandKind::Gather {
                ids: villagers[2..].to_vec(),
                node: tree,
            }));
            sim.issue(cmd(CommandKind::SetRally {
                building: tc,
                rally: sim::Rally::Entity(tree),
            }));
            for _ in 0..3 {
                sim.issue(cmd(CommandKind::Train {
                    building: tc,
                    kind: kinds::VILLAGER,
                }));
            }
        }
        "stages" => {
            // A building's life in one row (`docs/look/buildings.md`): a
            // house site at its pegs, one a third built, one two thirds
            // built (their builders sent off as each stage is reached), a
            // finished house, and theirs brought down to rubble by our
            // clubmen, who walk away from it. Run `--ticks 0` from here,
            // with `--fog 0` to see the rubble.
            let house = kinds::HOUSE;
            let row = (0..12)
                .flat_map(|k| [-6 - k, 6 + k])
                .find_map(|dy| {
                    let tiles: Vec<(i32, i32)> =
                        (0..5).map(|k| (sx - 5 + 3 * k, sy + dy)).collect();
                    tiles
                        .iter()
                        .all(|&(x, y)| sim.can_place(0, house, x, y).is_ok())
                        .then_some(tiles)
                })
                .ok_or("no room for the row")?;
            eprintln!("stages: row at {:?}", row[0]);
            let spawn = |sim: &mut sim::Simulation, player, kind, (x, y): (i32, i32)| {
                let fp = kinds::info(kind).footprint.max(1) as i32;
                sim.issue(Command {
                    player,
                    kind: CommandKind::Spawn {
                        kind,
                        pos: sim::nav::building_centre(x, y, fp),
                    },
                });
            };
            let (rx, ry) = row[0];
            let side = if ry < sy { -2 } else { 2 };
            for k in 0..6 {
                spawn(sim, 0, kinds::VILLAGER, (rx + 2 + k, ry + side));
            }
            for _ in 0..3 {
                sim.step();
            }
            let world = sim.world();
            let mine: Vec<_> = world
                .slots()
                .filter(|s| world.owner[s.index()] == 0 && world.kind[s.index()] == kinds::VILLAGER)
                .map(|s| world.id_at(s))
                .filter(|id| !villagers.contains(id))
                .collect();
            let (one, two) = (mine[..3].to_vec(), mine[3..6].to_vec());
            for (k, ids) in [vec![], one.clone(), two.clone()].into_iter().enumerate() {
                sim.issue(cmd(CommandKind::Build {
                    kind: house,
                    x: row[k].0,
                    y: row[k].1,
                    ids,
                }));
            }
            spawn(sim, 0, house, row[3]);
            spawn(sim, 1, house, row[4]);
            for _ in 0..3 {
                sim.step();
            }
            let at = |sim: &sim::Simulation, t: (i32, i32)| {
                let w = sim.world();
                let fp = kinds::info(house).footprint as i32;
                let c = sim::nav::building_centre(t.0, t.1, fp);
                w.slots()
                    .find(|s| w.kind[s.index()] == house && w.pos[s.index()] == c)
                    .map(|s| s.index())
                    .ok_or_else(|| format!("no house at {t:?}"))
            };
            let total = kinds::info(house).build_work().max(1);
            let stage = |sim: &sim::Simulation, i: usize| {
                sim.world().construction[i].map_or(3, |d| (d / (total / 3).max(1)).min(2))
            };
            let (s1, s2) = (at(sim, row[1])?, at(sim, row[2])?);
            let (mut stop1, mut stop2) = (false, false);
            for _ in 0..20_000 {
                if stop1 && stop2 {
                    break;
                }
                sim.step();
                if !stop1 && stage(sim, s1) >= 1 {
                    sim.issue(cmd(CommandKind::Stop { ids: one.clone() }));
                    stop1 = true;
                }
                if !stop2 && stage(sim, s2) >= 2 {
                    sim.issue(cmd(CommandKind::Stop { ids: two.clone() }));
                    stop2 = true;
                }
            }
            // Theirs, brought down.
            let theirs = at(sim, row[4])?;
            let target = sim
                .world()
                .id_at(sim.world().slots().find(|s| s.index() == theirs).unwrap());
            for k in 0..8 {
                spawn(
                    sim,
                    0,
                    kinds::CLUBMAN,
                    (row[4].0 - 1 + k % 4, row[4].1 + side * (1 + k / 4)),
                );
            }
            for _ in 0..3 {
                sim.step();
            }
            let world = sim.world();
            let clubs: Vec<_> = world
                .slots()
                .filter(|s| world.owner[s.index()] == 0 && world.kind[s.index()] == kinds::CLUBMAN)
                .map(|s| world.id_at(s))
                .collect();
            sim.issue(cmd(CommandKind::Attack {
                ids: clubs.clone(),
                target,
            }));
            for _ in 0..20_000 {
                sim.step();
                if sim.world().dying[theirs] > 0 {
                    break;
                }
            }
            sim.issue(cmd(CommandKind::Move {
                ids: clubs,
                target: sim::nav::centre((row[4].0 + 4, row[4].1 + side * 4)),
            }));
            // Past the collapse: only the rubble is left.
            for _ in 0..u32::from(view::scene::COLLAPSE_TICKS) + 60 {
                sim.step();
            }
            let _ = tc;
        }
        "waypoints" => {
            // One villager with three jobs queued (`UX-CMD-04`): a walk, a
            // bush to gather, a house to build; the last two as waypoints.
            let bush = nearest(kinds::BERRY_BUSH).ok_or("no bush")?;
            let v = villagers[0];
            sim.issue(cmd(CommandKind::Move {
                ids: vec![v],
                target: sim::Vec2Fx::from_int(sx + 5, sy - 2),
            }));
            sim.issue(cmd(CommandKind::Queued(Box::new(CommandKind::Gather {
                ids: vec![v],
                node: bush,
            }))));
            sim.issue(cmd(CommandKind::Queued(Box::new(CommandKind::Build {
                kind: kinds::HOUSE,
                x: sx + 5,
                y: sy + 3,
                ids: vec![v],
            }))));
            eprintln!("waypoints: villager slot {}", v.index());
        }
        "fell" => {
            // Nodes being used up, beside the Town Center: eight villagers on
            // one tree, three on a berry bush, three on a gold vein. The tree
            // falls; the bush and the vein are drawn smaller as they go.
            let node = |sim: &mut sim::Simulation, kind, x, y| {
                sim.issue(Command {
                    player: 0,
                    kind: CommandKind::Spawn {
                        kind,
                        pos: sim::nav::centre((x, y)),
                    },
                });
            };
            node(sim, kinds::TREE, sx + 4, sy - 3);
            node(sim, kinds::BERRY_BUSH, sx - 4, sy + 3);
            node(sim, kinds::GOLD_MINE, sx + 4, sy + 4);
            for k in 0..11 {
                node(sim, kinds::VILLAGER, sx - 5 + k % 6, sy - 6 + k / 6);
            }
            for _ in 0..3 {
                sim.step();
            }
            let world = sim.world();
            // The node spawned on that tile, not the map's own elsewhere.
            let find = |kind, x, y| {
                let at = sim::nav::centre((x, y));
                world
                    .slots()
                    .filter(|s| world.kind[s.index()] == kind && world.pos[s.index()] == at)
                    .map(|s| world.id_at(s))
                    .last()
                    .expect("spawned")
            };
            let mut new_villagers: Vec<_> = world
                .slots()
                .filter(|s| world.owner[s.index()] == 0 && world.kind[s.index()] == kinds::VILLAGER)
                .map(|s| world.id_at(s))
                .filter(|id| !villagers.contains(id))
                .collect();
            let (tree, bush, vein) = (
                find(kinds::TREE, sx + 4, sy - 3),
                find(kinds::BERRY_BUSH, sx - 4, sy + 3),
                find(kinds::GOLD_MINE, sx + 4, sy + 4),
            );
            let gang: Vec<_> = new_villagers.drain(..8).collect();
            let foragers = std::mem::take(&mut new_villagers);
            sim.issue(cmd(CommandKind::Gather {
                ids: gang,
                node: tree,
            }));
            sim.issue(cmd(CommandKind::Gather {
                ids: foragers,
                node: bush,
            }));
            sim.issue(cmd(CommandKind::Gather {
                ids: villagers.clone(),
                node: vein,
            }));
        }
        "build" => {
            sim.issue(cmd(CommandKind::Build {
                kind: kinds::HOUSE,
                x: sx + 4,
                y: sy - 2,
                ids: villagers[..2].to_vec(),
            }));
            sim.issue(cmd(CommandKind::Build {
                kind: kinds::STOREHOUSE,
                x: sx - 4,
                y: sy + 3,
                ids: villagers[2..].to_vec(),
            }));
        }
        "ages" => {
            // Two Stone Age buildings appear finished, the Tool Age is
            // researched, and once it lands two Tool Age buildings and a
            // farm appear and the Bronze Age is queued. `--ticks` then runs
            // on from there: at 100 more the Tool Age settlement; at 1900
            // more the Bronze Age has just arrived. Needs `--stockpile`
            // high enough to pay for it all.
            let spot = |sim: &sim::Simulation, kind| {
                let (sx, sy) = sim.starts()[0];
                for dy in [-4, 4, -8, 8, 0] {
                    for dx in (4..=24).chain((-24..=-4).rev()) {
                        if sim.can_place(0, kind, sx + dx, sy + dy).is_ok() {
                            return Ok((sx + dx, sy + dy));
                        }
                    }
                }
                Err(format!("no room for {}", kinds::info(kind).name))
            };
            let tree = nearest(kinds::TREE).ok_or("no tree")?;
            let place = |sim: &mut sim::Simulation, kind| -> Result<(), String> {
                let (x, y) = spot(sim, kind)?;
                let fp = kinds::info(kind).footprint as i32;
                sim.issue(cmd(CommandKind::Spawn {
                    kind,
                    pos: sim::nav::building_centre(x, y, fp),
                }));
                for _ in 0..3 {
                    sim.step();
                }
                Ok(())
            };
            place(sim, kinds::BARRACKS)?;
            place(sim, kinds::STOREHOUSE)?;
            sim.issue(cmd(CommandKind::Research {
                building: tc,
                tech: sim::tech::AGE_TOOL,
            }));
            sim.issue(cmd(CommandKind::Gather {
                ids: villagers.clone(),
                node: tree,
            }));
            let tool = sim::tech::info(sim::tech::AGE_TOOL).unwrap().ticks();
            for _ in 0..tool + 5 {
                sim.step();
            }
            if sim.player(0).map(|p| p.age) != Some(sim::Age::Tool) {
                return Err("the Tool Age did not arrive; is --stockpile high enough?".into());
            }
            place(sim, kinds::MARKET)?;
            place(sim, kinds::ARCHERY_RANGE)?;
            place(sim, kinds::FARM)?;
            sim.issue(cmd(CommandKind::Research {
                building: tc,
                tech: sim::tech::AGE_BRONZE,
            }));
            sim.issue(cmd(CommandKind::Train {
                building: tc,
                kind: kinds::VILLAGER,
            }));
        }
        "army" => {
            // A Tool Age garrison: the three training buildings finished
            // beside the Town Center, a line of every soldier the slice
            // has in front of them, the Barracks selected so the panel
            // shows its roster. Needs `--stockpile` high enough for the
            // Tool Age and `--select-kind barracks`.
            let spot = |sim: &sim::Simulation, kind| {
                let (sx, sy) = sim.starts()[0];
                for dy in [-4, 4, -8, 8, 0] {
                    for dx in (4..=24).chain((-24..=-4).rev()) {
                        if sim.can_place(0, kind, sx + dx, sy + dy).is_ok() {
                            return Ok((sx + dx, sy + dy));
                        }
                    }
                }
                Err(format!("no room for {}", kinds::info(kind).name))
            };
            let place = |sim: &mut sim::Simulation, kind| -> Result<(), String> {
                let (x, y) = spot(sim, kind)?;
                let fp = kinds::info(kind).footprint as i32;
                sim.issue(cmd(CommandKind::Spawn {
                    kind,
                    pos: sim::nav::building_centre(x, y, fp),
                }));
                for _ in 0..3 {
                    sim.step();
                }
                Ok(())
            };
            place(sim, kinds::BARRACKS)?;
            place(sim, kinds::STOREHOUSE)?;
            sim.issue(cmd(CommandKind::Research {
                building: tc,
                tech: sim::tech::AGE_TOOL,
            }));
            let tool = sim::tech::info(sim::tech::AGE_TOOL).unwrap().ticks();
            for _ in 0..tool + 5 {
                sim.step();
            }
            if sim.player(0).map(|p| p.age) != Some(sim::Age::Tool) {
                return Err("the Tool Age did not arrive; is --stockpile high enough?".into());
            }
            place(sim, kinds::ARCHERY_RANGE)?;
            place(sim, kinds::STABLE)?;
            let line = [
                kinds::CLUBMAN,
                kinds::AXEMAN,
                kinds::SPEARMAN,
                kinds::SLINGER,
                kinds::BOWMAN,
                kinds::LIGHT_CAVALRY,
                kinds::SCOUT,
            ];
            for (n, kind) in line.iter().enumerate() {
                sim.issue(cmd(CommandKind::Spawn {
                    kind: *kind,
                    pos: sim::nav::centre((sx - 3 + n as i32, sy + 4)),
                }));
            }
            for _ in 0..3 {
                sim.step();
            }
            let barracks = sim
                .world()
                .slots()
                .find(|s| {
                    sim.world().owner[s.index()] == 0
                        && sim.world().kind[s.index()] == kinds::BARRACKS
                })
                .map(|s| sim.world().id_at(s))
                .ok_or("no barracks")?;
            for kind in [kinds::SPEARMAN, kinds::CLUBMAN] {
                sim.issue(cmd(CommandKind::Train {
                    building: barracks,
                    kind,
                }));
            }
        }
        "battle" => {
            // Two lines meet in front of the Town Center: our clubmen and
            // bowmen against their axemen and slingers, both attack-moving
            // through each other. Run `--ticks` on from here: at 140 the
            // lines have closed, arrows are in the air and the first
            // bodies are down. `--select-kind bowman` shows the soldier's
            // panel.
            let row = |sim: &mut sim::Simulation, player: u8, kinds: [sim::KindId; 2], x: i32| {
                for k in 0..5 {
                    for (n, kind) in kinds.iter().enumerate() {
                        sim.issue(Command {
                            player,
                            kind: CommandKind::Spawn {
                                kind: *kind,
                                pos: sim::nav::centre((x + n as i32 * 2, sy + 5 + k)),
                            },
                        });
                    }
                }
            };
            row(sim, 0, [kinds::BOWMAN, kinds::CLUBMAN], sx - 8);
            row(sim, 1, [kinds::AXEMAN, kinds::SLINGER], sx + 6);
            for _ in 0..3 {
                sim.step();
            }
            let side = |sim: &sim::Simulation, player: u8| -> Vec<sim::EntityId> {
                sim.world()
                    .slots()
                    .filter(|s| {
                        sim.world().owner[s.index()] == player
                            && kinds::info(sim.world().kind[s.index()]).combat.attack > 0
                            && sim.world().kind[s.index()] != kinds::VILLAGER
                            && sim.world().kind[s.index()] != kinds::SCOUT
                    })
                    .map(|s| sim.world().id_at(s))
                    .collect()
            };
            let (mine, theirs) = (side(sim, 0), side(sim, 1));
            sim.issue(Command {
                player: 0,
                kind: CommandKind::AttackMove {
                    ids: mine,
                    target: sim::nav::centre((sx + 8, sy + 7)),
                },
            });
            sim.issue(Command {
                player: 1,
                kind: CommandKind::AttackMove {
                    ids: theirs,
                    target: sim::nav::centre((sx - 8, sy + 7)),
                },
            });
        }
        "phalanx" => {
            // The new art's units (`docs/look/units.md`): two ranks of
            // hoplites, ours and theirs, attack-moving into each other in
            // front of the Town Center while our villagers keep working.
            // At `--ticks 0` they stand; by 60 they are marching; by 160
            // they fight and the first fall; by 400 the dead lie decaying.
            let bush = nearest(kinds::BERRY_BUSH).ok_or("no bush")?;
            let tree = nearest(kinds::TREE).ok_or("no tree")?;
            let half = villagers.len() / 2;
            sim.issue(cmd(CommandKind::Gather {
                ids: villagers[..half].to_vec(),
                node: bush,
            }));
            sim.issue(cmd(CommandKind::Gather {
                ids: villagers[half..].to_vec(),
                node: tree,
            }));
            for k in 0..6 {
                for (player, x) in [(0u8, sx - 7), (1u8, sx + 7)] {
                    sim.issue(Command {
                        player,
                        kind: CommandKind::Spawn {
                            kind: kinds::HOPLITE,
                            pos: sim::nav::centre((x, sy + 4 + k)),
                        },
                    });
                }
            }
            for _ in 0..3 {
                sim.step();
            }
            let side = |sim: &sim::Simulation, player: u8| -> Vec<sim::EntityId> {
                sim.world()
                    .slots()
                    .filter(|s| {
                        sim.world().owner[s.index()] == player
                            && sim.world().kind[s.index()] == kinds::HOPLITE
                    })
                    .map(|s| sim.world().id_at(s))
                    .collect()
            };
            for (player, x) in [(0u8, sx + 7), (1u8, sx - 7)] {
                let ids = side(sim, player);
                sim.issue(Command {
                    player,
                    kind: CommandKind::AttackMove {
                        ids,
                        target: sim::nav::centre((x, sy + 6)),
                    },
                });
            }
        }
        "siege" => {
            // A palisade with a gate sealing the map in front of the
            // settlement, a Watch Tower behind it with two bowmen inside,
            // and their axemen and slingers attack-moving at the Town
            // Center: they find the gate shut, set about the wall, and
            // take the tower's arrows. Run `--ticks 260` from here;
            // `--select-kind watch_tower` shows the tower's panel with its
            // garrison.
            let x = sx + 7;
            for y in 0..sim.map().height() {
                let kind = if y == sy {
                    kinds::GATE
                } else {
                    kinds::PALISADE_WALL
                };
                sim.issue(cmd(CommandKind::Spawn {
                    kind,
                    pos: sim::nav::centre((x, y)),
                }));
            }
            sim.issue(cmd(CommandKind::Spawn {
                kind: kinds::WATCH_TOWER,
                pos: sim::nav::centre((x - 3, sy + 4)),
            }));
            for k in 0..2 {
                sim.issue(cmd(CommandKind::Spawn {
                    kind: kinds::BOWMAN,
                    pos: sim::nav::centre((x - 4, sy + 5 + k)),
                }));
            }
            for k in 0..4 {
                for (n, kind) in [kinds::AXEMAN, kinds::SLINGER].iter().enumerate() {
                    sim.issue(Command {
                        player: 1,
                        kind: CommandKind::Spawn {
                            kind: *kind,
                            pos: sim::nav::centre((x + 6 + n as i32 * 2, sy - 3 + k * 2)),
                        },
                    });
                }
            }
            for _ in 0..3 {
                sim.step();
            }
            let tower = sim
                .world()
                .slots()
                .find(|s| sim.world().kind[s.index()] == kinds::WATCH_TOWER)
                .map(|s| sim.world().id_at(s))
                .ok_or("no tower")?;
            let bows: Vec<sim::EntityId> = sim
                .world()
                .slots()
                .filter(|s| {
                    sim.world().owner[s.index()] == 0
                        && sim.world().kind[s.index()] == kinds::BOWMAN
                })
                .map(|s| sim.world().id_at(s))
                .collect();
            sim.issue(cmd(CommandKind::Garrison {
                ids: bows,
                building: tower,
            }));
            let theirs: Vec<sim::EntityId> = sim
                .world()
                .slots()
                .filter(|s| {
                    sim.world().owner[s.index()] == 1
                        && kinds::info(sim.world().kind[s.index()]).mobile
                })
                .map(|s| sim.world().id_at(s))
                .collect();
            sim.issue(Command {
                player: 1,
                kind: CommandKind::AttackMove {
                    ids: theirs,
                    target: tc_pos,
                },
            });
            let _ = tc;
        }
        "walls" => {
            // How walls join (`crates/view/src/walls.rs`): a palisade along
            // x turning a corner down y, with a T off it and a gate in it;
            // a stone wall on each diagonal with a gate across it; one along
            // x whose gate a soldier of theirs keeps shut; a lone tile. Run
            // `--ticks 5` from here.
            let mut lay = |kind, tiles: &[(i32, i32)]| {
                for &(dx, dy) in tiles {
                    sim.issue(cmd(CommandKind::Spawn {
                        kind,
                        pos: sim::nav::centre((sx + dx, sy + dy)),
                    }));
                }
            };
            let palisade: Vec<(i32, i32)> = (4..=10)
                .map(|x| (x, -5))
                .chain((-4..=1).filter(|&y| y != -2).map(|y| (10, y)))
                .chain([(7, -4), (7, -3)])
                .collect();
            lay(kinds::PALISADE_WALL, &palisade);
            lay(kinds::GATE, &[(10, -2)]);
            lay(
                kinds::STONE_WALL,
                &[
                    (-9, -3),
                    (-8, -2),
                    (-6, 0),
                    (-5, 1),
                    (-4, 7),
                    (-3, 6),
                    (-1, 4),
                    (0, 3),
                ],
            );
            lay(kinds::GATE, &[(-7, -1), (-2, 5)]);
            lay(
                kinds::STONE_WALL,
                &[(3, 5), (4, 5), (6, 5), (7, 5), (8, 5), (12, 2)],
            );
            lay(kinds::GATE, &[(5, 5)]);
            sim.issue(Command {
                player: 1,
                kind: CommandKind::Spawn {
                    kind: kinds::CLUBMAN,
                    pos: sim::nav::centre((sx + 5, sy + 7)),
                },
            });
        }
        "scout" => {
            // The scout rides away from the settlement past a house of
            // theirs into ground nobody has seen (`GD-FOG-01`): behind it
            // the trail is seen once and the house is remembered, dimmed;
            // around it the ground is in sight; ahead of it nothing is
            // known. Run `--ticks 400` from here and look at it zoomed out
            // from between the settlement and the scout.
            let dir = if sx < sim.map().width() / 2 { 1 } else { -1 };
            let house = kinds::HOUSE;
            let spot = (12..=20)
                .flat_map(|dx| [0, -2, 2, -4, 4].map(|dy| (sx + dir * dx, sy + dy)))
                .find(|&(x, y)| sim.can_place(0, house, x, y).is_ok())
                .ok_or("no room for their house")?;
            let fp = kinds::info(house).footprint as i32;
            sim.issue(Command {
                player: 1,
                kind: CommandKind::Spawn {
                    kind: house,
                    pos: sim::nav::building_centre(spot.0, spot.1, fp),
                },
            });
            sim.issue(cmd(CommandKind::Spawn {
                kind: kinds::SCOUT,
                pos: sim::nav::centre((sx + dir * 2, sy)),
            }));
            for _ in 0..3 {
                sim.step();
            }
            let scout = sim
                .world()
                .slots()
                .find(|s| {
                    sim.world().owner[s.index()] == 0 && sim.world().kind[s.index()] == kinds::SCOUT
                })
                .map(|s| sim.world().id_at(s))
                .ok_or("no scout")?;
            sim.issue(cmd(CommandKind::Move {
                ids: vec![scout],
                target: sim::nav::centre((sx + dir * 28, sy)),
            }));
        }
        other => return Err(format!("unknown scenario {other}")),
    }
    Ok(())
}

/// The controls overlay (`F1`) as Markdown, for the release notes: the
/// same two columns from the same tables, so the notes cannot disagree
/// with the game. The overlay's short names for the mouse are spelled out.
fn keys_markdown(settings: &view::Settings) -> String {
    let [general, orders] = view::hud::controls(settings);
    // On the panels a click is on the button, which has no key.
    let spelled = |k: &str, panel: bool| match k {
        "RIGHT" => "RIGHT-CLICK".to_string(),
        "CLICK" if panel => "ITS BUTTON".to_string(),
        "CLICK" => "LEFT-CLICK".to_string(),
        "DBL CLICK" => "DOUBLE-CLICK".to_string(),
        "MID DRAG" => "MIDDLE-DRAG".to_string(),
        "WHEEL +-" => "WHEEL".to_string(),
        _ => k.to_string(),
    };
    let table = |rows: &[(String, String)], panel: bool| {
        let mut out = String::from("| Key | What it does |\n|---|---|\n");
        for (k, what) in rows {
            let what = if what == "THIS OVERLAY" {
                "THIS LIST, ON SCREEN"
            } else {
                what
            };
            out.push_str(&format!("| `{}` | {what} |\n", spelled(k, panel)));
        }
        out
    };
    format!(
        "## Keys\n\n\
         Press `F1` in a match for this list on screen. These are the \
         defaults; the title's SETTINGS screen moves any of them.\n\n\
         ### Camera, selection and orders\n\n{}\n\
         ### Building, training and research\n\n\
         A letter works while the building or villager that has the \
         button is selected.\n\n{}",
        table(&general, false),
        table(&orders, true)
    )
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_age_is_named_by_its_first_word() {
        assert_eq!(age_named("stone"), Ok(sim::Age::Stone));
        assert_eq!(age_named("Tool"), Ok(sim::Age::Tool));
        assert_eq!(age_named("BRONZE"), Ok(sim::Age::Bronze));
        assert_eq!(age_named("iron"), Ok(sim::Age::Iron));
        assert!(age_named("age").is_err() && age_named("").is_err());
    }
}
