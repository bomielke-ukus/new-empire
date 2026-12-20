//! App input regressions: drive the same handlers as the window, then
//! inspect camera/selection or advance the real command queue. No GPU or
//! event loop is created; the live macOS smoke pass is still separate.

use super::*;
use ai::Difficulty;
use audio::score::{BED_GAIN, COMBAT_IN_MS, CROSSFADE_MS};
use audio::{Bed, Fade, Layer, Play};
use sim::Task;
use sim::{Command, Formation, Fx, Item, MapKind, MapSpec, Order, SimConfig, Stance};
use view::shell::{Field, MapSize};
use view::{Control, NoticeKind, Settings, ShellButton};

#[test]
fn camera_keys_pan_without_building_or_spending_and_release_stops_panning() {
    let mut app = app();
    let (store, _, market) = research_settlement(&mut app);
    let unit = spawn(&mut app, kinds::VILLAGER, 8, 8);
    for selection in [vec![unit], vec![store], vec![market], vec![unit, store]] {
        app.selection.set(selection);
        let selection = app.selection.ids.clone();
        draw(&mut app);
        // The arrows pan out of the box; WASD once bound to it, which is
        // what the second half of the list is, so both are checked.
        for (n, code) in [
            KeyCode::ArrowUp,
            KeyCode::ArrowLeft,
            KeyCode::ArrowDown,
            KeyCode::ArrowRight,
            KeyCode::KeyW,
            KeyCode::KeyA,
            KeyCode::KeyS,
            KeyCode::KeyD,
        ]
        .into_iter()
        .enumerate()
        {
            if n == 4 {
                for (control, key) in [
                    (Control::PanUp, "KeyW"),
                    (Control::PanLeft, "KeyA"),
                    (Control::PanDown, "KeyS"),
                    (Control::PanRight, "KeyD"),
                ] {
                    app.settings.bind(control, key).unwrap();
                }
                app.apply_settings();
                draw(&mut app);
            }
            let commands = app.sim.replay().commands.len();
            let stockpile = app.sim.player(ME).unwrap().stockpile;
            app.camera.look_at_tile(24.0, 24.0);
            let before = app.camera.focus;
            assert!(!app.keyboard_input(code, ElementState::Pressed, false));
            app.input.update_camera(&mut app.camera, 0.1);
            assert_ne!(app.camera.focus, before);
            assert_eq!(app.build_mode, None);
            assert_eq!(app.sim.replay().commands.len(), commands);
            assert_eq!(app.selection.ids, selection);
            assert!(!app.keyboard_input(code, ElementState::Released, false));
            let stopped = app.camera.focus;
            app.input.update_camera(&mut app.camera, 0.1);
            assert_eq!(app.camera.focus, stopped);
            step(&mut app, 3);
            assert_eq!(app.sim.player(ME).unwrap().stockpile, stockpile);
        }
    }
}

/// `,` cycles through the soldiers standing idle, round and round, and
/// brings the camera to each; a villager or a soldier with an order is
/// never one of them. `.` still does the villagers.
#[test]
fn comma_cycles_the_idle_soldiers_and_never_a_villager() {
    let mut app = app();
    let a = spawn(&mut app, kinds::CLUBMAN, 10, 10);
    let b = spawn(&mut app, kinds::CLUBMAN, 14, 10);
    let busy = spawn(&mut app, kinds::CLUBMAN, 18, 10);
    app.issue(CommandKind::Move {
        ids: vec![busy],
        target: Vec2Fx::from_int(30, 30),
    });
    step(&mut app, 3);
    draw(&mut app);
    let idle = app.sim.idle_soldiers(ME);
    assert!(idle.contains(&a) && idle.contains(&b) && !idle.contains(&busy));
    let world = app.sim.world();
    assert!(idle
        .iter()
        .all(|&id| world.kind[world.slot(id).unwrap().index()] != kinds::VILLAGER));
    let tap = |app: &mut App| {
        app.keyboard_input(KeyCode::Comma, ElementState::Pressed, false);
        app.keyboard_input(KeyCode::Comma, ElementState::Released, false);
    };
    let mut seen = Vec::new();
    for _ in 0..idle.len() {
        tap(&mut app);
        assert_eq!(app.selection.ids.len(), 1);
        let id = app.selection.ids[0];
        let p = app.sim.world().pos[app.sim.world().slot(id).unwrap().index()];
        let mut there = app.camera;
        there.look_at_tile(view::fx_to_f32(p.x), view::fx_to_f32(p.y));
        assert_eq!(app.camera.focus, there.focus, "the camera comes to it");
        seen.push(id);
    }
    let (mut sorted, mut want) = (seen.clone(), idle.clone());
    sorted.sort();
    want.sort();
    assert_eq!(sorted, want, "each idle soldier once");
    tap(&mut app);
    assert_eq!(app.selection.ids, vec![seen[0]], "and round again");
}

/// A right-click on an enemy unit with a priest selected converts it: the
/// cursor says so, the command goes, and the priest takes the convert
/// order. On an enemy building the priest has nothing to do.
///
/// REQ: GD-PRIEST-01
#[test]
fn a_right_click_sends_a_priest_to_convert_an_enemy_unit() {
    let mut app = app();
    let priest = spawn(&mut app, kinds::PRIEST, 10, 10);
    let foe = |app: &mut App, kind: u16, x: i32, y: i32| {
        app.sim.issue(Command {
            player: 1,
            kind: CommandKind::Spawn {
                kind,
                pos: Vec2Fx::from_int(x, y),
            },
        });
        step(app, 3);
        let world = app.sim.world();
        let id = world
            .slots()
            .filter(|s| world.owner[s.index()] == 1 && world.kind[s.index()] == kind)
            .map(|s| world.id_at(s))
            .last()
            .unwrap();
        app.sim.issue(Command {
            player: 1,
            kind: CommandKind::SetStance {
                ids: vec![id],
                stance: Stance::Passive,
            },
        });
        step(app, 3);
        id
    };
    let enemy = foe(&mut app, kinds::CLUBMAN, 18, 10);
    app.selection.set(vec![priest]);
    app.camera.look_at_tile(14.0, 10.0);
    draw(&mut app);
    let ep = app.sim.world().pos[app.sim.world().slot(enemy).unwrap().index()];
    let (ex, ey) = (view::fx_to_f32(ep.x), view::fx_to_f32(ep.y));
    let g = view::iso::project(ex, ey, view::iso::ground_height(app.sim.map(), ex, ey));
    let (px, py) = app.camera.to_window(g.0, g.1 - 8.0);
    assert!(
        matches!(app.hovered_target(px, py), Some(Target::Convert)),
        "the cursor offers conversion"
    );
    app.right_press(px, py);
    step(&mut app, 3);
    let pi = app.sim.world().slot(priest).unwrap().index();
    assert!(
        matches!(app.sim.world().order[pi], Order::Convert { target, .. } if target == enemy),
        "{:?}",
        app.sim.world().order[pi]
    );
}

/// A right-click on a relic sends the selected priests for it; with it in
/// hand, a right-click on a Temple of ours takes it in.
///
/// REQ: GD-WIN-03
#[test]
fn a_right_click_fetches_a_relic_and_takes_it_into_the_temple() {
    let mut app = app();
    let relic = spawn(&mut app, kinds::RELIC, 16, 10);
    let priest = spawn(&mut app, kinds::PRIEST, 12, 10);
    let temple = spawn(&mut app, kinds::TEMPLE, 12, 16);
    app.selection.set(vec![priest]);
    app.camera.look_at_tile(14.0, 12.0);
    draw(&mut app);
    let r = app.sim.world().pos[app.sim.world().slot(relic).unwrap().index()];
    let (px, py) = on_screen(&app, view::fx_to_f32(r.x), view::fx_to_f32(r.y), 8.0);
    assert!(
        matches!(app.hovered_target(px, py), Some(Target::Relic)),
        "the cursor offers to fetch it"
    );
    app.right_press(px, py);
    assert!(matches!(
        app.sim.replay().commands.last().unwrap().1.kind,
        CommandKind::Relic { target, .. } if target == relic
    ));
    for _ in 0..600 {
        app.sim.step();
        if app.sim.carried_relic(priest) == Some(relic) {
            break;
        }
    }
    assert_eq!(app.sim.carried_relic(priest), Some(relic), "in hand");
    // Hold it: no Temple order yet, so stop the walk home and send it.
    draw(&mut app);
    let t = app.sim.world().pos[app.sim.world().slot(temple).unwrap().index()];
    let (tx, ty) = (view::fx_to_f32(t.x), view::fx_to_f32(t.y));
    let (qx, qy) = on_screen(&app, tx, ty, 20.0);
    assert!(matches!(app.hovered_target(qx, qy), Some(Target::Relic)));
    app.right_press(qx, qy);
    for _ in 0..900 {
        app.sim.step();
        if app.sim.carried_relic(temple) == Some(relic) {
            break;
        }
    }
    assert_eq!(
        app.sim.carried_relic(temple),
        Some(relic),
        "held in the Temple"
    );
}

/// Enter opens the line, the code is typed, Enter gives 1000 of what it
/// names; the letters typed are text, not orders, and the camera stays.
///
/// REQ: GD-CHEAT-01
#[test]
fn a_typed_cheat_code_gives_a_thousand_and_its_letters_are_not_orders() {
    let mut app = app();
    let unit = spawn(&mut app, kinds::VILLAGER, 8, 8);
    app.selection.set(vec![unit]);
    draw(&mut app);
    let tap = |app: &mut App, code: KeyCode| {
        app.keyboard_input(code, ElementState::Pressed, false);
        app.keyboard_input(code, ElementState::Released, false);
    };
    let type_line = |app: &mut App, text: &str| {
        for c in text.chars() {
            let code = if c == ' ' {
                KeyCode::Space
            } else {
                keys::code(&format!("Key{c}")).unwrap()
            };
            tap(app, code);
        }
    };
    let gold = app.sim.player(ME).unwrap().stockpile[3];
    let commands = app.sim.replay().commands.len();
    let focus = app.camera.focus;
    tap(&mut app, KeyCode::Enter);
    assert_eq!(app.cheat.as_deref(), Some(""));
    // H is the House, A attack-move, S and W pan once bound: none of them
    // while a code is typed.
    type_line(&mut app, "MIDAS TOUCH HAWS");
    for _ in 0..5 {
        tap(&mut app, KeyCode::Backspace);
    }
    assert_eq!(app.cheat.as_deref(), Some("MIDAS TOUCH"));
    assert_eq!(app.build_mode, None);
    assert_eq!(app.targeting, None);
    app.input.update_camera(&mut app.camera, 0.1);
    assert_eq!(app.camera.focus, focus);
    assert_eq!(app.sim.replay().commands.len(), commands);
    tap(&mut app, KeyCode::Enter);
    assert!(app.cheat.is_none());
    step(&mut app, 3);
    assert_eq!(app.sim.player(ME).unwrap().stockpile[3], gold + 1000);
    assert!(app
        .notices
        .shown()
        .iter()
        .any(|n| n.kind == NoticeKind::Cheat));
    // A line that is no code orders nothing; Escape closes one unsent.
    let commands = app.sim.replay().commands.len();
    tap(&mut app, KeyCode::Enter);
    type_line(&mut app, "GIVE ME GOLD");
    tap(&mut app, KeyCode::Enter);
    tap(&mut app, KeyCode::Enter);
    type_line(&mut app, "MIDAS TOUCH");
    tap(&mut app, KeyCode::Escape);
    assert!(app.cheat.is_none());
    step(&mut app, 3);
    assert_eq!(app.sim.replay().commands.len(), commands);
    assert_eq!(app.sim.player(ME).unwrap().stockpile[3], gold + 1000);
}

#[test]
fn replacement_shortcuts_work_without_panning_or_key_repeat_orders() {
    let mut app = app();
    let (store, _, _) = research_settlement(&mut app);
    let unit = spawn(&mut app, kinds::VILLAGER, 8, 8);
    app.selection.set(vec![unit]);
    for (code, kind) in [
        (KeyCode::KeyO, kinds::STOREHOUSE),
        (KeyCode::KeyN, kinds::ARCHERY_RANGE),
    ] {
        draw(&mut app);
        let before = app.camera.focus;
        app.keyboard_input(code, ElementState::Pressed, false);
        app.input.update_camera(&mut app.camera, 0.1);
        assert_eq!(app.camera.focus, before);
        assert_eq!(app.build_mode, Some(kind));
        app.keyboard_input(code, ElementState::Released, false);
        assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
        assert_eq!(app.build_mode, None);
    }
    // J opens the defences page; J again on the page places the tower.
    draw(&mut app);
    let before = app.camera.focus;
    app.keyboard_input(KeyCode::KeyJ, ElementState::Pressed, false);
    app.input.update_camera(&mut app.camera, 0.1);
    assert_eq!(app.camera.focus, before);
    assert!(app.defences && app.build_mode.is_none());
    app.keyboard_input(KeyCode::KeyJ, ElementState::Released, false);
    draw(&mut app);
    app.keyboard_input(KeyCode::KeyJ, ElementState::Pressed, false);
    assert_eq!(app.build_mode, Some(kinds::WATCH_TOWER));
    assert!(!app.defences);
    app.keyboard_input(KeyCode::KeyJ, ElementState::Released, false);
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert_eq!(app.build_mode, None);
    app.selection.set(vec![store]);
    draw(&mut app);
    let before = app.camera.focus;
    let commands = app.sim.replay().commands.len();
    app.keyboard_input(KeyCode::KeyE, ElementState::Pressed, false);
    app.keyboard_input(KeyCode::KeyE, ElementState::Pressed, true);
    app.input.update_camera(&mut app.camera, 0.1);
    app.keyboard_input(KeyCode::KeyE, ElementState::Released, false);
    assert_eq!(app.camera.focus, before);
    assert_eq!(app.sim.replay().commands.len(), commands + 1);
    step(&mut app, 3);
    assert!(app.sim.tech_queued(ME, tech::STONE_MINING));
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert!(app.selection.ids.is_empty());
    // With nothing left to cancel, Escape opens the pause menu rather
    // than closing the window.
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert!(app.menu);
}

#[test]
fn a_retina_display_scales_the_hud_and_the_wheel_steps_whole_levels() {
    let mut app = app();
    let v = spawn(&mut app, kinds::VILLAGER, 20, 20);
    app.selection.set(vec![v]);
    draw(&mut app);
    let plain: Vec<_> = app
        .hud
        .buttons
        .iter()
        .map(|b| (b.label.clone(), b.x, b.y, b.w, b.h))
        .collect();
    assert!(!plain.is_empty());

    // The same window on a 2x display: twice the device pixels.
    app.camera.viewport = (2560.0, 1440.0);
    app.camera.dpi = 2.0;
    draw(&mut app);
    for (a, b) in plain.iter().zip(&app.hud.buttons) {
        assert_eq!(a.0, b.label);
        assert_eq!(
            (b.x, b.y, b.w, b.h),
            (a.1 * 2.0, a.2 * 2.0, a.3 * 2.0, a.4 * 2.0)
        );
    }
    assert!(
        app.over_hud(100.0, 1440.0 - 10.0) && !app.over_hud(100.0, 1440.0 - 400.0),
        "the panel band is scaled too"
    );
    // Clicking a scaled button still works.
    let house = button(&app, "HOUSE");
    click(&mut app, &house);
    assert_eq!(app.build_mode, Some(kinds::HOUSE));
    app.build_mode = None;

    // Zoom is a level, not a device-pixel ratio: 1x on this display draws
    // two device pixels per sprite pixel.
    assert_eq!(app.camera.zoom_level(), 1.0);
    assert_eq!(app.camera.zoom(), 2.0);

    // Trackpad deltas accumulate; a notch steps at once; the cursor's
    // world point stays put.
    app.input.cursor = Some((900.0, 500.0));
    let under = app.camera.window_to_world(900.0, 500.0);
    for _ in 0..5 {
        app.wheel(None, Some(8.0));
    }
    assert_eq!(app.camera.zoom_level(), 1.0, "40 px is not yet a step");
    app.wheel(None, Some(25.0));
    assert_eq!(app.camera.zoom_level(), 1.5);
    let after = app.camera.window_to_world(900.0, 500.0);
    assert!((under.0 - after.0).abs() < 1e-2 && (under.1 - after.1).abs() < 1e-2);
    app.wheel(Some(-1.0), None);
    assert_eq!(app.camera.zoom_level(), 1.0);
    app.wheel(Some(-10.0), None);
    assert_eq!(
        app.camera.zoom_level(),
        0.5,
        "clamped at the overview level"
    );

    // F2 cycles the player's UI scale on top of the display scale.
    app.keyboard_input(KeyCode::F2, ElementState::Pressed, false);
    assert_eq!(app.ui_scale(), 3.0);
    app.keyboard_input(KeyCode::F2, ElementState::Pressed, false);
    assert_eq!(app.ui_scale(), 4.0);
    app.keyboard_input(KeyCode::F2, ElementState::Pressed, false);
    assert_eq!(app.ui_scale(), 2.0);
}

#[test]
fn f1_opens_the_controls_and_escape_closes_them_first() {
    let mut app = app();
    draw(&mut app);
    let plain = app.hud.sprites.len();
    assert!(!app.keyboard_input(KeyCode::F1, ElementState::Pressed, false));
    assert!(app.show_help);
    draw(&mut app);
    assert!(app.hud.sprites.len() > plain + 200, "the overlay is drawn");
    // Escape closes the overlay before it touches placement or selection.
    app.build_mode = Some(kinds::HOUSE);
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert!(!app.show_help);
    assert_eq!(app.build_mode, Some(kinds::HOUSE));
    // `?` is the other way in, and a key repeat does not flicker it.
    assert!(!app.keyboard_input(KeyCode::Slash, ElementState::Pressed, false));
    assert!(app.show_help);
    assert!(!app.keyboard_input(KeyCode::Slash, ElementState::Pressed, true));
    assert!(app.show_help);
}

fn app() -> App {
    let mut app = App::new();
    app.sim = Simulation::new(
        1,
        SimConfig {
            map: MapSpec {
                kind: MapKind::Flat,
                size: 48,
                players: 2,
            },
            starting_stockpile: [5000; 4],
            wander: false,
            ..SimConfig::default()
        },
    );
    app.camera = Camera::new(48, 48, (1280.0, 720.0));
    app.clock.set_paused(true);
    app.settings.edge_scroll = false;
    // A settings file of its own per test: the tests run in parallel, and
    // two of them saving and reading one file race.
    static SETTINGS_FILES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = SETTINGS_FILES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    app.settings_path = scratch(&format!("helper-settings-{n}")).join("settings.ron");
    app.apply_settings();
    // Every sound asked for is recorded, so a test can hear it.
    app.speaker = Speaker::Recorder(Default::default());
    // Straight into a match, as the shell would after START. The world is
    // empty until a test spawns into it, which the shell would call a
    // decided match; the results panel is put away so the world takes
    // input. Anything recorded or saved goes to a scratch directory.
    app.shell = Shell::Match;
    app.results = ResultsState::Dismissed;
    app.saves_dir = scratch("helper-saves");
    app.replays_dir = scratch("helper-replays");
    app
}

/// What has played since the last time this was asked.
fn plays(app: &mut App) -> Vec<Play> {
    app.speaker.take()
}

/// A scratch directory for this process, under the system's temp dir.
fn scratch(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("new-empire-app-{name}-{}", std::process::id()))
}

/// Clicks the shell button for `action` on the screen as last drawn.
fn press(app: &mut App, action: ShellAction) {
    draw(app);
    let b = app
        .screen
        .buttons
        .iter()
        .find(|b| b.action == action)
        .cloned()
        .unwrap_or_else(|| panic!("no button for {action:?}"));
    assert!(b.enabled, "{action:?}: {}", b.reason);
    app.left_press(b.x + b.w * 0.5, b.y + b.h * 0.5);
    app.left_release(b.x + b.w * 0.5, b.y + b.h * 0.5);
}

/// The shell button for `action` on the screen as last drawn.
fn shell_button(app: &App, action: ShellAction) -> ShellButton {
    app.screen
        .buttons
        .iter()
        .find(|b| b.action == action)
        .cloned()
        .unwrap_or_else(|| panic!("no button for {action:?}"))
}

/// A villager for each of two sides, so both stand and nothing is
/// decided.
fn two_sides(app: &mut App) {
    spawn(app, kinds::VILLAGER, 8, 8);
    app.sim.issue(Command {
        player: 1,
        kind: CommandKind::Spawn {
            kind: kinds::VILLAGER,
            pos: Vec2Fx::from_int(40, 40),
        },
    });
    step(app, 3);
    assert!(app.sim.standing(0) && app.sim.standing(1));
    app.results = ResultsState::Pending;
    app.clock.set_paused(false);
}

/// The game opens on the title; a skirmish is set up with the screen's
/// buttons and started; the setup is the match, and the opponents play
/// from the first tick as the AI while the human's queue stays theirs.
///
/// REQ: GD-AI-01
#[test]
fn a_skirmish_is_set_up_on_the_screens_and_the_opponents_play_as_the_ai() {
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.input.edge_scroll = false;
    assert_eq!(app.shell, Shell::Title);
    draw(&mut app);
    assert!(app.hud.buttons.is_empty(), "no HUD on the title");
    assert_eq!(app.screen.buttons.len(), 7);
    // Letters and clicks on the title reach no match.
    let commands = app.sim.replay().commands.len();
    assert!(!app.keyboard_input(KeyCode::KeyV, ElementState::Pressed, false));
    app.left_press(640.0, 100.0);
    app.left_release(640.0, 100.0);
    app.right_press(640.0, 100.0);
    assert_eq!(app.sim.replay().commands.len(), commands);
    assert_eq!(app.shell, Shell::Title);
    // Enter opens the setup; the arrows add an opponent and make it
    // Hardest, and raise the population cap.
    assert!(!app.keyboard_input(KeyCode::Enter, ElementState::Pressed, false));
    assert_eq!(app.shell, Shell::Setup);
    app.setup.seed = 3;
    app.preview();
    press(&mut app, ShellAction::Adjust(Field::Opponents, 1));
    press(&mut app, ShellAction::Adjust(Field::Difficulty(1), -1));
    press(&mut app, ShellAction::Adjust(Field::Difficulty(1), -1));
    press(&mut app, ShellAction::Adjust(Field::PopCap, 1));
    assert_eq!(
        app.setup.opponents,
        vec![Difficulty::Standard, Difficulty::Hardest]
    );
    assert_eq!(app.setup.pop_cap, 100);
    assert_eq!(app.setup.seed, 3);
    assert_eq!(
        app.sim.config().map.players,
        3,
        "the preview follows the setup"
    );
    press(&mut app, ShellAction::Shuffle);
    app.setup.seed = 3;
    app.preview();
    // START: the setup is the match.
    press(&mut app, ShellAction::Start);
    assert_eq!(app.shell, Shell::Match);
    let config = app.sim.config().clone();
    assert_eq!(config.map.players, 3);
    assert_eq!(config.map.size, 128);
    assert_eq!(config.pop_cap_max, 100);
    assert_eq!(
        config.gather_bonus_pct,
        vec![0, 0, sim::HARDEST_GATHER_BONUS_PCT],
        "only the Hardest opponent has the declared bonus"
    );
    assert_eq!(app.sim.seed(), 3);
    assert_eq!(app.sim.tick(), 0);
    assert_eq!(app.opponents.len(), 2);
    assert_eq!(app.opponents[0].player(), 1);
    assert_eq!(app.opponents[1].difficulty(), Difficulty::Hardest);
    assert!(!app.clock.paused());
    assert_eq!(app.results, ResultsState::Pending);
    // The opponents issue as the AI within their first thoughts; nothing
    // is issued in the human's name.
    let now = Instant::now();
    for _ in 0..200 {
        app.tick_once(now);
    }
    let replay = app.sim.replay();
    assert!(!replay.commands.is_empty());
    assert!(replay.commands.iter().all(|(_, c)| c.player != ME));
    assert!(replay.sources.iter().all(|s| *s == Source::Ai));
    assert_eq!(replay.sources.len(), replay.commands.len());
    draw(&mut app);
    assert!(app.hud.sprites.len() > 40, "the HUD is back");
    assert!(
        app.screen.buttons.is_empty(),
        "no overlay over a live match"
    );
    assert!(!app.decided());
}

/// The setup screen runs the engine's check (`docs/04` §19): a refused
/// setup greys START and says why, and Enter will not start it.
#[test]
fn the_setup_screen_refuses_what_the_engine_refuses() {
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.shell = Shell::Setup;
    app.setup.pop_cap = 500;
    app.preview();
    assert!(app.setup_error.is_some());
    draw(&mut app);
    assert!(!shell_button(&app, ShellAction::Start).enabled);
    assert!(!app.keyboard_input(KeyCode::Enter, ElementState::Pressed, false));
    assert_eq!(app.shell, Shell::Setup);
    app.setup.pop_cap = 75;
    app.preview();
    assert!(app.setup_error.is_none());
    draw(&mut app);
    assert!(shell_button(&app, ShellAction::Start).enabled);
    assert!(!app.keyboard_input(KeyCode::Enter, ElementState::Pressed, false));
    assert_eq!(app.shell, Shell::Match);
    // Escape in the setup goes back; Escape on the title quits.
    app.quit_to_title();
    app.shell = Shell::Setup;
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert_eq!(app.shell, Shell::Title);
    assert!(app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert!(app.quit);
}

/// Escape opens the pause menu, which pauses and takes every key and
/// click; RESIGN takes two clicks and ends the match on the results
/// screen, which says why, and BACK TO TITLE leaves the match.
///
/// REQ: GD-WIN-01
#[test]
fn the_pause_menu_pauses_and_resigning_ends_the_match_on_the_results_screen() {
    let mut app = app();
    two_sides(&mut app);
    draw(&mut app);
    assert!(!app.decided());
    assert!(app.screen.buttons.is_empty());
    // Escape with nothing to cancel opens the menu and pauses.
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert!(app.menu && app.clock.paused());
    draw(&mut app);
    assert!(shell_button(&app, ShellAction::Resign).enabled);
    // The menu has the keys and the world: Space does not unpause, a
    // click on the world selects nothing, a hotkey trains nothing.
    let commands = app.sim.replay().commands.len();
    assert!(!app.keyboard_input(KeyCode::Space, ElementState::Pressed, false));
    assert!(app.clock.paused());
    let (px, py) = on_screen(&app, 8.5, 8.5, 0.0);
    app.left_press(px, py);
    app.left_release(px, py);
    assert!(app.selection.ids.is_empty());
    assert!(!app.keyboard_input(KeyCode::KeyV, ElementState::Pressed, false));
    assert_eq!(app.sim.replay().commands.len(), commands);
    // Resume restores the clock; a pause the player set stays set.
    press(&mut app, ShellAction::Resume);
    assert!(!app.menu && !app.clock.paused());
    app.clock.set_paused(true);
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    assert!(app.menu);
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    assert!(!app.menu && app.clock.paused(), "Escape resumes too");
    app.clock.set_paused(false);
    // Resign takes two clicks; the first arms the button.
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    press(&mut app, ShellAction::Resign);
    assert!(app.menu && app.confirm == Some(ShellAction::Resign));
    draw(&mut app);
    assert_eq!(
        shell_button(&app, ShellAction::Resign).label,
        "CONFIRM RESIGN"
    );
    assert_eq!(app.sim.replay().commands.len(), commands);
    press(&mut app, ShellAction::Resign);
    assert!(!app.menu);
    assert!(app
        .sim
        .replay()
        .commands
        .iter()
        .any(|(_, c)| c.player == ME && c.kind == CommandKind::Resign));
    step(&mut app, 3);
    draw(&mut app);
    assert!(!app.sim.standing(ME));
    assert_eq!(app.results, ResultsState::Shown);
    let r = app.results_now();
    assert_eq!(r.heading, "DEFEAT");
    assert_eq!(r.why, "YOU RESIGNED");
    assert_eq!(r.sides.len(), 2);
    assert_eq!(r.sides[0].name, "YOU");
    assert!(!r.sides[0].standing && r.sides[1].standing);
    // KEEP WATCHING puts the panel away and it stays away.
    press(&mut app, ShellAction::KeepWatching);
    assert_eq!(app.results, ResultsState::Dismissed);
    draw(&mut app);
    assert!(app.screen.buttons.is_empty());
    // The menu now greys RESIGN, and QUIT needs no second click.
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    draw(&mut app);
    assert!(!shell_button(&app, ShellAction::Resign).enabled);
    press(&mut app, ShellAction::QuitToTitle);
    assert_eq!(app.shell, Shell::Title);
    assert!(app.opponents.is_empty() && !app.menu);
}

/// Replaces element `k` of the entity-store column `col` in a save's text.
fn edit_column(text: &str, col: &str, k: usize, value: &str) -> String {
    let world = text.find("world:(").expect("a save has a world");
    let open = format!("{col}:[");
    let start = world + text[world..].find(&open).expect("the column") + open.len();
    let b = text.as_bytes();
    let (mut i, mut depth, mut n, mut elem) = (start, 0i32, 0, start);
    loop {
        match b[i] {
            b'(' | b'[' => depth += 1,
            b')' | b']' if depth > 0 => depth -= 1,
            b',' | b']' if depth == 0 => {
                if n == k {
                    return format!("{}{}{}", &text[..elem], value, &text[i..]);
                }
                n += 1;
                elem = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
}

/// A save edited by hand is refused on the LOAD GAME screen with the
/// reason, and the game stays there, when its world is incoherent; when it
/// is coherent, however odd, it loads, plays on and draws. The second case
/// is the one that crashed: a Town Center handed to a player the match
/// does not have panicked the first time it finished training a unit.
///
/// REQ: TA-SAVE-01
#[test]
fn a_hand_edited_save_is_refused_on_the_load_screen_or_plays_and_draws() {
    let dir = scratch("edited-saves");
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.input.edge_scroll = false;
    app.saves_dir = dir.clone();
    app.replays_dir = scratch("edited-saves-replays");
    app.setup.seed = 3;
    app.setup.opponents = vec![Difficulty::Hard];
    app.shell = Shell::Setup;
    app.preview();
    press(&mut app, ShellAction::Start);
    let now = Instant::now();
    for _ in 0..300 {
        app.tick_once(now);
    }
    // The opponent's Town Center, which it keeps training villagers from.
    let w = app.sim.world();
    let live = || w.slots().map(|s| s.index());
    let town = live()
        .find(|&i| w.kind[i] == kinds::TOWN_CENTER && w.owner[i] == 1)
        .expect("the opponent has a Town Center");
    assert!(
        w.production[town]
            .as_ref()
            .is_some_and(|p| !p.queue.is_empty()),
        "the opponent's Town Center should be training, or the second case tests nothing"
    );
    let villager = live()
        .find(|&i| w.kind[i] == kinds::VILLAGER && w.owner[i] == 0)
        .expect("a villager of ours");
    assert!(!app.keyboard_input(KeyCode::F5, ElementState::Pressed, false));
    let saved = save::list(&dir);
    assert_eq!(saved.len(), 1);
    let text = std::fs::read_to_string(&saved[0].path).unwrap();

    // Named newer than the real save, so they list first: the handed-over
    // Town Center at row 0, the incoherent world at row 1.
    let off_map = edit_column(&text, "pos", villager, "(x:2147483647,y:2147483647)");
    std::fs::write(dir.join("20990101-000001-seed3-tick300-p2.ron"), off_map).unwrap();
    let handed = edit_column(&text, "owner", town, "7");
    std::fs::write(dir.join("20990101-000002-seed3-tick300-p2.ron"), handed).unwrap();

    app.quit_to_title();
    press(&mut app, ShellAction::LoadGame);
    assert_eq!(app.saves.len(), 3);

    // Incoherent: refused, with the reason, and the game stays put.
    press(&mut app, ShellAction::Load(1));
    assert_eq!(app.shell, Shell::Load);
    let err = app.load_error.clone().expect("the refusal is shown");
    assert!(
        err.contains("inconsistent") && err.contains("outside the map"),
        "{err}"
    );
    draw(&mut app);

    // Coherent but odd: it loads, plays on with its opponent, and draws.
    press(&mut app, ShellAction::Load(0));
    assert_eq!(app.shell, Shell::Match, "{:?}", app.load_error);
    assert_eq!(app.sim.world().owner[town], 7);
    for t in 0..600 {
        app.tick_once(now);
        if t % 50 == 0 {
            draw(&mut app);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A match saved from the pause menu or with F5 is listed on the title's
/// LOAD GAME screen, newest first, and resumes at its tick with its
/// opponents and its camera; a save from another build is refused on
/// that screen with both version numbers, and the game stays there.
///
/// REQ: TA-SAVE-01
/// REQ: TA-DET-06
#[test]
fn a_saved_match_is_listed_on_the_load_screen_and_resumes_where_it_was() {
    let dir = scratch("saves");
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.input.edge_scroll = false;
    app.saves_dir = dir.clone();
    app.replays_dir = scratch("saves-replays");
    app.setup.seed = 3;
    app.setup.opponents = vec![Difficulty::Hard];
    app.shell = Shell::Setup;
    app.preview();
    press(&mut app, ShellAction::Start);
    let now = Instant::now();
    for _ in 0..120 {
        app.tick_once(now);
    }
    app.camera.look_at_tile(30.0, 30.0);
    app.camera.set_zoom_index(1);
    let (focus, zoom) = (app.camera.focus, app.camera.zoom_index);
    let hash = app.sim.state_hash();
    // Save from the menu; the file is named for the moment and the tick.
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    press(&mut app, ShellAction::Save);
    assert!(app.saved_note().is_some_and(|n| n.starts_with("SAVED ")));
    let files = save::list(&dir);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].summary.tick, 120);
    assert_eq!(files[0].summary.players, 2);
    // F5 saves too, and the menu comes back with the note.
    press(&mut app, ShellAction::Resume);
    for _ in 0..40 {
        app.tick_once(now);
    }
    assert!(!app.keyboard_input(KeyCode::F5, ElementState::Pressed, false));
    assert_eq!(save::list(&dir).len(), 2);
    draw(&mut app);
    // Leave the match and load the first save from the title.
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    press(&mut app, ShellAction::QuitToTitle);
    press(&mut app, ShellAction::QuitToTitle);
    assert_eq!(app.shell, Shell::Title);
    press(&mut app, ShellAction::LoadGame);
    assert_eq!(app.shell, Shell::Load);
    assert_eq!(app.saves.len(), 2);
    assert_eq!(app.saves[0].summary.tick, 160, "newest first");
    press(&mut app, ShellAction::Load(1));
    assert_eq!(app.shell, Shell::Match);
    assert_eq!(app.sim.tick(), 120);
    assert_eq!(app.sim.state_hash(), hash);
    assert_eq!(app.sim.seed(), 3);
    assert_eq!(app.opponents.len(), 1);
    assert_eq!(app.opponents[0].difficulty(), Difficulty::Hard);
    assert_eq!(app.camera.focus, focus);
    assert_eq!(app.camera.zoom_index, zoom);
    assert_eq!(app.results, ResultsState::Pending);
    assert!(!app.menu && !app.clock.paused());
    assert!(app.age_up.is_none(), "no celebration for the age it was in");
    // It plays on, the opponent with it.
    let before = app.sim.replay().commands.len();
    for _ in 0..100 {
        app.tick_once(now);
    }
    assert!(app.sim.replay().commands.len() > before);
    assert_eq!(app.sim.tick(), 220);
    // A save from another build is refused with both numbers, on the
    // screen, and Enter (the newest) meets the same refusal.
    let text = std::fs::read_to_string(&files[0].path).unwrap();
    let old = text.replacen("state_version:1", "state_version:9", 1);
    std::fs::write(dir.join("20990101-000000-seed3-tick1-p2.ron"), old).unwrap();
    app.quit_to_title();
    press(&mut app, ShellAction::LoadGame);
    assert_eq!(app.saves.len(), 3);
    assert_eq!(app.saves[0].summary.saved_at, 4_070_908_800);
    press(&mut app, ShellAction::Load(0));
    assert_eq!(app.shell, Shell::Load);
    let err = app.load_error.clone().expect("the refusal is shown");
    assert!(
        err.contains("version 9") && err.contains("version 1"),
        "{err}"
    );
    let plain = {
        app.load_error = None;
        draw(&mut app);
        app.screen.sprites.len()
    };
    assert!(!app.keyboard_input(KeyCode::Enter, ElementState::Pressed, false));
    assert!(app.load_error.is_some());
    draw(&mut app);
    assert!(app.screen.sprites.len() > plain, "the error line is drawn");
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert_eq!(app.shell, Shell::Title);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every match played is recorded when it is decided or left, one file
/// per match named for when it started and how far it got; WATCH REPLAY
/// lists the recordings and plays one from tick 0 to its end, reaching
/// the recorded match's hash, through any side's eyes or nobody's, with
/// pause and speed, and nothing the watcher does issues a command.
///
/// REQ: TA-DET-05
#[test]
fn a_match_is_recorded_and_watched_back_to_the_same_hash() {
    let dir = scratch("replays");
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.input.edge_scroll = false;
    app.replays_dir = dir.clone();
    app.saves_dir = scratch("replays-saves");
    let _ = std::fs::remove_dir_all(&app.saves_dir);
    app.setup.seed = 5;
    app.setup.opponents = vec![Difficulty::Easy];
    app.shell = Shell::Setup;
    app.preview();
    press(&mut app, ShellAction::Start);
    // The ticks are compared below: no ticks from the wall clock.
    app.clock.set_paused(true);
    let now = Instant::now();
    for _ in 0..200 {
        app.tick_once(now);
    }
    assert!(save::replays::list(&dir).is_empty(), "nothing yet");
    // Resigning decides the match, and the match is recorded then.
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    press(&mut app, ShellAction::Resign);
    press(&mut app, ShellAction::Resign);
    for _ in 0..3 {
        app.tick_once(now);
    }
    draw(&mut app);
    assert_eq!(app.results, ResultsState::Shown);
    let recorded = save::replays::list(&dir);
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].summary.tick, 203);
    assert_eq!(recorded[0].summary.seed, 5);
    // Playing on and leaving replaces the recording, not adds to it.
    press(&mut app, ShellAction::KeepWatching);
    for _ in 0..10 {
        app.tick_once(now);
    }
    let final_hash = app.sim.state_hash();
    let commands = app.sim.replay().commands.len();
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    press(&mut app, ShellAction::QuitToTitle);
    assert_eq!(app.shell, Shell::Title);
    let recorded = save::replays::list(&dir);
    assert_eq!(recorded.len(), 1, "one recording per match");
    assert_eq!(recorded[0].summary.tick, 213);
    // WATCH REPLAY lists it; watching starts at tick 0 with no opponent
    // thinking, seen through player 1's eyes.
    press(&mut app, ShellAction::WatchReplay);
    assert_eq!(app.shell, Shell::Replays);
    assert_eq!(app.replays.len(), 1);
    press(&mut app, ShellAction::Watch(0));
    assert_eq!(app.shell, Shell::Match);
    app.clock.set_paused(true);
    assert!(app.playback.is_some());
    assert_eq!(app.sim.tick(), 0);
    assert_eq!(app.sim.seed(), 5);
    assert!(app.opponents.is_empty());
    assert_eq!(app.viewer, Some(ME));
    assert!(!app.playback_over());
    for _ in 0..50 {
        app.tick_once(now);
    }
    // Nothing the watcher does issues a command or saves.
    let issued = app.sim.replay().commands.len();
    draw(&mut app);
    assert!(!app.keyboard_input(KeyCode::KeyV, ElementState::Pressed, false));
    let (sx, sy) = app.sim.starts()[0];
    let (px, py) = on_screen(&app, sx as f32 + 0.5, sy as f32 + 0.5, 0.0);
    app.right_press(px, py);
    app.keyboard_input(KeyCode::Delete, ElementState::Pressed, false);
    app.keyboard_input(KeyCode::F5, ElementState::Pressed, false);
    app.issue(CommandKind::Resign);
    assert_eq!(app.sim.replay().commands.len(), issued);
    assert!(save::list(&app.saves_dir).is_empty());
    // Tab cycles the eyes: player 1, player 2, everyone's, player 1.
    app.keyboard_input(KeyCode::Tab, ElementState::Pressed, false);
    assert_eq!(app.viewer, Some(1));
    draw(&mut app);
    app.keyboard_input(KeyCode::Tab, ElementState::Pressed, false);
    assert_eq!(app.viewer, None);
    draw(&mut app);
    app.keyboard_input(KeyCode::Tab, ElementState::Pressed, false);
    assert_eq!(app.viewer, Some(0));
    // Speed goes to sixteen times in a replay; Space resumes and pauses.
    for _ in 0..5 {
        app.keyboard_input(KeyCode::BracketRight, ElementState::Pressed, false);
    }
    assert_eq!(app.clock.speed, 16.0);
    app.keyboard_input(KeyCode::Space, ElementState::Pressed, false);
    assert!(!app.clock.paused());
    app.keyboard_input(KeyCode::Space, ElementState::Pressed, false);
    assert!(app.clock.paused());
    // To the end: the world is the recorded match's, and the results say
    // where the recording ends.
    while !app.playback_over() {
        app.tick_once(now);
    }
    assert_eq!(app.sim.tick(), 213);
    assert_eq!(app.sim.state_hash(), final_hash);
    assert_eq!(app.sim.replay().commands.len(), commands);
    draw(&mut app);
    assert_eq!(app.results, ResultsState::Shown);
    let r = app.results_now();
    assert_eq!(r.heading, "REPLAY OVER");
    assert_eq!(r.sides[0].name, "PLAYER 1");
    assert_eq!(r.sides[1].name, "PLAYER 2");
    // The menu in a replay greys SAVE and RESIGN; QUIT needs no second
    // click and records nothing new.
    press(&mut app, ShellAction::KeepWatching);
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    draw(&mut app);
    assert!(!shell_button(&app, ShellAction::Save).enabled);
    assert!(!shell_button(&app, ShellAction::Resign).enabled);
    press(&mut app, ShellAction::QuitToTitle);
    assert_eq!(app.shell, Shell::Title);
    assert!(app.playback.is_none());
    assert_eq!(save::replays::list(&dir).len(), 1);
    // A recording from another build is refused on the screen.
    let text = std::fs::read_to_string(&recorded[0].path).unwrap();
    std::fs::write(
        dir.join("20990101-000000-seed5-tick9-p2.ron"),
        text.replacen("version:1", "version:7", 1),
    )
    .unwrap();
    press(&mut app, ShellAction::WatchReplay);
    assert_eq!(app.replays.len(), 2);
    press(&mut app, ShellAction::Watch(0));
    assert_eq!(app.shell, Shell::Replays);
    let err = app.load_error.clone().expect("the refusal is shown");
    assert!(err.contains("version 7"), "{err}");
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert_eq!(app.shell, Shell::Title);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&app.saves_dir);
}

/// The settings screen changes the HUD size, edge scrolling, the window
/// mode and a key, each change written to the file at once and read back
/// by a fresh app; a rebound key works in a match and the old one no
/// longer does; a refused key says why and changes nothing; Escape keeps
/// the old key; the overlay names the new one; DEFAULTS restores all.
///
/// REQ: GD-A11Y-02
#[test]
fn settings_are_edited_on_their_screen_kept_at_once_and_read_back() {
    let dir = scratch("settings");
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("settings.ron");
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.settings_path = path.clone();
    app.replays_dir = scratch("settings-replays");
    app.apply_settings();
    assert!(app.input.edge_scroll && app.ui_scale() == view::settings::DEFAULT_UI_SCALE);
    press(&mut app, ShellAction::Settings);
    assert_eq!(app.shell, Shell::Settings);
    press(&mut app, ShellAction::SettingScale(1));
    assert_eq!(app.settings.ui_scale, 1.5);
    assert_eq!(app.ui_scale(), 1.5, "in effect at once");
    let text = std::fs::read_to_string(&path).expect("kept at once");
    assert!(text.contains("1.5"), "{text}");
    press(&mut app, ShellAction::ToggleEdgeScroll);
    assert!(!app.settings.edge_scroll && !app.input.edge_scroll);
    press(&mut app, ShellAction::ToggleFullscreen);
    assert!(app.settings.fullscreen);
    // Rebind PAUSE: CHANGE, then the key; the row says it is waiting.
    press(&mut app, ShellAction::Rebind(Control::Pause));
    assert_eq!(app.capturing, Some(view::Capture::Control(Control::Pause)));
    draw(&mut app);
    assert!(!shell_button(&app, ShellAction::Rebind(Control::Pause)).enabled);
    assert!(!app.keyboard_input(KeyCode::F6, ElementState::Pressed, false));
    assert_eq!(app.capturing, None);
    assert_eq!(app.settings.key(Control::Pause), "F6");
    assert!(std::fs::read_to_string(&path).unwrap().contains("F6"));
    // A command letter is refused with the reason, and nothing changes.
    press(&mut app, ShellAction::Rebind(Control::Faster));
    assert!(!app.keyboard_input(KeyCode::KeyH, ElementState::Pressed, false));
    assert_eq!(app.capturing, None);
    let err = app.settings_error.clone().expect("the refusal is shown");
    assert!(err.contains("COMMAND KEY"), "{err}");
    assert_eq!(app.settings.key(Control::Faster), "BracketRight");
    // Escape while waiting keeps the old key; Escape after goes back.
    press(&mut app, ShellAction::Rebind(Control::Faster));
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert_eq!(app.capturing, None);
    assert_eq!(app.shell, Shell::Settings);
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert_eq!(app.shell, Shell::Title);
    // A fresh app reads the file and applies it.
    let mut fresh = App::new();
    fresh.settings_path = path.clone();
    fresh.load_settings();
    assert_eq!(fresh.settings.ui_scale, 1.5);
    assert_eq!(fresh.ui_scale(), 1.5);
    assert!(!fresh.settings.edge_scroll && !fresh.input.edge_scroll);
    assert!(fresh.settings.fullscreen);
    assert_eq!(fresh.settings.key(Control::Pause), "F6");
    // In a match the new key pauses and the old one does nothing; the
    // overlay names the new one.
    app.setup.seed = 3;
    app.shell = Shell::Setup;
    app.preview();
    press(&mut app, ShellAction::Start);
    assert!(!app.clock.paused());
    app.keyboard_input(KeyCode::F6, ElementState::Pressed, false);
    assert!(app.clock.paused());
    app.keyboard_input(KeyCode::F6, ElementState::Pressed, false);
    assert!(!app.clock.paused());
    app.keyboard_input(KeyCode::Space, ElementState::Pressed, false);
    assert!(!app.clock.paused(), "Space is nobody's now");
    let [general, _] = view::hud::controls(&app.settings);
    assert!(general.contains(&("F6".to_string(), "PAUSE".to_string())));
    assert!(general.iter().any(|(k, _)| k == "ARROWS"));
    // A missing file is not an error; a broken one reports and defaults.
    let mut none = App::new();
    none.settings_path = dir.join("nothing.ron");
    none.load_settings();
    assert_eq!(none.settings, Settings::default());
    assert!(none.settings_error.is_none());
    std::fs::write(dir.join("broken.ron"), "(ui_scale: \"big\")").unwrap();
    let mut broken = App::new();
    broken.settings_path = dir.join("broken.ron");
    broken.load_settings();
    assert_eq!(broken.settings, Settings::default());
    assert!(broken.settings_error.is_some());
    // DEFAULTS restores everything and keeps it.
    app.quit_to_title();
    press(&mut app, ShellAction::Settings);
    press(&mut app, ShellAction::ResetSettings);
    assert_eq!(app.settings, Settings::default());
    assert_eq!(app.ui_scale(), view::settings::DEFAULT_UI_SCALE);
    assert!(std::fs::read_to_string(&path).unwrap().contains("Space"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&app.replays_dir);
}

/// What happens to the side stacks up in the corner (`docs/03` §6.3):
/// an age reached, a technology researched, an attack with its place,
/// a loss; a notice with a place is clicked to put the camera there;
/// attacks in one area are one notice in twenty seconds.
///
/// REQ: UX-NOTIFY-01
#[test]
fn notices_stack_in_the_corner_and_a_click_puts_the_camera_there() {
    let mut app = app();
    let (store, _, _) = research_settlement(&mut app);
    draw(&mut app);
    assert!(app
        .notices
        .shown()
        .iter()
        .any(|n| n.kind == NoticeKind::Age && n.text == "TOOL AGE"));
    app.issue(CommandKind::Research {
        building: store,
        tech: tech::STONE_MINING,
    });
    step(
        &mut app,
        tech::info(tech::STONE_MINING).unwrap().ticks() + 3,
    );
    draw(&mut app);
    assert!(app
        .notices
        .shown()
        .iter()
        .any(|n| n.kind == NoticeKind::Research && n.text == "STONE MINING RESEARCHED"));
    // An enemy clubman on a villager of ours: the alarm, with its place.
    let villager = spawn(&mut app, kinds::VILLAGER, 30, 30);
    app.sim.issue(Command {
        player: 1,
        kind: CommandKind::Spawn {
            kind: kinds::CLUBMAN,
            pos: Vec2Fx::from_int(31, 30),
        },
    });
    step(&mut app, 3);
    let enemy = {
        let w = app.sim.world();
        w.slots()
            .find(|s| w.owner[s.index()] == 1 && w.kind[s.index()] == kinds::CLUBMAN)
            .map(|s| w.id_at(s))
            .unwrap()
    };
    app.sim.issue(Command {
        player: 1,
        kind: CommandKind::Attack {
            ids: vec![enemy],
            target: villager,
        },
    });
    let now = Instant::now();
    let mut ticks = 0;
    while ticks < 400
        && !app
            .notices
            .shown()
            .iter()
            .any(|n| n.kind == NoticeKind::Attack)
    {
        app.tick_once(now);
        ticks += 1;
    }
    let attack = app
        .notices
        .shown()
        .iter()
        .find(|n| n.kind == NoticeKind::Attack)
        .cloned()
        .expect("the alarm is on the stack");
    let (x, y) = attack.tile.expect("with its place");
    draw(&mut app);
    let jump = app
        .hud
        .buttons
        .iter()
        .find(|b| matches!(b.action, Action::Jump(_)) && b.label == "UNDER ATTACK")
        .cloned()
        .expect("a notice to click");
    assert!(jump.x < 20.0 && jump.y + jump.h <= 720.0 - BOTTOM_PANEL);
    app.camera.look_at_tile(x, y);
    let there = app.camera.focus;
    app.camera.look_at_tile(5.0, 5.0);
    assert_ne!(app.camera.focus, there);
    app.left_press(jump.x + 4.0, jump.y + 4.0);
    app.left_release(jump.x + 4.0, jump.y + 4.0);
    assert_eq!(app.camera.focus, there, "the click looks where it happened");
    assert!(app.selection.ids.is_empty(), "and selects nothing");
    // The villager dies: a loss. Attacks in one area stay one notice
    // per twenty seconds however many alarms the fight raises.
    let mut ticks = 0;
    while ticks < 2000
        && !app
            .notices
            .shown()
            .iter()
            .any(|n| n.kind == NoticeKind::Loss)
    {
        app.tick_once(now);
        ticks += 1;
    }
    assert!(app
        .notices
        .shown()
        .iter()
        .any(|n| n.kind == NoticeKind::Loss && n.text == "VILLAGER LOST"));
    let attacks: Vec<u64> = app
        .notices
        .shown()
        .iter()
        .filter(|n| n.kind == NoticeKind::Attack)
        .map(|n| n.tick)
        .collect();
    for w in attacks.windows(2) {
        assert!(w[1] - w[0] >= view::notify::ATTACK_TICKS, "{attacks:?}");
    }
}

/// The M6 acceptance (`docs/06`): from the title, a skirmish is set up
/// and played to the victory screen, saved in the middle, reloaded, and
/// watched back as a replay, every step through the screens' buttons and
/// the window's handlers and none through a terminal. The native half,
/// the same by hand on the Mac, is recorded in `docs/10` when it is done.
///
/// REQ: RM-M6-01
#[test]
fn a_full_skirmish_is_played_to_victory_saved_reloaded_and_watched_back() {
    let saves = scratch("acceptance-saves");
    let replays = scratch("acceptance-replays");
    let _ = std::fs::remove_dir_all(&saves);
    let _ = std::fs::remove_dir_all(&replays);
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.settings.edge_scroll = false;
    app.settings_path = scratch("acceptance-settings").join("settings.ron");
    app.apply_settings();
    app.saves_dir = saves.clone();
    app.replays_dir = replays.clone();
    assert_eq!(app.shell, Shell::Title);
    // NEW GAME: one Easy opponent on a Tiny map, START.
    press(&mut app, ShellAction::NewGame);
    app.setup.seed = 8;
    app.preview();
    press(&mut app, ShellAction::Adjust(Field::Size, -1));
    assert_eq!(app.setup.size, MapSize::Tiny);
    press(&mut app, ShellAction::Adjust(Field::Difficulty(0), -1));
    assert_eq!(app.setup.opponents, vec![Difficulty::Easy]);
    press(&mut app, ShellAction::Start);
    assert_eq!(app.shell, Shell::Match);
    // The test drives every tick itself: a redraw must not add ticks of
    // its own from the wall clock, since the ticks are compared below.
    app.clock.set_paused(true);
    // Half a minute in, a quick save.
    let now = Instant::now();
    for _ in 0..600 {
        app.tick_once(now);
    }
    assert!(!app.keyboard_input(KeyCode::F5, ElementState::Pressed, false));
    let saved_hash = app.sim.state_hash();
    assert_eq!(save::list(&saves).len(), 1);
    // The player's army, raised the way a test can, goes for the enemy
    // town and then for whatever of theirs still stands, as a player
    // would from the minimap, until the town is out.
    let (ex, ey) = app.sim.starts()[1];
    for i in 0..40 {
        app.issue(CommandKind::Spawn {
            kind: kinds::CLUBMAN,
            pos: Vec2Fx::from_int(ex + 8 + i % 8, ey + 8 + i / 8),
        });
    }
    for _ in 0..3 {
        app.tick_once(now);
    }
    let army: Vec<EntityId> = {
        let w = app.sim.world();
        w.slots()
            .filter(|s| w.owner[s.index()] == ME && w.kind[s.index()] == kinds::CLUBMAN)
            .map(|s| w.id_at(s))
            .collect()
    };
    assert_eq!(army.len(), 40);
    app.issue(CommandKind::SetStance {
        ids: army.clone(),
        stance: Stance::Aggressive,
    });
    let mut ticks = 0;
    while app.sim.winner().is_none() && ticks < 12_000 {
        if ticks % 100 == 0 {
            let target = {
                let w = app.sim.world();
                w.slots()
                    .filter(|s| {
                        w.owner[s.index()] == 1
                            && w.dying[s.index()] == 0
                            && w.health[s.index()] > sim::Fx::ZERO
                    })
                    .map(|s| w.pos[s.index()])
                    .next()
            };
            if let Some(target) = target {
                app.issue(CommandKind::AttackMove {
                    ids: army.clone(),
                    target,
                });
            }
        }
        app.tick_once(now);
        ticks += 1;
    }
    assert_eq!(
        app.sim.winner(),
        Some(ME),
        "the town is out within ten minutes"
    );
    draw(&mut app);
    assert_eq!(app.results, ResultsState::Shown);
    assert_eq!(app.results_now().heading, "VICTORY");
    let (final_hash, final_tick) = (app.sim.state_hash(), app.sim.tick());
    press(&mut app, ShellAction::QuitToTitle);
    assert_eq!(app.shell, Shell::Title);
    assert_eq!(save::replays::list(&replays).len(), 1);
    // LOAD GAME: the save resumes in the middle of the match.
    press(&mut app, ShellAction::LoadGame);
    press(&mut app, ShellAction::Load(0));
    assert_eq!(app.shell, Shell::Match);
    app.clock.set_paused(true);
    assert_eq!(app.sim.tick(), 600);
    assert_eq!(app.sim.state_hash(), saved_hash);
    assert_eq!(app.opponents.len(), 1);
    for _ in 0..20 {
        app.tick_once(now);
    }
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    press(&mut app, ShellAction::QuitToTitle);
    press(&mut app, ShellAction::QuitToTitle);
    assert_eq!(app.shell, Shell::Title);
    // WATCH REPLAY: the match that was won, back to its last tick.
    press(&mut app, ShellAction::WatchReplay);
    let row = app
        .replays
        .iter()
        .position(|e| e.summary.tick == final_tick)
        .expect("the won match is listed");
    press(&mut app, ShellAction::Watch(row));
    assert_eq!(app.shell, Shell::Match);
    assert!(app.playback.is_some());
    while !app.playback_over() {
        app.tick_once(now);
    }
    assert_eq!(app.sim.tick(), final_tick);
    assert_eq!(app.sim.state_hash(), final_hash);
    draw(&mut app);
    assert_eq!(app.results_now().heading, "REPLAY OVER");
    press(&mut app, ShellAction::QuitToTitle);
    assert_eq!(app.shell, Shell::Title);
    let _ = std::fs::remove_dir_all(&saves);
    let _ = std::fs::remove_dir_all(&replays);
}

/// The last side standing wins on the results screen; quitting a live
/// match to the title takes two clicks, and Escape disarms the first.
///
/// REQ: GD-WIN-01
#[test]
fn victory_shows_the_results_and_quitting_a_live_match_takes_two_clicks() {
    let mut app = app();
    two_sides(&mut app);
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    press(&mut app, ShellAction::QuitToTitle);
    assert!(app.menu && app.confirm == Some(ShellAction::QuitToTitle));
    assert_eq!(app.shell, Shell::Match);
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    assert!(!app.menu && app.confirm.is_none());
    // The other side falls.
    let theirs: Vec<_> = {
        let w = app.sim.world();
        w.slots()
            .filter(|s| w.owner[s.index()] == 1)
            .map(|s| w.id_at(s))
            .collect()
    };
    for id in theirs {
        app.sim.issue(Command {
            player: 1,
            kind: CommandKind::Despawn { id },
        });
    }
    step(&mut app, 3);
    draw(&mut app);
    assert_eq!(app.sim.winner(), Some(ME));
    assert_eq!(app.results, ResultsState::Shown);
    let r = app.results_now();
    assert_eq!(r.heading, "VICTORY");
    assert_eq!(r.why, "EVERY OTHER SIDE IS OUT");
    assert!(r.sides[0].standing && !r.sides[1].standing);
    assert!(shell_button(&app, ShellAction::KeepWatching).enabled);
    press(&mut app, ShellAction::QuitToTitle);
    assert_eq!(
        app.shell,
        Shell::Title,
        "a decided match needs no second click"
    );
}

fn step(app: &mut App, ticks: u32) {
    for _ in 0..ticks {
        app.sim.step();
    }
    app.sim.check().unwrap();
}

fn spawn(app: &mut App, kind: u16, x: i32, y: i32) -> EntityId {
    app.issue(CommandKind::Spawn {
        kind,
        pos: Vec2Fx::from_int(x, y),
    });
    step(app, 3);
    app.sim
        .world()
        .slots()
        .filter(|s| app.sim.world().kind[s.index()] == kind)
        .map(|s| app.sim.world().id_at(s))
        .last()
        .unwrap()
}

fn draw(app: &mut App) {
    app.prev_pos.clone_from(&app.sim.world().pos);
    app.frame();
}

fn button(app: &App, label: &str) -> view::hud::Button {
    let b = app.hud.buttons.iter().find(|b| b.label == label).unwrap();
    assert!(b.enabled, "{label}: {}", b.reason);
    b.clone()
}

fn click(app: &mut App, b: &view::hud::Button) {
    app.left_press(b.x + b.w * 0.5, b.y + b.h * 0.5);
}

fn map_pixel(app: &App, u: f32, v: f32) -> (f32, f32) {
    let mm = app.minimap_rect();
    (
        mm.cx + (u - v) * mm.w * 0.5,
        mm.cy + (u + v - 1.0) * mm.h * 0.5,
    )
}

#[test]
fn minimap_clicks_and_scrubbing_take_priority_over_hud_and_placement() {
    let mut app = app();
    let unit = spawn(&mut app, kinds::VILLAGER, 8, 8);
    app.selection.set(vec![unit]);
    for viewport in [(1280.0, 720.0), (800.0, 600.0), (2560.0, 1600.0)] {
        app.camera.viewport = viewport;
        for (u, v) in [
            (0.0625, 0.0625),
            (0.5, 0.5),
            (0.9375, 0.9375),
            (0.875, 0.125),
        ] {
            app.camera.look_at_tile(2.0, 2.0);
            app.build_mode = Some(kinds::HOUSE);
            let (px, py) = map_pixel(&app, u, v);
            app.input.cursor = Some((px, py));
            app.left_press(px, py);
            let mut expected = app.camera;
            expected.look_at_tile(u * 48.0, v * 48.0);
            assert_eq!(app.camera.focus, expected.focus);
            assert!(app.input.scrubbing);
            assert!(app.selection.drag_from.is_none());
            assert_eq!(app.build_mode, Some(kinds::HOUSE));
            app.left_release(px, py);
            assert!(!app.input.scrubbing);
            assert_eq!(app.selection.ids, vec![unit]);
        }
    }
    let mm = app.minimap_rect();
    app.left_press(mm.cx, mm.cy);
    let (px, py) = map_pixel(&app, 0.25, 0.75);
    app.input
        .cursor_moved(&mut app.camera, mm, (48, 48), px, py);
    let mut expected = app.camera;
    expected.look_at_tile(12.0, 36.0);
    assert_eq!(app.camera.focus, expected.focus);
    app.left_release(px, py);
    assert_eq!(app.selection.ids, vec![unit]);
    step(&mut app, 3);
    assert_eq!(
        app.sim.world().len(),
        1,
        "minimap navigation must not place a house"
    );
}

#[test]
fn minimap_right_click_issues_moves_and_town_center_rallies() {
    let mut app = app();
    let unit = spawn(&mut app, kinds::VILLAGER, 8, 8);
    let tc = spawn(&mut app, kinds::TOWN_CENTER, 16, 16);
    app.selection.set(vec![unit]);
    let (px, py) = map_pixel(&app, 0.75, 0.75);
    app.right_press(px, py);
    step(&mut app, 3);
    assert_eq!(
        app.sim.world().order[unit.index()],
        Order::Move {
            target: Vec2Fx::from_int(36, 36)
        }
    );
    app.selection.set(vec![tc]);
    let (px, py) = map_pixel(&app, 0.5, 0.5);
    app.right_press(px, py);
    step(&mut app, 3);
    assert_eq!(
        app.sim.world().production[tc.index()]
            .as_ref()
            .unwrap()
            .rally,
        Some(Rally::Point(Vec2Fx::from_int(24, 24)))
    );
    app.build_mode = Some(kinds::HOUSE);
    app.right_press(px, py);
    assert_eq!(app.build_mode, None, "right-click still cancels placement");
}

#[test]
fn hud_outside_the_minimap_diamond_does_not_issue_world_commands() {
    let mut app = app();
    let unit = spawn(&mut app, kinds::VILLAGER, 8, 8);
    app.selection.set(vec![unit]);
    let mm = app.minimap_rect();
    let px = mm.cx + mm.w * 0.5;
    let py = mm.cy + mm.h * 0.5;
    assert!(mm.to_uv(px, py).is_none());
    let before = app.camera.focus;
    app.left_press(px, py);
    app.left_release(px, py);
    app.right_press(px, py);
    step(&mut app, 3);
    assert_eq!(app.camera.focus, before);
    assert_eq!(app.selection.ids, vec![unit]);
    assert_eq!(app.sim.world().order[unit.index()], Order::Idle);
}

/// What a finished technology or age opened is ringed on the panels
/// (`docs/03` §6.3) while its notice stays up. A technology finishing
/// after one later in the table is news too: the side's list is in id
/// order, so the app compares it rather than counting it.
#[test]
fn what_a_finished_technology_opens_is_ringed_on_the_panels_for_a_while() {
    let mut app = app();
    let (store, tc, _) = research_settlement(&mut app);
    let barracks = app
        .sim
        .world()
        .slots()
        .find(|s| app.sim.world().kind[s.index()] == kinds::BARRACKS)
        .map(|s| app.sim.world().id_at(s))
        .unwrap();
    let ringed = |app: &mut App, building: EntityId, action: Action| {
        app.selection.set(vec![building]);
        draw(app);
        app.hud
            .buttons
            .iter()
            .find(|b| b.action == action)
            .unwrap_or_else(|| panic!("no {action:?}"))
            .fresh
    };
    // The Tool Age opened the next age and the Tool Age technologies.
    assert!(ringed(&mut app, tc, Action::Research(tech::AGE_BRONZE)));
    assert!(ringed(&mut app, store, Action::Research(tech::WOODWORKING)));
    assert!(!ringed(&mut app, tc, Action::Train(kinds::VILLAGER)));

    // Toolworking, then Woodworking, which comes before it in the table.
    for t in [tech::TOOLWORKING, tech::WOODWORKING] {
        app.issue(CommandKind::Research {
            building: store,
            tech: t,
        });
        step(&mut app, tech::info(t).unwrap().ticks() + 3);
        draw(&mut app);
    }
    let researched: Vec<&str> = app
        .notices
        .shown()
        .iter()
        .filter(|n| n.kind == NoticeKind::Research)
        .map(|n| n.text.as_str())
        .collect();
    assert_eq!(
        researched,
        ["TOOLWORKING RESEARCHED", "WOODWORKING RESEARCHED"]
    );

    // The axe opens the axeman at the Barracks, until the notice is gone.
    app.issue(CommandKind::Research {
        building: barracks,
        tech: tech::AXE,
    });
    step(&mut app, tech::info(tech::AXE).unwrap().ticks() + 3);
    assert!(ringed(&mut app, barracks, Action::Train(kinds::AXEMAN)));
    step(&mut app, view::hud::FRESH_TICKS as u32);
    assert!(!ringed(&mut app, barracks, Action::Train(kinds::AXEMAN)));
}

fn research_settlement(app: &mut App) -> (EntityId, EntityId, EntityId) {
    // The Storehouse has a lower ID than the TC, so mixed selection shows
    // its queue while a search for a trainer would mistakenly return the TC.
    let store = spawn(app, kinds::STOREHOUSE, 10, 10);
    let tc = spawn(app, kinds::TOWN_CENTER, 16, 16);
    spawn(app, kinds::BARRACKS, 22, 22);
    let market = spawn(app, kinds::MARKET, 28, 28);
    app.issue(CommandKind::Research {
        building: tc,
        tech: tech::AGE_TOOL,
    });
    step(app, tech::info(tech::AGE_TOOL).unwrap().ticks() + 3);
    assert_eq!(app.sim.player(ME).unwrap().age, Age::Tool);
    (store, tc, market)
}

#[test]
fn storehouse_and_market_unqueue_refund_research_from_click_and_hotkey() {
    let mut app = app();
    let (store, _, market) = research_settlement(&mut app);
    for (building, technology) in [(store, tech::WOODWORKING), (market, tech::DOMESTICATION)] {
        for use_hotkey in [false, true] {
            app.selection.set(vec![building]);
            draw(&mut app);
            let before = app.sim.player(ME).unwrap().stockpile;
            let research = app
                .hud
                .buttons
                .iter()
                .find(|b| b.action == Action::Research(technology))
                .unwrap()
                .clone();
            assert!(research.enabled);
            click(&mut app, &research);
            step(&mut app, 3);
            assert!(app.sim.tech_queued(ME, technology));
            let cost = tech::info(technology).unwrap().cost;
            assert_eq!(
                app.sim.player(ME).unwrap().stockpile,
                std::array::from_fn(|i| before[i] - cost[i])
            );
            draw(&mut app);
            let cancel = button(&app, "UNQUEUE");
            if use_hotkey {
                assert!(app.hotkey(cancel.hotkey));
            } else {
                click(&mut app, &cancel);
            }
            step(&mut app, 3);
            assert!(!app.sim.tech_queued(ME, technology));
            assert!(!app.sim.player(ME).unwrap().has_researched(technology));
            assert_eq!(app.sim.player(ME).unwrap().stockpile, before);
            draw(&mut app);
            assert!(!app.hud.buttons.iter().any(|b| b.label == "UNQUEUE"));
        }
    }
}

#[test]
fn mixed_selection_unqueues_the_displayed_building_not_another_trainer() {
    let mut app = app();
    let (store, tc, _) = research_settlement(&mut app);
    app.issue(CommandKind::Research {
        building: store,
        tech: tech::WOODWORKING,
    });
    app.issue(CommandKind::Train {
        building: tc,
        kind: kinds::VILLAGER,
    });
    step(&mut app, 3);
    let before = app.sim.player(ME).unwrap().stockpile;
    app.selection.set(vec![store, tc]);
    draw(&mut app);
    let cancel = button(&app, "UNQUEUE");
    click(&mut app, &cancel);
    step(&mut app, 3);
    assert!(!app.sim.tech_queued(ME, tech::WOODWORKING));
    let q = app.sim.world().production[tc.index()].as_ref().unwrap();
    assert_eq!(q.queue.len(), 1);
    assert_eq!(q.queue[0].item, Item::Unit(kinds::VILLAGER));
    let refund = tech::info(tech::WOODWORKING).unwrap().cost;
    assert_eq!(
        app.sim.player(ME).unwrap().stockpile,
        std::array::from_fn(|i| before[i] + refund[i])
    );
    // The TC's own cancel path continues to work.
    app.selection.set(vec![tc]);
    draw(&mut app);
    assert!(app.hotkey('X'));
    step(&mut app, 3);
    assert!(app.sim.world().production[tc.index()]
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
}

/// Soldiers' commands from the panel and the mouse: attack-move and
/// patrol pick a point, a right-click on an enemy attacks, stance and
/// formation buttons issue their commands, and a corpse is not selectable.
///
/// REQ: UX-CMD-02
/// REQ: UX-CMD-03
/// REQ: UX-CMD-07
#[test]
fn soldiers_attack_move_patrol_and_change_stance_from_the_panel() {
    let mut app = app();
    let club = spawn(&mut app, kinds::CLUBMAN, 10, 10);
    let bow = spawn(&mut app, kinds::BOWMAN, 11, 10);
    // An enemy, made passive so nothing happens until it is ordered.
    app.sim.issue(Command {
        player: 1,
        kind: CommandKind::Spawn {
            kind: kinds::CLUBMAN,
            pos: Vec2Fx::from_int(14, 10),
        },
    });
    step(&mut app, 3);
    let enemy = app
        .sim
        .world()
        .slots()
        .find(|s| app.sim.world().owner[s.index()] == 1)
        .map(|s| app.sim.world().id_at(s))
        .unwrap();
    app.sim.issue(Command {
        player: 1,
        kind: CommandKind::SetStance {
            ids: vec![enemy],
            stance: Stance::Passive,
        },
    });
    step(&mut app, 3);
    app.selection.set(vec![club, bow]);
    app.camera.look_at_tile(12.0, 10.0);
    draw(&mut app);

    // Attack-move is `A` (`UX-CMD-02`), which no longer pans: the arrows
    // do by default. The key arms targeting, as the button does.
    assert!(!app.input.is_pan_key(KeyCode::KeyA), "A is not a pan key");
    assert!(app.input.is_pan_key(KeyCode::ArrowLeft));
    assert!(app.hotkey('A'), "A arms attack-move");
    assert_eq!(app.targeting, Some(Targeting::AttackMove));
    app.targeting = None;
    // The button arms targeting, a click on the ground fires.
    let commands = app.sim.replay().commands.len();
    let attack_move = button(&app, "ATTACK MOVE");
    assert_eq!(attack_move.hotkey, 'A');
    click(&mut app, &attack_move);
    assert_eq!(app.targeting, Some(Targeting::AttackMove));
    draw(&mut app);
    assert!(button(&app, "CANCEL").enabled, "the grid offers a way out");
    let (px, py) = app.camera.to_window(
        view::iso::project(20.0, 10.0, 0.0).0,
        view::iso::project(20.0, 10.0, 0.0).1,
    );
    app.left_press(px, py);
    assert_eq!(app.targeting, None);
    assert_eq!(app.sim.replay().commands.len(), commands + 1);
    step(&mut app, 3);
    assert!(matches!(
        app.sim.world().order[app.sim.world().slot(club).unwrap().index()],
        Order::AttackMove { .. }
    ));

    // Patrol by hotkey, cancelled by escape before any click.
    draw(&mut app);
    assert!(app.hotkey('P'));
    assert_eq!(app.targeting, Some(Targeting::Patrol));
    assert!(!app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false));
    assert_eq!(app.targeting, None);

    // A right-click on the enemy attacks it.
    let commands = app.sim.replay().commands.len();
    draw(&mut app);
    let ep = app.sim.world().pos[app.sim.world().slot(enemy).unwrap().index()];
    let (ex, ey) = (view::fx_to_f32(ep.x), view::fx_to_f32(ep.y));
    let g = view::iso::project(ex, ey, view::iso::ground_height(app.sim.map(), ex, ey));
    let (px, py) = app.camera.to_window(g.0, g.1 - 8.0);
    app.right_press(px, py);
    assert_eq!(
        app.sim.replay().commands.len(),
        commands + 1,
        "an attack was issued"
    );
    step(&mut app, 3);
    assert!(matches!(
        app.sim.world().order[app.sim.world().slot(bow).unwrap().index()],
        Order::Attack { target, .. } if target == enemy
    ));

    // Stance and formation from the panel.
    draw(&mut app);
    let aggressive = button(&app, "AGGRESSIVE");
    click(&mut app, &aggressive);
    let formation = button(&app, "FORM: LINE");
    click(&mut app, &formation);
    step(&mut app, 3);
    let ci = app.sim.world().slot(club).unwrap().index();
    assert_eq!(app.sim.world().stance[ci], Stance::Aggressive);
    assert_eq!(
        app.sim.world().formation[ci],
        Formation::Box,
        "the next one round"
    );
    draw(&mut app);
    assert!(app.hud.buttons.iter().any(|b| b.label == "[AGGRESSIVE]"));

    // Kill the enemy: its corpse is not picked, so a click there deselects.
    for _ in 0..20 * 40 {
        app.sim.step();
        if app
            .sim
            .world()
            .slot(enemy)
            .is_none_or(|s| app.sim.world().dying[s.index()] > 0)
        {
            break;
        }
    }
    let es = app
        .sim
        .world()
        .slot(enemy)
        .expect("the corpse is still there");
    assert!(app.sim.world().dying[es.index()] > 0);
    draw(&mut app);
    let ep = app.sim.world().pos[es.index()];
    let (ex, ey) = (view::fx_to_f32(ep.x), view::fx_to_f32(ep.y));
    let g = view::iso::project(ex, ey, view::iso::ground_height(app.sim.map(), ex, ey));
    let (px, py) = app.camera.to_window(g.0, g.1 - 4.0);
    let picked = selection::pick(&app.scene, &app.atlas, &app.camera, &app.sim, px, py);
    assert_ne!(picked, Some(enemy), "a corpse is not a target");
}

/// The window position of a ground point, lifted `lift` pixels.
/// Right-click on a damaged building of the player's with villagers
/// selected repairs it (`UX-CMD-01`'s row): the cursor says so, the click
/// issues it, and the villager walks up and mends.
///
/// REQ: GD-BUILD-02
#[test]
fn villagers_repair_a_damaged_building_on_a_right_click() {
    let mut app = app();
    let house = spawn(&mut app, kinds::HOUSE, 12, 12);
    let vill = spawn(&mut app, kinds::VILLAGER, 8, 12);
    app.sim.issue(Command {
        player: 1,
        kind: CommandKind::Spawn {
            kind: kinds::AXEMAN,
            pos: Vec2Fx::from_int(15, 12),
        },
    });
    step(&mut app, 3);
    let axe = app
        .sim
        .world()
        .slots()
        .find(|s| app.sim.world().owner[s.index()] == 1)
        .map(|s| app.sim.world().id_at(s))
        .unwrap();
    app.sim.issue(Command {
        player: 1,
        kind: CommandKind::Attack {
            ids: vec![axe],
            target: house,
        },
    });
    let max = Fx::from_int(kinds::info(kinds::HOUSE).max_health);
    let hi = app.sim.world().slot(house).unwrap().index();
    for _ in 0..1200 {
        if app.sim.world().health[hi] < max / 2 {
            break;
        }
        app.sim.step();
    }
    let hurt = app.sim.world().health[hi];
    assert!(hurt < max, "the axeman did damage");
    app.sim.issue(Command {
        player: 1,
        kind: CommandKind::Despawn { id: axe },
    });
    step(&mut app, 3);

    app.camera.look_at_tile(12.0, 12.0);
    app.selection.set(vec![vill]);
    draw(&mut app);
    let (px, py) = on_screen(&app, 12.5, 12.5, 12.0);
    assert!(
        matches!(app.hovered_target(px, py), Some(Target::Repair)),
        "the cursor offers repair over the damaged house"
    );
    let commands = app.sim.replay().commands.len();
    app.right_press(px, py);
    assert_eq!(app.sim.replay().commands.len(), commands + 1);
    assert!(matches!(
        app.sim.replay().commands.last().unwrap().1.kind,
        CommandKind::Repair { .. }
    ));
    for _ in 0..600 {
        app.sim.step();
        if app.sim.world().health[hi] >= max {
            break;
        }
    }
    assert_eq!(app.sim.world().health[hi], max, "mended");
    let vi = app.sim.world().slot(vill).unwrap().index();
    step(&mut app, 2);
    assert_eq!(app.sim.world().order[vi], Order::Idle);
    // Whole again, the house is no longer a repair target.
    draw(&mut app);
    assert!(!matches!(app.hovered_target(px, py), Some(Target::Repair)));
}

/// With Shift held a right-click is a waypoint (`UX-CMD-04`): the
/// villager finishes the first trip, then takes the second, and the panel
/// says what is queued.
///
/// REQ: UX-CMD-04
#[test]
fn shift_right_click_queues_a_waypoint_and_the_unit_takes_it_after() {
    let mut app = app();
    let vill = spawn(&mut app, kinds::VILLAGER, 10, 10);
    app.camera.look_at_tile(12.0, 12.0);
    app.selection.set(vec![vill]);
    draw(&mut app);
    let (px, py) = on_screen(&app, 14.5, 10.5, 0.0);
    app.right_press(px, py);
    app.modifiers = ModifiersState::SHIFT;
    let (qx, qy) = on_screen(&app, 14.5, 14.5, 0.0);
    app.right_press(qx, qy);
    app.modifiers = ModifiersState::empty();
    let replay = app.sim.replay();
    let last = &replay.commands.last().unwrap().1.kind;
    assert!(matches!(last, CommandKind::Queued(_)), "{last:?}");
    step(&mut app, 3);
    let vi = app.sim.world().slot(vill).unwrap().index();
    assert!(matches!(app.sim.world().order[vi], Order::Move { .. }));
    assert_eq!(
        app.sim.world().queue_at(vi).len(),
        1,
        "one waypoint behind it"
    );
    // The line and the flag are drawn for the selected villager
    // (`UX-CMD-11`): overlay sprites with no entity behind them.
    let overlays_before = app
        .scene
        .sprites
        .iter()
        .filter(|s| s.slot == u32::MAX)
        .count();
    draw(&mut app);
    let overlays = app
        .scene
        .sprites
        .iter()
        .filter(|s| s.slot == u32::MAX)
        .count();
    assert!(
        overlays > overlays_before,
        "marks on the ground: {overlays}"
    );
    // The first trip ends near the first point, the second begins.
    for _ in 0..400 {
        app.sim.step();
        if app.sim.world().queue_at(vi).is_empty() {
            break;
        }
    }
    let p = app.sim.world().pos[vi];
    assert!(
        (view::fx_to_f32(p.x) - 14.5).abs() < 1.5 && (view::fx_to_f32(p.y) - 10.5).abs() < 1.5,
        "at the first point when the second was taken: {p:?}"
    );
    assert!(matches!(app.sim.world().order[vi], Order::Move { .. }));
    for _ in 0..400 {
        app.sim.step();
        if app.sim.world().order[vi] == Order::Idle {
            break;
        }
    }
    let p = app.sim.world().pos[vi];
    assert!(
        (view::fx_to_f32(p.y) - 14.5).abs() < 1.5,
        "and arrived at the second: {p:?}"
    );
}

/// Right-click on an animal with villagers selected hunts it
/// (`GD-ECON-06`): the cursor says so and the click sends them.
///
/// REQ: GD-ECON-06
#[test]
fn villagers_hunt_an_animal_on_a_right_click() {
    let mut app = app();
    app.sim = Simulation::new(
        3,
        SimConfig {
            map: MapSpec {
                kind: MapKind::Inland,
                size: 64,
                players: 2,
            },
            wander: false,
            ..SimConfig::default()
        },
    );
    let w = app.sim.world();
    let vill = w
        .slots()
        .find(|s| w.owner[s.index()] == 0 && w.kind[s.index()] == kinds::VILLAGER)
        .map(|s| w.id_at(s))
        .unwrap();
    let vp = w.pos[w.slot(vill).unwrap().index()];
    // The nearest gazelle, walked into sight first: what the fog hides
    // cannot be clicked.
    let gazelle = w
        .slots()
        .filter(|s| w.kind[s.index()] == kinds::GAZELLE)
        .min_by_key(|s| vp.distance_sq_raw(w.pos[s.index()]))
        .map(|s| w.id_at(s))
        .unwrap();
    let gp = w.pos[w.slot(gazelle).unwrap().index()];
    let (gx, gy) = (view::fx_to_f32(gp.x), view::fx_to_f32(gp.y));
    app.sim.issue(Command {
        player: 0,
        kind: CommandKind::Move {
            ids: vec![vill],
            target: gp,
        },
    });
    for _ in 0..1200 {
        let t = sim::nav::tile_of(gp);
        if app.sim.fog(0).unwrap().visible(t.0, t.1) {
            break;
        }
        app.sim.step();
    }
    app.sim.issue(Command {
        player: 0,
        kind: CommandKind::Stop { ids: vec![vill] },
    });
    step(&mut app, 3);
    app.camera = Camera::new(64, 64, (1280.0, 720.0));
    app.camera.look_at_tile(gx, gy);
    app.selection.set(vec![vill]);
    draw(&mut app);
    let (px, py) = on_screen(&app, gx, gy, 8.0);
    assert!(
        matches!(app.hovered_target(px, py), Some(Target::Hunt)),
        "the cursor offers the hunt: {:?}",
        app.hovered_target(px, py)
    );
    let commands = app.sim.replay().commands.len();
    app.right_press(px, py);
    assert_eq!(app.sim.replay().commands.len(), commands + 1);
    let replay = app.sim.replay();
    assert!(matches!(
        replay.commands.last().unwrap().1.kind,
        CommandKind::Attack { target, .. } if target == gazelle
    ));
    step(&mut app, 3);
    let vi = app.sim.world().slot(vill).unwrap().index();
    assert!(matches!(
        app.sim.world().order[vi],
        Order::Attack {
            then: sim::Then::Hunt(_),
            ..
        }
    ));
}

/// A farm's panel holds its own reseed switch (`GD-ECON-05`): R on a
/// selected farm flips that farm and no other, and the Town Center's R
/// sets them all.
///
/// REQ: GD-ECON-05
#[test]
fn r_on_a_farm_flips_that_farm_and_on_the_town_center_every_farm() {
    let mut app = app();
    let tc = spawn(&mut app, kinds::TOWN_CENTER, 20, 20);
    let a = spawn(&mut app, kinds::FARM, 12, 12);
    let b = spawn(&mut app, kinds::FARM, 16, 12);
    app.selection.set(vec![a]);
    draw(&mut app);
    assert_eq!(button(&app, "RESEED ON").action, Action::ToggleFarmReseed);
    assert!(app.hotkey('R'));
    step(&mut app, 4);
    let pl = app.sim.player(ME).unwrap();
    assert!(!pl.farm_reseeds(a), "the selected farm is off");
    assert!(pl.farm_reseeds(b), "the other is not");
    assert!(pl.auto_reseed, "nor the side");
    draw(&mut app);
    assert!(app.hud.buttons.iter().any(|b| b.label == "RESEED OFF"));

    app.selection.set(vec![tc]);
    draw(&mut app);
    assert_eq!(button(&app, "RESEED ON").action, Action::ToggleReseed);
    assert!(app.hotkey('R'));
    step(&mut app, 4);
    let pl = app.sim.player(ME).unwrap();
    assert!(
        !pl.auto_reseed && !pl.farm_reseeds(a) && !pl.farm_reseeds(b),
        "all off"
    );
    assert!(pl.reseed_exceptions.is_empty());
}

/// A panel letter is moved on the settings screen's second page, kept in
/// the file, and answers in a match to its new key and not its old one;
/// the button shows the new key (`GD-A11Y-02`).
///
/// REQ: GD-A11Y-02
#[test]
fn a_panel_letter_moved_on_the_settings_screen_answers_to_its_new_key() {
    let mut app = app();
    let path = app.settings_path.clone();
    app.shell = Shell::Title;
    press(&mut app, ShellAction::Settings);
    press(
        &mut app,
        ShellAction::SettingsPage(view::SettingsPage::Letters),
    );
    press(&mut app, ShellAction::RebindLetter('H'));
    assert_eq!(app.capturing, Some(view::Capture::Letter('H')));
    assert!(!app.keyboard_input(KeyCode::F6, ElementState::Pressed, false));
    assert_eq!(app.capturing, None);
    assert_eq!(app.settings.letter_key('H'), "F6");
    assert!(std::fs::read_to_string(&path).unwrap().contains("F6"));
    // A key a general control holds is refused, with the reason.
    press(&mut app, ShellAction::RebindLetter('B'));
    app.keyboard_input(KeyCode::Space, ElementState::Pressed, false);
    assert!(app.settings_error.as_deref().unwrap().contains("PAUSE"));
    assert_eq!(app.settings.letter_key('B'), "KeyB");

    // In a match: F6 places a house, H does nothing, the button says F6.
    app.shell = Shell::Match;
    let v = spawn(&mut app, kinds::VILLAGER, 10, 10);
    app.selection.set(vec![v]);
    draw(&mut app);
    let house = app
        .hud
        .buttons
        .iter()
        .find(|b| b.action == Action::Build(kinds::HOUSE))
        .unwrap()
        .clone();
    assert_eq!(house.hotkey, 'H', "the letter stays the command's");
    assert!(house.tip[0].ends_with("(F6)"), "{:?}", house.tip);
    app.keyboard_input(KeyCode::KeyH, ElementState::Pressed, false);
    assert_eq!(app.build_mode, None, "H is free now");
    app.keyboard_input(KeyCode::F6, ElementState::Pressed, false);
    assert_eq!(app.build_mode, Some(kinds::HOUSE));
    let [_, orders] = view::hud::controls(&app.settings);
    assert!(orders
        .iter()
        .any(|(k, what)| k == "F6" && what.contains("HOUSE")));
}

fn on_screen(app: &App, x: f32, y: f32, lift: f32) -> (f32, f32) {
    let g = view::iso::project(x, y, view::iso::ground_height(app.sim.map(), x, y));
    app.camera.to_window(g.0, g.1 - lift)
}

/// Garrison by right-click, out again from the panel, and a wall run
/// dragged from the defences page (`UX-CMD-09`, `UX-PLACE-03`).
///
/// REQ: UX-CMD-09
/// REQ: UX-PLACE-03
#[test]
fn units_garrison_on_a_right_click_and_walls_are_dragged_from_the_defences_page() {
    let mut app = app();
    let tc = spawn(&mut app, kinds::TOWN_CENTER, 12, 12);
    let a = spawn(&mut app, kinds::CLUBMAN, 16, 12);
    let b = spawn(&mut app, kinds::CLUBMAN, 16, 13);
    app.camera.look_at_tile(12.0, 12.0);
    app.selection.set(vec![a, b]);
    draw(&mut app);

    // Over our Town Center the cursor offers garrison, and the click sends them in.
    let (px, py) = on_screen(&app, 12.5, 12.5, 24.0);
    assert!(matches!(app.hovered_target(px, py), Some(Target::Garrison)));
    let commands = app.sim.replay().commands.len();
    app.right_press(px, py);
    assert_eq!(app.sim.replay().commands.len(), commands + 1);
    for _ in 0..300 {
        app.sim.step();
        let w = app.sim.world();
        if [a, b]
            .iter()
            .all(|u| w.slot(*u).is_some_and(|s| w.inside[s.index()] == Some(tc)))
        {
            break;
        }
    }
    let w = app.sim.world();
    assert!(w.inside[w.slot(a).unwrap().index()] == Some(tc), "went in");
    draw(&mut app);
    assert!(
        app.selection.ids.is_empty(),
        "inside, they leave the selection"
    );
    let (px, py) = on_screen(&app, 16.5, 12.5, 4.0);
    assert!(
        selection::pick(&app.scene, &app.atlas, &app.camera, &app.sim, px, py).is_none(),
        "and cannot be picked where they stood"
    );

    // The building's panel shows them and lets them out.
    app.selection.set(vec![tc]);
    draw(&mut app);
    let out = button(&app, "ALL OUT");
    assert!(
        out.reason.starts_with("LET THE 2 INSIDE OUT"),
        "{}",
        out.reason
    );
    click(&mut app, &out);
    step(&mut app, 3);
    let w = app.sim.world();
    assert!(w.inside[w.slot(a).unwrap().index()].is_none());
    assert!(w.inside[w.slot(b).unwrap().index()].is_none());
    draw(&mut app);
    assert!(!button_enabled(&app, "ALL OUT"), "nobody inside now");

    // The Tool Age, for the palisade.
    let store = spawn(&mut app, kinds::STOREHOUSE, 6, 6);
    let _ = spawn(&mut app, kinds::BARRACKS, 6, 18);
    let _ = store;
    app.issue(CommandKind::Research {
        building: tc,
        tech: tech::AGE_TOOL,
    });
    step(&mut app, tech::info(tech::AGE_TOOL).unwrap().ticks() + 5);
    assert_eq!(app.sim.player(ME).unwrap().age, sim::Age::Tool);

    // A villager: DEFENCES opens the page, PALISADE arms the wall, a drag
    // places the run, with the villager sent to its first segment.
    let vill = spawn(&mut app, kinds::VILLAGER, 18, 8);
    app.selection.set(vec![vill]);
    draw(&mut app);
    assert!(app.hud.buttons.iter().all(|b| b.label != "PALISADE"));
    let defences = button(&app, "DEFENCES");
    click(&mut app, &defences);
    assert!(app.defences);
    draw(&mut app);
    assert!(button_enabled(&app, "BACK"));
    assert!(app.hud.buttons.iter().all(|b| b.label != "HOUSE"));
    let palisade = button(&app, "PALISADE");
    click(&mut app, &palisade);
    assert_eq!(app.build_mode, Some(kinds::PALISADE_WALL));
    assert!(!app.defences);
    let wood = app.sim.player(ME).unwrap().stockpile[1];
    let commands = app.sim.replay().commands.len();
    let (px, py) = on_screen(&app, 20.5, 8.5, 0.0);
    app.input.cursor = Some((px, py));
    app.left_press(px, py);
    assert_eq!(app.wall_from, Some((20, 8)));
    let (qx, qy) = on_screen(&app, 20.5, 12.5, 0.0);
    app.input.cursor = Some((qx, qy));
    draw(&mut app);
    assert!(
        !app.hud.sprites.is_empty() && app.run_status().starts_with("5 PALISADE WALL 25 WOOD"),
        "{}",
        app.run_status()
    );
    app.left_release(qx, qy);
    assert_eq!(
        app.sim.replay().commands.len(),
        commands + 5,
        "five segments"
    );
    assert_eq!(app.build_mode, None, "placed; shift would keep placing");
    step(&mut app, 3);
    assert_eq!(app.sim.player(ME).unwrap().stockpile[1], wood - 25);
    let sites: Vec<_> = app
        .sim
        .world()
        .slots()
        .filter(|s| app.sim.world().kind[s.index()] == kinds::PALISADE_WALL)
        .collect();
    assert_eq!(sites.len(), 5);
    assert!(matches!(
        app.sim.world().order[app.sim.world().slot(vill).unwrap().index()],
        Order::Build { .. }
    ));
}

fn button_enabled(app: &App, label: &str) -> bool {
    app.hud
        .buttons
        .iter()
        .any(|b| b.label == label && b.enabled)
}

/// The units answer as they are told: a click on one of the player's
/// villagers is its selection call and a right-click order its bark,
/// each in the same input call, before a tick has passed; a panel
/// button clicks and a greyed one buzzes; and twelve villagers on one
/// tree are at most four chop voices at once, each at its own pitch.
///
/// REQ: UX-AUDIO-01
/// REQ: UX-AUDIO-02
#[test]
fn units_answer_at_once_buttons_click_and_a_woodline_is_four_voices() {
    let mut app = app();
    two_sides(&mut app);
    app.clock.set_paused(true);
    let v = spawn(&mut app, kinds::VILLAGER, 16, 10);
    app.camera.look_at_tile(16.5, 10.5);
    draw(&mut app);
    let _ = plays(&mut app);
    // Click the middle of its sprite as drawn.
    let slot = app.sim.world().slot(v).unwrap().index() as u32;
    let sprite = app
        .scene
        .sprites
        .iter()
        .find(|s| s.slot == slot && !s.screen)
        .cloned()
        .expect("the villager is drawn");
    let (x0, y0) = app.camera.to_window(sprite.x, sprite.y);
    let z = app.camera.zoom();
    let (px, py) = (x0 + sprite.w * z * 0.5, y0 + sprite.h * z * 0.6);
    app.left_press(px, py);
    app.left_release(px, py);
    assert_eq!(app.selection.ids, vec![v], "the click selected it");
    let heard = plays(&mut app);
    assert!(
        heard
            .iter()
            .any(|p| p.cue == Cue::Select(Class::Villager) && p.bus == Bus::Voice),
        "{heard:?}"
    );
    let tick = app.sim.tick();
    let (qx, qy) = on_screen(&app, 20.5, 12.5, 0.0);
    app.right_press(qx, qy);
    let heard = plays(&mut app);
    assert_eq!(app.sim.tick(), tick, "no tick has passed");
    assert!(
        heard.iter().any(|p| p.cue == Cue::Ack(Class::Villager)),
        "the bark: {heard:?}"
    );
    // The panel: HOUSE is affordable and clicks; a building the age
    // refuses buzzes and does not click.
    draw(&mut app);
    let house = button(&app, "HOUSE");
    click(&mut app, &house);
    let heard = plays(&mut app);
    assert!(
        heard
            .iter()
            .any(|p| p.cue == Cue::Click && p.bus == Bus::Ui),
        "{heard:?}"
    );
    app.do_action(Action::Cancel);
    let _ = plays(&mut app);
    draw(&mut app);
    let greyed = app
        .hud
        .buttons
        .iter()
        .find(|b| !b.enabled)
        .cloned()
        .expect("something the Stone Age refuses");
    click(&mut app, &greyed);
    let heard = plays(&mut app);
    assert!(heard.iter().any(|p| p.cue == Cue::Invalid), "{heard:?}");
    assert!(
        !heard.iter().any(|p| p.cue == Cue::Click),
        "a refusal is not a click"
    );
    // The woodline: twelve on one tree.
    let tree = spawn(&mut app, kinds::TREE, 24, 24);
    let ids: Vec<EntityId> = (0..12)
        .map(|k| spawn(&mut app, kinds::VILLAGER, 20 + k % 4, 20 + k / 4))
        .collect();
    app.issue(CommandKind::Gather { ids, node: tree });
    step(&mut app, 200);
    // Voices are busy in wall time; let the last ones end.
    std::thread::sleep(Duration::from_millis(300));
    let _ = plays(&mut app);
    // The app's own tick, which is where the events are heard.
    for _ in 0..sim::WORK_PERIOD {
        app.tick_once(Instant::now());
    }
    let heard = plays(&mut app);
    let chops: Vec<&Play> = heard
        .iter()
        .filter(|p| p.cue == Cue::Work(Task::Chop))
        .collect();
    assert!(
        !chops.is_empty() && chops.len() <= audio::MAX_VOICES,
        "{} chops in one period: {heard:?}",
        chops.len()
    );
    assert!(chops.iter().all(|p| p.bus == Bus::World));
    assert!(
        chops.len() == 1 || chops.iter().any(|p| (p.rate - chops[0].rate).abs() > 1e-4),
        "the pitches differ"
    );
}

/// The four bus volumes are on the settings screen in steps of ten, kept
/// in the file and applied to the mixer at once.
#[test]
fn bus_volumes_are_set_on_the_settings_screen_and_kept() {
    let mut app = app();
    app.shell = Shell::Title;
    press(&mut app, ShellAction::Settings);
    press(&mut app, ShellAction::Volume(Bus::Music, -1));
    press(&mut app, ShellAction::Volume(Bus::Music, -1));
    assert_eq!(app.settings.volume(Bus::Music), 50);
    assert!((app.mixer.volume(Bus::Music) - 0.5).abs() < 1e-6);
    let text = std::fs::read_to_string(&app.settings_path).unwrap();
    assert_eq!(Settings::from_ron(&text).unwrap().volume(Bus::Music), 50);
    for _ in 0..12 {
        press(&mut app, ShellAction::Volume(Bus::Ui, -1));
    }
    assert_eq!(app.settings.volume(Bus::Ui), 0, "floors at silent");
    assert_eq!(app.mixer.volume(Bus::Ui), 0.0);
    press(&mut app, ShellAction::Volume(Bus::Ui, 1));
    assert_eq!(app.settings.volume(Bus::Ui), 10);
    press(&mut app, ShellAction::ResetSettings);
    assert_eq!(app.settings.volume(Bus::Music), 70, "the default");
}

/// The beds are positional (`docs/05` §5.1): the explored field around
/// the villager, in the middle of the view, sits in the middle; with the
/// camera moved so it lies to the left, the field's bed moves left.
#[test]
fn a_bed_sits_toward_the_side_of_the_view_its_ground_is_on() {
    let mut app = app();
    two_sides(&mut app);
    app.clock.set_paused(true);
    let field = |app: &mut App| {
        app.speaker
            .take_fades()
            .into_iter()
            .find(|f| f.layer == Layer::Bed(Bed::Field))
    };
    app.camera.look_at_tile(8.0, 8.0);
    draw(&mut app);
    let middle = field(&mut app).expect("the field");
    assert!(middle.level > 0.0 && middle.pan.abs() < 0.1, "{middle:?}");
    app.camera.look_at_tile(16.0, 0.0);
    step(&mut app, SURVEY_TICKS as u32);
    draw(&mut app);
    let left = field(&mut app).expect("the field moved");
    assert!(left.pan < -0.3, "{left:?}");
    assert!(left.level > 0.0);
}

/// The score follows the match: the Stone stem fades in at the start and
/// the field's bed sits under it; the Tool Age cross-fades the stems over
/// four seconds; six units fighting in view bring the combat stem in; and
/// the title has none of it but its own theme, which the match's start
/// fades out.
#[test]
fn the_score_follows_the_age_and_the_fight_and_the_beds_the_ground() {
    let mut app = app();
    two_sides(&mut app);
    app.clock.set_paused(true);
    // The explored ground is around the villager; only what is on screen
    // is heard.
    app.camera.look_at_tile(8.0, 8.0);
    draw(&mut app);
    let fades = app.speaker.take_fades();
    assert!(
        fades.contains(&Fade {
            layer: Layer::Stem(Age::Stone),
            level: 1.0,
            ms: CROSSFADE_MS,
            pan: 0.0
        }),
        "{fades:?}"
    );
    let field = fades
        .iter()
        .find(|f| f.layer == Layer::Bed(Bed::Field))
        .expect("the field under the camera");
    assert!(
        field.level > 0.0 && field.level <= BED_GAIN,
        "{}",
        field.level
    );
    assert!(
        !fades
            .iter()
            .any(|f| f.layer == Layer::Bed(Bed::Surf) && f.level > 0.0),
        "no water here"
    );
    draw(&mut app);
    assert!(app.speaker.take_fades().is_empty(), "steady");
    // The Tool Age: the two buildings it asks for, then the research.
    let tc = spawn(&mut app, kinds::TOWN_CENTER, 12, 12);
    spawn(&mut app, kinds::STOREHOUSE, 16, 8);
    spawn(&mut app, kinds::BARRACKS, 16, 16);
    let age = tech::all()
        .iter()
        .find(|t| t.advances_age() == Some(Age::Tool))
        .expect("the Tool Age advance");
    app.issue(CommandKind::Research {
        building: tc,
        tech: age.id,
    });
    step(&mut app, age.seconds as u32 * 20 + 40);
    assert_eq!(app.sim.player(ME).unwrap().age, Age::Tool);
    draw(&mut app);
    let fades = app.speaker.take_fades();
    assert!(
        fades.contains(&Fade {
            layer: Layer::Stem(Age::Stone),
            level: 0.0,
            ms: CROSSFADE_MS,
            pan: 0.0
        }),
        "{fades:?}"
    );
    assert!(fades.contains(&Fade {
        layer: Layer::Stem(Age::Tool),
        level: 1.0,
        ms: CROSSFADE_MS,
        pan: 0.0
    }));
    // Six clubmen sent at an enemy in view.
    app.camera.look_at_tile(30.0, 30.0);
    let mine: Vec<EntityId> = (0..6)
        .map(|k| spawn(&mut app, kinds::CLUBMAN, 28 + k, 28))
        .collect();
    app.sim.issue(Command {
        player: 1,
        kind: CommandKind::Spawn {
            kind: kinds::CLUBMAN,
            pos: Vec2Fx::from_int(31, 31),
        },
    });
    step(&mut app, 3);
    let theirs = {
        let w = app.sim.world();
        w.slots()
            .find(|s| w.kind[s.index()] == kinds::CLUBMAN && w.owner[s.index()] == 1)
            .map(|s| w.id_at(s))
            .expect("the enemy")
    };
    app.issue(CommandKind::Attack {
        ids: mine,
        target: theirs,
    });
    step(&mut app, 10);
    draw(&mut app);
    let fades = app.speaker.take_fades();
    assert!(
        fades.contains(&Fade {
            layer: Layer::Combat,
            level: 1.0,
            ms: COMBAT_IN_MS,
            pan: 0.0
        }),
        "{fades:?}"
    );
    // The title: everything out but its theme, in.
    app.shell = Shell::Title;
    draw(&mut app);
    let fades = app.speaker.take_fades();
    for layer in [
        Layer::Stem(Age::Tool),
        Layer::Combat,
        Layer::Bed(Bed::Field),
    ] {
        assert!(
            fades.iter().any(|f| f.layer == layer && f.level == 0.0),
            "{layer:?} out: {fades:?}"
        );
    }
    assert!(
        fades.contains(&Fade {
            layer: Layer::Title,
            level: 1.0,
            ms: CROSSFADE_MS,
            pan: 0.0
        }),
        "the title's theme: {fades:?}"
    );
}

/// A hint comes in context and is drawn, its count goes to the settings
/// file at once, the second time is the last, and HINTS OFF on the
/// settings screen ends them; a refused click that is short of a resource
/// flashes it on the bar and says so, where a refusal for another reason
/// only buzzes.
#[test]
fn hints_are_counted_in_the_file_and_a_short_click_flashes_the_bar() {
    let mut app = app();
    two_sides(&mut app);
    app.clock.set_paused(true);
    let v = spawn(&mut app, kinds::VILLAGER, 12, 12);
    // A villager is selected and nobody gathers, and the side has no
    // house at all: of the two hints due, being housed is the urgent one.
    app.selection.set(vec![v]);
    draw(&mut app);
    let hint = app.hud.hint.clone().expect("a hint");
    assert!(hint.contains("HOUSED"), "{hint}");
    let text = std::fs::read_to_string(&app.settings_path).unwrap();
    assert!(text.contains("housed"), "counted at once: {text}");
    assert_eq!(app.settings.hints_shown.get("housed"), Some(&1));
    draw(&mut app);
    assert!(app.hud.hint.is_some(), "still up");
    // Off on the settings screen: gone, and none come.
    app.shell_action(ShellAction::ToggleHints);
    assert!(!app.settings.hints);
    draw(&mut app);
    assert_eq!(app.hud.hint, None);
    app.shell_action(ShellAction::ToggleHints);
    assert!(app.settings.hints);
    // A player with wood and nothing else: the Town Center, refused for
    // a Government Centre, only buzzes; a villager at the Town Center,
    // short of food, flashes FOOD on the bar and plays the line.
    let mut poor = Simulation::new(
        1,
        SimConfig {
            map: MapSpec {
                kind: MapKind::Flat,
                size: 48,
                players: 2,
            },
            starting_stockpile: [0, 250, 0, 0],
            wander: false,
            ..SimConfig::default()
        },
    );
    for (player, kind, x, y) in [
        (0, kinds::VILLAGER, 10, 10),
        (0, kinds::TOWN_CENTER, 14, 14),
        (1, kinds::VILLAGER, 40, 40),
    ] {
        poor.issue(Command {
            player,
            kind: CommandKind::Spawn {
                kind,
                pos: Vec2Fx::from_int(x, y),
            },
        });
    }
    for _ in 0..3 {
        poor.step();
    }
    app.sim = poor;
    app.prev_pos.clone_from(&app.sim.world().pos);
    let own = |app: &App, kind: u16| {
        let w = app.sim.world();
        w.slots()
            .find(|s| w.kind[s.index()] == kind && w.owner[s.index()] == 0)
            .map(|s| w.id_at(s))
            .unwrap()
    };
    let (v, tc) = (own(&app, kinds::VILLAGER), own(&app, kinds::TOWN_CENTER));
    app.selection.set(vec![v]);
    draw(&mut app);
    let _ = plays(&mut app);
    let tc_button = app
        .hud
        .buttons
        .iter()
        .find(|b| b.label == "TOWN CTR")
        .cloned()
        .expect("the town center button");
    assert!(
        !tc_button.enabled && tc_button.lacks == [false; 4],
        "{:?}",
        tc_button.lacks
    );
    click(&mut app, &tc_button);
    let heard = plays(&mut app);
    assert!(heard.iter().any(|p| p.cue == Cue::Invalid), "{heard:?}");
    assert!(app.flash.is_none(), "no flash for a rule");
    app.selection.set(vec![tc]);
    draw(&mut app);
    let _ = plays(&mut app);
    let train = app
        .hud
        .buttons
        .iter()
        .find(|b| b.label == "VILLAGER")
        .cloned()
        .expect("the villager button");
    assert!(
        !train.enabled && train.lacks == [true, false, false, false],
        "{:?}",
        train.lacks
    );
    click(&mut app, &train);
    let heard = plays(&mut app);
    assert!(heard.iter().any(|p| p.cue == Cue::Poor), "{heard:?}");
    assert_eq!(app.flash.map(|(_, l)| l), Some([true, false, false, false]));
    draw(&mut app);
    assert!(app.hud.sprites.len() > 40, "the bar drew with its flash");
}

/// A trade boat right-clicked onto another side's Dock trades there
/// (`GD-NAVAL-04`).
///
/// REQ: GD-NAVAL-04
#[test]
fn a_right_click_sends_a_trade_boat_to_another_sides_dock() {
    let mut app = app();
    let boat = spawn(&mut app, kinds::TRADE_BOAT, 10, 10);
    app.sim.issue(Command {
        player: 1,
        kind: CommandKind::Spawn {
            kind: kinds::DOCK,
            pos: sim::nav::building_centre(13, 10, 3),
        },
    });
    // In sight of the boat, so it can be picked.
    step(&mut app, 3);
    let dock = app
        .sim
        .world()
        .slots()
        .find(|s| app.sim.world().kind[s.index()] == kinds::DOCK)
        .map(|s| app.sim.world().id_at(s))
        .unwrap();
    app.selection.set(vec![boat]);
    app.camera.look_at_tile(12.0, 10.0);
    draw(&mut app);
    let d = app.sim.world().pos[app.sim.world().slot(dock).unwrap().index()];
    let (px, py) = on_screen(&app, view::fx_to_f32(d.x), view::fx_to_f32(d.y), 6.0);
    app.right_press(px, py);
    assert!(matches!(
        app.sim.replay().commands.last().unwrap().1.kind,
        CommandKind::Trade { dock: d, .. } if d == dock
    ));
}

/// A transport with someone aboard, right-clicked onto land, sails there
/// to put them ashore; empty, it just goes (`GD-NAVAL-03`).
///
/// REQ: GD-NAVAL-03
#[test]
fn a_right_click_on_land_unloads_a_full_transport() {
    let mut app = app();
    let boat = spawn(&mut app, kinds::TRANSPORT, 10, 10);
    let man = spawn(&mut app, kinds::CLUBMAN, 11, 10);
    app.issue(CommandKind::Garrison {
        ids: vec![man],
        building: boat,
    });
    step(&mut app, 20);
    assert_eq!(app.sim.garrison_of(boat), vec![man], "aboard");
    app.selection.set(vec![boat]);
    app.camera.look_at_tile(16.0, 16.0);
    draw(&mut app);
    let (px, py) = on_screen(&app, 20.5, 20.5, 0.0);
    app.right_press(px, py);
    assert!(matches!(
        app.sim.replay().commands.last().unwrap().1.kind,
        CommandKind::Unload { ref ids, .. } if *ids == vec![boat]
    ));
    // Everyone ashore from the panel, where it lies.
    draw(&mut app);
    let b = button(&app, "ALL ASHORE");
    click(&mut app, &b);
    assert!(matches!(
        app.sim.replay().commands.last().unwrap().1.kind,
        CommandKind::Ungarrison { building } if building == boat
    ));
}

/// Two scenarios of a campaign written to a scratch directory: the first
/// is won by a trigger, the second lost by one.
fn scratch_campaign(name: &str) -> Vec<save::campaigns::Campaign> {
    let dir = scratch(name);
    let _ = std::fs::remove_dir_all(&dir);
    let camp = dir.join("tale");
    std::fs::create_dir_all(&camp).unwrap();
    std::fs::write(
        camp.join("campaign.ron"),
        r#"(title: "A Tale", about: "Two parts.", scenarios: ["one", "two"])"#,
    )
    .unwrap();
    std::fs::write(
        camp.join("one.ron"),
        r#"(title: "The First", briefing: ["It begins."], seed: Some(7),
            map: Generated(kind: Flat, size: 48),
            sides: [(name: "Thebes", control: Player), (name: "Raiders", control: Computer(1))],
            placements: [(kind: "Villager", owner: 0, at: (10, 10)),
                         (kind: "Villager", owner: 1, at: (38, 38))],
            objectives: [(id: "hold", text: "Hold the river", goal: Scripted),
                         (id: "late", text: "Count the grain", goal: Scripted, hidden: true)],
            triggers: [(then: [Say("The river is yours to hold.")]),
                       (when: [After(1)], then: [Show("late")]),
                       (when: [After(2)], then: [Complete("hold"), Complete("late")])])"#,
    )
    .unwrap();
    std::fs::write(
        camp.join("two.ron"),
        r#"(title: "The Second", map: Generated(kind: Flat, size: 48),
            sides: [(name: "Thebes", control: Player)],
            placements: [(kind: "Villager", owner: 0, at: (10, 10))],
            objectives: [(id: "x", text: "Survive", goal: Scripted)],
            triggers: [(when: [After(1)], then: [Lose("The walls fell")])])"#,
    )
    .unwrap();
    let (campaigns, errors) = save::campaigns::load_all(&dir);
    assert!(errors.is_empty(), "{errors:?}");
    campaigns
}

/// A campaign is played from the title: its scenarios are listed, the
/// second locked until the first is won; the briefing gives the story
/// and the objectives; the match is the scenario, with the computer's
/// side played by the AI; the narrator speaks and objectives come and
/// are done on the HUD; the win is kept on disk and opens the next,
/// whose loss says why and can be tried again.
///
/// REQ: GD-CAMP-05
#[test]
fn a_campaign_is_briefed_played_won_kept_and_the_next_one_opens() {
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.input.edge_scroll = false;
    app.settings_path = scratch("campaign-settings").join("settings.ron");
    app.progress_path = scratch("campaign-progress").join("campaigns.ron");
    let _ = std::fs::remove_file(&app.progress_path);
    app.saves_dir = scratch("campaign-saves");
    app.replays_dir = scratch("campaign-replays");
    app.speaker = Speaker::Recorder(Default::default());
    app.campaigns = scratch_campaign("campaign-dir");
    app.campaign_error = None;
    app.load_progress();
    assert_eq!(app.shell, Shell::Title);

    press(&mut app, ShellAction::Campaigns);
    assert_eq!(app.shell, Shell::Campaigns);
    draw(&mut app);
    // The diorama plays behind the screen, and the panel stands over it
    // rather than over a plain backdrop.
    let first = app
        .diorama
        .as_ref()
        .expect("the diorama is up")
        .sim()
        .tick();
    app.last_frame = Instant::now() - Duration::from_millis(100);
    draw(&mut app);
    assert!(
        app.diorama.as_ref().unwrap().sim().tick() > first,
        "and plays on"
    );
    assert!(shell_button(&app, ShellAction::Brief(0, 0)).enabled);
    let locked = shell_button(&app, ShellAction::Brief(0, 1));
    assert!(!locked.enabled && !locked.reason.is_empty());
    // Its reason is kept, but nothing is drawn past the panel's edge.
    let edge = app
        .screen
        .buttons
        .iter()
        .map(|b| b.x + b.w)
        .fold(0.0, f32::max);
    assert!(
        app.screen.sprites.iter().all(|s| s.x <= edge + 40.0),
        "nothing drawn beyond the panel"
    );
    // A locked scenario's briefing is not opened, even when asked for.
    app.shell_action(ShellAction::Brief(0, 1));
    assert_eq!(app.shell, Shell::Campaigns);
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    assert_eq!(app.shell, Shell::Title, "Esc goes back");
    press(&mut app, ShellAction::Campaigns);

    press(&mut app, ShellAction::Brief(0, 0));
    assert_eq!(app.shell, Shell::Briefing);
    let b = app.briefing_now().unwrap();
    assert_eq!(b.paragraphs, vec!["It begins.".to_string()]);
    assert_eq!(
        b.objectives,
        vec!["Hold the river".to_string()],
        "a hidden objective is not told"
    );
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    assert_eq!(app.shell, Shell::Campaigns);
    press(&mut app, ShellAction::Brief(0, 0));
    press(&mut app, ShellAction::Play);
    assert_eq!(app.shell, Shell::Match);
    assert_eq!(app.sim.seed(), 7);
    assert_eq!(app.sim.scenario().unwrap().id, "tale/one");
    assert_eq!(app.opponents.len(), 1);
    assert_eq!(app.opponents[0].player(), 1);
    assert_eq!(app.opponents[0].difficulty(), Difficulty::Standard);
    assert_eq!(app.results, ResultsState::Pending);

    // The narrator's first line, at the start.
    let now = Instant::now();
    app.tick_once(now);
    assert_eq!(
        app.narration.as_ref().map(|(l, _)| l.as_str()),
        Some("The river is yours to hold.")
    );
    draw(&mut app);
    // The hidden objective is shown a second in, and both are done at two.
    for _ in 0..(2 * sim::simulation::TICKS_PER_SECOND + 2) {
        app.tick_once(now);
    }
    let said: Vec<String> = app.notices.shown().iter().map(|n| n.text.clone()).collect();
    assert!(
        said.iter().any(|t| t == "NEW OBJECTIVE: COUNT THE GRAIN"),
        "{said:?}"
    );
    assert!(said.iter().any(|t| t == "DONE: HOLD THE RIVER"), "{said:?}");
    assert_eq!(app.sim.outcome(), Some(&sim::Outcome::Won));
    draw(&mut app);
    assert_eq!(app.results, ResultsState::Shown);
    let r = app.results_now();
    assert_eq!(
        (r.heading.as_str(), r.why.as_str()),
        ("VICTORY", "EVERY OBJECTIVE IS DONE")
    );
    assert_eq!(r.sides[0].name, "THEBES");
    assert_eq!(r.sides[1].name, "RAIDERS");
    assert_eq!(
        r.scenario,
        Some(shell::ScenarioEnd {
            won: true,
            next: true,
            playtest: false,
        })
    );
    // The win is kept, so a restart still has the second open.
    let kept = save::campaigns::Progress::read(&app.progress_path);
    assert!(kept.won.contains("tale/one"), "{kept:?}");

    press(&mut app, ShellAction::NextScenario);
    assert_eq!(app.shell, Shell::Briefing);
    assert_eq!(app.briefing, Some((0, 1)));
    app.keyboard_input(KeyCode::Enter, ElementState::Pressed, false);
    assert_eq!(app.shell, Shell::Match);
    assert_eq!(app.sim.scenario().unwrap().id, "tale/two");
    assert!(app.opponents.is_empty());
    assert!(app.narration.is_none(), "the last scenario's line is gone");
    for _ in 0..(sim::simulation::TICKS_PER_SECOND + 2) {
        app.tick_once(now);
    }
    draw(&mut app);
    assert_eq!(app.results, ResultsState::Shown);
    let r = app.results_now();
    assert_eq!(
        (r.heading.as_str(), r.why.as_str()),
        ("DEFEAT", "THE WALLS FELL")
    );
    assert_eq!(
        r.scenario,
        Some(shell::ScenarioEnd {
            won: false,
            next: false,
            playtest: false,
        })
    );
    assert!(!save::campaigns::Progress::read(&app.progress_path)
        .won
        .contains("tale/two"));

    // Tried again: the same scenario from its start.
    press(&mut app, ShellAction::Retry);
    assert_eq!(app.shell, Shell::Match);
    assert_eq!(app.sim.tick(), 0);
    assert_eq!(app.sim.scenario().unwrap().id, "tale/two");
    assert_eq!(app.results, ResultsState::Pending);
    app.clock.set_paused(false);
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    press(&mut app, ShellAction::Resign);
    press(&mut app, ShellAction::Resign);
    step(&mut app, 3);
    draw(&mut app);
    assert_eq!(app.results, ResultsState::Shown);
    let r = app.results_now();
    assert_eq!(
        (r.heading.as_str(), r.why.as_str()),
        ("DEFEAT", "YOU RESIGNED")
    );
    press(&mut app, ShellAction::Campaigns);
    assert_eq!(app.shell, Shell::Campaigns);
    draw(&mut app);
    assert!(shell_button(&app, ShellAction::Brief(0, 1)).enabled);
}

/// The editor's button for `action` on the screen as last drawn, clicked
/// with the left button or the right.
fn edit(app: &mut App, action: view::editor::EditorAction, left: bool) {
    draw(app);
    let b = shell_button(app, ShellAction::Edit(action));
    let (x, y) = (b.x + b.w * 0.5, b.y + b.h * 0.5);
    if left {
        app.left_press(x, y);
        app.left_release(x, y);
    } else {
        app.right_press(x, y);
    }
}

/// The chip of the editor's list whose label is `label`.
fn chip(app: &mut App, label: &str) -> view::editor::EditorAction {
    draw(app);
    app.screen
        .buttons
        .iter()
        .find(|b| b.label == label)
        .map(|b| match b.action {
            ShellAction::Edit(a) => a,
            other => panic!("{label} is {other:?}"),
        })
        .unwrap_or_else(|| {
            let labels: Vec<&str> = app
                .screen
                .buttons
                .iter()
                .map(|b| b.label.as_str())
                .collect();
            panic!("no chip {label:?} in {labels:?}")
        })
}

fn type_keys(app: &mut App, keys: &[KeyCode]) {
    for &k in keys {
        app.keyboard_input(k, ElementState::Pressed, false);
        app.keyboard_input(k, ElementState::Released, false);
    }
}

/// The scenario editor from the title: a new map painted and built on,
/// the scenario named by typing, saved where the player's own are kept
/// and listed with the campaigns, played as a playtest and back, and
/// opened again from the front door. Leaving with changes unsaved takes a
/// second Escape.
///
/// REQ: GD-CAMP-06
#[test]
fn a_scenario_is_made_in_the_editor_saved_played_and_opened_again() {
    use view::editor::{EditorAction as E, Tool};
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.input.edge_scroll = false;
    app.settings_path = scratch("editor-settings").join("settings.ron");
    app.scenarios_dir = scratch("editor-scenarios");
    let _ = std::fs::remove_dir_all(&app.scenarios_dir);
    app.saves_dir = scratch("editor-saves");
    app.replays_dir = scratch("editor-replays");
    app.speaker = Speaker::Recorder(Default::default());
    app.campaigns.clear();

    press(&mut app, ShellAction::Editor);
    assert_eq!(app.shell, Shell::EditorStart);
    edit(&mut app, E::New(48), true);
    assert_eq!(app.shell, Shell::Editor);
    assert_eq!(app.sim.map().width(), 48);
    assert!(app.viewer.is_none(), "the editor sees everything");

    // Deep water painted where the cursor is.
    edit(&mut app, E::Letter('W'), true);
    edit(&mut app, E::Brush(1), true);
    // Points on open map, clear of the panels and the towns.
    let (px, py) = (1000.0, 330.0);
    let water = app.editor_tile(px, py).expect("the map is there");
    app.input.cursor = Some((px, py));
    app.left_press(px, py);
    app.left_release(px, py);
    assert_eq!(app.sim.map().terrain(water.0, water.1), Terrain::DeepWater);
    // Right click picks a letter up off the ground.
    edit(&mut app, E::Letter('g'), true);
    app.right_press(px, py);
    assert_eq!(app.editor.as_ref().unwrap().letter, 'W');

    // A barracks for the enemy, and none on the water.
    edit(&mut app, E::Tool(Tool::Units), true);
    edit(&mut app, E::Page(1), true);
    edit(&mut app, E::Kind(kinds::BARRACKS), true);
    edit(&mut app, E::Owner(1), true);
    let (bx, by) = (850.0, 200.0);
    assert!(app.editor_tile(bx, by).is_some());
    app.input.cursor = Some((bx, by));
    app.left_press(bx, by);
    app.left_release(bx, by);
    let barracks = |app: &App| {
        let w = app.sim.world();
        w.slots()
            .filter(|s| w.kind[s.index()] == kinds::BARRACKS && w.owner[s.index()] == 1)
            .count()
    };
    assert_eq!(barracks(&app), 1);
    app.left_press(px, py);
    app.left_release(px, py);
    assert_eq!(barracks(&app), 1, "not on deep water");

    // The scenario named by typing into its title.
    edit(&mut app, E::Tool(Tool::Scenario), true);
    let title = chip(&mut app, "A NEW SCENARIO");
    edit(&mut app, title, true);
    assert!(app.editor_typing());
    type_keys(&mut app, &[KeyCode::Backspace; 20]);
    app.modifiers = ModifiersState::SHIFT;
    type_keys(
        &mut app,
        &[KeyCode::KeyN, KeyCode::KeyI, KeyCode::KeyL, KeyCode::KeyE],
    );
    app.modifiers = ModifiersState::empty();
    // Letters typed are not the camera's.
    let focus = app.camera.focus;
    app.input.update_camera(&mut app.camera, 0.1);
    assert_eq!(app.camera.focus, focus);
    type_keys(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.editor.as_ref().unwrap().scenario.title, "NILE");
    // A field stepped on and back.
    let seed = chip(&mut app, "1");
    edit(&mut app, seed, true);
    assert_eq!(app.editor.as_ref().unwrap().scenario.seed, Some(2));
    edit(&mut app, seed, false);
    assert_eq!(app.editor.as_ref().unwrap().scenario.seed, Some(1));

    // Saved, and listed with the player's own.
    edit(&mut app, E::Save, true);
    let file = app.scenarios_dir.join("nile.ron");
    assert!(file.is_file());
    assert!(!app.editor.as_ref().unwrap().dirty);
    let mine = app
        .campaigns
        .iter()
        .find(|c| c.free)
        .expect("the player's own");
    assert_eq!(mine.scenarios[0].title, "NILE");

    // Played from where it stands, and back.
    let camera = app.camera.focus;
    edit(&mut app, E::Playtest, true);
    assert_eq!(app.shell, Shell::Match);
    assert!(app.playtest);
    assert_eq!(app.opponents.len(), 1);
    let now = Instant::now();
    for _ in 0..40 {
        app.tick_once(now);
    }
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    draw(&mut app);
    assert_eq!(
        shell_button(&app, ShellAction::QuitToTitle).label,
        "BACK TO EDITOR"
    );
    press(&mut app, ShellAction::QuitToTitle);
    press(&mut app, ShellAction::QuitToTitle);
    assert_eq!(app.shell, Shell::Editor);
    assert!(!app.playtest);
    assert_eq!(app.camera.focus, camera, "the editor's view kept");
    assert_eq!(app.sim.tick(), 0, "the world is the scenario again");
    assert_eq!(
        std::fs::read_dir(&app.replays_dir).map_or(0, |d| d.count()),
        0,
        "a playtest is not recorded"
    );

    // A change, then Escape twice to leave it.
    edit(&mut app, E::Tool(Tool::Terrain), true);
    let (qx, qy) = (700.0, 250.0);
    app.input.cursor = Some((qx, qy));
    app.left_press(qx, qy);
    app.left_release(qx, qy);
    assert!(app.editor.as_ref().unwrap().dirty);
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    assert_eq!(app.shell, Shell::Editor, "unsaved: the first Escape warns");
    app.keyboard_input(KeyCode::Escape, ElementState::Pressed, false);
    assert_eq!(app.shell, Shell::Title);

    // Opened again from the front door, as it was saved.
    press(&mut app, ShellAction::Editor);
    draw(&mut app);
    assert!(app.screen.buttons.iter().any(|b| b.label == "NILE"));
    edit(&mut app, E::Open(0), true);
    assert_eq!(app.shell, Shell::Editor);
    let e = app.editor.as_ref().unwrap();
    assert_eq!(e.scenario.title, "NILE");
    assert_eq!(e.path.as_deref(), Some(file.as_path()));
    assert_eq!(app.sim.map().terrain(water.0, water.1), Terrain::DeepWater);
    assert_eq!(barracks(&app), 1);
    let _ = std::fs::remove_dir_all(&app.scenarios_dir);
}

/// Pictures of the editor in each tool, drawn by the software rasterizer
/// from the frame the app built, for looking at: written to the folder
/// `NE_SHOT_DIR` names as raw RGBA (`<name>.rgba`, 1280 by 720), and
/// skipped when it names none.
#[test]
fn editor_pictures_for_looking_at() {
    use view::editor::{EditorAction as E, Tool};
    let Some(dir) = std::env::var_os("NE_SHOT_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.input.edge_scroll = false;
    app.scenarios_dir = scratch("editor-pictures");
    app.speaker = Speaker::Recorder(Default::default());
    // The learning campaign's third, opened as a copy.
    press(&mut app, ShellAction::Editor);
    shot(&mut app, &dir.join("editor-start"));
    let raiders = app
        .editor_files
        .iter()
        .position(|(r, _)| r.title == "RAIDERS FROM THE WEST")
        .expect("the shipped scenario is offered");
    edit(&mut app, E::Open(raiders), true);
    app.input.cursor = Some((900.0, 330.0));
    for (tool, name) in [
        (Tool::Terrain, "editor-terrain"),
        (Tool::Units, "editor-units"),
        (Tool::Scenario, "editor-scenario"),
        (Tool::Objectives, "editor-objectives"),
        (Tool::Triggers, "editor-triggers"),
        (Tool::Check, "editor-check"),
    ] {
        edit(&mut app, E::Tool(tool), true);
        if tool == Tool::Units {
            edit(&mut app, E::Page(1), true);
            edit(&mut app, E::Kind(kinds::BARRACKS), true);
        }
        shot(&mut app, &dir.join(name));
    }
    edit(&mut app, E::Tool(Tool::Triggers), true);
    let (r, c) = app
        .editor
        .as_ref()
        .unwrap()
        .panel(&[])
        .rows
        .iter()
        .enumerate()
        .find_map(|(r, row)| {
            row.iter()
                .position(|ch| ch.label.starts_with("'CHOOSE"))
                .map(|c| (r, c))
        })
        .unwrap();
    edit(&mut app, E::Chip(r as u16, c as u8), true);
    shot(&mut app, &dir.join("editor-typing"));
    let _ = std::fs::remove_dir_all(&app.scenarios_dir);
}

/// The frame as last drawn, rasterized and written as raw RGBA.
fn shot(app: &mut App, path: &std::path::Path) {
    draw(app);
    let (w, h) = (1280, 720);
    let mut img = view::raster::Image::new(w, h, [12, 10, 14, 255]);
    if app.shell == Shell::Editor {
        let chunks = view::terrain::build_all(app.sim.map());
        let detail = view::detail::Detail::flat();
        view::raster::draw_terrain(&mut img, &app.camera, &chunks, None, &detail);
    }
    let palette = view::palette::texture();
    view::raster::draw_sprites(
        &mut img,
        &app.camera,
        &app.atlas,
        &palette,
        &app.scene.sprites,
    );
    let ui: Vec<_> = if app.shell == Shell::Editor {
        app.scene.ui.clone()
    } else {
        app.screen.sprites.clone()
    };
    view::raster::draw_sprites(&mut img, &app.camera, &app.atlas, &palette, &ui);
    if app.shell == Shell::Editor {
        view::raster::draw_minimap(&mut img, &Minimap::render(&app.sim), app.minimap_rect());
    }
    std::fs::write(path.with_extension("rgba"), img.to_bytes()).unwrap();
}

/// The shipped scenarios a computer plays are played: Mardonius at Plataea
/// and Lugal-zage-si at Uruk gather and give orders from the first
/// minutes, on the maps they are given.
///
/// REQ: GD-CAMP-01
#[test]
fn the_computer_plays_its_side_of_a_shipped_scenario() {
    for id in ["persian-wars/plataea", "sargon/uruk"] {
        let mut app = App::new();
        app.camera.viewport = (1280.0, 720.0);
        app.progress_path = scratch("computer-progress").join("campaigns.ron");
        app.replays_dir = scratch("computer-replays");
        app.speaker = Speaker::Recorder(Default::default());
        let at = save::campaigns::locate(&app.campaigns, id).expect("a shipped scenario");
        app.briefing = Some(at);
        app.start_scenario();
        assert_eq!(app.opponents.len(), 1, "{id}");
        assert_eq!(app.opponents[0].player(), 1);
        let start = app.sim.player(1).unwrap().stockpile;
        let now = Instant::now();
        for _ in 0..3 * 60 * sim::TICKS_PER_SECOND {
            app.tick_once(now);
        }
        let orders = app
            .sim
            .replay()
            .commands
            .iter()
            .filter(|(_, c)| c.player == 1)
            .count();
        assert!(orders > 10, "{id}: {orders} orders from the computer");
        assert_ne!(
            app.sim.player(1).unwrap().stockpile,
            start,
            "{id}: it gathers and spends"
        );
        assert!(app.sim.outcome().is_none(), "{id}");
    }
}

/// The new art is kept in the file at once but drawn only from the next
/// start: the atlas built at this one is untouched, and the next start's
/// `load_settings` builds it with the colour sets, as `load_art` finds them.
#[test]
fn the_new_art_is_kept_at_once_and_drawn_from_the_next_start() {
    let mut app = app();
    // On out of the box; this start is one with it turned off.
    assert!(app.settings.new_art);
    app.settings.new_art = false;
    assert_eq!(app.atlas.colour_pages, 0, "off, the look is not read");
    let frames = app.atlas.frames().len();
    app.shell_action(ShellAction::ToggleNewArt);
    assert!(app.settings.new_art);
    let text = std::fs::read_to_string(&app.settings_path).unwrap();
    assert!(text.contains("new_art: true"), "{text}");
    assert_eq!(app.atlas.frames().len(), frames, "not until the next start");
    assert_eq!(app.atlas.colour_pages, 0);
    // The next start reads the file and loads the look.
    let mut next = App::new();
    next.settings_path = app.settings_path.clone();
    next.load_settings();
    assert!(next.settings.new_art);
    let (sheets, _) = view::sheets::load_art(
        view::sheets::default_dir().as_deref(),
        view::sheets::look_dir().as_deref(),
        true,
    );
    assert_eq!(
        next.atlas.colour_pages > 0,
        sheets
            .iter()
            .any(|s| s.colour && view::sprites::set_target(&s.name).is_some()),
        "colour pages exactly when there are colour sets to draw"
    );
    // And the ground: its textures and the scenery over it
    // (`docs/look/ground.md`), which the first start had none of.
    assert!(app.ground_art.is_none() && app.scenery.is_empty());
    assert_eq!(
        next.ground_art.is_some(),
        view::sheets::look_dir().is_some_and(|d| d.join("terrain").join("grass.png").exists())
    );
    if next.ground_art.is_some() {
        assert!(!next.scenery.is_empty());
    }
    app.shell_action(ShellAction::ToggleNewArt);
    assert!(!app.settings.new_art);
}

/// The new art's atmosphere (`docs/look/atmosphere.md`) is on out of the
/// box and kept in the file at once when turned off, for a slow machine.
#[test]
fn the_atmosphere_is_on_by_default_and_kept_when_turned_off() {
    let mut app = app();
    assert!(app.settings.atmosphere);
    app.shell_action(ShellAction::ToggleAtmosphere);
    assert!(!app.settings.atmosphere);
    let text = std::fs::read_to_string(&app.settings_path).unwrap();
    assert!(text.contains("atmosphere: false"), "{text}");
    app.shell_action(ShellAction::ToggleAtmosphere);
    assert!(app.settings.atmosphere);
}

/// With the new art on, a match's atlas holds the units its sides can have
/// and no others (`docs/look/units.md`, "Memory"); one that turns up
/// anyway (a cheat's spawn, a scenario's trigger) has its colour set loaded
/// the tick it appears and is never drawn as a placeholder. A priest's
/// convert is always among the sides' units, so needs nothing.
#[test]
fn a_unit_the_match_was_loaded_without_is_loaded_when_it_turns_up() {
    use view::sprites::{Loadout, COLOUR_PAGE};
    let mut app = app();
    app.art = Some(Loadout::FIRST);
    app.sim = Simulation::new(
        1,
        SimConfig {
            map: MapSpec {
                kind: MapKind::Flat,
                size: 48,
                players: 2,
            },
            civs: vec![sim::Civ::Greeks, sim::Civ::Greeks],
            wander: false,
            ..SimConfig::default()
        },
    );
    app.enter_match();
    let have = app.art.unwrap();
    assert!(have.units.contains(kinds::HOPLITE));
    assert!(
        !have.units.contains(kinds::CHARIOT_ARCHER),
        "the Greeks have none"
    );
    let colour = |app: &App, kind| {
        app.atlas
            .frame(kind, 1)
            .is_some_and(|(f, _)| f.page & COLOUR_PAGE != 0)
    };
    assert!(colour(&app, kinds::HOPLITE));
    assert!(!colour(&app, kinds::CHARIOT_ARCHER));
    assert!(!app.atlas.loaded_sets.iter().any(|s| s == "chariot_archer"));
    app.sim.issue(Command {
        player: 0,
        kind: sim::CommandKind::Spawn {
            kind: kinds::CHARIOT_ARCHER,
            pos: sim::nav::centre((20, 20)),
        },
    });
    let now = Instant::now();
    for _ in 0..3 {
        app.tick_once(now);
    }
    assert!(app
        .sim
        .world()
        .slots()
        .any(|s| app.sim.world().kind[s.index()] == kinds::CHARIOT_ARCHER));
    let now_have = app.art.unwrap();
    assert!(now_have.units.contains(kinds::CHARIOT_ARCHER));
    assert!(now_have.covers(have), "nothing else was let go");
    assert!(
        colour(&app, kinds::CHARIOT_ARCHER),
        "drawn from its colour set"
    );
}

/// The HUD's pictures are baked for the scale the window draws at: with the
/// new art's skin on, changing the HUD size in the settings, or the window
/// moving to a display of another density, bakes them again for the new
/// device scale before the next frame, and a replay or the editor, whose
/// viewer is any side, has every architecture's buttons
/// (`docs/look/ui.md`, "Pictures: size").
#[test]
fn the_huds_pictures_are_baked_again_when_the_scale_changes() {
    use view::skin::Pictures;
    use view::sprites::{Architectures, Atlas, ATLAS_PAGE_HEIGHT};
    let mut app = App::new();
    app.camera.viewport = (1280.0, 720.0);
    app.camera.dpi = 1.0;
    app.settings_path = scratch("pictures-scale").join("settings.ron");
    app.replays_dir = scratch("pictures-scale-replays");
    app.apply_settings();
    assert_eq!(app.ui_scale(), view::settings::DEFAULT_UI_SCALE);
    // Nothing to bake while the skin is off.
    app.ensure_pictures();
    assert_eq!(app.atlas.skin_spec(), None);
    // With it on, baked for the scale in use.
    let spec = app.skin_spec();
    assert_eq!(spec.pictures, Pictures::At(1), "125 % on a 1x display");
    app.atlas = Atlas::with_sheets_spec(&[], ATLAS_PAGE_HEIGHT, Some(spec));
    app.ensure_pictures();
    assert_eq!(app.atlas.skin_spec(), Some(spec));
    // The settings screen's HUD size.
    app.settings.ui_scale = 2.0;
    app.apply_settings();
    app.ensure_pictures();
    assert_eq!(app.atlas.skin_spec().unwrap().pictures, Pictures::At(3));
    // A display of twice the density at 100 %: 2x as well; and past the
    // largest, the largest.
    app.settings.ui_scale = 1.0;
    app.apply_settings();
    app.camera.dpi = 2.0;
    app.ensure_pictures();
    assert_eq!(app.atlas.skin_spec().unwrap().pictures, Pictures::At(3));
    app.camera.dpi = 1.0;
    app.ensure_pictures();
    assert_eq!(app.atlas.skin_spec().unwrap().pictures, Pictures::At(0));
    // The buttons are the local player's; every side's in the editor.
    assert_eq!(
        app.skin_spec().buttons,
        Architectures::of_sides(&[app.sim.civ(ME)])
    );
    assert_ne!(app.skin_spec().buttons, Architectures::ALL);
    app.shell = Shell::Editor;
    assert_eq!(app.skin_spec().buttons, Architectures::ALL);
    app.ensure_pictures();
    assert_eq!(app.atlas.skin_spec(), Some(app.skin_spec()));
}

/// Whether the real art is there with its early looks, which the tests of
/// the tiers in use need (`docs/look/buildings.md`, "Only the tiers in
/// use"); they pass without it, having nothing to load.
fn early_looks_exported() -> bool {
    view::sheets::look_dir()
        .is_some_and(|d| d.join("house_early").is_dir() && d.join("house_egyptian_early").is_dir())
}

/// An app with the new art on in a match of the Greeks (the player)
/// against the Egyptians, both in the Stone Age, entered as a match is.
fn tiered_match() -> App {
    let mut app = app();
    app.art = Some(Loadout::FIRST);
    app.sim = Simulation::new(
        1,
        SimConfig {
            map: MapSpec {
                kind: MapKind::Flat,
                size: 48,
                players: 2,
            },
            starting_stockpile: [20_000; 4],
            civs: vec![sim::Civ::Greeks, sim::Civ::Egyptians],
            wander: false,
            ..SimConfig::default()
        },
    );
    app.enter_match();
    app
}

/// Spawns `kind` for `player` at a tile and returns it.
fn spawn_for(app: &mut App, player: u8, kind: u16, x: i32, y: i32) -> EntityId {
    app.sim.issue(Command {
        player,
        kind: CommandKind::Spawn {
            kind,
            pos: Vec2Fx::from_int(x, y),
        },
    });
    tick(app, 3);
    let w = app.sim.world();
    w.slots()
        .filter(|s| w.kind[s.index()] == kind && w.owner[s.index()] == player)
        .map(|s| w.id_at(s))
        .last()
        .unwrap()
}

/// Ticks the match as the window does (the art kept up after each), with
/// every building checked drawn after every tick.
fn tick(app: &mut App, ticks: u32) {
    let now = Instant::now();
    for _ in 0..ticks {
        app.tick_once(now);
        assert_buildings_drawn(app);
    }
}

/// A side's settlement, able to research the Tool Age: a Town Center
/// (which is returned, with where it stands), two buildings of the Stone
/// Age and a house.
fn settle(app: &mut App, player: u8, (x, y): (i32, i32)) -> (EntityId, (i32, i32)) {
    let tc = spawn_for(app, player, kinds::TOWN_CENTER, x, y);
    spawn_for(app, player, kinds::STOREHOUSE, x + 5, y);
    spawn_for(app, player, kinds::BARRACKS, x, y + 5);
    spawn_for(app, player, kinds::HOUSE, x + 5, y + 5);
    (tc, (x, y))
}

/// Starts `player`'s research of `age` at the Town Center `tc` (settled
/// at `at`).
fn research_age(app: &mut App, player: u8, (tc, at): (EntityId, (i32, i32)), age: sim::TechId) {
    if age == tech::AGE_BRONZE {
        spawn_for(app, player, kinds::ARCHERY_RANGE, at.0 - 5, at.1);
        spawn_for(app, player, kinds::MARKET, at.0, at.1 - 5);
    }
    let r = app.sim.can_research(player, tc, age);
    assert!(r.is_ok(), "{r:?}");
    app.sim.issue(Command {
        player,
        kind: CommandKind::Research {
            building: tc,
            tech: age,
        },
    });
    // Commands take effect on the third tick.
    tick(app, 3);
}

/// Ticks of the research at the head of `tc`'s queue to go.
fn research_left(app: &App, (tc, _): (EntityId, (i32, i32))) -> u32 {
    let w = app.sim.world();
    let i = w.slot(tc).unwrap().index();
    let head = w.production[i].as_ref().unwrap().queue[0];
    let sim::Item::Tech(t) = head.item else {
        panic!("not researching")
    };
    tech::info(t).unwrap().ticks() - head.progress
}

/// Waits for the atlas building in the background, then ticks once, which
/// swaps it in.
fn land_art(app: &mut App) {
    let started = Instant::now();
    while app.art_job.as_ref().is_some_and(|j| !j.is_finished()) {
        assert!(
            started.elapsed() < Duration::from_secs(120),
            "the art job hangs"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    tick(app, 1);
}

/// Every Town Center, House, Storehouse and Barracks standing (each with
/// an early look in both architectures) is drawn from a colour frame of
/// its owner's architecture: in its owner's age's tier when the atlas
/// holds that, else in the other tier, never another architecture's, never
/// nothing.
fn assert_buildings_drawn(app: &App) {
    use view::sprites::{arch_index, look_id, Tiers, COLOUR_PAGE, EARLY};
    let have = app.art.unwrap();
    let w = app.sim.world();
    for s in w.slots() {
        let i = s.index();
        let kind = w.kind[i];
        if ![
            kinds::HOUSE,
            kinds::TOWN_CENTER,
            kinds::STOREHOUSE,
            kinds::BARRACKS,
        ]
        .contains(&kind)
        {
            continue;
        }
        let owner = w.owner[i];
        let age = app.sim.player(owner).unwrap().age.index() as u8;
        let arch = app
            .sim
            .civ(owner)
            .map_or(0, |c| arch_index(c.info().architecture));
        let id = app.atlas.variant(kind, age, arch);
        let (f, _) = app.atlas.frame(id, 0).expect("drawn");
        assert_ne!(f.page & COLOUR_PAGE, 0, "in colour");
        let early = look_id(kind, EARLY, arch);
        let late = if arch == 0 {
            kind
        } else {
            look_id(kind, 0, arch)
        };
        let in_tier = have.tiers.covers(Tiers::for_age(arch, age));
        let want = match (age < 2, in_tier) {
            (true, true) | (false, false) => early,
            _ => late,
        };
        assert_eq!(id, want, "kind {kind} of side {owner} in age {age}, {have}");
    }
}

fn loaded(app: &App, set: &str) -> bool {
    app.atlas.loaded_sets.iter().any(|s| s == set)
}

/// Only the tiers in use (`docs/look/buildings.md`, "Memory"): a match
/// starts with each architecture's early look alone; a side nearing the
/// end of its research of the Bronze Age has its architecture's late look
/// built in the background; should the age come first, its buildings are
/// drawn in its early look meanwhile; the built atlas is swapped in, and
/// once no side is in the early look it is let go: two swaps for one side's
/// advance, and none more after.
#[test]
fn ageing_up_loads_the_late_tier_and_lets_the_early_go() {
    use view::sprites::{look_id, Tiers, EARLY};
    if !early_looks_exported() {
        return;
    }
    let mut app = tiered_match();
    let (g, e) = (Some(sim::Civ::Greeks), Some(sim::Civ::Egyptians));
    let have = app.art.unwrap();
    assert_eq!(have.tiers, Tiers::of_sides(&[(g, 0), (e, 0)]));
    for set in [
        "house_early",
        "house_egyptian_early",
        "farm_egyptian",
        "temple",
    ] {
        assert!(loaded(&app, set), "{set}");
    }
    for set in ["house", "house_egyptian", "farm"] {
        assert!(!loaded(&app, set), "{set}");
    }
    let tc = settle(&mut app, 0, (10, 10));
    settle(&mut app, 1, (34, 34));
    research_age(&mut app, 0, tc, tech::AGE_TOOL);
    tick(&mut app, tech::info(tech::AGE_TOOL).unwrap().ticks() + 2);
    assert_eq!(app.sim.player(0).unwrap().age, Age::Tool);
    assert!(
        app.art_job.is_none(),
        "the Tool Age is drawn in the early look"
    );
    research_age(&mut app, 0, tc, tech::AGE_BRONZE);
    tick(&mut app, 1);
    assert!(app.art_job.is_none(), "not yet: a minute and a half to go");
    // Held back, as on a slow machine: the age comes first.
    let (gate, held) = std::sync::mpsc::channel();
    let both = have.with_tiers(have.tiers.union(Tiers::for_age(0, 2)));
    app.art_job = Some(tiers::ArtJob::start_after(
        both,
        app.max_texture,
        app.skin_spec(),
        Some(held),
    ));
    let left = research_left(&app, tc);
    tick(&mut app, left + 1);
    assert_eq!(app.sim.player(0).unwrap().age, Age::Bronze);
    assert_eq!(app.art, Some(have), "not swapped yet");
    assert_eq!(
        app.atlas.variant(kinds::HOUSE, 2, 0),
        look_id(kinds::HOUSE, EARLY, 0)
    );
    draw(&mut app);
    gate.send(()).unwrap();
    land_art(&mut app);
    assert_eq!(app.art_swaps, 1);
    assert_eq!(app.art, Some(both));
    assert_eq!(app.atlas.variant(kinds::HOUSE, 2, 0), kinds::HOUSE);
    assert!(loaded(&app, "house") && loaded(&app, "farm"));
    draw(&mut app);
    // No Greek is in the early look now: it goes, in the background.
    assert!(app.art_job.is_some());
    land_art(&mut app);
    assert_eq!(app.art_swaps, 2);
    assert_eq!(app.art.unwrap().tiers, Tiers::of_sides(&[(g, 2), (e, 0)]));
    assert!(!loaded(&app, "house_early") && loaded(&app, "house_egyptian_early"));
    draw(&mut app);
    tick(&mut app, 200);
    assert!(app.art_job.is_none() && app.art_swaps == 2, "settled");
}

/// The Egyptians' advance, unheld: their late look is built while their
/// research of the Bronze Age has its last seconds to go and is in on the
/// tick the age arrives; their early look stays while the Greeks remember
/// an Egyptian house seen in the Stone Age (drawn as it was seen, so the
/// advance is not given away), and goes once it is seen again. A replay of
/// the match does the same.
#[test]
fn an_early_look_remembered_stays_until_seen_again_and_a_replay_follows() {
    use view::sprites::{look_id, Tiers};
    if !early_looks_exported() {
        return;
    }
    let mut app = tiered_match();
    let (g, e) = (Some(sim::Civ::Greeks), Some(sim::Civ::Egyptians));
    settle(&mut app, 0, (8, 8));
    let tc = settle(&mut app, 1, (34, 34));
    // A Greek scout sees an Egyptian house, and leaves.
    let house = spawn_for(&mut app, 1, kinds::HOUSE, 40, 24);
    let scout = spawn_for(&mut app, 0, kinds::CLUBMAN, 40, 22);
    tick(&mut app, 3);
    app.sim.issue(Command {
        player: 0,
        kind: CommandKind::Despawn { id: scout },
    });
    tick(&mut app, 3);
    let fog = app.sim.fog(0).unwrap();
    assert!(fog.memories().any(|(_, m)| m.id == house && m.age == 0));
    research_age(&mut app, 1, tc, tech::AGE_TOOL);
    tick(&mut app, tech::info(tech::AGE_TOOL).unwrap().ticks() + 2);
    research_age(&mut app, 1, tc, tech::AGE_BRONZE);
    let left = research_left(&app, tc);
    tick(&mut app, left - tiers::COMING_LEAD - 1);
    assert!(app.art_job.is_none());
    tick(&mut app, 1);
    assert!(app.art_job.is_some(), "coming");
    land_art(&mut app);
    assert_eq!(
        app.art.unwrap().tiers,
        Tiers::of_sides(&[(g, 0), (e, 0), (e, 2)])
    );
    let left = research_left(&app, tc);
    tick(&mut app, left);
    assert_eq!(app.sim.player(1).unwrap().age, Age::Bronze);
    assert_eq!(
        app.atlas.variant(kinds::HOUSE, 2, 1),
        look_id(kinds::HOUSE, 0, 1),
        "the late look on the tick the age arrives"
    );
    tick(&mut app, 2 * tiers::REMEMBERED_EVERY as u32);
    assert!(app.art_job.is_none(), "the remembered house keeps it");
    assert!(app.art.unwrap().tiers.early(1));
    // Seen again: as it is now.
    spawn_for(&mut app, 0, kinds::CLUBMAN, 40, 22);
    tick(&mut app, 2 * tiers::REMEMBERED_EVERY as u32);
    land_art(&mut app);
    assert_eq!(app.art.unwrap().tiers, Tiers::of_sides(&[(g, 0), (e, 2)]));
    let swaps = app.art_swaps;
    assert_eq!(swaps, 2);
    // The replay: loaded as the match was, and the tiers follow its ages.
    let replay = app.sim.replay();
    app.sim = Simulation::new(replay.seed, replay.config.clone());
    let ticks = replay.ticks;
    app.playback = Some(Playback { replay, next: 0 });
    app.enter_match();
    assert_eq!(app.art.unwrap().tiers, Tiers::of_sides(&[(g, 0), (e, 0)]));
    assert_eq!(app.tier_viewers(), vec![0, 1]);
    while app.sim.tick() < ticks {
        tick(&mut app, 1);
        if app.art_job.as_ref().is_some_and(|j| j.is_finished()) {
            tick(&mut app, 1);
        }
    }
    land_art(&mut app);
    land_art(&mut app);
    assert!(app.art.unwrap().tiers.late(1));
}

/// A match entered in a later age (a saved game, a replay, a scenario whose
/// sides start in the Iron Age) is loaded with the tiers of the ages it is
/// in: here the late looks alone; and the editor loads everything.
#[test]
fn a_match_entered_in_the_iron_age_loads_only_the_late_looks() {
    use view::sprites::Tiers;
    if !early_looks_exported() {
        return;
    }
    let mut app = app();
    app.art = Some(Loadout::FIRST);
    // The title's diorama: a scenario of the Greeks and the Egyptians in
    // the Iron Age.
    app.sim = view::diorama::Diorama::new().unwrap().sim().clone();
    app.enter_match();
    let have = app.art.unwrap();
    assert_eq!(have.tiers, Tiers::LATE.of(have.archs));
    assert!(loaded(&app, "house") && !loaded(&app, "house_early"));
    tick(&mut app, 50);
    assert!(app.art_job.is_none());
    draw(&mut app);
}
