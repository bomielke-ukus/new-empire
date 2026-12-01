//! Brenden's Empires — the game binary.
//!
//! The shell (`docs/06` M6) opens on a title screen; a skirmish is set up
//! on the next one and played against computer opponents that think on
//! their own view of the match every tick. In the match: select with
//! click, drag, double-click and control groups; right-click to move,
//! gather, build or attack; the HUD shows resources, population, idle
//! villagers and the selection; Escape opens the pause menu, and the
//! results come up when the match is decided.

mod cheats;
mod clock;
mod editing;
mod editor;
mod input;
mod keys;
mod selection;
mod sound;
mod tiers;

#[cfg(test)]
mod tests;

use ai::Opponent;
use audio::{Bus, Cue, Fade, Ground};
use clock::FixedClock;
use fogged::FoggedView;
use input::Input;
use selection::Selection;
use sim::kinds;
use sim::tech;
use sim::Class;
use sim::{
    Age, Command, CommandKind, EntityId, Rally, Replay, Simulation, Source, Vec2Fx, TICK_MS,
};
use sim::{Order, Terrain};
use sound::Speaker;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use view::hints::{self, Hints, Keys};
use view::hud::{Action, BOTTOM_PANEL, TOP_BAR};
use view::minimap::{Minimap, MinimapRect};
use view::shell::{self, Results, Side};
use view::sprites::{Loadout, Rebaked, SkinSpec};
use view::{
    Atlas, Camera, Capture, Control, FogLights, Ghost, Hud, HudInput, LoadRow, Notice, NoticeKind,
    Notices, Scene, SceneOptions, Screen, Settings, SettingsPage, Setup, ShellAction, ShellInput,
    Sweep, SWEEP_MS,
};

/// How long "SAVED ..." stays up, in ms.
const SAVED_NOTE_MS: u128 = 4000;

/// How long the age banner stays up, in ms.
const BANNER_MS: u128 = 4000;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{CursorIcon, Fullscreen, Window, WindowId};

/// The human player.
const ME: u8 = 0;

/// The most an atlas page measures a side, on a GPU that allows it.
const MAX_SIDE: u32 = view::sprites::ATLAS_PAGE_HEIGHT;
/// Drags shorter than this are clicks.
const DRAG_THRESHOLD: f32 = 4.0;
/// Two clicks within this are a double-click.
const DOUBLE_CLICK: Duration = Duration::from_millis(350);

/// GPU surface state. Created once the window exists.
struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: render::Renderer,
    /// The ground's clock (`view::ground::wrap_time`): the water drifts
    /// and the foam breathes by it.
    born: Instant,
}

impl Gpu {
    /// The GPU, the window's surface and the renderer, drawing from
    /// `atlas`. A GPU whose textures may not measure as much as the atlas's
    /// pages (`max_texture_dimension_2d` under 8192) has the atlas built
    /// again by `refit` for its limit, given in turn, before anything is
    /// uploaded; also that limit.
    fn new(window: Arc<Window>, atlas: &mut Atlas, refit: impl FnOnce(u32) -> Atlas) -> (Gpu, u32) {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::default());
        let surface = instance
            .create_surface(window.clone())
            .expect("create surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("no compatible GPU adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("new-empire"),
                required_features: wgpu::Features::empty(),
                // The atlas's pages measure up to 8192 a side, which
                // `default()` asks for; a GPU that allows less gets an
                // atlas built for what it allows (below), not a refusal.
                required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .expect("request device");

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);
        let max_side = device.limits().max_texture_dimension_2d.min(MAX_SIDE);
        if atlas.largest_side() > max_side {
            eprintln!(
                "the GPU's textures measure at most {max_side} a side: packing the atlas for it"
            );
            *atlas = refit(max_side);
        }
        let renderer = render::Renderer::new(&device, &queue, format, atlas);
        let gpu = Gpu {
            surface,
            device,
            queue,
            config,
            renderer,
            born: Instant::now(),
        };
        (gpu, max_side)
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&self.device, &self.config);
    }

    /// Puts a map's ground on the GPU, replacing the last map's: from the
    /// ground's textures if they are uploaded.
    fn upload_map(&mut self, map: &sim::TileMap) {
        self.renderer.upload_map(&self.device, &self.queue, map);
    }

    /// The renderers' clock now, seconds: the water's, and the smoke's.
    fn time(&self) -> f32 {
        view::ground::wrap_time(self.born.elapsed().as_secs_f64())
    }

    fn render(&mut self, camera: &Camera, scene: &Scene, minimap: Option<MinimapRect>) {
        let secs = self.time();
        self.renderer.set_ground_time(secs);
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(wgpu::SurfaceError::OutOfMemory) => panic!("GPU out of memory"),
            Err(wgpu::SurfaceError::Timeout) => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.renderer
            .render(&self.device, &self.queue, &view, camera, scene, minimap);
        frame.present();
    }
}

struct App {
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    atlas: Atlas,
    /// With the new art on (as the settings had it at the start), the
    /// architectures whose buildings and the units whose sets the atlas
    /// holds: those of the match, the editor or the diorama on screen
    /// ([`App::ensure_art`]). `None` with it off: then the atlas never
    /// changes.
    art: Option<Loadout>,
    /// An atlas being built in the background for another tier of the
    /// match's buildings (`docs/look/buildings.md`, "Only the tiers in
    /// use"; [`App::ensure_tiers`]).
    art_job: Option<tiers::ArtJob>,
    /// A built atlas going up to the GPU a slice a frame, swapped in when
    /// all of it is there ([`App::continue_swap`]).
    art_upload: Option<(tiers::Built, render::AtlasUpload)>,
    /// The early tiers the viewers' fog remembers buildings in, and the
    /// tick they were read at ([`App::tiers_needed`]).
    art_remembered: Option<(u64, view::sprites::Tiers)>,
    /// How many atlases built in the background were swapped in, for the
    /// tests.
    art_swaps: u32,
    /// The longest a frame spent putting a slice of it on the GPU, ms,
    /// for the log.
    art_upload_ms: f32,
    /// The most a texture may measure a side on this GPU
    /// (`max_texture_dimension_2d`, up to the atlas's 8192): the atlas is
    /// built to fit it ([`view::sprites::Atlas::with_sheets_max`]). 8192
    /// until the GPU is known.
    max_texture: u32,
    /// The ground's textures, with the new art on and the art found
    /// (`docs/look/ground.md`); the ground is drawn as before without.
    ground_art: Option<view::ground::GroundArt>,
    /// The match's (or the editor's) scenery over the ground.
    scenery: view::scenery::Scenery,
    /// The menu diorama's.
    diorama_scenery: view::scenery::Scenery,
    sim: Simulation,
    prev_pos: Vec<Vec2Fx>,
    feedback: view::feedback::CombatFeedback,
    clock: FixedClock,
    camera: Camera,
    input: Input,
    selection: Selection,
    /// Building being placed.
    build_mode: Option<sim::entity::KindId>,
    /// Picking a point for an attack-move or a patrol.
    targeting: Option<Targeting>,
    /// The defences page is open on the command grid.
    defences: bool,
    /// A wall is being dragged from this tile (`UX-PLACE-03`).
    wall_from: Option<(i32, i32)>,
    /// When the player's side was last told it was under attack.
    alarm_at: Option<Instant>,
    /// The player's HUD magnification on top of the display scale: 1, 1.5
    /// or 2. `F2` cycles it.
    ui_scale_user: f32,
    /// The controls overlay is open (`F1` or `?`).
    show_help: bool,
    /// The performance readout is up (`F4`).
    show_perf: bool,
    /// What the frames and the ticks cost, for the readout.
    meter: view::Meter,
    /// The age the player was in last frame, to notice an advance.
    last_age: Age,
    /// When the last advance completed, and to what, for the celebration.
    age_up: Option<(Instant, Age)>,
    /// Last built scene, for picking.
    scene: Scene,
    /// Last built HUD, for button hit-testing.
    hud: Hud,
    modifiers: ModifiersState,
    last_click: Option<(Instant, EntityId)>,
    last_frame: Instant,
    last_title: Instant,
    last_minimap: Instant,
    /// The tick whose fog lights the GPU has.
    last_fog_tick: Option<u64>,
    frames: u32,
    fps: f32,
    /// Which screen the game is on.
    shell: Shell,
    /// The skirmish being set up, and the one the match was started from.
    setup: Setup,
    /// The computer opponents in the match, one per non-human player.
    opponents: Vec<Opponent>,
    /// The pause menu is open.
    menu: bool,
    /// Whether the clock was paused before the menu paused it.
    paused_before_menu: bool,
    /// A menu button that ends the match, awaiting its second click.
    confirm: Option<ShellAction>,
    /// Where the results screen is in its life.
    results: ResultsState,
    /// What the engine's check refused on the setup screen, if anything.
    setup_error: Option<String>,
    /// The last built shell screen or overlay, for button hit-testing.
    screen: Screen,
    /// The setup preview's minimap needs uploading.
    minimap_dirty: bool,
    /// The live picture behind the campaigns and a briefing
    /// (`view::diorama`), made when first shown; `None` if it would not
    /// read, and the screens stand on their plain backdrop.
    diorama: Option<view::diorama::Diorama>,
    /// Whether the GPU holds the diorama's ground and fog rather than the
    /// match's, so the right ones go up when the screen changes.
    diorama_shown: bool,
    /// The player asked to close the game.
    quit: bool,
    /// Where saves are written and read.
    saves_dir: PathBuf,
    /// The saves listed on the load screen, newest first.
    saves: Vec<save::Entry>,
    /// Why the last load was refused, shown on the load screen.
    load_error: Option<String>,
    /// The last save's outcome and when, for the note that follows it.
    saved: Option<(Instant, String)>,
    /// Where recordings of matches are written and read.
    replays_dir: PathBuf,
    /// The recordings listed on the replay screen, newest first.
    replays: Vec<save::Entry>,
    /// The recording being watched, if the match is a replay.
    playback: Option<Playback>,
    /// A cheat code being typed (`GD-CHEAT-01`), while the line is open.
    cheat: Option<String>,
    /// Whose eyes the world is seen through: a player's, or nobody's for
    /// the whole map, which only a replay allows.
    viewer: Option<u8>,
    /// When the match was entered, seconds since the epoch, for the
    /// recording's name.
    match_started: u64,
    /// The recording written for this match so far, replaced as it goes.
    recording: Option<PathBuf>,
    /// The player's settings, as applied.
    settings: Settings,
    /// Where they are kept.
    settings_path: PathBuf,
    /// The control or panel letter waiting for its new key on the
    /// settings screen.
    capturing: Option<Capture>,
    /// Which page of the settings screen is up.
    settings_page: SettingsPage,
    /// Why the last key was refused, or the file could not be written.
    settings_error: Option<String>,
    /// The notification stack (`docs/03` §6.3).
    notices: Notices,
    /// The technologies the viewer had last frame, to notice a new one.
    /// The side's list is in id order, not the order they finished, so a
    /// new one is found by comparing, not by counting.
    last_researched: Vec<sim::TechId>,
    /// The viewer's technologies and ages finished lately, with the tick
    /// each finished at: the panels ring what they opened (`docs/03` §6.3).
    fresh: Vec<(sim::TechId, u64)>,
    /// What plays: the mixer decides (`docs/04` §8).
    mixer: audio::Mixer,
    /// Where it plays: the device, a recorder in tests, or nowhere.
    speaker: Speaker,
    /// When the app started: the mixer's clock, wall time.
    started: Instant,
    /// The score: a stem per age, the combat stem over a fight.
    score: audio::Score,
    /// The beds under the camera.
    ambience: audio::Ambience,
    /// How many units were fighting in view at the last survey.
    fighting: usize,
    /// The ground under the camera at the last survey.
    ground: Ground,
    /// The tick and the time of the last survey of the view.
    surveyed: Option<(u64, u64)>,
    /// The first-time hints (`docs/03` §7).
    hints: Hints,
    /// The tick the side was last told it was under attack, for the hint.
    attacked_at: Option<u64>,
    /// What the last refused click was short of, and when: the resource
    /// bar flashes it (`docs/03` §6.3).
    flash: Option<(Instant, [bool; 4])>,
    /// The campaigns on disk (`docs/02` §13).
    campaigns: Vec<save::campaigns::Campaign>,
    /// What of them could not be read, shown on the campaigns screen.
    campaign_error: Option<String>,
    /// The scenarios won, which unlock the ones after them.
    progress: save::campaigns::Progress,
    /// Where that is kept.
    progress_path: PathBuf,
    /// The scenario being briefed: (campaign, scenario).
    briefing: Option<(usize, usize)>,
    /// The narrator's last line and the tick it was said at.
    narration: Option<(String, u64)>,
    /// The scenario being edited, while the editor is open (`GD-CAMP-06`).
    editor: Option<editor::Editor>,
    /// What the editor's check says of it, as of the last rebuild.
    editor_problems: Vec<String>,
    /// Where the player's own scenarios are kept.
    scenarios_dir: PathBuf,
    /// What the editor's front door offers to open.
    editor_files: Vec<(LoadRow, editing::Source)>,
    /// What the front door could not open.
    editor_error: Option<String>,
    /// The match is a playtest from the editor, which it goes back to.
    playtest: bool,
    /// The editor's camera, kept over a playtest.
    editor_camera: Option<Camera>,
    /// When the editor's world was last made from the scenario.
    editor_built: Instant,
    /// A brush held down: true for the left button.
    painting: Option<bool>,
    /// The tile or corner the brush last worked, so a held brush works
    /// each once.
    last_stroke: Option<(i32, i32)>,
    /// An area being dragged out for a field: where it started.
    edit_drag: Option<(i32, i32)>,
}

/// A narrator's line stays up at least this many ticks, and longer the
/// longer it is.
const NARRATION_TICKS: u64 = 8 * sim::simulation::TICKS_PER_SECOND as u64;

/// The bar flashes what a refused click was short of for this long.
const FLASH_MS: u128 = 1500;
/// The attack is news for the hint this long after the bell.
const ATTACK_NEWS_TICKS: u64 = 200;

/// The view is surveyed for the score and the beds every this many
/// ticks of the match, or this many milliseconds when it stands still.
const SURVEY_TICKS: u64 = 5;
const SURVEY_MS: u64 = 500;

/// A world position as a tile for the camera and the notices.
fn tile_of(pos: Vec2Fx) -> (f32, f32) {
    (view::fx_to_f32(pos.x), view::fx_to_f32(pos.y))
}

/// A recording being watched: the log, and where playback is in it.
struct Playback {
    replay: Replay,
    /// The next command to issue.
    next: usize,
}

/// Which screen the game is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shell {
    /// The title and the main menu.
    Title,
    /// The skirmish setup.
    Setup,
    /// The saves, to load one.
    Load,
    /// The recordings, to watch one.
    Replays,
    /// The settings.
    Settings,
    /// The campaigns and their scenarios (`docs/02` §13).
    Campaigns,
    /// A campaign scenario's briefing.
    Briefing,
    /// The scenario editor's front door (`GD-CAMP-06`).
    EditorStart,
    /// The scenario editor.
    Editor,
    /// A match, with the pause menu or the results over it or not.
    Match,
}

/// Where the game keeps a kind of file: `env` if set, else `name` under
/// the platform's data directory for the game, else under the working
/// directory.
fn data_dir(env: &str, name: &str) -> PathBuf {
    if let Some(dir) = std::env::var_os(env) {
        return PathBuf::from(dir);
    }
    let home = |var: &str| std::env::var_os(var).map(PathBuf::from);
    let base = if cfg!(target_os = "windows") {
        home("APPDATA")
    } else if cfg!(target_os = "macos") {
        home("HOME").map(|h| h.join("Library").join("Application Support"))
    } else {
        home("XDG_DATA_HOME").or_else(|| home("HOME").map(|h| h.join(".local").join("share")))
    };
    base.map_or_else(|| PathBuf::from(name), |b| b.join("new-empire").join(name))
}

/// Saves or recordings as the list screens show them.
fn rows_for(entries: &[save::Entry]) -> Vec<LoadRow> {
    entries
        .iter()
        .map(|e| LoadRow {
            title: format!("SEED {} AT {}", e.summary.seed, save::clock(e.summary.tick)),
            detail: format!(
                "{} - {} PLAYERS",
                save::stamp(e.summary.saved_at),
                e.summary.players
            ),
        })
        .collect()
}

/// Seconds since the epoch, or 0 if the clock is before it.
fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The results screen comes up once, when the match is decided, and
/// stays away once put away.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ResultsState {
    Pending,
    Shown,
    Dismissed,
}

/// A seed nobody chose: the clock's low digits, short enough to read off
/// the setup screen and type back.
fn random_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    nanos % 899_999 + 1
}

/// The atlas the game draws with: rendered sprite sets replace
/// placeholders wherever they exist, and with the new art on
/// (`Settings::new_art`) the colour sets under `assets/look` replace the
/// indexed sets of their names, of the architectures and units of
/// `loadout` only (`docs/look/buildings.md` and `docs/look/units.md`,
/// "Memory"). No page measures more than `max_side` a side. The UI skin's
/// pictures are baked as `skin` says, for the scale the window draws at
/// (`docs/look/ui.md`, "Pictures: size"); nothing with the new art off.
fn load_atlas(new_art: bool, loadout: Loadout, max_side: u32, skin: SkinSpec) -> Atlas {
    build_atlas(new_art, loadout, max_side, skin).0
}

/// [`load_atlas`], with how long the decode and the packing took.
fn build_atlas(
    new_art: bool,
    loadout: Loadout,
    max_side: u32,
    skin: SkinSpec,
) -> (Atlas, Duration, Duration) {
    let started = Instant::now();
    let sprites = view::sheets::default_dir();
    let look = if new_art {
        view::sheets::look_dir()
    } else {
        None
    };
    let (sheets, errors) =
        view::sheets::load_art_for(sprites.as_deref(), look.as_deref(), new_art, loadout);
    for e in &errors {
        eprintln!("warning: {e}");
    }
    let decoded = started.elapsed();
    // With the new art, the UI wears its skin too (`docs/look/ui.md`).
    let atlas = Atlas::with_sheets_spec(&sheets, max_side, new_art.then_some(skin));
    let packed = started.elapsed() - decoded;
    drop(sheets);
    if !atlas.loaded_sets.is_empty() {
        eprintln!("rendered sprite sets: {}", atlas.loaded_sets.join(", "));
    }
    if atlas.colour_pages > 0 {
        eprintln!(
            "new art: {loadout}; {} colour page(s) of {}x{} ({} MiB with masks), \
             {} indexed of {}x{} ({} MiB); read in {} ms, packed in {} ms",
            atlas.colour_pages,
            atlas.colour_width,
            atlas.colour_height,
            (atlas.colour.len() + atlas.mask.len()) >> 20,
            atlas.pages,
            atlas.width,
            atlas.height,
            atlas.indices.len() >> 20,
            decoded.as_millis(),
            packed.as_millis()
        );
    }
    (atlas, decoded, packed)
}

impl App {
    /// The app with the old art loaded, as the settings' defaults have it.
    #[cfg(test)]
    fn new() -> App {
        App::starting(load_atlas(
            false,
            Loadout::ALL,
            MAX_SIDE,
            SkinSpec::EVERYTHING,
        ))
    }

    /// The app drawing from `atlas` until [`App::load_settings`] loads the
    /// art the settings ask for: the game starts with an empty one, so the
    /// old art is not decoded and packed only to be thrown away when the
    /// new art is on.
    fn starting(atlas: Atlas) -> App {
        // `new-empire [SEED]` pre-fills the setup screen's seed; without
        // one the clock picks.
        let seed = std::env::args()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(random_seed);
        let setup = Setup::new(seed);
        let sim = Simulation::new(seed, setup.config());
        let map = sim.map();
        let mut camera = Camera::new(map.width(), map.height(), (1280.0, 720.0));
        let (sx, sy) = sim.starts()[ME as usize];
        camera.look_at_tile(sx as f32 + 0.5, sy as f32 + 0.5);
        let prev_pos = sim.world().pos.clone();
        // The new art waits for the settings (`App::load_settings`).
        // Recordings under assets/sounds replace the placeholder sounds by
        // cue name, as rendered sprite sets replace placeholder art.
        let mut library = audio::placeholder::library();
        let recorded = view::sheets::default_dir()
            .and_then(|d| d.parent().map(|p| p.join("sounds")))
            .map(|dir| sound::recordings(&dir, &mut library))
            .unwrap_or_default();
        if !recorded.is_empty() {
            eprintln!("recorded sounds: {}", recorded.join(", "));
        }
        // The campaigns ship beside the art.
        let (campaigns, campaign_errors) = view::sheets::default_dir()
            .and_then(|d| d.parent().map(|p| p.join("campaigns")))
            .map(|dir| save::campaigns::load_all(&dir))
            .unwrap_or_default();
        for e in &campaign_errors {
            eprintln!("warning: {e}");
        }
        App {
            window: None,
            gpu: None,
            atlas,
            art: None,
            art_job: None,
            art_upload: None,
            art_remembered: None,
            art_swaps: 0,
            art_upload_ms: 0.0,
            max_texture: MAX_SIDE,
            ground_art: None,
            // No scenery sets in the atlas yet: none, until the new art
            // and a map come.
            scenery: view::scenery::Scenery::default(),
            diorama_scenery: view::scenery::Scenery::default(),
            sim,
            prev_pos,
            feedback: view::feedback::CombatFeedback::default(),
            clock: FixedClock::new(TICK_MS),
            camera,
            input: Input::new(),
            selection: Selection::new(),
            build_mode: None,
            targeting: None,
            defences: false,
            wall_from: None,
            alarm_at: None,
            ui_scale_user: 1.0,
            show_help: false,
            show_perf: false,
            meter: view::Meter::default(),
            last_age: Age::Stone,
            age_up: None,
            scene: Scene::default(),
            hud: Hud::default(),
            modifiers: ModifiersState::empty(),
            last_click: None,
            last_frame: Instant::now(),
            last_title: Instant::now(),
            last_minimap: Instant::now() - Duration::from_secs(10),
            last_fog_tick: None,
            frames: 0,
            fps: 0.0,
            shell: Shell::Title,
            setup,
            opponents: Vec::new(),
            menu: false,
            paused_before_menu: false,
            confirm: None,
            results: ResultsState::Pending,
            setup_error: None,
            screen: Screen::default(),
            minimap_dirty: true,
            diorama: None,
            diorama_shown: false,
            quit: false,
            saves_dir: data_dir("NEW_EMPIRE_SAVES", "saves"),
            saves: Vec::new(),
            load_error: None,
            saved: None,
            replays_dir: data_dir("NEW_EMPIRE_REPLAYS", "replays"),
            replays: Vec::new(),
            playback: None,
            cheat: None,
            viewer: Some(ME),
            match_started: 0,
            recording: None,
            settings: Settings::default(),
            settings_path: data_dir("NEW_EMPIRE_SETTINGS", "settings.ron"),
            capturing: None,
            settings_page: SettingsPage::Keys,
            settings_error: None,
            notices: Notices::default(),
            last_researched: Vec::new(),
            fresh: Vec::new(),
            mixer: audio::Mixer::new(library),
            speaker: Speaker::Silent,
            started: Instant::now(),
            score: audio::Score::default(),
            ambience: audio::Ambience::default(),
            fighting: 0,
            ground: Ground::default(),
            surveyed: None,
            hints: Hints::new(true, &std::collections::BTreeMap::new()),
            attacked_at: None,
            flash: None,
            campaigns,
            campaign_error: campaign_errors.first().cloned(),
            progress: save::campaigns::Progress::default(),
            progress_path: data_dir("NEW_EMPIRE_PROGRESS", "campaigns.ron"),
            briefing: None,
            narration: None,
            editor: None,
            editor_problems: Vec::new(),
            scenarios_dir: data_dir("NEW_EMPIRE_SCENARIOS", "scenarios"),
            editor_files: Vec::new(),
            editor_error: None,
            playtest: false,
            editor_camera: None,
            editor_built: Instant::now(),
            painting: None,
            last_stroke: None,
            edit_drag: None,
        }
    }

    /// Reads which scenarios the player has won.
    fn load_progress(&mut self) {
        self.progress = save::campaigns::Progress::read(&self.progress_path);
    }

    /// Where the scenario being played is among the campaigns.
    fn current_scenario(&self) -> Option<(usize, usize)> {
        let sc = self.sim.scenario()?;
        save::campaigns::locate(&self.campaigns, &sc.id)
    }

    /// The campaigns screen's rows: each scenario won, open or locked.
    fn campaign_entries(&self) -> Vec<shell::CampaignEntry> {
        self.campaigns
            .iter()
            .map(|c| shell::CampaignEntry {
                title: c.title.clone(),
                about: c.about.clone(),
                scenarios: c
                    .scenarios
                    .iter()
                    .enumerate()
                    .map(|(i, sc)| shell::ScenarioEntry {
                        title: sc.title.clone(),
                        won: self.progress.has_won(sc),
                        open: self.progress.unlocked(c, i),
                    })
                    .collect(),
            })
            .collect()
    }

    /// The briefing of the scenario picked.
    fn briefing_now(&self) -> Option<shell::Briefing> {
        let (c, s) = self.briefing?;
        let camp = self.campaigns.get(c)?;
        let sc = camp.scenarios.get(s)?;
        Some(shell::Briefing {
            campaign: camp.title.clone(),
            title: sc.title.clone(),
            paragraphs: sc.briefing.clone(),
            objectives: sc
                .objectives
                .iter()
                .filter(|o| !o.hidden)
                .map(|o| o.text.clone())
                .collect(),
        })
    }

    /// Starts the scenario briefed: its match, an opponent for each side
    /// the computer plays, and the camera on the player's start.
    fn start_scenario(&mut self) {
        let Some((c, s)) = self.briefing else {
            return;
        };
        let Some(sc) = self.campaigns.get(c).and_then(|camp| camp.scenarios.get(s)) else {
            return;
        };
        let seed = sc.match_seed();
        self.sim = Simulation::new(seed, sc.config());
        self.opponents = App::opponents_for(sc, seed);
        self.playback = None;
        self.enter_match();
    }

    /// Reads the settings file, if there is one, and applies it. A file
    /// that does not parse is left alone and reported; the defaults
    /// stand in. Called once, at the start, before the window: the new
    /// art, if the file switches it on, is loaded into the atlas here.
    fn load_settings(&mut self) {
        self.read_settings();
        self.hints = Hints::new(self.settings.hints, &self.settings.hints_shown);
        if self.settings.new_art {
            // The title's diorama first, whose sides have no civilisation:
            // the first architecture's buildings.
            self.atlas = load_atlas(true, Loadout::FIRST, self.max_texture, self.skin_spec());
            self.art = Some(Loadout::FIRST);
            self.ground_art = view::ground::GroundArt::find(view::sheets::look_dir().as_deref());
            self.scenery =
                view::scenery::Scenery::new(self.sim.map(), self.sim.seed(), &self.atlas);
        } else if self.atlas.frames().is_empty() {
            // Started with no art at all ([`App::starting`]): the old.
            self.atlas = load_atlas(false, Loadout::ALL, self.max_texture, SkinSpec::EVERYTHING);
        }
    }

    /// With the new art on, makes sure every kind standing in the world has
    /// its art in the atlas: a unit the match's sides could not have had
    /// that turns up anyway (a scenario's trigger spawning it) has its set
    /// loaded the tick it appears, the atlas built again with it and put on
    /// the GPU, rather than be drawn as a placeholder or not at all
    /// (`docs/look/units.md`, "Memory"). Called after every tick; nothing
    /// while every kind in the world is loaded, as it almost always is.
    fn ensure_world_art(&mut self) {
        let Some(have) = self.art else {
            return;
        };
        let want = have.with_world(&self.sim);
        if want != have {
            eprintln!("new art: a unit the match was loaded without turned up; loading its set");
            self.ensure_art(want);
            self.scenery =
                view::scenery::Scenery::new(self.sim.map(), self.sim.seed(), &self.atlas);
        }
    }

    /// With the new art on, makes the atlas hold the buildings of the
    /// architectures and the units of `want` and no others
    /// (`docs/look/buildings.md` and `docs/look/units.md`, "Memory"),
    /// rebuilding it and putting it on the GPU if it holds
    /// another set: called as a match, a replay, a save or the editor is
    /// entered, the moment the game already takes to set the world up. The
    /// caller makes the world's scenery afresh after it (its sprites point
    /// into the pages); the diorama's is made again here. Nothing with the
    /// new art off.
    fn ensure_art(&mut self, want: Loadout) {
        if self.art.is_none_or(|have| have == want) {
            return;
        }
        // An atlas building in the background is for what was on screen
        // before: let it go (its thread finishes and its atlas is dropped).
        self.art_job = None;
        self.art_upload = None;
        self.art_remembered = None;
        self.atlas = load_atlas(true, want, self.max_texture, self.skin_spec());
        self.art = Some(want);
        if let Some(gpu) = &mut self.gpu {
            gpu.renderer
                .upload_atlas(&gpu.device, &gpu.queue, &self.atlas);
        }
        if let Some(d) = &self.diorama {
            self.diorama_scenery =
                view::scenery::Scenery::new(d.sim().map(), d.sim().seed(), &self.atlas);
        }
    }

    /// The sides whose fog the world can be drawn through: the viewer's in
    /// a match, every side's in a replay (whose viewer can be switched).
    fn tier_viewers(&self) -> Vec<sim::PlayerId> {
        if self.playback.is_some() {
            (0..self.sim.players().len() as sim::PlayerId).collect()
        } else {
            self.viewer.into_iter().collect()
        }
    }

    /// The tiers drawing the match as it stands needs (`docs/look/buildings.md`,
    /// "Only the tiers in use"): each side's age's, and, while an atlas
    /// holding `have` has an early tier no side is in any more, the early
    /// tiers of the buildings the viewers remember in the fog, which are
    /// drawn in the age they were seen in (read every
    /// [`tiers::REMEMBERED_EVERY`] ticks: they only ever go).
    fn tiers_needed(&mut self, have: view::sprites::Tiers) -> view::sprites::Tiers {
        use view::sprites::Tiers;
        let ages = Tiers::of_ages(&self.sim);
        if ages.covers(have.intersect(Tiers::EARLY)) {
            return ages;
        }
        let tick = self.sim.tick();
        let remembered = match self.art_remembered {
            Some((at, t)) if tick >= at && tick - at < tiers::REMEMBERED_EVERY => t,
            _ => {
                let t = Tiers::remembered(&self.sim, &self.tier_viewers());
                self.art_remembered = Some((tick, t));
                t
            }
        };
        ages.union(remembered)
    }

    /// What a match entered now (new, saved or a replay) is to be loaded
    /// with: its sides' architectures and units, and the tiers it is drawn
    /// in now or is about to be ([`tiers::wanted`]).
    fn match_loadout(&mut self) -> Loadout {
        use view::sprites::Tiers;
        let base = Loadout::of_match(&self.sim);
        self.art_remembered = None;
        let need = self.tiers_needed(Tiers::BOTH);
        base.with_tiers(tiers::wanted(
            Tiers::NONE,
            need,
            Tiers::coming(&self.sim, tiers::COMING_LEAD),
        ))
    }

    /// With the new art on and a match on screen, keeps the atlas holding
    /// the tiers of the buildings' looks in use (`docs/look/buildings.md`,
    /// "Only the tiers in use"): when a side's research of the Bronze Age
    /// is [`tiers::COMING_LEAD`] from its end (or it reaches the age some
    /// other way) its architecture's late tier is loaded, and once no side of an architecture nor a building the
    /// viewer remembers is drawn in its early tier, that is let go. Each
    /// change builds the atlas on a thread of its own ([`tiers::ArtJob`]),
    /// one at a time, changes meanwhile waiting for it and going into the
    /// next together; a built atlas goes up to the GPU a slice a frame
    /// and is swapped in when all of it is there ([`App::continue_swap`]),
    /// no frame paying for more. Until then the atlas the game has draws
    /// every building in a tier it holds. Called after every tick.
    fn ensure_tiers(&mut self) {
        if self.art.is_none() {
            return;
        }
        if self.shell == Shell::Editor {
            return;
        }
        if self
            .art_job
            .as_ref()
            .is_some_and(tiers::ArtJob::is_finished)
        {
            let built = self.art_job.take().expect("a job").wait();
            if self.still_fits(&built) {
                match &self.gpu {
                    // Up to the GPU a slice a frame first.
                    Some(gpu) => {
                        let up =
                            gpu.renderer
                                .begin_atlas_upload(&gpu.device, &gpu.queue, &built.atlas);
                        self.art_upload = Some((built, up));
                    }
                    None => self.swap_atlas(built),
                }
            }
        }
        if self.art_upload.is_some() {
            return;
        }
        let have = self.art.expect("the new art");
        let need = self.tiers_needed(have.tiers);
        let want = have.with_tiers(tiers::wanted(
            have.tiers,
            need,
            view::sprites::Tiers::coming(&self.sim, tiers::COMING_LEAD),
        ));
        if want != have && self.art_job.is_none() {
            eprintln!("new art: building the atlas for {want} in the background");
            self.art_job = Some(tiers::ArtJob::start(
                want,
                self.max_texture,
                self.skin_spec(),
            ));
        }
    }

    /// Whether an atlas built in the background may still replace the one
    /// drawn from ([`tiers::may_replace`]); one that may not is let go,
    /// and the next tick starts another.
    fn still_fits(&mut self, built: &tiers::Built) -> bool {
        let Some(have) = self.art else {
            return false;
        };
        let need = self.tiers_needed(have.tiers);
        let fits = tiers::may_replace(built.loadout, have, need);
        if !fits {
            eprintln!(
                "new art: an atlas built for {} is out of date; building another",
                built.loadout
            );
        }
        fits
    }

    /// Puts the next slice of an atlas built in the background on the GPU
    /// ([`App::ART_UPLOAD_SLICE`] a frame), and once all of it is there
    /// swaps it in ([`App::swap_atlas`]). Called before every frame.
    fn continue_swap(&mut self) {
        let (Some((built, up)), Some(gpu)) = (&mut self.art_upload, &self.gpu) else {
            return;
        };
        let started = Instant::now();
        let done = gpu.renderer.continue_atlas_upload(
            &gpu.queue,
            up,
            &built.atlas,
            Self::ART_UPLOAD_SLICE,
        );
        self.art_upload_ms = self
            .art_upload_ms
            .max(started.elapsed().as_secs_f32() * 1000.0);
        if !done {
            return;
        }
        let (built, up) = self.art_upload.take().expect("an upload");
        if self.still_fits(&built) {
            if let Some(gpu) = &mut self.gpu {
                gpu.renderer.finish_atlas_upload(&gpu.device, up);
            }
            self.swap_atlas(built);
        }
    }

    /// How much of an atlas built in the background goes up to the GPU a
    /// frame: about 2 ms of copying.
    const ART_UPLOAD_SLICE: usize = 16 << 20;

    /// Puts an atlas built in the background in place of the one drawn
    /// from (on the GPU already, if there is one: [`App::continue_swap`]),
    /// and makes the scenery again (its sprites point into the pages); the
    /// old atlas is freed on another thread. Its pictures were baked for
    /// the skin as it was when it was started: [`App::ensure_pictures`]
    /// bakes them again before the next frame if that has changed since.
    fn swap_atlas(&mut self, built: tiers::Built) {
        let started = Instant::now();
        let old = std::mem::replace(&mut self.atlas, built.atlas);
        self.art = Some(built.loadout);
        self.art_swaps += 1;
        self.scenery = view::scenery::Scenery::new(self.sim.map(), self.sim.seed(), &self.atlas);
        if let Some(d) = &self.diorama {
            self.diorama_scenery =
                view::scenery::Scenery::new(d.sim().map(), d.sim().seed(), &self.atlas);
        }
        // Freeing a few hundred MiB is not the frame's business.
        let _ = std::thread::Builder::new()
            .name("art-free".into())
            .spawn(move || drop(old));
        eprintln!(
            "new art: swapped in {} (built in {} ms: read {} ms, packed {} ms); \
             the longest upload slice {:.1} ms, the swap {} ms",
            built.loadout,
            built.took.as_millis(),
            built.decode.as_millis(),
            built.pack.as_millis(),
            self.art_upload_ms,
            started.elapsed().as_millis()
        );
        self.art_upload_ms = 0.0;
    }

    /// What the HUD's pictures are to be baked for now: the device scale
    /// the window draws at (UI scale times display density) and the local
    /// player's architecture (every one in a replay, whose viewer can be
    /// any side, and the editor, where a side's civilisation is a click
    /// away).
    fn skin_spec(&self) -> SkinSpec {
        let buttons = if self.playback.is_some() || self.shell == Shell::Editor {
            view::sprites::Architectures::ALL
        } else {
            view::sprites::Architectures::of_sides(&[self.sim.civ(ME)])
        };
        SkinSpec::at_scale(self.ui_scale(), buttons)
    }

    /// Bakes the HUD's pictures again if they are not those the window
    /// draws at now: the UI scale was changed, the window moved to a display
    /// of another density, or the local player's architecture is another
    /// (`Atlas::rebake_pictures`); the atlas is put on the GPU again. Called
    /// before every frame, so no frame is drawn with a size missing.
    fn ensure_pictures(&mut self) {
        let Some(have) = self.atlas.skin_spec() else {
            return;
        };
        let want = self.skin_spec();
        if have == want {
            return;
        }
        let started = Instant::now();
        let rebaked = self.atlas.rebake_pictures(want, self.max_texture);
        eprintln!(
            "new art: pictures baked again for {:?} ({rebaked:?}) in {} ms",
            want.pictures,
            started.elapsed().as_millis()
        );
        if rebaked == Rebaked::Unchanged {
            return;
        }
        if let Some(gpu) = &mut self.gpu {
            gpu.renderer
                .upload_atlas(&gpu.device, &gpu.queue, &self.atlas);
        }
        if rebaked == Rebaked::Moved {
            // The scenery's sprites point into the pages.
            self.scenery =
                view::scenery::Scenery::new(self.sim.map(), self.sim.seed(), &self.atlas);
            if let Some(d) = &self.diorama {
                self.diorama_scenery =
                    view::scenery::Scenery::new(d.sim().map(), d.sim().seed(), &self.atlas);
            }
        }
    }

    fn read_settings(&mut self) {
        match std::fs::read_to_string(&self.settings_path) {
            Ok(text) => match Settings::from_ron(&text) {
                Ok(s) => self.settings = s,
                Err(e) => {
                    eprintln!(
                        "warning: {}: {e}; the default settings are in use",
                        self.settings_path.display()
                    );
                    self.settings_error = Some("THE SETTINGS FILE COULD NOT BE READ".to_string());
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => eprintln!("warning: {}: {e}", self.settings_path.display()),
        }
        self.apply_settings();
    }

    /// Puts the settings into effect: the HUD size, edge scrolling, the
    /// pan keys the camera reads while held, and the window mode.
    fn apply_settings(&mut self) {
        self.ui_scale_user = self.settings.ui_scale;
        self.hints.enabled = self.settings.hints;
        for bus in Bus::ALL {
            let volume = f32::from(self.settings.volume(bus)) / 100.0;
            self.mixer.set_volume(bus, volume);
            self.speaker.set_volume(bus, volume);
        }
        self.input.edge_scroll = self.settings.edge_scroll;
        // Drawn only with the ground's textures, which only the new art
        // uploads.
        if let Some(gpu) = &mut self.gpu {
            gpu.renderer.set_atmosphere(self.settings.atmosphere);
        }
        self.input.pan = [
            Control::PanUp,
            Control::PanDown,
            Control::PanLeft,
            Control::PanRight,
        ]
        .map(|c| keys::code(self.settings.key(c)));
        if let Some(w) = &self.window {
            let mode = self
                .settings
                .fullscreen
                .then_some(Fullscreen::Borderless(None));
            if w.fullscreen().is_some() != self.settings.fullscreen {
                w.set_fullscreen(mode);
            }
        }
    }

    /// Writes the settings file, making its directory; a failure is
    /// shown on the settings screen and does not undo the change.
    fn save_settings(&mut self) {
        let written = self.settings.to_ron().and_then(|text| {
            if let Some(dir) = self.settings_path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&self.settings_path, text).map_err(|e| e.to_string())
        });
        if let Err(e) = written {
            eprintln!("warning: {}: {e}", self.settings_path.display());
            self.settings_error = Some("THE SETTINGS COULD NOT BE WRITTEN".to_string());
        }
    }

    /// A change on the settings screen or from a key: in effect and on
    /// disk at once.
    fn apply_and_save_settings(&mut self) {
        self.apply_settings();
        self.save_settings();
    }

    /// The settings screen's new key for the control or panel letter
    /// being rebound: a pan key must be one the camera can read while held.
    fn capture_key(&mut self, what: Capture, code: KeyCode) {
        let name = keys::name(code);
        let bound = match what {
            Capture::Control(control) if control.pans() && keys::code(&name).is_none() => {
                Err(format!("{} CANNOT PAN", view::settings::pretty(&name)))
            }
            Capture::Control(control) => self.settings.bind(control, &name),
            Capture::Letter(letter) => self.settings.bind_letter(letter, &name),
        };
        self.capturing = None;
        match bound {
            Ok(()) => {
                self.settings_error = None;
                self.apply_and_save_settings();
            }
            Err(e) => self.settings_error = Some(e),
        }
    }

    /// Device pixels per HUD pixel.
    fn ui_scale(&self) -> f32 {
        self.camera.dpi * self.ui_scale_user
    }

    fn minimap_rect(&self) -> MinimapRect {
        let s = self.ui_scale();
        MinimapRect::bottom_right(self.camera.viewport, 256.0 * s, 16.0 * s)
    }

    /// Zooms by whole wheel steps about the cursor, or the centre without one.
    fn wheel(&mut self, lines: Option<f32>, pixels: Option<f32>) {
        if self.shell == Shell::Editor {
            let steps = self.input.wheel_steps(lines, pixels);
            if steps != 0 {
                self.editor_wheel(steps);
            }
            return;
        }
        if self.shell != Shell::Match || self.overlay() {
            return;
        }
        let steps = self.input.wheel_steps(lines, pixels);
        if steps == 0 {
            return;
        }
        let (cx, cy) = self
            .input
            .cursor
            .filter(|&(px, py)| !self.over_hud(px, py))
            .unwrap_or((self.camera.viewport.0 * 0.5, self.camera.viewport.1 * 0.5));
        self.camera.zoom_step_at(steps, cx, cy);
    }

    fn map_size(&self) -> (i32, i32) {
        (self.sim.map().width(), self.sim.map().height())
    }

    /// A typed line: the resource if it is a code, else the refusal.
    fn enter_cheat(&mut self, line: &str) {
        let Some(resource) = cheats::lookup(line) else {
            if !line.trim().is_empty() {
                self.cue(Cue::Invalid, None);
            }
            return;
        };
        self.issue(CommandKind::Cheat { resource });
        self.cue(Cue::Deposited, None);
        self.notices.push(Notice {
            kind: NoticeKind::Cheat,
            text: format!(
                "CHEAT: {} {}",
                sim::CHEAT_AMOUNT,
                resource.name().to_uppercase()
            ),
            tile: None,
            tick: self.sim.tick(),
        });
    }

    fn issue(&mut self, kind: CommandKind) {
        // A replay is watched: the log is the only source of commands.
        if self.playback.is_some() {
            return;
        }
        // With Shift held, a job is a waypoint: for after what the units
        // are doing and whatever is queued behind it (`UX-CMD-04`).
        let kind = if self.modifiers.shift_key() && kind.queueable() {
            CommandKind::Queued(Box::new(kind))
        } else {
            kind
        };
        // The units answer the moment they are told (`UX-AUDIO-01`): the
        // bark is the command's, not the tick's, which is two ticks off.
        let voice = match &kind {
            k if k.queueable() || matches!(k, CommandKind::Stop { .. }) => self.voice_of(k.named()),
            CommandKind::Queued(inner) => self.voice_of(inner.named()),
            _ => None,
        };
        if let Some(class) = voice {
            self.cue(Cue::Ack(class), None);
        }
        self.sim.issue(Command { player: ME, kind });
    }

    /// Milliseconds since the app started: the mixer's clock. Wall time,
    /// so a voice is busy for its clip's length whatever the match does.
    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// Asks for a sound, from a tile or from nowhere in particular; the
    /// mixer decides whether and how it plays, and the speaker plays it.
    fn cue(&mut self, cue: Cue, at: Option<(f32, f32)>) {
        let at = at.map(|(x, y)| view::iso::project(x, y, 0.0));
        let now = self.now_ms();
        if let Some(play) = self.mixer.cue(cue, at, now) {
            if let Some(clip) = self.mixer.library().clip(play.cue, play.variant) {
                self.speaker.play(&play, clip);
            }
        }
    }

    /// Applies a fade to a layer: the device starts its loop if need be.
    fn fade(&mut self, fade: Fade) {
        let clip = self.mixer.library().layer(fade.layer);
        self.speaker.fade(fade, clip);
    }

    /// The score and the beds follow the match (`docs/04` §8): the
    /// viewer's age, the fight in view, the ground under the camera. The
    /// view is surveyed every few ticks or half a second; the age is read
    /// every frame so an advance is heard at once.
    fn hear_the_match(&mut self) {
        let now = self.now_ms();
        let tick = self.sim.tick();
        let due = self.surveyed.is_none_or(|(t, ms)| {
            tick.saturating_sub(t) >= SURVEY_TICKS || now.saturating_sub(ms) >= SURVEY_MS
        });
        if due {
            self.surveyed = Some((tick, now));
            let rect = self.tiles_in_view();
            self.fighting = self.fighting_in(rect);
            self.ground = self.ground_in(rect);
        }
        let me = self.hud_player();
        let age = self.sim.player(me).map(|p| p.age);
        for f in self.score.update(age, self.fighting, now) {
            self.fade(f);
        }
        for f in self.ambience.update(Some(self.ground)) {
            self.fade(f);
        }
    }

    /// No match on screen: the title theme, and the beds go quiet.
    fn hear_title(&mut self) {
        let now = self.now_ms();
        for f in self.score.update(None, 0, now) {
            self.fade(f);
        }
        for f in self.ambience.update(None) {
            self.fade(f);
        }
        self.surveyed = None;
    }

    /// The tiles the view covers, `(x0, y0, x1, y1)` inclusive, clamped
    /// to the map: the bounding box of the view's four corners.
    fn tiles_in_view(&self) -> (i32, i32, i32, i32) {
        let (w, h) = self.map_size();
        let (vw, vh) = self.camera.viewport;
        let corners = [(0.0, 0.0), (vw, 0.0), (0.0, vh), (vw, vh)]
            .map(|(px, py)| self.camera.window_to_world(px, py));
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in corners {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        (
            (x0.floor() as i32).clamp(0, w - 1),
            (y0.floor() as i32).clamp(0, h - 1),
            (x1.ceil() as i32).clamp(0, w - 1),
            (y1.ceil() as i32).clamp(0, h - 1),
        )
    }

    /// How many units are fighting in the view, as the viewer sees it: a
    /// fight in the fog is not heard.
    fn fighting_in(&self, (x0, y0, x1, y1): (i32, i32, i32, i32)) -> usize {
        let world = self.sim.world();
        let fog = self.viewer.and_then(|p| self.sim.fog(p));
        world
            .slots()
            .filter(|s| {
                let i = s.index();
                if world.dying[i] != 0 || !matches!(world.order[i], Order::Attack { .. }) {
                    return false;
                }
                let (x, y) = (world.pos[i].x.floor(), world.pos[i].y.floor());
                (x0..=x1).contains(&x)
                    && (y0..=y1).contains(&y)
                    && fog.is_none_or(|f| f.visible(x, y))
            })
            .count()
    }

    /// The ground under the view, as fractions of the tiles on screen,
    /// and where each kind lies across it (`docs/05` §5.1): unexplored
    /// ground is nothing, since it has no sound. The box `rect` is a
    /// rectangle of tiles around a diamond of screen, so a tile whose
    /// middle is off screen is left out.
    fn ground_in(&self, (x0, y0, x1, y1): (i32, i32, i32, i32)) -> Ground {
        let map = self.sim.map();
        let fog = self.viewer.and_then(|p| self.sim.fog(p));
        let (vw, vh) = self.camera.viewport;
        let (mut count, mut across) = ([0.0f32; 4], [0.0f32; 4]);
        let mut total = 0.0f32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (sx, sy) = view::iso::project(x as f32 + 0.5, y as f32 + 0.5, 0.0);
                let (px, py) = self.camera.to_window(sx, sy);
                if !(0.0..=vw).contains(&px) || !(0.0..=vh).contains(&py) {
                    continue;
                }
                total += 1.0;
                if fog.is_some_and(|f| !f.explored(x, y)) {
                    continue;
                }
                // In `Bed::ALL` order: forest, surf, wind, field.
                let k = match map.terrain(x, y) {
                    Terrain::ForestFloor => 0,
                    Terrain::ShallowWater | Terrain::DeepWater => 1,
                    Terrain::Desert | Terrain::Sand => 2,
                    Terrain::Grass | Terrain::Dirt | Terrain::Snow => 3,
                };
                count[k] += 1.0;
                across[k] += px / vw.max(1.0) * 2.0 - 1.0;
            }
        }
        let total = total.max(1.0);
        Ground {
            forest: count[0] / total,
            water: count[1] / total,
            sand: count[2] / total,
            open: count[3] / total,
            across: std::array::from_fn(|k| across[k] / count[k].max(1.0)),
        }
    }

    /// The class that answers for some of the player's units: the first
    /// mobile one's.
    fn voice_of(&self, ids: &[EntityId]) -> Option<Class> {
        let world = self.sim.world();
        ids.iter().find_map(|id| {
            let i = world.slot(*id)?.index();
            let info = kinds::info(world.kind[i]);
            (world.owner[i] == ME && info.mobile).then_some(info.class)
        })
    }

    /// The selection answers: the first of the player's units in it.
    fn selection_sound(&mut self) {
        if let Some(class) = self.voice_of(&self.selection.ids) {
            self.cue(Cue::Select(class), None);
        }
    }

    /// Opens the audio device; without one the game is silent and says
    /// so once.
    fn open_speaker(&mut self) {
        match sound::Device::open(self.mixer.library()) {
            Ok(device) => self.speaker = Speaker::Device(Box::new(device)),
            Err(e) => eprintln!("warning: no audio device: {e}"),
        }
        self.apply_settings();
    }

    /// The player whose panel the HUD shows.
    fn hud_player(&self) -> u8 {
        self.viewer.unwrap_or(ME)
    }

    /// The fastest the clock goes: a replay may be hurried more.
    fn max_speed(&self) -> f32 {
        if self.playback.is_some() {
            16.0
        } else {
            8.0
        }
    }

    /// A replay has reached the end of its recording.
    fn playback_over(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|p| self.sim.tick() >= p.replay.ticks)
    }

    /// True if a window point is over the HUD rather than the world.
    fn over_hud(&self, _px: f32, py: f32) -> bool {
        let s = self.ui_scale();
        py < TOP_BAR * s || py > self.camera.viewport.1 - BOTTOM_PANEL * s
    }

    /// The world point under a window point, in tiles.
    fn world_point(&self, px: f32, py: f32) -> Vec2Fx {
        let (wx, wy) = self.camera.window_to_world(px, py);
        Vec2Fx::new(
            sim::Fx::from_ratio((wx * 1000.0) as i32, 1000),
            sim::Fx::from_ratio((wy * 1000.0) as i32, 1000),
        )
    }

    /// Tile under the cursor, for placement.
    fn hover_tile(&self) -> Option<(i32, i32)> {
        let (px, py) = self.input.cursor?;
        let (wx, wy) = self.camera.window_to_world(px, py);
        Some((wx.floor() as i32, wy.floor() as i32))
    }

    /// Whether the player can put `kind` on a tile: the simulation's rules,
    /// and only on ground they have seen (`GD-FOG-01`).
    fn placeable(&self, kind: sim::KindId, x: i32, y: i32) -> bool {
        self.sim.fog(ME).is_some_and(|f| f.explored(x, y))
            && self.sim.can_place(ME, kind, x, y).is_ok()
    }

    /// The renderers' clock (`Gpu::time`), for the scene's smoke and
    /// fire; 0 before there is a window.
    fn render_time(&self) -> f32 {
        self.gpu.as_ref().map_or(0.0, Gpu::time)
    }

    fn ghost(&self) -> Option<Ghost> {
        let kind = self.build_mode?;
        let (x, y) = self.hover_tile()?;
        Some(Ghost {
            kind,
            x,
            y,
            ok: self.placeable(kind, x, y),
            row: view::palette::row_for_owner(ME),
            player: ME,
            age: self.sim.player(ME).map_or(0, |p| p.age.index() as u8),
            run: self.wall_from,
        })
    }

    fn update_title(&mut self) {
        if let Some(w) = &self.window {
            let state = match self.shell {
                Shell::Title => "title".to_string(),
                Shell::Load => "load".to_string(),
                Shell::Settings => "settings".to_string(),
                Shell::Replays => "replays".to_string(),
                Shell::Campaigns => "campaigns".to_string(),
                Shell::Briefing => "briefing".to_string(),
                Shell::EditorStart => "scenario editor".to_string(),
                Shell::Editor => format!(
                    "scenario editor — {}",
                    self.editor
                        .as_ref()
                        .map_or(String::new(), |e| e.scenario.title.clone())
                ),
                Shell::Setup => format!("setup — seed {}", self.setup.seed),
                Shell::Match => {
                    let paused = if self.clock.paused() { " [paused]" } else { "" };
                    let mode = if self.playback.is_some() {
                        "replay "
                    } else {
                        ""
                    };
                    format!(
                        "{mode}seed {} — tick {} — {} entities — {:.1}x{paused}",
                        self.sim.seed(),
                        self.sim.tick(),
                        self.sim.world().len(),
                        self.clock.speed
                    )
                }
            };
            w.set_title(&format!(
                "Brenden's Empires — {state} — {:.0} fps",
                self.fps
            ));
        }
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.1);
        self.meter
            .frame(now.duration_since(self.last_frame).as_nanos() as u64);
        self.last_frame = now;
        self.continue_swap();
        self.ensure_pictures();
        match self.shell {
            Shell::Match => self.frame_match(now, dt),
            Shell::Editor => self.frame_editor(now, dt),
            _ => self.frame_shell(now, dt),
        }
    }

    /// One tick of the match: every opponent thinks on its own view of it
    /// and issues as the AI (`GD-AI-01`), then the world moves. In a
    /// replay the recording issues instead, as `Replay::run` does.
    fn tick_once(&mut self, now: Instant) {
        self.prev_pos.clone_from(&self.sim.world().pos);
        if let Some(p) = &mut self.playback {
            while let Some((tick, command)) = p.replay.commands.get(p.next) {
                if *tick != self.sim.tick() {
                    break;
                }
                let via = p.replay.sources.get(p.next).copied().unwrap_or_default();
                self.sim.issue_from(command.clone(), via);
                p.next += 1;
            }
        }
        let mut thinking = 0u64;
        for bot in &mut self.opponents {
            let t = Instant::now();
            let commands = {
                let view = FoggedView::new(&self.sim, bot.player());
                bot.think(&view)
            };
            thinking += t.elapsed().as_nanos() as u64;
            for c in commands {
                self.sim.issue_from(c, Source::Ai);
            }
        }
        // The tick under the stopwatch, for the readout: the same tick,
        // with the app's clock read between its phases.
        let epoch = self.started;
        let timings = self
            .sim
            .step_timed(&mut || epoch.elapsed().as_nanos() as u64);
        self.meter.tick(&timings, thinking);
        self.ensure_world_art();
        self.ensure_tiers();
        self.feedback.observe(&self.sim);
        // What the tick sounded like, through the viewer's fog
        // (`TA-AUDIO-02`).
        let viewer = self.viewer;
        for (cue, at) in audio::events::cues(&self.sim, viewer) {
            self.cue(cue, at);
        }
        // What happened to the side goes on the stack (`docs/03` §6.3);
        // an attack also raises the banner.
        let me = self.hud_player();
        let tick = self.sim.tick();
        for e in self.sim.events() {
            match *e {
                // A scenario's narrator and objectives (`docs/02` §13).
                sim::Event::Said { trigger, action } => {
                    if let Some(line) = self.sim.line(trigger, action) {
                        self.narration = Some((line.to_string(), tick));
                    }
                }
                sim::Event::Objective { index, status } => {
                    use sim::scenario::ObjectiveStatus as S;
                    let Some(o) = self
                        .sim
                        .scenario()
                        .and_then(|sc| sc.objectives.get(index as usize))
                    else {
                        continue;
                    };
                    let text = o.text.to_uppercase();
                    let (kind, text) = match status {
                        S::Done => (NoticeKind::Research, format!("DONE: {text}")),
                        S::Failed => (NoticeKind::Loss, format!("FAILED: {text}")),
                        S::Open => (NoticeKind::Age, format!("NEW OBJECTIVE: {text}")),
                        S::Hidden => continue,
                    };
                    self.notices.push(Notice {
                        kind,
                        text,
                        tile: None,
                        tick,
                    });
                }
                sim::Event::Alarm { player, pos } if player == me => {
                    self.alarm_at = Some(now);
                    self.attacked_at = Some(tick);
                    self.notices.push(Notice {
                        kind: NoticeKind::Attack,
                        text: "UNDER ATTACK".to_string(),
                        tile: Some(tile_of(pos)),
                        tick,
                    });
                }
                sim::Event::Death { kind, owner, pos } if owner == me => {
                    let info = kinds::info(kind);
                    let what = if info.mobile { "LOST" } else { "DESTROYED" };
                    self.notices.push(Notice {
                        kind: NoticeKind::Loss,
                        text: format!("{} {what}", info.name.to_uppercase()),
                        tile: Some(tile_of(pos)),
                        tick,
                    });
                }
                // Every side is told of a Wonder and of the relics all held
                // (`GD-WIN-02`, `GD-WIN-03`).
                sim::Event::WonderRaised { owner, pos } => {
                    let text = if owner == me {
                        "OUR WONDER STANDS: HOLD IT TEN MINUTES".to_string()
                    } else {
                        format!(
                            "PLAYER {}'S WONDER STANDS: TEN MINUTES TO BRING IT DOWN",
                            owner + 1
                        )
                    };
                    self.notices.push(Notice {
                        kind: NoticeKind::Age,
                        text,
                        tile: Some(tile_of(pos)),
                        tick,
                    });
                }
                sim::Event::RelicsHeld { owner, held } => {
                    let text = match (owner == me, held) {
                        (true, true) => "WE HOLD EVERY RELIC: KEEP THEM TEN MINUTES".to_string(),
                        (false, true) => {
                            format!("PLAYER {} HOLDS EVERY RELIC: TEN MINUTES", owner + 1)
                        }
                        (_, false) => "THE RELIC CLOCK HAS STOPPED".to_string(),
                    };
                    self.notices.push(Notice {
                        kind: NoticeKind::Age,
                        text,
                        tile: None,
                        tick,
                    });
                }
                // A priest's work, either way round (`GD-PRIEST-01`).
                sim::Event::Converted {
                    kind,
                    from,
                    to,
                    pos,
                    ..
                } if from == me || to == me => {
                    let name = kinds::info(kind).name.to_uppercase();
                    let (kind, text) = if from == me {
                        (NoticeKind::Loss, format!("{name} CONVERTED BY THE ENEMY"))
                    } else {
                        (
                            NoticeKind::Research,
                            format!("{name} CONVERTED TO OUR SIDE"),
                        )
                    };
                    self.notices.push(Notice {
                        kind,
                        text,
                        tile: Some(tile_of(pos)),
                        tick,
                    });
                }
                _ => {}
            }
        }
        self.notices.expire(tick);
    }

    fn frame_match(&mut self, now: Instant, dt: f32) {
        if !self.overlay() {
            self.input.update_camera(&mut self.camera, dt);
        }
        // The listener is the camera: the centre of the view, and how far
        // the view reaches from it (`docs/03` §6.1).
        let (l, t, r, b) = self.camera.visible_rect();
        self.mixer.set_listener(audio::Listener {
            focus: self.camera.focus,
            half: ((r - l) * 0.5, (b - t) * 0.5),
        });
        self.hear_the_match();
        // The first-time hints: read the moment, and a hint that starts is
        // counted in the settings file, since each shows at most twice.
        if self.playback.is_none() {
            let tick = self.sim.tick();
            let me = self.hud_player();
            let c = hints::conditions(
                &self.sim,
                me,
                !self.selection.own_villagers(&self.sim, ME).is_empty(),
                self.attacked_at
                    .is_some_and(|t| tick.saturating_sub(t) < ATTACK_NEWS_TICKS),
            );
            if let Some(h) = self.hints.update(&c, tick) {
                *self
                    .settings
                    .hints_shown
                    .entry(h.id().to_string())
                    .or_insert(0) += 1;
                self.save_settings();
            }
        }
        let ticks = self.clock.advance(now);
        for _ in 0..ticks {
            if self.playback_over() {
                break;
            }
            self.tick_once(now);
        }
        self.selection.prune(&self.sim);

        // An age completing is the moment the presentation celebrates
        // ([GD-AGE-02]): the sweep over the settlement and the banner.
        let me = self.hud_player();
        let age = self.sim.player(me).map_or(Age::Stone, |p| p.age);
        if age != self.last_age {
            self.age_up = Some((now, age));
            self.last_age = age;
            let world = self.sim.world();
            let town = world
                .slots()
                .find(|s| {
                    world.owner[s.index()] == me
                        && world.kind[s.index()] == kinds::TOWN_CENTER
                        && world.construction[s.index()].is_none()
                })
                .map(|s| tile_of(world.pos[s.index()]));
            self.notices.push(Notice {
                kind: NoticeKind::Age,
                text: age.name().to_uppercase(),
                tile: town,
                tick: self.sim.tick(),
            });
        }
        // A technology finishing is a notice; an age is announced above.
        let researched: Vec<sim::TechId> = self
            .sim
            .player(me)
            .map_or_else(Vec::new, |p| p.researched.clone());
        let tick = self.sim.tick();
        self.fresh
            .retain(|(_, at)| tick.saturating_sub(*at) < view::hud::FRESH_TICKS);
        for id in researched
            .iter()
            .filter(|t| self.last_researched.binary_search(t).is_err())
        {
            self.fresh.push((*id, tick));
            if let Some(t) = tech::info(*id).filter(|t| t.advances_age().is_none()) {
                self.notices.push(Notice {
                    kind: NoticeKind::Research,
                    text: format!("{} RESEARCHED", t.name.to_uppercase()),
                    tile: None,
                    tick: self.sim.tick(),
                });
            }
        }
        self.last_researched = researched;
        let since = self.age_up.map(|(t, _)| t.elapsed().as_millis());
        let sweep = since.filter(|&ms| ms < SWEEP_MS as u128).map(|ms| Sweep {
            player: ME,
            elapsed_ms: ms as u32,
        });
        // The match decided outranks everything else ([GD-WIN-01]), and
        // stays up.
        let decided = match self.sim.winner() {
            Some(w) if w == me => Some(view::hud::Banner::Victory),
            Some(_) => Some(view::hud::Banner::Defeat),
            None if !self.sim.standing(me) => Some(view::hud::Banner::Defeat),
            None => None,
        };
        let banner = decided.or(match (self.age_up, since) {
            (Some((_, a)), Some(ms)) if ms < BANNER_MS => Some(view::hud::Banner::AgeUp(a)),
            _ => match self.alarm_at {
                // The villagers' alarm ([GD-STANCE-02]): the side is told.
                Some(t) if t.elapsed().as_millis() < ALARM_BANNER_MS => {
                    Some(view::hud::Banner::UnderAttack)
                }
                _ => None,
            },
        });

        let selected = self.selection.slots(&self.sim);
        let mut scene = Scene::build_full(
            &self.sim,
            &self.atlas,
            Some(&self.prev_pos),
            self.clock.alpha(),
            &SceneOptions {
                selected: &selected,
                ghost: self.ghost(),
                sweep,
                viewer: self.viewer,
                symbols: self.settings.player_symbols,
                time: self.render_time(),
            },
        );
        self.feedback
            .decorate(&mut scene, &self.sim, &self.atlas, self.viewer);
        // Scenery over the ground, with the new art (`docs/look/ground.md`).
        self.scenery
            .decorate(&mut scene, &self.sim, self.viewer, Some(&self.camera));
        // An attack on the player's own out of view: a mark at the edge.
        scene.ui.extend(self.feedback.edge_indicators(
            &self.sim,
            &self.atlas,
            &self.camera,
            self.viewer,
            self.ui_scale(),
        ));
        if let Some(line) = &self.cheat {
            scene.ui.extend(view::hud::cheat_line(
                &self.atlas,
                self.camera.viewport,
                self.ui_scale(),
                line,
            ));
        }
        // Band-box outline.
        if let (Some(from), Some(to)) = (self.selection.drag_from, self.input.cursor) {
            let thr = DRAG_THRESHOLD * self.camera.dpi;
            if (from.0 - to.0).abs() > thr || (from.1 - to.1).abs() > thr {
                let mut p = view::hud::Painter::new(&self.atlas);
                let (x, y) = (from.0.min(to.0), from.1.min(to.1));
                let (w, h) = ((from.0 - to.0).abs(), (from.1 - to.1).abs());
                p.outline(x, y, w, h, view::palette::WHITE);
                scene.ui.extend(p.out);
            }
        }
        let run = self.run_status();
        let saved = if self.saved_note().is_some() {
            "SAVED "
        } else {
            ""
        };
        // A replay says where it is and whose eyes it is seen through.
        let watching = match &self.playback {
            Some(p) => format!(
                "REPLAY {}/{} {} ",
                save::clock(self.sim.tick()),
                save::clock(p.replay.ticks),
                match self.viewer {
                    Some(v) => format!("P{}", v + 1),
                    None => "ALL".to_string(),
                }
            ),
            None => String::new(),
        };
        let status = format!(
            "{saved}{watching}{run}SEED {} TICK {}",
            self.sim.seed(),
            self.sim.tick()
        );
        let keys = Keys {
            next_idle: view::settings::pretty(self.settings.key(Control::NextIdle)),
            pause: view::settings::pretty(self.settings.key(Control::Pause)),
        };
        let hint = self
            .hints
            .showing(self.sim.tick())
            .filter(|_| self.playback.is_none())
            .map(|h| h.text(&keys));
        let readout = self.show_perf.then(|| {
            self.meter
                .readout(self.fps, self.sim.world().len(), scene.sprites.len())
        });
        let hud = Hud::build(
            &self.atlas,
            &HudInput {
                sim: &self.sim,
                player: me,
                camera: &self.camera,
                selected: &selected,
                build_mode: self.build_mode,
                fps: self.fps,
                paused: self.clock.paused(),
                speed: self.clock.speed,
                status: &status,
                hover: self.input.cursor,
                banner,
                targeting: self.targeting.is_some(),
                defences: self.defences,
                ui_scale: self.ui_scale(),
                help: self.show_help,
                settings: &self.settings,
                notices: self.notices.shown(),
                hint: hint.as_deref(),
                narration: self
                    .narration
                    .as_ref()
                    .filter(|(line, at)| {
                        self.sim.tick() < at + NARRATION_TICKS.max(line.len() as u64 * 2)
                    })
                    .map(|(line, _)| line.as_str()),
                flash: self
                    .flash
                    .filter(|(at, _)| at.elapsed().as_millis() < FLASH_MS)
                    .map_or([false; 4], |(_, lacks)| lacks),
                perf: readout.as_ref(),
                fresh: &self.fresh,
            },
        );
        scene.ui.extend(hud.sprites.iter().cloned());
        scene.over.extend(hud.over.iter().cloned());
        self.hud = hud;

        // The match decided brings the results up once ([GD-WIN-01]), and
        // a replay's end does the same; the match is recorded then, so a
        // window closed on the results loses nothing. The pause menu and
        // the results are the shell's, over the HUD.
        let ended = if self.playback.is_some() {
            self.playback_over()
        } else {
            self.decided()
        };
        if self.results == ResultsState::Pending && ended {
            self.results = ResultsState::Shown;
            self.record_replay();
            // A campaign scenario won unlocks the next.
            if self.playback.is_none()
                && !self.playtest
                && self.sim.outcome() == Some(&sim::Outcome::Won)
            {
                if let Some(sc) = self.sim.scenario() {
                    if self.progress.won.insert(sc.id.clone()) {
                        if let Err(e) = self.progress.write(&self.progress_path) {
                            eprintln!("warning: progress not saved: {e}");
                        }
                    }
                }
            }
        }
        let input = self.shell_input();
        let overlay = if self.menu {
            Some(shell::pause_menu(
                &self.atlas,
                &input,
                self.decided(),
                self.confirm,
                self.saved_note().as_deref(),
                self.playback.is_some(),
                self.playtest,
            ))
        } else if self.results == ResultsState::Shown {
            Some(shell::results(&self.atlas, &input, &self.results_now()))
        } else {
            None
        };
        self.screen = match overlay {
            Some(o) => {
                scene.ui.extend(o.sprites.iter().cloned());
                o
            }
            None => Screen::default(),
        };

        self.count_frame(now);
        self.update_cursor();
        let rect = self.minimap_rect();
        if let Some(gpu) = &mut self.gpu {
            // Twice a second, or eight times while a mark flashes on it.
            let marks = self.feedback.minimap_marks(&self.sim, self.viewer);
            let every = if marks.is_empty() { 500 } else { 125 };
            if self.last_minimap.elapsed().as_millis() >= every {
                // With the new look's skin, in the world's haze and edged
                // (`docs/look/ui.md`).
                let m = Minimap::render_marked_in(
                    &self.sim,
                    self.viewer,
                    &marks,
                    self.settings.new_art,
                );
                gpu.renderer.upload_minimap(&gpu.device, &gpu.queue, &m);
                self.last_minimap = now;
            }
            // The fog changes only with the tick; nobody's eyes see it all.
            if self.last_fog_tick != Some(self.sim.tick()) {
                let map = self.sim.map();
                let lights = match self.viewer {
                    Some(p) => self.sim.fog(p).map(FogLights::from_fog),
                    None => Some(FogLights::lit(map.width(), map.height())),
                };
                if let Some(lights) = lights {
                    gpu.renderer.upload_fog(&gpu.device, &gpu.queue, &lights);
                    self.last_fog_tick = Some(self.sim.tick());
                }
            }
            gpu.render(&self.camera, &scene, Some(rect));
        }
        self.scene = scene;
    }

    /// The title and the setup screen: no world, a backdrop and buttons,
    /// and on the setup screen the seed's map as the minimap will show it.
    fn frame_shell(&mut self, now: Instant, dt: f32) {
        self.hear_title();
        // The title, the campaigns and a briefing stand over the diorama.
        // With the new art on, the setup, load, replays, settings and
        // editor's front door stand over it too, dimmed by the skin.
        let behind = matches!(
            self.shell,
            Shell::Title | Shell::Campaigns | Shell::Briefing
        ) || (self.art.is_some()
            && matches!(
                self.shell,
                Shell::Setup | Shell::Load | Shell::Replays | Shell::Settings | Shell::EditorStart
            ));
        if behind && self.diorama.is_none() {
            match view::diorama::Diorama::new() {
                Ok(d) => {
                    self.diorama_scenery =
                        view::scenery::Scenery::new(d.sim().map(), d.sim().seed(), &self.atlas);
                    self.diorama = Some(d);
                }
                Err(e) => eprintln!("warning: the menu diorama: {e}"),
            }
        }
        let behind = behind && self.diorama.is_some();
        // The diorama's buildings and units: any atlas holding its
        // architectures and the kinds in its world will do, so coming back
        // from a match keeps the match's rather than loading again with
        // nothing to cover it (the first architecture, which its sides
        // build in, is always there).
        if let Some(want) = self
            .diorama
            .as_ref()
            .filter(|_| behind)
            .map(|d| Loadout::of_world(d.sim()))
        {
            if self.art.is_some_and(|have| !have.covers(want)) {
                self.ensure_art(want);
            }
        }
        let mut input = self.shell_input();
        input.world_behind = behind;
        let screen = match self.shell {
            Shell::Title => shell::title(&self.atlas, &input),
            Shell::Load => shell::load_screen(
                &self.atlas,
                &input,
                &rows_for(&self.saves),
                self.load_error.as_deref(),
                false,
            ),
            Shell::Replays => shell::load_screen(
                &self.atlas,
                &input,
                &rows_for(&self.replays),
                self.load_error.as_deref(),
                true,
            ),
            Shell::Settings => shell::settings_screen(
                &self.atlas,
                &input,
                &self.settings,
                self.settings_page,
                self.capturing,
                self.settings_error.as_deref(),
            ),
            Shell::Campaigns => shell::campaigns_screen(
                &self.atlas,
                &input,
                &self.campaign_entries(),
                self.campaign_error.as_deref(),
            ),
            Shell::EditorStart => {
                let rows: Vec<LoadRow> = self.editor_files.iter().map(|(r, _)| r.clone()).collect();
                view::editor::editor_start(&self.atlas, &input, &rows, self.editor_error.as_deref())
            }
            Shell::Briefing => match self.briefing_now() {
                Some(b) => shell::briefing_screen(&self.atlas, &input, &b),
                None => {
                    shell::campaigns_screen(&self.atlas, &input, &self.campaign_entries(), None)
                }
            },
            _ => shell::setup(
                &self.atlas,
                &input,
                &self.setup,
                self.setup_error.as_deref(),
            ),
        };
        let mut camera = None;
        let mut sprites = Vec::new();
        let time = self.render_time();
        if let Some(d) = self.diorama.as_mut().filter(|_| behind) {
            d.advance(dt);
            let cam = d.camera(self.camera.viewport, self.camera.dpi);
            let mut scene = d.scene(&self.atlas, time);
            self.diorama_scenery
                .decorate(&mut scene, d.sim(), None, Some(&cam));
            sprites = scene.sprites;
            camera = Some(cam);
            if let Some(gpu) = &mut self.gpu {
                // Its ground once, and everything in sight; the match puts
                // its own back when it starts.
                if !self.diorama_shown {
                    gpu.upload_map(d.sim().map());
                    let map = d.sim().map();
                    let lit = FogLights::lit(map.width(), map.height());
                    gpu.renderer.upload_fog(&gpu.device, &gpu.queue, &lit);
                    self.diorama_shown = true;
                    self.last_fog_tick = None;
                }
            }
        }
        let scene = Scene {
            sprites,
            ui: screen.sprites.clone(),
            over: Vec::new(),
        };
        self.hud = Hud::default();
        self.count_frame(now);
        self.update_cursor();
        if let Some(gpu) = &mut self.gpu {
            if self.minimap_dirty {
                let m = Minimap::render(&self.sim);
                gpu.renderer.upload_minimap(&gpu.device, &gpu.queue, &m);
                self.minimap_dirty = false;
            }
            gpu.render(
                camera.as_ref().unwrap_or(&self.camera),
                &scene,
                screen.preview,
            );
        }
        self.screen = screen;
        self.scene = scene;
    }

    /// The frame counter and the window title, twice a second.
    fn count_frame(&mut self, now: Instant) {
        self.frames += 1;
        if self.last_title.elapsed().as_secs_f32() >= 0.5 {
            self.fps = self.frames as f32 / self.last_title.elapsed().as_secs_f32();
            self.frames = 0;
            self.last_title = now;
            self.update_title();
        }
    }

    /// "SAVED ..." while it is fresh.
    fn saved_note(&self) -> Option<String> {
        self.saved
            .as_ref()
            .filter(|(at, _)| at.elapsed().as_millis() < SAVED_NOTE_MS)
            .map(|(_, note)| note.clone())
    }

    /// Writes the match as it stands to the saves directory and notes
    /// the outcome for the menu and the status line. A replay is not
    /// saved: it is a recording already.
    fn save_game(&mut self) {
        if self.playback.is_some() {
            return;
        }
        let now = now_secs();
        let view = save::View {
            focus: self.camera.focus,
            zoom_index: self.camera.zoom_index,
        };
        let file = save::Save::new(&self.sim, &self.opponents, view, now);
        let note = match save::write(&self.saves_dir, &file) {
            Ok(path) => format!(
                "SAVED {}",
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("?")
                    .to_uppercase()
            ),
            Err(e) => format!("SAVE FAILED: {e}").to_uppercase(),
        };
        self.saved = Some((Instant::now(), note));
    }

    /// Opens the load screen on what the saves directory holds.
    fn open_load(&mut self) {
        self.saves = save::list(&self.saves_dir);
        self.load_error = None;
        self.shell = Shell::Load;
    }

    /// Loads the save on a row of the load screen, or says why not.
    fn load_game(&mut self, row: usize) {
        let Some(entry) = self.saves.get(row) else {
            return;
        };
        match save::read(&entry.path) {
            Ok(file) => self.resume(file),
            Err(e) => self.load_error = Some(e.to_string()),
        }
    }

    /// Resumes a loaded match: its world, its opponents mid-thought, and
    /// the camera where it was.
    fn resume(&mut self, file: save::Save) {
        self.sim = file.sim;
        self.opponents = file.opponents;
        self.playback = None;
        self.enter_match();
        self.camera.focus = file.view.focus;
        self.camera.set_zoom_index(file.view.zoom_index);
        self.camera.clamp();
    }

    /// Opens the replay screen on what the recordings directory holds.
    fn open_replays(&mut self) {
        self.replays = save::replays::list(&self.replays_dir);
        self.load_error = None;
        self.shell = Shell::Replays;
    }

    /// Watches the recording on a row of the replay screen, from tick 0
    /// through the player's own eyes, or says why not.
    fn watch_replay(&mut self, row: usize) {
        let Some(entry) = self.replays.get(row) else {
            return;
        };
        match save::replays::read(&entry.path) {
            Ok(replay) => {
                self.sim = Simulation::new(replay.seed, replay.config.clone());
                self.opponents.clear();
                self.playback = Some(Playback { replay, next: 0 });
                self.enter_match();
            }
            Err(e) => self.load_error = Some(e.to_string()),
        }
    }

    /// Records the match so far (`TA-DET-05`): the log the simulation
    /// carries, under a name for when the match started and how far it
    /// got, replacing this match's earlier recording. A replay being
    /// watched is not recorded again.
    fn record_replay(&mut self) {
        if self.playback.is_some() || self.playtest || self.sim.tick() == 0 {
            return;
        }
        let replay = self.sim.replay();
        match save::replays::write(&self.replays_dir, &replay, self.match_started) {
            Ok(path) => {
                if let Some(old) = self.recording.replace(path.clone()) {
                    if old != path {
                        let _ = std::fs::remove_file(old);
                    }
                }
            }
            Err(e) => eprintln!("warning: the match was not recorded: {e}"),
        }
    }

    /// Whether the shell has something over the world that takes the
    /// input: the pause menu or the results.
    fn overlay(&self) -> bool {
        self.menu || self.results == ResultsState::Shown
    }

    /// The match is decided for the player: won, lost, or resigned.
    fn decided(&self) -> bool {
        // A scenario's verdict is its own, given once a second
        // (`GD-CAMP-02`); a resignation is taken at once.
        if self.sim.scenario().is_some() {
            return self.sim.over() || self.sim.player(ME).is_some_and(|p| p.resigned);
        }
        self.sim.over() || !self.sim.standing(ME)
    }

    fn shell_input(&self) -> ShellInput {
        ShellInput {
            viewport: self.camera.viewport,
            ui_scale: self.ui_scale(),
            hover: self.input.cursor,
            world_behind: false,
        }
    }

    /// The results as they stand: who won, why, and every side's score;
    /// or where a replay's recording ends.
    fn results_now(&self) -> Results {
        let won = self.sim.winner() == Some(ME);
        let resigned = self.sim.player(ME).is_some_and(|p| p.resigned);
        let scenario = self.sim.scenario().filter(|_| self.playback.is_none());
        let (heading, why) = match &self.playback {
            Some(p) => (
                "REPLAY OVER",
                format!("THE RECORDING ENDS AT {}", save::clock(p.replay.ticks)),
            ),
            // A scenario says how it ended (`GD-CAMP-02`).
            None if scenario.is_some() => match self.sim.outcome() {
                Some(sim::Outcome::Won) => ("VICTORY", "EVERY OBJECTIVE IS DONE".to_string()),
                Some(sim::Outcome::Lost(why)) => ("DEFEAT", why.to_uppercase()),
                None if resigned => ("DEFEAT", "YOU RESIGNED".to_string()),
                None => ("UNDECIDED", "THE SCENARIO GOES ON".to_string()),
            },
            None if won => (
                "VICTORY",
                match self.sim.victory() {
                    Some((_, sim::Victory::Wonder)) => "YOUR WONDER STOOD TEN MINUTES",
                    Some((_, sim::Victory::Relics)) => "YOU HELD EVERY RELIC TEN MINUTES",
                    _ => "EVERY OTHER SIDE IS OUT",
                }
                .to_string(),
            ),
            None if resigned => ("DEFEAT", "YOU RESIGNED".to_string()),
            None if matches!(self.sim.victory(), Some((_, sim::Victory::Wonder))) => (
                "DEFEAT",
                "ANOTHER SIDE'S WONDER STOOD TEN MINUTES".to_string(),
            ),
            None if matches!(self.sim.victory(), Some((_, sim::Victory::Relics))) => (
                "DEFEAT",
                "ANOTHER SIDE HELD EVERY RELIC TEN MINUTES".to_string(),
            ),
            None if !self.sim.standing(ME) => ("DEFEAT", "NOTHING LEFT TO FIGHT WITH".to_string()),
            None => ("DEFEAT", "ANOTHER SIDE WON".to_string()),
        };
        let sides = (0..self.sim.players().len() as u8)
            .map(|p| Side {
                player: p,
                name: if self.playback.is_some() {
                    format!("PLAYER {}", p + 1)
                } else if let Some(side) = scenario.and_then(|sc| sc.sides.get(p as usize)) {
                    side.name.to_uppercase()
                } else if p == ME {
                    "YOU".to_string()
                } else {
                    self.opponents
                        .iter()
                        .find(|o| o.player() == p)
                        .map_or("PLAYER".to_string(), |o| {
                            o.difficulty().name().to_uppercase()
                        })
                },
                score: self.sim.score(p),
                standing: self.sim.standing(p),
            })
            .collect();
        let at = self.current_scenario();
        Results {
            heading: heading.to_string(),
            why,
            sides,
            scenario: scenario.map(|_| shell::ScenarioEnd {
                won: self.sim.outcome() == Some(&sim::Outcome::Won),
                playtest: self.playtest,
                next: !self.playtest
                    && at.is_some_and(|(c, s)| {
                        self.campaigns
                            .get(c)
                            .is_some_and(|camp| s + 1 < camp.scenarios.len())
                    }),
            }),
        }
    }

    /// A click on a shell screen or overlay: the enabled button under it.
    fn shell_click(&mut self, px: f32, py: f32) {
        if let Some(b) = self
            .screen
            .buttons
            .iter()
            .find(|b| b.contains(px, py))
            .cloned()
        {
            if b.enabled {
                self.cue(Cue::Click, None);
                self.shell_action(b.action);
            }
        }
    }

    fn shell_action(&mut self, action: ShellAction) {
        match action {
            ShellAction::NewGame => {
                self.shell = Shell::Setup;
                self.preview();
            }
            ShellAction::LoadGame => self.open_load(),
            ShellAction::Load(row) => self.load_game(row),
            ShellAction::Save => self.save_game(),
            ShellAction::WatchReplay => self.open_replays(),
            ShellAction::Watch(row) => self.watch_replay(row),
            ShellAction::Settings => {
                self.shell = Shell::Settings;
                self.settings_page = SettingsPage::Keys;
                self.capturing = None;
                self.settings_error = None;
            }
            ShellAction::SettingsPage(page) => {
                self.settings_page = page;
                self.capturing = None;
                self.settings_error = None;
            }
            ShellAction::RebindLetter(letter) => {
                self.capturing = Some(Capture::Letter(letter));
                self.settings_error = None;
            }
            ShellAction::SettingScale(delta) => {
                self.settings.cycle_scale(delta);
                self.apply_and_save_settings();
            }
            ShellAction::Volume(bus, steps) => {
                self.settings.step_volume(bus, steps);
                self.apply_and_save_settings();
            }
            ShellAction::ToggleHints => {
                self.settings.hints = !self.settings.hints;
                self.apply_and_save_settings();
            }
            ShellAction::PlayerSymbols(delta) => {
                self.settings.player_symbols = self.settings.player_symbols.step(delta);
                self.apply_and_save_settings();
            }
            // Kept now, drawn from the next start: the atlas is rebuilt for
            // each match, but with the art the game started with (`App::art`).
            ShellAction::ToggleNewArt => {
                self.settings.new_art = !self.settings.new_art;
                self.apply_and_save_settings();
            }
            // At once: the renderer draws the next frame without it.
            ShellAction::ToggleAtmosphere => {
                self.settings.atmosphere = !self.settings.atmosphere;
                self.apply_and_save_settings();
            }
            ShellAction::ToggleEdgeScroll => {
                self.settings.edge_scroll = !self.settings.edge_scroll;
                self.apply_and_save_settings();
            }
            ShellAction::ToggleFullscreen => {
                self.settings.fullscreen = !self.settings.fullscreen;
                self.apply_and_save_settings();
            }
            ShellAction::Rebind(control) => {
                self.capturing = Some(Capture::Control(control));
                self.settings_error = None;
            }
            ShellAction::ResetSettings => {
                self.settings.reset();
                self.capturing = None;
                self.settings_error = None;
                self.apply_and_save_settings();
            }
            ShellAction::Quit => self.quit = true,
            ShellAction::Adjust(field, delta) => {
                self.setup.adjust(field, delta);
                self.preview();
            }
            ShellAction::Shuffle => {
                self.setup.seed = random_seed();
                self.preview();
            }
            ShellAction::Start => self.start_match(),
            ShellAction::Back => self.shell = Shell::Title,
            ShellAction::Resume => self.close_menu(),
            // Ending a live match takes two clicks: the first arms the
            // button, the second is the deed.
            ShellAction::Resign if self.playback.is_some() => {}
            ShellAction::Resign => {
                if self.confirm == Some(ShellAction::Resign) {
                    self.issue(CommandKind::Resign);
                    self.close_menu();
                } else {
                    self.confirm = Some(ShellAction::Resign);
                }
            }
            ShellAction::QuitToTitle => {
                if self.decided()
                    || self.playback.is_some()
                    || self.confirm == Some(ShellAction::QuitToTitle)
                {
                    self.quit_to_title();
                } else {
                    self.confirm = Some(ShellAction::QuitToTitle);
                }
            }
            ShellAction::KeepWatching => self.results = ResultsState::Dismissed,
            ShellAction::Campaigns => {
                if self.shell == Shell::Match {
                    self.quit_to_title();
                }
                self.shell = Shell::Campaigns;
            }
            ShellAction::Brief(c, s) => {
                let open = self.campaigns.get(c).is_some_and(|camp| {
                    s < camp.scenarios.len() && self.progress.unlocked(camp, s)
                });
                if open {
                    self.briefing = Some((c, s));
                    self.shell = Shell::Briefing;
                }
            }
            ShellAction::Play => self.start_scenario(),
            ShellAction::Editor => {
                if self.playtest {
                    self.back_to_editor();
                } else {
                    self.open_editor_start();
                }
            }
            ShellAction::Edit(a) => self.editor_action(a, 1),
            ShellAction::Retry if self.playtest => self.start_playtest(),
            ShellAction::Retry => {
                if let Some(at) = self.current_scenario() {
                    self.quit_to_title();
                    self.briefing = Some(at);
                    self.start_scenario();
                }
            }
            ShellAction::NextScenario => {
                if let Some((c, s)) = self.current_scenario() {
                    let next = self
                        .campaigns
                        .get(c)
                        .is_some_and(|camp| s + 1 < camp.scenarios.len());
                    if next {
                        self.quit_to_title();
                        self.briefing = Some((c, s + 1));
                        self.shell = Shell::Briefing;
                    }
                }
            }
        }
    }

    /// Regenerates the setup screen's preview: the map the seed gives, as
    /// the minimap will show it. The engine's check runs here too, so
    /// START greys the moment a setup is refused.
    fn preview(&mut self) {
        self.setup_error = self.setup.validate().err().map(|e| e.to_string());
        self.sim = Simulation::new(self.setup.seed, self.setup.config());
        self.minimap_dirty = true;
    }

    /// Starts the match the setup describes: a fresh world, an opponent
    /// per non-human player seeded from the match, the camera on the
    /// player's start, and everything of the last match cleared.
    fn start_match(&mut self) {
        if let Err(e) = self.setup.validate() {
            self.setup_error = Some(e.to_string());
            return;
        }
        let seed = self.setup.seed;
        self.sim = Simulation::new(seed, self.setup.config());
        self.opponents = self
            .setup
            .opponents
            .iter()
            .enumerate()
            .map(|(i, d)| Opponent::new(i as u8 + 1, *d, seed))
            .collect();
        self.playback = None;
        self.enter_match();
    }

    /// Enters the match `self.sim` holds, new or loaded: the camera over
    /// the player's start, the clock fresh, and everything of the last
    /// match cleared.
    fn enter_match(&mut self) {
        self.hints.reset();
        self.narration = None;
        self.attacked_at = None;
        self.flash = None;
        let (viewport, dpi) = (self.camera.viewport, self.camera.dpi);
        let map = self.sim.map();
        self.camera = Camera::new(map.width(), map.height(), viewport);
        self.camera.dpi = dpi;
        if let Some(&(sx, sy)) = self.sim.starts().get(ME as usize) {
            self.camera.look_at_tile(sx as f32 + 0.5, sy as f32 + 0.5);
        }
        self.prev_pos = self.sim.world().pos.clone();
        self.feedback = view::feedback::CombatFeedback::default();
        self.clock = FixedClock::new(TICK_MS);
        self.selection = Selection::new();
        self.build_mode = None;
        self.targeting = None;
        self.defences = false;
        self.wall_from = None;
        self.alarm_at = None;
        self.show_help = false;
        self.cheat = None;
        // A loaded match is in the age it was left in: no celebration.
        self.last_age = self.sim.player(ME).map_or(Age::Stone, |p| p.age);
        self.age_up = None;
        self.last_click = None;
        self.last_fog_tick = None;
        self.last_minimap = Instant::now() - Duration::from_secs(10);
        self.menu = false;
        self.confirm = None;
        self.results = ResultsState::Pending;
        self.viewer = Some(ME);
        self.notices.clear();
        self.last_researched = self
            .sim
            .player(ME)
            .map_or_else(Vec::new, |p| p.researched.clone());
        self.fresh.clear();
        self.match_started = now_secs();
        self.recording = None;
        self.shell = Shell::Match;
        self.diorama_shown = false;
        // The buildings of the match's civilisations and the units they
        // can have (and any standing in its world), and no others.
        let want = self.match_loadout();
        self.ensure_art(want);
        self.scenery = view::scenery::Scenery::new(self.sim.map(), self.sim.seed(), &self.atlas);
        if let Some(gpu) = &mut self.gpu {
            gpu.upload_map(self.sim.map());
        }
    }

    /// Leaves the match for the title. The world stays until the next
    /// setup replaces it.
    fn quit_to_title(&mut self) {
        // A playtest goes back to the editor it came from.
        if self.playtest {
            self.back_to_editor();
            return;
        }
        self.record_replay();
        self.shell = Shell::Title;
        self.opponents.clear();
        self.playback = None;
        self.viewer = Some(ME);
        self.menu = false;
        self.confirm = None;
        self.build_mode = None;
        self.targeting = None;
        self.defences = false;
        self.wall_from = None;
    }

    /// Opens the pause menu. Menus pause (`docs/03` §1); a pause the
    /// player set before stays set after.
    fn open_menu(&mut self) {
        self.paused_before_menu = self.clock.paused();
        self.clock.set_paused(true);
        self.menu = true;
        self.confirm = None;
    }

    fn close_menu(&mut self) {
        self.menu = false;
        self.confirm = None;
        self.clock.set_paused(self.paused_before_menu);
    }

    /// The cursor tells you what a right-click will do.
    fn update_cursor(&self) {
        let Some(w) = &self.window else {
            return;
        };
        if self.shell != Shell::Match || self.overlay() {
            w.set_cursor(CursorIcon::Default);
            return;
        }
        let icon = match (self.build_mode, self.input.cursor) {
            (Some(_), _) => CursorIcon::Cell,
            (None, _) if self.targeting.is_some() => CursorIcon::Crosshair,
            (None, Some((px, py))) if !self.over_hud(px, py) => match self.hovered_target(px, py) {
                Some(Target::Gather) => CursorIcon::Grab,
                Some(Target::Assist) => CursorIcon::Pointer,
                // The spec's wrench; the system's nearest is the cross.
                Some(Target::Repair) => CursorIcon::Cell,
                Some(Target::Hunt) => CursorIcon::Crosshair,
                Some(Target::Attack) => CursorIcon::Crosshair,
                // The spec's convert cursor; the system's nearest is help.
                Some(Target::Convert) => CursorIcon::Help,
                Some(Target::Relic) => CursorIcon::Grab,
                Some(Target::Garrison) => CursorIcon::Copy,
                _ => CursorIcon::Default,
            },
            _ => CursorIcon::Default,
        };
        w.set_cursor(icon);
    }

    /// The selected priests a right-click on `id` sends with a relic order:
    /// all of them at a relic on the ground, those holding one at a Temple
    /// of ours.
    fn relic_carriers(&self, id: EntityId) -> Vec<EntityId> {
        let priests = self.selection.own_priests(&self.sim, ME);
        if self.sim.ground_relic(id).is_some() {
            priests
        } else if self.sim.relic_temple(id, ME).is_some() {
            priests
                .into_iter()
                .filter(|&p| self.sim.carried_relic(p).is_some())
                .collect()
        } else {
            Vec::new()
        }
    }

    /// What a right-click at a point would do with the current selection.
    fn hovered_target(&self, px: f32, py: f32) -> Option<Target> {
        let id = selection::pick(&self.scene, &self.atlas, &self.camera, &self.sim, px, py)?;
        let slot = self.sim.world().slot(id)?;
        let i = slot.index();
        let world = self.sim.world();
        let villagers = !self.selection.own_villagers(&self.sim, ME).is_empty();
        let gatherers = !self
            .selection
            .own_gatherers_for(&self.sim, ME, world.kind[i])
            .is_empty();
        if gatherers && gatherable_by_me(&self.sim, i) {
            return Some(Target::Gather);
        }
        if villagers && world.owner[i] == ME && world.construction[i].is_some() {
            return Some(Target::Assist);
        }
        if villagers && world.owner[i] == ME && self.sim.repairable(i) {
            return Some(Target::Repair);
        }
        if villagers && huntable_by_me(&self.sim, i) {
            return Some(Target::Hunt);
        }
        if enemy_of_me(&self.sim, i) && !self.selection.own_fighters(&self.sim, ME).is_empty() {
            return Some(Target::Attack);
        }
        if self.sim.convertible(id, ME).is_some()
            && !self.selection.own_priests(&self.sim, ME).is_empty()
        {
            return Some(Target::Convert);
        }
        if !self.relic_carriers(id).is_empty() {
            return Some(Target::Relic);
        }
        if shelter_of_me(&self.sim, i) && !self.selection.own_mobile(&self.sim, ME).is_empty() {
            return Some(Target::Garrison);
        }
        Some(Target::Other(id))
    }

    /// "12 PALISADE WALL 60 WOOD " while a run is being dragged, else nothing.
    fn run_status(&self) -> String {
        let (Some(kind), Some(from), Some(to)) =
            (self.build_mode, self.wall_from, self.hover_tile())
        else {
            return String::new();
        };
        let info = kinds::info(kind);
        let n = sim::nav::line_tiles(from, to)
            .into_iter()
            .filter(|(x, y)| self.placeable(kind, *x, *y))
            .count() as i32;
        let cost: Vec<String> = info
            .cost
            .iter()
            .enumerate()
            .filter(|(_, c)| **c > 0)
            .map(|(r, c)| {
                format!(
                    "{} {}",
                    c * n,
                    kinds::Resource::from_index(r).name().to_uppercase()
                )
            })
            .collect();
        format!("{n} {} {} ", info.name.to_uppercase(), cost.join(" "))
    }

    /// The wall run dragged from `from` to the cursor is placed: every
    /// tile the simulation accepts, the villagers sent to the first so they
    /// carry on along it (`UX-PLACE-03`).
    fn place_run(&mut self, kind: sim::KindId, from: (i32, i32)) {
        let Some(to) = self.hover_tile() else {
            return;
        };
        let mut ids = self.selection.own_villagers(&self.sim, ME);
        for (x, y) in sim::nav::line_tiles(from, to) {
            if self.placeable(kind, x, y) {
                self.issue(CommandKind::Build {
                    kind,
                    x,
                    y,
                    ids: std::mem::take(&mut ids),
                });
            }
        }
    }

    fn left_press(&mut self, px: f32, py: f32) {
        if self.shell == Shell::Editor {
            self.editor_press(px, py);
            return;
        }
        // A shell screen or overlay takes the click; the world gets none.
        if self.shell != Shell::Match || self.overlay() {
            self.shell_click(px, py);
            return;
        }
        // The minimap is drawn above the HUD. Its whole diamond must also
        // win hit-testing, including while placing a building.
        let (mm, map) = (self.minimap_rect(), self.map_size());
        if self.input.left_pressed(&mut self.camera, mm, map, px, py) {
            return;
        }
        // A notice on the stack is clicked to look where it points.
        if let Some(b) = self
            .hud
            .buttons
            .iter()
            .find(|b| matches!(b.action, Action::Jump(_)) && b.contains(px, py))
            .cloned()
        {
            self.do_action(b.action);
            return;
        }
        // HUD buttons first. A replay's panels are looked at, not used.
        if self.over_hud(px, py) {
            if let Some(b) = self
                .hud
                .buttons
                .iter()
                .find(|b| b.contains(px, py))
                .cloned()
            {
                if b.enabled && self.playback.is_none() {
                    self.do_action(b.action);
                } else if self.playback.is_none() {
                    // A greyed button buzzes: the refusal is heard as well
                    // as read (`docs/03` §8). Short of a resource, the bar
                    // flashes it and the line says so (`docs/03` §6.3).
                    if b.lacks.iter().any(|l| *l) {
                        self.flash = Some((Instant::now(), b.lacks));
                        self.cue(Cue::Poor, None);
                    } else {
                        self.cue(Cue::Invalid, None);
                    }
                }
            }
            return;
        }
        if let Some(kind) = self.build_mode {
            if let Some((x, y)) = self.hover_tile() {
                if kinds::is_wall(kind) {
                    // A wall is dragged: the run is placed on release.
                    self.wall_from = Some((x, y));
                } else if self.placeable(kind, x, y) {
                    let ids = self.selection.own_villagers(&self.sim, ME);
                    self.issue(CommandKind::Build { kind, x, y, ids });
                    if !self.modifiers.shift_key() {
                        self.build_mode = None;
                    }
                }
            }
            return;
        }
        if let Some(what) = self.targeting {
            let target = self.world_point(px, py);
            let ids = self.selection.own_mobile(&self.sim, ME);
            if !ids.is_empty() {
                self.issue(match what {
                    Targeting::AttackMove => CommandKind::AttackMove { ids, target },
                    Targeting::Patrol => CommandKind::Patrol { ids, target },
                });
            }
            if !self.modifiers.shift_key() {
                self.targeting = None;
            }
            return;
        }
        self.selection.drag_from = Some((px, py));
    }

    fn left_release(&mut self, px: f32, py: f32) {
        self.input.scrubbing = false;
        if self.shell == Shell::Editor {
            self.editor_release(px, py);
            return;
        }
        if self.shell != Shell::Match || self.overlay() {
            self.selection.drag_from = None;
            return;
        }
        if let (Some(kind), Some(from)) = (self.build_mode, self.wall_from.take()) {
            self.place_run(kind, from);
            if !self.modifiers.shift_key() {
                self.build_mode = None;
            }
            return;
        }
        let Some(from) = self.selection.drag_from.take() else {
            return;
        };
        let shift = self.modifiers.shift_key();
        let thr = DRAG_THRESHOLD * self.camera.dpi;
        if (from.0 - px).abs() > thr || (from.1 - py).abs() > thr {
            let ids = selection::band_box(&self.sim, &self.camera, ME, from, (px, py));
            if shift {
                self.selection.extend(ids);
            } else {
                self.selection.set(ids);
            }
            self.selection_sound();
            return;
        }
        // A click.
        let picked = selection::pick(&self.scene, &self.atlas, &self.camera, &self.sim, px, py);
        match picked {
            Some(id) => {
                let now = Instant::now();
                let double = matches!(self.last_click, Some((t, last)) if last == id && now.duration_since(t) < DOUBLE_CLICK);
                self.last_click = Some((now, id));
                if double {
                    let slot = self.sim.world().slot(id).unwrap();
                    let i = slot.index();
                    if self.sim.world().owner[i] == ME {
                        let kind = self.sim.world().kind[i];
                        let same =
                            selection::same_kind_on_screen(&self.sim, &self.camera, ME, kind);
                        self.selection.set(same);
                        self.selection_sound();
                        return;
                    }
                }
                if shift {
                    self.selection.toggle(id);
                } else {
                    self.selection.set(vec![id]);
                }
                self.selection_sound();
            }
            None => {
                if !shift {
                    self.selection.set(vec![]);
                }
            }
        }
    }

    fn right_press(&mut self, px: f32, py: f32) {
        if self.shell == Shell::Editor {
            self.editor_right(px, py);
            return;
        }
        if self.shell != Shell::Match || self.overlay() || self.playback.is_some() {
            return;
        }
        if self.build_mode.is_some() || self.targeting.is_some() || self.defences {
            self.build_mode = None;
            self.wall_from = None;
            self.targeting = None;
            self.defences = false;
            return;
        }
        let minimap_uv = self.minimap_rect().to_uv(px, py);
        if minimap_uv.is_none() && self.over_hud(px, py) {
            return;
        }
        // Minimap right-click: move there.
        let target_world = match minimap_uv {
            Some((u, v)) => {
                let (w, h) = self.map_size();
                (u * w as f32, v * h as f32)
            }
            None => self.camera.window_to_world(px, py),
        };
        let target = Vec2Fx::new(
            sim::Fx::from_ratio((target_world.0 * 1000.0) as i32, 1000),
            sim::Fx::from_ratio((target_world.1 * 1000.0) as i32, 1000),
        );
        let mobile = self.selection.own_mobile(&self.sim, ME);
        let villagers = self.selection.own_villagers(&self.sim, ME);
        let trainer = self.selection.own_trainer(&self.sim, ME);

        // Contextual: something under the cursor?
        let picked = if minimap_uv.is_some() {
            None
        } else {
            selection::pick(&self.scene, &self.atlas, &self.camera, &self.sim, px, py)
        };
        if let Some(id) = picked {
            let slot = self.sim.world().slot(id).unwrap();
            let i = slot.index();
            let world = self.sim.world();
            let gatherable = gatherable_by_me(&self.sim, i);
            let site = world.owner[i] == ME && world.construction[i].is_some();
            // Soldiers fight it; priests convert it, if it is a unit
            // (`GD-PRIEST-01`). One command: the simulation sorts them.
            let mut fighters = self.selection.own_fighters(&self.sim, ME);
            if self.sim.convertible(id, ME).is_some() {
                fighters.extend(self.selection.own_priests(&self.sim, ME));
            }
            if !fighters.is_empty() && enemy_of_me(&self.sim, i) {
                self.issue(CommandKind::Attack {
                    ids: fighters,
                    target: id,
                });
                return;
            }
            // A relic: the selected priests fetch it; a Temple of ours:
            // those with a relic take it in (`GD-WIN-03`).
            let carriers = self.relic_carriers(id);
            if !carriers.is_empty() {
                self.issue(CommandKind::Relic {
                    ids: carriers,
                    target: id,
                });
                return;
            }
            // Trade boats to another side's Dock: trade there
            // (`GD-NAVAL-04`).
            let traders = self.selection.own_kind(&self.sim, ME, kinds::TRADE_BOAT);
            if !traders.is_empty() && self.sim.market_for(id, ME).is_some() {
                self.issue(CommandKind::Trade {
                    ids: traders,
                    dock: id,
                });
                return;
            }
            if !mobile.is_empty() && shelter_of_me(&self.sim, i) {
                self.issue(CommandKind::Garrison {
                    ids: mobile,
                    building: id,
                });
                return;
            }
            // Villagers on the land's nodes, fishing boats on fish.
            let gatherers = self
                .selection
                .own_gatherers_for(&self.sim, ME, world.kind[i]);
            if !gatherers.is_empty() && gatherable {
                self.issue(CommandKind::Gather {
                    ids: gatherers,
                    node: id,
                });
                return;
            }
            // An animal: hunt it, and gather the carcass after
            // (`GD-ECON-06`).
            if !villagers.is_empty() && huntable_by_me(&self.sim, i) {
                self.issue(CommandKind::Attack {
                    ids: villagers,
                    target: id,
                });
                return;
            }
            if !villagers.is_empty() && site {
                self.issue(CommandKind::Assist {
                    ids: villagers,
                    site: id,
                });
                return;
            }
            // A damaged building of the player's: repair it (`UX-CMD-01`,
            // `GD-BUILD-02`).
            if !villagers.is_empty() && world.owner[i] == ME && self.sim.repairable(i) {
                self.issue(CommandKind::Repair {
                    ids: villagers,
                    building: id,
                });
                return;
            }
            if mobile.is_empty() {
                if let Some(b) = trainer {
                    let rally = if gatherable || site {
                        Rally::Entity(id)
                    } else {
                        Rally::Point(target)
                    };
                    self.issue(CommandKind::SetRally { building: b, rally });
                }
                return;
            }
        }
        // A transport with passengers, sent onto land, sails there and
        // puts them ashore (`GD-NAVAL-03`); everything else goes.
        let tile = sim::nav::tile_of(target);
        let ashore = minimap_uv.is_none() && self.sim.nav().passable(tile.0, tile.1);
        let (landing, mobile): (Vec<EntityId>, Vec<EntityId>) =
            mobile.into_iter().partition(|&id| {
                ashore
                    && self.sim.world().slot(id).is_some_and(|s| {
                        kinds::info(self.sim.world().kind[s.index()]).naval
                            && kinds::garrisons(self.sim.world().kind[s.index()])
                    })
                    && !self.sim.garrison_of(id).is_empty()
            });
        if !landing.is_empty() {
            self.issue(CommandKind::Unload {
                ids: landing,
                target,
            });
        }
        if !mobile.is_empty() {
            self.issue(CommandKind::Move {
                ids: mobile,
                target,
            });
        } else if let Some(b) = trainer {
            self.issue(CommandKind::SetRally {
                building: b,
                rally: Rally::Point(target),
            });
        }
    }

    fn do_action(&mut self, action: Action) {
        // A button answers as it is pressed (`UX-AUDIO-01`), from the
        // panel or its key alike.
        self.cue(Cue::Click, None);
        match action {
            Action::Jump(row) => {
                if let Some((x, y)) = self.notices.shown().get(row).and_then(|n| n.tile) {
                    self.camera.look_at_tile(x, y);
                }
            }
            Action::Build(kind) => {
                if !self.selection.own_villagers(&self.sim, ME).is_empty() {
                    self.build_mode = Some(kind);
                    self.defences = false;
                }
            }
            Action::Defences => self.defences = true,
            Action::Ungarrison(slot) => {
                let building = {
                    let world = self.sim.world();
                    world
                        .slots()
                        .find(|s| s.index() as u32 == slot)
                        .map(|s| world.id_at(s))
                };
                if let Some(building) = building {
                    self.issue(CommandKind::Ungarrison { building });
                }
            }
            Action::Train(kind) => {
                if let Some(b) = self.selection.own_trainer_of(&self.sim, ME, kind) {
                    self.issue(CommandKind::Train { building: b, kind });
                }
            }
            Action::CancelTrain(building) => {
                self.issue(CommandKind::CancelTrain { building });
            }
            Action::Stop => {
                let ids = self.selection.own_mobile(&self.sim, ME);
                if !ids.is_empty() {
                    self.issue(CommandKind::Stop { ids });
                }
            }
            Action::Cancel => {
                self.build_mode = None;
                self.wall_from = None;
                self.targeting = None;
                self.defences = false;
            }
            Action::AttackMove => self.targeting = Some(Targeting::AttackMove),
            Action::Patrol => self.targeting = Some(Targeting::Patrol),
            Action::Stance(stance) => {
                let ids = self.selection.own_mobile(&self.sim, ME);
                if !ids.is_empty() {
                    self.issue(CommandKind::SetStance { ids, stance });
                }
            }
            Action::Formation(formation) => {
                let ids = self.selection.own_mobile(&self.sim, ME);
                if !ids.is_empty() {
                    self.issue(CommandKind::SetFormation { ids, formation });
                }
            }
            Action::Research(t) => {
                let Some(info) = tech::info(t) else {
                    return;
                };
                if let Some(b) = self.selection.own_building(&self.sim, ME, info.building) {
                    self.issue(CommandKind::Research {
                        building: b,
                        tech: t,
                    });
                }
            }
            Action::ToggleFarmReseed => {
                // The selected farms, all to the opposite of the first's.
                let farms: Vec<EntityId> = self
                    .selection
                    .ids
                    .iter()
                    .copied()
                    .filter(|id| {
                        let w = self.sim.world();
                        w.slot(*id).is_some_and(|s| {
                            w.owner[s.index()] == ME && w.kind[s.index()] == kinds::FARM
                        })
                    })
                    .collect();
                if let (Some(first), Some(pl)) = (farms.first(), self.sim.player(ME)) {
                    let enabled = !pl.farm_reseeds(*first);
                    self.issue(CommandKind::SetFarmReseed { farms, enabled });
                }
            }
            Action::ToggleReseed => {
                let on = self.sim.player(ME).is_some_and(|p| p.auto_reseed);
                self.issue(CommandKind::SetAutoReseed { enabled: !on });
            }
        }
    }

    /// Presses the enabled command button carrying this hotkey, if any. The
    /// HUD decides which keys mean what for the current selection, so the
    /// app does not keep a second copy of that table.
    fn hotkey(&mut self, ch: char) -> bool {
        let Some(b) = self
            .hud
            .buttons
            .iter()
            .find(|b| b.hotkey == ch && b.enabled)
            .cloned()
        else {
            return false;
        };
        self.do_action(b.action);
        true
    }

    /// Shared by the native event handler and headless input tests.
    /// Returns true only when the caller should close the window.
    fn keyboard_input(&mut self, code: KeyCode, state: ElementState, repeat: bool) -> bool {
        match state {
            // While a code is typed its letters are text, not keys held
            // to pan the camera.
            ElementState::Pressed if self.cheat.is_some() || self.editor_typing() => {
                if !repeat || code == KeyCode::Backspace {
                    return self.key(code);
                }
            }
            ElementState::Pressed => {
                self.input.held.insert(code);
                if !repeat {
                    return self.key(code);
                }
            }
            ElementState::Released => {
                self.input.held.remove(&code);
            }
        }
        false
    }

    fn key(&mut self, code: KeyCode) -> bool {
        // The shell's screens take every key; the world gets none.
        match self.shell {
            Shell::Title => {
                match code {
                    KeyCode::Enter | KeyCode::NumpadEnter => {
                        self.shell_action(ShellAction::NewGame)
                    }
                    KeyCode::Escape => self.shell_action(ShellAction::Quit),
                    _ => {}
                }
                return self.quit;
            }
            Shell::Setup => {
                match code {
                    KeyCode::Enter | KeyCode::NumpadEnter => self.shell_action(ShellAction::Start),
                    KeyCode::Escape => self.shell_action(ShellAction::Back),
                    _ => {}
                }
                return false;
            }
            Shell::Load => {
                match code {
                    KeyCode::Enter | KeyCode::NumpadEnter => {
                        self.shell_action(ShellAction::Load(0))
                    }
                    KeyCode::Escape => self.shell_action(ShellAction::Back),
                    _ => {}
                }
                return false;
            }
            Shell::Replays => {
                match code {
                    KeyCode::Enter | KeyCode::NumpadEnter => {
                        self.shell_action(ShellAction::Watch(0))
                    }
                    KeyCode::Escape => self.shell_action(ShellAction::Back),
                    _ => {}
                }
                return false;
            }
            Shell::Campaigns | Shell::EditorStart => {
                if code == KeyCode::Escape {
                    self.shell_action(ShellAction::Back);
                }
                return false;
            }
            Shell::Editor => {
                self.editor_key(code);
                return false;
            }
            Shell::Briefing => {
                match code {
                    KeyCode::Enter | KeyCode::NumpadEnter => self.shell_action(ShellAction::Play),
                    KeyCode::Escape => self.shell_action(ShellAction::Campaigns),
                    _ => {}
                }
                return false;
            }
            Shell::Settings => {
                match (self.capturing, code) {
                    (Some(_), KeyCode::Escape) => self.capturing = None,
                    (Some(what), code) => self.capture_key(what, code),
                    (None, KeyCode::Escape) => self.shell_action(ShellAction::Back),
                    _ => {}
                }
                return false;
            }
            Shell::Match => {}
        }
        if self.menu {
            if code == KeyCode::Escape {
                self.close_menu();
            }
            return false;
        }
        if self.results == ResultsState::Shown {
            if code == KeyCode::Escape {
                self.results = ResultsState::Dismissed;
            }
            return false;
        }
        // A cheat code (`GD-CHEAT-01`): Enter opens the line, Enter again
        // gives what the code names, Escape closes it. Not in a replay:
        // a replay takes no orders.
        if let Some(line) = &mut self.cheat {
            match code {
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    let line = self.cheat.take().unwrap_or_default();
                    self.enter_cheat(&line);
                }
                KeyCode::Escape => self.cheat = None,
                KeyCode::Backspace => {
                    line.pop();
                }
                code => {
                    if let Some(c) = cheats::typed(code) {
                        if line.len() < cheats::MAX_LEN {
                            line.push(c);
                        }
                    }
                }
            }
            return false;
        }
        if matches!(code, KeyCode::Enter | KeyCode::NumpadEnter) && self.playback.is_none() {
            self.cheat = Some(String::new());
            self.input.held.clear();
            return false;
        }
        // Camera movement is handled through held keys, regardless of the
        // selection. Never let a pan key also dispatch a command.
        if self.input.is_pan_key(code) {
            return false;
        }
        // The performance readout is a meter, not a control: `F4` unless
        // the player has bound `F4` to something.
        if code == KeyCode::F4
            && self.settings.control("F4").is_none()
            && self.settings.letter_for("F4").is_none()
        {
            self.show_perf = !self.show_perf;
            return false;
        }
        let ctrl = self.modifiers.control_key();
        let digit = match code {
            KeyCode::Digit0 => Some(0),
            KeyCode::Digit1 => Some(1),
            KeyCode::Digit2 => Some(2),
            KeyCode::Digit3 => Some(3),
            KeyCode::Digit4 => Some(4),
            KeyCode::Digit5 => Some(5),
            KeyCode::Digit6 => Some(6),
            KeyCode::Digit7 => Some(7),
            KeyCode::Digit8 => Some(8),
            KeyCode::Digit9 => Some(9),
            _ => None,
        };
        if let Some(d) = digit {
            if ctrl {
                self.selection.groups[d] = self.selection.ids.clone();
            } else if !self.selection.groups[d].is_empty() {
                let g = self.selection.groups[d].clone();
                self.selection.set(g);
                self.selection_sound();
            }
            return false;
        }
        // The general keys are the player's bindings (`GD-A11Y-02`); a few
        // fixed aliases keep the keypad and `?` working.
        let control = self.settings.control(&keys::name(code)).or(match code {
            KeyCode::Slash => Some(Control::Help),
            KeyCode::NumpadAdd => Some(Control::ZoomIn),
            KeyCode::NumpadSubtract => Some(Control::ZoomOut),
            _ => None,
        });
        match control {
            Some(Control::Help) => self.show_help = !self.show_help,
            Some(Control::QuickSave) => self.save_game(),
            Some(Control::Pause) => {
                let p = !self.clock.paused();
                self.clock.set_paused(p);
            }
            Some(Control::Faster) => {
                self.clock.speed = (self.clock.speed * 2.0).min(self.max_speed())
            }
            Some(Control::Slower) => self.clock.speed = (self.clock.speed / 2.0).max(0.25),
            Some(Control::ZoomIn) => self.camera.zoom_step(1),
            Some(Control::ZoomOut) => self.camera.zoom_step(-1),
            Some(Control::HudSize) => {
                self.settings.cycle_scale(1);
                self.apply_and_save_settings();
            }
            Some(Control::EdgeScroll) => {
                self.settings.edge_scroll = !self.settings.edge_scroll;
                self.apply_and_save_settings();
            }
            Some(Control::Home) => {
                if let Some(&(sx, sy)) = self.sim.starts().get(ME as usize) {
                    self.camera.look_at_tile(sx as f32 + 0.5, sy as f32 + 0.5);
                }
            }
            Some(control @ (Control::NextIdle | Control::NextIdleSoldier)) => {
                let next = if control == Control::NextIdle {
                    self.selection.next_idle(&self.sim, ME)
                } else {
                    self.selection.next_idle_soldier(&self.sim, ME)
                };
                if let Some(id) = next {
                    let i = self.sim.world().slot(id).unwrap().index();
                    let p = self.sim.world().pos[i];
                    self.camera
                        .look_at_tile(view::fx_to_f32(p.x), view::fx_to_f32(p.y));
                    self.selection_sound();
                }
            }
            Some(Control::Eyes) if self.playback.is_some() => {
                let players = self.sim.players().len() as u8;
                self.viewer = match self.viewer {
                    Some(p) if p + 1 < players => Some(p + 1),
                    Some(_) => None,
                    None => Some(ME),
                };
                // The new side's past is not news.
                self.last_researched = self
                    .sim
                    .player(self.hud_player())
                    .map_or_else(Vec::new, |p| p.researched.clone());
                self.fresh.clear();
                self.notices.clear();
                self.last_fog_tick = None;
                self.last_minimap = Instant::now() - Duration::from_secs(10);
            }
            Some(Control::Dismiss) if self.playback.is_none() => {
                let ids = self.selection.own_mobile(&self.sim, ME);
                let sites: Vec<_> = self
                    .selection
                    .ids
                    .iter()
                    .copied()
                    .filter(|id| {
                        self.sim.world().slot(*id).is_some_and(|s| {
                            self.sim.world().owner[s.index()] == ME
                                && self.sim.world().construction[s.index()].is_some()
                        })
                    })
                    .collect();
                for id in ids.into_iter().chain(sites) {
                    self.issue(CommandKind::Despawn { id });
                }
            }
            Some(
                Control::Eyes
                | Control::Dismiss
                | Control::PanUp
                | Control::PanDown
                | Control::PanLeft
                | Control::PanRight,
            ) => {}
            None => match code {
                KeyCode::Escape => {
                    if self.show_help {
                        self.show_help = false;
                    } else if self.build_mode.is_some() || self.targeting.is_some() || self.defences
                    {
                        self.build_mode = None;
                        self.wall_from = None;
                        self.targeting = None;
                        self.defences = false;
                    } else if !self.selection.ids.is_empty() {
                        self.selection.set(vec![]);
                    } else {
                        self.open_menu();
                    }
                }
                code => {
                    // A panel letter by the key the player bound it to
                    // (`GD-A11Y-02`).
                    if let Some(ch) = self.settings.letter_for(&keys::name(code)) {
                        if self.playback.is_none() {
                            self.hotkey(ch);
                        }
                    }
                }
            },
        }
        false
    }
}

/// What a right-click would target.
#[derive(Debug)]
enum Target {
    Gather,
    Assist,
    Repair,
    Hunt,
    Attack,
    Convert,
    Relic,
    Garrison,
    #[allow(dead_code)]
    Other(EntityId),
}

/// What the next click on the ground orders (`UX-CMD-02`, `UX-CMD-03`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Targeting {
    AttackMove,
    Patrol,
}

/// How long the under-attack banner stays up, in ms.
const ALARM_BANNER_MS: u128 = 3000;

/// True if entity `i` is another player's and can be fought: not ours, not
/// nature's, not a corpse.
fn enemy_of_me(sim: &Simulation, i: usize) -> bool {
    let world = sim.world();
    let owner = world.owner[i];
    owner != ME
        && owner != kinds::GAIA
        && world.dying[i] == 0
        && kinds::info(world.kind[i]).class != kinds::Class::Other
}

/// True if entity `i` is a finished building of ours that units can
/// shelter in (`UX-CMD-09`).
fn shelter_of_me(sim: &Simulation, i: usize) -> bool {
    let world = sim.world();
    world.owner[i] == ME
        && world.dying[i] == 0
        && world.construction[i].is_none()
        && kinds::garrisons(world.kind[i])
}

/// True if the player's villagers may gather from entity `i`: a node with
/// something in it, and — for a farm — one of ours.
fn gatherable_by_me(sim: &Simulation, i: usize) -> bool {
    let world = sim.world();
    let kind = world.kind[i];
    // A node, or a carcass while it lies (`GD-ECON-06`).
    let carcass = kinds::huntable(kind) && world.dying[i] > 0;
    (kinds::gatherable(kind) || carcass)
        && world.resource[i] > 0
        && world.construction[i].is_none()
        && (kind != kinds::FARM || world.owner[i] == ME)
}

/// True if entity `i` is a live animal the player's villagers may hunt.
fn huntable_by_me(sim: &Simulation, i: usize) -> bool {
    let world = sim.world();
    world.owner[i] == kinds::GAIA && world.dying[i] == 0 && kinds::huntable(world.kind[i])
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Brenden's Empires")
            .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0))
            .with_fullscreen(
                self.settings
                    .fullscreen
                    .then_some(Fullscreen::Borderless(None)),
            );
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        // The display's density first: the HUD's pictures are baked for it.
        self.camera.dpi = window.scale_factor() as f32;
        let skin = self.skin_spec();
        if self.art.is_some() {
            self.atlas.rebake_pictures(skin, self.max_texture);
        }
        let (new_art, loadout) = (self.art.is_some(), self.art.unwrap_or(Loadout::ALL));
        let (mut gpu, max_side) = Gpu::new(window.clone(), &mut self.atlas, |max| {
            load_atlas(new_art, loadout, max, skin)
        });
        if max_side < self.max_texture {
            self.max_texture = max_side;
            // The scenery's sprites point into the pages.
            self.scenery =
                view::scenery::Scenery::new(self.sim.map(), self.sim.seed(), &self.atlas);
            if let Some(d) = &self.diorama {
                self.diorama_scenery =
                    view::scenery::Scenery::new(d.sim().map(), d.sim().seed(), &self.atlas);
            }
        }
        // The ground's grain, beside the sprites; plain ground without it.
        gpu.renderer
            .upload_detail(&gpu.device, &gpu.queue, &view::detail::Detail::find());
        // With the new art, the ground's textures instead
        // (`docs/look/ground.md`): eight textures and their mips, 11 MB.
        if let Some(art) = &self.ground_art {
            gpu.renderer.upload_ground_art(&gpu.device, &gpu.queue, art);
        }
        gpu.renderer.set_atmosphere(self.settings.atmosphere);
        gpu.upload_map(self.sim.map());
        let size = window.inner_size();
        self.camera.viewport = (size.width as f32, size.height as f32);
        // A Retina display reports twice the device pixels for the same
        // window; without this the world and the HUD draw at half size.
        self.camera.dpi = window.scale_factor() as f32;
        self.gpu = Some(gpu);
        self.window = Some(window);
        event_loop.set_control_flow(ControlFlow::Poll);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                // A match closed on is still recorded.
                if self.shell == Shell::Match {
                    self.record_replay();
                }
                event_loop.exit()
            }
            WindowEvent::Resized(size) => {
                self.camera.viewport = (size.width.max(1) as f32, size.height.max(1) as f32);
                if let Some(gpu) = &mut self.gpu {
                    gpu.resize(size.width, size.height);
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                // Dragged to a display with a different density; the
                // matching `Resized` follows and fixes the viewport.
                self.camera.dpi = scale_factor as f32;
            }
            WindowEvent::Focused(f) => {
                self.input.focused = f;
                if !f {
                    self.input.held.clear();
                    self.input.dragging = None;
                    self.input.scrubbing = false;
                    self.selection.drag_from = None;
                }
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        repeat,
                        ..
                    },
                ..
            } => {
                if self.keyboard_input(code, state, repeat) {
                    event_loop.exit();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (px, py) = (position.x as f32, position.y as f32);
                let (mm, map) = (self.minimap_rect(), self.map_size());
                self.input.cursor_moved(&mut self.camera, mm, map, px, py);
            }
            WindowEvent::CursorLeft { .. } => self.input.cursor = None,
            WindowEvent::MouseInput { state, button, .. } => {
                let Some((px, py)) = self.input.cursor else {
                    return;
                };
                match (button, state) {
                    (MouseButton::Middle, ElementState::Pressed) => {
                        self.input.dragging = Some((px, py))
                    }
                    (MouseButton::Middle, ElementState::Released) => self.input.dragging = None,
                    (MouseButton::Left, ElementState::Pressed) => self.left_press(px, py),
                    (MouseButton::Left, ElementState::Released) => self.left_release(px, py),
                    (MouseButton::Right, ElementState::Pressed) => self.right_press(px, py),
                    (MouseButton::Right, ElementState::Released) if self.shell == Shell::Editor => {
                        self.editor_right_release()
                    }
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => match delta {
                MouseScrollDelta::LineDelta(_, y) => self.wheel(Some(y), None),
                MouseScrollDelta::PixelDelta(p) => self.wheel(None, Some(p.y as f32)),
            },
            WindowEvent::RedrawRequested => self.frame(),
            _ => {}
        }
        if self.quit {
            if self.shell == Shell::Match {
                self.record_replay();
            }
            event_loop.exit();
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

fn main() {
    // A panic inside an AppKit or Win32 callback cannot unwind, so the
    // process aborts and the message is easy to lose. Keep a copy on disk
    // beside the usual stderr line, so a crash report can be paired with
    // the cause.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default_hook(info);
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("new-empire-panic.log")
        {
            let _ = writeln!(f, "{info}");
            eprintln!("(panic recorded in new-empire-panic.log)");
        }
    }));
    let event_loop = EventLoop::new().expect("event loop");
    let mut app = App::starting(Atlas::empty());
    app.load_settings();
    app.load_progress();
    app.reload_user_campaign();
    app.open_speaker();
    event_loop.run_app(&mut app).expect("event loop failed");
}
