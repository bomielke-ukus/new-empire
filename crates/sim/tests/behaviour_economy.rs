//! The economy and population requirements from `docs/02`, §3.3 and §3.4.
//!
//! These are numbers a designer chose and a player feels. They are cheap to
//! assert and expensive to get wrong quietly: a gather rate that drifts, or a
//! House that stops paying for itself, changes the pace of every match without
//! failing anything else in the repository.
//!
//! Two of them used to disagree with the code, and this file said so rather
//! than asserting whichever value happened to be there. M3 settled both: the
//! table now carries the one base rate the spec describes, and the population
//! cap is range-checked where the spec puts the check — at match setup.

mod common;
use common::{handed_to, index_of, inland, nearest_kind, owned, pos_of, run};
use sim::kinds::{self, Resource, CARRY_CAPACITY};
use sim::{Command, CommandKind, GatherPhase, Order, SimConfig, Simulation};

// ---------------------------------------------------------------------------
// Gathering — docs/02 §3.3
// ---------------------------------------------------------------------------

/// REQ: GD-ECON-02
#[test]
fn a_villager_carries_ten_before_walking_home() {
    assert_eq!(
        CARRY_CAPACITY, 10,
        "carry capacity is half of [GD-ECON-02]; the walk home is the other half"
    );
}

/// The spec says one **base** rate of 0.45/s. Until M3 the table had two
/// (wood 0.45, everything else 0.40), and a test here recorded the
/// disagreement. Technology is now where rates diverge: a fresh player
/// gathers everything at the base rate, and only research moves it.
///
/// REQ: GD-ECON-02
#[test]
fn every_resource_gathers_at_the_single_base_rate() {
    for r in Resource::ALL {
        assert_eq!(
            r.gather_rate(),
            sim::Fx::from_ratio(45, 100),
            "{} gathers at the base rate of 0.45 per second",
            r.name()
        );
    }
    let fresh = sim::Modifiers::default();
    for r in Resource::ALL {
        assert_eq!(
            fresh.gather_rate(r),
            r.gather_rate(),
            "with nothing researched, {} is gathered at the base rate",
            r.name()
        );
    }
    assert_eq!(fresh.carry_capacity(), CARRY_CAPACITY);
}

/// REQ: GD-ECON-03
#[test]
fn the_storehouse_and_town_center_accept_every_resource() {
    for kind in [kinds::STOREHOUSE, kinds::TOWN_CENTER] {
        let info = kinds::info(kind);
        assert!(
            info.dropoff,
            "{} must be a drop-off — [GD-ECON-03] has one building type, not one per resource",
            info.name
        );
    }
    // The claim is that *every* resource goes to the same building, so no kind
    // may narrow it. There is no per-resource field to check: acceptance is a
    // single boolean, which is the design decision D5 made concrete. Assert
    // that nothing else on land claims to be a drop-off, so a future
    // Granary cannot appear without this test noticing. The water has its
    // own: the Dock, where boats bring fish (`docs/02` §6), and nothing on
    // land drops off there.
    let dropoffs: Vec<&str> = kinds::all()
        .iter()
        .filter(|i| i.dropoff && !i.naval)
        .map(|i| i.name)
        .collect();
    assert_eq!(
        dropoffs,
        vec!["Town Center", "Storehouse"],
        "only these two accept resources on land"
    );
    let water: Vec<&str> = kinds::all()
        .iter()
        .filter(|i| i.dropoff && i.naval)
        .map(|i| i.name)
        .collect();
    assert_eq!(water, vec!["Dock"], "and the Dock on the water");
}

/// Placement is the skill [GD-ECON-04] names, so the villager must actually
/// prefer the nearer building — otherwise placement buys nothing.
///
/// REQ: GD-ECON-04
#[test]
fn a_gatherer_walks_to_the_nearer_of_two_drop_offs() {
    let mut sim = inland(11);
    let villager = owned(&sim, 0, kinds::VILLAGER)[0];

    // A tree, and a storehouse as close beside it as a free tile allows. The
    // tree's own tile is blocked, so walk outward until a spawn takes.
    let tree = nearest_kind(&sim, kinds::TREE, sim.world().pos[index_of(&sim, villager)]);
    let tree_pos = pos_of(&sim, tree);
    let tree_tile = sim::nav::tile_of(tree_pos);

    // Choose the tile *before* issuing anything: commands are scheduled
    // COMMAND_DELAY ticks ahead, so a spawn-and-check loop issues several
    // before the first one lands and ends up building a row of storehouses.
    let site = (2..8)
        .flat_map(|r| [(r, 0), (-r, 0), (0, r), (0, -r)])
        .map(|(dx, dy)| (tree_tile.0 + dx, tree_tile.1 + dy))
        .find(|&(x, y)| sim.nav().in_bounds(x, y) && sim.nav().footprint_clear(x, y, 2))
        .expect("no free tile near the tree to put a storehouse on");
    sim.issue(Command {
        player: 0,
        kind: CommandKind::Spawn {
            kind: kinds::STOREHOUSE,
            pos: sim::nav::centre(site),
        },
    });
    run(&mut sim, 5);
    let built = owned(&sim, 0, kinds::STOREHOUSE);
    assert_eq!(built.len(), 1, "exactly one storehouse, at {site:?}");
    let near = built[0];
    let town = owned(&sim, 0, kinds::TOWN_CENTER)[0];

    // Sanity: the storehouse really is the closer of the two to the tree.
    assert!(
        tree_pos.distance_sq_raw(pos_of(&sim, near)) < tree_pos.distance_sq_raw(pos_of(&sim, town)),
        "the fixture is wrong: the storehouse must be nearer the tree than the \
         Town Center is, or this test proves nothing"
    );

    sim.issue(Command {
        player: 0,
        kind: CommandKind::Gather {
            ids: vec![villager],
            node: tree,
        },
    });

    // Walk to the tree, fill up, and start carrying. Whichever building the
    // villager heads for is the one `nearest_dropoff` chose.
    let mut chosen = None;
    for _ in 0..20 * 120 {
        sim.step();
        if let Order::Gather {
            phase: GatherPhase::ToDropoff { dropoff },
            ..
        } = sim.world().order[index_of(&sim, villager)]
        {
            chosen = Some(dropoff);
            break;
        }
    }
    assert_eq!(
        chosen,
        Some(near),
        "the villager must carry to the storehouse beside the tree, not back to \
         the Town Center — [GD-ECON-04] is the whole reason placement matters"
    );
}

// ---------------------------------------------------------------------------
// Population — docs/02 §3.4
// ---------------------------------------------------------------------------

/// REQ: GD-POP-01
#[test]
fn a_house_gives_five_population_for_thirty_wood() {
    let house = kinds::info(kinds::HOUSE);
    assert_eq!(house.pop_provided, 5);
    assert_eq!(house.cost, [0, 30, 0, 0], "30 wood and nothing else");
    assert_eq!(
        kinds::info(kinds::TOWN_CENTER).pop_provided,
        5,
        "the Town Center provides 5 too, which is the opening cap"
    );
}

/// The cap is enforced against `pop_cap_max`, and a House raises the player's
/// cap toward it. Both halves are needed: a cap that nothing enforces is a
/// number in a struct.
///
/// REQ: GD-POP-01
/// REQ: GD-POP-02
#[test]
fn houses_raise_the_cap_and_the_cap_is_enforced() {
    let mut sim = inland(5);
    assert_eq!(
        SimConfig::default().pop_cap_max,
        75,
        "[GD-POP-02] default cap"
    );
    let opening = sim.player(0).expect("player 0").pop_cap;
    assert_eq!(opening, 5, "one Town Center, five population");

    let (sx, sy) = sim.starts()[0];
    let builders = owned(&sim, 0, kinds::VILLAGER);
    sim.issue(Command {
        player: 0,
        kind: CommandKind::Build {
            kind: kinds::HOUSE,
            x: sx + 4,
            y: sy,
            ids: builders[..2].to_vec(),
        },
    });
    run(&mut sim, 20 * 40);
    assert_eq!(
        sim.player(0).expect("player 0").pop_cap,
        opening + 5,
        "a finished House adds its five"
    );
}

/// `docs/02` says the cap is "configurable 50–200 in skirmish setup". The
/// check lives at the front door, `SimConfig::validate`, which is what a
/// setup screen calls before starting a match. The engine itself stays
/// permissive: tests and scenarios run caps of 0, 6 and 12 on purpose, and a
/// replay recorded under one of them must still verify.
///
/// REQ: GD-POP-02
#[test]
fn the_skirmish_setup_range_checks_the_population_cap() {
    for cap in [0, 1, 49, 201, u32::MAX] {
        let config = SimConfig {
            pop_cap_max: cap,
            ..SimConfig::default()
        };
        assert_eq!(
            config.validate(),
            Err(sim::ConfigError::PopCapOutOfRange { got: cap }),
            "setup refuses pop_cap_max = {cap}"
        );
        let mut sim = Simulation::new(3, config);
        run(&mut sim, 20);
        assert!(
            sim.check().is_ok(),
            "the engine still runs pop_cap_max = {cap}: the check is the setup screen's"
        );
    }
    for cap in [50, 75, 200] {
        let config = SimConfig {
            pop_cap_max: cap,
            ..SimConfig::default()
        };
        assert_eq!(
            config.validate(),
            Ok(()),
            "setup accepts pop_cap_max = {cap}"
        );
    }
    assert_eq!(*sim::POP_CAP_RANGE.start(), 50);
    assert_eq!(*sim::POP_CAP_RANGE.end(), 200);
}

/// REQ: GD-POP-03
#[test]
fn a_villager_costs_fifty_food() {
    assert_eq!(
        kinds::info(kinds::VILLAGER).cost,
        [50, 0, 0, 0],
        "50 food and nothing else"
    );
    assert_eq!(
        kinds::info(kinds::VILLAGER).pop_cost,
        1,
        "every unit costs one population except siege and elephants, neither of \
         which exists yet"
    );
}

/// A side with no player — only an edited save or scenario makes one —
/// keeps its villagers' loads rather than crash: there is no stockpile to
/// put them in. The whole side is handed over at once, as such a file
/// would: hand over a villager alone and its old side's villagers beside
/// it are enemies, so it flees into the Town Center instead of reaching
/// the drop-off, and the test reaches nothing. Handed over on the way home
/// with a full load, so the next thing it does is deposit.
///
/// REQ: GD-ECON-04
#[test]
fn a_gatherer_of_a_side_with_no_player_keeps_its_load_rather_than_crashing() {
    let mut sim = inland(11);
    let villager = owned(&sim, 0, kinds::VILLAGER)[0];
    let tree = nearest_kind(&sim, kinds::TREE, pos_of(&sim, villager));
    sim.issue(Command {
        player: 0,
        kind: CommandKind::Gather {
            ids: vec![villager],
            node: tree,
        },
    });
    let homeward = |sim: &Simulation| {
        matches!(
            sim.world().order[index_of(sim, villager)],
            Order::Gather {
                phase: GatherPhase::ToDropoff { .. },
                ..
            }
        )
    };
    for _ in 0..20 * 120 {
        sim.step();
        if homeward(&sim) {
            break;
        }
    }
    let load = sim.world().carry[index_of(&sim, villager)];
    assert!(
        homeward(&sim) && load.is_some(),
        "the villager should be walking a load home, or this tests nothing"
    );

    let side: Vec<_> = sim
        .world()
        .slots()
        .filter(|s| sim.world().owner[s.index()] == 0)
        .map(|s| sim.world().id_at(s))
        .collect();
    let mut handed = handed_to(&sim, &side, 7);
    run(&mut handed, 20 * 60);
    assert!(
        matches!(
            handed.world().order[index_of(&handed, villager)],
            Order::Idle | Order::Gather { .. }
        ),
        "the villager should still be at its work, not fleeing: {:?}",
        handed.world().order[index_of(&handed, villager)]
    );
    assert_eq!(
        handed.world().carry[index_of(&handed, villager)],
        load,
        "no stockpile to put it in, so the load stays carried"
    );
    handed
        .check()
        .expect("the invariants hold, the ledger's included");
}
