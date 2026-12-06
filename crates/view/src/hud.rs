//! The heads-up display: resource bar, selection panel, command grid, queue
//! strip, health bars and the age banner. Produces screen-space sprites and
//! the buttons' hit rectangles; the app decides what a click means.

use sim::entity::{KindId, Slot};
use sim::kinds::{self, Cost, KindInfo, Resource};
use sim::tech::{self, TechId, TechInfo};
use sim::{EntityId, Formation, GatherPhase, Item, Order, Simulation, Stance};

use crate::camera::Camera;
use crate::font;
use crate::fx_to_f32;
use crate::iso;
use crate::notify::{Notice, NoticeKind};
use crate::palette::*;
use crate::scene::{look_of, site_stage, SpriteInstance};
use crate::settings::{pretty, Control, Settings};
use crate::skin;
use crate::sprites::{Atlas, Frame, Ink};

/// Height of the top resource bar.
pub const TOP_BAR: f32 = 26.0;
/// Height of the bottom panel.
pub const BOTTOM_PANEL: f32 = 132.0;
/// Width reserved on the right of the bottom panel for the minimap.
pub const MINIMAP_RESERVE: f32 = 300.0;
/// The command grid (`docs/03` §3): five across, three down.
pub const GRID_COLS: usize = 5;
/// Rows in the command grid.
pub const GRID_ROWS: usize = 3;
/// Widest a command button gets.
const BUTTON_W: f32 = 100.0;
/// Narrowest a command button gets before buttons are dropped instead.
const BUTTON_MIN_W: f32 = 48.0;
/// Command button height.
const BUTTON_H: f32 = 30.0;
/// Gap between command buttons.
const BUTTON_GAP: f32 = 4.0;

/// What a button does when clicked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Open the defences page: the tower, the walls and the gate.
    Defences,
    /// Let everything out of the selected building (`UX-CMD-09`).
    Ungarrison(u32),
    /// Enter placement mode for a building.
    Build(KindId),
    /// Queue a unit at the selected building that trains it.
    Train(KindId),
    /// Stop the selected units.
    Stop,
    /// Leave placement mode.
    Cancel,
    /// Remove the last queued item at the building whose queue is displayed.
    CancelTrain(EntityId),
    /// Queue a technology (an age advance included) at the selected building.
    Research(TechId),
    /// Flip the player's farm auto-reseed: the side's switch, which every
    /// farm then follows.
    ToggleReseed,
    /// Flip the selected farms' own switches (`GD-ECON-05`).
    ToggleFarmReseed,
    /// Start picking a point to attack-move to (`UX-CMD-02`).
    AttackMove,
    /// Start picking a point to patrol to (`UX-CMD-03`).
    Patrol,
    /// Set the selected units' stance (`UX-CMD-07`).
    Stance(Stance),
    /// Set the selected units' formation (`UX-CMD-08`).
    Formation(Formation),
    /// Put the camera where the notice on this row of the stack points.
    Jump(usize),
}

/// A notice row on the stack.
const NOTICE_H: f32 = 16.0;
/// The stack's width.
const NOTICE_W: f32 = 220.0;

/// A clickable region.
#[derive(Clone, PartialEq, Debug)]
pub struct Button {
    /// Window px.
    pub x: f32,
    /// Window px.
    pub y: f32,
    /// Size.
    pub w: f32,
    /// Size.
    pub h: f32,
    /// What it does.
    pub action: Action,
    /// Label text.
    pub label: String,
    /// Cost shorthand, shown under the label; empty when free.
    pub cost: String,
    /// Hotkey shown on the button.
    pub hotkey: char,
    /// Whether clicking does anything right now.
    pub enabled: bool,
    /// Why not, when it does not; the cost and full name when it does.
    pub reason: String,
    /// The tooltip (`UX-TIP-01`): the name and key, the cost and time,
    /// what it counters and what counters it; empty for a plain command.
    pub tip: Vec<String>,
    /// Which resources the player is short of for it, in
    /// [`Resource::ALL`] order: the bar flashes them on a click.
    pub lacks: [bool; 4],
    /// Opened by a technology or age that finished lately, and ringed
    /// for it (`docs/03` §6.3).
    pub fresh: bool,
}

impl Button {
    /// True if a window point is inside.
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

/// A notification with its own meaning and optional supporting text.
#[derive(Clone, Copy, Debug)]
pub enum Banner {
    /// An age advance unlocks buildings and technologies.
    AgeUp(sim::Age),
    /// Combat needs attention; it does not unlock anything.
    UnderAttack,
    /// The last side standing (`docs/02` §10).
    Victory,
    /// Out of the match: nothing left to fight with, or resigned.
    Defeat,
}

impl Banner {
    fn title(self) -> String {
        match self {
            Self::AgeUp(age) => age.name().to_uppercase(),
            Self::UnderAttack => "UNDER ATTACK".into(),
            Self::Victory => "VICTORY".into(),
            Self::Defeat => "DEFEAT".into(),
        }
    }

    fn subtitle(self) -> Option<&'static str> {
        match self {
            Self::AgeUp(_) => Some("NEW BUILDINGS AND TECHNOLOGIES AVAILABLE"),
            Self::UnderAttack => None,
            Self::Victory => Some("EVERY OTHER SIDE IS OUT"),
            Self::Defeat => Some("NOTHING LEFT TO FIGHT WITH"),
        }
    }
}

/// Everything the HUD needs to draw a frame.
pub struct HudInput<'a> {
    /// The match.
    pub sim: &'a Simulation,
    /// Whose HUD.
    pub player: u8,
    /// For projecting health bars.
    pub camera: &'a Camera,
    /// Selected entity slots.
    pub selected: &'a [u32],
    /// Building being placed, if any.
    pub build_mode: Option<KindId>,
    /// Frames per second, for the corner readout.
    pub fps: f32,
    /// Whether the clock is paused.
    pub paused: bool,
    /// Game speed multiplier.
    pub speed: f32,
    /// Window title-style status; shown top right.
    pub status: &'a str,
    /// Cursor position in window (device) pixels, for button hover and the
    /// tooltip line.
    pub hover: Option<(f32, f32)>,
    /// An age celebration or combat warning across the top of the world.
    pub banner: Option<Banner>,
    /// Device pixels per HUD pixel: the display scale times the player's
    /// UI scale. The HUD is laid out in its own pixels and scaled up on
    /// the way out, so text is the same size on any display.
    pub ui_scale: f32,
    /// Whether the controls overlay is open.
    pub help: bool,
    /// Whether the player is picking a point for an attack-move or patrol.
    pub targeting: bool,
    /// The defences page is open: walls, the tower and the gate in place
    /// of the build grid.
    pub defences: bool,
    /// The player's settings, for the general keys the overlay names.
    pub settings: &'a Settings,
    /// The notification stack, oldest first.
    pub notices: &'a [Notice],
    /// The first-time hint up now, if one is (`docs/03` §7).
    pub hint: Option<&'a str>,
    /// A scenario's narrator, speaking now (`docs/02` §13). The
    /// objectives come from the match itself.
    pub narration: Option<&'a str>,
    /// Resources the bar flashes red, in [`Resource::ALL`] order: what
    /// the last refused click was short of (`docs/03` §6.3).
    pub flash: [bool; 4],
    /// The performance readout, when it is up (`F4`).
    pub perf: Option<&'a crate::perf::Readout>,
    /// Technologies and ages the side finished, with the tick each
    /// finished at: the buttons they opened are ringed for
    /// [`FRESH_TICKS`] (`docs/03` §6.3).
    pub fresh: &'a [(TechId, u64)],
}

/// How long a button a finished technology opened stays ringed: as long
/// as the notice that announced it stays up.
pub const FRESH_TICKS: u64 = crate::notify::LIFE_TICKS;

/// Whether `tech`, finished, opened what `action` does for `pl`
/// (`docs/03` §6.3): an age the buildings, units and technologies of that
/// age; a technology the ones that needed it and the unit its line
/// becomes; the DEFENCES button whatever it opened on that page. Only
/// what is open now counts, so a unit that still waits on its upgrade is
/// not ringed by the age.
pub fn opened_by(action: Action, tech: TechId, pl: &sim::Player) -> bool {
    let Some(t) = tech::info(tech) else {
        return false;
    };
    if action == Action::Defences {
        return DEFENCES
            .iter()
            .any(|k| opened_by(Action::Build(*k), tech, pl));
    }
    // An age advance is researched from the age before the one it gives.
    let before = if t.advances_age().is_some() {
        t.age
    } else {
        pl.age
    };
    open(action, pl.age, &|r| pl.has_researched(r))
        && !open(action, before, &|r| r != tech && pl.has_researched(r))
}

/// Whether an action's age and technologies are met: what the panels
/// grey a button for, less the stockpile and the queue.
fn open(action: Action, age: sim::Age, has: &dyn Fn(TechId) -> bool) -> bool {
    match action {
        Action::Build(k) | Action::Train(k) => {
            kinds::info(k).age <= age && tech::unlocked_by(k).is_none_or(|t| has(t.id))
        }
        Action::Research(r) => {
            tech::info(r).is_some_and(|t| t.age <= age && t.requires.iter().all(|q| has(*q)))
        }
        _ => false,
    }
}

/// How long the "F1 CONTROLS" hint stays in the resource bar: the first
/// minute of a match.
pub const HINT_TICKS: u64 = 60 * sim::TICKS_PER_SECOND as u64;

/// True while the resource bar should point at the controls overlay.
pub fn controls_hint(sim: &Simulation) -> bool {
    sim.tick() < HINT_TICKS
}

/// Every control, as two columns of `(key, what it does)`: the general
/// controls, and the build, train and research keys. The second column
/// comes from the same tables the command grid uses, so it cannot drift.
pub fn controls(settings: &Settings) -> [Vec<(String, String)>; 2] {
    let s = |k: &str, a: &str| (k.to_string(), a.to_string());
    let key = |c: Control| pretty(settings.key(c));
    // Panel letters as the player has them bound (`GD-A11Y-02`): each
    // one-letter word of a key column is a letter to look up.
    let lk = |k: &str| -> String {
        k.split(' ')
            .map(|t| {
                let (core, tail) = t.strip_suffix(',').map_or((t, ""), |c| (c, ","));
                let mut cs = core.chars();
                match (cs.next(), cs.next()) {
                    (Some(c), None) if command_letters().contains(&c) => {
                        format!("{}{tail}", settings.letter_shown(c))
                    }
                    _ => t.to_string(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let l = |k: &str, a: &str| (lk(k), a.to_string());
    // Every letter a soldier is trained with, once each, in table order.
    let mut letters: Vec<char> = Vec::new();
    for k in kinds::all() {
        if k.trained_at.is_some() && k.id != kinds::VILLAGER {
            let c = train_hotkey(k.id);
            if !letters.contains(&c) {
                letters.push(c);
            }
        }
    }
    let train_letters = letters
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    // The general keys are the player's bindings, so the overlay cannot
    // disagree with the settings screen.
    let pan: Vec<String> = [
        Control::PanUp,
        Control::PanLeft,
        Control::PanDown,
        Control::PanRight,
    ]
    .into_iter()
    .map(key)
    .collect();
    let pan = if pan == ["UP", "LEFT", "DOWN", "RIGHT"] {
        "ARROWS".to_string()
    } else if pan.iter().all(|k| k.chars().count() == 1) {
        pan.concat()
    } else {
        pan.join(" ")
    };
    let general = vec![
        (pan, "PAN THE CAMERA".to_string()),
        s("MID DRAG", "PAN"),
        s("WHEEL +-", "ZOOM 0.5X TO 3X"),
        (
            format!("{} {}", key(Control::ZoomIn), key(Control::ZoomOut)),
            "ZOOM IN, OUT".to_string(),
        ),
        s("MINIMAP", "CLICK JUMPS, RIGHT-CLICK SENDS"),
        s("CLICK", "SELECT, DRAG FOR A BOX"),
        s("DBL CLICK", "ALL OF A KIND ON SCREEN"),
        s("SHIFT", "ADD TO THE SELECTION; QUEUE AN ORDER"),
        s("CTRL+0-9", "SAVE A GROUP, 0-9 RECALLS"),
        (key(Control::NextIdle), "NEXT IDLE VILLAGER".to_string()),
        (
            key(Control::NextIdleSoldier),
            "NEXT IDLE SOLDIER".to_string(),
        ),
        s("RIGHT", "MOVE, GATHER, BUILD, RALLY"),
        l("T", "STOP"),
        l(&train_letters, "TRAIN AT A MILITARY BUILDING"),
        s("RIGHT", "ON AN ENEMY: ATTACK"),
        s("RIGHT", "PRIEST ON AN ENEMY UNIT: CONVERT"),
        s("RIGHT", "PRIEST ON A RELIC: TAKE IT TO A TEMPLE"),
        s("RIGHT", "ON A TOWER OR TOWN CENTER: GARRISON"),
        l("T", "AT A BUILDING: ALL OUT"),
        l("A, P", "ATTACK-MOVE, PATROL, THEN CLICK"),
        l("Q E I K", "STANCE, AGGRESSIVE TO PASSIVE"),
        l("Z", "NEXT FORMATION"),
        (key(Control::Dismiss), "DISMISS".to_string()),
        (key(Control::Pause), "PAUSE".to_string()),
        (
            format!("{} {}", key(Control::Slower), key(Control::Faster)),
            "SLOWER, FASTER".to_string(),
        ),
        (key(Control::EdgeScroll), "EDGE SCROLL ON, OFF".to_string()),
        (key(Control::HudSize), "HUD SIZE".to_string()),
        (key(Control::QuickSave), "QUICK SAVE".to_string()),
        (key(Control::Home), "HOME: THE TOWN CENTER".to_string()),
        (key(Control::Eyes), "EYES, IN A REPLAY".to_string()),
        (key(Control::Help), "THIS OVERLAY".to_string()),
        s("ESC", "CANCEL, DESELECT, MENU"),
    ];
    let mut build: Vec<&KindInfo> = kinds::all()
        .iter()
        .filter(|k| k.buildable && !k.mobile && k.id != kinds::TOWN_CENTER)
        .collect();
    build.sort_by_key(|k| (in_defences(k.id), k.age, k.id));
    let age_tag = |k: &KindInfo| {
        if k.age == sim::Age::Stone {
            String::new()
        } else {
            format!(
                " ({})",
                k.age.name().trim_end_matches(" Age").to_uppercase()
            )
        }
    };
    let mut orders: Vec<(String, String)> = build
        .iter()
        .filter(|k| !in_defences(k.id))
        .map(|k| {
            let key = match build_hotkey(k.id) {
                ' ' => "CLICK".to_string(),
                c => c.to_string(),
            };
            (
                key,
                format!("{} {}{}", short_name(k.id), cost_label(&k.cost), age_tag(k)),
            )
        })
        .collect();
    orders.push(s("CLICK", "TOWN CENTER 200W, NEEDS A GOVERNMENT CENTRE"));
    orders.push(s(&DEFENCES_KEY.to_string(), "DEFENCES PAGE, THEN ONE OF:"));
    for k in build.iter().filter(|k| in_defences(k.id)) {
        orders.push((
            format!("{DEFENCES_KEY} {}", build_hotkey(k.id)),
            format!("{} {}{}", short_name(k.id), cost_label(&k.cost), age_tag(k)),
        ));
    }
    orders.push(s("DRAG", "A RUN OF WALL; A GATE GOES ONTO A WALL"));
    orders.push(s("V", "TRAIN A VILLAGER"));
    orders.push(s("U", "ADVANCE THE AGE"));
    let keys: String = TECH_KEYS
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    orders.push((keys, "RESEARCH, IN GRID ORDER".to_string()));
    orders.push(s("R", "AUTO-RESEED ON, OFF"));
    orders.push(s("X", "UNQUEUE, OR CANCEL PLACING"));
    orders.push(s("SHIFT", "KEEP PLACING"));
    orders.push(s("ENTER", "TYPE A CHEAT CODE, ENTER AGAIN"));
    let orders = orders.into_iter().map(|(k, a)| (lk(&k), a)).collect();
    [general, orders]
}

/// A built HUD.
#[derive(Clone, Default, Debug)]
pub struct Hud {
    /// Screen-space sprites in draw order.
    pub sprites: Vec<SpriteInstance>,
    /// Clickable buttons.
    pub buttons: Vec<Button>,
    /// The hint drawn, if one was.
    pub hint: Option<String>,
    /// Screen-space sprites drawn after the minimap, over it: the camera's
    /// view box with the new look's skin (`docs/look/ui.md`).
    pub over: Vec<SpriteInstance>,
}

/// Draws screen-space primitives into a sprite list.
///
/// With the new look's skin on the atlas ([`Atlas::has_skin`],
/// `docs/look/ui.md`) the same calls paint in the skin: rectangles in its
/// colours, text in its typefaces at the device's own pixel size; and the
/// skin's boxes, bars and icons ([`Painter::boxed`] and the rest) are
/// there to dress panels and buttons. Without it, everything is drawn as
/// it always was.
pub struct Painter<'a> {
    atlas: &'a Atlas,
    /// Output.
    pub out: Vec<SpriteInstance>,
    /// Device pixels per HUD pixel: what the sprites are scaled by on the
    /// way out, so the skin's text and pieces can land on whole device
    /// pixels.
    s: f32,
    /// The skin is on the atlas.
    skin: bool,
    /// The palette row of the player whose UI this is, for portraits.
    pub owner_row: u8,
    /// The age and architecture ([`crate::sprites::arch_index`]) of the
    /// player whose UI this is: the look their command buttons' pictures
    /// wear, as the world draws their buildings.
    pub owner_look: (u8, u8),
}

/// A box, `(x, y, w, h)`.
type Rect = (f32, f32, f32, f32);

/// [`Painter::button_geometry`]'s answer.
struct ButtonGeometry {
    picture: Option<(KindId, skin::Look, u8, Rect)>,
    tx: f32,
    right: f32,
    cost_right: f32,
    kw: f32,
}

impl<'a> Painter<'a> {
    /// A painter over an atlas, drawing at the window's own scale.
    pub fn new(atlas: &'a Atlas) -> Painter<'a> {
        Painter::scaled(atlas, 1.0)
    }

    /// A painter whose output will be scaled by `s` device pixels per HUD
    /// pixel.
    pub fn scaled(atlas: &'a Atlas, s: f32) -> Painter<'a> {
        Painter {
            atlas,
            out: Vec::new(),
            s: s.max(0.1),
            skin: atlas.has_skin(),
            owner_row: 0,
            owner_look: (0, 0),
        }
    }

    /// The camera's view box on the minimap (`docs/look/ui.md`): `sides`
    /// are segments in HUD px ([`crate::minimap::view_box`]), drawn as a
    /// thin cream line with a dark edge either side so that it shows on
    /// land, water and haze alike, every pixel on the device's grid. Sides
    /// that run along a pixel row or column (the box on a square map) are
    /// single bars; any other, a staircase of pixels.
    pub fn view_box(&mut self, sides: &[crate::minimap::Segment]) {
        if !self.skin {
            return;
        }
        let s = self.s;
        let line = (s.round() as i32).max(1);
        let edge = ((s * 0.8).round() as i32).max(1);
        let dev = |(x, y): (f32, f32)| ((x * s).round() as i32, (y * s).round() as i32);
        // A rectangle in device px, in HUD px for the painter.
        let bar = |p: &mut Painter, x0: i32, y0: i32, x1: i32, y1: i32, c: skin::Rgba| {
            let f = |v: i32| v as f32 / s;
            p.fill(f(x0), f(y0), f(x1 - x0), f(y1 - y0), c);
        };
        // Each side as the rectangles that make it up, wider by `grow`
        // all round.
        let parts = |a: (i32, i32), b: (i32, i32), grow: i32| -> Vec<(i32, i32, i32, i32)> {
            let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
            if dx <= 1 || dy <= 1 {
                let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
                let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
                return vec![(x0 - grow, y0 - grow, x1 + line + grow, y1 + line + grow)];
            }
            let n = dx.max(dy);
            (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    let x = a.0 + ((b.0 - a.0) as f32 * t).round() as i32;
                    let y = a.1 + ((b.1 - a.1) as f32 * t).round() as i32;
                    (x - grow, y - grow, x + line + grow, y + line + grow)
                })
                .collect()
        };
        for (grow, colour) in [(edge, skin::INK), (0, skin::CREAM)] {
            for &(a, b) in sides {
                for (x0, y0, x1, y1) in parts(dev(a), dev(b), grow) {
                    bar(self, x0, y0, x1, y1, colour);
                }
            }
        }
    }

    /// The atlas the painter draws from.
    pub fn atlas(&self) -> &'a Atlas {
        self.atlas
    }

    /// Whether the new look's skin paints.
    pub fn skinned(&self) -> bool {
        self.skin
    }

    fn push(&mut self, f: &Frame, x: f32, y: f32, w: f32, h: f32, row: u8) {
        if self.skin {
            // With the skin every edge lands on a whole device pixel, so a
            // rule or a bar is the same width wherever it falls under a
            // fractional UI scale, and the GPU, which fills a pixel whose
            // centre the edge passes, and the rasteriser, which rounds,
            // draw the same pixels.
            let s = self.s;
            let (x, y) = (x.round(), y.round());
            let (x0, y0) = ((x * s).round(), (y * s).round());
            let (x1, y1) = (((x + w) * s).round(), ((y + h) * s).round());
            self.push_device(f, (0, 0, f.w, f.h), x0, y0, x1 - x0, y1 - y0, row);
            return;
        }
        self.out.push(SpriteInstance {
            x: x.round(),
            y: y.round(),
            w,
            h,
            page: f.page,
            u: f.x,
            v: f.y,
            uw: f.w,
            vh: f.h,
            row,
            flip: false,
            depth: 0.0,
            slot: u32::MAX,
            screen: true,
            light: 255,
            stand: None,
        });
    }

    /// Part `(u, v, uw, vh)` of a frame, at a rectangle in whole device
    /// pixels: stored in HUD pixels so the scale on the way out puts it
    /// back on them.
    #[allow(clippy::too_many_arguments)]
    fn push_device(
        &mut self,
        f: &Frame,
        (u, v, uw, vh): (u16, u16, u16, u16),
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        row: u8,
    ) {
        if w <= 0.0 || h <= 0.0 || uw == 0 || vh == 0 {
            return;
        }
        let s = self.s;
        self.out.push(SpriteInstance {
            x: x / s,
            y: y / s,
            w: w / s,
            h: h / s,
            page: f.page,
            u: f.x + u,
            v: f.y + v,
            uw,
            vh,
            row,
            flip: false,
            depth: 0.0,
            slot: u32::MAX,
            screen: true,
            light: 255,
            stand: None,
        });
    }

    /// A filled rectangle in a palette colour (player row 0 unless the
    /// colour is a player ramp index, in which case `row` applies). With
    /// the skin, in the skin's colour for it (`skin::remap`).
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, idx: u8, row: u8) {
        if self.skin {
            if let Some(c) = skin::remap(idx) {
                self.fill(x, y, w, h, c);
                return;
            }
        }
        let f = *self.atlas.solid(idx);
        self.push(&f, x, y, w, h, row);
    }

    /// A rectangle in one of the skin's colours ([`skin::SOLIDS`]); a
    /// palette black without the skin.
    pub fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, c: skin::Rgba) {
        let f = skin::solid_index(c)
            .and_then(|i| self.atlas.frame_exact(skin::SOLID_ID, i, 0))
            .copied();
        match f {
            Some(f) => self.push(&f, x, y, w, h, 0),
            None => {
                let f = *self.atlas.solid(BLACK);
                self.push(&f, x, y, w, h, 0);
            }
        }
    }

    /// A minus, or with `plus` a plus, in skin colour `c`, centred on
    /// `(cx, cy)` HUD px, its bars on whole device pixels: the type's own
    /// hyphen sits at its lower case's middle, low in a small step button.
    pub fn sign(&mut self, cx: f32, cy: f32, plus: bool, c: skin::Rgba) {
        let Some(f) = skin::solid_index(c)
            .and_then(|i| self.atlas.frame_exact(skin::SOLID_ID, i, 0))
            .copied()
        else {
            return;
        };
        let s = self.s;
        let t = (1.4 * s).round().max(1.0);
        let mut len = (7.0 * s).round();
        if (len - t) % 2.0 != 0.0 {
            len += 1.0;
        }
        let x0 = (cx * s - len / 2.0).round();
        let y0 = (cy * s - t / 2.0).round();
        let whole = (0, 0, f.w, f.h);
        self.push_device(&f, whole, x0, y0, len, t, 0);
        if plus {
            let off = (len - t) / 2.0;
            self.push_device(&f, whole, x0 + off, y0 - off, t, len, 0);
        }
    }

    /// A player's symbol in the player's colour (`GD-A11Y-03`), 11 pixels
    /// square with its top left at `(x, y)`; nothing for nature.
    pub fn symbol(&mut self, x: f32, y: f32, owner: u8) {
        if let Some(f) = self.atlas.symbol(owner) {
            let f = *f;
            self.push(&f, x, y, f.w as f32, f.h as f32, row_for_owner(owner));
        }
    }

    /// A rectangle outline one pixel wide.
    pub fn outline(&mut self, x: f32, y: f32, w: f32, h: f32, idx: u8) {
        self.rect(x, y, w, 1.0, idx, 0);
        self.rect(x, y + h - 1.0, w, 1.0, idx, 0);
        self.rect(x, y, 1.0, h, idx, 0);
        self.rect(x + w - 1.0, y, 1.0, h, idx, 0);
    }

    /// Text at a pixel position, at an integer scale. Returns the width drawn.
    pub fn text(&mut self, x: f32, y: f32, text: &str, dark: bool, scale: f32) -> f32 {
        self.text_in(
            x,
            y,
            text,
            if dark { Ink::Black } else { Ink::White },
            scale,
        )
    }

    /// Text in an ink. Returns the width drawn. With the skin, light and
    /// dark text are both its ink (its panels are light) and gold its
    /// rubric.
    pub fn text_in(&mut self, x: f32, y: f32, text: &str, ink: Ink, scale: f32) -> f32 {
        if self.skin {
            let ink = match ink {
                Ink::Gold => skin::Ink::Rubric,
                Ink::White | Ink::Black => skin::Ink::Ink,
            };
            return self.type_in(x, y, text, ink, scale);
        }
        let mut cx = x;
        for ch in text.chars() {
            if let Some(g) = self.atlas.glyph_ink(ch, ink) {
                let g = *g;
                if ch != ' ' {
                    self.push(&g, cx, y, g.w as f32 * scale, g.h as f32 * scale, 0);
                }
            }
            cx += font::ADVANCE as f32 * scale;
        }
        cx - x
    }

    /// Text in one of the skin's inks; without the skin, in the old ink
    /// nearest it. `(x, y)` is the top left of the capitals, which are
    /// `7 * scale` HUD px tall as the old font's were. Returns the width.
    pub fn type_in(&mut self, x: f32, y: f32, text: &str, ink: skin::Ink, scale: f32) -> f32 {
        if !self.skin {
            let old = match ink {
                skin::Ink::Rubric => Ink::Gold,
                skin::Ink::Ink => Ink::Black,
                skin::Ink::Cream | skin::Ink::Muted => Ink::White,
            };
            return self.text_in(x, y, text, old, scale);
        }
        let font = &*skin::FONT;
        let cap = 7.0 * scale * self.s;
        let Some(bi) = font.pick(skin::face_for(scale), cap, ink) else {
            return 0.0;
        };
        let b = &font.bakes[bi];
        let (pens, width) = font.layout(bi, text);
        let x0 = (x.round() * self.s).round();
        let top = (y.round() * self.s).round();
        let base = top + ((cap - b.drawn as f32) * 0.5).round() + b.drawn as f32;
        for (code, pen) in pens {
            let Some(g) = b.glyphs[code as usize].filter(|g| g.w > 0) else {
                continue;
            };
            let Some(f) = self
                .atlas
                .frame_exact(skin::FONT_ID + bi as KindId, ink as u8, code)
                .copied()
            else {
                continue;
            };
            self.push_device(
                &f,
                (0, 0, f.w, f.h),
                x0 + pen as f32 + g.bx as f32,
                base + g.by as f32,
                g.w as f32,
                g.h as f32,
                0,
            );
        }
        width / self.s
    }

    /// The width `text` is drawn at `scale`, HUD px: the old font's with
    /// the skin off.
    pub fn measure(&self, text: &str, scale: f32) -> f32 {
        self.measure_in(text, skin::Ink::Ink, scale)
    }

    /// [`Painter::measure`] for text in a skin ink: a large size may be
    /// baked in some inks only ([`skin::has_ink`]).
    pub fn measure_in(&self, text: &str, ink: skin::Ink, scale: f32) -> f32 {
        if !self.skin {
            return font::width(text) as f32 * scale;
        }
        let font = &*skin::FONT;
        let cap = 7.0 * scale * self.s;
        font.pick(skin::face_for(scale), cap, ink)
            .map_or(0.0, |bi| font.layout(bi, text).1 / self.s)
    }

    /// [`Painter::measure`] for text in one of the old inks, as
    /// [`Painter::text_in`] draws it.
    pub fn measure_ink(&self, text: &str, ink: Ink, scale: f32) -> f32 {
        let ink = match ink {
            Ink::Gold => skin::Ink::Rubric,
            Ink::White | Ink::Black => skin::Ink::Ink,
        };
        self.measure_in(text, ink, scale)
    }

    /// `text` cut to what fits in `width` HUD px at `scale`: [`fit`] with
    /// the skin off.
    pub fn fit_at(&self, text: &str, width: f32, scale: f32) -> String {
        if !self.skin {
            return fit(text, width / scale);
        }
        let mut t: String = text.to_string();
        while !t.is_empty() && self.measure(&t, scale) > width {
            t.pop();
        }
        t
    }

    /// [`Painter::fit_at`] at the HUD's text size.
    pub fn fit(&self, text: &str, width: f32) -> String {
        self.fit_at(text, width, 1.0)
    }

    /// A box in the skin's `style` with its top left at `(x, y)`, HUD px,
    /// its corners and lines on whole device pixels; with `shadow`, a soft
    /// shadow falls from it onto what is behind. Nothing without the skin.
    pub fn boxed(&mut self, x: f32, y: f32, w: f32, h: f32, style: skin::Style, shadow: bool) {
        if !self.skin {
            return;
        }
        let s = self.s;
        let b = skin::bucket(s);
        let (x0, y0) = ((x * s).round(), (y * s).round());
        let (x1, y1) = (((x + w) * s).round(), ((y + h) * s).round());
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        if shadow {
            let r = skin::shadow_reach(b) as f32;
            let d = skin::shadow_drop(b);
            let c = skin::shadow_reach(b) * 2 + skin::corner(skin::Style::Panel, b);
            self.nine(
                skin::SHADOW_ID + b as KindId,
                c,
                (x0 - r, y0 - r + d, x1 + r, y1 + r + d),
            );
        }
        let c = skin::corner(style, b);
        self.nine(
            skin::BOX_ID + style as KindId * 8 + b as KindId,
            c,
            (x0, y0, x1, y1),
        );
        if style == skin::Style::Trough {
            return;
        }
        // The sheen: lit at the top, shaded at the foot.
        let inset = 2.0;
        self.sheen(x + inset, y + inset, w - 2.0 * inset, h - 2.0 * inset);
        // A panel's parchment has its grain, tiled a device pixel to a
        // pixel, clear of the rounded corners.
        if style == skin::Style::Panel {
            if let Some(f) = self
                .atlas
                .frame_exact(skin::MISC_ID, skin::Misc::Grain as u8, 0)
                .copied()
            {
                let m = c as f32;
                let t = skin::GRAIN as f32;
                let mut gy = y0 + m;
                while gy < y1 - m {
                    let gh = t.min(y1 - m - gy);
                    let mut gx = x0 + m;
                    while gx < x1 - m {
                        let gw = t.min(x1 - m - gx);
                        self.push_device(&f, (0, 0, gw as u16, gh as u16), gx, gy, gw, gh, 0);
                        gx += t;
                    }
                    gy += t;
                }
            }
        }
    }

    /// The skin's sheen over a HUD rectangle: light at its top, shade at
    /// its foot, for a bevelled face.
    pub fn sheen(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let s = self.s;
        if let Some(f) = self
            .atlas
            .frame_exact(skin::MISC_ID, skin::Misc::Sheen as u8, 0)
            .copied()
        {
            let (x0, y0) = ((x * s).round(), (y * s).round());
            let (x1, y1) = (((x + w) * s).round(), ((y + h) * s).round());
            // Texel for pixel where one is baked to the height.
            let dh = y1 - y0;
            let f = (dh >= 1.0 && dh <= skin::SHEEN_EXACT as f32)
                .then(|| {
                    self.atlas
                        .frame_exact(skin::MISC_ID, skin::Misc::Sheen as u8, dh as u8)
                        .copied()
                })
                .flatten()
                .unwrap_or(f);
            self.push_device(&f, (0, 0, f.w, f.h), x0, y0, x1 - x0, dh, 0);
        }
    }

    /// The nine pieces filed under `kind` (corners `c` device px) over the
    /// device rectangle `(x0, y0, x1, y1)`; corners cut down to fit a box
    /// smaller than two of them.
    fn nine(&mut self, kind: KindId, c: u32, (x0, y0, x1, y1): (f32, f32, f32, f32)) {
        use skin::Piece as P;
        let piece = |p: P| self.atlas.frame_exact(kind, p as u8, 0).copied();
        let (Some(tl), Some(t), Some(tr), Some(l), Some(fl), Some(r), Some(bl), Some(bt), Some(br)) = (
            piece(P::TopLeft),
            piece(P::Top),
            piece(P::TopRight),
            piece(P::Left),
            piece(P::Fill),
            piece(P::Right),
            piece(P::BottomLeft),
            piece(P::Bottom),
            piece(P::BottomRight),
        ) else {
            return;
        };
        let (w, h) = (x1 - x0, y1 - y0);
        let c = c as f32;
        let cl = c.min((w / 2.0).floor());
        let cr = c.min(w - cl);
        let ct = c.min((h / 2.0).floor());
        let cb = c.min(h - ct);
        let (ci, cli, cri, cti, cbi) = (c as u16, cl as u16, cr as u16, ct as u16, cb as u16);
        self.push_device(&tl, (0, 0, cli, cti), x0, y0, cl, ct, 0);
        self.push_device(&tr, (ci - cri, 0, cri, cti), x1 - cr, y0, cr, ct, 0);
        self.push_device(&bl, (0, ci - cbi, cli, cbi), x0, y1 - cb, cl, cb, 0);
        self.push_device(
            &br,
            (ci - cri, ci - cbi, cri, cbi),
            x1 - cr,
            y1 - cb,
            cr,
            cb,
            0,
        );
        let (mw, mh) = (w - cl - cr, h - ct - cb);
        self.push_device(&t, (0, 0, 1, cti), x0 + cl, y0, mw, ct, 0);
        self.push_device(&bt, (0, ci - cbi, 1, cbi), x0 + cl, y1 - cb, mw, cb, 0);
        self.push_device(&l, (0, 0, cli, 1), x0, y0 + ct, cl, mh, 0);
        self.push_device(&r, (ci - cri, 0, cri, 1), x1 - cr, y0 + ct, cr, mh, 0);
        self.push_device(&fl, (0, 0, 1, 1), x0 + cl, y0 + ct, mw, mh, 0);
    }

    /// A bar in the skin: a trough, filled to `frac` in `colour`, lit
    /// along its top.
    pub fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, frac: f32, colour: skin::Rgba) {
        self.boxed(x, y, w, h, skin::Style::Trough, false);
        let fw = ((w - 2.0) * frac.clamp(0.0, 1.0)).max(0.0);
        if fw > 0.0 {
            self.fill(x + 1.0, y + 1.0, fw, h - 2.0, colour);
            self.sheen(x + 1.0, y + 1.0, fw, h - 2.0);
        }
    }

    /// A bar standing over the world: [`Painter::bar`] set in a cream ring
    /// with a dark edge, so it reads over a terracotta roof, a dark wood
    /// and the grass alike (a low health bar is red, and the roofs are
    /// too).
    pub fn world_bar(&mut self, x: f32, y: f32, w: f32, h: f32, frac: f32, colour: skin::Rgba) {
        self.fill(x - 2.0, y - 2.0, w + 4.0, h + 4.0, skin::BRONZE_DARK);
        self.fill(x - 1.0, y - 1.0, w + 2.0, h + 2.0, skin::CREAM);
        self.bar(x, y, w, h, frac, colour);
    }

    /// An icon of the skin's, filed under `kind` by bucket, centred in the
    /// HUD box `(x, y, w, h)` at its own device size, in palette row
    /// `row`. Returns whether there was one.
    pub fn icon(&mut self, kind: KindId, rect: (f32, f32, f32, f32), row: u8) -> bool {
        self.icon_at(kind, 0, rect, row)
    }

    /// [`Painter::icon`] for the frame filed under `index`.
    pub fn icon_at(&mut self, kind: KindId, index: u8, rect: Rect, row: u8) -> bool {
        self.icon_look(kind, skin::Look::default(), index, rect, row)
    }

    /// [`Painter::icon_at`] for a picture of `look` (`pic` is
    /// [`skin::PANEL`] and the rest): what a building looks like for its
    /// owner's architecture and age, or a site's stage.
    pub fn icon_look(
        &mut self,
        kind: KindId,
        look: skin::Look,
        pic: u8,
        (x, y, w, h): Rect,
        row: u8,
    ) -> bool {
        if !self.skin {
            return false;
        }
        let b = skin::Pictures::bucket_for(self.s);
        let Some(f) = self.atlas.picture(kind, look, pic, b).copied() else {
            return false;
        };
        if f.w <= 1 {
            return false;
        }
        let s = self.s;
        let cx = ((x + w / 2.0) * s - f.w as f32 / 2.0).round();
        let cy = ((y + h / 2.0) * s - f.h as f32 / 2.0).round();
        self.push_device(&f, (0, 0, f.w, f.h), cx, cy, f.w as f32, f.h as f32, row);
        true
    }

    /// The width, HUD px, of the icon filed under `kind` and `index` at
    /// this scale.
    pub fn icon_width(&self, kind: KindId, index: u8) -> Option<f32> {
        self.icon_look_width(kind, skin::Look::default(), index)
    }

    /// [`Painter::icon_width`] of a picture of `look`.
    pub fn icon_look_width(&self, kind: KindId, look: skin::Look, pic: u8) -> Option<f32> {
        if !self.skin {
            return None;
        }
        let b = skin::Pictures::bucket_for(self.s);
        self.atlas
            .picture(kind, look, pic, b)
            .filter(|f| f.w > 1)
            .map(|f| f.w as f32 / self.s)
    }

    /// Whether the skin has an icon filed under `kind` at this scale.
    pub fn has_icon(&self, kind: KindId) -> bool {
        self.skin
            && self
                .atlas
                .picture(
                    kind,
                    skin::Look::default(),
                    0,
                    skin::Pictures::bucket_for(self.s),
                )
                .is_some_and(|f| f.w > 1)
    }

    /// A labelled button. Greyed when disabled; lit when hovered.
    pub fn button(&mut self, b: &Button, hover: bool) {
        let key = if b.hotkey == ' ' {
            String::new()
        } else {
            b.hotkey.to_string()
        };
        self.button_keyed(b, hover, &key);
    }

    /// A labelled button showing `key` in its corner, the key its letter
    /// is bound to (`GD-A11Y-02`); nothing for none.
    pub fn button_keyed(&mut self, b: &Button, hover: bool, key: &str) {
        if self.skin {
            self.skin_button(b, hover, key);
            return;
        }
        let (fill, ink) = if !b.enabled {
            (GREY_DARK, Ink::White)
        } else if hover {
            (TAN, Ink::Black)
        } else {
            (BROWN, Ink::Black)
        };
        self.rect(b.x, b.y, b.w, b.h, BROWN_DARK, 0);
        self.rect(b.x + 1.0, b.y + 1.0, b.w - 2.0, b.h - 2.0, fill, 0);
        self.outline(b.x, b.y, b.w, b.h, BLACK);
        let label = fit(&b.label, b.w - 8.0);
        self.text_in(b.x + 4.0, b.y + 5.0, &label, ink, 1.0);
        // A button without a key (the Town Center) shows none.
        let key = if key.is_empty() {
            String::new()
        } else {
            format!("({key})")
        };
        let kw = font::width(&key) as f32;
        let cost = fit(&b.cost, b.w - kw - 10.0);
        self.text_in(b.x + 4.0, b.y + b.h - 11.0, &cost, ink, 1.0);
        if !key.is_empty() {
            self.text_in(b.x + b.w - kw - 4.0, b.y + b.h - 11.0, &key, ink, 1.0);
        }
        if b.fresh {
            // Newly opened: a gold ring inside the border (`docs/03` §6.3).
            self.rect(b.x + 1.0, b.y + 1.0, b.w - 2.0, 2.0, GOLD_LIGHT, 0);
            self.rect(b.x + 1.0, b.y + b.h - 3.0, b.w - 2.0, 2.0, GOLD_LIGHT, 0);
            self.rect(b.x + 1.0, b.y + 1.0, 2.0, b.h - 2.0, GOLD_LIGHT, 0);
            self.rect(b.x + b.w - 3.0, b.y + 1.0, 2.0, b.h - 2.0, GOLD_LIGHT, 0);
        }
    }

    /// Where the parts of a skin command button go: its picture (kind,
    /// frame index and box) where it has one, the left edge of its words,
    /// the right edge of the label and of the cost line, and the key
    /// cap's width. The picture stands at the button's full height, a
    /// figure or a building as it comes, if the words still fit beside it;
    /// else it is the smaller picture of the queue's size, and the words,
    /// cut as they always were, have the rest.
    fn button_geometry(&self, b: &Button, key: &str) -> ButtonGeometry {
        let right = b.x + b.w - 4.0;
        let kw = if key.is_empty() {
            0.0
        } else {
            self.measure(key, 1.0).max(5.0) + 6.0
        };
        let cost_right = if key.is_empty() {
            right
        } else {
            right - kw - 3.0
        };
        let mut g = ButtonGeometry {
            picture: None,
            tx: b.x + 5.0,
            right,
            cost_right,
            kw,
        };
        let portrait = match b.action {
            Action::Build(k) | Action::Train(k) if b.w >= 80.0 => Some(k),
            _ => None,
        };
        let Some(k) = portrait else {
            return g;
        };
        let lw = self.measure(&b.label, 1.0);
        let cw = self.measure(&b.cost, 1.0);
        // As the world draws it for this player now, or, for what they
        // cannot build yet, as it would be built in this age.
        let look = self.atlas.hud_look(
            k,
            self.owner_look.0,
            self.owner_look.1,
            skin::STATE_STANDING,
        );
        let big = self
            .icon_look_width(skin::PORTRAIT_ID + k, look, skin::BIG)
            .map(|w| w.max(18.0))
            .filter(|w| {
                let t = b.x + 3.0 + w + 4.0;
                t + lw <= right && t + cw <= cost_right
            });
        if let Some(pw) = big {
            g.picture = Some((k, look, skin::BIG, (b.x + 3.0, b.y + 2.0, pw, b.h - 4.0)));
            g.tx = b.x + 3.0 + pw + 4.0;
        } else if self
            .icon_look_width(skin::PORTRAIT_ID + k, look, skin::SMALL_CROP)
            .is_some()
        {
            g.picture = Some((
                k,
                look,
                skin::SMALL_CROP,
                (b.x + 2.0, b.y + 3.0, 26.0, b.h - 6.0),
            ));
            g.tx = b.x + 30.0;
        }
        g
    }

    /// Whether a skin command button's label and cost are written whole.
    pub fn button_text_fits(&self, b: &Button, key: &str) -> bool {
        let g = self.button_geometry(b, key);
        g.tx + self.measure(&b.label, 1.0) <= g.right + 0.01
            && g.tx + self.measure(&b.cost, 1.0) <= g.cost_right + 0.01
    }

    /// The skin's command button: a bevelled stone, the unit or building's
    /// own picture on the left where it has one and there is room, the
    /// label and cost beside it, the key on a small dark key cap.
    fn skin_button(&mut self, b: &Button, hover: bool, key: &str) {
        let style = if !b.enabled {
            skin::Style::Disabled
        } else if hover {
            skin::Style::Hover
        } else {
            skin::Style::Button
        };
        if b.fresh {
            // Newly opened (`docs/03` §6.3): a gold halo round it.
            self.boxed(
                b.x - 2.0,
                b.y - 2.0,
                b.w + 4.0,
                b.h + 4.0,
                skin::Style::Gold,
                false,
            );
        }
        self.boxed(b.x, b.y, b.w, b.h, style, false);
        let ink = style.ink();
        let g = self.button_geometry(b, key);
        let (tx, right, kw, cost_right) = (g.tx, g.right, g.kw, g.cost_right);
        if let Some((k, look, pic, rect)) = g.picture {
            let row = if b.enabled { self.owner_row } else { 0 };
            self.icon_look(skin::PORTRAIT_ID + k, look, pic, rect, row);
        }
        let label = self.fit(&b.label, right - tx);
        self.type_in(tx, b.y + 6.0, &label, ink, 1.0);
        if !key.is_empty() {
            let (kx, ky) = (right - kw, b.y + b.h - 13.0);
            self.boxed(kx, ky, kw, 11.0, skin::Style::Trough, false);
            let tw = self.measure(key, 1.0);
            self.type_in(
                (kx + (kw - tw) / 2.0).round(),
                ky + 2.0,
                key,
                skin::Ink::Cream,
                1.0,
            );
        }
        let cost = self.fit(&b.cost, cost_right - tx);
        self.type_in(tx, b.y + b.h - 11.0, &cost, ink, 1.0);
    }
}

/// The line a cheat code is typed into (`GD-CHEAT-01`): a dark box under
/// the resource bar, centred, with the text so far and a cursor.
pub fn cheat_line(
    atlas: &Atlas,
    viewport: (f32, f32),
    scale: f32,
    typed: &str,
) -> Vec<SpriteInstance> {
    let mut p = Painter::new(atlas);
    let text = format!("CODE: {typed}_");
    let pad = 6.0 * scale;
    let w = (6 + 24 + 1) as f32 * font::ADVANCE as f32 * scale + 2.0 * pad;
    let h = font::GLYPH_H as f32 * scale + 2.0 * pad;
    let x = ((viewport.0 - w) * 0.5).round();
    let y = (40.0 * scale).round();
    if p.skinned() {
        p.boxed(x, y, w, h, skin::Style::Plate, true);
    } else {
        p.rect(x, y, w, h, BLACK, 0);
        p.outline(x, y, w, h, GOLD);
    }
    p.text(x + pad, y + pad, &text, false, scale);
    p.out
}

/// Truncates text to what fits in `width` px at 1×.
pub(crate) fn fit(text: &str, width: f32) -> String {
    let max = (width / font::ADVANCE as f32).max(1.0) as usize;
    text.chars().take(max).collect()
}

/// Width of the objectives panel.
const OBJECTIVES_W: f32 = 230.0;

/// A scenario's narration line and objectives over the world.
fn scenario_overlay(p: &mut Painter<'_>, sim: &Simulation, narration: Option<&str>, vw: f32) {
    let objectives = sim.objectives();
    let line = 11.0;
    let mut right = vw;
    if !objectives.is_empty() {
        let tw = OBJECTIVES_W - 30.0;
        let lines: Vec<(Vec<String>, sim::scenario::ObjectiveStatus)> = objectives
            .iter()
            .map(|o| {
                let text = if o.optional {
                    format!("{} (OPTIONAL)", o.text)
                } else {
                    o.text.to_string()
                };
                (font::wrap(&text.to_uppercase(), tw), o.status)
            })
            .collect();
        let h = 22.0
            + lines
                .iter()
                .map(|(l, _)| l.len() as f32 * line + 3.0)
                .sum::<f32>();
        let x = (vw - OBJECTIVES_W - 6.0).floor();
        let y = TOP_BAR + 6.0;
        if p.skinned() {
            p.boxed(x, y, OBJECTIVES_W, h, skin::Style::Plate, true);
        } else {
            p.rect(x - 1.0, y - 1.0, OBJECTIVES_W + 2.0, h + 2.0, BLACK, 0);
            p.rect(x, y, OBJECTIVES_W, h, BROWN_DARK, 0);
        }
        p.text_in(x + 8.0, y + 6.0, "OBJECTIVES", Ink::Gold, 1.0);
        let mut ly = y + 20.0;
        for (text, status) in &lines {
            use sim::scenario::ObjectiveStatus as S;
            let mark = match status {
                S::Done => GOLD,
                S::Failed => RED,
                _ => GOLD_DARK,
            };
            if p.skinned() {
                let style = match status {
                    S::Done => skin::Style::Gold,
                    S::Failed => skin::Style::Warn,
                    _ => skin::Style::Button,
                };
                p.boxed(x + 8.0, ly, 7.0, 7.0, style, false);
            } else {
                p.rect(x + 8.0, ly, 7.0, 7.0, BLACK, 0);
                if *status != S::Open {
                    p.rect(x + 9.0, ly + 1.0, 5.0, 5.0, mark, 0);
                } else {
                    p.rect(x + 9.0, ly + 1.0, 5.0, 5.0, BROWN, 0);
                }
            }
            for l in text {
                if *status == S::Done {
                    p.text_in(x + 20.0, ly, l, Ink::Gold, 1.0);
                } else {
                    p.text(x + 20.0, ly, l, false, 1.0);
                }
                ly += line;
            }
            ly += 3.0;
        }
        right = x - 8.0;
    }
    if let Some(n) = narration {
        let max = (right - 16.0).clamp(160.0, 520.0);
        let lines = font::wrap(&n.to_uppercase(), max - 24.0);
        let w = lines
            .iter()
            .map(|l| font::width(l) as f32)
            .fold(0.0_f32, f32::max)
            + 24.0;
        let h = lines.len() as f32 * line + 14.0;
        let x = ((right.min(vw) - w) / 2.0).max(8.0).round();
        let y = TOP_BAR + 6.0;
        if p.skinned() {
            p.boxed(x, y, w, h, skin::Style::Plate, true);
            p.fill(x + 3.0, y + 4.0, 2.0, h - 8.0, skin::GOLD_LINE);
        } else {
            p.rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, BLACK, 0);
            p.rect(x, y, w, h, BROWN_DARK, 0);
            p.rect(x, y, 3.0, h, GOLD, 0);
        }
        for (i, l) in lines.iter().enumerate() {
            p.text(x + 12.0, y + 7.0 + i as f32 * line, l, false, 1.0);
        }
    }
}

/// "400F 200W": a cost in the resource bar's shorthand.
fn cost_label(cost: &Cost) -> String {
    let parts: Vec<String> = Resource::ALL
        .iter()
        .filter(|r| cost[r.index()] > 0)
        .map(|r| {
            format!(
                "{}{}",
                cost[r.index()],
                r.name().chars().next().unwrap_or('?').to_ascii_uppercase()
            )
        })
        .collect();
    parts.join(" ")
}

/// "400 FOOD 200 WOOD": a cost in full, for the tooltip line.
fn cost_words(cost: &Cost) -> String {
    let parts: Vec<String> = Resource::ALL
        .iter()
        .filter(|r| cost[r.index()] > 0)
        .map(|r| format!("{} {}", cost[r.index()], r.name().to_uppercase()))
        .collect();
    if parts.is_empty() {
        "FREE".to_string()
    } else {
        parts.join(" ")
    }
}

/// The kinds on the defences page, in its order: the tower, the walls and
/// the gate. They share one button on the build grid, which has no room
/// for them and no letters left (`docs/04` §23).
pub const DEFENCES: [KindId; 4] = [
    kinds::WATCH_TOWER,
    kinds::PALISADE_WALL,
    kinds::STONE_WALL,
    kinds::GATE,
];
/// The key that opens the defences page: the Watch Tower's old key.
pub const DEFENCES_KEY: char = 'J';

/// True if `kind` is placed from the defences page.
pub fn in_defences(kind: KindId) -> bool {
    DEFENCES.contains(&kind)
}

/// A short name that fits a button beside its cost.
fn short_name(kind: KindId) -> &'static str {
    match kind {
        kinds::HOUSE => "HOUSE",
        kinds::STOREHOUSE => "STORE",
        kinds::BARRACKS => "BARRACKS",
        kinds::FARM => "FARM",
        kinds::MARKET => "MARKET",
        kinds::ARCHERY_RANGE => "ARCHERY",
        kinds::STABLE => "STABLE",
        kinds::WATCH_TOWER => "TOWER",
        kinds::PALISADE_WALL => "PALISADE",
        kinds::STONE_WALL => "STONE WALL",
        kinds::GATE => "GATE",
        kinds::TEMPLE => "TEMPLE",
        kinds::ACADEMY => "ACADEMY",
        kinds::SIEGE_WORKSHOP => "SIEGE",
        kinds::GOVERNMENT_CENTRE => "GOVT",
        kinds::TOWN_CENTER => "TOWN CTR",
        kinds::WONDER => "WONDER",
        other => kinds::info(other).name,
    }
}

/// The key that places a building. The defences page replaces the grid,
/// so its keys need only be distinct from each other and the general keys.
fn build_hotkey(kind: KindId) -> char {
    match kind {
        // Every letter is spoken for (`docs/04` §23): the Town Center, the
        // Wonder and the Dock are placed by clicking their buttons.
        kinds::TOWN_CENTER | kinds::WONDER | kinds::DOCK => ' ',
        kinds::PALISADE_WALL => 'P',
        kinds::STONE_WALL => 'N',
        kinds::GATE => 'G',
        kinds::HOUSE => 'H',
        kinds::STOREHOUSE => 'O',
        kinds::BARRACKS => 'B',
        kinds::FARM => 'F',
        kinds::MARKET => 'M',
        kinds::ARCHERY_RANGE => 'N',
        kinds::STABLE => 'L',
        kinds::WATCH_TOWER => 'J',
        kinds::TEMPLE => 'P',
        kinds::ACADEMY => 'Y',
        kinds::SIEGE_WORKSHOP => 'G',
        kinds::GOVERNMENT_CENTRE => 'C',
        _ => 'N',
    }
}

/// Every letter a command button may carry: the panels' keys, which a
/// general control may not take (`settings::Settings::bind`).
pub fn command_letters() -> std::collections::BTreeSet<char> {
    let mut keys: std::collections::BTreeSet<char> =
        ['T', 'V', 'X', 'R', 'U', 'A', 'P', DEFENCES_KEY].into();
    keys.extend(TECH_KEYS);
    for k in kinds::all() {
        keys.insert(build_hotkey(k.id));
        keys.insert(train_hotkey(k.id));
    }
    keys.remove(&' ');
    keys
}

/// The key that trains a unit. Keys repeat across buildings (the panel
/// only ever shows one building's roster) but never within one.
fn train_hotkey(kind: KindId) -> char {
    match kind {
        kinds::VILLAGER => 'V',
        kinds::CLUBMAN | kinds::AXEMAN | kinds::SCOUT => 'C',
        kinds::SPEARMAN => 'P',
        kinds::SLINGER => 'G',
        kinds::BOWMAN => 'B',
        kinds::LIGHT_CAVALRY => 'L',
        kinds::SWORDSMAN => 'O',
        kinds::HOPLITE | kinds::LEGIONARY => 'H',
        kinds::CHARIOT_ARCHER => 'H',
        kinds::HORSE_ARCHER => 'O',
        kinds::HEAVY_CAVALRY => 'H',
        kinds::WAR_ELEPHANT => 'M',
        kinds::STONE_THROWER | kinds::CATAPULT => 'O',
        kinds::BALLISTA => 'B',
        kinds::PRIEST => 'P',
        kinds::FISHING_BOAT => 'F',
        kinds::ARCHER_SHIP => 'B',
        kinds::WAR_GALLEY => 'G',
        kinds::CATAPULT_SHIP => 'O',
        kinds::TRANSPORT => 'H',
        kinds::TRADE_BOAT => 'M',
        _ => 'N',
    }
}

/// A unit's name as a button fits it.
fn unit_label(kind: KindId) -> String {
    match kind {
        kinds::LIGHT_CAVALRY => "CAVALRY".to_string(),
        kinds::HEAVY_CAVALRY => "HEAVY CAV".to_string(),
        kinds::CHARIOT_ARCHER => "CHARIOT".to_string(),
        kinds::HORSE_ARCHER => "H. ARCHER".to_string(),
        kinds::WAR_ELEPHANT => "ELEPHANT".to_string(),
        kinds::STONE_THROWER => "THROWER".to_string(),
        kinds::FISHING_BOAT => "FISHER".to_string(),
        kinds::CATAPULT_SHIP => "CAT. SHIP".to_string(),
        other => kinds::info(other).name.to_uppercase(),
    }
}

/// A unit's name in the plural, for the selection panel.
fn unit_plural(kind: KindId) -> String {
    match kind {
        kinds::CLUBMAN => "CLUBMEN".to_string(),
        kinds::AXEMAN => "AXEMEN".to_string(),
        kinds::SPEARMAN => "SPEARMEN".to_string(),
        kinds::BOWMAN => "BOWMEN".to_string(),
        kinds::LIGHT_CAVALRY => "LIGHT CAVALRY".to_string(),
        kinds::HEAVY_CAVALRY => "HEAVY CAVALRY".to_string(),
        kinds::SWORDSMAN => "SWORDSMEN".to_string(),
        kinds::LEGIONARY => "LEGIONARIES".to_string(),
        other => format!("{}S", kinds::info(other).name.to_uppercase()),
    }
}

/// The tooltip standard (`UX-TIP-01`): cost, time, what it does per hit,
/// what it counters and what counters it.
fn unit_tooltip(kind: KindId, cost: &Cost, hp: i32) -> String {
    let u = kinds::info(kind);
    let c = &u.combat;
    let mut t = format!(
        "{}: {}, {}S. {} HP",
        u.name.to_uppercase(),
        cost_words(cost),
        u.build_seconds,
        hp
    );
    if c.attack > 0 {
        t.push_str(&format!(
            ", {} {}",
            c.attack,
            c.damage.name().to_uppercase()
        ));
        if c.range > 0 {
            t.push_str(&format!(" RANGE {}", c.range));
        }
    }
    if u.pop_cost > 1 {
        t.push_str(&format!(", {} POP", u.pop_cost));
    }
    if c.blast_tenths > 0 {
        t.push_str(". HITS ALL IT LANDS AMONG, FRIENDS TOO");
    }
    if kind == kinds::PRIEST {
        t.push_str(&format!(
            ". CONVERTS AN ENEMY UNIT WITHIN {} TILES, THEN NEEDS {}S OF FAITH. HEALS UNITS NEAR IT {} HP/S",
            sim::priests::CONVERT_RANGE,
            sim::priests::FAITH_TICKS as u32 / sim::TICKS_PER_SECOND,
            sim::priests::HEAL_HP
        ));
    }
    for (class, bonus) in c.bonuses {
        t.push_str(&format!(
            ". BONUS {bonus} VS {}",
            class.plural().to_uppercase()
        ));
    }
    let weak_to: Vec<String> = kinds::all()
        .iter()
        .filter(|k| k.combat.bonuses.iter().any(|(class, _)| *class == u.class))
        .map(|k| unit_plural(k.id))
        .collect();
    if !weak_to.is_empty() {
        t.push_str(&format!(". WEAK TO {}", weak_to.join(", ")));
    }
    t
}

fn stance_label(s: Stance) -> &'static str {
    match s {
        Stance::Aggressive => "AGGRESSIVE",
        Stance::Defensive => "DEFENSIVE",
        Stance::StandGround => "STAND",
        Stance::Passive => "PASSIVE",
    }
}

fn stance_tooltip(s: Stance) -> &'static str {
    match s {
        Stance::Aggressive => "AGGRESSIVE: CHASE ENEMIES IN SIGHT OR SHOOTING, THEN COME BACK",
        Stance::Defensive => "DEFENSIVE: FIGHT ENEMIES IN SIGHT OR SHOOTING, DO NOT CHASE FAR",
        Stance::StandGround => "STAND GROUND: FIGHT IN REACH, NEVER MOVE",
        Stance::Passive => "PASSIVE: NEVER FIGHT, RUN HOME WHEN HIT",
    }
}

fn formation_label(f: Formation) -> &'static str {
    match f {
        Formation::None => "NONE",
        Formation::Line => "LINE",
        Formation::Box => "BOX",
        Formation::Staggered => "STAGGER",
        Formation::Flank => "FLANK",
    }
}

fn formation_tooltip(f: Formation) -> &'static str {
    match f {
        Formation::None => "NO FORMATION: SPREAD OUT, EACH AT ITS OWN PACE",
        Formation::Line => "LINE: RANKS ABREAST, AT THE SLOWEST PACE",
        Formation::Box => "BOX: A SQUARE, AT THE SLOWEST PACE",
        Formation::Staggered => "STAGGERED: OPEN RANKS, AT THE SLOWEST PACE",
        Formation::Flank => "FLANK: TWO WINGS, AT THE SLOWEST PACE",
    }
}

/// Technology hotkeys, by position at the building.
const TECH_KEYS: [char; 5] = ['Q', 'E', 'I', 'K', 'Z'];

/// A button before it has a place on the grid.
struct Def {
    action: Action,
    label: String,
    cost: String,
    hotkey: char,
    enabled: bool,
    reason: String,
    tip: Vec<String>,
    lacks: [bool; 4],
}

impl Def {
    fn on(
        action: Action,
        label: impl Into<String>,
        hotkey: char,
        reason: impl Into<String>,
    ) -> Def {
        Def {
            action,
            label: label.into(),
            cost: String::new(),
            tip: Vec::new(),
            lacks: [false; 4],
            hotkey,
            enabled: true,
            reason: reason.into(),
        }
    }

    fn costing(mut self, cost: &Cost) -> Def {
        self.cost = cost_label(cost);
        self
    }

    fn gated(mut self, check: Result<(), String>) -> Def {
        if let Err(why) = check {
            self.enabled = false;
            self.reason = why;
        }
        self
    }

    /// The tooltip's lines.
    fn tipped(mut self, tip: Vec<String>) -> Def {
        self.tip = tip;
        self
    }

    /// What the stockpile is short of for the cost.
    fn lacking(mut self, cost: &Cost, stockpile: &[i32; 4]) -> Def {
        for (i, c) in cost.iter().enumerate() {
            self.lacks[i] = *c > stockpile[i];
        }
        self
    }
}

/// A unit's tooltip (`UX-TIP-01`): name and key, cost and time, what it
/// is, what it counters and what counters it.
fn unit_tip(kind: KindId, key: char, cost: &Cost, hp: i32) -> Vec<String> {
    let u = kinds::info(kind);
    let c = &u.combat;
    let mut t = vec![
        format!("{} ({key})", u.name.to_uppercase()),
        format!("COST {}. TIME {}S", cost_words(cost), u.build_seconds),
        format!("{} HP. ARMOUR {}/{}", hp, c.melee_armour, c.pierce_armour),
    ];
    if c.attack > 0 {
        let mut a = format!("ATTACK {} {}", c.attack, c.damage.name().to_uppercase());
        if c.range > 0 {
            a.push_str(&format!(", RANGE {}", c.range));
        }
        t.push(a);
    }
    let counters: Vec<String> = c
        .bonuses
        .iter()
        .map(|(class, b)| format!("{} (+{b})", class.plural().to_uppercase()))
        .collect();
    t.push(if counters.is_empty() {
        "COUNTERS: NOTHING IN PARTICULAR".to_string()
    } else {
        format!("COUNTERS: {}", counters.join(", "))
    });
    let weak: Vec<String> = kinds::all()
        .iter()
        .filter(|k| k.combat.bonuses.iter().any(|(class, _)| *class == u.class))
        .map(|k| unit_plural(k.id))
        .collect();
    t.push(if weak.is_empty() {
        "COUNTERED BY: NOTHING IN PARTICULAR".to_string()
    } else {
        format!("COUNTERED BY: {}", weak.join(", "))
    });
    t
}

/// A building's tooltip (`UX-TIP-01`): name and key, cost and time, what
/// it does, the age it comes with.
fn building_tip(kind: KindId, key: char, cost: &Cost, hp: i32) -> Vec<String> {
    let b = kinds::info(kind);
    let mut t = vec![
        format!("{} ({key})", b.name.to_uppercase()),
        format!("COST {}. TIME {}S", cost_words(cost), b.build_seconds),
        format!("{hp} HP"),
    ];
    let trains: Vec<String> = kinds::all()
        .iter()
        .filter(|k| k.trained_at == Some(kind))
        .map(|k| unit_plural(k.id))
        .collect();
    if !trains.is_empty() {
        t.push(format!("TRAINS {}", trains.join(", ")));
    }
    if b.dropoff {
        t.push("TAKES GATHERED RESOURCES".to_string());
    }
    if b.pop_provided > 0 {
        t.push(format!("HOUSES {}", b.pop_provided));
    }
    if b.garrison > 0 {
        t.push(format!("SHELTERS {}", b.garrison));
    }
    if b.combat.attack > 0 {
        t.push(format!(
            "SHOOTS {} {}, RANGE {}",
            b.combat.attack,
            b.combat.damage.name().to_uppercase(),
            b.combat.range
        ));
    }
    let techs = tech::at_building(kind).count();
    if techs > 0 {
        t.push(format!("RESEARCHES {techs} TECHNOLOGIES"));
    }
    t.push(format!("FROM THE {}", b.age.name().to_uppercase()));
    t
}

/// A technology's tooltip: name and key, cost and time, what it does.
fn tech_tip(t: &TechInfo, key: char) -> Vec<String> {
    let mut lines = vec![
        format!("{} ({key})", t.name.to_uppercase()),
        format!("COST {}. TIME {}S", cost_words(&t.cost), t.seconds),
    ];
    lines.extend(t.effects.iter().map(effect_words));
    if !t.requires.is_empty() {
        let names: Vec<String> = t
            .requires
            .iter()
            .filter_map(|r| tech::info(*r).map(|i| i.name.to_uppercase()))
            .collect();
        lines.push(format!("NEEDS {}", names.join(", ")));
    }
    lines
}

/// One effect in words.
fn effect_words(e: &sim::Effect) -> String {
    use sim::Effect;
    match *e {
        Effect::GatherRate(r, pct) => format!("{} GATHERING +{pct}%", r.name().to_uppercase()),
        Effect::CarryCapacity(n) => format!("VILLAGERS CARRY +{n}"),
        Effect::FarmYield(n) => format!("FARMS YIELD +{n}"),
        Effect::VillagerSpeed(pct) => format!("VILLAGERS +{pct}% SPEED"),
        Effect::BuildSpeed(pct) => format!("BUILDING +{pct}% FASTER"),
        Effect::AdvanceAge(a) => format!("REACHES THE {}", a.name().to_uppercase()),
        Effect::Attack(c, n) => format!("{} +{n} ATTACK", c.plural().to_uppercase()),
        Effect::Armour(c, m, p) => format!("{} +{m}/+{p} ARMOUR", c.plural().to_uppercase()),
        Effect::Range(c, n) => format!("{} +{n} RANGE", c.plural().to_uppercase()),
        Effect::UpgradeLine(from, to) => {
            format!("{} BECOME {}", unit_plural(from), unit_plural(to))
        }
    }
}

/// The commands the selection offers, in grid order. Everything the player
/// could do from here is listed; what they cannot do yet is greyed with the
/// reason, so the panel visibly gains buttons as an age arrives.
fn commands(
    sim: &Simulation,
    me: u8,
    selected: &[Slot],
    build_mode: Option<KindId>,
    targeting: bool,
    defences: bool,
) -> Vec<Def> {
    let world = sim.world();
    let mut defs = Vec::new();
    if build_mode.is_some() {
        defs.push(Def::on(Action::Cancel, "CANCEL", 'X', "LEAVE PLACEMENT"));
        return defs;
    }
    if targeting {
        defs.push(Def::on(
            Action::Cancel,
            "CANCEL",
            'X',
            "CLICK THE GROUND TO GO THERE, OR CANCEL",
        ));
        return defs;
    }
    let Some(pl) = sim.player(me) else {
        return defs;
    };
    let own = |s: &Slot| world.owner[s.index()] == me;
    let any_villager = selected
        .iter()
        .any(|s| own(s) && world.kind[s.index()] == kinds::VILLAGER);
    let any_mobile = selected
        .iter()
        .any(|s| own(s) && kinds::info(world.kind[s.index()]).mobile);
    let building = selected.iter().copied().find(|s| {
        own(s)
            && !kinds::info(world.kind[s.index()]).mobile
            && world.construction[s.index()].is_none()
    });

    if any_mobile {
        defs.push(Def::on(
            Action::Stop,
            "STOP",
            'T',
            "STOP WHAT THEY ARE DOING",
        ));
    }
    // A transport puts everyone ashore where it lies, if land is near; a
    // right-click on land with it sails there and lands them.
    if let Some(boat) = selected.iter().copied().find(|s| {
        own(s)
            && kinds::info(world.kind[s.index()]).mobile
            && kinds::garrisons(world.kind[s.index()])
    }) {
        let aboard = sim.garrison_of(world.id_at(boat)).len();
        defs.push(
            Def::on(
                Action::Ungarrison(boat.index() as u32),
                "ALL ASHORE",
                'U',
                format!(
                    "PUT THE {aboard} ABOARD ASHORE HERE. RIGHT-CLICK LAND TO SAIL THEM THERE; RIGHT-CLICK THE BOAT WITH UNITS TO BOARD"
                ),
            )
            .gated(if aboard == 0 {
                Err("NOBODY ABOARD".to_string())
            } else {
                Ok(())
            }),
        );
    }
    let fighters: Vec<Slot> = selected
        .iter()
        .copied()
        .filter(|s| {
            own(s)
                && kinds::info(world.kind[s.index()]).mobile
                && kinds::info(world.kind[s.index()]).combat.attack > 0
        })
        .collect();
    if !fighters.is_empty() && !any_villager {
        // Soldiers only: villagers keep their building keys, and a mixed
        // selection is a villager selection with an escort.
        defs.push(Def::on(
            Action::AttackMove,
            "ATTACK MOVE",
            'A',
            "ADVANCE TO A POINT, FIGHTING ANYTHING ON THE WAY",
        ));
        defs.push(Def::on(
            Action::Patrol,
            "PATROL",
            'P',
            "WALK TO A POINT AND BACK, FIGHTING ANYTHING SEEN",
        ));
        let current = world.stance[fighters[0].index()];
        for (st, key) in Stance::ALL.iter().zip(['Q', 'E', 'I', 'K']) {
            // The current stance is bracketed: the font has no star.
            let label = if *st == current {
                format!("[{}]", stance_label(*st))
            } else {
                stance_label(*st).to_string()
            };
            defs.push(Def::on(
                Action::Stance(*st),
                label,
                key,
                stance_tooltip(*st),
            ));
        }
        let formation = world.formation[fighters[0].index()];
        defs.push(Def::on(
            Action::Formation(formation.next()),
            format!("FORM: {}", formation_label(formation)),
            'Z',
            format!(
                "{}. Z CYCLES: NEXT IS {}",
                formation_tooltip(formation),
                formation_label(formation.next())
            ),
        ));
    }
    if any_villager && defences {
        // The defences page stands in for the grid: back, then the tower,
        // the walls and the gate.
        defs.clear();
        defs.push(Def::on(
            Action::Cancel,
            "BACK",
            'X',
            "BACK TO THE BUILDINGS",
        ));
        let next = pl.age.next().unwrap_or(pl.age);
        for k in DEFENCES.iter().map(|id| kinds::info(*id)) {
            // Too far off, or not this civilization's (`docs/02` §11).
            if k.age > next
                || matches!(sim.can_build(me, k.id), Err(sim::PlaceError::Denied { .. }))
            {
                continue;
            }
            let (cost, hp) = (sim.cost_of(me, k.id), sim.max_health_of(me, k.id));
            let check = sim
                .can_build(me, k.id)
                .map_err(|e| e.to_string().to_uppercase());
            let how = if kinds::is_wall(k.id) {
                ". DRAG A RUN"
            } else if k.id == kinds::GATE {
                ". GOES ONTO A WALL OF YOURS"
            } else {
                ""
            };
            defs.push(
                Def::on(
                    Action::Build(k.id),
                    short_name(k.id),
                    build_hotkey(k.id),
                    format!("{}: {}{how}", k.name.to_uppercase(), cost_words(&cost)),
                )
                .costing(&cost)
                .lacking(&cost, &pl.stockpile)
                .tipped(building_tip(k.id, build_hotkey(k.id), &cost, hp))
                .gated(check),
            );
        }
        return defs;
    }
    if any_villager {
        let next = pl.age.next().unwrap_or(pl.age);
        // Every building the age offers or the next one will, the Town
        // Center among them (a second needs a Government Centre, `docs/07`
        // D22). The defences share one button: the grid has no room for
        // four more.
        let mut kinds_: Vec<&KindInfo> = kinds::all()
            .iter()
            .filter(|k| k.buildable && !k.mobile && !in_defences(k.id) && k.age <= next)
            .filter(|k| !matches!(sim.can_build(me, k.id), Err(sim::PlaceError::Denied { .. })))
            .collect();
        kinds_.sort_by_key(|k| (k.age, k.id));
        for k in kinds_ {
            let (cost, hp) = (sim.cost_of(me, k.id), sim.max_health_of(me, k.id));
            let check = sim
                .can_build(me, k.id)
                .map_err(|e| e.to_string().to_uppercase());
            defs.push(
                Def::on(
                    Action::Build(k.id),
                    short_name(k.id),
                    build_hotkey(k.id),
                    format!("{}: {}", k.name.to_uppercase(), cost_words(&cost)),
                )
                .costing(&cost)
                .lacking(&cost, &pl.stockpile)
                .tipped(building_tip(k.id, build_hotkey(k.id), &cost, hp))
                .gated(check),
            );
        }
        defs.push(Def::on(
            Action::Defences,
            "DEFENCES",
            DEFENCES_KEY,
            "THE WATCH TOWER, WALLS AND THE GATE",
        ));
    }
    if let Some(b) = building {
        let i = b.index();
        let id = world.id_at(b);
        let kind = world.kind[i];
        let info = kinds::info(kind);
        let queue_len = world.production[i].as_ref().map_or(0, |q| q.queue.len());
        if info.trains {
            // The roster, age-locked and unresearched lines greyed with
            // the reason, so the panel shows what is coming.
            for k in sim.roster(me, kind) {
                let (cost, hp) = (sim.cost_of(me, k), sim.max_health_of(me, k));
                let check = sim
                    .can_train(me, id, k)
                    .map_err(|e| e.to_string().to_uppercase());
                defs.push(
                    Def::on(
                        Action::Train(k),
                        unit_label(k),
                        train_hotkey(k),
                        unit_tooltip(k, &cost, hp),
                    )
                    .costing(&cost)
                    .lacking(&cost, &pl.stockpile)
                    .tipped(unit_tip(k, train_hotkey(k), &cost, hp))
                    .gated(check),
                );
            }
        }
        if kind == kinds::TOWN_CENTER {
            if let Some(t) = tech::age_advance(pl.age) {
                let check = sim
                    .can_research(me, id, t.id)
                    .map_err(|e| e.to_string().to_uppercase());
                defs.push(
                    Def::on(
                        Action::Research(t.id),
                        t.name.to_uppercase(),
                        'U',
                        format!("{}: {}", t.name.to_uppercase(), cost_words(&t.cost)),
                    )
                    .costing(&t.cost)
                    .lacking(&t.cost, &pl.stockpile)
                    .tipped(tech_tip(t, 'U'))
                    .gated(check),
                );
            }
        }
        let techs: Vec<&TechInfo> = tech::at_building(kind)
            .filter(|t| t.advances_age().is_none() && !pl.has_researched(t.id))
            .collect();
        for (n, t) in techs.iter().enumerate() {
            let check = sim
                .can_research(me, id, t.id)
                .map_err(|e| e.to_string().to_uppercase());
            defs.push(
                Def::on(
                    Action::Research(t.id),
                    t.name.to_uppercase(),
                    TECH_KEYS[n % TECH_KEYS.len()],
                    format!("{}: {}", t.name.to_uppercase(), cost_words(&t.cost)),
                )
                .costing(&t.cost)
                .lacking(&t.cost, &pl.stockpile)
                .tipped(tech_tip(t, TECH_KEYS[n % TECH_KEYS.len()]))
                .gated(check),
            );
        }
        if kind == kinds::FARM {
            // This farm's own switch (`GD-ECON-05`).
            let on = pl.farm_reseeds(id);
            defs.push(Def::on(
                Action::ToggleFarmReseed,
                if on { "RESEED ON" } else { "RESEED OFF" },
                'R',
                format!(
                    "THIS FARM RESEEDS FOR {} WHEN EMPTY",
                    cost_words(&kinds::FARM_RESEED_COST)
                ),
            ));
        } else if matches!(kind, kinds::MARKET | kinds::TOWN_CENTER) {
            // The side's switch, which sets every farm's.
            defs.push(Def::on(
                Action::ToggleReseed,
                if pl.auto_reseed {
                    "RESEED ON"
                } else {
                    "RESEED OFF"
                },
                'R',
                format!(
                    "EVERY FARM RESEEDS FOR {} WHEN EMPTY",
                    cost_words(&kinds::FARM_RESEED_COST)
                ),
            ));
        }
        if queue_len > 0 {
            defs.push(Def::on(
                Action::CancelTrain(id),
                "UNQUEUE",
                'X',
                "REMOVE THE LAST QUEUED ITEM AND REFUND IT",
            ));
        }
        if info.garrison > 0 {
            // T is STOP for units; for a building alone it turns the
            // garrison out. With both selected, STOP comes first.
            let inside = sim.garrison_of(id).len();
            defs.push(
                Def::on(
                    Action::Ungarrison(i as u32),
                    "ALL OUT",
                    'T',
                    format!(
                        "LET THE {inside} INSIDE OUT. RIGHT-CLICK THE BUILDING WITH UNITS TO GARRISON {} OF THEM",
                        info.garrison
                    ),
                )
                .gated(if inside == 0 {
                    Err("NOBODY INSIDE".to_string())
                } else {
                    Ok(())
                }),
            );
        }
    }
    defs
}

/// True if a farm of `me` sits empty because the wood for reseeding is not
/// there ([GD-ECON-05]'s notification).
fn farm_needs_wood(sim: &Simulation, me: u8) -> bool {
    let world = sim.world();
    let Some(pl) = sim.player(me) else {
        return false;
    };
    !pl.can_afford(&kinds::FARM_RESEED_COST)
        && world.slots().any(|s| {
            let i = s.index();
            world.owner[i] == me
                && world.kind[i] == kinds::FARM
                && world.construction[i].is_none()
                && world.resource[i] <= 0
                && pl.farm_reseeds(world.id_at(s))
        })
}

/// "STONE AGE: 1/2 BUILDINGS FOR THE TOOL AGE", or the last age's name.
fn age_progress(sim: &Simulation, me: u8) -> String {
    let Some(pl) = sim.player(me) else {
        return String::new();
    };
    match (pl.age.next(), tech::age_advance(pl.age)) {
        (Some(next), Some(_)) => format!(
            "{}: {}/{} BUILDINGS FOR THE {}",
            pl.age.name().to_uppercase(),
            sim.age_buildings(me, pl.age),
            tech::AGE_BUILDINGS_REQUIRED,
            next.name().to_uppercase()
        ),
        _ => pl.age.name().to_uppercase(),
    }
}

/// One entry in the resource bar.
struct Seg {
    text: String,
    /// Shown small after the text: the worker count.
    sub: Option<String>,
    /// A box behind it, for warnings.
    boxed: Option<u8>,
    /// The resource it counts, by [`Resource::index`]: with the skin, its
    /// icon stands for its name and only `value` is written.
    res: Option<usize>,
    /// The count alone.
    value: String,
    /// The controls hint rather than a status.
    hint: bool,
}

/// The resource bar. Reflows rather than overlaps: at widths where the
/// large text and worker counts no longer fit beside the status, the counts
/// go, then the text shrinks, then the status goes.
/// The Wonder and relic clocks under the top bar's right end, one line
/// each, for every side to see (`GD-WIN-02`, `GD-WIN-03`).
fn victory_clocks(p: &mut Painter<'_>, sim: &Simulation, me: u8, vw: f32) {
    let whose = |owner: u8| {
        if owner == me {
            "YOUR".to_string()
        } else {
            format!("PLAYER {}'S", owner + 1)
        }
    };
    let mut lines: Vec<String> = sim
        .wonder_clocks()
        .into_iter()
        .map(|(_, owner, left)| format!("{} WONDER {}", whose(owner), clock(left)))
        .collect();
    if let Some((owner, left)) = sim.relic_clock() {
        let who = if owner == me {
            "YOU HOLD".to_string()
        } else {
            format!("PLAYER {} HOLDS", owner + 1)
        };
        lines.push(format!("{who} EVERY RELIC {}", clock(left)));
    }
    for (k, line) in lines.iter().enumerate() {
        let w = p.measure(line, 1.0).round() + 12.0;
        let (x, y) = ((vw - w - 6.0).round(), TOP_BAR + 6.0 + k as f32 * 16.0);
        if p.skinned() {
            p.boxed(x, y, w, 14.0, skin::Style::Plate, true);
        } else {
            p.rect(x, y, w, 14.0, BLACK, 0);
            p.rect(x + 1.0, y + 1.0, w - 2.0, 12.0, BROWN_DARK, 0);
        }
        p.text_in(x + 6.0, y + 3.0, line, Ink::Gold, 1.0);
    }
}

/// Ticks as minutes and seconds, rounded up: "9:41".
fn clock(ticks: u64) -> String {
    let s = ticks.div_ceil(sim::TICKS_PER_SECOND as u64);
    format!("{}:{:02}", s / 60, s % 60)
}

/// The resource bar's entries, in order.
fn bar_segments(sim: &Simulation, me: u8, hint: bool, flash: [bool; 4]) -> Vec<Seg> {
    let world = sim.world();
    let mut segs: Vec<Seg> = Vec::new();
    if let Some(pl) = sim.player(me) {
        for r in Resource::ALL {
            let workers = world
                .slots()
                .filter(|s| {
                    world.owner[s.index()] == me
                        && matches!(world.order[s.index()], Order::Gather { resource, .. } if resource == r)
                })
                .count();
            segs.push(Seg {
                text: format!("{} {}", r.name().to_uppercase(), pl.stockpile[r.index()]),
                sub: Some(format!("({workers})")),
                // Short of it for the last click: it flashes.
                boxed: flash[r.index()].then_some(RED),
                res: Some(r.index()),
                value: pl.stockpile[r.index()].to_string(),
                hint: false,
            });
        }
        let housed = pl.pop >= pl.pop_cap;
        segs.push(Seg {
            text: format!("POP {}/{}", pl.pop, pl.pop_cap),
            sub: None,
            res: None,
            value: String::new(),
            boxed: housed.then_some(RED_DARK),
            hint: false,
        });
        let idle = sim.idle_villagers(me).len();
        if idle > 0 {
            segs.push(Seg {
                text: format!("IDLE {idle}"),
                sub: None,
                res: None,
                value: String::new(),
                boxed: Some(if idle > 3 { RED } else { GOLD_DARK }),
                hint: false,
            });
        }
        // The side's civilization, if the match named one, and its age.
        let age = pl.age.name().to_uppercase();
        segs.push(Seg {
            text: match sim.civ(me) {
                Some(civ) => format!("{} {age}", civ.name().to_uppercase()),
                None => age,
            },
            sub: None,
            res: None,
            value: String::new(),
            boxed: None,
            hint: false,
        });
        if farm_needs_wood(sim, me) {
            segs.push(Seg {
                text: "FARM NEEDS WOOD".to_string(),
                sub: None,
                res: None,
                value: String::new(),
                boxed: Some(RED_DARK),
                hint: false,
            });
        }
        if hint {
            segs.push(Seg {
                text: "F1 CONTROLS".to_string(),
                sub: None,
                res: None,
                value: String::new(),
                boxed: Some(GOLD_DARK),
                hint: true,
            });
        }
    }
    segs
}

fn top_bar(
    p: &mut Painter<'_>,
    sim: &Simulation,
    me: u8,
    vw: f32,
    status: &str,
    hint: bool,
    flash: [bool; 4],
) {
    let segs = bar_segments(sim, me, hint, flash);
    if p.skinned() {
        top_bar_skin(p, &segs, vw, status);
        return;
    }
    p.rect(0.0, 0.0, vw, TOP_BAR, BROWN_DARK, 0);
    p.rect(0.0, TOP_BAR - 2.0, vw, 2.0, BLACK, 0);
    let status_w = font::width(status) as f32 + 20.0;
    let measure = |scale: f32, subs: bool, gap: f32| -> f32 {
        10.0 + segs
            .iter()
            .map(|s| {
                let sub = match (&s.sub, subs) {
                    (Some(t), true) => font::width(t) as f32 + 4.0,
                    _ => 0.0,
                };
                font::width(&s.text) as f32 * scale + sub + gap
            })
            .sum::<f32>()
    };
    // (scale, worker counts, gap): the layouts in order of preference.
    let layouts = [
        (2.0, true, 40.0),
        (2.0, false, 24.0),
        (1.0, true, 16.0),
        (1.0, false, 12.0),
    ];
    let with_status = layouts
        .iter()
        .find(|(s, sub, g)| measure(*s, *sub, *g) + status_w <= vw);
    let (scale, subs, gap, show_status, two_lines) = match with_status {
        Some(&(s, sub, g)) => (s, sub, g, true, false),
        None => match layouts
            .iter()
            .find(|(s, sub, g)| measure(*s, *sub, *g) <= vw)
        {
            Some(&(s, sub, g)) => (s, sub, g, false, false),
            // Narrower than even the small layout: two lines, no status.
            None => (1.0, false, 12.0, false, true),
        },
    };
    let mut y = if two_lines {
        3.0
    } else if scale > 1.5 {
        6.0
    } else {
        10.0
    };
    let mut x = 10.0;
    for s in &segs {
        let w = font::width(&s.text) as f32 * scale;
        if two_lines && x + w > vw - 10.0 {
            if y > 3.0 {
                break; // Out of lines: the rest is dropped, not overlapped.
            }
            y = 14.0;
            x = 10.0;
        }
        if let Some(colour) = s.boxed {
            let pad = if two_lines { 1.0 } else { 3.0 };
            p.rect(
                x - 4.0,
                y - pad,
                w + 8.0,
                7.0 * scale + 2.0 * pad,
                colour,
                0,
            );
        }
        p.text(x, y, &s.text, false, scale);
        x += w;
        if let (Some(t), true) = (&s.sub, subs) {
            p.text(x + 4.0, y + 7.0 * scale - 7.0, t, false, 1.0);
            x += font::width(t) as f32 + 4.0;
        }
        x += gap;
    }
    if show_status {
        let sw = font::width(status) as f32;
        p.text(vw - sw - 10.0, 10.0, status, false, 1.0);
    }
}

/// The resource bar in the skin: a parchment band with the resources'
/// own pictures for their names, the same entries and the same reflow as
/// How the skin writes a key on a key cap: the keys that are a speck of ink
/// (the period, the comma, the equals sign and the minus) with their names.
pub(crate) fn key_cap_text(key: &str) -> String {
    match key {
        "." => "PERIOD .",
        "," => "COMMA ,",
        "=" => "EQUALS =",
        "-" => "MINUS -",
        "/" => "SLASH /",
        ";" => "SEMICOLON ;",
        other => return other.to_string(),
    }
    .to_string()
}

/// The terracotta dot before an alert in the resource bar, HUD px.
const DOT: f32 = 7.0;

/// [`top_bar`]'s, measured in the skin's type.
fn top_bar_skin(p: &mut Painter<'_>, segs: &[Seg], vw: f32, status: &str) {
    // The band's ends and top run off the window; its shadow falls on the
    // world.
    p.boxed(
        -12.0,
        -12.0,
        vw + 24.0,
        TOP_BAR + 12.0,
        skin::Style::Panel,
        true,
    );
    let icon_w = 20.0;
    // Pictures in place of the names only if every resource has one.
    let icons = (0..4).all(|r| p.has_icon(skin::ICON_ID + r));
    let shown = |s: &Seg| -> String {
        if icons && s.res.is_some() {
            s.value.clone()
        } else {
            s.text.clone()
        }
    };
    let seg_w = |p: &Painter<'_>, s: &Seg, scale: f32, subs: bool| -> f32 {
        let icon = if icons && s.res.is_some() {
            icon_w
        } else {
            0.0
        };
        let sub = match (&s.sub, subs) {
            (Some(t), true) => p.measure(t, 1.0) + 4.0,
            _ => 0.0,
        };
        let dot = if !s.hint && s.boxed.is_some() && s.res.is_none() {
            DOT + 4.0
        } else {
            0.0
        };
        let scale = if s.hint { 1.0 } else { scale };
        icon + dot + p.measure(&shown(s), scale) + sub
    };
    let status_w = p.measure(status, 1.0) + 20.0;
    let measure = |p: &Painter<'_>, scale: f32, subs: bool, gap: f32| -> f32 {
        10.0 + segs
            .iter()
            .map(|s| seg_w(p, s, scale, subs) + gap)
            .sum::<f32>()
    };
    let layouts = [
        (2.0, true, 28.0),
        (2.0, false, 20.0),
        (1.0, true, 16.0),
        (1.0, false, 12.0),
    ];
    let with_status = layouts
        .iter()
        .find(|(s, sub, g)| measure(p, *s, *sub, *g) + status_w <= vw)
        .copied();
    let (scale, subs, gap, show_status, two_lines) = match with_status {
        Some((s, sub, g)) => (s, sub, g, true, false),
        None => match layouts
            .iter()
            .find(|(s, sub, g)| measure(p, *s, *sub, *g) <= vw)
        {
            Some(&(s, sub, g)) => (s, sub, g, false, false),
            None => (1.0, false, 12.0, false, true),
        },
    };
    let mut y = if two_lines {
        3.0
    } else if scale > 1.5 {
        6.0
    } else {
        9.0
    };
    let mut x = 10.0;
    for s in segs {
        let w = seg_w(p, s, scale, false);
        if two_lines && x + w > vw - 10.0 {
            if y > 3.0 {
                break;
            }
            y = 14.0;
            x = 10.0;
        }
        // A chip is a thing to click, and nothing in the bar is: it is
        // text. What wants attention (a full house, idle villagers, a
        // farm without wood) is in rubric after a terracotta dot, the
        // hint to press F1 is muted, and only a resource the last click
        // fell short of takes a wash for the moment it flashes.
        let flash = s.res.is_some() && s.boxed.is_some();
        let alert = !flash && !s.hint && s.boxed.is_some();
        let style = flash.then_some(skin::Style::Flash);
        if let Some(style) = style {
            let pad = if two_lines { 1.0 } else { 4.0 };
            p.boxed(
                x - 5.0,
                y - pad,
                w + 10.0,
                7.0 * scale + 2.0 * pad,
                style,
                false,
            );
        }
        let ink = if flash {
            skin::Ink::Ink
        } else if alert {
            skin::Ink::Rubric
        } else if s.hint {
            skin::Ink::Muted
        } else {
            skin::Ink::Ink
        };
        let mut tx = x;
        if alert {
            let d = DOT;
            p.boxed(
                x,
                y + (7.0 * scale - d) / 2.0,
                d,
                d,
                skin::Style::Warn,
                false,
            );
            tx += d + 4.0;
        }
        if let (true, Some(r)) = (icons, s.res) {
            let h = if two_lines { 10.0 } else { 18.0 };
            p.icon(
                skin::ICON_ID + r as KindId,
                (x, y + 7.0 * scale / 2.0 - h / 2.0, icon_w - 2.0, h),
                0,
            );
            tx += icon_w;
        }
        if s.hint {
            // Small, on the others' baseline.
            tx += p.type_in(tx, y + 7.0 * scale - 7.0, &shown(s), ink, 1.0);
        } else {
            tx += p.type_in(tx, y, &shown(s), ink, scale);
        }
        if let (Some(t), true) = (&s.sub, subs) {
            tx += 4.0 + p.type_in(tx + 4.0, y + 7.0 * scale - 7.0, t, skin::Ink::Ink, 1.0);
        }
        x = tx + gap;
    }
    if show_status {
        let sw = p.measure(status, 1.0);
        p.type_in(vw - sw - 10.0, 10.0, status, skin::Ink::Ink, 1.0);
    }
}

impl Hud {
    /// Builds the HUD for a frame.
    pub fn build(atlas: &Atlas, input: &HudInput<'_>) -> Hud {
        let s = input.ui_scale.max(0.5);
        let scale = s;
        let (vw, vh) = (input.camera.viewport.0 / s, input.camera.viewport.1 / s);
        let hover = input.hover.map(|(x, y)| (x / s, y / s));
        let mut p = Painter::scaled(atlas, s);
        p.owner_row = row_for_owner(input.player);
        p.owner_look = look_of(input.sim, input.player);
        let mut buttons = Vec::new();
        let sim = input.sim;
        let world = sim.world();
        let me = input.player;

        // ----- top bar: resources, population, idle villagers, age, status
        let status = format!(
            "{}{} {:.0} FPS {:.1}X",
            input.status,
            if input.paused { " PAUSED" } else { "" },
            input.fps,
            input.speed
        );
        top_bar(
            &mut p,
            sim,
            me,
            vw,
            &status,
            !input.help && controls_hint(sim),
            input.flash,
        );

        // ----- bottom panel
        let py = vh - BOTTOM_PANEL;
        let reserve = MINIMAP_RESERVE.min(vw * 0.3);
        let panel_w = vw - reserve;
        let left_w = 260.0_f32.min(panel_w * 0.4).floor();
        if p.skinned() {
            // A parchment band along the foot, its ends and foot off the
            // window; a bronze rule between the selection and the grid; the
            // minimap set in a sunken well (`MinimapRect::bottom_right`).
            p.boxed(
                -12.0,
                py,
                vw + 24.0,
                BOTTOM_PANEL + 12.0,
                skin::Style::Panel,
                true,
            );
            p.fill(left_w, py + 10.0, 1.0, BOTTOM_PANEL - 20.0, skin::BRONZE);
            p.fill(
                left_w + 1.0,
                py + 10.0,
                1.0,
                BOTTOM_PANEL - 20.0,
                skin::GOLD_LINE,
            );
            let (mw, margin) = (256.0, 16.0);
            if reserve >= mw * 0.5 {
                // The well stays inside the panel, so the frame covers no
                // more of the world than the old panel did: the diamond's
                // top point stands above it, as it always has.
                let (mx, my) = (vw - margin - mw, vh - margin - mw * 0.5);
                let top = (my - 3.0).max(py + 8.0);
                p.boxed(
                    mx - 3.0,
                    top,
                    mw + 6.0,
                    my + mw * 0.5 + 3.0 - top,
                    skin::Style::Trough,
                    false,
                );
            }
        } else {
            p.rect(0.0, py, vw, BOTTOM_PANEL, BROWN_DARK, 0);
            p.rect(0.0, py, vw, 2.0, BLACK, 0);
            p.rect(left_w, py + 8.0, 2.0, BOTTOM_PANEL - 16.0, BLACK, 0);
        }

        // Selection summary.
        let selected: Vec<Slot> = world
            .slots()
            .filter(|s| input.selected.contains(&(s.index() as u32)))
            .collect();
        let mut ty = py + 10.0;
        let text_w = left_w - 20.0;
        match selected.len() {
            0 => {
                p.text(10.0, ty, "NOTHING SELECTED", false, 1.0);
                ty += 12.0;
                p.text(10.0, ty, "CLICK OR DRAG TO SELECT", false, 1.0);
            }
            1 => {
                let i = selected[0].index();
                let info = kinds::info(world.kind[i]);
                let name = p.fit_at(&info.name.to_uppercase(), text_w, 2.0);
                p.text(10.0, ty, &name, false, 2.0);
                ty += 20.0;
                let hp = fx_to_f32(world.health[i]);
                p.text(
                    10.0,
                    ty,
                    &format!(
                        "HP {:.0}/{}",
                        hp,
                        sim.max_health_of(world.owner[i], world.kind[i])
                    ),
                    false,
                    1.0,
                );
                // Health bar.
                let bw = text_w;
                let frac =
                    (hp / sim.max_health_of(world.owner[i], world.kind[i]) as f32).clamp(0.0, 1.0);
                if p.skinned() {
                    let c = if frac > 0.5 {
                        skin::MALACHITE
                    } else {
                        skin::RED_OCHRE
                    };
                    p.bar(10.0, ty + 10.0, bw, 6.0, frac, c);
                } else {
                    p.rect(10.0, ty + 10.0, bw, 6.0, BLACK, 0);
                    p.rect(
                        11.0,
                        ty + 11.0,
                        (bw - 2.0) * frac,
                        4.0,
                        if frac > 0.5 { GREEN_LIGHT } else { RED },
                        0,
                    );
                }
                ty += 22.0;
                // With the skin, its picture in a small framed inset at
                // the right, under the bar; the lines beside it keep
                // clear of it (`docs/look/ui.md`).
                // As the world draws it: its owner's architecture and age,
                // a site at its stage.
                let portrait = skin::PORTRAIT_ID + world.kind[i];
                let (age, arch) = look_of(sim, world.owner[i]);
                let state = match world.construction[i] {
                    Some(done) => skin::STATE_STAGE + site_stage(done, info.build_work().max(1)),
                    None => skin::STATE_STANDING,
                };
                let look = p.atlas().hud_look(world.kind[i], age, arch, state);
                let inset = p
                    .icon_look_width(portrait, look, skin::PANEL)
                    .map(|_| {
                        let (iw, ih) = (skin::PANEL_W + 6.0, skin::PANEL_H + 6.0);
                        (left_w - 10.0 - iw, ty, iw, ih)
                    })
                    .filter(|r| r.0 > 120.0);
                let text_w = match inset {
                    Some((ix, ..)) => ix - 16.0,
                    None => text_w,
                };
                if let Some((ix, iy, iw, ih)) = inset {
                    p.boxed(ix, iy, iw, ih, skin::Style::Trough, false);
                    p.icon_look(
                        portrait,
                        look,
                        skin::PANEL,
                        (ix + 3.0, iy + 3.0, iw - 6.0, ih - 6.0),
                        row_for_owner(world.owner[i]),
                    );
                }
                if let Some(done) = world.construction[i] {
                    let frac = done as f32 / info.build_work().max(1) as f32;
                    let pct = done * 100 / info.build_work().max(1);
                    let line = format!("BUILDING {pct}%");
                    p.text(10.0, ty, &line, false, 1.0);
                    if p.skinned() {
                        // A gold bar beside the words, as the site's bar
                        // over the world.
                        let bx = (10.0 + p.measure(&line, 1.0) + 6.0).round();
                        let bw = 10.0 + text_w - bx;
                        if bw > 20.0 {
                            p.bar(bx, ty + 1.0, bw, 6.0, frac, skin::GOLD);
                        }
                    }
                    ty += 12.0;
                }
                if let Some((r, n)) = world.carry[i] {
                    p.text(
                        10.0,
                        ty,
                        &format!("CARRYING {} {}", n, r.name().to_uppercase()),
                        false,
                        1.0,
                    );
                    ty += 12.0;
                }
                if let Some((r, full)) = info.resource {
                    if !info.mobile && world.owner[i] != kinds::GAIA {
                        let full = sim.modifiers(world.owner[i]).farm_yield(full);
                        p.text(
                            10.0,
                            ty,
                            &format!("{} {}/{}", r.name().to_uppercase(), world.resource[i], full),
                            false,
                            1.0,
                        );
                        ty += 12.0;
                    }
                }
                if info.garrison > 0 && world.construction[i].is_none() {
                    let inside = sim.garrison_of(world.id_at(selected[0])).len();
                    p.text(
                        10.0,
                        ty,
                        &format!("INSIDE {inside}/{}", info.garrison),
                        false,
                        1.0,
                    );
                    ty += 12.0;
                }
                if sim.carried_relic(world.id_at(selected[0])).is_some() {
                    let line = if world.kind[i] == kinds::TEMPLE {
                        format!(
                            "RELICS {}, A GOLD EACH 2S",
                            sim.relics_held_by(world.id_at(selected[0]))
                        )
                    } else {
                        "CARRYING A RELIC".to_string()
                    };
                    p.text_in(10.0, ty, &fit(&line, text_w), Ink::Gold, 1.0);
                    ty += 12.0;
                }
                if world.kind[i] == kinds::PRIEST {
                    // Faith: full at a spent reload (`GD-PRIEST-02`).
                    let spent = u32::from(world.reload[i]);
                    let full = u32::from(sim::priests::FAITH_TICKS);
                    let pct = 100 * (full - spent.min(full)) / full;
                    p.text(10.0, ty, &format!("FAITH {pct}%"), false, 1.0);
                    ty += 12.0;
                }
                if info.combat.attack > 0 {
                    let m = sim.modifiers(world.owner[i]);
                    let armour = crate::combat_view::armour_words(info, &m);
                    p.text(
                        10.0,
                        ty,
                        &fit(&crate::combat_view::attack_words(info, &m), text_w),
                        false,
                        1.0,
                    );
                    ty += 12.0;
                    p.text(10.0, ty, &fit(&armour, text_w), false, 1.0);
                    ty += 12.0;
                    if world.owner[i] == me && info.mobile {
                        let line = format!(
                            "{}, {}",
                            stance_label(world.stance[i]),
                            formation_label(world.formation[i])
                        );
                        p.text(10.0, ty, &fit(&line, text_w), false, 1.0);
                        ty += 12.0;
                    }
                }
                let job = match world.order[i] {
                    Order::Idle if info.mobile => "IDLE",
                    Order::Idle => "",
                    Order::Move { .. } => "MOVING",
                    Order::Gather {
                        phase: GatherPhase::Working,
                        ..
                    } => "GATHERING",
                    Order::Gather {
                        phase: GatherPhase::ToDropoff { .. },
                        ..
                    } => "RETURNING",
                    Order::Gather { .. } => "GOING TO GATHER",
                    Order::Build { working: true, .. } => "BUILDING",
                    Order::Build { .. } => "GOING TO BUILD",
                    Order::Repair { working: true, .. } => "REPAIRING",
                    Order::Repair { .. } => "GOING TO REPAIR",
                    Order::Attack {
                        then: sim::Then::Hunt(_),
                        ..
                    } => "HUNTING",
                    Order::Attack { .. } => "ATTACKING",
                    Order::AttackMove { .. } => "ATTACK-MOVING",
                    Order::Patrol { .. } => "PATROLLING",
                    Order::Flee { .. } => "FLEEING",
                    Order::Garrison { .. } => "GOING INSIDE",
                    Order::Relic { .. }
                        if sim.carried_relic(world.id_at(selected[0])).is_some() =>
                    {
                        "TAKING THE RELIC HOME"
                    }
                    Order::Relic { .. } => "GOING FOR A RELIC",
                    Order::Convert { chant: 0, .. } => "GOING TO CONVERT",
                    Order::Convert { .. } => "CONVERTING",
                    Order::Unload { .. } => "SAILING TO LAND THEM",
                    Order::Trade { out: true, .. } => "SAILING OUT TO TRADE",
                    Order::Trade { .. } => "BRINGING GOLD HOME",
                };
                if !job.is_empty() {
                    // What is queued behind it (`UX-CMD-04`).
                    let queued = world.queue_at(i).len();
                    let line = if queued > 0 {
                        format!("{job}, THEN {queued} MORE")
                    } else {
                        job.to_string()
                    };
                    p.text(10.0, ty, &line, false, 1.0);
                    ty += 12.0;
                }
                if let Some(q) = world.production[i].as_ref() {
                    if let Some(head) = q.queue.first() {
                        let (verb, name, total) = match head.item {
                            Item::Unit(k) => {
                                let u = kinds::info(k);
                                ("TRAINING", u.name.to_uppercase(), u.build_ticks())
                            }
                            Item::Tech(t) => {
                                let t = tech::info(t);
                                (
                                    "RESEARCHING",
                                    t.map_or("?", |t| t.name).to_uppercase(),
                                    t.map_or(1, |t| t.ticks()),
                                )
                            }
                        };
                        let pct = head.progress * 100 / total.max(1);
                        p.text(
                            10.0,
                            ty,
                            &fit(&format!("{verb} {name} {pct}%"), text_w),
                            false,
                            1.0,
                        );
                    }
                    // The queue strip: one box per item, the head filling
                    // as it progresses ([UX-CMD-06]).
                    let sy = py + BOTTOM_PANEL - 30.0;
                    for (n, item) in q.queue.iter().enumerate().take(5) {
                        let bx = 10.0 + n as f32 * 26.0;
                        if p.skinned() {
                            p.boxed(bx, sy, 22.0, 20.0, skin::Style::Button, false);
                        } else {
                            p.rect(bx, sy, 22.0, 20.0, BLACK, 0);
                            p.rect(bx + 1.0, sy + 1.0, 20.0, 18.0, BROWN, 0);
                        }
                        let (letter, total) = match item.item {
                            Item::Unit(k) => {
                                let u = kinds::info(k);
                                (u.name.chars().next().unwrap_or('?'), u.build_ticks())
                            }
                            Item::Tech(t) => tech::info(t).map_or(('?', 1), |t| {
                                (t.name.chars().next().unwrap_or('?'), t.ticks())
                            }),
                        };
                        if n == 0 {
                            let frac = item.progress as f32 / total.max(1) as f32;
                            let fill = (18.0 * frac.clamp(0.0, 1.0)).round();
                            p.rect(bx + 1.0, sy + 19.0 - fill, 20.0, fill, GOLD, 0);
                        }
                        // With the skin, a unit in the queue is its picture.
                        let pictured = match item.item {
                            Item::Unit(k) => {
                                let (age, arch) = look_of(sim, me);
                                let look = p.atlas().hud_look(k, age, arch, skin::STATE_STANDING);
                                p.icon_look(
                                    skin::PORTRAIT_ID + k,
                                    look,
                                    0,
                                    (bx + 1.0, sy + 1.0, 20.0, 18.0),
                                    row_for_owner(me),
                                )
                            }
                            Item::Tech(_) => false,
                        };
                        if !pictured {
                            let l = letter.to_string();
                            let lx = bx + ((22.0 - p.measure(&l, 1.0)) / 2.0).round();
                            p.text(lx, sy + 6.0, &l, true, 1.0);
                        }
                    }
                }
            }
            n => {
                let villagers = selected
                    .iter()
                    .filter(|s| world.kind[s.index()] == kinds::VILLAGER)
                    .count();
                p.text(10.0, ty, &format!("{n} SELECTED"), false, 2.0);
                ty += 20.0;
                // With the skin, a chip per kind along the foot: its
                // picture and how many (`docs/look/ui.md`).
                if p.skinned() {
                    // One chip for each kind and each look of it (an
                    // owner's architecture and age).
                    let mut by_kind: Vec<(KindId, usize, u8)> = Vec::new();
                    for s in &selected {
                        let k = world.kind[s.index()];
                        let o = world.owner[s.index()];
                        let l = look_of(sim, o);
                        match by_kind
                            .iter_mut()
                            .find(|e| e.0 == k && look_of(sim, e.2) == l)
                        {
                            Some(e) => e.1 += 1,
                            None => by_kind.push((k, 1, o)),
                        }
                    }
                    // Villagers first, then the soldiers in table order.
                    by_kind.sort_by_key(|e| (e.0 != kinds::VILLAGER, e.0));
                    let sy = py + BOTTOM_PANEL - 32.0;
                    let mut bx = 10.0;
                    for (k, count, owner) in by_kind {
                        let portrait = skin::PORTRAIT_ID + k;
                        let (age, arch) = look_of(sim, owner);
                        let look = p.atlas().hud_look(k, age, arch, skin::STATE_STANDING);
                        if p.icon_look_width(portrait, look, skin::SMALL_CROP)
                            .is_none()
                        {
                            continue;
                        }
                        let (cw, ch) = (30.0, 24.0);
                        if bx + cw > left_w - 10.0 {
                            break;
                        }
                        p.boxed(bx, sy, cw, ch, skin::Style::Button, false);
                        p.icon_look(
                            portrait,
                            look,
                            skin::SMALL_CROP,
                            (bx + 1.0, sy + 1.0, cw - 2.0, ch - 2.0),
                            row_for_owner(owner),
                        );
                        // The count on a key cap inside the chip's corner.
                        let num = count.to_string();
                        let nw = p.measure(&num, 1.0).max(5.0) + 6.0;
                        let (kx, ky) = (bx + cw - nw - 1.0, sy + ch - 12.0);
                        p.boxed(kx, ky, nw, 11.0, skin::Style::Trough, false);
                        let tw = p.measure(&num, 1.0);
                        p.type_in(
                            (kx + (nw - tw) / 2.0).round(),
                            ky + 2.0,
                            &num,
                            skin::Ink::Cream,
                            1.0,
                        );
                        bx += cw + 6.0;
                    }
                }
                if villagers > 0 {
                    p.text(10.0, ty, &format!("{villagers} VILLAGERS"), false, 1.0);
                    ty += 12.0;
                }
                // Soldiers by kind, in table order, as many as fit.
                let mut kinds_: Vec<KindId> = selected
                    .iter()
                    .map(|s| world.kind[s.index()])
                    .filter(|&k| k != kinds::VILLAGER && kinds::info(k).mobile)
                    .collect();
                kinds_.sort_unstable();
                kinds_.dedup();
                for k in kinds_.into_iter().take(4) {
                    let count = selected
                        .iter()
                        .filter(|s| world.kind[s.index()] == k)
                        .count();
                    p.text(
                        10.0,
                        ty,
                        &fit(&format!("{count} {}", unit_plural(k)), text_w),
                        false,
                        1.0,
                    );
                    ty += 12.0;
                }
            }
        }

        // Command grid: five across, three down, sized to the room it has.
        let grid_x = left_w + 14.0;
        let grid_w = (panel_w - grid_x - 6.0).max(BUTTON_MIN_W);
        let bw = ((grid_w - BUTTON_GAP * (GRID_COLS as f32 - 1.0)) / GRID_COLS as f32)
            .clamp(BUTTON_MIN_W, BUTTON_W)
            .floor();
        let defs = commands(
            sim,
            me,
            &selected,
            input.build_mode,
            input.targeting,
            input.defences,
        );
        let lately: Vec<TechId> = input
            .fresh
            .iter()
            .filter(|(_, at)| sim.tick().saturating_sub(*at) < FRESH_TICKS)
            .map(|(t, _)| *t)
            .collect();
        for (n, mut d) in defs.into_iter().take(GRID_COLS * GRID_ROWS).enumerate() {
            let col = (n % GRID_COLS) as f32;
            let row = (n / GRID_COLS) as f32;
            // The key the letter is bound to, on the button and in the
            // tooltip's first line (`GD-A11Y-02`).
            let shown = if d.hotkey == ' ' {
                String::new()
            } else {
                input.settings.letter_shown(d.hotkey)
            };
            if let Some(first) = d.tip.first_mut() {
                if let Some(name) = first.strip_suffix(&format!("({})", d.hotkey)) {
                    *first = format!("{name}({shown})");
                }
            }
            let b = Button {
                x: grid_x + col * (bw + BUTTON_GAP),
                y: py + 10.0 + row * (BUTTON_H + BUTTON_GAP),
                w: bw,
                h: BUTTON_H,
                action: d.action,
                label: d.label,
                cost: d.cost,
                hotkey: d.hotkey,
                enabled: d.enabled,
                reason: d.reason,
                tip: d.tip,
                lacks: d.lacks,
                fresh: sim
                    .player(me)
                    .is_some_and(|pl| lately.iter().any(|t| opened_by(d.action, *t, pl))),
            };
            let lit = hover.is_some_and(|(hx, hy)| b.contains(hx, hy));
            p.button_keyed(&b, lit, &shown);
            buttons.push(b);
        }
        // The line under the grid: the hovered button's story, else what
        // placement is doing, else where the player stands toward the next
        // age.
        let hovered = buttons
            .iter()
            .find(|b| hover.is_some_and(|(hx, hy)| b.contains(hx, hy)));
        let line = match (hovered, input.build_mode) {
            (Some(b), _) => b.reason.clone(),
            (None, Some(kind)) if kinds::is_wall(kind) => format!(
                "PLACING {}: DRAG A RUN, ESC TO CANCEL",
                kinds::info(kind).name.to_uppercase()
            ),
            (None, Some(kind)) if kind == kinds::GATE => {
                "PLACING GATE: CLICK A WALL OF YOURS OR OPEN GROUND, ESC TO CANCEL".to_string()
            }
            (None, Some(kind)) => format!(
                "PLACING {}: CLICK TO BUILD, ESC TO CANCEL",
                kinds::info(kind).name.to_uppercase()
            ),
            (None, None) => age_progress(sim, me),
        };
        let line_y = py + 10.0 + GRID_ROWS as f32 * (BUTTON_H + BUTTON_GAP) + 2.0;
        let line = p.fit(&line, grid_w);
        p.text(grid_x, line_y, &line, false, 1.0);
        // The tooltip (`UX-TIP-01`): a box above the panel by the hovered
        // button, its lines the button's, the reason last when it is
        // greyed. Tooltips are the manual.
        if let Some(b) = hovered.filter(|b| !b.tip.is_empty()) {
            let mut lines = b.tip.clone();
            if !b.enabled {
                lines.push(b.reason.clone());
            }
            // With the skin, a line more of room: its type is taller.
            let (lh, top) = if p.skinned() {
                (11.0, 6.0)
            } else {
                (10.0, 4.0)
            };
            let lines: Vec<String> = lines.iter().map(|l| p.fit(l, 320.0)).collect();
            let w = lines
                .iter()
                .map(|l| p.measure(l, 1.0).ceil())
                .fold(0.0, f32::max)
                + 12.0;
            let h = lines.len() as f32 * lh + 2.0 * top;
            let x = b.x.clamp(4.0, (vw - w - 4.0).max(4.0)).round();
            let y = (py - h - 4.0).round();
            if p.skinned() {
                p.boxed(x, y, w, h, skin::Style::Plate, true);
            } else {
                p.rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, BLACK, 0);
                p.rect(x, y, w, h, BROWN_DARK, 0);
            }
            for (i, l) in lines.iter().enumerate() {
                let ly = y + top + i as f32 * lh;
                if i == 0 {
                    p.text_in(x + 6.0, ly, l, Ink::Gold, 1.0);
                } else if !b.enabled && i == lines.len() - 1 {
                    if p.skinned() {
                        let lw = p.measure(l, 1.0).ceil();
                        p.boxed(x + 3.0, ly - 2.0, lw + 6.0, 11.0, skin::Style::Warn, false);
                        p.type_in(x + 6.0, ly, l, skin::Ink::Cream, 1.0);
                    } else {
                        p.rect(
                            x + 4.0,
                            ly - 1.0,
                            font::width(l) as f32 + 4.0,
                            9.0,
                            RED_DARK,
                            0,
                        );
                        p.text(x + 6.0, ly, l, false, 1.0);
                    }
                } else {
                    p.text(x + 6.0, ly, l, false, 1.0);
                }
            }
        }
        // The first-time hint (`docs/03` §7): one line, centred above the
        // panel, gold-marked, out of the way of the notices on the left.
        let hint = input
            .hint
            .filter(|_| !input.help)
            .map(|h| p.fit(h, vw - 40.0));
        if let Some(h) = &hint {
            let w = p.measure(h, 1.0).ceil() + 28.0;
            let x = ((vw - w) / 2.0).round();
            let y = py - 30.0;
            if p.skinned() {
                p.boxed(x, y - 1.0, w, 18.0, skin::Style::Plate, true);
                p.boxed(x + 4.0, y + 3.0, 9.0, 9.0, skin::Style::Gold, false);
            } else {
                p.rect(x - 1.0, y - 1.0, w + 2.0, 18.0, BLACK, 0);
                p.rect(x, y, w, 16.0, BROWN_DARK, 0);
                p.rect(x + 4.0, y + 4.0, 8.0, 8.0, GOLD_DARK, 0);
            }
            p.text(x + 18.0, y + 4.0, h, false, 1.0);
        }

        // A scenario's narrator, across the top of the world under the bar,
        // and its objectives in the top right corner (`docs/02` §13).
        if !input.help {
            scenario_overlay(&mut p, sim, input.narration, vw);
        }

        // Health bars over selected damaged units and construction bars over sites.
        for s in &selected {
            let i = s.index();
            let info = kinds::info(world.kind[i]);
            let hp = fx_to_f32(world.health[i])
                / sim.max_health_of(world.owner[i], world.kind[i]) as f32;
            let under_construction = world.construction[i].is_some();
            if hp >= 0.999 && !under_construction {
                continue;
            }
            let pos = world.pos[i];
            let (wx, wy) = (fx_to_f32(pos.x), fx_to_f32(pos.y));
            let (gx, gy) = iso::project(wx, wy, iso::ground_height(sim.map(), wx, wy));
            let (sx, sy) = input.camera.to_window(gx, gy);
            let (sx, sy) = (sx / scale, sy / scale);
            let lift = if info.footprint > 0 { 60.0 } else { 50.0 } * input.camera.zoom() / scale;
            let w = 32.0;
            let frac = if under_construction {
                world.construction[i].unwrap_or(0) as f32 / info.build_work().max(1) as f32
            } else {
                hp.clamp(0.0, 1.0)
            };
            let colour = if under_construction {
                GOLD
            } else if hp > 0.5 {
                GREEN_LIGHT
            } else {
                RED
            };
            if p.skinned() {
                let c = match colour {
                    GOLD => skin::GOLD,
                    GREEN_LIGHT => skin::MALACHITE,
                    _ => skin::RED_OCHRE,
                };
                p.world_bar(sx - w / 2.0 - 1.0, sy - lift - 1.0, w + 2.0, 6.0, frac, c);
            } else {
                p.rect(sx - w / 2.0 - 1.0, sy - lift - 1.0, w + 2.0, 6.0, BLACK, 0);
                p.rect(sx - w / 2.0, sy - lift, w * frac, 4.0, colour, 0);
            }
        }

        // The notification stack (`docs/03` §6.3): what just happened to
        // the side, newest at the bottom, above the panel on the left. A
        // notice with a place is a button that puts the camera there.
        let bottom = vh - BOTTOM_PANEL - 8.0;
        for (i, n) in input.notices.iter().enumerate() {
            let depth = (input.notices.len() - 1 - i) as f32;
            let y = bottom - (depth + 1.0) * NOTICE_H;
            let text = p.fit(&n.text, NOTICE_W - 28.0);
            let mark = match n.kind {
                NoticeKind::Attack => RED,
                NoticeKind::Loss => GREY,
                NoticeKind::Research => GOLD,
                NoticeKind::Age => GOLD_LIGHT,
                NoticeKind::Cheat => GREEN_LIGHT,
            };
            if p.skinned() {
                p.boxed(8.0, y, NOTICE_W, NOTICE_H - 2.0, skin::Style::Plate, true);
                let style = match n.kind {
                    NoticeKind::Attack => skin::Style::Warn,
                    NoticeKind::Loss => skin::Style::Disabled,
                    NoticeKind::Cheat => skin::Style::Accent,
                    NoticeKind::Research | NoticeKind::Age => skin::Style::Gold,
                };
                p.boxed(12.0, y + 3.0, 8.0, 8.0, style, false);
            } else {
                p.rect(8.0, y, NOTICE_W, NOTICE_H - 2.0, BLACK, 0);
                p.rect(9.0, y + 1.0, NOTICE_W - 2.0, NOTICE_H - 4.0, BROWN_DARK, 0);
                p.rect(12.0, y + 3.0, 8.0, 8.0, mark, 0);
            }
            p.text(24.0, y + 3.0, &text, false, 1.0);
            if n.tile.is_some() {
                buttons.push(Button {
                    x: 8.0,
                    y,
                    w: NOTICE_W,
                    h: NOTICE_H - 2.0,
                    action: Action::Jump(i),
                    label: text,
                    cost: String::new(),
                    hotkey: ' ',
                    enabled: true,
                    reason: "CLICK TO LOOK".to_string(),
                    tip: Vec::new(),
                    lacks: [false; 4],
                    fresh: false,
                });
            }
        }

        victory_clocks(&mut p, input.sim, me, vw);

        // Notifications share a frame; only an age-up announces unlocks ([GD-AGE-02]).
        if let Some(banner) = input.banner {
            let text = banner.title();
            let scale = 3.0;
            let tw = p.measure_ink(&text, Ink::Gold, scale).ceil();
            let w = tw + 32.0;
            let x = ((vw - w) / 2.0).round();
            let y = TOP_BAR + 28.0;
            if p.skinned() {
                p.boxed(x, y, w, 40.0, skin::Style::Panel, true);
            } else {
                p.rect(x, y, w, 40.0, BLACK, 0);
                p.rect(x + 2.0, y + 2.0, w - 4.0, 36.0, BROWN_DARK, 0);
                p.rect(x + 2.0, y + 2.0, w - 4.0, 2.0, GOLD, 0);
                p.rect(x + 2.0, y + 36.0, w - 4.0, 2.0, GOLD, 0);
            }
            p.text_in(x + 16.0, y + 10.0, &text, Ink::Gold, scale);
            if let Some(sub) = banner.subtitle() {
                let sw = p.measure(sub, 1.0).ceil();
                let sx = ((vw - sw) / 2.0).round();
                if p.skinned() {
                    // Over the world the line stands on a plate, to read.
                    p.boxed(
                        sx - 8.0,
                        y + 42.0,
                        sw + 16.0,
                        15.0,
                        skin::Style::Plate,
                        true,
                    );
                }
                p.text(sx, y + 46.0, sub, false, 1.0);
            }
        }

        // The controls overlay, over everything but the panels.
        if input.help {
            let [general, orders] = controls(input.settings);
            let rows = general.len().max(orders.len());
            // The skin's panel is as wide as its columns want (at least the
            // old one's 620 and a little more): the Town Center's line
            // ("NEEDS A GOVERNMENT CENTRE") was cut short in the old face's
            // columns, and the skin's type at a larger UI scale is wider
            // than at 1.
            let (key_w, pw) = if p.skinned() {
                let widest = |f: &dyn Fn(&(String, String)) -> f32| {
                    general
                        .iter()
                        .chain(orders.iter())
                        .map(f)
                        .fold(0.0_f32, f32::max)
                };
                let keys = widest(&|(k, _)| p.measure_ink(k, Ink::Gold, 1.0));
                let what = widest(&|(_, w)| p.measure(w, 1.0));
                let key_w = (keys.ceil() + 8.0).clamp(40.0, 96.0);
                let col = key_w + what.ceil() + 10.0;
                (key_w, (2.0 * col + 24.0).max(660.0).min(vw - 16.0))
            } else {
                (66.0, 620.0_f32.min(vw - 16.0))
            };
            let line = 11.0;
            let ph = 40.0 + rows as f32 * line + 22.0;
            let world_h = vh - TOP_BAR - BOTTOM_PANEL;
            let x = ((vw - pw) / 2.0).round();
            let y = (TOP_BAR + ((world_h - ph) / 2.0).max(4.0)).round();
            if p.skinned() {
                p.boxed(x, y, pw, ph, skin::Style::Panel, true);
            } else {
                p.rect(x, y, pw, ph, BLACK, 0);
                p.rect(x + 2.0, y + 2.0, pw - 4.0, ph - 4.0, BROWN_DARK, 0);
                p.rect(x + 2.0, y + 2.0, pw - 4.0, 2.0, GOLD, 0);
                p.rect(x + 2.0, y + ph - 4.0, pw - 4.0, 2.0, GOLD, 0);
            }
            let title = "CONTROLS";
            let tw = p.measure_ink(title, Ink::Gold, 2.0);
            p.text_in(
                x + ((pw - tw) / 2.0).round(),
                y + 10.0,
                title,
                Ink::Gold,
                2.0,
            );
            let col_w = (pw - 24.0) / 2.0;
            for (c, column) in [general, orders].iter().enumerate() {
                let cx = x + 12.0 + c as f32 * col_w;
                for (i, (key, what)) in column.iter().enumerate() {
                    let ly = y + 38.0 + i as f32 * line;
                    let key = if p.skinned() && matches!(key.as_str(), "." | ",") {
                        // A lone period or comma is a speck: its name.
                        if key == "." { "PERIOD" } else { "COMMA" }.to_string()
                    } else {
                        key.clone()
                    };
                    let key = p.fit(&key, key_w - 6.0);
                    let what = p.fit(what, col_w - key_w - 6.0);
                    p.text_in(cx, ly, &key, Ink::Gold, 1.0);
                    p.text(cx + key_w, ly, &what, false, 1.0);
                }
            }
            let foot = "F1 OR ? CLOSES THIS";
            let fw = p.measure(foot, 1.0);
            p.text(
                x + ((pw - fw) / 2.0).round(),
                y + ph - 16.0,
                foot,
                false,
                1.0,
            );
        }

        // The performance readout, a table in the top-left corner under
        // the resource bar: the frame, the tick, the tick's phases and the
        // budgets they are held to.
        if let Some(perf) = input.perf {
            let lines = perf.lines();
            let line = 11.0;
            let cols = [0.0, 118.0, 168.0, 212.0];
            let pw = 272.0;
            let ph = 30.0 + lines.len() as f32 * line + 6.0;
            let x = 8.0;
            let y = TOP_BAR + 8.0;
            if p.skinned() {
                p.boxed(x, y, pw, ph, skin::Style::Panel, true);
            } else {
                p.rect(x, y, pw, ph, BLACK, 0);
                p.rect(x + 2.0, y + 2.0, pw - 4.0, ph - 4.0, BROWN_DARK, 0);
                p.rect(x + 2.0, y + 2.0, pw - 4.0, 2.0, GOLD, 0);
            }
            p.text_in(x + 8.0, y + 8.0, "PERFORMANCE", Ink::Gold, 1.0);
            let hint = "F4 CLOSES";
            p.text(
                x + pw - 8.0 - p.measure(hint, 1.0),
                y + 8.0,
                hint,
                false,
                1.0,
            );
            for (i, cells) in lines.iter().enumerate() {
                let ly = y + 24.0 + i as f32 * line;
                let ink = if i == 0 { Ink::Gold } else { Ink::White };
                for (c, cell) in cells.iter().enumerate() {
                    let mut cx = x + 8.0 + cols[c];
                    if p.skinned() {
                        // Kept inside the frame (the old one ran past it).
                        cx = cx.min(x + pw - 8.0 - p.measure_ink(cell, ink, 1.0).ceil());
                    }
                    p.text_in(cx, ly, cell, ink, 1.0);
                }
            }
        }

        // The camera's view box over the minimap, with the skin.
        let mut over = Vec::new();
        if p.skinned() {
            let (mw, margin) = (256.0, 16.0);
            let rect = crate::minimap::MinimapRect::bottom_right((vw, vh), mw, margin);
            let map = (sim.map().width(), sim.map().height());
            let mut top = Painter::scaled(atlas, s);
            top.view_box(&crate::minimap::view_box(input.camera, map, rect));
            over = top.out;
        }
        // Everything above is in HUD pixels; the window wants device pixels.
        let mut sprites = p.out;
        if s != 1.0 {
            for sp in over.iter_mut() {
                sp.x *= s;
                sp.y *= s;
                sp.w *= s;
                sp.h *= s;
            }
            for sp in &mut sprites {
                sp.x *= s;
                sp.y *= s;
                sp.w *= s;
                sp.h *= s;
            }
            for b in &mut buttons {
                b.x *= s;
                b.y *= s;
                b.w *= s;
                b.h *= s;
            }
        }
        Hud {
            sprites,
            buttons,
            hint,
            over,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::SimConfig;

    /// The out-of-the-box settings, for the tests' HUD inputs.
    static DEFAULT_SETTINGS: std::sync::LazyLock<Settings> =
        std::sync::LazyLock::new(Settings::default);

    #[test]
    fn command_shortcuts_are_unique_and_do_not_use_camera_keys() {
        // These can coexist in mixed selections. Placement's Cancel uses
        // X in a separate panel, replacing all other buttons.
        let mut keys = std::collections::BTreeSet::from(['T', 'V', 'X', 'R', 'U']);
        for k in kinds::all()
            .iter()
            .filter(|k| k.buildable && build_hotkey(k.id) != ' ' && !in_defences(k.id))
        {
            let key = build_hotkey(k.id);
            assert!(
                !"WASD".contains(key),
                "{} conflicts with camera movement",
                k.name
            );
            assert!(keys.insert(key), "duplicate build shortcut: {key}");
        }
        assert!(
            keys.insert(DEFENCES_KEY),
            "the defences page has its own key"
        );
        for key in TECH_KEYS {
            assert!(
                !"WASD".contains(key),
                "research conflicts with camera movement"
            );
            assert!(keys.insert(key), "duplicate research shortcut: {key}");
        }
        // The defences page replaces the grid, so its keys need only be
        // distinct from each other and from the keys that stay.
        let mut page = std::collections::BTreeSet::from(['T', 'V', 'X', 'R', 'U']);
        for k in DEFENCES {
            let key = build_hotkey(k);
            assert!(!"WASD".contains(key));
            assert!(page.insert(key), "duplicate defences shortcut: {key}");
        }
        for k in kinds::all() {
            assert!(
                tech::at_building(k.id)
                    .filter(|t| t.advances_age().is_none())
                    .count()
                    <= TECH_KEYS.len()
            );
        }
    }

    /// What a finished technology opened (`docs/03` §6.3): an age its
    /// buildings, units and technologies, but not a unit still waiting on
    /// its upgrade nor anything of a later age; a technology the unit its
    /// line becomes and what needed it, once that one's age is here; the
    /// DEFENCES button for what it opened on that page.
    #[test]
    fn a_finished_technology_opens_its_age_its_line_and_what_needed_it() {
        let mut pl = sim::Player::new();
        pl.mark_researched(tech::AGE_TOOL);
        pl.age = sim::Age::Tool;
        assert!(opened_by(Action::Build(kinds::MARKET), tech::AGE_TOOL, &pl));
        assert!(opened_by(
            Action::Train(kinds::SPEARMAN),
            tech::AGE_TOOL,
            &pl
        ));
        assert!(opened_by(
            Action::Research(tech::AGE_BRONZE),
            tech::AGE_TOOL,
            &pl
        ));
        assert!(opened_by(
            Action::Research(tech::WOODWORKING),
            tech::AGE_TOOL,
            &pl
        ));
        assert!(
            opened_by(Action::Defences, tech::AGE_TOOL, &pl),
            "the tower"
        );
        assert!(!opened_by(Action::Build(kinds::HOUSE), tech::AGE_TOOL, &pl));
        assert!(!opened_by(
            Action::Train(kinds::AXEMAN),
            tech::AGE_TOOL,
            &pl
        ));
        assert!(!opened_by(
            Action::Research(tech::CARRYING_BASKETS),
            tech::AGE_TOOL,
            &pl
        ));
        assert!(!opened_by(Action::Stop, tech::AGE_TOOL, &pl));

        pl.mark_researched(tech::AXE);
        assert!(opened_by(Action::Train(kinds::AXEMAN), tech::AXE, &pl));
        assert!(!opened_by(Action::Train(kinds::SPEARMAN), tech::AXE, &pl));
        // Woodworking in the Tool Age opens nothing yet; the Bronze Age
        // then opens what needed it.
        pl.mark_researched(tech::WOODWORKING);
        assert!(!opened_by(
            Action::Research(tech::CARRYING_BASKETS),
            tech::WOODWORKING,
            &pl
        ));
        pl.mark_researched(tech::AGE_BRONZE);
        pl.age = sim::Age::Bronze;
        assert!(opened_by(
            Action::Research(tech::CARRYING_BASKETS),
            tech::AGE_BRONZE,
            &pl
        ));
        assert!(opened_by(Action::Build(kinds::GATE), tech::AGE_BRONZE, &pl));
        assert!(
            opened_by(Action::Defences, tech::AGE_BRONZE, &pl),
            "the stone wall"
        );
        assert!(!opened_by(
            Action::Build(kinds::MARKET),
            tech::AGE_BRONZE,
            &pl
        ));
    }

    /// Every unit tooltip carries cost, time, what it does per hit, what it
    /// counters and what counters it; every roster's keys are distinct.
    ///
    /// REQ: UX-TIP-01
    #[test]
    fn unit_tooltips_follow_the_standard_and_roster_keys_are_distinct() {
        let spear = unit_tooltip(
            kinds::SPEARMAN,
            &kinds::info(kinds::SPEARMAN).cost,
            kinds::info(kinds::SPEARMAN).max_health,
        );
        assert!(
            spear.starts_with("SPEARMAN: 40 FOOD 20 WOOD, 26S. 45 HP, 4 MELEE"),
            "{spear}"
        );
        assert!(spear.contains("BONUS 12 VS CAVALRY"), "{spear}");
        assert!(spear.contains("WEAK TO SLINGERS"), "{spear}");
        let bow = unit_tooltip(
            kinds::BOWMAN,
            &kinds::info(kinds::BOWMAN).cost,
            kinds::info(kinds::BOWMAN).max_health,
        );
        assert!(bow.contains("5 PIERCE RANGE 5"), "{bow}");
        assert!(
            !bow.contains("WEAK TO"),
            "nothing counters archers yet: {bow}"
        );
        let cav = unit_tooltip(
            kinds::LIGHT_CAVALRY,
            &kinds::info(kinds::LIGHT_CAVALRY).cost,
            kinds::info(kinds::LIGHT_CAVALRY).max_health,
        );
        assert!(cav.contains("WEAK TO SPEARMEN"), "{cav}");
        let vill = unit_tooltip(
            kinds::VILLAGER,
            &kinds::info(kinds::VILLAGER).cost,
            kinds::info(kinds::VILLAGER).max_health,
        );
        assert!(vill.contains("25 HP, 3 MELEE"), "{vill}");
        for b in kinds::all().iter().filter(|k| k.trains) {
            let keys: Vec<char> = kinds::trained_at(b.id)
                .filter(|u| tech::upgrade_of(u.id).is_none())
                .map(|u| train_hotkey(u.id))
                .collect();
            let mut unique = keys.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(keys.len(), unique.len(), "{}: {keys:?}", b.name);
            for u in kinds::trained_at(b.id) {
                assert_ne!(train_hotkey(u.id), 'N', "{}: has a key", u.name);
                assert!(!"WASD".contains(train_hotkey(u.id)), "{}: off WASD", u.name);
            }
        }
    }

    /// Every unit, building and technology button carries its tooltip:
    /// the name and key, the cost and time, and for a unit what it
    /// counters and what counters it; hovering draws the box, with the
    /// reason last on a greyed button. A hint draws its line and the bar
    /// flashes what a refused click was short of.
    ///
    /// REQ: UX-TIP-01
    #[test]
    fn every_button_has_its_tooltip_and_hints_and_flashes_draw() {
        let mut sim = Simulation::new(5, SimConfig::default());
        let atlas = Atlas::placeholder();
        let camera = Camera::new(sim.map().width(), sim.map().height(), (1280.0, 720.0));
        let villager = first_owned(&sim, kinds::VILLAGER);
        let tc = first_owned(&sim, kinds::TOWN_CENTER);
        // A barracks of ours, complete, for the roster.
        sim.issue(sim::Command {
            player: 0,
            kind: sim::CommandKind::Spawn {
                kind: kinds::BARRACKS,
                pos: sim::nav::centre((20, 20)),
            },
        });
        for _ in 0..3 {
            sim.step();
        }
        let barracks = first_owned(&sim, kinds::BARRACKS);
        let base = HudInput {
            sim: &sim,
            player: 0,
            camera: &camera,
            selected: &[],
            build_mode: None,
            fps: 60.0,
            paused: false,
            speed: 1.0,
            status: "T0",
            hover: None,
            banner: None,
            ui_scale: 1.0,
            help: false,
            targeting: false,
            defences: false,
            settings: &DEFAULT_SETTINGS,
            notices: &[],
            hint: None,
            narration: None,
            flash: [false; 4],
            perf: None,
            fresh: &[],
        };
        let has = |lines: &[String], what: &str| lines.iter().any(|l| l.contains(what));
        let b = Hud::build(
            &atlas,
            &HudInput {
                selected: &[barracks],
                ..base
            },
        );
        let club = b
            .buttons
            .iter()
            .find(|b| b.action == Action::Train(kinds::CLUBMAN))
            .expect("the clubman");
        assert!(has(&club.tip, "CLUBMAN ("), "{:?}", club.tip);
        assert!(
            has(&club.tip, "COST ") && has(&club.tip, "TIME "),
            "{:?}",
            club.tip
        );
        assert!(
            has(&club.tip, "COUNTERS:") && has(&club.tip, "COUNTERED BY:"),
            "{:?}",
            club.tip
        );
        assert!(
            has(&club.tip, &format!("({})", club.hotkey)),
            "the key: {:?}",
            club.tip
        );
        for t in b
            .buttons
            .iter()
            .filter(|b| matches!(b.action, Action::Train(_)))
        {
            assert!(t.tip.len() >= 5, "{}: {:?}", t.label, t.tip);
        }
        // Hovering draws the box.
        let plain = b.sprites.len();
        let hovered = Hud::build(
            &atlas,
            &HudInput {
                selected: &[barracks],
                hover: Some((club.x + 2.0, club.y + 2.0)),
                ..base
            },
        );
        assert!(hovered.sprites.len() > plain + 20, "the tooltip's lines");
        // Buildings and technologies too, with the reason last when greyed.
        let v = Hud::build(
            &atlas,
            &HudInput {
                selected: &[villager],
                ..base
            },
        );
        let house = v
            .buttons
            .iter()
            .find(|b| b.action == Action::Build(kinds::HOUSE))
            .unwrap();
        assert!(
            has(&house.tip, "HOUSE (H)") && has(&house.tip, "HOUSES "),
            "{:?}",
            house.tip
        );
        assert!(has(&house.tip, "COST ") && has(&house.tip, "TIME "));
        let greyed = v
            .buttons
            .iter()
            .find(|b| !b.enabled && !b.tip.is_empty())
            .expect("greyed");
        assert!(!greyed.reason.is_empty());
        let t = Hud::build(
            &atlas,
            &HudInput {
                selected: &[tc],
                ..base
            },
        );
        let age = t
            .buttons
            .iter()
            .find(|b| matches!(b.action, Action::Research(_)))
            .expect("the age");
        assert!(
            has(&age.tip, "COST ") && has(&age.tip, "TIME ") && has(&age.tip, "REACHES THE"),
            "{:?}",
            age.tip
        );
        // What a click is short of: the stockpile is 200 food and wood, so
        // the 400-food age is short of food and nothing else.
        assert_eq!(age.lacks, [true, false, false, false], "{:?}", age.lacks);
        assert_eq!(house.lacks, [false; 4]);
        // The hint and the flash draw.
        let hinted = Hud::build(
            &atlas,
            &HudInput {
                hint: Some("VILLAGERS ARE IDLE: PRESS . TO FIND THEM"),
                narration: None,
                ..base
            },
        );
        assert_eq!(
            hinted.hint.as_deref(),
            Some("VILLAGERS ARE IDLE: PRESS . TO FIND THEM")
        );
        let none = Hud::build(&atlas, &base);
        assert!(hinted.sprites.len() > none.sprites.len() + 20);
        assert_eq!(none.hint, None);
        let flashed = Hud::build(
            &atlas,
            &HudInput {
                flash: [true, true, false, false],
                perf: None,
                ..base
            },
        );
        assert!(
            flashed.sprites.len() > none.sprites.len(),
            "two boxes behind the bar"
        );
    }

    fn first_owned(sim: &Simulation, kind: KindId) -> u32 {
        sim.world()
            .slots()
            .find(|s| sim.world().kind[s.index()] == kind && sim.world().owner[s.index()] == 0)
            .unwrap()
            .index() as u32
    }

    /// A skinned atlas of fixture buildings in the Greek and Egyptian
    /// architectures, each with an early look.
    fn look_atlas(test: &str) -> Atlas {
        use crate::sheets::fixture;
        let sheets: Vec<_> = ["town_center", "house"]
            .iter()
            .flat_map(|k| {
                ["", "_early", "_egyptian", "_egyptian_early"]
                    .map(|a| fixture::building(test, &format!("{k}{a}")))
            })
            .collect();
        Atlas::with_sheets_skinned(&sheets, crate::sprites::ATLAS_PAGE_HEIGHT, true)
    }

    /// The HUD for player 0 with `selected` chosen, at a UI scale of 1.
    fn hud_of(atlas: &Atlas, sim: &Simulation, selected: &[u32]) -> Hud {
        let camera = Camera::new(sim.map().width(), sim.map().height(), (1280.0, 720.0));
        hud_seen_by(atlas, sim, selected, &camera)
    }

    /// [`hud_of`] seen by `camera`.
    fn hud_seen_by(atlas: &Atlas, sim: &Simulation, selected: &[u32], camera: &Camera) -> Hud {
        Hud::build(
            atlas,
            &HudInput {
                sim,
                player: 0,
                camera,
                selected,
                build_mode: None,
                fps: 60.0,
                paused: false,
                speed: 1.0,
                status: "T0",
                hover: None,
                banner: None,
                ui_scale: 1.0,
                help: false,
                targeting: false,
                defences: false,
                settings: &DEFAULT_SETTINGS,
                notices: &[],
                hint: None,
                narration: None,
                flash: [false; 4],
                perf: None,
                fresh: &[],
            },
        )
    }

    /// Whether `hud` draws the skin's picture `pic` of `kind` in `look`.
    fn shows(hud: &Hud, atlas: &Atlas, kind: KindId, look: skin::Look, pic: u8) -> bool {
        let f = atlas
            .frame_exact(skin::PORTRAIT_ID + kind, look.facing(0), look.index(pic))
            .copied()
            .expect("the look has the picture");
        hud.sprites
            .iter()
            .any(|s| s.page == f.page && s.u == f.x && s.v == f.y)
    }

    /// An Egyptian (player 0) and a Greek (player 1) with fixtures'
    /// looks: the Egyptians' early set is slot 9 (architecture 1, early),
    /// the Greeks' slot 4, and their late sets 5 and 0.
    fn egyptian_vs_greek(map: sim::MapSpec) -> Simulation {
        Simulation::new(
            5,
            SimConfig {
                map,
                civs: vec![sim::Civ::Egyptians, sim::Civ::Greeks],
                starting_stockpile: [5000; 4],
                wander: false,
                ..SimConfig::default()
            },
        )
    }

    /// Whether any of the command buttons' pictures (the big or the small)
    /// is the skin's picture of `kind` in `look`.
    fn button_shows(hud: &Hud, atlas: &Atlas, kind: KindId, look: skin::Look) -> bool {
        [skin::BIG, skin::SMALL_CROP]
            .into_iter()
            .any(|pic| shows(hud, atlas, kind, look, pic))
    }

    /// The HUD's pictures wear the look the world draws
    /// (`docs/look/ui.md`, "Pictures"): the portrait the look of its
    /// owner's architecture and age, the buttons the local player's, the
    /// enemy's building the enemy's; and they change with the age.
    #[test]
    fn the_huds_pictures_wear_the_look_the_world_draws() {
        let atlas = look_atlas("hud-look-pictures");
        let mut sim = egyptian_vs_greek(sim::MapSpec::default());
        let look = |kind, age, arch| atlas.hud_look(kind, age, arch, skin::STATE_STANDING);
        let slot = |l: skin::Look| l.slot;
        // The slots as the fixtures lay them out.
        assert_eq!(slot(look(kinds::HOUSE, 0, 1)), 9, "Egyptian, early");
        assert_eq!(slot(look(kinds::HOUSE, 2, 1)), 5, "Egyptian, late");
        assert_eq!(slot(look(kinds::HOUSE, 0, 0)), 4, "Greek, early");
        assert_eq!(slot(look(kinds::HOUSE, 3, 0)), 0, "Greek, late");

        let tc = first_owned(&sim, kinds::TOWN_CENTER);
        let villager = first_owned(&sim, kinds::VILLAGER);
        let enemy_tc = sim
            .world()
            .slots()
            .find(|s| {
                sim.world().kind[s.index()] == kinds::TOWN_CENTER
                    && sim.world().owner[s.index()] == 1
            })
            .unwrap()
            .index() as u32;
        let egyptian_early = look(kinds::TOWN_CENTER, 0, 1);
        let greek_early = look(kinds::TOWN_CENTER, 0, 0);
        let mine = hud_of(&atlas, &sim, &[tc]);
        assert!(shows(
            &mine,
            &atlas,
            kinds::TOWN_CENTER,
            egyptian_early,
            skin::PANEL
        ));
        assert!(!shows(
            &mine,
            &atlas,
            kinds::TOWN_CENTER,
            skin::Look::default(),
            skin::PANEL
        ));
        // Their building, theirs: the Greeks' early look, not the local
        // player's.
        let theirs = hud_of(&atlas, &sim, &[enemy_tc]);
        assert!(shows(
            &theirs,
            &atlas,
            kinds::TOWN_CENTER,
            greek_early,
            skin::PANEL
        ));
        assert!(!shows(
            &theirs,
            &atlas,
            kinds::TOWN_CENTER,
            egyptian_early,
            skin::PANEL
        ));
        // The build menu: the local player's early house.
        let menu = hud_of(&atlas, &sim, &[villager]);
        assert!(button_shows(
            &menu,
            &atlas,
            kinds::HOUSE,
            look(kinds::HOUSE, 0, 1)
        ));
        assert!(!button_shows(
            &menu,
            &atlas,
            kinds::HOUSE,
            look(kinds::HOUSE, 3, 0)
        ));
        // A group of buildings: a chip each, in their owners' looks.
        let group = hud_of(&atlas, &sim, &[tc, enemy_tc]);
        assert!(shows(
            &group,
            &atlas,
            kinds::TOWN_CENTER,
            egyptian_early,
            skin::SMALL_CROP
        ));
        assert!(shows(
            &group,
            &atlas,
            kinds::TOWN_CENTER,
            greek_early,
            skin::SMALL_CROP
        ));

        // The Bronze Age: two Stone Age buildings for the Tool Age, two of
        // the Tool Age for the Bronze.
        let (sx, sy) = sim.starts()[0];
        let tc_id = sim
            .world()
            .id_at(sim.world().slots().nth(tc as usize).unwrap());
        let mut dx = 6;
        for (builds, tech) in [
            ([kinds::BARRACKS, kinds::STOREHOUSE], sim::tech::AGE_TOOL),
            ([kinds::ARCHERY_RANGE, kinds::STABLE], sim::tech::AGE_BRONZE),
        ] {
            for kind in builds {
                let fp = kinds::info(kind).footprint as i32;
                sim.issue(sim::Command {
                    player: 0,
                    kind: sim::CommandKind::Spawn {
                        kind,
                        pos: sim::nav::building_centre(sx + dx, sy, fp),
                    },
                });
                dx += 5;
            }
            sim.step();
            sim.issue(sim::Command {
                player: 0,
                kind: sim::CommandKind::Research {
                    building: tc_id,
                    tech,
                },
            });
            for _ in 0..sim::tech::info(tech).unwrap().ticks() + 5 {
                sim.step();
            }
        }
        assert_eq!(sim.player(0).unwrap().age, sim::Age::Bronze);
        let late = hud_of(&atlas, &sim, &[tc]);
        assert!(shows(
            &late,
            &atlas,
            kinds::TOWN_CENTER,
            atlas.hud_look(kinds::TOWN_CENTER, 2, 1, skin::STATE_STANDING),
            skin::PANEL
        ));
        let late_menu = hud_of(&atlas, &sim, &[villager]);
        let late_house = atlas.hud_look(kinds::HOUSE, 2, 1, skin::STATE_STANDING);
        assert_eq!(late_house.slot, 5);
        assert!(button_shows(&late_menu, &atlas, kinds::HOUSE, late_house));
        assert!(!button_shows(
            &late_menu,
            &atlas,
            kinds::HOUSE,
            look(kinds::HOUSE, 0, 1)
        ));
    }

    /// The HUD for player 0 at a UI scale of `scale`.
    fn hud_scaled(atlas: &Atlas, sim: &Simulation, selected: &[u32], scale: f32) -> Hud {
        let camera = Camera::new(sim.map().width(), sim.map().height(), (2560.0, 1440.0));
        Hud::build(
            atlas,
            &HudInput {
                sim,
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
                settings: &DEFAULT_SETTINGS,
                notices: &[],
                hint: None,
                narration: None,
                flash: [false; 4],
                perf: None,
                fresh: &[],
            },
        )
    }

    /// Whether `hud` draws the picture `pic` of `kind` in `look` baked at
    /// icon bucket `bucket`.
    fn shows_at(
        hud: &Hud,
        atlas: &Atlas,
        kind: KindId,
        look: skin::Look,
        pic: u8,
        bucket: u8,
    ) -> bool {
        let f = atlas
            .frame_exact(
                skin::PORTRAIT_ID + kind,
                look.facing(bucket),
                look.index(pic),
            )
            .copied()
            .expect("the look has the picture at that size");
        hud.sprites
            .iter()
            .any(|s| s.page == f.page && s.u == f.x && s.v == f.y)
    }

    /// An atlas of the fixtures' looks and a villager with its pictures
    /// baked for the Egyptian player at a device scale of 1.25 alone.
    fn baked_for_the_default_scale(test: &str) -> Atlas {
        use crate::sheets::fixture;
        let mut sheets: Vec<_> = ["town_center", "house"]
            .iter()
            .flat_map(|k| {
                ["", "_early", "_egyptian", "_egyptian_early"]
                    .map(|a| fixture::building(test, &format!("{k}{a}")))
            })
            .collect();
        sheets.push(fixture::building(test, "villager"));
        let buttons = crate::sprites::Architectures::of_sides(&[Some(sim::Civ::Egyptians)]);
        Atlas::with_sheets_spec(
            &sheets,
            crate::sprites::ATLAS_PAGE_HEIGHT,
            Some(crate::sprites::SkinSpec::at_scale(1.25, buttons)),
        )
    }

    /// Baked for the one scale the window draws at, the atlas has every
    /// picture the HUD draws for the selections and the ages of a match
    /// between the two architectures, and none is drawn at another size
    /// (`docs/look/ui.md`, "Pictures: size"); at another scale the baked
    /// size stands in, and is counted until the atlas is baked again.
    #[test]
    fn the_hud_finds_its_pictures_at_the_scale_in_use() {
        let atlas = baked_for_the_default_scale("hud-pictures-scale");
        let mut sim = egyptian_vs_greek(sim::MapSpec::default());
        let tc = first_owned(&sim, kinds::TOWN_CENTER);
        let villager = first_owned(&sim, kinds::VILLAGER);
        let enemy_tc = sim
            .world()
            .slots()
            .find(|s| {
                sim.world().kind[s.index()] == kinds::TOWN_CENTER
                    && sim.world().owner[s.index()] == 1
            })
            .unwrap()
            .index() as u32;
        let look = |kind, age, arch| atlas.hud_look(kind, age, arch, skin::STATE_STANDING);
        let selections: [&[u32]; 5] = [
            &[],
            &[tc],
            &[enemy_tc],
            &[villager],
            &[tc, enemy_tc, villager],
        ];
        let check = |sim: &Simulation, age: u8| {
            for selected in selections {
                hud_scaled(&atlas, sim, selected, 1.25);
            }
            // Drawn: the portrait of each owner's look, the buttons of the
            // local player's, the chips.
            let mine = hud_scaled(&atlas, sim, &[tc], 1.25);
            let tc_look = look(kinds::TOWN_CENTER, age, 1);
            assert!(shows_at(
                &mine,
                &atlas,
                kinds::TOWN_CENTER,
                tc_look,
                skin::PANEL,
                1
            ));
            let theirs = hud_scaled(&atlas, sim, &[enemy_tc], 1.25);
            // The enemy has not aged.
            let enemy_look = look(kinds::TOWN_CENTER, 0, 0);
            assert_ne!(tc_look, enemy_look);
            assert!(shows_at(
                &theirs,
                &atlas,
                kinds::TOWN_CENTER,
                enemy_look,
                skin::PANEL,
                1
            ));
            let menu = hud_scaled(&atlas, sim, &[villager], 1.25);
            let house = look(kinds::HOUSE, age, 1);
            assert!(
                [skin::BIG, skin::SMALL_CROP]
                    .into_iter()
                    .any(|pic| shows_at(&menu, &atlas, kinds::HOUSE, house, pic, 1)),
                "age {age}: the house's button"
            );
            let group = hud_scaled(&atlas, sim, &[tc, enemy_tc, villager], 1.25);
            for (l, owner) in [(tc_look, "mine"), (enemy_look, "theirs")] {
                assert!(
                    shows_at(&group, &atlas, kinds::TOWN_CENTER, l, skin::SMALL_CROP, 1),
                    "age {age}: {owner}"
                );
            }
        };
        check(&sim, 0);
        // Into the Bronze Age.
        let (sx, sy) = sim.starts()[0];
        let tc_id = sim
            .world()
            .id_at(sim.world().slots().nth(tc as usize).unwrap());
        let mut dx = 6;
        for (builds, tech) in [
            ([kinds::BARRACKS, kinds::STOREHOUSE], sim::tech::AGE_TOOL),
            ([kinds::ARCHERY_RANGE, kinds::STABLE], sim::tech::AGE_BRONZE),
        ] {
            for kind in builds {
                let fp = kinds::info(kind).footprint as i32;
                sim.issue(sim::Command {
                    player: 0,
                    kind: sim::CommandKind::Spawn {
                        kind,
                        pos: sim::nav::building_centre(sx + dx, sy, fp),
                    },
                });
                dx += 5;
            }
            sim.step();
            sim.issue(sim::Command {
                player: 0,
                kind: sim::CommandKind::Research {
                    building: tc_id,
                    tech,
                },
            });
            for _ in 0..sim::tech::info(tech).unwrap().ticks() + 5 {
                sim.step();
            }
        }
        assert_eq!(sim.player(0).unwrap().age, sim::Age::Bronze);
        check(&sim, 2);
        assert_eq!(atlas.picture_misses(), 0, "every size asked for was baked");

        // At a larger UI scale: the pictures still show, at the baked size,
        // and it is counted.
        let big = hud_scaled(&atlas, &sim, &[tc], 2.0);
        assert!(shows_at(
            &big,
            &atlas,
            kinds::TOWN_CENTER,
            look(kinds::TOWN_CENTER, 2, 1),
            skin::PANEL,
            1
        ));
        assert!(atlas.picture_misses() > 0);
    }

    /// With the skin the minimap wears the camera's view box, drawn over
    /// it (`Hud::over`): inside the diamond, smaller zoomed in, following
    /// the camera; the old UI has none.
    #[test]
    fn the_skins_minimap_wears_the_cameras_view_box() {
        let atlas = look_atlas("hud-view-box");
        let sim = Simulation::new(5, SimConfig::default());
        let (mw, mh) = (sim.map().width(), sim.map().height());
        let extent = |hud: &Hud| {
            hud.over
                .iter()
                .fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |e, s| {
                    (
                        e.0.min(s.x),
                        e.1.min(s.y),
                        e.2.max(s.x + s.w),
                        e.3.max(s.y + s.h),
                    )
                })
        };
        let mut cam = Camera::new(mw, mh, (1280.0, 720.0));
        cam.set_zoom_index(1);
        let wide = extent(&hud_seen_by(&atlas, &sim, &[], &cam));
        cam.set_zoom_index(4);
        let hud = hud_seen_by(&atlas, &sim, &[], &cam);
        let close = extent(&hud);
        // The diamond: 256 wide, 128 tall, 16 from the corner.
        let (cx, cy) = (1280.0 - 16.0 - 128.0, 720.0 - 16.0 - 64.0);
        for e in [wide, close] {
            assert!(e.0 >= cx - 128.0 - 1.0 && e.2 <= cx + 128.0 + 1.0, "{e:?}");
            assert!(e.1 >= cy - 64.0 - 1.0 && e.3 <= cy + 64.0 + 1.0, "{e:?}");
        }
        assert!(
            close.2 - close.0 < (wide.2 - wide.0) * 0.6,
            "{close:?} in {wide:?}"
        );
        // It follows the camera.
        cam.look_at_tile(20.0, 20.0);
        let moved = extent(&hud_seen_by(&atlas, &sim, &[], &cam));
        assert!(moved.1 < close.1 - 20.0, "{moved:?} from {close:?}");
        // The old UI draws none, and everything else is as it was.
        let plain = hud_seen_by(&Atlas::placeholder(), &sim, &[], &cam);
        assert!(plain.over.is_empty());
        assert!(!hud.over.is_empty());
    }

    /// A construction site's portrait is its current stage's frame, not
    /// the finished building (`docs/look/ui.md`, "Pictures").
    #[test]
    fn a_sites_portrait_is_its_stage() {
        let atlas = look_atlas("hud-look-site");
        let mut sim = egyptian_vs_greek(sim::MapSpec {
            kind: sim::MapKind::Flat,
            size: 48,
            players: 2,
        });
        for k in 0..4 {
            sim.issue(sim::Command {
                player: 0,
                kind: sim::CommandKind::Spawn {
                    kind: kinds::VILLAGER,
                    pos: sim::nav::centre((10 + k, 10)),
                },
            });
        }
        for _ in 0..3 {
            sim.step();
        }
        let w = sim.world();
        let builders: Vec<_> = w
            .slots()
            .filter(|s| w.kind[s.index()] == kinds::VILLAGER && w.owner[s.index()] == 0)
            .map(|s| w.id_at(s))
            .collect();
        sim.issue(sim::Command {
            player: 0,
            kind: sim::CommandKind::Build {
                kind: kinds::HOUSE,
                x: 12,
                y: 13,
                ids: builders,
            },
        });
        let total = kinds::info(kinds::HOUSE).build_work().max(1);
        let mut seen = [false; 3];
        for _ in 0..3000 {
            sim.step();
            let w = sim.world();
            let Some(site) = w
                .slots()
                .find(|s| w.kind[s.index()] == kinds::HOUSE && w.construction[s.index()].is_some())
            else {
                if seen.iter().any(|&b| b) {
                    break;
                }
                continue;
            };
            let i = site.index();
            let stage = crate::scene::site_stage(w.construction[i].unwrap(), total);
            let hud = hud_of(&atlas, &sim, &[i as u32]);
            let look = atlas.hud_look(kinds::HOUSE, 0, 1, skin::STATE_STAGE + stage);
            assert_eq!(
                look.state,
                skin::STATE_STAGE + stage,
                "the stage has a picture"
            );
            assert_eq!(look.slot, 9);
            assert!(
                shows(&hud, &atlas, kinds::HOUSE, look, skin::PANEL),
                "stage {stage}"
            );
            let standing = atlas.hud_look(kinds::HOUSE, 0, 1, skin::STATE_STANDING);
            assert!(!shows(&hud, &atlas, kinds::HOUSE, standing, skin::PANEL));
            seen[stage as usize] = true;
        }
        assert!(seen[0] && seen[2], "stages seen: {seen:?}");
    }

    /// With the skin, the selection panel shows what is selected
    /// (`docs/look/ui.md`): one thing's own picture in a framed inset at
    /// the right of the panel's left part, under its health bar, and a chip
    /// per kind, with the count, for a group; nothing that is clicked
    /// moves, and without the skin nothing of it is drawn.
    #[test]
    fn the_skin_pictures_the_selection() {
        use crate::sheets::{fixture, Sheet};
        let dir = fixture::scratch("hud-portrait");
        let sheets: Vec<Sheet> = ["town_center", "villager"]
            .iter()
            .map(|n| Sheet::load(&fixture::write_set(&dir, n)).unwrap())
            .collect();
        let skinned = Atlas::with_sheets_skinned(&sheets, crate::sprites::ATLAS_PAGE_HEIGHT, true);
        let plain = Atlas::with_sheets(&sheets);
        let sim = Simulation::new(5, SimConfig::default());
        let camera = Camera::new(sim.map().width(), sim.map().height(), (1280.0, 720.0));
        let tc = first_owned(&sim, kinds::TOWN_CENTER);
        let villagers: Vec<u32> = sim
            .world()
            .slots()
            .filter(|s| {
                sim.world().kind[s.index()] == kinds::VILLAGER && sim.world().owner[s.index()] == 0
            })
            .map(|s| s.index() as u32)
            .take(2)
            .collect();
        let input = |selected: &[u32]| -> Vec<(Hud, Hud)> {
            [&skinned, &plain]
                .map(|a| {
                    Hud::build(
                        a,
                        &HudInput {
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
                            ui_scale: 1.0,
                            help: false,
                            targeting: false,
                            defences: false,
                            settings: &DEFAULT_SETTINGS,
                            notices: &[],
                            hint: None,
                            narration: None,
                            flash: [false; 4],
                            perf: None,
                            fresh: &[],
                        },
                    )
                })
                .into_iter()
                .collect::<Vec<_>>()
                .chunks(2)
                .map(|p| (p[0].clone(), p[1].clone()))
                .collect()
        };
        let drawn = |hud: &Hud, atlas: &Atlas, kind: KindId, index: u8| {
            let f = atlas
                .frame_exact(skin::PORTRAIT_ID + kind, 0, index)
                .copied();
            f.and_then(|f| {
                hud.sprites
                    .iter()
                    .find(|s| s.page == f.page && s.u == f.x && s.v == f.y)
                    .copied()
            })
        };
        let py = 720.0 - BOTTOM_PANEL;
        let (one, one_plain) = input(&[tc]).remove(0);
        let pic = drawn(&one, &skinned, kinds::TOWN_CENTER, skin::PANEL).expect("a portrait");
        assert!(
            pic.x > 150.0 && pic.x + pic.w < 260.0,
            "at the right: {pic:?}"
        );
        assert!(
            pic.y > py + 40.0 && pic.y + pic.h < 720.0,
            "under the bar: {pic:?}"
        );
        assert!(drawn(&one_plain, &plain, kinds::TOWN_CENTER, skin::PANEL).is_none());
        assert_eq!(one.buttons, one_plain.buttons, "nothing clicked moves");
        let (group, group_plain) = input(&villagers).remove(0);
        let chip = drawn(&group, &skinned, kinds::VILLAGER, skin::SMALL_CROP).expect("a chip");
        assert!(chip.x < 260.0 && chip.y > py + 60.0, "{chip:?}");
        assert_eq!(group.buttons, group_plain.buttons);
        assert!(
            group.sprites.len() > group_plain.sprites.len(),
            "the chip and its count"
        );
    }

    /// The command grid gains its buttons as the age arrives, the queue strip
    /// shows what is in production, and the age banner goes up.
    ///
    /// REQ: GD-AGE-02
    /// REQ: UX-CMD-06
    #[test]
    fn hud_draws_resources_and_context_buttons() {
        let sim = Simulation::new(5, SimConfig::default());
        let atlas = Atlas::placeholder();
        let camera = Camera::new(sim.map().width(), sim.map().height(), (1280.0, 720.0));
        let villager = first_owned(&sim, kinds::VILLAGER);
        let tc = first_owned(&sim, kinds::TOWN_CENTER);
        let base = HudInput {
            sim: &sim,
            player: 0,
            camera: &camera,
            selected: &[],
            build_mode: None,
            fps: 60.0,
            paused: false,
            speed: 1.0,
            status: "T0",
            hover: None,
            banner: None,
            ui_scale: 1.0,
            help: false,
            targeting: false,
            defences: false,
            settings: &DEFAULT_SETTINGS,
            notices: &[],
            hint: None,
            narration: None,
            flash: [false; 4],
            perf: None,
            fresh: &[],
        };
        let none = Hud::build(&atlas, &base);
        assert!(none.buttons.is_empty());
        assert!(none.sprites.iter().all(|s| s.screen));
        assert!(none.sprites.len() > 40, "resource bar text");

        // A villager offers Stop, the Stone Age buildings, and the Tool Age
        // ones greyed with the reason.
        let v = Hud::build(
            &atlas,
            &HudInput {
                selected: &[villager],
                ..base
            },
        );
        let find =
            |hud: &Hud, action: Action| hud.buttons.iter().find(|b| b.action == action).cloned();
        assert_eq!(v.buttons[0].action, Action::Stop);
        let house = find(&v, Action::Build(kinds::HOUSE)).expect("house");
        assert!(house.enabled);
        assert_eq!(
            (house.label.as_str(), house.cost.as_str()),
            ("HOUSE", "30W")
        );
        let tc_button = find(&v, Action::Build(kinds::TOWN_CENTER)).expect("offered");
        assert!(!tc_button.enabled, "a second one needs a Government Centre");
        assert_eq!(tc_button.reason, "NEEDS A GOVERNMENT CENTRE");
        assert_eq!(tc_button.hotkey, ' ', "no letter is left for it");
        assert!(house.contains(house.x + 1.0, house.y + 1.0));
        assert!(find(&v, Action::Build(kinds::STOREHOUSE)).unwrap().enabled);
        let market = find(&v, Action::Build(kinds::MARKET)).expect("market is listed");
        assert!(!market.enabled);
        assert_eq!(market.reason, "NEEDS THE TOOL AGE");
        assert!(
            find(&v, Action::Build(kinds::SIEGE_WORKSHOP)).is_none(),
            "two ages ahead is not shown"
        );
        assert!(v.buttons.len() <= GRID_COLS * GRID_ROWS);

        // The Town Center trains, advances, and toggles reseeding.
        let t = Hud::build(
            &atlas,
            &HudInput {
                selected: &[tc],
                ..base
            },
        );
        assert!(find(&t, Action::Train(kinds::VILLAGER)).unwrap().enabled);
        assert!(find(&t, Action::Stop).is_none());
        let age = find(&t, Action::Research(tech::AGE_TOOL)).expect("age-up button");
        assert!(!age.enabled);
        assert_eq!(age.label, "TOOL AGE");
        assert!(age.reason.contains("BUILDINGS"), "{}", age.reason);
        assert_eq!(find(&t, Action::ToggleReseed).unwrap().label, "RESEED ON");
        assert!(
            find(&t, Action::ToggleFarmReseed).is_none(),
            "the Town Center holds the side's switch, not a farm's"
        );
        assert!(
            !t.buttons
                .iter()
                .any(|b| matches!(b.action, Action::CancelTrain(_))),
            "nothing queued yet"
        );

        // Hovering a button puts its reason on the line under the grid.
        let hovered = Hud::build(
            &atlas,
            &HudInput {
                selected: &[tc],
                hover: Some((age.x + 2.0, age.y + 2.0)),
                ..base
            },
        );
        assert!(hovered.sprites.len() > t.sprites.len() - 40);

        let b = Hud::build(
            &atlas,
            &HudInput {
                selected: &[villager],
                build_mode: Some(kinds::HOUSE),
                ..base
            },
        );
        assert_eq!(b.buttons.len(), 1);
        assert_eq!(b.buttons[0].action, Action::Cancel);

        let banner = Hud::build(
            &atlas,
            &HudInput {
                banner: Some(Banner::AgeUp(sim::Age::Tool)),
                ..base
            },
        );
        assert!(banner.sprites.len() > none.sprites.len() + 8);
        let alarm = Hud::build(
            &atlas,
            &HudInput {
                banner: Some(Banner::UnderAttack),
                ..base
            },
        );
        let subtitle_y = TOP_BAR + 28.0 + 46.0;
        assert!(banner.sprites[none.sprites.len()..]
            .iter()
            .any(|s| s.y >= subtitle_y));
        for outcome in [Banner::Victory, Banner::Defeat] {
            let decided = Hud::build(
                &atlas,
                &HudInput {
                    banner: Some(outcome),
                    ..base
                },
            );
            assert!(
                decided.sprites[none.sprites.len()..]
                    .iter()
                    .any(|s| s.y >= subtitle_y),
                "{outcome:?} has a subtitle"
            );
        }
        assert!(
            alarm.sprites[none.sprites.len()..]
                .iter()
                .all(|s| s.y < subtitle_y),
            "an attack warning must not announce age-up unlocks"
        );
    }

    /// On a 2× display the same window is twice the device pixels; the HUD
    /// must come out at the same layout, twice the size, not at half size.
    #[test]
    fn the_hud_scales_with_the_display_instead_of_shrinking() {
        let sim = Simulation::new(5, SimConfig::default());
        let atlas = Atlas::placeholder();
        let villager = first_owned(&sim, kinds::VILLAGER);
        let one = Camera::new(sim.map().width(), sim.map().height(), (640.0, 360.0));
        let mut two = Camera::new(sim.map().width(), sim.map().height(), (1280.0, 720.0));
        two.dpi = 2.0;
        let build = |camera: &Camera, ui_scale: f32| {
            Hud::build(
                &atlas,
                &HudInput {
                    sim: &sim,
                    player: 0,
                    camera,
                    selected: &[villager],
                    build_mode: None,
                    fps: 60.0,
                    paused: false,
                    speed: 1.0,
                    status: "T0",
                    hover: None,
                    banner: None,
                    ui_scale,
                    help: false,
                    targeting: false,
                    defences: false,
                    settings: &DEFAULT_SETTINGS,
                    notices: &[],
                    hint: None,
                    narration: None,
                    flash: [false; 4],
                    perf: None,
                    fresh: &[],
                },
            )
        };
        let a = build(&one, 1.0);
        let b = build(&two, 2.0);
        assert_eq!(a.buttons.len(), b.buttons.len());
        assert_eq!(a.sprites.len(), b.sprites.len(), "same layout decisions");
        for (x, y) in a.buttons.iter().zip(&b.buttons) {
            assert_eq!(
                (y.x, y.y, y.w, y.h),
                (x.x * 2.0, x.y * 2.0, x.w * 2.0, x.h * 2.0)
            );
            assert_eq!(x.label, y.label);
        }
        for (x, y) in a.sprites.iter().zip(&b.sprites) {
            assert_eq!(
                (y.x, y.y, y.w, y.h),
                (x.x * 2.0, x.y * 2.0, x.w * 2.0, x.h * 2.0)
            );
        }
        // A hover given in device pixels lights the same button.
        let target = &b.buttons[1];
        let lit = Hud::build(
            &atlas,
            &HudInput {
                sim: &sim,
                player: 0,
                camera: &two,
                selected: &[villager],
                build_mode: None,
                fps: 60.0,
                paused: false,
                speed: 1.0,
                status: "T0",
                hover: Some((target.x + 2.0, target.y + 2.0)),
                banner: None,
                ui_scale: 2.0,
                help: false,
                targeting: false,
                defences: false,
                settings: &DEFAULT_SETTINGS,
                notices: &[],
                hint: None,
                narration: None,
                flash: [false; 4],
                perf: None,
                fresh: &[],
            },
        );
        assert_ne!(lit.sprites, b.sprites, "the hovered button draws lit");
    }

    /// The overlay lists every key the grid can hand out, and the hint that
    /// points at it lasts a minute.
    #[test]
    fn the_controls_overlay_covers_every_hotkey() {
        let [general, orders] = controls(&DEFAULT_SETTINGS);
        let keys: Vec<String> = orders.iter().map(|(k, _)| k.clone()).collect();
        for k in kinds::all()
            .iter()
            .filter(|k| k.buildable && k.id != kinds::TOWN_CENTER)
        {
            let want = if in_defences(k.id) {
                format!("{DEFENCES_KEY} {}", build_hotkey(k.id))
            } else if build_hotkey(k.id) == ' ' {
                "CLICK".to_string()
            } else {
                build_hotkey(k.id).to_string()
            };
            assert!(
                keys.contains(&want),
                "{} has no line in the overlay",
                k.name
            );
        }
        assert!(keys.contains(&DEFENCES_KEY.to_string()));
        assert!(
            orders
                .iter()
                .any(|(k, what)| k == "CLICK" && what.contains("TOWN CENTER")),
            "the Town Center, which has no key, is placed by clicking"
        );
        for key in ["V", "U", "R", "X"] {
            assert!(keys.iter().any(|k| k == key), "{key} missing");
        }
        assert!(keys.iter().any(|k| k.contains('Q') && k.contains('Z')));
        let gen_keys: Vec<&str> = general.iter().map(|(k, _)| k.as_str()).collect();
        for key in ["ARROWS", "F2", "ESC", "SPACE", "T"] {
            assert!(gen_keys.contains(&key), "{key} missing");
        }

        let sim = Simulation::new(5, SimConfig::default());
        let atlas = Atlas::placeholder();
        let camera = Camera::new(sim.map().width(), sim.map().height(), (960.0, 540.0));
        let base = HudInput {
            sim: &sim,
            player: 0,
            camera: &camera,
            selected: &[],
            build_mode: None,
            fps: 60.0,
            paused: false,
            speed: 1.0,
            status: "T0",
            hover: None,
            banner: None,
            ui_scale: 1.0,
            help: false,
            targeting: false,
            defences: false,
            settings: &DEFAULT_SETTINGS,
            notices: &[],
            hint: None,
            narration: None,
            flash: [false; 4],
            perf: None,
            fresh: &[],
        };
        let closed = Hud::build(&atlas, &base);
        let open = Hud::build(&atlas, &HudInput { help: true, ..base });
        assert!(
            open.sprites.len() > closed.sprites.len() + 200,
            "the overlay is drawn"
        );
        assert_eq!(open.buttons, closed.buttons, "the grid is untouched");
        assert!(controls_hint(&sim), "a fresh match shows the hint");
        let mut later = Simulation::new(
            5,
            SimConfig {
                map: sim::MapSpec {
                    kind: sim::MapKind::Flat,
                    size: 48,
                    players: 1,
                },
                wander: false,
                ..SimConfig::default()
            },
        );
        for _ in 0..HINT_TICKS {
            later.step();
        }
        assert!(!controls_hint(&later), "and drops it after a minute");
    }

    #[test]
    fn the_resource_bar_reflows_instead_of_overlapping() {
        let sim = Simulation::new(5, SimConfig::default());
        let atlas = Atlas::placeholder();
        for width in [1280.0, 960.0, 640.0, 400.0] {
            let camera = Camera::new(sim.map().width(), sim.map().height(), (width, 360.0));
            let hud = Hud::build(
                &atlas,
                &HudInput {
                    sim: &sim,
                    player: 0,
                    camera: &camera,
                    selected: &[],
                    build_mode: None,
                    fps: 60.0,
                    paused: false,
                    speed: 1.0,
                    status: "SEED 5 TICK 0",
                    hover: None,
                    banner: None,
                    ui_scale: 1.0,
                    help: false,
                    targeting: false,
                    defences: false,
                    settings: &DEFAULT_SETTINGS,
                    notices: &[],
                    hint: None,
                    narration: None,
                    flash: [false; 4],
                    perf: None,
                    fresh: &[],
                },
            );
            // Every glyph in the top bar stays inside the window.
            let glyphs: Vec<&SpriteInstance> = hud
                .sprites
                .iter()
                .filter(|s| s.y < TOP_BAR && s.uw == font::GLYPH_W as u16)
                .collect();
            assert!(!glyphs.is_empty());
            for g in &glyphs {
                assert!(
                    g.x >= 0.0 && g.x + g.w <= width,
                    "glyph off screen at {width}px"
                );
            }
            // And no two glyph rows collide: text is laid out left to right
            // with a gap, so sort by x and check each starts after the last
            // one on the same line ends.
            let mut rows: Vec<(i32, f32, f32)> = glyphs
                .iter()
                .map(|g| (g.y as i32, g.x, g.x + g.w))
                .collect();
            rows.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap());
            for pair in rows.windows(2) {
                if pair[0].0 == pair[1].0 {
                    assert!(
                        pair[1].1 >= pair[0].2 - 0.01,
                        "glyphs overlap at {width}px: {:?} {:?}",
                        pair[0],
                        pair[1]
                    );
                }
            }
        }
    }

    /// The notification stack sits above the panel on the left, newest at
    /// the bottom, and a notice with a place is a button to jump there.
    #[test]
    fn notices_stack_above_the_panel_and_those_with_a_place_are_buttons() {
        let sim = Simulation::new(5, SimConfig::default());
        let atlas = Atlas::placeholder();
        let camera = Camera::new(sim.map().width(), sim.map().height(), (1280.0, 720.0));
        let notices = [
            Notice {
                kind: NoticeKind::Research,
                text: "STONE MINING RESEARCHED".into(),
                tile: None,
                tick: 10,
            },
            Notice {
                kind: NoticeKind::Attack,
                text: "UNDER ATTACK".into(),
                tile: Some((40.0, 41.0)),
                tick: 20,
            },
            Notice {
                kind: NoticeKind::Loss,
                text: "VILLAGER LOST".into(),
                tile: Some((42.0, 41.0)),
                tick: 30,
            },
        ];
        let base = HudInput {
            sim: &sim,
            player: 0,
            camera: &camera,
            selected: &[],
            build_mode: None,
            fps: 60.0,
            paused: false,
            speed: 1.0,
            status: "T0",
            hover: None,
            banner: None,
            ui_scale: 1.0,
            help: false,
            targeting: false,
            defences: false,
            settings: &DEFAULT_SETTINGS,
            notices: &[],
            hint: None,
            narration: None,
            flash: [false; 4],
            perf: None,
            fresh: &[],
        };
        let none = Hud::build(&atlas, &base);
        let some = Hud::build(
            &atlas,
            &HudInput {
                notices: &notices,
                ..base
            },
        );
        assert!(some.sprites.len() > none.sprites.len() + 30);
        let jumps: Vec<&Button> = some
            .buttons
            .iter()
            .filter(|b| matches!(b.action, Action::Jump(_)))
            .collect();
        assert_eq!(jumps.len(), 2, "the research notice has no place");
        assert_eq!(jumps[0].action, Action::Jump(1));
        assert_eq!(jumps[0].label, "UNDER ATTACK");
        assert_eq!(jumps[1].action, Action::Jump(2));
        for b in &jumps {
            assert!(b.x < 20.0, "on the left");
            assert!(b.y + b.h <= 720.0 - BOTTOM_PANEL, "above the panel");
            assert!(b.enabled && b.hotkey == ' ');
        }
        assert!(jumps[1].y > jumps[0].y, "newest at the bottom");
    }
}
