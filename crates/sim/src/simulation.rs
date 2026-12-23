//! The simulation itself: state, the tick, and the systems that run in it.
//!
//! Every tick runs the same systems in the same order:
//!
//! 1. apply commands due this tick
//! 2. reseed exhausted farms whose owner can pay
//! 3. order state machines (decide where units need to be)
//! 4. path planning, budgeted
//! 5. animal wandering
//! 6. movement along waypoints, with stuck detection
//! 7. unit separation (movers push idle units aside)
//! 8. nudge anything standing in a blocked tile out of it
//! 9. construction progress
//! 10. production queues (units and technologies)
//! 11. population recount
//!
//! Nothing here reads a clock or a float; see the crate docs.

use crate::battle::{Event, Projectile, Task, WORK_PERIOD};
use crate::combat;
use crate::command::{Command, CommandKind, CommandQueue, PlayerId, Source, MAX_PLAYERS};
use crate::entity::{EntityId, KindId, Slot, World, WorldViolation};
use crate::flow;
use crate::fog::{self, Fog, Memory};
use crate::formation;
use crate::fx::Fx;
use crate::hash::{HashState, StateHasher};
use crate::kinds::{self, Cost, Resource, GAIA, MAX_BUILDERS};
use crate::map::TileMap;
use crate::mapgen::{self, MapKind, MapSpec};
use crate::nav::{self, NavGrid, Tile};
use crate::orders::{
    GatherPhase, Item, Modifiers, Nav, NavState, Order, Pending, Player, Production, QueueItem,
    Rally, Stance, Then,
};
use crate::replay::Replay;
use crate::rng::Rng;
use crate::tech::{self, Age, Effect, TechId, AGE_BUILDINGS_REQUIRED};
use crate::vec2::Vec2Fx;
use serde::{Deserialize, Serialize};

/// Simulation ticks per second of game time.
pub const TICKS_PER_SECOND: u32 = 20;
/// Milliseconds of game time per tick.
pub const TICK_MS: u32 = 1000 / TICKS_PER_SECOND;

/// Distinct destinations whose fields may be consulted in one tick; units
/// bound for any further destination wait a tick ([TA-PATH-06]). Counted in
/// destinations, not in fields built, so a cache never changes a decision.
const DESTINATIONS_PER_TICK: usize = 16;
/// How many tiles ahead along a field a unit looks for a straight line.
const LOOKAHEAD: usize = 12;
/// Ticks without getting closer to the goal, while staying put, before a
/// walker gives up: it is jammed behind something that is not moving.
/// Twenty seconds, because the back of a crowd leaving a Town Center waits
/// a long time for the front and must not wander off.
const GIVE_UP_TICKS: u16 = 400;
/// Half the minimum distance between two units.
const UNIT_RADIUS: Fx = Fx::from_ratio(28, 100);
/// A unit is "at" a building or node within this distance of a footprint tile centre.
pub(crate) const REACH: Fx = Fx::from_ratio(15, 10);
/// A working unit keeps working until pushed this far from its footprint tile.
pub(crate) const REACH_SLACK: Fx = Fx::from_ratio(225, 100);
/// Ticks without progress toward its heading before a walker asks the
/// field again ([TA-PATH-02]: within 3 ticks).
const STALL_TICKS: u16 = 3;
/// Production queue length.
const QUEUE_LIMIT: usize = 5;
/// How far a villager looks for a replacement node.
const REPLACEMENT_RADIUS: Fx = Fx::from_int(10);
/// How far a builder looks for the next site once one is finished.
const NEXT_SITE_RADIUS: Fx = Fx::from_int(6);

/// The ground a match is set on: a scenario's drawn map, or the
/// generator's, keeping only Gaia's spawns when a scenario has no standard
/// start; a drawn forest has a tree on each of its tiles. A drawn map's
/// starts are each side's first Town Center placed, else its first
/// placement, else the middle.
fn scenario_ground(seed: u64, config: &SimConfig) -> mapgen::Generated {
    use crate::scenario::ScenarioMap;
    let Some(sc) = &config.scenario else {
        return mapgen::generate(seed, &config.map);
    };
    match &sc.map {
        ScenarioMap::Generated { .. } => {
            let mut g = mapgen::generate(seed, &config.map);
            if !sc.standard_start {
                g.spawns.retain(|s| s.owner == kinds::GAIA);
            }
            g
        }
        ScenarioMap::Drawn(d) => {
            let tiles = d.tiles().unwrap_or_else(|_| TileMap::new(64, 64));
            let mut spawns = Vec::new();
            for y in 0..tiles.height() {
                for x in 0..tiles.width() {
                    if tiles.terrain(x, y) == crate::map::Terrain::ForestFloor {
                        spawns.push(mapgen::Spawn {
                            kind: kinds::TREE,
                            owner: kinds::GAIA,
                            pos: nav::centre((x, y)),
                        });
                    }
                }
            }
            let middle = (tiles.width() / 2, tiles.height() / 2);
            let starts = (0..sc.sides.len() as PlayerId)
                .map(|p| {
                    let mine = |pl: &&crate::scenario::Placement| pl.owner == p;
                    sc.sides[p as usize].start.unwrap_or_else(|| {
                        sc.placements
                            .iter()
                            .filter(mine)
                            .find(|pl| kinds::by_name(&pl.kind) == Some(kinds::TOWN_CENTER))
                            .or_else(|| sc.placements.iter().find(mine))
                            .map_or(middle, |pl| pl.at)
                    })
                })
                .collect();
            mapgen::Generated {
                tiles,
                spawns,
                starts,
                attempts: 0,
            }
        }
    }
}

/// Match parameters that are fixed for the whole match.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct SimConfig {
    /// The map to generate.
    pub map: MapSpec,
    /// Hard cap on live entities; spawns beyond it are ignored.
    pub max_entities: u32,
    /// Whether wild animals wander.
    pub wander: bool,
    /// Population limit per player.
    pub pop_cap_max: u32,
    /// What every player starts with, indexed by [`Resource::index`].
    #[serde(default = "default_stockpile")]
    pub starting_stockpile: Cost,
    /// A gather-rate bonus per player, in percent, for the difficulty that
    /// is allowed one (`docs/02` §12, Hardest) and declares it. Players
    /// past the end of the list get none.
    #[serde(default)]
    pub gather_bonus_pct: Vec<i32>,
    /// Each player's civilization (`docs/02` §11), by player. A player
    /// past the end of the list has none: no bonuses, nothing denied, as
    /// every side played before there were civilizations.
    #[serde(default)]
    pub civs: Vec<crate::civs::Civ>,
    /// The scenario this match plays (`docs/02` §13), if it is one: its
    /// map, sides, placements, objectives and triggers.
    #[serde(default)]
    pub scenario: Option<Box<crate::scenario::Scenario>>,
}

/// The serialised shape of [`Simulation`], for a save file (`docs/04`
/// §10, `TA-DET-06`). Bump it when a field changes meaning or a field
/// without a default is added, so an old save is refused with the two
/// numbers rather than read wrong.
pub const STATE_VERSION: u32 = 1;

/// The bonus a Hardest opponent is set up with, declared in the UI.
pub const HARDEST_GATHER_BONUS_PCT: i32 = 25;
/// The most a gather bonus may be.
pub const MAX_GATHER_BONUS_PCT: i32 = 100;

/// The standard opening stockpile: food, wood, stone, gold.
pub const DEFAULT_STOCKPILE: Cost = [200, 200, 100, 100];

fn default_stockpile() -> Cost {
    DEFAULT_STOCKPILE
}

/// The population caps a skirmish may be set up with (`docs/02` §3.4).
pub const POP_CAP_RANGE: core::ops::RangeInclusive<u32> = 50..=200;

impl Default for SimConfig {
    fn default() -> Self {
        SimConfig {
            map: MapSpec::default(),
            max_entities: 4000,
            wander: true,
            pop_cap_max: 75,
            starting_stockpile: DEFAULT_STOCKPILE,
            gather_bonus_pct: Vec::new(),
            civs: Vec::new(),
            scenario: None,
        }
    }
}

impl SimConfig {
    /// Checks the values a match setup screen may offer.
    ///
    /// The simulation itself honours any config it is given — tests and
    /// scenarios lean on caps far outside these bounds — so this is the
    /// front door's check, not the engine's. Nothing in the replay path
    /// calls it, because a replay recorded under a strange config must
    /// still verify.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !POP_CAP_RANGE.contains(&self.pop_cap_max) {
            return Err(ConfigError::PopCapOutOfRange {
                got: self.pop_cap_max,
            });
        }
        for (resource, &amount) in self.starting_stockpile.iter().enumerate() {
            if amount < 0 {
                return Err(ConfigError::NegativeStockpile { resource, amount });
            }
        }
        for (player, &percent) in self.gather_bonus_pct.iter().enumerate() {
            if !(0..=MAX_GATHER_BONUS_PCT).contains(&percent) {
                return Err(ConfigError::BonusOutOfRange { player, percent });
            }
        }
        Ok(())
    }
}

/// Why a match setup was refused. See [`SimConfig::validate`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConfigError {
    /// `pop_cap_max` is outside [`POP_CAP_RANGE`].
    PopCapOutOfRange {
        /// The value offered.
        got: u32,
    },
    /// A starting stockpile entry is below zero.
    NegativeStockpile {
        /// Which resource, by [`Resource::index`].
        resource: usize,
        /// The value offered.
        amount: i32,
    },
    /// A gather bonus is below zero or above [`MAX_GATHER_BONUS_PCT`].
    BonusOutOfRange {
        /// Which player.
        player: usize,
        /// The value offered.
        percent: i32,
    },
    /// The map is too small for its type and players
    /// ([`crate::mapgen::smallest_size`]). The setup screen's refusal, not
    /// the engine's: [`SimConfig::validate`] never returns it.
    MapTooSmall {
        /// The map type.
        kind: MapKind,
        /// How many players.
        players: u8,
        /// Its edge.
        size: u16,
        /// The smallest edge that holds them.
        needs: u16,
    },
}

impl core::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ConfigError::PopCapOutOfRange { got } => write!(
                f,
                "population cap {got} is outside {}..={}",
                POP_CAP_RANGE.start(),
                POP_CAP_RANGE.end()
            ),
            ConfigError::NegativeStockpile { resource, amount } => {
                write!(f, "starting stockpile entry {resource} is {amount}")
            }
            ConfigError::BonusOutOfRange { player, percent } => write!(
                f,
                "player {player}'s gather bonus {percent}% is outside 0..={MAX_GATHER_BONUS_PCT}"
            ),
            ConfigError::MapTooSmall {
                kind,
                players,
                size,
                needs,
            } => write!(
                f,
                "{} for {players} players needs a map {needs} wide, not {size}",
                kind.name()
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

impl HashState for SimConfig {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u8(self.map.kind as u8);
        h.write_u16(self.map.size);
        h.write_u8(self.map.players);
        h.write_u32(self.max_entities);
        for &b in &self.gather_bonus_pct {
            h.write_i32(b);
        }
        h.write_bool(self.wander);
        h.write_u32(self.pop_cap_max);
        for v in self.starting_stockpile {
            h.write_i32(v);
        }
        // Only when named: a match without civilizations hashes as it did.
        if !self.civs.is_empty() {
            h.write_u8(0xC1);
            h.write_u32(self.civs.len() as u32);
            for &c in &self.civs {
                h.write_u8(c as u8);
            }
        }
        // Likewise a scenario.
        if let Some(sc) = &self.scenario {
            h.write_u8(0x5C);
            h.write(sc.as_ref());
        }
    }
}

/// Per-tick diagnostics. Not state: excluded from hashes, saves and equality.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TickStats {
    /// Flow fields built or rebuilt this tick.
    pub path_searches: u32,
    /// Tiles flooded this tick.
    pub path_nodes: u32,
    /// Walkers that gave up this tick.
    pub path_failures: u32,
    /// Walkers still waiting for a plan at the end of the tick.
    pub path_deferred: u32,
    /// Corridor searches over the sector graph this tick.
    pub corridors: u32,
    /// Fields that fell back to covering the whole map this tick.
    pub full_fields: u32,
    /// Units that took a heading from a field this tick.
    pub steers: u32,
    /// Fields live at the end of the tick.
    pub fields_live: u32,
    /// Units the shared field did not reach, served from their own goal.
    pub own_fallbacks: u32,
    /// Hits that landed this tick.
    pub hits: u32,
    /// Units and buildings that died this tick.
    pub kills: u32,
}

/// Where a tick's time went, in nanoseconds per phase, as read from the
/// clock the caller gave [`Simulation::step_timed`]. Diagnostics, not
/// state: the simulation never reads a clock itself, so `step` stays
/// bit-identical everywhere, and a caller that wants to know where the
/// budget of `docs/04` §12 goes brings its own stopwatch.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Timings {
    /// Applying the tick's commands.
    pub commands: u64,
    /// Farms, gates and the order state machines: gathering, building,
    /// attacking, fleeing.
    pub orders: u64,
    /// The navigation refresh and the flow fields.
    pub paths: u64,
    /// Wandering, walking, separation and the push off blocked tiles.
    pub movement: u64,
    /// Target acquisition, strikes, projectiles and deaths.
    pub combat: u64,
    /// Construction, production, research and the population recount.
    pub economy: u64,
    /// The fog of war.
    pub fog: u64,
}

impl Timings {
    /// The phases, in the order [`Timings::as_array`] lists them.
    pub const PHASES: [&'static str; 7] = [
        "commands", "orders", "paths", "movement", "combat", "economy", "fog",
    ];

    /// The phases as an array, in [`Timings::PHASES`] order.
    pub fn as_array(&self) -> [u64; 7] {
        [
            self.commands,
            self.orders,
            self.paths,
            self.movement,
            self.combat,
            self.economy,
            self.fog,
        ]
    }

    /// The whole tick.
    pub fn total(&self) -> u64 {
        self.as_array().iter().sum()
    }

    /// Adds another tick's phases to these.
    pub fn add(&mut self, other: &Timings) {
        self.commands += other.commands;
        self.orders += other.orders;
        self.paths += other.paths;
        self.movement += other.movement;
        self.combat += other.combat;
        self.economy += other.economy;
        self.fog += other.fog;
    }
}

/// A stopwatch over the phases of a tick: the caller's clock, read between
/// them, with the differences credited to whichever phase just ran. With no
/// clock it does nothing, which is the shipping path.
struct Lap<'a> {
    clock: Option<&'a mut dyn FnMut() -> u64>,
    last: u64,
}

impl<'a> Lap<'a> {
    fn start(mut clock: Option<&'a mut dyn FnMut() -> u64>) -> Lap<'a> {
        let last = clock.as_mut().map_or(0, |c| c());
        Lap { clock, last }
    }

    fn mark(&mut self, into: &mut u64) {
        if let Some(c) = self.clock.as_mut() {
            let now = c();
            *into += now.saturating_sub(self.last);
            self.last = now;
        }
    }
}

/// What a villager at a building of its side's is there to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Job {
    /// Finish a site.
    Build,
    /// Bring a damaged building back to full health.
    Repair,
}

impl Job {
    /// The order for the job at `target`, walking or working.
    fn order(self, target: EntityId, working: bool) -> Order {
        match self {
            Job::Build => Order::Build {
                site: target,
                working,
            },
            Job::Repair => Order::Repair {
                building: target,
                working,
            },
        }
    }
}

/// Folds an effect that changes numbers into a side's modifiers. An age
/// and a line upgrade are not numbers; the caller does those.
fn fold_modifier(m: &mut Modifiers, effect: Effect) {
    match effect {
        Effect::GatherRate(r, pct) => m.gather_rate_pct[r.index()] += pct,
        Effect::CarryCapacity(n) => m.carry_bonus += n,
        Effect::FarmYield(n) => m.farm_yield_bonus += n,
        Effect::VillagerSpeed(pct) => m.villager_speed_pct += pct,
        Effect::BuildSpeed(pct) => m.build_speed_pct += pct,
        Effect::Attack(c, n) => Modifiers::add(&mut m.attack_bonus, c, n),
        Effect::Armour(c, me, pi) => {
            Modifiers::add(&mut m.melee_armour_bonus, c, me);
            Modifiers::add(&mut m.pierce_armour_bonus, c, pi);
        }
        Effect::Range(c, n) => Modifiers::add(&mut m.range_bonus, c, n),
        Effect::AdvanceAge(_) | Effect::UpgradeLine(..) => {}
    }
}

/// What a repair costs (`GD-BUILD-02`): half the building's cost in
/// proportion to the health missing, each resource rounded up so a scratch
/// costs one.
pub fn repair_due(cost: &Cost, missing: Fx, max_health: i32) -> Cost {
    let mut due = [0i32; 4];
    let whole = 2 * i64::from(max_health.max(1)) * i64::from(Fx::ONE.raw());
    for (d, &c) in due.iter_mut().zip(cost) {
        let part = i64::from(c) * i64::from(missing.max(Fx::ZERO).raw());
        *d = ((part + whole - 1) / whole) as i32;
    }
    due
}

/// What one slot's sight disc was last stamped as: whose fog, from which
/// tile, how far. Nothing, for a slot that sees nothing: free, dying,
/// garrisoned, or nobody's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Sight {
    owner: u8,
    x: i32,
    y: i32,
    r: u8,
}

impl Sight {
    const NONE: Sight = Sight {
        owner: u8::MAX,
        x: 0,
        y: 0,
        r: 0,
    };
}

/// Reusable buffers. Deliberately invisible to equality and serialisation.
#[derive(Default)]
pub(crate) struct Scratch {
    sectors: flow::Sectors,
    fields: flow::Fields,
    /// The sector graph and the flow fields over the water, for boats.
    water_sectors: flow::Sectors,
    water_fields: flow::Fields,
    /// The mobile units bucketed by tile ([`Simulation::bucket_mobiles`]):
    /// the first slot in each cell, and each slot's next in its cell.
    pub(crate) head: Vec<u32>,
    pub(crate) next: Vec<u32>,
    pub(crate) stats: TickStats,
    /// Sight discs by radius, built on first use.
    stamps: Vec<Vec<(i32, i32)>>,
    /// The fog's incremental bookkeeping (`docs/04` §12): what each slot's
    /// disc was last stamped as, so only a change costs anything.
    sight: Vec<Sight>,
    /// Whether `sight` and `cover` describe the fog grids: false for a
    /// fresh match and a loaded save, and the next update rebuilds them.
    sight_valid: bool,
    /// Per tile, the slot of the immobile thing standing on it, or
    /// `u32::MAX`: how a tile that comes into view finds what to remember.
    cover: Vec<u32>,
    /// Per fog, one bit per tile that came into view this tick.
    fresh: Vec<Vec<u64>>,
    /// Anchor tiles where something immobile was placed, finished, felled
    /// or destroyed this tick: the memories there are redone.
    pub(crate) touched: Vec<(i32, i32)>,
    /// Sides that advanced an age this tick: their buildings are
    /// remembered anew wherever they are seen.
    aged: u8,
}

impl Scratch {
    /// Notes an immobile thing standing on its footprint, for the fog.
    pub(crate) fn place(&mut self, ax: i32, ay: i32, fp: i32, slot: usize, w: i32, h: i32) {
        self.touched.push((ax, ay));
        if self.cover.len() != (w * h) as usize {
            return;
        }
        for (x, y) in nav::footprint_tiles(ax, ay, fp) {
            if x >= 0 && y >= 0 && x < w && y < h {
                self.cover[(y * w + x) as usize] = slot as u32;
            }
        }
    }

    /// Notes an immobile thing leaving its footprint, for the fog.
    pub(crate) fn vacate(&mut self, ax: i32, ay: i32, fp: i32, slot: usize, w: i32, h: i32) {
        self.touched.push((ax, ay));
        if self.cover.len() != (w * h) as usize {
            return;
        }
        for (x, y) in nav::footprint_tiles(ax, ay, fp) {
            if x >= 0 && y >= 0 && x < w && y < h {
                let t = (y * w + x) as usize;
                if self.cover[t] == slot as u32 {
                    self.cover[t] = u32::MAX;
                }
            }
        }
    }
}

/// The disc of offsets a thing with `radius` tiles of sight covers, from
/// the cache of them.
fn stamp_of(stamps: &mut Vec<Vec<(i32, i32)>>, radius: i32) -> &[(i32, i32)] {
    let r = radius.clamp(0, fog::MAX_SIGHT) as usize;
    while stamps.len() <= r {
        let next = stamps.len() as i32;
        stamps.push(fog::stamp(next));
    }
    &stamps[r]
}

impl Clone for Scratch {
    fn clone(&self) -> Self {
        Scratch::default()
    }
}
impl PartialEq for Scratch {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for Scratch {}
impl core::fmt::Debug for Scratch {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Scratch")
    }
}

/// Why a building cannot be placed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlaceError {
    /// Not a kind players build.
    NotBuildable,
    /// The player has not reached the age it belongs to.
    AgeLocked {
        /// The age it unlocks in.
        needs: Age,
    },
    /// Footprint off the map, on water, or over something.
    Blocked,
    /// Not enough resources.
    Unaffordable,
    /// A gate goes onto one of the player's own finished wall segments.
    NeedsWall,
    /// A second Town Center needs a finished Government Centre standing
    /// (`docs/07` D22).
    NeedsGovernmentCentre,
    /// The player's civilization does not have it (`docs/02` §11).
    Denied {
        /// Which civilization.
        civ: crate::civs::Civ,
    },
    /// A Dock stands in the water against the shore: built from the land
    /// beside it, its boats leaving onto the water beside it.
    NeedsShore,
}

impl core::fmt::Display for PlaceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            PlaceError::NotBuildable => write!(f, "not something you can build"),
            PlaceError::AgeLocked { needs } => write!(f, "needs the {}", needs.name()),
            PlaceError::Blocked => write!(f, "cannot build there"),
            PlaceError::Unaffordable => write!(f, "not enough resources"),
            PlaceError::NeedsWall => write!(f, "goes onto a wall of yours"),
            PlaceError::NeedsGovernmentCentre => write!(f, "needs a Government Centre"),
            PlaceError::Denied { civ } => write!(f, "not for the {}", civ.name()),
            PlaceError::NeedsShore => write!(f, "goes in the water by the shore"),
        }
    }
}

/// Why a technology cannot be queued. See [`Simulation::can_research`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResearchError {
    /// No such technology.
    UnknownTech,
    /// The building does not exist or belongs to someone else.
    NotYourBuilding,
    /// The technology is researched somewhere else.
    WrongBuilding,
    /// The building is still a site.
    UnderConstruction,
    /// The building is rubble.
    Destroyed,
    /// The player has not reached the age it belongs to.
    AgeLocked {
        /// The age it unlocks in.
        needs: Age,
    },
    /// Another technology must come first.
    MissingPrerequisite {
        /// Which one.
        tech: TechId,
    },
    /// Already complete.
    AlreadyResearched,
    /// Already in a queue somewhere.
    AlreadyQueued,
    /// The building's queue is full.
    QueueFull,
    /// An age advance needs more buildings of the current age.
    NeedBuildings {
        /// Complete, counting buildings the player has.
        have: usize,
        /// How many the advance needs.
        need: usize,
    },
    /// Not enough resources.
    Unaffordable,
    /// The player's civilization does not have it (`docs/02` §11).
    Denied {
        /// Which civilization.
        civ: crate::civs::Civ,
    },
}

impl core::fmt::Display for ResearchError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ResearchError::UnknownTech => write!(f, "no such technology"),
            ResearchError::NotYourBuilding => write!(f, "not your building"),
            ResearchError::WrongBuilding => write!(f, "researched elsewhere"),
            ResearchError::UnderConstruction => write!(f, "still under construction"),
            ResearchError::Destroyed => write!(f, "destroyed"),
            ResearchError::AgeLocked { needs } => write!(f, "needs the {}", needs.name()),
            ResearchError::MissingPrerequisite { tech } => {
                let name = tech::info(*tech).map_or("another technology", |t| t.name);
                write!(f, "needs {name}")
            }
            ResearchError::AlreadyResearched => write!(f, "already researched"),
            ResearchError::AlreadyQueued => write!(f, "already queued"),
            ResearchError::QueueFull => write!(f, "queue is full"),
            ResearchError::NeedBuildings { have, need } => {
                write!(f, "needs {need} buildings of this age, have {have}")
            }
            ResearchError::Unaffordable => write!(f, "not enough resources"),
            ResearchError::Denied { civ } => write!(f, "not for the {}", civ.name()),
        }
    }
}

/// Why a unit cannot be trained.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrainError {
    /// Not a unit anyone trains.
    UnknownKind,
    /// The building does not exist or belongs to someone else.
    NotYourBuilding,
    /// The unit is trained somewhere else.
    WrongBuilding,
    /// The building is still a site.
    UnderConstruction,
    /// The building is rubble.
    Destroyed,
    /// The player has not reached the age it belongs to.
    AgeLocked {
        /// The age it unlocks in.
        needs: Age,
    },
    /// A line upgrade must be researched first.
    NeedsTech {
        /// Which one.
        tech: TechId,
    },
    /// The line has moved on: this kind is no longer trained.
    Superseded {
        /// What is trained instead.
        by: KindId,
    },
    /// The building's queue is full.
    QueueFull,
    /// The stockpile does not cover the cost.
    Unaffordable,
    /// The player's civilization does not have it (`docs/02` §11).
    Denied {
        /// Which civilization.
        civ: crate::civs::Civ,
    },
}

impl core::fmt::Display for TrainError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            TrainError::UnknownKind => write!(f, "no such unit"),
            TrainError::NotYourBuilding => write!(f, "not your building"),
            TrainError::WrongBuilding => write!(f, "trained elsewhere"),
            TrainError::UnderConstruction => write!(f, "still under construction"),
            TrainError::Destroyed => write!(f, "destroyed"),
            TrainError::AgeLocked { needs } => write!(f, "needs the {}", needs.name()),
            TrainError::NeedsTech { tech } => {
                let name = tech::info(*tech).map_or("another technology", |t| t.name);
                write!(f, "needs {name}")
            }
            TrainError::Superseded { by } => {
                write!(f, "replaced by the {}", kinds::info(*by).name)
            }
            TrainError::QueueFull => write!(f, "queue is full"),
            TrainError::Denied { civ } => write!(f, "not for the {}", civ.name()),
            TrainError::Unaffordable => write!(f, "not enough resources"),
        }
    }
}

/// A running match.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Simulation {
    seed: u64,
    pub(crate) tick: u64,
    pub(crate) config: SimConfig,
    pub(crate) rng: Rng,
    pub(crate) map: TileMap,
    /// Hash of the immutable map, folded into every state hash.
    map_hash: u64,
    starts: Vec<(i32, i32)>,
    pub(crate) players: Vec<Player>,
    pub(crate) nav: NavGrid,
    /// Where boats move: the water open, the land and what stands in the
    /// water blocked (`docs/07` D33). Derived from the map and the Docks
    /// and fish on it, so not hashed; a save from before boats reads it
    /// empty and it is rebuilt.
    #[serde(default)]
    pub(crate) water: NavGrid,
    pub(crate) world: World,
    queue: CommandQueue,
    /// Every command ever issued, with its issue tick. This *is* the replay.
    log: Vec<(u64, Command)>,
    /// Who issued each, parallel to `log`.
    #[serde(default)]
    log_sources: Vec<Source>,
    /// What each player has seen and can see (`docs/04` §6), one per
    /// player. Derived visibility and hashed history; see [`Fog`].
    #[serde(default)]
    pub(crate) fog: Vec<Fog>,
    /// The grid generation walkers last checked their headings against.
    #[serde(default)]
    nav_seen: u32,
    /// The same for boats and the water.
    #[serde(default)]
    water_seen: u32,
    /// Arrows and stones in flight.
    #[serde(default)]
    pub(crate) projectiles: Vec<Projectile>,
    /// The tick each player's side was last told it was under attack; 0
    /// for never. State, not scratch: a match resumed from a save raises
    /// its next alarm when the unsaved match would have. Not hashed,
    /// since it steers only the alarm event and nothing a replay decides.
    #[serde(default)]
    pub(crate) last_alarm: Vec<u64>,
    /// The Wonder and relic clocks, and what they decided
    /// (`GD-WIN-02`, `GD-WIN-03`).
    #[serde(default)]
    pub(crate) clocks: crate::victory::Clocks,
    /// A scenario's objectives, triggers and outcome; empty outside one.
    #[serde(default)]
    pub(crate) scenario_state: crate::scenario::ScenarioState,
    /// What happened this tick that the presentation may care about.
    #[serde(skip)]
    pub(crate) events: Vec<Event>,
    #[serde(skip)]
    pub(crate) scratch: Scratch,
    /// Where every resource came from and went, for the conservation
    /// check. Not state: see [`crate::ledger`].
    #[serde(skip)]
    pub(crate) ledger: crate::ledger::Ledger,
}

impl Simulation {
    /// What the match holds of each resource: on the nodes, carried and
    /// stockpiled ([`crate::ledger`]).
    pub(crate) fn held(&self) -> [i64; 4] {
        let mut held = [0i64; 4];
        for s in self.world.slots() {
            let i = s.index();
            if let Some((r, _)) = kinds::info(self.world.kind[i]).resource {
                held[r.index()] += self.world.resource[i] as i64;
            }
            if let Some((r, n)) = self.world.carry[i] {
                held[r.index()] += n as i64;
            }
        }
        for p in &self.players {
            for (h, v) in held.iter_mut().zip(p.stockpile) {
                *h += v as i64;
            }
        }
        held
    }

    /// A fresh match at tick 0, with its map generated and populated.
    pub fn new(seed: u64, config: SimConfig) -> Simulation {
        let generated = scenario_ground(seed, &config);
        let mut map_hasher = StateHasher::new();
        generated.tiles.hash_state(&mut map_hasher);
        let players = (0..config.map.players.clamp(1, 8))
            .map(|_| Player::with_stockpile(config.starting_stockpile))
            .collect();
        let nav = NavGrid::from_map(&generated.tiles);
        let water = NavGrid::water_from_map(&generated.tiles);
        let mut sim = Simulation {
            seed,
            tick: 0,
            rng: Rng::new(seed),
            map: generated.tiles,
            map_hash: map_hasher.finish(),
            starts: generated.starts,
            players,
            nav,
            water,
            world: World::new(),
            queue: CommandQueue::new(),
            log: Vec::new(),
            log_sources: Vec::new(),
            fog: Vec::new(),
            nav_seen: 0,
            water_seen: 0,
            projectiles: Vec::new(),
            last_alarm: Vec::new(),
            clocks: crate::victory::Clocks::default(),
            scenario_state: crate::scenario::ScenarioState::default(),
            events: Vec::new(),
            scratch: Scratch::default(),
            ledger: crate::ledger::Ledger::default(),
            config,
        };
        // A civilization's standing effects, from the first tick.
        for (p, civ) in sim.config.civs.clone().into_iter().enumerate() {
            if let Some(pl) = sim.players.get_mut(p) {
                for bonus in civ.info().bonuses {
                    if let crate::civs::Bonus::Effect(e) = *bonus {
                        fold_modifier(&mut pl.modifiers, e);
                    }
                }
            }
        }
        for s in &generated.spawns {
            sim.spawn(s.kind, s.owner, s.pos);
        }
        sim.nav.refresh();
        sim.water.refresh();
        sim.scenario_setup();
        sim.recount_population();
        sim.fog_of_war_update();
        sim
    }

    // ----- accessors -----------------------------------------------------

    /// The seed this match was created with.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Ticks completed so far.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Match parameters.
    pub fn config(&self) -> &SimConfig {
        &self.config
    }

    /// Terrain and elevation.
    pub fn map(&self) -> &TileMap {
        &self.map
    }

    /// Passability.
    pub fn nav(&self) -> &NavGrid {
        &self.nav
    }

    /// Each player's Town Center tile.
    pub fn starts(&self) -> &[(i32, i32)] {
        &self.starts
    }

    /// Read access to entities.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// What player `p` has seen and can see; `None` for an owner the match
    /// does not have (Gaia, a scenario's spare player).
    pub fn fog(&self, p: PlayerId) -> Option<&Fog> {
        self.fog.get(p as usize)
    }

    /// Every player's fog, in player order.
    pub fn fogs(&self) -> &[Fog] {
        &self.fog
    }

    /// Every player's economy.
    pub fn players(&self) -> &[Player] {
        &self.players
    }

    /// One player's economy, if the id is valid.
    pub fn player(&self, p: PlayerId) -> Option<&Player> {
        self.players.get(p as usize)
    }

    /// The RNG's draw count; handy in desync diagnostics.
    pub fn rng_draws(&self) -> u64 {
        self.rng.draws()
    }

    /// Diagnostics for the last tick.
    pub fn stats(&self) -> TickStats {
        self.scratch.stats
    }

    /// Arrows and stones in flight.
    pub fn projectiles(&self) -> &[Projectile] {
        &self.projectiles
    }

    /// What happened during the last tick that the presentation may want
    /// to react to. Cleared at the start of every tick.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Villagers of `p` with nothing to do, in slot order.
    pub fn idle_villagers(&self, p: PlayerId) -> Vec<EntityId> {
        self.world
            .slots()
            .filter(|s| {
                let i = s.index();
                self.world.owner[i] == p
                    && self.world.dying[i] == 0
                    && self.world.inside[i].is_none()
                    && self.world.kind[i] == kinds::VILLAGER
                    && self.world.order[i] == Order::Idle
            })
            .map(|s| self.world.id_at(s))
            .collect()
    }

    /// `p`'s soldiers standing idle, in slot order: every unit of theirs
    /// that is not a villager, out in the open with no order. A unit
    /// sheltering in a building is not idle; it was put there.
    pub fn idle_soldiers(&self, p: PlayerId) -> Vec<EntityId> {
        self.world
            .slots()
            .filter(|s| {
                let i = s.index();
                let k = kinds::info(self.world.kind[i]);
                self.world.owner[i] == p
                    && self.world.dying[i] == 0
                    && self.world.inside[i].is_none()
                    && k.mobile
                    && (k.combat.attack > 0 || self.world.kind[i] == kinds::PRIEST)
                    && self.world.kind[i] != kinds::VILLAGER
                    && self.world.order[i] == Order::Idle
            })
            .map(|s| self.world.id_at(s))
            .collect()
    }

    /// The civilization `p` plays, if the match named one (`docs/02` §11).
    pub fn civ(&self, p: PlayerId) -> Option<crate::civs::Civ> {
        self.config.civs.get(p as usize).copied()
    }

    /// What a `kind` costs `p`: its cost, less or more by `p`'s
    /// civilization.
    pub fn cost_of(&self, p: PlayerId, kind: KindId) -> Cost {
        let cost = kinds::info(kind).cost;
        match self.civ(p).map(|c| c.cost_pct(kind)) {
            Some(pct) if pct != 0 => cost.map(|c| crate::civs::scaled(c, pct)),
            _ => cost,
        }
    }

    /// A `kind`'s full health when `owner`'s: its hit points, more by the
    /// owner's civilization.
    pub fn max_health_of(&self, owner: PlayerId, kind: KindId) -> i32 {
        let hp = kinds::info(kind).max_health;
        self.civ(owner)
            .map_or(hp, |c| crate::civs::scaled(hp, c.health_pct(kind)))
    }

    /// How fast a `kind` of `owner`'s walks, tiles a second, before its
    /// side's technology: its own speed, more by the civilization.
    pub fn civ_speed(&self, owner: PlayerId, kind: KindId) -> Fx {
        let speed = kinds::info(kind).speed_per_second;
        match self.civ(owner).map(|c| c.speed_pct(kind)) {
            Some(pct) if pct != 0 => speed.mul_div(Fx::from_int(100 + pct), Fx::from_int(100)),
            _ => speed,
        }
    }

    /// The age `tech` is open to `p` from: its own, or earlier for a
    /// civilization that has it early.
    pub fn tech_age(&self, p: PlayerId, tech: TechId) -> Age {
        let normally = tech::info(tech).map_or(Age::Stone, |t| t.age);
        self.civ(p).map_or(normally, |c| c.tech_age(tech, normally))
    }

    /// Whether `p` could build a `kind` at all right now, wherever it went:
    /// the age, what it needs standing, and the cost. The panel greys a
    /// button with these words; [`Simulation::can_place`] adds the ground.
    pub fn can_build(&self, p: PlayerId, kind: KindId) -> Result<(), PlaceError> {
        let info = kinds::info(kind);
        if !info.buildable {
            return Err(PlaceError::NotBuildable);
        }
        if let Some(civ) = self.civ(p).filter(|c| !c.allows(kind)) {
            return Err(PlaceError::Denied { civ });
        }
        let Some(pl) = self.players.get(p as usize) else {
            return Err(PlaceError::Unaffordable);
        };
        if pl.age < info.age {
            return Err(PlaceError::AgeLocked { needs: info.age });
        }
        // As in the original, a second Town Center needs the Government
        // Centre (`docs/07` D22). A player with none, its town lost or a
        // scenario begun without one, may raise its first freely; a
        // foundation already laid counts as the first.
        if kind == kinds::TOWN_CENTER
            && self.owns_any(p, kinds::TOWN_CENTER)
            && !self.has_standing(p, kinds::GOVERNMENT_CENTRE)
        {
            return Err(PlaceError::NeedsGovernmentCentre);
        }
        if !pl.can_afford(&self.cost_of(p, kind)) {
            return Err(PlaceError::Unaffordable);
        }
        Ok(())
    }

    /// True if `p` has a building of `kind`, finished or a foundation,
    /// that is not falling.
    fn owns_any(&self, p: PlayerId, kind: KindId) -> bool {
        self.world.slots().any(|s| {
            let i = s.index();
            self.world.owner[i] == p && self.world.kind[i] == kind && self.world.dying[i] == 0
        })
    }

    /// True if `p` has a finished, standing building of `kind`.
    fn has_standing(&self, p: PlayerId, kind: KindId) -> bool {
        self.world.slots().any(|s| {
            let i = s.index();
            self.world.owner[i] == p
                && self.world.kind[i] == kind
                && self.world.construction[i].is_none()
                && self.world.dying[i] == 0
        })
    }

    /// Whether `p` could place `kind` anchored at `(x, y)` right now.
    pub fn can_place(&self, p: PlayerId, kind: KindId, x: i32, y: i32) -> Result<(), PlaceError> {
        self.can_build(p, kind)?;
        let info = kinds::info(kind);
        if kind == kinds::GATE {
            // A gate is set into a wall: onto one of the player's finished
            // segments, which it replaces, or onto clear ground.
            if self.wall_at(p, x, y).is_none()
                && !self.nav.footprint_clear(x, y, info.footprint as i32)
            {
                return Err(if self.nav.in_bounds(x, y) {
                    PlaceError::NeedsWall
                } else {
                    PlaceError::Blocked
                });
            }
        } else if info.naval {
            return self.shore_clear(x, y, info.footprint as i32);
        } else if !self.nav.footprint_clear(x, y, info.footprint as i32) {
            return Err(PlaceError::Blocked);
        }
        Ok(())
    }

    /// Whether `kind` could stand at `(x, y)` on the ground as it is,
    /// whoever's it is and whatever it costs: a building's footprint clear
    /// (on open water by a shore, for one of the water), a unit's tile open
    /// to it. For the scenario editor (`GD-CAMP-06`).
    pub fn site_clear(&self, kind: KindId, x: i32, y: i32) -> bool {
        let info = kinds::info(kind);
        match (info.mobile, info.naval) {
            (true, true) => self.water.passable(x, y),
            (true, false) => self.nav.passable(x, y),
            (false, true) => self.shore_clear(x, y, info.footprint as i32).is_ok(),
            (false, false) => self.nav.footprint_clear(x, y, info.footprint.max(1) as i32),
        }
    }

    /// Whether a building of the water may stand anchored at `(x, y)`:
    /// every tile of it open water, with open land beside it to build it
    /// from and open water beside it for its boats (`docs/07` D33).
    fn shore_clear(&self, x: i32, y: i32, fp: i32) -> Result<(), PlaceError> {
        if !self.water.footprint_clear(x, y, fp) {
            return Err(PlaceError::Blocked);
        }
        let ring = nav::footprint_ring(x, y, fp);
        let land = ring.iter().any(|&(tx, ty)| self.nav.passable(tx, ty));
        let water = ring.iter().any(|&(tx, ty)| self.water.passable(tx, ty));
        if land && water {
            Ok(())
        } else {
            Err(PlaceError::NeedsShore)
        }
    }

    /// `p`'s finished, standing wall segment on tile `(x, y)`, if any.
    fn wall_at(&self, p: PlayerId, x: i32, y: i32) -> Option<EntityId> {
        self.world.slots().find_map(|s| {
            let i = s.index();
            (self.world.owner[i] == p
                && kinds::is_wall(self.world.kind[i])
                && self.world.dying[i] == 0
                && self.world.construction[i].is_none()
                && nav::tile_of(self.world.pos[i]) == (x, y))
                .then(|| self.world.id_at(s))
        })
    }

    /// Whether `p` may queue a `kind` at `building` right now, and if not,
    /// why. The same check `Train` runs before paying, so a command panel
    /// can grey a button with the words the simulation would use.
    pub fn can_train(
        &self,
        p: PlayerId,
        building: EntityId,
        kind: KindId,
    ) -> Result<(), TrainError> {
        let u = kinds::info(kind);
        let home = u.trained_at.ok_or(TrainError::UnknownKind)?;
        let bs = self
            .owned_slot(building, p)
            .ok_or(TrainError::NotYourBuilding)?;
        let i = bs.index();
        if self.world.kind[i] != home {
            return Err(TrainError::WrongBuilding);
        }
        if self.world.construction[i].is_some() {
            return Err(TrainError::UnderConstruction);
        }
        if self.world.dying[i] > 0 {
            return Err(TrainError::Destroyed);
        }
        let player = self
            .players
            .get(p as usize)
            .ok_or(TrainError::NotYourBuilding)?;
        if let Some(civ) = self.civ(p).filter(|c| !c.allows(kind)) {
            return Err(TrainError::Denied { civ });
        }
        if player.age < u.age {
            return Err(TrainError::AgeLocked { needs: u.age });
        }
        if let Some(t) = tech::unlocked_by(kind) {
            if !player.has_researched(t.id) {
                return Err(TrainError::NeedsTech { tech: t.id });
            }
        }
        if let Some(t) = tech::upgrade_of(kind) {
            if player.has_researched(t.id) {
                let by = t.upgrades_line().map_or(kind, |(_, to)| to);
                return Err(TrainError::Superseded { by });
            }
        }
        if self.world.production[i]
            .as_ref()
            .is_some_and(|q| q.queue.len() >= QUEUE_LIMIT)
        {
            return Err(TrainError::QueueFull);
        }
        if !player.can_afford(&self.cost_of(p, kind)) {
            return Err(TrainError::Unaffordable);
        }
        Ok(())
    }

    /// The units a building of `kind` offers `p` today: its roster less
    /// the kinds a line upgrade has moved past. Age locks and unresearched
    /// upgrades are left in, greyed by [`Simulation::can_train`], so the
    /// panel shows what is coming.
    pub fn roster(&self, p: PlayerId, kind: KindId) -> Vec<KindId> {
        let researched = |t: TechId| {
            self.players
                .get(p as usize)
                .is_some_and(|pl| pl.has_researched(t))
        };
        let civ = self.civ(p);
        kinds::trained_at(kind)
            .filter(|u| !tech::upgrade_of(u.id).is_some_and(|t| researched(t.id)))
            .filter(|u| civ.is_none_or(|c| c.allows(u.id)))
            .map(|u| u.id)
            .collect()
    }

    /// Damage one live entity would do to another per hit, with both
    /// owners' technologies and the ground between them (`docs/02` §8).
    /// `None` if either is gone, the attacker cannot fight, or the target
    /// cannot be hit.
    pub fn damage_between(&self, attacker: EntityId, target: EntityId) -> Option<i32> {
        let a = self.world.slot(attacker)?.index();
        let t = self.world.slot(target)?.index();
        let (at, tt) = (
            nav::tile_of(self.world.pos[a]),
            nav::tile_of(self.world.pos[t]),
        );
        let elevation = combat::Elevation::between(
            self.map.elevation(at.0, at.1),
            self.map.elevation(tt.0, tt.1),
        );
        combat::between(
            kinds::info(self.world.kind[a]),
            &self.modifiers(self.world.owner[a]),
            kinds::info(self.world.kind[t]),
            &self.modifiers(self.world.owner[t]),
            elevation,
        )
    }

    /// Whether `p` could queue `tech` at `building` right now.
    ///
    /// The same check `Research` runs before paying, so a command panel can
    /// show why a button is grey with the words the simulation would use.
    pub fn can_research(
        &self,
        p: PlayerId,
        building: EntityId,
        id: TechId,
    ) -> Result<(), ResearchError> {
        let t = tech::info(id).ok_or(ResearchError::UnknownTech)?;
        let bs = self
            .owned_slot(building, p)
            .ok_or(ResearchError::NotYourBuilding)?;
        let i = bs.index();
        if self.world.kind[i] != t.building {
            return Err(ResearchError::WrongBuilding);
        }
        if self.world.construction[i].is_some() {
            return Err(ResearchError::UnderConstruction);
        }
        if self.world.dying[i] > 0 {
            return Err(ResearchError::Destroyed);
        }
        let player = self
            .players
            .get(p as usize)
            .ok_or(ResearchError::NotYourBuilding)?;
        if player.has_researched(id) {
            return Err(ResearchError::AlreadyResearched);
        }
        if let Some(civ) = self.civ(p).filter(|c| !c.allows_tech(id)) {
            return Err(ResearchError::Denied { civ });
        }
        // An age advance is researched from exactly the age before it; any
        // other technology from its age onward, or earlier for a
        // civilization that has it early.
        if t.advances_age().is_some() && player.age > t.age {
            return Err(ResearchError::AlreadyResearched);
        }
        let age = self.tech_age(p, id);
        if player.age < age {
            return Err(ResearchError::AgeLocked { needs: age });
        }
        for &r in t.requires {
            if !player.has_researched(r) {
                return Err(ResearchError::MissingPrerequisite { tech: r });
            }
        }
        if self.tech_queued(p, id) {
            return Err(ResearchError::AlreadyQueued);
        }
        if self.world.production[i]
            .as_ref()
            .is_some_and(|q| q.queue.len() >= QUEUE_LIMIT)
        {
            return Err(ResearchError::QueueFull);
        }
        if t.advances_age().is_some() {
            let have = self.age_buildings(p, player.age);
            if have < AGE_BUILDINGS_REQUIRED {
                return Err(ResearchError::NeedBuildings {
                    have,
                    need: AGE_BUILDINGS_REQUIRED,
                });
            }
        }
        if !player.can_afford(&t.cost) {
            return Err(ResearchError::Unaffordable);
        }
        Ok(())
    }

    /// Complete buildings of `p` from `age` that count toward advancing
    /// (`docs/02` §4: neither Houses, the Town Center nor Farms).
    pub fn age_buildings(&self, p: PlayerId, age: Age) -> usize {
        self.world
            .slots()
            .map(|s| s.index())
            .filter(|&i| {
                let k = self.world.kind[i];
                self.world.owner[i] == p
                    && self.world.construction[i].is_none()
                    && self.world.dying[i] == 0
                    && kinds::counts_for_age(k)
                    && kinds::info(k).age == age
            })
            .count()
    }

    /// True if `p` has `id` queued at any building.
    pub fn tech_queued(&self, p: PlayerId, id: TechId) -> bool {
        self.world.slots().any(|s| {
            let i = s.index();
            self.world.owner[i] == p
                && self.world.production[i]
                    .as_ref()
                    .is_some_and(|q| q.queue.iter().any(|q| q.item == Item::Tech(id)))
        })
    }

    /// A player's technology modifiers; the defaults for an owner the match
    /// does not have (Gaia, or a scenario's spare player).
    pub fn modifiers(&self, p: PlayerId) -> Modifiers {
        let mut m = self
            .players
            .get(p as usize)
            .map_or_else(Modifiers::default, |pl| pl.modifiers);
        if let Some(&bonus) = self.config.gather_bonus_pct.get(p as usize) {
            for r in m.gather_rate_pct.iter_mut() {
                *r += bonus;
            }
        }
        m
    }

    // ----- victory and defeat ----------------------------------------------

    /// True while a player is in the match (`docs/02` §10 `GD-WIN-01`):
    /// not resigned, and with a living unit or a finished building that
    /// can make one.
    pub fn standing(&self, p: PlayerId) -> bool {
        let Some(player) = self.players.get(p as usize) else {
            return false;
        };
        if player.resigned {
            return false;
        }
        self.world.slots().any(|s| {
            let i = s.index();
            if self.world.owner[i] != p || self.world.dying[i] > 0 {
                return false;
            }
            let k = self.world.kind[i];
            let info = kinds::info(k);
            info.mobile
                || (self.world.construction[i].is_none()
                    && (info.trains || k == kinds::TOWN_CENTER))
        })
    }

    /// The side that won: the last standing, or one whose Wonder or relics
    /// were held their ten minutes ([`Simulation::victory`]). `None` while
    /// it is undecided, and in a match with one side.
    pub fn winner(&self) -> Option<PlayerId> {
        self.victory().map(|(p, _)| p)
    }

    /// The last side standing, once every other side is out (`GD-WIN-01`).
    pub(crate) fn conquered(&self) -> Option<PlayerId> {
        if self.players.len() < 2 {
            return None;
        }
        let mut standing = (0..self.players.len() as PlayerId).filter(|&p| self.standing(p));
        let first = standing.next()?;
        standing.next().is_none().then_some(first)
    }

    /// True once the match is decided: a winner, or nobody left.
    pub fn over(&self) -> bool {
        if let Some(sc) = self.scenario() {
            if self.scenario_state.outcome.is_some() || !sc.skirmish_victories {
                return self.scenario_state.outcome.is_some();
            }
        }
        self.clocks.won.is_some()
            || self.players.len() >= 2
                && (0..self.players.len() as PlayerId)
                    .filter(|&p| self.standing(p))
                    .count()
                    <= 1
    }

    /// A side's score (`docs/02` §10): everything it has gathered plus
    /// the cost of everything it has standing, units and finished
    /// buildings. Decides a match at a time limit.
    pub fn score(&self, p: PlayerId) -> u64 {
        let Some(player) = self.players.get(p as usize) else {
            return 0;
        };
        let gathered: i64 = player.gathered.iter().map(|&v| i64::from(v)).sum();
        let standing: i64 = self
            .world
            .slots()
            .map(|s| s.index())
            .filter(|&i| {
                self.world.owner[i] == p
                    && self.world.dying[i] == 0
                    && self.world.construction[i].is_none()
            })
            .map(|i| {
                kinds::info(self.world.kind[i])
                    .cost
                    .iter()
                    .map(|&c| i64::from(c))
                    .sum::<i64>()
            })
            .sum();
        (gathered + standing).max(0) as u64
    }

    // ----- input -----------------------------------------------------------

    /// Issues a command at the current tick. Returns the tick it will run on.
    pub fn issue(&mut self, command: Command) -> u64 {
        self.issue_from(command, Source::Player)
    }

    /// [`Simulation::issue`], with who issued it. A computer opponent's
    /// commands go through here, so the replay records the difference and
    /// the path planner serves the player's requests first
    /// (`TA-PATH-06`).
    pub fn issue_from(&mut self, command: Command, via: Source) -> u64 {
        self.log.push((self.tick, command.clone()));
        self.log_sources.push(via);
        self.queue.schedule_from(self.tick, command, via)
    }

    /// Advances the match by one tick. Fixed system order, no exceptions.
    pub fn step(&mut self) {
        self.run_tick(None);
    }

    /// [`Simulation::step`] with a stopwatch: `clock` is read between the
    /// phases and the differences come back as [`Timings`]. The clock is
    /// the caller's, in whatever unit it likes (nanoseconds by convention),
    /// so this crate never touches wall time and the tick is the same tick
    /// either way. This is how the budget of `docs/04` §12 is measured.
    pub fn step_timed(&mut self, clock: &mut dyn FnMut() -> u64) -> Timings {
        self.run_tick(Some(clock))
    }

    fn run_tick(&mut self, clock: Option<&mut dyn FnMut() -> u64>) -> Timings {
        if !self.ledger.counting() {
            let held = self.held();
            self.ledger.begin(held);
        }
        self.scratch.stats = TickStats::default();
        self.events.clear();
        if self.last_alarm.len() != self.players.len() {
            self.last_alarm.resize(self.players.len(), 0);
        }
        if self.water.is_empty() {
            self.rebuild_water();
        }
        let mut t = Timings::default();
        let mut lap = Lap::start(clock);
        self.apply_commands();
        lap.mark(&mut t.commands);
        self.farms();
        self.gates();
        lap.mark(&mut t.orders);
        self.nav.refresh();
        self.water.refresh();
        lap.mark(&mut t.paths);
        self.orders();
        lap.mark(&mut t.orders);
        self.nav.refresh();
        self.water.refresh();
        self.plan_paths(false);
        self.plan_paths(true);
        lap.mark(&mut t.paths);
        self.wander();
        self.movement();
        self.separation();
        self.keep_off_blocked();
        self.carry_passengers();
        lap.mark(&mut t.movement);
        self.acquire();
        self.strike();
        self.heal();
        self.fly();
        self.deaths();
        lap.mark(&mut t.combat);
        self.construction();
        self.repairs();
        self.production();
        self.relic_gold();
        self.victory_clocks();
        self.scenario_tick();
        self.recount_population();
        lap.mark(&mut t.economy);
        self.fog_of_war_update();
        lap.mark(&mut t.fog);
        self.tick += 1;
        #[cfg(feature = "debug-checks")]
        // Failing loudly is the whole point of this build configuration; the
        // shipping build does not compile this line.
        #[allow(clippy::panic)]
        if let Err(v) = self.check() {
            panic!("invariant broken at tick {}: {v}", self.tick);
        }
        t
    }

    /// Canonical hash of everything that matters. Equal hashes on two
    /// machines at the same tick mean they are in the same world.
    pub fn state_hash(&self) -> u64 {
        let mut h = StateHasher::new();
        h.write_u64(self.tick);
        h.write(&self.config);
        h.write_u64(self.map_hash);
        h.write(&self.rng);
        for p in &self.players {
            h.write(p);
        }
        h.write(&self.nav);
        h.write(&self.world);
        h.write(&self.queue);
        h.write(&self.projectiles);
        for f in &self.fog {
            h.write(f);
        }
        // Only once a clock has run: a match without one hashes as it
        // always did.
        if !self.clocks.is_quiet() {
            h.write(&self.clocks);
        }
        if self.config.scenario.is_some() {
            h.write(&self.scenario_state);
        }
        h.finish()
    }

    /// Orders `units` to attack-move to `target`. The order keeps the point
    /// asked for; the trip goes to each unit's slot in the formation, or as
    /// near as it can get.
    pub(crate) fn order_attack_move(&mut self, units: Vec<Slot>, target: Vec2Fx) {
        let wanted = self.clamp_to_map(target);
        for units in self.by_element(units) {
            let (goals, pace, field) = self.group_goals(&units, target);
            for (slot, goal) in units.iter().zip(goals) {
                let i = slot.index();
                self.world.order[i] = Order::AttackMove { target: wanted };
                self.world.nav[i] =
                    Some(Nav::along(goal, Fx::from_ratio(15, 100), field).paced(pace));
            }
        }
    }

    /// Verifies every invariant the simulation is supposed to maintain.
    ///
    /// The structural invariants of the entity store, plus the ones that
    /// depend on the map and the players. Cheap enough to run every tick in
    /// tests; not run in shipping builds.
    ///
    /// Deliberately conservative: it asserts only what is genuinely always
    /// true. Two invariants that look obvious are *not* here, because both
    /// fire on legal states, and a checker that cries wolf is one people
    /// switch off:
    ///
    /// - `pop <= pop_cap` — destroying a house lowers the cap below the
    ///   population already alive.
    /// - "every owner is a real player" — [`kinds::GAIA`] owns the trees and
    ///   animals, and a `Spawn` command (a test and scenario facility) can
    ///   name a player the match does not have. `recount_population` skips
    ///   such owners on purpose, and every command from one is a no-op
    ///   because it owns nothing.
    pub fn check(&self) -> Result<(), Violation> {
        self.world.check().map_err(Violation::World)?;

        if let Some((resource, was, now)) = self.ledger.imbalance(&self.held()) {
            return Err(Violation::NotConserved { resource, was, now });
        }

        if self.world.len() as u32 > self.config.max_entities {
            return Err(Violation::OverEntityCap {
                live: self.world.len() as u32,
                cap: self.config.max_entities,
            });
        }

        let max_x = Fx::from_int(self.map.width());
        let max_y = Fx::from_int(self.map.height());
        let inside = |p: Vec2Fx| p.x >= Fx::ZERO && p.x < max_x && p.y >= Fx::ZERO && p.y < max_y;

        for slot in self.world.slots() {
            let i = slot.index();
            let s = i as u32;
            if !inside(self.world.pos[i]) {
                return Err(Violation::PositionOutOfMap {
                    slot: s,
                    pos: self.world.pos[i],
                });
            }
            if let Some(t) = self.world.move_target[i] {
                if !inside(t) {
                    return Err(Violation::TargetOutOfMap { slot: s, target: t });
                }
            }
            if self.world.health[i] < Fx::ZERO {
                return Err(Violation::NegativeHealth {
                    slot: s,
                    health: self.world.health[i],
                });
            }
            if self.world.resource[i] < 0 {
                return Err(Violation::NegativeResource {
                    slot: s,
                    amount: self.world.resource[i],
                });
            }
            if let Some((_, n)) = self.world.carry[i] {
                if n < 0 {
                    return Err(Violation::NegativeCarry { slot: s, amount: n });
                }
            }
            if self.world.facing[i] >= 8 {
                return Err(Violation::BadFacing {
                    slot: s,
                    facing: self.world.facing[i],
                });
            }
            if let Some(b) = self.world.inside[i] {
                // A relic is carried by a priest or held in a Temple of
                // its side's; a unit shelters in a building.
                let relic = self.world.kind[i] == kinds::RELIC;
                let ok = self.world.slot(b).is_some_and(|bs| {
                    let j = bs.index();
                    let theirs =
                        self.world.owner[j] == self.world.owner[i] && self.world.dying[j] == 0;
                    if relic {
                        theirs && matches!(self.world.kind[j], kinds::PRIEST | kinds::TEMPLE)
                    } else {
                        theirs
                            && kinds::info(self.world.kind[j]).garrison > 0
                            && kinds::info(self.world.kind[i]).mobile
                            && self.world.dying[i] == 0
                    }
                });
                if !ok {
                    return Err(Violation::BadGarrison { slot: s });
                }
            }
        }

        if self.fog.len() != self.players.len()
            || self
                .fog
                .iter()
                .any(|f| f.width() != self.map.width() || f.height() != self.map.height())
        {
            return Err(Violation::FogShape {
                fogs: self.fog.len(),
                players: self.players.len(),
            });
        }
        // The incremental fog agrees with a recount from the world: every
        // tile has exactly the observers the discs give it.
        if self.scratch.sight_valid {
            let (w, h) = (self.map.width(), self.map.height());
            let mut want = vec![vec![0u16; (w * h) as usize]; self.players.len()];
            for s in self.world.slots() {
                let i = s.index();
                let owner = self.world.owner[i] as usize;
                if owner >= want.len() || self.world.dying[i] > 0 || self.world.inside[i].is_some()
                {
                    continue;
                }
                let k = kinds::info(self.world.kind[i]);
                let (cx, cy) = nav::tile_of(self.world.pos[i]);
                let mut r = k.combat.line_of_sight + k.footprint as i32 / 2;
                if self.map.elevation(cx, cy) > 0 {
                    r += 1;
                }
                for (dx, dy) in fog::stamp(r) {
                    let (x, y) = (cx + dx, cy + dy);
                    if x >= 0 && y >= 0 && x < w && y < h {
                        want[owner][(y * w + x) as usize] += 1;
                    }
                }
            }
            for (player, f) in self.fog.iter().enumerate() {
                for y in 0..h {
                    for x in 0..w {
                        let (have, want) = (f.observers(x, y), want[player][(y * w + x) as usize]);
                        if have != want {
                            return Err(Violation::FogDrift {
                                player: player as u8,
                                tile: (x, y),
                                have,
                                want,
                            });
                        }
                    }
                }
            }
        }
        for (player, p) in self.players.iter().enumerate() {
            for (resource, &amount) in p.stockpile.iter().enumerate() {
                if amount < 0 {
                    return Err(Violation::NegativeStockpile {
                        player,
                        resource,
                        amount,
                    });
                }
            }
            for (resource, &amount) in p.gathered.iter().enumerate() {
                if amount < 0 {
                    return Err(Violation::NegativeGathered {
                        player,
                        resource,
                        amount,
                    });
                }
            }
            if p.pop_cap > self.config.pop_cap_max {
                return Err(Violation::PopCapAboveLimit {
                    player,
                    pop_cap: p.pop_cap,
                    limit: self.config.pop_cap_max,
                });
            }
        }
        Ok(())
    }

    /// Everything needed to reproduce this match up to the current tick.
    pub fn replay(&self) -> Replay {
        Replay {
            version: Replay::VERSION,
            seed: self.seed,
            config: self.config.clone(),
            ticks: self.tick,
            commands: self.log.clone(),
            // A match with no computer opponent records as it always has.
            sources: if self.log_sources.iter().all(|s| *s == Source::Player) {
                Vec::new()
            } else {
                self.log_sources.clone()
            },
        }
    }

    // ----- entity lifecycle -------------------------------------------------

    /// The water grid from the map and what stands in the water, for a
    /// match read from a save made before there were boats.
    fn rebuild_water(&mut self) {
        let mut water = NavGrid::water_from_map(&self.map);
        for slot in self.world.slots() {
            let i = slot.index();
            let info = kinds::info(self.world.kind[i]);
            if info.naval
                && info.footprint > 0
                && self.world.dying[i] == 0
                && self.world.inside[i].is_none()
            {
                let (ax, ay) = nav::anchor_tile(self.world.pos[i], info.footprint as i32);
                water.block_footprint(ax, ay, info.footprint as i32);
            }
        }
        water.refresh();
        self.water = water;
    }

    /// Where a boat trained at the building anchored at `(ax, ay)` comes
    /// out: the nearest open water beside it in the largest body of water
    /// there, so a cove shut off by the land is passed over for the sea.
    fn boat_exit(&self, ax: i32, ay: i32, fp: i32) -> Option<Tile> {
        let reach = fp / 2 + 3;
        let near: Vec<Tile> = (-reach..=reach)
            .flat_map(|dy| (-reach..=reach).map(move |dx| (ax + dx, ay + dy)))
            .filter(|&(x, y)| self.water.passable(x, y))
            .collect();
        let labels: std::collections::BTreeSet<u16> = near
            .iter()
            .map(|&(x, y)| self.water.component(x, y))
            .collect();
        let mut sizes: std::collections::BTreeMap<u16, u32> =
            labels.iter().map(|&l| (l, 0)).collect();
        if sizes.len() > 1 {
            for y in 0..self.water.height() {
                for x in 0..self.water.width() {
                    if let Some(n) = sizes.get_mut(&self.water.component(x, y)) {
                        *n += 1;
                    }
                }
            }
        }
        let sea = sizes
            .iter()
            .max_by_key(|(l, n)| (**n, core::cmp::Reverse(**l)))
            .map(|(l, _)| *l)?;
        near.into_iter()
            .filter(|&(x, y)| self.water.component(x, y) == sea)
            .min_by_key(|&(x, y)| ((x - ax).pow(2) + (y - ay).pow(2), y, x))
    }

    /// Whether the thing in slot `i` is of the water: a boat, a Dock, fish.
    pub(crate) fn naval(&self, i: usize) -> bool {
        kinds::info(self.world.kind[i]).naval
    }

    /// The grid the unit in slot `i` moves on: the water for a boat, the
    /// land for everything else.
    pub(crate) fn grid_of(&self, i: usize) -> &NavGrid {
        if self.naval(i) {
            &self.water
        } else {
            &self.nav
        }
    }

    /// The grid boats move on (`docs/07` D33).
    pub fn water_grid(&self) -> &NavGrid {
        &self.water
    }

    pub(crate) fn spawn(&mut self, kind: KindId, owner: PlayerId, pos: Vec2Fx) -> Option<EntityId> {
        if self.world.len() as u32 >= self.config.max_entities {
            return None;
        }
        let info = kinds::info(kind);
        let pos = self.clamp_to_map(pos);
        let resource = info.resource.map_or(0, |(_, amount)| amount);
        if let Some((r, amount)) = info.resource {
            self.ledger.made(r, amount);
        }
        let id = self.world.spawn_with_resource(
            kind,
            owner,
            pos,
            Fx::from_int(self.max_health_of(owner, kind)),
            resource,
        );
        if info.footprint > 0 {
            let (ax, ay) = nav::anchor_tile(pos, info.footprint as i32);
            self.nav.block_footprint(ax, ay, info.footprint as i32);
            if info.naval {
                // A Dock or fish stands in the water: in a boat's way too.
                self.water.block_footprint(ax, ay, info.footprint as i32);
            }
        }
        if !info.mobile {
            let fp = info.footprint as i32;
            let (ax, ay) = nav::anchor_tile(pos, fp);
            let (w, h) = (self.map.width(), self.map.height());
            self.scratch.place(ax, ay, fp, id.index(), w, h);
        }
        if info.trains {
            self.world.production[id.index()] = Some(Production::default());
        }
        Some(id)
    }

    pub(crate) fn remove(&mut self, id: EntityId) -> bool {
        let Some(slot) = self.world.slot(id) else {
            return false;
        };
        let i = slot.index();
        let info = kinds::info(self.world.kind[i]);
        if self.world.kind[i] == kinds::PRIEST {
            // A relic in hand stays on the map.
            self.drop_relics_of(id, self.world.pos[i]);
        }
        if info.mobile && info.garrison > 0 {
            // A transport scuttled takes everyone aboard with it.
            self.drown_passengers(slot);
        }
        if info.footprint > 0 && self.world.dying[i] == 0 && self.world.inside[i].is_none() {
            // A standing building goes: anyone inside steps out first, and
            // its footprint opens. Rubble opened its footprint when it fell.
            self.eject(slot);
            let (ax, ay) = nav::anchor_tile(self.world.pos[i], info.footprint as i32);
            self.nav.unblock_footprint(ax, ay, info.footprint as i32);
            if info.naval {
                self.water.unblock_footprint(ax, ay, info.footprint as i32);
                self.water.refresh();
            }
            // Relabel now, not at the end of the tick.
            //
            // `remove` is reachable from the middle of `orders()`, when a
            // villager exhausts a node. Every villager processed after it in
            // the same pass queries `NavGrid::connected` to approach its own
            // node — and those queries would read component labels from
            // before this tile opened up. In a debug build the assertion in
            // `component` catches it; in release it silently answers from
            // stale data, so a villager can decide a reachable node is
            // unreachable. `step` already refreshes after `orders` for
            // exactly this reason; the gap was queries *within* the pass.
            //
            // A relabel is a full BFS, but a node is removed once in its
            // life, so this costs a sweep per exhausted node rather than one
            // per tick.
            self.nav.refresh();
        }
        if self.world.construction[i].is_some() {
            let cost = self.cost_of(self.world.owner[i], self.world.kind[i]);
            if let Some(p) = self.players.get_mut(self.world.owner[i] as usize) {
                // Unfinished sites refund what has not been built yet.
                let done = self.world.construction[i]
                    .unwrap_or(0)
                    .min(info.build_work());
                let total = info.build_work().max(1);
                let back = cost.map(|c| c - c * done as i32 / total as i32);
                p.refund(&back);
                self.ledger.refunded(&back);
            }
        }
        if !info.mobile && self.world.inside[i].is_none() {
            let fp = info.footprint as i32;
            let (ax, ay) = nav::anchor_tile(self.world.pos[i], fp);
            let (w, h) = (self.map.width(), self.map.height());
            self.scratch.vacate(ax, ay, fp, i, w, h);
        }
        if self.world.kind[i] == kinds::FARM {
            // A farm gone takes its own switch with it.
            if let Some(pl) = self.players.get_mut(self.world.owner[i] as usize) {
                if let Ok(k) = pl.reseed_exceptions.binary_search(&id) {
                    pl.reseed_exceptions.remove(k);
                }
            }
        }
        // What was left on it, and what it carried, go with it.
        if let Some((r, _)) = info.resource {
            self.ledger.lost(r, self.world.resource[i]);
        }
        if let Some((r, n)) = self.world.carry[i] {
            self.ledger.lost(r, n);
        }
        self.world.despawn(id)
    }

    // ----- commands ---------------------------------------------------------

    fn apply_commands(&mut self) {
        for (cmd, via) in self.queue.drain_due_from(self.tick) {
            // A cheat code is the player's: a computer opponent's does
            // nothing (`GD-CHEAT-01`).
            if via == Source::Ai && matches!(cmd.kind, CommandKind::Cheat { .. }) {
                continue;
            }
            // A command that places or clears a building leaves the grid
            // dirty; the next one may ask it what is connected. Relabel
            // between them (free when nothing changed), so a move ordered
            // in the same tick as a placement sees the new footprint.
            self.nav.refresh();
            self.water.refresh();
            // Who last named a unit decides whose path request it makes:
            // the player's come first when the budget binds (`TA-PATH-06`).
            for id in cmd.kind.named() {
                if let Some(slot) = self.owned_slot(*id, cmd.player) {
                    self.world.priority[slot.index()] = via as u8;
                }
            }
            // A job given outright, or a stop, is the end of whatever was
            // queued for the unit (`UX-CMD-04`); only a waypoint adds.
            if cmd.kind.queueable() || matches!(cmd.kind, CommandKind::Stop { .. }) {
                for id in cmd.kind.named() {
                    if let Some(slot) = self.owned_mobile(*id, cmd.player) {
                        self.world.queue_mut(slot.index()).clear();
                    }
                }
            }
            self.apply(cmd);
        }
    }

    fn apply(&mut self, cmd: Command) {
        let p = cmd.player;
        // A side that has given up gives no more orders.
        if self.players.get(p as usize).is_some_and(|pl| pl.resigned) {
            return;
        }
        match cmd.kind {
            CommandKind::Resign => {
                if let Some(pl) = self.players.get_mut(p as usize) {
                    pl.resigned = true;
                }
            }
            CommandKind::Cheat { resource } => {
                if let Some(pl) = self.players.get_mut(p as usize) {
                    pl.stockpile[resource.index()] += crate::command::CHEAT_AMOUNT;
                    self.ledger.made(resource, crate::command::CHEAT_AMOUNT);
                }
            }
            CommandKind::Spawn { kind, pos } => {
                // A relic is nature's until a priest takes it up.
                let p = if kind == kinds::RELIC { GAIA } else { p };
                if let Some(id) = self.spawn(kind, p, pos) {
                    if kind == kinds::GATE {
                        // A spawned gate is a finished gate, and stands open.
                        let t = nav::tile_of(self.world.pos[id.index()]);
                        self.nav.unblock(t.0, t.1);
                    }
                }
            }
            CommandKind::Despawn { id } => {
                if self.owned_slot(id, p).is_some() {
                    self.remove(id);
                }
            }
            CommandKind::Move { ids, target } => {
                let units: Vec<Slot> = ids
                    .iter()
                    .filter_map(|&id| self.owned_mobile(id, p))
                    .collect();
                for units in self.by_element(units) {
                    let (goals, pace, field) = self.group_goals(&units, target);
                    for (slot, goal) in units.iter().zip(goals) {
                        let i = slot.index();
                        self.world.order[i] = Order::Move { target: goal };
                        self.world.nav[i] =
                            Some(Nav::along(goal, Fx::from_ratio(15, 100), field).paced(pace));
                    }
                }
            }
            CommandKind::Attack { ids, target } => {
                let Some(ts) = self.target_slot(target) else {
                    return;
                };
                let owner = self.world.owner[ts.index()];
                // Nature's are not attacked, except an animal that is food
                // (`GD-ECON-06`): a hunt, and a villager's ends in gathering.
                let hunt = owner == GAIA && kinds::huntable(self.world.kind[ts.index()]);
                if owner == p || (owner == GAIA && !hunt) {
                    return;
                }
                for id in ids {
                    if let Some(slot) = self.owned_mobile(id, p) {
                        let i = slot.index();
                        // A priest sent at an enemy unit converts it
                        // (`GD-PRIEST-01`); at anything else it stays put.
                        if self.world.kind[i] == kinds::PRIEST {
                            if self.convertible(target, p).is_some() {
                                self.begin_conversion(i, target);
                            }
                            continue;
                        }
                        if kinds::info(self.world.kind[i]).combat.attack == 0
                            || !self.reaches(i, ts.index())
                        {
                            continue;
                        }
                        let then = if hunt && self.world.kind[i] == kinds::VILLAGER {
                            Then::Hunt(target)
                        } else {
                            Then::Idle
                        };
                        self.engage(i, target, then, None);
                    }
                }
            }
            CommandKind::Relic { ids, target } => {
                for id in ids {
                    if let Some(slot) = self.owned_mobile(id, p) {
                        if self.world.kind[slot.index()] == kinds::PRIEST {
                            self.send_for_relic(slot.index(), target);
                        }
                    }
                }
            }
            CommandKind::AttackMove { ids, target } => {
                let units: Vec<Slot> = ids
                    .iter()
                    .filter_map(|&id| self.owned_mobile(id, p))
                    .collect();
                self.order_attack_move(units, target);
            }
            CommandKind::Patrol { ids, target } => {
                let units: Vec<Slot> = ids
                    .iter()
                    .filter_map(|&id| self.owned_mobile(id, p))
                    .collect();
                for units in self.by_element(units) {
                    let (goals, pace, field) = self.group_goals(&units, target);
                    for (slot, goal) in units.iter().zip(goals) {
                        let i = slot.index();
                        let from = self.world.pos[i];
                        self.world.order[i] = Order::Patrol {
                            from,
                            to: goal,
                            leg: 0,
                        };
                        self.world.nav[i] = Some(Nav::along(goal, Fx::HALF, field).paced(pace));
                    }
                }
            }
            CommandKind::SetStance { ids, stance } => {
                for id in ids {
                    if let Some(slot) = self.owned_mobile(id, p) {
                        let i = slot.index();
                        self.world.stance[i] = stance;
                        // A unit told to stand down drops a fight it picked
                        // itself; one it was ordered into it keeps.
                        if stance == Stance::Passive {
                            if let Order::Attack {
                                then,
                                leash: Some(_),
                                ..
                            } = self.world.order[i]
                            {
                                self.finish_fight(i, then);
                            }
                        }
                    }
                }
            }
            CommandKind::SetFormation { ids, formation } => {
                for id in ids {
                    if let Some(slot) = self.owned_mobile(id, p) {
                        self.world.formation[slot.index()] = formation;
                    }
                }
            }
            CommandKind::Garrison { ids, building } => {
                let Some(bs) = self.shelter_slot(building, p) else {
                    return;
                };
                // Boats board nothing and shelter nowhere.
                let boarding: Vec<Slot> = ids
                    .iter()
                    .filter_map(|&id| self.owned_mobile(id, p))
                    .filter(|s| !self.naval(s.index()) && s.index() != bs.index())
                    .collect();
                for slot in &boarding {
                    let i = slot.index();
                    self.world.order[i] = Order::Garrison { building };
                    self.world.nav[i] = None;
                    self.world.move_target[i] = None;
                }
                // A transport comes in to meet them (`GD-NAVAL-03`).
                if kinds::info(self.world.kind[bs.index()]).mobile && !boarding.is_empty() {
                    self.come_alongside(bs, &boarding);
                }
            }
            CommandKind::Trade { ids, dock } => {
                if self.market_for(dock, p).is_none() {
                    return;
                }
                for id in ids {
                    if let Some(slot) = self.owned_mobile(id, p) {
                        let i = slot.index();
                        if self.world.kind[i] == kinds::TRADE_BOAT {
                            self.world.order[i] = Order::Trade {
                                market: dock,
                                out: true,
                            };
                            self.world.nav[i] = None;
                        }
                    }
                }
            }
            CommandKind::Unload { ids, target } => {
                let at = self.clamp_to_map(target);
                for id in ids {
                    if let Some(slot) = self.owned_mobile(id, p) {
                        let i = slot.index();
                        if self.naval(i) && kinds::garrisons(self.world.kind[i]) {
                            self.world.order[i] = Order::Unload { at };
                            self.world.nav[i] = None;
                        }
                    }
                }
            }
            CommandKind::Ungarrison { building } => {
                if let Some(bs) = self.owned_slot(building, p) {
                    self.eject(bs);
                }
            }
            CommandKind::Stop { ids } => {
                for id in ids {
                    if let Some(slot) = self.owned_mobile(id, p) {
                        self.world.order[slot.index()] = Order::Idle;
                        self.world.nav[slot.index()] = None;
                    }
                }
            }
            CommandKind::Gather { ids, node } => {
                let Some(ns) = self.world.slot(node) else {
                    return;
                };
                let kind = self.world.kind[ns.index()];
                if !self.gatherable_by(ns.index(), p) {
                    return;
                }
                let resource = kinds::info(kind)
                    .resource
                    .map(|(r, _)| r)
                    .unwrap_or(Resource::Food);
                for id in ids {
                    // Fish are a boat's, and the land's nodes a villager's.
                    if let Some(slot) = self
                        .owned_gatherer(id, p)
                        .filter(|s| kinds::can_gather(self.world.kind[s.index()], kind))
                    {
                        let i = slot.index();
                        self.world.order[i] = Order::Gather {
                            node,
                            resource,
                            phase: GatherPhase::ToNode,
                        };
                        self.world.nav[i] = None;
                        self.world.work[i] = Fx::ZERO;
                    }
                }
            }
            CommandKind::Build { kind, x, y, ids } => {
                if self.can_place(p, kind, x, y).is_err() {
                    return;
                }
                let info = kinds::info(kind);
                if kind == kinds::GATE {
                    // The wall segment the gate replaces is taken down and
                    // its cost handed back.
                    if let Some(wall) = self.wall_at(p, x, y) {
                        let cost = self.cost_of(p, self.world.kind[wall.index()]);
                        self.remove(wall);
                        self.players[p as usize].refund(&cost);
                        self.ledger.refunded(&cost);
                    }
                }
                // Rubble under a new site is cleared away.
                let fp = nav::footprint_tiles(x, y, info.footprint as i32);
                let rubble: Vec<EntityId> = self
                    .world
                    .slots()
                    .filter(|s| {
                        let i = s.index();
                        self.world.dying[i] > 0
                            && !kinds::info(self.world.kind[i]).mobile
                            && self.footprint_of(i).iter().any(|t| fp.contains(t))
                    })
                    .map(|s| self.world.id_at(s))
                    .collect();
                for r in rubble {
                    self.remove(r);
                }
                let cost = self.cost_of(p, kind);
                self.players[p as usize].pay(&cost);
                self.ledger.spent(&cost);
                let pos = nav::building_centre(x, y, info.footprint as i32);
                let Some(site) = self.spawn(kind, p, pos) else {
                    self.players[p as usize].refund(&cost);
                    self.ledger.refunded(&cost);
                    return;
                };
                let i = site.index();
                self.world.construction[i] = Some(0);
                self.world.health[i] = Fx::ONE;
                // A farm is seeded when it is finished, not when it is pegged out.
                if let Some((r, _)) = info.resource {
                    self.ledger.lost(r, self.world.resource[i]);
                }
                self.world.resource[i] = 0;
                self.assign_builders(&ids, p, site);
            }
            CommandKind::Assist { ids, site } => {
                match self.owned_slot(site, p) {
                    Some(s) if self.world.construction[s.index()].is_some() => {}
                    _ => return,
                }
                self.assign_builders(&ids, p, site);
            }
            CommandKind::Queued(inner) => self.apply_queued(p, *inner),
            CommandKind::Repair { ids, building } => {
                match self.owned_slot(building, p) {
                    Some(s) if self.repairable(s.index()) => {}
                    _ => return,
                }
                for &id in &ids {
                    if let Some(slot) = self.owned_villager(id, p) {
                        let i = slot.index();
                        self.world.order[i] = Order::Repair {
                            building,
                            working: false,
                        };
                        self.world.nav[i] = None;
                    }
                }
            }
            CommandKind::Train { building, kind } => {
                if self.can_train(p, building, kind).is_err() {
                    return;
                }
                let Some(bs) = self.owned_slot(building, p) else {
                    return;
                };
                let i = bs.index();
                let cost = self.cost_of(p, kind);
                if !self.players[p as usize].pay(&cost) {
                    return;
                }
                self.ledger.spent(&cost);
                self.world.production[i]
                    .get_or_insert_with(Production::default)
                    .queue
                    .push(QueueItem::unit(kind));
            }
            CommandKind::CancelTrain { building } => {
                let Some(bs) = self.owned_slot(building, p) else {
                    return;
                };
                let i = bs.index();
                if let Some(q) = self.world.production[i].as_mut() {
                    if let Some(item) = q.queue.pop() {
                        let cost = match item.item {
                            Item::Unit(k) => self.cost_of(p, k),
                            Item::Tech(t) => tech::info(t).map_or([0; 4], |t| t.cost),
                        };
                        self.players[p as usize].refund(&cost);
                        self.ledger.refunded(&cost);
                    }
                }
            }
            CommandKind::Research { building, tech } => {
                if self.can_research(p, building, tech).is_err() {
                    return;
                }
                let Some(bs) = self.owned_slot(building, p) else {
                    return;
                };
                let Some(t) = tech::info(tech) else {
                    return;
                };
                if !self.players[p as usize].pay(&t.cost) {
                    return;
                }
                self.ledger.spent(&t.cost);
                self.world.production[bs.index()]
                    .get_or_insert_with(Production::default)
                    .queue
                    .push(QueueItem::tech(tech));
            }
            CommandKind::SetAutoReseed { enabled } => {
                if let Some(pl) = self.players.get_mut(p as usize) {
                    pl.set_auto_reseed(enabled);
                }
            }
            CommandKind::SetFarmReseed { farms, enabled } => {
                for farm in farms {
                    let own_farm = self
                        .owned_slot(farm, p)
                        .is_some_and(|s| self.world.kind[s.index()] == kinds::FARM);
                    if own_farm {
                        if let Some(pl) = self.players.get_mut(p as usize) {
                            pl.set_farm_reseed(farm, enabled);
                        }
                    }
                }
            }
            CommandKind::SetRally { building, rally } => {
                let Some(bs) = self.owned_slot(building, p) else {
                    return;
                };
                let i = bs.index();
                if kinds::info(self.world.kind[i]).trains {
                    self.world.production[i]
                        .get_or_insert_with(Production::default)
                        .rally = Some(rally);
                }
            }
        }
    }

    /// Where each unit of a group goes when sent to `target` together, at
    /// what pace, and the field they share. In a formation, the shape is
    /// laid out facing the way the group walks, each unit takes the slot
    /// on its own side, and the whole group holds its slowest member's
    /// speed (`UX-CMD-08`). With no formation, the group spreads over the
    /// nearest open tiles at its own pace.
    fn group_goals(&self, units: &[Slot], target: Vec2Fx) -> (Vec<Vec2Fx>, Fx, flow::FieldKey) {
        let target = self.clamp_to_map(target);
        let (tx, ty) = nav::tile_of(target);
        // One field for the whole group: every unit walks the same ground
        // to the same place and only parts at the end.
        let field = (tx, ty, 0);
        let formation = self.world.formation[units[0].index()];
        let n = units.len();
        let offsets = formation::offsets(formation, n);
        // A group is all of one element ([`Simulation::by_element`]).
        let grid = self.grid_of(units[0].index());
        if offsets.is_empty() || n == 1 {
            let spots = grid.spread(tx, ty, n, None);
            let goals = (0..n)
                .map(|k| match spots.get(k) {
                    Some(&t) if k == 0 && t == (tx, ty) => target,
                    Some(&t) => nav::centre(t),
                    None => target,
                })
                .collect();
            return (goals, Fx::MAX, field);
        }
        let positions: Vec<Vec2Fx> = units.iter().map(|s| self.world.pos[s.index()]).collect();
        let mut centroid = Vec2Fx::ZERO;
        for p in &positions {
            centroid += *p;
        }
        centroid = centroid.scale_ratio(Fx::ONE, Fx::from_int(n as i32));
        let dir = target - centroid;
        let slots = formation::place(target, dir, &offsets);
        let assigned = formation::assign(&positions, dir, slots.len());
        let goals = units
            .iter()
            .enumerate()
            .map(|(k, slot)| {
                let want = self.clamp_to_map(slots[assigned[k]]);
                let t = nav::tile_of(want);
                let from = self.standing_tile(slot.index());
                let ok = grid.passable(t.0, t.1) && from.is_none_or(|f| grid.connected(f, t));
                if ok {
                    want
                } else {
                    grid.nearest_passable(t.0, t.1, 6, from)
                        .map_or(want, nav::centre)
                }
            })
            .collect();
        let pace = units
            .iter()
            .map(|s| {
                let i = s.index();
                self.civ_speed(self.world.owner[i], self.world.kind[i])
            })
            .fold(Fx::MAX, Fx::min);
        (goals, pace, field)
    }

    /// A waypoint (`UX-CMD-04`). The command inside is applied as it would
    /// be given outright, which resolves it fully: the site placed and
    /// paid, each unit's slot in the formation and its trip worked out.
    /// A unit with nothing to do and nothing queued simply keeps what
    /// that set; a busy unit has what was set for it taken off again and
    /// put on its queue, and its current job and trip put back.
    fn apply_queued(&mut self, p: PlayerId, inner: CommandKind) {
        /// What a busy unit was doing, to put back.
        struct Kept {
            slot: usize,
            order: Order,
            nav: Option<Nav>,
            move_target: Option<Vec2Fx>,
            work: Fx,
        }
        let mut busy: Vec<Kept> = Vec::new();
        for &id in inner.named() {
            if let Some(slot) = self.owned_mobile(id, p) {
                let i = slot.index();
                if self.world.order[i] != Order::Idle || !self.world.queue_at(i).is_empty() {
                    busy.push(Kept {
                        slot: i,
                        order: self.world.order[i],
                        nav: self.world.nav[i].clone(),
                        move_target: self.world.move_target[i],
                        work: self.world.work[i],
                    });
                }
            }
        }
        self.apply(Command {
            player: p,
            kind: inner,
        });
        for kept in busy {
            let i = kept.slot;
            let set_order = self.world.order[i];
            let set_nav = self.world.nav[i].take();
            if set_order != kept.order || set_nav != kept.nav {
                self.world.queue_mut(i).push(Pending {
                    order: set_order,
                    nav: set_nav,
                });
            }
            self.world.order[i] = kept.order;
            self.world.nav[i] = kept.nav;
            self.world.move_target[i] = kept.move_target;
            self.world.work[i] = kept.work;
        }
    }

    /// Waypoints (`UX-CMD-04`): a unit that has finished its job takes the
    /// next one queued for it, at once, so nothing stands idle between
    /// two of them. A patrol starts from where the unit is now.
    fn advance_queues(&mut self) {
        for i in 0..self.world.capacity() {
            if !self.world.is_live(i)
                || self.world.order[i] != Order::Idle
                || self.world.dying[i] > 0
                || self.world.inside[i].is_some()
                || self.world.queue_at(i).is_empty()
            {
                continue;
            }
            let next = self.world.queue_mut(i).remove(0);
            let order = match next.order {
                Order::Patrol { to, leg, .. } => Order::Patrol {
                    from: self.world.pos[i],
                    to,
                    leg,
                },
                o => o,
            };
            self.world.order[i] = order;
            self.world.nav[i] = next.nav;
        }
    }

    fn assign_builders(&mut self, ids: &[EntityId], p: PlayerId, site: EntityId) {
        for &id in ids {
            if let Some(slot) = self.owned_villager(id, p) {
                let i = slot.index();
                self.world.order[i] = Order::Build {
                    site,
                    working: false,
                };
                self.world.nav[i] = None;
            }
        }
    }

    // ----- orders ------------------------------------------------------------

    fn orders(&mut self) {
        // Units, and the buildings that shoot: a tower holds an attack
        // order like anything else, and drops it the same way.
        let slots: Vec<Slot> = self
            .world
            .slots()
            .filter(|s| {
                let i = s.index();
                self.world.owner[i] != GAIA
                    && self.world.dying[i] == 0
                    && self.world.inside[i].is_none()
                    && (kinds::info(self.world.kind[i]).mobile
                        || matches!(self.world.order[i], Order::Attack { .. }))
            })
            .collect();
        for slot in slots {
            let i = slot.index();
            match self.world.order[i] {
                Order::Idle => {}
                Order::Attack {
                    target,
                    then,
                    leash,
                } => self.tick_attack(slot, target, then, leash),
                Order::AttackMove { target } => self.tick_attack_move(slot, target),
                Order::Patrol { from, to, leg } => self.tick_patrol(slot, from, to, leg),
                Order::Flee { target, into } => self.tick_flee(slot, target, into),
                Order::Garrison { building } => self.tick_garrison(slot, building),
                Order::Unload { at } => self.tick_unload(slot, at),
                Order::Trade { market, out } => self.tick_trade(slot, market, out),
                Order::Move { .. } => {
                    if self.nav_settled(i) {
                        self.world.nav[i] = None;
                        self.world.order[i] = Order::Idle;
                    }
                }
                Order::Gather {
                    node,
                    resource,
                    phase,
                } => self.tick_gather(slot, node, resource, phase),
                Order::Build { site, working } => self.tick_work(slot, site, working, Job::Build),
                Order::Repair { building, working } => {
                    self.tick_work(slot, building, working, Job::Repair)
                }
                Order::Convert { target, chant } => self.tick_convert(slot, target, chant),
                Order::Relic { relic, temple } => self.tick_relic(slot, relic, temple),
            }
        }
        self.advance_queues();
    }

    /// True once a walker has arrived or given up.
    fn nav_settled(&self, i: usize) -> bool {
        match &self.world.nav[i] {
            None => true,
            Some(n) => matches!(n.state, NavState::Arrived | NavState::Failed),
        }
    }

    pub(crate) fn nav_failed(&self, i: usize) -> bool {
        matches!(&self.world.nav[i], Some(n) if n.state == NavState::Failed)
    }

    fn tick_gather(&mut self, slot: Slot, node: EntityId, resource: Resource, phase: GatherPhase) {
        let i = slot.index();
        let me = self.world.owner[i];
        let node_slot = self.world.slot(node).filter(|s| {
            self.gatherable_by(s.index(), me)
                && kinds::can_gather(self.world.kind[i], self.world.kind[s.index()])
        });

        match phase {
            GatherPhase::ToNode => {
                let Some(ns) = node_slot else {
                    return self.gather_node_gone(slot, resource);
                };
                if self.nav_failed(i) {
                    self.world.nav[i] = None;
                    self.world.order[i] = Order::Idle;
                    return;
                }
                // In reach is in reach, even mid-walk: a villager pushed
                // off the exact tile it wanted by one already working
                // there starts work from where it stands.
                if !self.nav_settled(i) && !self.within_reach(i, ns) {
                    return;
                }
                self.world.nav[i] = None;
                if self.within_reach(i, ns) {
                    self.world.work[i] = Fx::ZERO;
                    self.world.order[i] = Order::Gather {
                        node,
                        resource,
                        phase: GatherPhase::Working,
                    };
                } else if let Some(goal) = self.approach(i, ns) {
                    let field = self.field_key_of(ns);
                    self.world.nav[i] = Some(Nav::along(goal, Fx::from_ratio(2, 10), field));
                } else {
                    // Walled in (a building went up against it, say): treat
                    // it as gone and look for another.
                    self.gather_node_gone(slot, resource);
                }
            }
            GatherPhase::Working => {
                let Some(ns) = node_slot else {
                    return self.gather_node_gone(slot, resource);
                };
                if !self.within(i, ns, REACH_SLACK) {
                    self.world.order[i] = Order::Gather {
                        node,
                        resource,
                        phase: GatherPhase::ToNode,
                    };
                    return;
                }
                let n = ns.index();
                self.world.facing[i] = (self.world.pos[n] - self.world.pos[i]).angle().facing8();
                // Switching resources drops the old load.
                if let Some((r, n)) = self.world.carry[i].filter(|&(r, _)| r != resource) {
                    self.ledger.lost(r, n);
                    self.world.carry[i] = None;
                }
                // The swing, for the ear: once every WORK_PERIOD ticks per
                // worker, staggered by slot (`TA-AUDIO-02`).
                if (self.tick + i as u64).is_multiple_of(WORK_PERIOD) {
                    let task = match resource {
                        Resource::Wood => Task::Chop,
                        Resource::Stone | Resource::Gold => Task::Mine,
                        Resource::Food if self.world.kind[n] == kinds::FARM => Task::Farm,
                        Resource::Food => Task::Forage,
                    };
                    self.events.push(Event::Work {
                        task,
                        owner: me,
                        pos: self.world.pos[i],
                    });
                }
                let modifiers = self.modifiers(me);
                // Meat off a carcass has its own, faster base.
                let base = if kinds::huntable(self.world.kind[n]) {
                    // A hunting civilization's hunters cut faster.
                    match self.civ(me).map_or(0, |c| c.hunting_pct()) {
                        0 => kinds::MEAT_GATHER_RATE,
                        pct => kinds::MEAT_GATHER_RATE
                            .mul_div(Fx::from_int(100 + pct), Fx::from_int(100)),
                    }
                } else {
                    resource.gather_rate()
                };
                let rate = modifiers.gather_rate_from(resource, base) / TICKS_PER_SECOND as i32;
                self.world.work[i] += rate;
                if self.world.work[i] < Fx::ONE {
                    return;
                }
                let capacity = (modifiers.carry_capacity() - kinds::CARRY_CAPACITY
                    + kinds::carry_base(self.world.kind[i]))
                .max(1);
                let carried = self.world.carry[i].map_or(0, |(_, a)| a);
                let take = self.world.work[i]
                    .floor()
                    .min(self.world.resource[n])
                    .min(capacity - carried)
                    .max(0);
                self.world.work[i] -= Fx::from_int(take);
                self.world.resource[n] -= take;
                let carried = carried + take;
                self.world.carry[i] = Some((resource, carried));
                // An exhausted node is gone; an exhausted farm stays, empty,
                // for `farms` to reseed when its owner can pay.
                if self.world.resource[n] <= 0 && self.world.kind[n] != kinds::FARM {
                    self.events.push(Event::Felled {
                        kind: self.world.kind[n],
                        pos: self.world.pos[n],
                        toward: self.world.pos[i],
                    });
                    self.remove(node);
                }
                if carried >= capacity {
                    self.go_dropoff(slot, node, resource, me);
                }
            }
            GatherPhase::ToDropoff { dropoff } => {
                let ds = self
                    .world
                    .slot(dropoff)
                    .filter(|s| self.is_dropoff_for(s.index(), i));
                let Some(ds) = ds else {
                    return self.go_dropoff(slot, node, resource, me);
                };
                if self.nav_failed(i) {
                    self.world.nav[i] = None;
                    self.world.order[i] = Order::Idle;
                    return;
                }
                if !self.nav_settled(i) && !self.within_reach(i, ds) {
                    return;
                }
                self.world.nav[i] = None;
                if self.within_reach(i, ds) {
                    // A side with no player has no stockpile: only an
                    // edited save or scenario makes one. It keeps the load,
                    // so the ledger still balances.
                    if me as usize >= self.players.len() {
                        return;
                    }
                    if let Some((r, amount)) = self.world.carry[i].take() {
                        self.players[me as usize].deposit(r, amount);
                        self.events.push(Event::Deposited {
                            owner: me,
                            resource: r,
                            amount,
                            pos: self.world.pos[i],
                        });
                    }
                    self.world.order[i] = Order::Gather {
                        node,
                        resource,
                        phase: GatherPhase::ToNode,
                    };
                } else if let Some(goal) = self.approach(i, ds) {
                    let field = self.field_key_of(ds);
                    self.world.nav[i] = Some(Nav::along(goal, Fx::from_ratio(2, 10), field));
                } else {
                    self.world.order[i] = Order::Idle;
                }
            }
        }
    }

    /// The node is gone: deliver what we carry, then find another of the
    /// same resource nearby, else idle.
    fn gather_node_gone(&mut self, slot: Slot, resource: Resource) {
        let i = slot.index();
        let me = self.world.owner[i];
        if self.world.carry[i].is_some_and(|(_, a)| a > 0) {
            if let Some(d) = self.nearest_dropoff(i, me) {
                // Keep a dead handle as the node; after depositing we retry the search.
                let node = self.world.id_at(slot);
                self.world.order[i] = Order::Gather {
                    node,
                    resource,
                    phase: GatherPhase::ToDropoff { dropoff: d },
                };
                self.world.nav[i] = None;
                return;
            }
        }
        match self.nearest_node(i, resource) {
            Some(node) => {
                self.world.order[i] = Order::Gather {
                    node,
                    resource,
                    phase: GatherPhase::ToNode,
                };
                self.world.nav[i] = None;
            }
            None => {
                self.world.order[i] = Order::Idle;
                self.world.nav[i] = None;
            }
        }
    }

    fn go_dropoff(&mut self, slot: Slot, node: EntityId, resource: Resource, me: PlayerId) {
        let i = slot.index();
        match self.nearest_dropoff(i, me) {
            Some(d) => {
                self.world.order[i] = Order::Gather {
                    node,
                    resource,
                    phase: GatherPhase::ToDropoff { dropoff: d },
                };
                self.world.nav[i] = None;
            }
            None => {
                self.world.order[i] = Order::Idle;
                self.world.nav[i] = None;
            }
        }
    }

    /// True if a villager of the owner's could repair building `i`: finished,
    /// standing, and short of its full health (`GD-BUILD-02`).
    pub fn repairable(&self, i: usize) -> bool {
        let k = kinds::info(self.world.kind[i]);
        !k.mobile
            && self.world.construction[i].is_none()
            && self.world.dying[i] == 0
            && self.world.health[i]
                < Fx::from_int(self.max_health_of(self.world.owner[i], self.world.kind[i]))
    }

    /// A villager walking up to a building of its side's and working at
    /// it: to a site to build it, or to a damaged building to repair it.
    /// The walk is the same; what makes the target valid differs.
    fn tick_work(&mut self, slot: Slot, target: EntityId, working: bool, job: Job) {
        let i = slot.index();
        let me = self.world.owner[i];
        let ss = self.world.slot(target).filter(|s| {
            let t = s.index();
            self.world.owner[t] == me
                && match job {
                    Job::Build => self.world.construction[t].is_some(),
                    Job::Repair => self.repairable(t),
                }
        });
        let Some(ss) = ss else {
            self.world.order[i] = Order::Idle;
            self.world.nav[i] = None;
            return;
        };
        if working {
            if self.within(i, ss, REACH_SLACK) {
                self.world.facing[i] = (self.world.pos[ss.index()] - self.world.pos[i])
                    .angle()
                    .facing8();
            } else {
                self.world.order[i] = job.order(target, false);
            }
            return;
        }
        if self.nav_failed(i) {
            self.world.nav[i] = None;
            self.world.order[i] = Order::Idle;
            return;
        }
        if !self.nav_settled(i) && !self.within_reach(i, ss) {
            return;
        }
        self.world.nav[i] = None;
        if self.within_reach(i, ss) {
            self.world.order[i] = job.order(target, true);
        } else if let Some(goal) = self.approach(i, ss) {
            let field = self.field_key_of(ss);
            self.world.nav[i] = Some(Nav::along(goal, Fx::from_ratio(2, 10), field));
        } else {
            self.world.order[i] = Order::Idle;
        }
    }

    /// The field key for walking up to an entity: its footprint, so every
    /// unit heading for the same building or node shares one field.
    pub(crate) fn field_key_of(&self, target: Slot) -> flow::FieldKey {
        let i = target.index();
        let fp = kinds::info(self.world.kind[i]).footprint;
        if fp == 0 {
            let t = nav::tile_of(self.world.pos[i]);
            (t.0, t.1, 0)
        } else {
            let (ax, ay) = nav::anchor_tile(self.world.pos[i], fp as i32);
            (ax, ay, fp)
        }
    }

    // ----- spatial helpers ---------------------------------------------------

    fn footprint_of(&self, slot: usize) -> Vec<Tile> {
        let fp = kinds::info(self.world.kind[slot]).footprint as i32;
        if fp == 0 {
            vec![nav::tile_of(self.world.pos[slot])]
        } else {
            let (ax, ay) = nav::anchor_tile(self.world.pos[slot], fp);
            nav::footprint_tiles(ax, ay, fp)
        }
    }

    /// True if unit `i` stands within [`REACH`] of any footprint tile of `target`.
    pub(crate) fn within_reach(&self, i: usize, target: Slot) -> bool {
        self.within(i, target, REACH)
    }

    /// True if unit `i` stands within `dist` of any footprint tile of `target`.
    pub(crate) fn within(&self, i: usize, target: Slot, dist: Fx) -> bool {
        let pos = self.world.pos[i];
        self.footprint_of(target.index())
            .into_iter()
            .any(|t| pos.distance(nav::centre(t)) <= dist)
    }

    /// True if the unit is standing still at a job and should not be shoved.
    fn anchored(&self, i: usize) -> bool {
        matches!(
            self.world.order[i],
            Order::Gather {
                phase: GatherPhase::Working,
                ..
            } | Order::Build { working: true, .. }
                | Order::Repair { working: true, .. }
        )
    }

    /// The tile a unit should stand on to work at `target`: the nearest
    /// reachable passable tile adjacent to its footprint, preferring one no
    /// other worker is already anchored on so a crowd spreads round a node.
    pub(crate) fn approach(&self, i: usize, target: Slot) -> Option<Vec2Fx> {
        let pos = self.world.pos[i];
        let from = self.standing_tile(i)?;
        let fp = self.footprint_of(target.index());
        let (min_x, max_x) = (fp.iter().map(|t| t.0).min()?, fp.iter().map(|t| t.0).max()?);
        let (min_y, max_y) = (fp.iter().map(|t| t.1).min()?, fp.iter().map(|t| t.1).max()?);
        let taken: Vec<Tile> = self
            .world
            .slots()
            .map(|s| s.index())
            .filter(|&j| j != i && self.anchored(j))
            .map(|j| nav::tile_of(self.world.pos[j]))
            .collect();
        let mut best: Option<(bool, u64, Tile)> = None;
        let grid = self.grid_of(i);
        for y in min_y - 1..=max_y + 1 {
            for x in min_x - 1..=max_x + 1 {
                let inside = x >= min_x && x <= max_x && y >= min_y && y <= max_y;
                if inside || !grid.passable(x, y) || !grid.connected(from, (x, y)) {
                    continue;
                }
                let occupied = taken.contains(&(x, y));
                let d = pos.distance_sq_raw(nav::centre((x, y)));
                let key = (occupied, d, (x, y));
                if best.is_none_or(|b| (key.0, key.1) < (b.0, b.1)) {
                    best = Some(key);
                }
            }
        }
        best.map(|(_, _, t)| nav::centre(t))
    }

    /// The passable tile a unit counts as standing on.
    pub(crate) fn standing_tile(&self, i: usize) -> Option<Tile> {
        let t = nav::tile_of(self.world.pos[i]);
        let grid = self.grid_of(i);
        if grid.passable(t.0, t.1) {
            Some(t)
        } else {
            grid.nearest_passable(t.0, t.1, 4, None)
        }
    }

    /// True if `p`'s villagers may gather from entity `n` right now: a
    /// static node with something left, not a site, and — for a farm —
    /// theirs. Gaia's nodes are everyone's; a farm is its owner's.
    pub(crate) fn gatherable_by(&self, n: usize, p: PlayerId) -> bool {
        let k = self.world.kind[n];
        // A node while it stands, or a carcass while it lies (`GD-ECON-06`).
        let node = kinds::gatherable(k) && self.world.dying[n] == 0;
        let carcass = kinds::huntable(k) && self.world.dying[n] > 0;
        (node || carcass)
            && self.world.resource[n] > 0
            && self.world.construction[n].is_none()
            && (k != kinds::FARM || self.world.owner[n] == p)
    }

    /// Reseeds every exhausted farm whose switch is on (its own, or its
    /// side's) and whose owner has the wood to pay for it. Runs before
    /// orders, so a villager working a farm that ran dry last tick finds it
    /// full again before it looks elsewhere.
    fn farms(&mut self) {
        let base = kinds::info(kinds::FARM)
            .resource
            .map_or(0, |(_, amount)| amount);
        for slot in self.world.slots().collect::<Vec<_>>() {
            let i = slot.index();
            if self.world.kind[i] != kinds::FARM
                || self.world.resource[i] > 0
                || self.world.construction[i].is_some()
                || self.world.dying[i] > 0
            {
                continue;
            }
            let farm = self.world.id_at(slot);
            let Some(p) = self.players.get_mut(self.world.owner[i] as usize) else {
                continue;
            };
            if !p.farm_reseeds(farm) || !p.pay(&kinds::FARM_RESEED_COST) {
                continue;
            }
            let seeded = p.modifiers.farm_yield(base);
            self.ledger.spent(&kinds::FARM_RESEED_COST);
            self.ledger
                .made(Resource::Food, seeded - self.world.resource[i]);
            self.world.resource[i] = seeded;
        }
    }

    /// Whether the gatherer in slot `i` may drop its load at `slot`: a
    /// finished drop-off of its side, of its element (a Dock for a boat,
    /// never for a villager).
    fn is_dropoff_for(&self, slot: usize, i: usize) -> bool {
        self.world.owner[slot] == self.world.owner[i]
            && kinds::info(self.world.kind[slot]).dropoff
            && self.naval(slot) == self.naval(i)
            && self.world.construction[slot].is_none()
            && self.world.dying[slot] == 0
    }

    fn nearest_dropoff(&self, i: usize, p: PlayerId) -> Option<EntityId> {
        debug_assert_eq!(self.world.owner[i], p);
        let pos = self.world.pos[i];
        self.world
            .slots()
            .filter(|s| self.is_dropoff_for(s.index(), i))
            .map(|s| (pos.distance_sq_raw(self.world.pos[s.index()]), s))
            .min_by_key(|&(d, s)| (d, s.index()))
            .map(|(_, s)| self.world.id_at(s))
    }

    /// The nearest node of `resource` within [`REPLACEMENT_RADIUS`] that the
    /// villager can stand beside. Candidates are checked nearest first, so
    /// the reachability test runs only until one passes.
    fn nearest_node(&self, i: usize, resource: Resource) -> Option<EntityId> {
        let pos = self.world.pos[i];
        let me = self.world.owner[i];
        let limit = REPLACEMENT_RADIUS.raw() as u64 * REPLACEMENT_RADIUS.raw() as u64;
        let mut candidates: Vec<(u64, Slot)> = self
            .world
            .slots()
            .filter(|s| {
                let k = self.world.kind[s.index()];
                self.gatherable_by(s.index(), me)
                    && kinds::can_gather(self.world.kind[i], k)
                    && kinds::info(k).resource.is_some_and(|(r, _)| r == resource)
            })
            .map(|s| (pos.distance_sq_raw(self.world.pos[s.index()]), s))
            .filter(|&(d, _)| d <= limit)
            .collect();
        candidates.sort_by_key(|&(d, s)| (d, s.index()));
        candidates
            .into_iter()
            .find(|&(_, s)| self.approach(i, s).is_some())
            .map(|(_, s)| self.world.id_at(s))
    }

    // ----- planning and movement ----------------------------------------------

    /// Gives every unit that needs a heading one, from the flow field for
    /// its destination. Per-unit A\* is gone: a field is built once per
    /// destination and shared, and a unit merely reads the way downhill from
    /// its tile and walks to the furthest point along it that it can see.
    /// Run once for the land and once for the water (`naval`), each over
    /// its own grid and its own fields.
    fn plan_paths(&mut self, naval: bool) {
        // The grid and the flow caches of this pass's element, borrowed
        // field by field so the world stays free to change.
        macro_rules! grid {
            () => {
                if naval {
                    &self.water
                } else {
                    &self.nav
                }
            };
        }
        macro_rules! flows {
            () => {
                if naval {
                    (
                        &mut self.scratch.water_fields,
                        &mut self.scratch.water_sectors,
                    )
                } else {
                    (&mut self.scratch.fields, &mut self.scratch.sectors)
                }
            };
        }
        let mut slots: Vec<Slot> = self
            .world
            .slots()
            .filter(|s| {
                matches!(&self.world.nav[s.index()], Some(n) if n.state == NavState::Planning)
                    && self.naval(s.index()) == naval
            })
            .collect();
        // The player's requests claim the destination budget before a
        // computer opponent's (`TA-PATH-06`); within a source, slot order.
        slots.sort_by_key(|s| (self.world.priority[s.index()], s.index()));
        let tick = self.tick;
        {
            let (fields, _) = flows!();
            fields.flooded = 0;
            fields.built = 0;
            fields.corridors = 0;
            fields.full = 0;
        }
        // First pass: settle what needs no field (a redirect, a straight
        // line), and group the rest by destination. The budget is in
        // destinations served this tick, in slot order, whatever the cache
        // holds — so the cache can never change what a unit does, only what
        // it costs.
        let mut groups: Vec<(flow::FieldKey, Vec<(usize, Tile)>)> = Vec::new();
        for slot in slots {
            let i = slot.index();
            let pos = self.world.pos[i];
            let Some(from) = self.standing_tile(i) else {
                self.fail_nav(i);
                continue;
            };
            let (mut goal, key, arrive) = match &self.world.nav[i] {
                Some(n) => (n.goal, n.field, n.arrive),
                None => continue,
            };
            // An unreachable goal becomes the nearest reachable tile.
            let gt = nav::tile_of(goal);
            if !grid!().passable(gt.0, gt.1) || !grid!().connected(from, gt) {
                match grid!().nearest_passable(gt.0, gt.1, 10, Some(from)) {
                    Some(t) => {
                        goal = nav::centre(t);
                        if let Some(n) = self.world.nav[i].as_mut() {
                            n.goal = goal;
                        }
                    }
                    None => {
                        self.fail_nav(i);
                        continue;
                    }
                }
            }
            // Close enough to see it: walk straight there.
            if pos.distance(goal) <= arrive || grid!().line_of_sight(pos, goal) {
                if let Some(n) = self.world.nav[i].as_mut() {
                    n.waypoints = vec![goal];
                    n.state = NavState::Walking;
                    n.best = Fx::MAX;
                    n.stalled = 0;
                }
                continue;
            }
            match groups.iter().position(|(k, _)| *k == key) {
                Some(g) => groups[g].1.push((i, from)),
                None if groups.len() >= DESTINATIONS_PER_TICK => {
                    self.scratch.stats.path_deferred += 1;
                }
                None => groups.push((key, vec![(i, from)])),
            }
        }
        // Second pass: one field per destination, every unit of the group
        // covered by it in one go, then a heading each.
        for (key, units) in groups {
            let froms: Vec<Tile> = units.iter().map(|&(_, f)| f).collect();
            {
                let (fields, sectors) = flows!();
                fields.reach_many(grid!(), sectors, key, &froms, tick);
            }
            for (i, from) in units {
                let pos = self.world.pos[i];
                let goal = match &self.world.nav[i] {
                    Some(n) => n.goal,
                    None => continue,
                };
                let gt = nav::tile_of(goal);
                self.scratch.stats.steers += 1;
                let heading = {
                    let (fields, sectors) = flows!();
                    fields
                        .reach(grid!(), sectors, key, from, tick)
                        .and_then(|f| flow::steer(f, grid!(), pos, LOOKAHEAD))
                };
                let heading = match heading {
                    Some(h) => Some(h),
                    // The field does not reach this tile, which happens when
                    // the shared destination is one thing and this unit's
                    // own goal another (a spread spot beside a Town Center,
                    // say). Fall back to the unit's own goal tile.
                    None if key != (gt.0, gt.1, 0) => {
                        let own = (gt.0, gt.1, 0);
                        self.scratch.stats.own_fallbacks += 1;
                        if let Some(n) = self.world.nav[i].as_mut() {
                            n.field = own;
                        }
                        let (fields, sectors) = flows!();
                        fields
                            .reach(grid!(), sectors, own, from, tick)
                            .and_then(|f| flow::steer(f, grid!(), pos, LOOKAHEAD))
                    }
                    None => None,
                };
                let Some(n) = self.world.nav[i].as_mut() else {
                    continue;
                };
                match heading {
                    Some(h) => {
                        n.waypoints = vec![h];
                        n.state = NavState::Walking;
                        n.best = Fx::MAX;
                        n.stalled = 0;
                        n.replans = n.replans.saturating_add(1);
                    }
                    None => {
                        // Standing on the destination ring already, or
                        // nothing reaches here: settle for where we are.
                        n.state = if pos.distance(goal) <= Fx::from_ratio(5, 2) {
                            NavState::Arrived
                        } else {
                            NavState::Failed
                        };
                        if n.state == NavState::Failed {
                            self.scratch.stats.path_failures += 1;
                        }
                    }
                }
            }
        }
        let (built, flooded, corridors, full, live) = {
            let (fields, _) = flows!();
            fields.evict(tick);
            (
                fields.built,
                fields.flooded,
                fields.corridors,
                fields.full,
                fields.len() as u32,
            )
        };
        let stats = &mut self.scratch.stats;
        stats.path_searches += built;
        stats.path_nodes += flooded;
        stats.corridors += corridors;
        stats.full_fields += full;
        if naval {
            stats.fields_live += live;
        } else {
            stats.fields_live = live;
        }
    }

    fn fail_nav(&mut self, i: usize) {
        if let Some(n) = self.world.nav[i].as_mut() {
            n.state = NavState::Failed;
        }
        self.scratch.stats.path_failures += 1;
    }

    /// Wild animals pick random nearby destinations.
    fn wander(&mut self) {
        if !self.config.wander {
            return;
        }
        let slots: Vec<Slot> = self
            .world
            .slots()
            .filter(|s| {
                self.world.owner[s.index()] == GAIA
                    && kinds::info(self.world.kind[s.index()]).mobile
            })
            .collect();
        for slot in slots {
            let i = slot.index();
            if self.world.move_target[i].is_some() || !self.rng.chance(1, 200) {
                continue;
            }
            let dx = self.rng.range_i32(-3, 4);
            let dy = self.rng.range_i32(-3, 4);
            let target = self.clamp_to_map(self.world.pos[i] + Vec2Fx::from_int(dx, dy));
            let t = nav::tile_of(target);
            if self.nav.passable(t.0, t.1) {
                self.world.move_target[i] = Some(target);
            }
        }
    }

    fn movement(&mut self) {
        // Something was built or cleared this tick: every walker checks
        // that its straight line is still open ([TA-PATH-02]).
        let land_changed = self.nav.generation() != self.nav_seen;
        self.nav_seen = self.nav.generation();
        let water_changed = self.water.generation() != self.water_seen;
        self.water_seen = self.water.generation();
        for slot in self.world.slots().collect::<Vec<_>>() {
            let i = slot.index();
            let info = kinds::info(self.world.kind[i]);
            if !info.mobile || self.world.dying[i] > 0 || self.world.inside[i].is_some() {
                continue;
            }
            let owner = self.world.owner[i];
            let base = self.civ_speed(owner, self.world.kind[i]);
            let per_second = match self.world.kind[i] {
                kinds::VILLAGER => {
                    let pct = self.modifiers(owner).villager_speed_pct;
                    if pct == 0 {
                        base
                    } else {
                        base.mul_div(Fx::from_int(100 + pct), Fx::from_int(100))
                    }
                }
                _ => base,
            };
            // A group in formation walks at its slowest member's pace.
            let per_second = match &self.world.nav[i] {
                Some(n) => per_second.min(n.pace),
                None => per_second,
            };
            let speed = per_second / TICKS_PER_SECOND as i32;
            let here = self.world.pos[i];
            let naval = info.naval;
            let grid_changed = if naval { water_changed } else { land_changed };

            // Animals: straight-line wander targets.
            if let Some(target) = self.world.move_target[i] {
                if here != target {
                    self.world.facing[i] = (target - here).angle().facing8();
                }
                let next = here.move_toward(target, speed);
                self.world.pos[i] = next;
                if next == target {
                    self.world.move_target[i] = None;
                }
                continue;
            }

            let Some(n) = self.world.nav[i].as_mut() else {
                continue;
            };
            if n.state != NavState::Walking {
                continue;
            }
            let Some(&w) = n.waypoints.first() else {
                n.state = NavState::Planning;
                continue;
            };
            let wt = nav::tile_of(w);
            let grid = if naval { &self.water } else { &self.nav };
            if !grid.passable(wt.0, wt.1) || (grid_changed && !grid.line_of_sight(here, w)) {
                // Something was built on the way: ask the field again. The
                // field itself is rebuilt from the changed tiles, so the new
                // heading routes around it ([TA-PATH-02]).
                n.waypoints.clear();
                n.state = NavState::Planning;
                continue;
            }
            if w != here {
                self.world.facing[i] = (w - here).angle().facing8();
            }
            let next = here.move_toward(w, speed);
            self.world.pos[i] = next;
            let to_goal = next.distance(n.goal);
            if to_goal <= n.arrive {
                n.state = NavState::Arrived;
                continue;
            }
            if next == w {
                // Reached the heading; the next one comes from the field.
                n.waypoints.clear();
                n.state = NavState::Planning;
                n.best = Fx::MAX;
                n.stalled = 0;
            } else if w != n.goal && next.distance(w) <= speed {
                // About to reach it: ask now, so there is no pause at the
                // tile centre next tick.
                n.state = NavState::Planning;
            }
            // Progress toward the heading, for stall detection; actual
            // movement, for giving up. A detour walks away from the goal
            // for a long time and is not a jam; standing still is.
            let to_waypoint = next.distance(w);
            if to_waypoint < n.best - Fx::from_ratio(1, 100) {
                n.best = to_waypoint;
                n.stalled = 0;
            } else {
                n.stalled += 1;
            }
            if to_goal < n.best_goal - Fx::from_ratio(1, 100) {
                n.best_goal = to_goal;
                n.anchor = next;
                n.no_progress = 0;
            } else {
                n.no_progress = n.no_progress.saturating_add(1);
            }
            if n.no_progress > GIVE_UP_TICKS {
                if next.distance(n.anchor) < Fx::from_int(2) {
                    // No closer to the goal for twenty seconds and still
                    // where it was: jammed behind something that is not
                    // moving.
                    // Near enough counts as there; otherwise this trip is
                    // over, and the order machine decides what to do next.
                    n.state = if to_goal <= Fx::from_ratio(5, 2) {
                        NavState::Arrived
                    } else {
                        NavState::Failed
                    };
                    if n.state == NavState::Failed {
                        self.scratch.stats.path_failures += 1;
                    }
                    continue;
                }
                // Moving, just not closer: a detour. Keep going.
                n.anchor = next;
                n.no_progress = 0;
            }
            if n.stalled > STALL_TICKS && n.state == NavState::Walking {
                n.stalled = 0;
                n.best = Fx::MAX;
                n.waypoints.clear();
                n.state = NavState::Planning;
            }
        }
    }

    /// Buckets every mobile unit that is up and out by the tile it stands
    /// on, into `scratch.head` and `scratch.next`, and returns them in slot
    /// order. The neighbour searches read it: separation, and a unit
    /// looking for the nearest enemy. It is built where it is used, since
    /// units move between the two.
    pub(crate) fn bucket_mobiles(&mut self) -> Vec<usize> {
        let w = self.nav.width();
        let h = self.nav.height();
        let cells = (w * h) as usize;
        let cap = self.world.capacity();
        self.scratch.head.clear();
        self.scratch.head.resize(cells, u32::MAX);
        self.scratch.next.clear();
        self.scratch.next.resize(cap, u32::MAX);

        let mobile: Vec<usize> = self
            .world
            .slots()
            .map(|s| s.index())
            .filter(|&i| {
                kinds::info(self.world.kind[i]).mobile
                    && self.world.dying[i] == 0
                    && self.world.inside[i].is_none()
            })
            .collect();
        for &i in &mobile {
            let t = nav::tile_of(self.world.pos[i]);
            if self.nav.in_bounds(t.0, t.1) {
                let c = (t.1 * w + t.0) as usize;
                self.scratch.next[i] = self.scratch.head[c];
                self.scratch.head[c] = i as u32;
            }
        }
        mobile
    }

    fn separation(&mut self) {
        let w = self.nav.width();
        let mobile = self.bucket_mobiles();

        let min_dist = UNIT_RADIUS * 2;
        let limit = min_dist.raw() as u64 * min_dist.raw() as u64;
        for &i in &mobile {
            let t = nav::tile_of(self.world.pos[i]);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (cx, cy) = (t.0 + dx, t.1 + dy);
                    if !self.nav.in_bounds(cx, cy) {
                        continue;
                    }
                    let mut j = self.scratch.head[(cy * w + cx) as usize];
                    while j != u32::MAX {
                        let ju = j as usize;
                        // A boat and a walker on the shore do not jostle:
                        // neither could stand where the other would push it.
                        if ju > i && self.naval(i) == self.naval(ju) {
                            let pi = self.world.pos[i];
                            let pj = self.world.pos[ju];
                            let dsq = pi.distance_sq_raw(pj);
                            if dsq < limit {
                                let delta = pj - pi;
                                let d = delta.length();
                                let dir = if d.is_zero() {
                                    // Coincident: separate along a fixed axis by slot parity.
                                    if i % 2 == 0 {
                                        Vec2Fx::new(Fx::ONE, Fx::ZERO)
                                    } else {
                                        Vec2Fx::new(Fx::ZERO, Fx::ONE)
                                    }
                                } else {
                                    delta.scale_ratio(Fx::ONE, d)
                                };
                                let overlap = min_dist - d;
                                let (wi, wj) = match (self.anchored(i), self.anchored(ju)) {
                                    (true, true) => {
                                        j = self.scratch.next[ju];
                                        continue;
                                    }
                                    (true, false) => (Fx::ZERO, Fx::ONE),
                                    (false, true) => (Fx::ONE, Fx::ZERO),
                                    (false, false) => {
                                        match (self.is_walking(i), self.is_walking(ju)) {
                                            (true, false) => {
                                                (Fx::from_ratio(1, 4), Fx::from_ratio(3, 4))
                                            }
                                            (false, true) => {
                                                (Fx::from_ratio(3, 4), Fx::from_ratio(1, 4))
                                            }
                                            _ => (Fx::HALF, Fx::HALF),
                                        }
                                    }
                                };
                                // Two walkers meeting head-on would push
                                // each other straight back along the line
                                // they walk and stand there for ever, each
                                // step undone by the push. They step aside
                                // instead, to opposite sides of their line,
                                // and pass.
                                let head_on = match (self.heading(i), self.heading(ju)) {
                                    (Some(hi), Some(hj)) => {
                                        hi.dot(delta) > Fx::ZERO && hj.dot(delta) < Fx::ZERO
                                    }
                                    _ => false,
                                };
                                let (ni, nj) = if head_on {
                                    let perp = Vec2Fx::new(Fx::ZERO - dir.y, dir.x);
                                    (pi + perp * (overlap * wi), pj - perp * (overlap * wj))
                                } else {
                                    (pi - dir * (overlap * wi), pj + dir * (overlap * wj))
                                };
                                let grid = self.grid_of(i);
                                let (oki, okj) = (
                                    grid.passable(ni.x.floor(), ni.y.floor()),
                                    grid.passable(nj.x.floor(), nj.y.floor()),
                                );
                                if oki {
                                    self.world.pos[i] = ni;
                                }
                                if okj {
                                    self.world.pos[ju] = nj;
                                }
                            }
                        }
                        j = self.scratch.next[ju];
                    }
                }
            }
        }
    }

    fn is_walking(&self, i: usize) -> bool {
        self.world.move_target[i].is_some()
            || matches!(&self.world.nav[i], Some(n) if n.state == NavState::Walking)
    }

    /// Where a walker is heading this tick, as the vector to its next
    /// waypoint; `None` for anything standing or waiting for a path.
    fn heading(&self, i: usize) -> Option<Vec2Fx> {
        let n = self.world.nav[i].as_ref()?;
        if n.state != NavState::Walking {
            return None;
        }
        let w = *n.waypoints.first()?;
        let h = w - self.world.pos[i];
        (h.x != Fx::ZERO || h.y != Fx::ZERO).then_some(h)
    }

    /// Anything standing where it cannot stand steps to the nearest open tile.
    fn keep_off_blocked(&mut self) {
        // Labels must be current: a site went up this tick.
        self.nav.refresh();
        self.water.refresh();
        for slot in self.world.slots().collect::<Vec<_>>() {
            let i = slot.index();
            if !kinds::info(self.world.kind[i]).mobile
                || self.world.dying[i] > 0
                || self.world.inside[i].is_some()
            {
                continue;
            }
            let pos = self.clamp_to_map(self.world.pos[i]);
            let t = nav::tile_of(pos);
            if self.grid_of(i).passable(t.0, t.1) {
                self.world.pos[i] = pos;
                continue;
            }
            if let Some(free) = self.grid_of(i).nearest_open(t.0, t.1, 6) {
                self.world.pos[i] = nav::centre(free);
                if let Some(n) = self.world.nav[i].as_mut() {
                    if n.state == NavState::Walking {
                        n.waypoints.clear();
                        n.state = NavState::Planning;
                    }
                }
            }
        }
    }

    // ----- buildings -----------------------------------------------------------

    fn construction(&mut self) {
        let sites: Vec<Slot> = self
            .world
            .slots()
            .filter(|s| self.world.construction[s.index()].is_some())
            .collect();
        if sites.is_empty() {
            return;
        }
        // Count working builders per site.
        let mut builders: Vec<(EntityId, usize)> =
            sites.iter().map(|s| (self.world.id_at(*s), 0)).collect();
        for s in self.world.slots() {
            if let Order::Build {
                site,
                working: true,
            } = self.world.order[s.index()]
            {
                if let Some(b) = builders.iter_mut().find(|(id, _)| *id == site) {
                    b.1 += 1;
                }
                // The hammer, for the ear (`TA-AUDIO-02`).
                if (self.tick + s.index() as u64).is_multiple_of(WORK_PERIOD) {
                    self.events.push(Event::Work {
                        task: Task::Build,
                        owner: self.world.owner[s.index()],
                        pos: self.world.pos[s.index()],
                    });
                }
            }
        }
        for (k, site) in sites.iter().enumerate() {
            let i = site.index();
            let n = builders[k].1.min(MAX_BUILDERS) as u32;
            if n == 0 {
                continue;
            }
            let info = kinds::info(self.world.kind[i]);
            let owner = self.world.owner[i];
            let modifiers = self.modifiers(owner);
            // Progress is in hundredths of a builder-tick, so a percentage
            // build-speed bonus applies without rounding to nothing.
            let total = info.build_work().max(1);
            let pace = (100 + modifiers.build_speed_pct).max(1) as u32;
            let done = (self.world.construction[i].unwrap_or(0) + n * pace).min(total);
            self.world.construction[i] = Some(done);
            let full = self.max_health_of(owner, self.world.kind[i]);
            self.world.health[i] =
                Fx::from_int((full as i64 * done as i64 / total as i64).max(1) as i32);
            if done >= total {
                self.world.construction[i] = None;
                self.world.health[i] = Fx::from_int(full);
                // Finished: whoever sees it remembers it built, not a site.
                self.scratch
                    .touched
                    .push(nav::anchor_tile(self.world.pos[i], info.footprint as i32));
                self.events.push(Event::Completed {
                    kind: self.world.kind[i],
                    owner,
                    pos: self.world.pos[i],
                });
                if let Some((r, base)) = info.resource {
                    // A finished farm is seeded for free; only reseeds cost.
                    let seeded = modifiers.farm_yield(base);
                    self.ledger.made(r, seeded - self.world.resource[i]);
                    self.world.resource[i] = seeded;
                }
                if self.world.kind[i] == kinds::GATE {
                    // A finished gate stands open; the gates pass shuts it
                    // when an enemy comes near.
                    let t = nav::tile_of(self.world.pos[i]);
                    self.nav.unblock(t.0, t.1);
                }
                let id = self.world.id_at(*site);
                for s in self.world.slots().collect::<Vec<_>>() {
                    if matches!(self.world.order[s.index()], Order::Build { site: b, .. } if b == id)
                    {
                        self.world.nav[s.index()] = None;
                        // On to the next site nearby, if there is one: a
                        // wall run is built segment by segment this way.
                        self.world.order[s.index()] = match self.next_site(s.index()) {
                            Some(next) => Order::Build {
                                site: next,
                                working: false,
                            },
                            None => Order::Idle,
                        };
                    }
                }
            }
        }
    }

    /// The nearest unfinished site of builder `i`'s owner within
    /// [`NEXT_SITE_RADIUS`], for carrying on after one is finished.
    fn next_site(&self, i: usize) -> Option<EntityId> {
        let me = self.world.owner[i];
        let pos = self.world.pos[i];
        let limit = NEXT_SITE_RADIUS.raw() as u64 * NEXT_SITE_RADIUS.raw() as u64;
        self.world
            .slots()
            .filter(|s| {
                let j = s.index();
                self.world.owner[j] == me
                    && self.world.construction[j].is_some()
                    && self.world.dying[j] == 0
            })
            .map(|s| (pos.distance_sq_raw(self.world.pos[s.index()]), s))
            .filter(|&(d, _)| d <= limit)
            .min_by_key(|&(d, s)| (d, s.index()))
            .map(|(_, s)| self.world.id_at(s))
    }

    fn production(&mut self) {
        let buildings: Vec<Slot> = self
            .world
            .slots()
            .filter(|s| {
                let i = s.index();
                self.world.production[i]
                    .as_ref()
                    .is_some_and(|p| !p.queue.is_empty())
                    && self.world.construction[i].is_none()
                    && self.world.dying[i] == 0
            })
            .collect();
        for slot in buildings {
            let i = slot.index();
            let owner = self.world.owner[i];
            let Some(head) = self.world.production[i]
                .as_ref()
                .and_then(|p| p.queue.first().copied())
            else {
                continue;
            };
            let total = match head.item {
                Item::Unit(k) => kinds::info(k).build_ticks(),
                Item::Tech(t) => tech::info(t).map_or(0, |t| t.ticks()),
            }
            .max(1);
            let progress = (head.progress + 1).min(total);
            if let Some(p) = self.world.production[i].as_mut() {
                p.queue[0].progress = progress;
            }
            if progress < total {
                continue;
            }
            let kind = match head.item {
                Item::Unit(k) => k,
                Item::Tech(t) => {
                    if let Some(p) = self.world.production[i].as_mut() {
                        p.queue.remove(0);
                    }
                    self.apply_tech(owner, t);
                    continue;
                }
            };
            let info = kinds::info(kind);
            // A building of a side with no player — only an edited save or
            // scenario makes one — has no population to add to: what it
            // finished waits at the door, paid for, as if housed out.
            let Some(player) = self.players.get(owner as usize) else {
                continue;
            };
            if player.pop + info.pop_cost > player.pop_cap {
                continue; // Housed out: wait at the door.
            }
            // Step out onto the nearest open tile beside the building: a
            // boat onto the water by its Dock.
            let fp = kinds::info(self.world.kind[i]).footprint as i32;
            let (ax, ay) = nav::anchor_tile(self.world.pos[i], fp);
            let exit = if info.naval {
                self.boat_exit(ax, ay, fp)
            } else {
                self.nav.nearest_passable(ax, ay + fp / 2 + 1, 4, None)
            };
            let Some(exit) = exit else {
                continue;
            };
            let rally = self.world.production[i].as_ref().and_then(|p| p.rally);
            let Some(unit) = self.spawn(kind, owner, nav::centre(exit)) else {
                // The entity store is full. Keep the paid, completed item
                // at the head until a slot opens or the player cancels it.
                continue;
            };
            if let Some(p) = self.world.production[i].as_mut() {
                p.queue.remove(0);
            }
            self.players[owner as usize].pop += info.pop_cost;
            self.events.push(Event::Trained {
                kind,
                owner,
                pos: nav::centre(exit),
                idle: matches!(rally, None | Some(Rally::None)),
            });
            self.apply_rally(unit, rally);
        }
    }

    /// A technology completes: record it and fold its effects into the
    /// player's modifiers. An age advance is just another effect.
    pub(crate) fn apply_tech(&mut self, owner: PlayerId, id: TechId) {
        let Some(t) = tech::info(id) else {
            return;
        };
        let Some(p) = self.players.get_mut(owner as usize) else {
            return;
        };
        p.mark_researched(id);
        self.events.push(Event::Researched { owner, tech: id });
        let mut upgrades = Vec::new();
        let mut advanced = false;
        for effect in t.effects {
            match *effect {
                Effect::AdvanceAge(age) => {
                    p.age = age;
                    advanced = true;
                }
                Effect::UpgradeLine(from, to) => upgrades.push((from, to)),
                other => fold_modifier(&mut p.modifiers, other),
            }
        }
        if advanced && (owner as usize) < MAX_PLAYERS {
            // Its buildings are seen in the new age from now on.
            self.scratch.aged |= 1 << owner;
        }
        for (from, to) in upgrades {
            self.upgrade_line(owner, from, to);
        }
    }

    /// A line upgrade lands: every unit of `from` the player owns becomes
    /// `to`, keeping its damage taken in hit points, and every `from`
    /// waiting in a queue becomes a `to` at the same progress.
    fn upgrade_line(&mut self, owner: PlayerId, from: KindId, to: KindId) {
        let delta = Fx::from_int(self.max_health_of(owner, to) - self.max_health_of(owner, from));
        let slots: Vec<Slot> = self.world.slots().collect();
        for slot in slots {
            let i = slot.index();
            if self.world.owner[i] != owner {
                continue;
            }
            if self.world.kind[i] == from {
                self.world.kind[i] = to;
                self.world.health[i] = (self.world.health[i] + delta).max(Fx::ONE);
            }
            if let Some(q) = self.world.production[i].as_mut() {
                for item in &mut q.queue {
                    if item.item == Item::Unit(from) {
                        item.item = Item::Unit(to);
                    }
                }
            }
        }
    }

    fn apply_rally(&mut self, unit: EntityId, rally: Option<Rally>) {
        let Some(slot) = self.world.slot(unit) else {
            return;
        };
        let i = slot.index();
        match rally {
            None | Some(Rally::None) => {}
            Some(Rally::Point(p)) => {
                let p = self.clamp_to_map(p);
                self.world.order[i] = Order::Move { target: p };
                self.world.nav[i] = Some(Nav::to(p, Fx::from_ratio(15, 100)));
            }
            Some(Rally::Entity(e)) => {
                let Some(es) = self.world.slot(e) else {
                    return;
                };
                let ek = self.world.kind[es.index()];
                if self.gatherable_by(es.index(), self.world.owner[i]) {
                    let resource = kinds::info(ek)
                        .resource
                        .map(|(r, _)| r)
                        .unwrap_or(Resource::Food);
                    self.world.order[i] = Order::Gather {
                        node: e,
                        resource,
                        phase: GatherPhase::ToNode,
                    };
                } else if self.world.construction[es.index()].is_some()
                    && self.world.owner[es.index()] == self.world.owner[i]
                {
                    self.world.order[i] = Order::Build {
                        site: e,
                        working: false,
                    };
                } else {
                    let p = self.world.pos[es.index()];
                    self.world.order[i] = Order::Move { target: p };
                    self.world.nav[i] = Some(Nav::to(p, Fx::from_ratio(15, 100)));
                }
            }
        }
    }

    /// Every player's sight, recomputed from where their units and
    /// buildings stand (`docs/04` §6 `fog_of_war_update`): the visibility
    /// counts are cleared and stamped afresh, which marks the tiles
    /// explored and drops what was remembered on them; then every static
    /// thing standing on a seen tile is remembered anew. Recomputing costs
    /// the sum of the sight discs, not the map (`docs/07` D23).
    /// The fog of war, kept incrementally (`docs/04` §12). A unit that has
    /// not moved costs nothing; one that has trades its old sight disc for
    /// its new one; and the memories are touched only where a tile came
    /// into view, where the thing standing on a tile changed, or where a
    /// side advanced an age. The result is, tile for tile and memory for
    /// memory, what recomputing everything from the world gives, which
    /// [`Simulation::check`] asserts and the corpus digests pin. A fresh
    /// match and a loaded save start from that recomputation.
    fn fog_of_war_update(&mut self) {
        let players = self.players.len();
        let (w, h) = (self.map.width(), self.map.height());
        let tiles = (w.max(0) * h.max(0)) as usize;
        if self.fog.len() != players || self.fog.iter().any(|f| f.width() != w || f.height() != h) {
            self.fog = (0..players).map(|_| Fog::new(w, h)).collect();
            self.scratch.sight_valid = false;
        }
        let Simulation {
            fog,
            world,
            map,
            scratch,
            players: sides,
            ..
        } = self;
        let Scratch {
            stamps,
            sight,
            sight_valid,
            cover,
            fresh,
            touched,
            aged,
            ..
        } = scratch;
        let capacity = world.capacity();
        if !*sight_valid || cover.len() != tiles || fresh.len() != players {
            // From the world: every disc is stamped this tick and every
            // seen tile comes up fresh, so what was noted during the tick
            // is moot.
            for f in fog.iter_mut() {
                f.clear_visible();
            }
            sight.clear();
            sight.resize(capacity, Sight::NONE);
            cover.clear();
            cover.resize(tiles, u32::MAX);
            for s in world.slots() {
                let i = s.index();
                let k = kinds::info(world.kind[i]);
                // A relic in hand or in a Temple stands nowhere.
                if k.mobile || world.inside[i].is_some() {
                    continue;
                }
                let fp = k.footprint as i32;
                let (ax, ay) = nav::anchor_tile(world.pos[i], fp);
                for (x, y) in nav::footprint_tiles(ax, ay, fp) {
                    if x >= 0 && y >= 0 && x < w && y < h {
                        cover[(y * w + x) as usize] = i as u32;
                    }
                }
            }
            fresh.clear();
            fresh.resize(players, vec![0u64; tiles.div_ceil(64)]);
            touched.clear();
            *aged = 0;
            *sight_valid = true;
        } else {
            sight.resize(capacity, Sight::NONE);
            for words in fresh.iter_mut() {
                words.fill(0);
            }
        }

        // The discs, for what changed since last tick.
        for (i, stamped) in sight.iter_mut().enumerate() {
            let now = if world.is_live(i) {
                let owner = world.owner[i] as usize;
                if owner >= players || world.dying[i] > 0 || world.inside[i].is_some() {
                    Sight::NONE
                } else {
                    let k = kinds::info(world.kind[i]);
                    let (x, y) = nav::tile_of(world.pos[i]);
                    // A building sees from its edge; high ground sees a
                    // tile further.
                    let mut r = k.combat.line_of_sight + k.footprint as i32 / 2;
                    if map.elevation(x, y) > 0 {
                        r += 1;
                    }
                    Sight {
                        owner: owner as u8,
                        x,
                        y,
                        r: r.clamp(0, fog::MAX_SIGHT) as u8,
                    }
                }
            } else {
                Sight::NONE
            };
            let was = *stamped;
            if now == was {
                continue;
            }
            if was != Sight::NONE {
                let f = &mut fog[was.owner as usize];
                for &(dx, dy) in stamp_of(stamps, was.r as i32) {
                    f.unsee(was.x + dx, was.y + dy);
                }
            }
            if now != Sight::NONE {
                let f = &mut fog[now.owner as usize];
                let words = &mut fresh[now.owner as usize];
                for &(dx, dy) in stamp_of(stamps, now.r as i32) {
                    let (x, y) = (now.x + dx, now.y + dy);
                    if f.see(x, y) {
                        let t = (y * w + x) as usize;
                        words[t / 64] |= 1u64 << (t % 64);
                    }
                }
            }
            *stamped = now;
        }

        // The memories. What stands on a tile is remembered at its anchor
        // by every side that sees any tile of it, as it is now; a side
        // that sees the anchor of nothing remembers nothing there.
        let standing = |i: usize| {
            world.is_live(i)
                && !kinds::info(world.kind[i]).mobile
                && world.dying[i] == 0
                && world.inside[i].is_none()
        };
        let memory_of = |i: usize| Memory {
            id: world.id_at(Slot::new(i)),
            kind: world.kind[i],
            owner: world.owner[i],
            age: sides
                .get(world.owner[i] as usize)
                .map_or(0, |p| p.age.index() as u8),
            site: world.construction[i].is_some(),
        };
        let anchor_of = |i: usize| {
            let fp = kinds::info(world.kind[i]).footprint as i32;
            (nav::anchor_tile(world.pos[i], fp), fp)
        };
        // Tiles that came into view.
        for (p, words) in fresh.iter().enumerate() {
            for (wi, &word) in words.iter().enumerate() {
                let mut bits = word;
                while bits != 0 {
                    let t = wi * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let c = cover[t];
                    if c == u32::MAX || !standing(c as usize) {
                        continue;
                    }
                    let ((ax, ay), _) = anchor_of(c as usize);
                    fog[p].remember(ax, ay, memory_of(c as usize));
                }
            }
        }
        // Anchors where something was placed, finished, felled or
        // destroyed this tick.
        for &(ax, ay) in touched.iter() {
            let c = if ax >= 0 && ay >= 0 && ax < w && ay < h {
                cover[(ay * w + ax) as usize]
            } else {
                u32::MAX
            };
            let there = (c != u32::MAX && standing(c as usize))
                .then(|| anchor_of(c as usize))
                .filter(|(a, _)| *a == (ax, ay));
            match there {
                Some((_, fp)) => {
                    let m = memory_of(c as usize);
                    let footprint = nav::footprint_tiles(ax, ay, fp);
                    for f in fog.iter_mut() {
                        if footprint.iter().any(|t| f.visible(t.0, t.1)) {
                            f.remember(ax, ay, m);
                        }
                    }
                }
                None => {
                    for f in fog.iter_mut() {
                        if f.visible(ax, ay) {
                            f.forget(ax, ay);
                        }
                    }
                }
            }
        }
        touched.clear();
        // Sides that advanced.
        if *aged != 0 {
            for s in world.slots() {
                let i = s.index();
                let owner = world.owner[i] as usize;
                if owner >= MAX_PLAYERS || *aged & (1 << owner) == 0 || !standing(i) {
                    continue;
                }
                let ((ax, ay), fp) = anchor_of(i);
                let m = memory_of(i);
                let footprint = nav::footprint_tiles(ax, ay, fp);
                for f in fog.iter_mut() {
                    if footprint.iter().any(|t| f.visible(t.0, t.1)) {
                        f.remember(ax, ay, m);
                    }
                }
            }
            *aged = 0;
        }
    }

    /// Repairs (`GD-BUILD-02`): villagers working at a finished, damaged
    /// building of their side's bring it back to full health at build
    /// speed, as many of them counting as of builders. The repair is paid
    /// when it starts, half the building's cost in proportion to the damage
    /// at that moment, and does not start if the side cannot pay; the
    /// building's `work` holds the paid mark for as long as someone is at
    /// it, so a repair interrupted and taken up again is paid again for
    /// what remains.
    fn repairs(&mut self) {
        let mut at_work: Vec<(EntityId, u32)> = Vec::new();
        for s in self.world.slots() {
            let i = s.index();
            if let Order::Repair {
                building,
                working: true,
            } = self.world.order[i]
            {
                match at_work.iter_mut().find(|(b, _)| *b == building) {
                    Some(entry) => entry.1 += 1,
                    None => at_work.push((building, 1)),
                }
                // The hammer, for the ear (`TA-AUDIO-02`).
                if (self.tick + i as u64).is_multiple_of(WORK_PERIOD) {
                    self.events.push(Event::Work {
                        task: Task::Build,
                        owner: self.world.owner[i],
                        pos: self.world.pos[i],
                    });
                }
            }
        }
        // A paid mark on a building nobody is at any more lapses.
        let lapsed: Vec<usize> = self
            .world
            .slots()
            .map(|s| s.index())
            .filter(|&i| {
                self.world.work[i] != Fx::ZERO
                    && !kinds::info(self.world.kind[i]).mobile
                    && !at_work
                        .iter()
                        .any(|(b, _)| *b == self.world.id_at(Slot::new(i)))
            })
            .collect();
        for i in lapsed {
            self.world.work[i] = Fx::ZERO;
        }
        for (building, n) in at_work {
            let Some(bs) = self.world.slot(building) else {
                continue;
            };
            let i = bs.index();
            let info = kinds::info(self.world.kind[i]);
            let owner = self.world.owner[i];
            let full = self.max_health_of(owner, self.world.kind[i]);
            let max = Fx::from_int(full);
            if self.world.work[i] == Fx::ZERO {
                let cost = self.cost_of(owner, self.world.kind[i]);
                let due = repair_due(&cost, max - self.world.health[i], full);
                let paid = self
                    .players
                    .get_mut(owner as usize)
                    .is_some_and(|p| p.pay(&due));
                if paid {
                    self.ledger.spent(&due);
                }
                if !paid {
                    // Cannot afford it: the repairers stand down.
                    self.stop_repairers(building);
                    continue;
                }
                self.world.work[i] = Fx::ONE;
            }
            let modifiers = self.modifiers(owner);
            let pace = (100 + modifiers.build_speed_pct).max(1) as u32;
            let total = info.build_work().max(1);
            let gain =
                max * Fx::from_ratio((n.min(MAX_BUILDERS as u32) * pace) as i32, total as i32);
            let health = (self.world.health[i] + gain).min(max);
            self.world.health[i] = health;
            if health >= max {
                self.world.work[i] = Fx::ZERO;
                self.stop_repairers(building);
            }
        }
    }

    /// Everyone repairing `building` goes idle.
    fn stop_repairers(&mut self, building: EntityId) {
        for s in self.world.slots().collect::<Vec<_>>() {
            let j = s.index();
            if matches!(self.world.order[j], Order::Repair { building: b, .. } if b == building) {
                self.world.order[j] = Order::Idle;
                self.world.nav[j] = None;
            }
        }
    }

    pub(crate) fn recount_population(&mut self) {
        for p in &mut self.players {
            p.pop = 0;
            p.pop_cap = 0;
        }
        for s in self.world.slots() {
            let i = s.index();
            let owner = self.world.owner[i] as usize;
            if owner >= self.players.len() {
                continue;
            }
            let info = kinds::info(self.world.kind[i]);
            if self.world.dying[i] > 0 {
                continue;
            }
            if info.mobile {
                self.players[owner].pop += info.pop_cost;
            } else if self.world.construction[i].is_none() {
                self.players[owner].pop_cap += info.pop_provided;
            }
        }
        let cap = self.config.pop_cap_max;
        for p in &mut self.players {
            p.pop_cap = p.pop_cap.min(cap);
        }
    }

    // ----- helpers --------------------------------------------------------------

    fn owned_slot(&self, id: EntityId, player: PlayerId) -> Option<Slot> {
        let slot = self.world.slot(id)?;
        (self.world.owner[slot.index()] == player).then_some(slot)
    }

    fn owned_mobile(&self, id: EntityId, player: PlayerId) -> Option<Slot> {
        self.owned_slot(id, player).filter(|s| {
            kinds::info(self.world.kind[s.index()]).mobile
                && self.world.dying[s.index()] == 0
                && self.world.inside[s.index()].is_none()
        })
    }

    fn owned_villager(&self, id: EntityId, player: PlayerId) -> Option<Slot> {
        self.owned_slot(id, player)
            .filter(|s| self.world.kind[s.index()] == kinds::VILLAGER)
    }

    /// The player's gatherer: a villager or a fishing boat.
    fn owned_gatherer(&self, id: EntityId, player: PlayerId) -> Option<Slot> {
        self.owned_slot(id, player)
            .filter(|s| kinds::gathers(self.world.kind[s.index()]))
    }

    /// `units` parted by element, the land's first and then the water's,
    /// each in the order given and none empty: a group ordered somewhere
    /// moves as two, each on its own grid.
    fn by_element(&self, units: Vec<Slot>) -> Vec<Vec<Slot>> {
        let (water, land): (Vec<Slot>, Vec<Slot>) =
            units.into_iter().partition(|s| self.naval(s.index()));
        [land, water]
            .into_iter()
            .filter(|g| !g.is_empty())
            .collect()
    }

    pub(crate) fn clamp_to_map(&self, p: Vec2Fx) -> Vec2Fx {
        let max_x = Fx::from_int(self.map.width()) - Fx::EPSILON;
        let max_y = Fx::from_int(self.map.height()) - Fx::EPSILON;
        Vec2Fx::new(p.x.clamp(Fx::ZERO, max_x), p.y.clamp(Fx::ZERO, max_y))
    }
}

/// A simulation invariant that does not hold. See [`Simulation::check`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Violation {
    /// The entity store itself is inconsistent.
    World(WorldViolation),
    /// More live entities than `max_entities` allows.
    OverEntityCap {
        /// How many are live.
        live: u32,
        /// The configured cap.
        cap: u32,
    },
    /// A live entity is outside the map.
    PositionOutOfMap {
        /// Which slot.
        slot: u32,
        /// Its position.
        pos: Vec2Fx,
    },
    /// A move order points outside the map.
    TargetOutOfMap {
        /// Which slot.
        slot: u32,
        /// The target.
        target: Vec2Fx,
    },
    /// A live entity has negative health.
    NegativeHealth {
        /// Which slot.
        slot: u32,
        /// Its health.
        health: Fx,
    },
    /// A resource node holds a negative amount.
    NegativeResource {
        /// Which slot.
        slot: u32,
        /// The amount.
        amount: i32,
    },
    /// A villager carries a negative amount.
    NegativeCarry {
        /// Which slot.
        slot: u32,
        /// The amount.
        amount: i32,
    },
    /// A facing is outside `0..8`.
    BadFacing {
        /// Which slot.
        slot: u32,
        /// The value.
        facing: u8,
    },
    /// A stockpile went negative, so something was spent that was not there.
    NegativeStockpile {
        /// Which player.
        player: usize,
        /// Which resource index.
        resource: usize,
        /// The amount.
        amount: i32,
    },
    /// A running gathered total went backwards.
    NegativeGathered {
        /// Which player.
        player: usize,
        /// Which resource index.
        resource: usize,
        /// The amount.
        amount: i32,
    },
    /// A player's population headroom exceeds the match limit.
    PopCapAboveLimit {
        /// Which player.
        player: usize,
        /// Their cap.
        pop_cap: u32,
        /// The match limit.
        limit: u32,
    },
    /// A unit is inside a building that is gone, rubble, someone else's or
    /// not built to hold it, or is itself a corpse.
    BadGarrison {
        /// Which slot.
        slot: u32,
    },
    /// The fog grids do not match the players or the map.
    FogShape {
        /// How many fogs there are.
        fogs: usize,
        /// How many players.
        players: usize,
    },
    /// A resource was made or lost by something other than the flows the
    /// rules mean (`docs/09` §5, [`crate::ledger`]).
    NotConserved {
        /// Which resource.
        resource: crate::kinds::Resource,
        /// Held plus spent plus lost less made, when counting began.
        was: i64,
        /// The same now.
        now: i64,
    },
    /// The incremental fog disagrees with a recount from the world.
    FogDrift {
        /// Whose fog.
        player: PlayerId,
        /// Which tile.
        tile: (i32, i32),
        /// Observers the fog counts there.
        have: u16,
        /// Observers the world's discs give it.
        want: u16,
    },
}

impl core::fmt::Display for Violation {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Violation::World(v) => write!(f, "{v}"),
            Violation::OverEntityCap { live, cap } => {
                write!(f, "{live} live entities exceeds the cap of {cap}")
            }
            Violation::PositionOutOfMap { slot, pos } => {
                write!(f, "slot {slot} is at {pos:?}, outside the map")
            }
            Violation::TargetOutOfMap { slot, target } => {
                write!(f, "slot {slot} is ordered to {target:?}, outside the map")
            }
            Violation::NegativeHealth { slot, health } => {
                write!(f, "slot {slot} has health {health}")
            }
            Violation::NegativeResource { slot, amount } => {
                write!(f, "slot {slot} holds {amount} resource")
            }
            Violation::NegativeCarry { slot, amount } => {
                write!(f, "slot {slot} carries {amount}")
            }
            Violation::BadFacing { slot, facing } => {
                write!(f, "slot {slot} faces {facing}, which is not one of 8")
            }
            Violation::NegativeStockpile {
                player,
                resource,
                amount,
            } => write!(
                f,
                "player {player} has {amount} of resource {resource}: something \
                 was spent that was never gathered"
            ),
            Violation::NegativeGathered {
                player,
                resource,
                amount,
            } => write!(
                f,
                "player {player} has gathered {amount} of resource {resource}"
            ),
            Violation::PopCapAboveLimit {
                player,
                pop_cap,
                limit,
            } => write!(
                f,
                "player {player} has population headroom {pop_cap}, above the \
                 match limit of {limit}"
            ),
            Violation::BadGarrison { slot } => {
                write!(f, "slot {slot} is inside a building that cannot hold it")
            }
            Violation::FogShape { fogs, players } => {
                write!(
                    f,
                    "{fogs} fog grids for {players} players, or the wrong size"
                )
            }
            Violation::FogDrift {
                player,
                tile,
                have,
                want,
            } => write!(
                f,
                "player {player}'s fog counts {have} observers at {tile:?} where the \
                 world's sight discs give {want}: the incremental fog has drifted"
            ),
            Violation::NotConserved { resource, was, now } => write!(
                f,
                "{resource:?} is not conserved: held, spent and lost less made was {was} \
                 and is {now}"
            ),
        }
    }
}

impl std::error::Error for Violation {}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(size: u16, players: u8) -> SimConfig {
        SimConfig {
            map: MapSpec {
                kind: MapKind::Flat,
                size,
                players,
            },
            wander: false,
            ..SimConfig::default()
        }
    }

    fn inland(seed: u64) -> Simulation {
        Simulation::new(seed, SimConfig::default())
    }

    fn spawn_cmd(player: PlayerId, kind: KindId, x: i32, y: i32) -> Command {
        Command {
            player,
            kind: CommandKind::Spawn {
                kind,
                pos: nav::centre((x, y)),
            },
        }
    }

    fn run(sim: &mut Simulation, ticks: u32) {
        for _ in 0..ticks {
            sim.step();
        }
    }

    fn owned(sim: &Simulation, p: PlayerId, kind: KindId) -> Vec<EntityId> {
        sim.world()
            .slots()
            .filter(|s| sim.world().owner[s.index()] == p && sim.world().kind[s.index()] == kind)
            .map(|s| sim.world().id_at(s))
            .collect()
    }

    fn nearest_kind(sim: &Simulation, kind: KindId, from: Vec2Fx) -> EntityId {
        sim.world()
            .slots()
            .filter(|s| sim.world().kind[s.index()] == kind)
            .min_by_key(|s| (from.distance_sq_raw(sim.world().pos[s.index()]), s.index()))
            .map(|s| sim.world().id_at(s))
            .expect("kind present")
    }

    #[test]
    fn commands_take_effect_after_the_delay() {
        let mut sim = Simulation::new(1, flat(64, 1));
        sim.issue(spawn_cmd(0, kinds::VILLAGER, 5, 5));
        sim.step();
        assert_eq!(sim.world().len(), 0);
        sim.step();
        assert_eq!(sim.world().len(), 0);
        sim.step();
        assert_eq!(sim.world().len(), 1, "executes at the start of tick 2");
    }

    #[test]
    fn move_walks_there_and_stops() {
        let mut sim = Simulation::new(1, flat(64, 1));
        sim.issue(spawn_cmd(0, kinds::VILLAGER, 2, 2));
        run(&mut sim, 3);
        let id = owned(&sim, 0, kinds::VILLAGER)[0];
        let target = Vec2Fx::from_int(12, 2);
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Move {
                ids: vec![id],
                target,
            },
        });
        // Ten tiles at 0.9 tiles/s is ~11 s = 222 ticks plus the delay.
        run(&mut sim, 240);
        let s = sim.world().slot(id).unwrap();
        assert!(
            sim.world().pos[s.index()].distance(target) <= Fx::from_ratio(2, 10),
            "{:?}",
            sim.world().pos[s.index()]
        );
        assert_eq!(sim.world().order[s.index()], Order::Idle);
        assert!(sim.world().nav[s.index()].is_none());
        // Another player cannot command it.
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Move {
                ids: vec![id],
                target: Vec2Fx::from_int(30, 30),
            },
        });
        let mut other = sim.clone();
        other.issue(Command {
            player: 1,
            kind: CommandKind::Stop { ids: vec![id] },
        });
        run(&mut sim, 5);
        run(&mut other, 5);
        assert_ne!(sim.world().order[s.index()], Order::Idle);
    }

    #[test]
    fn path_detours_around_a_wall_of_trees() {
        let mut sim = Simulation::new(1, flat(40, 1));
        // A wall across x = 20 with a gap at y = 35.
        for y in 0..35 {
            sim.issue(spawn_cmd(0, kinds::TREE, 20, y));
        }
        sim.issue(spawn_cmd(0, kinds::VILLAGER, 5, 5));
        run(&mut sim, 3);
        let id = owned(&sim, 0, kinds::VILLAGER)[0];
        let target = nav::centre((35, 5));
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Move {
                ids: vec![id],
                target,
            },
        });
        // Detour is roughly 30 + 15 + 30 tiles ≈ 75 tiles ≈ 84 s.
        run(&mut sim, 20 * 100);
        let s = sim.world().slot(id).unwrap();
        assert!(
            sim.world().pos[s.index()].distance(target) < Fx::ONE,
            "{:?}",
            sim.world().pos[s.index()]
        );
        assert_eq!(sim.stats().path_failures, 0);
    }

    // REQ: TA-PATH-03
    #[test]
    fn unreachable_goal_goes_to_nearest_reachable_tile() {
        let mut sim = Simulation::new(1, flat(30, 1));
        // Seal off a 3x3 pocket at (20..=22, 10..=12) with trees.
        for y in 9..=13 {
            for x in 19..=23 {
                if x == 19 || x == 23 || y == 9 || y == 13 {
                    sim.issue(spawn_cmd(0, kinds::TREE, x, y));
                }
            }
        }
        sim.issue(spawn_cmd(0, kinds::VILLAGER, 5, 11));
        run(&mut sim, 3);
        let id = owned(&sim, 0, kinds::VILLAGER)[0];
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Move {
                ids: vec![id],
                target: nav::centre((21, 11)),
            },
        });
        run(&mut sim, 20 * 30);
        let s = sim.world().slot(id).unwrap();
        let p = sim.world().pos[s.index()];
        assert_eq!(sim.world().order[s.index()], Order::Idle, "settled");
        let (tx, ty) = nav::tile_of(p);
        assert!(
            !((20..=22).contains(&tx) && (10..=12).contains(&ty)),
            "stopped outside the pocket: {p:?}"
        );
        assert!(
            p.distance(nav::centre((21, 11))) < Fx::from_int(5),
            "but close to it: {p:?}"
        );
    }

    // REQ: RM-M2-02
    #[test]
    fn sixty_villagers_cross_the_map_without_getting_stuck() {
        let mut sim = inland(4);
        let (sx, sy) = sim.starts()[0];
        for k in 0..60 {
            sim.issue(spawn_cmd(
                0,
                kinds::VILLAGER,
                sx - 4 + k % 8,
                sy + 3 + k / 8,
            ));
        }
        run(&mut sim, 3);
        let ids = owned(&sim, 0, kinds::VILLAGER);
        assert!(ids.len() >= 60);
        // A pathfinding test, not a raid: the other side's scout would
        // otherwise defend its Town Center and send the crowd fleeing.
        let theirs: Vec<EntityId> = sim
            .world()
            .slots()
            .filter(|s| sim.world().owner[s.index()] == 1)
            .map(|s| sim.world().id_at(s))
            .collect();
        sim.issue(Command {
            player: 1,
            kind: CommandKind::SetStance {
                ids: theirs,
                stance: Stance::Passive,
            },
        });
        let (ox, oy) = sim.starts()[1];
        let target = nav::centre((ox, oy + 4));
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Move {
                ids: ids.clone(),
                target,
            },
        });
        // Across a 128-tile map at 0.9 tiles/s, with detours: give it 3 minutes.
        run(&mut sim, 20 * 180);
        let mut far = 0;
        for id in &ids {
            let s = sim.world().slot(*id).unwrap();
            let i = s.index();
            assert!(
                sim.world().nav[i].is_none() && sim.world().order[i] == Order::Idle,
                "villager still busy"
            );
            if sim.world().pos[i].distance(target) > Fx::from_int(8) {
                far += 1;
            }
        }
        assert_eq!(far, 0, "{far} villagers ended far from the target");
        // No two units share a spot.
        let ps: Vec<_> = ids
            .iter()
            .map(|id| sim.world().pos[sim.world().slot(*id).unwrap().index()])
            .collect();
        for a in 0..ps.len() {
            for b in a + 1..ps.len() {
                assert!(
                    ps[a].distance(ps[b]) > Fx::from_ratio(1, 10),
                    "units stacked"
                );
            }
        }
    }

    // REQ: RM-M2-01
    #[test]
    fn gathers_all_four_resources_and_delivers_them() {
        let mut sim = inland(2);
        let (sx, sy) = sim.starts()[0];
        let tc = nav::centre((sx, sy));
        for k in 0..12 {
            sim.issue(spawn_cmd(
                0,
                kinds::VILLAGER,
                sx - 3 + k % 6,
                sy + 3 + k / 6,
            ));
        }
        run(&mut sim, 3);
        let vill = owned(&sim, 0, kinds::VILLAGER);
        assert!(vill.len() >= 12);
        let nodes = [
            nearest_kind(&sim, kinds::BERRY_BUSH, tc),
            nearest_kind(&sim, kinds::TREE, tc),
            nearest_kind(&sim, kinds::STONE_MINE, tc),
            nearest_kind(&sim, kinds::GOLD_MINE, tc),
        ];
        for (k, node) in nodes.iter().enumerate() {
            sim.issue(Command {
                player: 0,
                kind: CommandKind::Gather {
                    ids: vill[k * 3..k * 3 + 3].to_vec(),
                    node: *node,
                },
            });
        }
        let before = sim.player(0).unwrap().stockpile;
        run(&mut sim, 20 * 150);
        let after = sim.player(0).unwrap().stockpile;
        for r in Resource::ALL {
            assert!(
                after[r.index()] > before[r.index()] + 20,
                "{}: {} -> {}",
                r.name(),
                before[r.index()],
                after[r.index()]
            );
        }
        assert_eq!(sim.stats().path_failures, 0);
        // Everyone is still working, and nobody is carrying more than a load.
        for id in &vill[..12] {
            let i = sim.world().slot(*id).unwrap().index();
            assert!(
                matches!(sim.world().order[i], Order::Gather { .. }),
                "{:?}",
                sim.world().order[i]
            );
            assert!(sim.world().carry[i].map_or(0, |(_, a)| a) <= kinds::CARRY_CAPACITY);
        }
    }

    /// The books balance while villagers gather, carry and deposit, and a
    /// resource made from nothing or lost to nowhere breaks them
    /// (`docs/09` §5, [`crate::ledger`]).
    #[test]
    fn a_resource_made_or_lost_by_accident_breaks_conservation() {
        let mut sim = inland(2);
        assert_eq!(sim.check(), Ok(()), "nothing counted before the first tick");
        let (sx, sy) = sim.starts()[0];
        let tc = nav::centre((sx, sy));
        for k in 0..4 {
            sim.issue(spawn_cmd(0, kinds::VILLAGER, sx - 2 + k, sy + 3));
        }
        run(&mut sim, 3);
        let vill = owned(&sim, 0, kinds::VILLAGER);
        let tree = nearest_kind(&sim, kinds::TREE, tc);
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Gather {
                ids: vill.clone(),
                node: tree,
            },
        });
        for _ in 0..20 * 60 {
            sim.step();
            assert_eq!(sim.check(), Ok(()), "tick {}", sim.tick());
        }
        assert!(sim.player(0).unwrap().gathered[Resource::Wood.index()] > 0);
        // Five food from nowhere.
        sim.players[0].stockpile[Resource::Food.index()] += 5;
        assert!(matches!(
            sim.check(),
            Err(Violation::NotConserved {
                resource: Resource::Food,
                ..
            })
        ));
        sim.players[0].stockpile[Resource::Food.index()] -= 5;
        assert_eq!(sim.check(), Ok(()));
        // A load from nowhere: a villager carrying more than the tree gave.
        let i = sim.world.slot(vill[0]).unwrap().index();
        let load = sim.world.carry[i];
        sim.world.carry[i] = Some((Resource::Wood, load.map_or(0, |(_, n)| n) + 3));
        assert!(matches!(
            sim.check(),
            Err(Violation::NotConserved {
                resource: Resource::Wood,
                ..
            })
        ));
        sim.world.carry[i] = load;
        // A copy keeps its own books from its own next tick.
        let mut copy = sim.clone();
        copy.step();
        assert_eq!(copy.check(), Ok(()));
    }

    #[test]
    fn a_node_exhausted_while_others_gather_elsewhere() {
        // Villagers split across *different* nodes. When one node runs out
        // it is removed, which unblocks its tile and dirties the nav grid —
        // and the villagers still walking to their own nodes then query
        // connectivity inside the same `orders()` pass.
        //
        // `exhausted_node_is_removed_and_villagers_move_to_the_next` cannot
        // reach this: its three villagers share one node, so when it goes
        // they all lose it together and none is left mid-approach.
        let mut sim = inland(3);
        let (sx, sy) = sim.starts()[0];
        let tc = nav::centre((sx, sy));
        let vill = owned(&sim, 0, kinds::VILLAGER);
        assert!(vill.len() >= 3, "need villagers to split up");

        // One villager on the bush (150 food, exhausts soonest), the rest on
        // wood and stone, so somebody is always mid-approach.
        let bush = nearest_kind(&sim, kinds::BERRY_BUSH, tc);
        let tree = nearest_kind(&sim, kinds::TREE, tc);
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Gather {
                ids: vill[..1].to_vec(),
                node: bush,
            },
        });
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Gather {
                ids: vill[1..].to_vec(),
                node: tree,
            },
        });
        // Long enough for the wood node (75) to run out under several
        // villagers while the food gatherer is still walking back and forth.
        run(&mut sim, 20 * 400);
        sim.check().expect("invariants must hold throughout");
        assert!(
            sim.player(0).unwrap().gathered.iter().sum::<i32>() > 0,
            "the scenario must actually gather something"
        );
    }

    // REQ: GD-ECON-01
    #[test]
    fn exhausted_node_is_removed_and_villagers_move_to_the_next() {
        let mut sim = inland(3);
        let (sx, sy) = sim.starts()[0];
        let tc = nav::centre((sx, sy));
        let bush = nearest_kind(&sim, kinds::BERRY_BUSH, tc);
        let vill = owned(&sim, 0, kinds::VILLAGER);
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Gather {
                ids: vill.clone(),
                node: bush,
            },
        });
        // 150 food at 3 × 0.4/s plus walking: well under 4 minutes.
        run(&mut sim, 20 * 240);
        assert!(
            !sim.world().contains(bush),
            "bush should be exhausted and gone"
        );
        let still = vill
            .iter()
            .filter(|id| {
                matches!(
                    sim.world().order[sim.world().slot(**id).unwrap().index()],
                    Order::Gather { .. }
                )
            })
            .count();
        assert_eq!(
            still, 3,
            "villagers should have moved to a neighbouring bush"
        );
        assert!(sim.player(0).unwrap().gathered[Resource::Food.index()] >= 150);
    }

    #[test]
    fn house_and_storehouse_are_built_and_used() {
        let mut sim = inland(5);
        let (sx, sy) = sim.starts()[0];
        let vill = owned(&sim, 0, kinds::VILLAGER);
        let wood_before = sim.player(0).unwrap().stockpile[1];
        assert_eq!(sim.player(0).unwrap().pop_cap, 5);
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Build {
                kind: kinds::HOUSE,
                x: sx + 4,
                y: sy,
                ids: vill[..2].to_vec(),
            },
        });
        run(&mut sim, 3);
        assert_eq!(
            sim.player(0).unwrap().stockpile[1],
            wood_before - 30,
            "paid on placement"
        );
        let house = owned(&sim, 0, kinds::HOUSE)[0];
        let hi = sim.world().slot(house).unwrap().index();
        assert!(sim.world().construction[hi].is_some());
        assert!(
            !sim.nav().passable(sx + 4, sy),
            "site blocks its footprint immediately"
        );
        // Two builders: 25 s of work at 2/tick ≈ 12.5 s plus the walk.
        run(&mut sim, 20 * 30);
        let hi = sim.world().slot(house).unwrap().index();
        assert!(
            sim.world().construction[hi].is_none(),
            "house should be complete"
        );
        assert_eq!(sim.world().health[hi], Fx::from_int(75));
        assert_eq!(sim.player(0).unwrap().pop_cap, 10);
        for id in &vill[..2] {
            assert_eq!(
                sim.world().order[sim.world().slot(*id).unwrap().index()],
                Order::Idle
            );
        }

        // A storehouse by the forest becomes the drop-off for wood.
        let tree = nearest_kind(&sim, kinds::TREE, nav::centre((sx, sy)));
        let tp = sim.world().pos[sim.world().slot(tree).unwrap().index()];
        let (tx, ty) = nav::tile_of(tp);
        // Find a clear 2x2 spot near the tree.
        let mut spot = None;
        'outer: for r in 2..8 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if sim
                        .can_place(0, kinds::STOREHOUSE, tx + dx, ty + dy)
                        .is_ok()
                    {
                        spot = Some((tx + dx, ty + dy));
                        break 'outer;
                    }
                }
            }
        }
        let (bx, by) = spot.expect("somewhere to build");
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Build {
                kind: kinds::STOREHOUSE,
                x: bx,
                y: by,
                ids: vill.clone(),
            },
        });
        run(&mut sim, 20 * 45);
        let store = owned(&sim, 0, kinds::STOREHOUSE)[0];
        let si = sim.world().slot(store).unwrap().index();
        assert!(
            sim.world().construction[si].is_none(),
            "storehouse should be complete"
        );
        // The storehouse may have gone up against the original tree; gather
        // the one nearest the storehouse and let replacement logic do the rest.
        let tree = nearest_kind(&sim, kinds::TREE, sim.world().pos[si]);
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Gather {
                ids: vill.clone(),
                node: tree,
            },
        });
        run(&mut sim, 20 * 60);
        let wood_gain = sim.player(0).unwrap().gathered[1];
        assert!(wood_gain > 30, "wood gathered: {wood_gain}");
        // From beside the tree, the storehouse is the nearest drop-off.
        let ti = sim.world().slot(tree).map(|s| s.index());
        let near = vill
            .iter()
            .map(|id| sim.world().slot(*id).unwrap().index())
            .min_by_key(|&i| {
                ti.map_or(0, |t| {
                    sim.world().pos[i].distance_sq_raw(sim.world().pos[t])
                })
            })
            .unwrap();
        assert_eq!(
            sim.nearest_dropoff(near, 0),
            Some(store),
            "villagers should deliver to the storehouse"
        );
    }

    /// A building placed and a group move ordered in the same tick: the
    /// grid is relabelled between the two commands, so the formation's
    /// connectivity check resolves against the new footprint instead of
    /// tripping the freshness check. Soldiers, because a formation is what
    /// asks the grid what is connected; villagers spread without asking.
    #[test]
    fn a_placement_and_a_move_in_one_tick_see_the_same_grid() {
        let mut sim = Simulation::new(3, flat(48, 2));
        sim.issue(spawn_cmd(0, kinds::VILLAGER, 10, 10));
        sim.issue(spawn_cmd(1, kinds::CLUBMAN, 30, 30));
        sim.issue(spawn_cmd(1, kinds::CLUBMAN, 31, 30));
        run(&mut sim, 3);
        let mine = owned(&sim, 0, kinds::VILLAGER);
        let theirs = owned(&sim, 1, kinds::CLUBMAN);
        assert_eq!(theirs.len(), 2);
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Build {
                kind: kinds::HOUSE,
                x: 20,
                y: 20,
                ids: mine,
            },
        });
        sim.issue(Command {
            player: 1,
            kind: CommandKind::Move {
                ids: theirs.clone(),
                target: Vec2Fx::from_int(20, 20),
            },
        });
        run(&mut sim, 3);
        assert_eq!(
            owned(&sim, 0, kinds::HOUSE).len(),
            1,
            "the house was placed"
        );
        let i = sim.world().slot(theirs[0]).unwrap().index();
        let goal = sim.world().nav[i]
            .as_ref()
            .map(|n| n.goal)
            .expect("walking");
        let t = nav::tile_of(goal);
        assert!(
            sim.nav().passable(t.0, t.1),
            "the goal was moved off the new footprint: {t:?}"
        );
    }

    /// A second Town Center needs a finished Government Centre standing
    /// (`docs/07` D22); a first does not, a foundation counts as the first,
    /// and another player's buildings count for nothing.
    #[test]
    fn a_second_town_center_needs_a_government_centre() {
        let mut sim = Simulation::new(4, flat(48, 2));
        sim.issue(spawn_cmd(0, kinds::VILLAGER, 10, 10));
        run(&mut sim, 3);
        assert_eq!(
            sim.can_place(0, kinds::TOWN_CENTER, 30, 30),
            Ok(()),
            "a player without a Town Center may raise one"
        );
        let mine = owned(&sim, 0, kinds::VILLAGER);
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Build {
                kind: kinds::TOWN_CENTER,
                x: 30,
                y: 30,
                ids: mine,
            },
        });
        run(&mut sim, 3);
        assert_eq!(owned(&sim, 0, kinds::TOWN_CENTER).len(), 1, "laid");
        assert_eq!(
            sim.can_build(0, kinds::TOWN_CENTER),
            Err(PlaceError::NeedsGovernmentCentre),
            "the foundation is the first"
        );
        assert_eq!(
            sim.can_build(1, kinds::TOWN_CENTER),
            Ok(()),
            "player 0's Town Center does not count against player 1"
        );
        sim.issue(spawn_cmd(1, kinds::TOWN_CENTER, 10, 30));
        sim.issue(spawn_cmd(0, kinds::GOVERNMENT_CENTRE, 20, 20));
        run(&mut sim, 3);
        assert_eq!(
            sim.can_build(1, kinds::TOWN_CENTER),
            Err(PlaceError::NeedsGovernmentCentre),
            "another player's Government Centre is no help"
        );
        // The first foundation spent the wood; only the price stands in
        // the way now.
        assert_eq!(
            sim.can_build(0, kinds::TOWN_CENTER),
            Err(PlaceError::Unaffordable),
            "with the Government Centre standing, a second may go up"
        );
    }

    #[test]
    fn placement_is_validated() {
        let mut sim = inland(6);
        let (sx, sy) = sim.starts()[0];
        assert_eq!(
            sim.can_place(0, kinds::HOUSE, sx, sy),
            Err(PlaceError::Blocked),
            "on the town center"
        );
        assert_eq!(
            sim.can_place(0, kinds::TREE, sx + 4, sy),
            Err(PlaceError::NotBuildable)
        );
        assert_eq!(
            sim.can_place(0, kinds::HOUSE, -5, -5),
            Err(PlaceError::Blocked)
        );
        assert!(sim.can_place(0, kinds::HOUSE, sx + 4, sy).is_ok());
        let count = sim.world().len();
        // Eight clear spots inside the start zone; wood for six.
        let spots: Vec<(i32, i32)> = [sy + 3, sy - 3]
            .iter()
            .flat_map(|&y| {
                [sx - 5, sx - 2, sx + 1, sx + 4]
                    .into_iter()
                    .map(move |x| (x, y))
            })
            .collect();
        for &(x, y) in &spots {
            assert!(
                sim.can_place(0, kinds::HOUSE, x, y).is_ok(),
                "spot {x},{y} should be clear"
            );
            sim.issue(Command {
                player: 0,
                kind: CommandKind::Build {
                    kind: kinds::HOUSE,
                    x,
                    y,
                    ids: vec![],
                },
            });
        }
        run(&mut sim, 3);
        let houses = owned(&sim, 0, kinds::HOUSE).len();
        assert_eq!(houses, 6, "200 wood buys six houses");
        assert_eq!(sim.world().len(), count + 6);
        assert_eq!(
            sim.can_place(0, kinds::HOUSE, spots[7].0, spots[7].1),
            Err(PlaceError::Unaffordable)
        );
        // Cancelling a site refunds it.
        let h = owned(&sim, 0, kinds::HOUSE)[0];
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Despawn { id: h },
        });
        run(&mut sim, 3);
        assert_eq!(sim.player(0).unwrap().stockpile[1], 30 + 200 - 180);
    }

    #[test]
    fn training_with_a_rally_point_and_the_population_cap() {
        let mut sim = Simulation::new(
            7,
            SimConfig {
                pop_cap_max: 6,
                ..SimConfig::default()
            },
        );
        let (sx, sy) = sim.starts()[0];
        let tc = owned(&sim, 0, kinds::TOWN_CENTER)[0];
        let tree = nearest_kind(&sim, kinds::TREE, nav::centre((sx, sy)));
        sim.issue(Command {
            player: 0,
            kind: CommandKind::SetRally {
                building: tc,
                rally: Rally::Entity(tree),
            },
        });
        let food = sim.player(0).unwrap().stockpile[0];
        for _ in 0..3 {
            sim.issue(Command {
                player: 0,
                kind: CommandKind::Train {
                    building: tc,
                    kind: kinds::VILLAGER,
                },
            });
        }
        run(&mut sim, 3);
        assert_eq!(
            sim.player(0).unwrap().stockpile[0],
            food - 150,
            "three villagers paid for"
        );
        assert_eq!(sim.player(0).unwrap().pop, 4, "3 villagers + scout");
        assert_eq!(sim.player(0).unwrap().pop_cap, 5);
        run(&mut sim, 20 * 26);
        assert_eq!(sim.player(0).unwrap().pop, 5, "one trained");
        let newest = *owned(&sim, 0, kinds::VILLAGER).last().unwrap();
        let ni = sim.world().slot(newest).unwrap().index();
        assert!(
            matches!(sim.world().order[ni], Order::Gather { node, .. } if node == tree),
            "rally sends it to the tree"
        );
        run(&mut sim, 20 * 30);
        assert_eq!(sim.player(0).unwrap().pop, 5, "housed: second waits");
        // Build a house: cap rises to the match limit of 6 and one more comes out.
        let vill = owned(&sim, 0, kinds::VILLAGER);
        sim.issue(Command {
            player: 0,
            kind: CommandKind::Build {
                kind: kinds::HOUSE,
                x: sx + 4,
                y: sy,
                ids: vill[..2].to_vec(),
            },
        });
        run(&mut sim, 20 * 40);
        assert_eq!(sim.player(0).unwrap().pop_cap, 6);
        assert_eq!(sim.player(0).unwrap().pop, 6);
        let q = sim.world().production[sim.world().slot(tc).unwrap().index()]
            .as_ref()
            .unwrap();
        assert_eq!(q.queue.len(), 1, "third still waiting");
        sim.issue(Command {
            player: 0,
            kind: CommandKind::CancelTrain { building: tc },
        });
        run(&mut sim, 3);
        assert_eq!(sim.player(0).unwrap().stockpile[0], food - 150 + 50);
    }

    #[test]
    fn identical_runs_hash_identically_and_diverge_on_seed() {
        let run_seed = |seed: u64| {
            let mut sim = inland(seed);
            let vill = owned(&sim, 0, kinds::VILLAGER);
            let (sx, sy) = sim.starts()[0];
            let tree = nearest_kind(&sim, kinds::TREE, nav::centre((sx, sy)));
            sim.issue(Command {
                player: 0,
                kind: CommandKind::Gather {
                    ids: vill,
                    node: tree,
                },
            });
            let mut hashes = Vec::new();
            for _ in 0..400 {
                sim.step();
                hashes.push(sim.state_hash());
            }
            hashes
        };
        assert_eq!(run_seed(99), run_seed(99));
        assert_ne!(run_seed(99), run_seed(100));
    }

    #[test]
    fn map_hash_is_part_of_state() {
        let a = Simulation::new(1, SimConfig::default());
        let b = Simulation::new(
            1,
            SimConfig {
                map: MapSpec {
                    size: 96,
                    ..MapSpec::default()
                },
                ..SimConfig::default()
            },
        );
        assert_ne!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn animals_wander_and_scenery_stays_put() {
        let mut sim = inland(11);
        let snapshot = |sim: &Simulation, kind: KindId| -> Vec<Vec2Fx> {
            sim.world()
                .slots()
                .filter(|s| sim.world().kind[s.index()] == kind)
                .map(|s| sim.world().pos[s.index()])
                .collect()
        };
        let trees = snapshot(&sim, kinds::TREE);
        let gazelles = snapshot(&sim, kinds::GAZELLE);
        run(&mut sim, 300);
        assert_eq!(snapshot(&sim, kinds::TREE), trees);
        assert_ne!(snapshot(&sim, kinds::GAZELLE), gazelles);
        assert!(sim.rng_draws() > 0);
    }
}

#[cfg(test)]
mod timing_tests {
    use super::*;
    use crate::MapKind;

    /// The stopwatch is diagnostics: a timed tick and a plain tick are the
    /// same tick, and the phases the clock was read between add up to the
    /// clock's span.
    #[test]
    fn a_timed_step_is_the_same_step_and_the_phases_sum_to_the_span() {
        let config = SimConfig {
            map: MapSpec {
                kind: MapKind::Inland,
                size: 64,
                players: 2,
            },
            ..SimConfig::default()
        };
        let mut plain = Simulation::new(7, config.clone());
        let mut timed = Simulation::new(7, config);
        let mut ticks = 0u64;
        let mut reads = 0u64;
        for _ in 0..50 {
            plain.step();
            // A fake clock that advances by one per read: every read
            // between two phases credits one unit, and the tick reads it
            // nine times after the start, since orders and paths are each
            // credited twice (the navigation refresh runs before and after
            // the order state machines).
            let mut clock = || {
                reads += 1;
                reads
            };
            let t = timed.step_timed(&mut clock);
            ticks += 1;
            assert_eq!(t.total(), 9);
            assert_eq!(t.orders, 2);
            assert_eq!(t.paths, 2);
            assert_eq!(t.as_array().iter().filter(|&&n| n > 0).count(), 7);
        }
        assert_eq!(ticks, 50);
        assert_eq!(plain.state_hash(), timed.state_hash());
        assert_eq!(plain.tick(), timed.tick());
        let mut sum = Timings::default();
        sum.add(&Timings {
            commands: 1,
            fog: 2,
            ..Timings::default()
        });
        sum.add(&Timings {
            commands: 3,
            ..Timings::default()
        });
        assert_eq!(sum.commands, 4);
        assert_eq!(sum.fog, 2);
        assert_eq!(sum.total(), 6);
    }
}
