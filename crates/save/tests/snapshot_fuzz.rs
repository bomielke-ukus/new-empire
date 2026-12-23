//! A save file's snapshot, edited by hand (`docs/09` §11).
//!
//! A save is a file: it comes back from a disk the player can edit, a copy
//! cut short, a bug report. Reading one checks its versions, validates its
//! command log as a replay, and checks its snapshot's invariants
//! ([`Save::check`]). Two properties are held here.
//!
//! 1. **No false refusals.** Every save the game itself writes reads back,
//!    across map types, sizes, player counts and difficulties. A check that
//!    refused a real save would cost someone their match, which is worse
//!    than anything it guards against.
//!
//! 2. **No panics.** Any edit to a real save is either refused when read,
//!    or plays on — the simulation stepping and every opponent thinking —
//!    without panicking.
//!
//! What keeps the second property true is mostly not the check. The
//! simulation and the opponents are defensive against nonsense state by
//! design — an unknown kind reads as `kinds::UNKNOWN`, positions are
//! clamped, handles are generational and a missing one is skipped — and
//! with [`Save::check`] removed, almost every case here still plays on. The
//! exception was real: **a building owned by a player the match does not
//! have panicked the first time it finished training a unit**, because
//! production indexed the players by its owner unchecked, as did a
//! villager's deposit and a trade boat's purchase and sale. Those now treat
//! a side with no player the way `recount_population` always did, and
//! `an_edited_entity_is_refused_or_plays_on` is what found them; random
//! edits never did. So this file is a regression guard for that
//! defensiveness: it fails the day someone indexes a table by a kind or a
//! player instead of looking it up. What the check adds is refusing a save
//! whose world is *incoherent* — a unit off the map, negative health, a
//! garrison in a building that cannot hold it — with a reason, rather than
//! loading it. The app's test
//! `a_hand_edited_save_is_refused_on_the_load_screen_or_plays_and_draws`
//! carries one case of each kind through the real load screen and on into
//! rendering.
//!
//! The edits come in two kinds. Targeted: every numeric column of the
//! entity store, on a unit and on a building, set to each value that fits
//! the column's type and makes no sense in it, and a whole side handed to a
//! missing player. Random: numeric literals anywhere in the file. About
//! three quarters of a save's numbers are the fog and the two nav grids,
//! where a wrong value blocks or reveals a tile and nothing worse, so the
//! random edits mostly land there and found nothing; the targeted ones are
//! where a regression shows. Both are deterministic, so a failure names
//! exactly which field became what.
//!
//! REQ: TA-SAVE-01

use ai::{Difficulty, Opponent};
use fogged::FoggedView;
use save::{Save, View};
use sim::{MapKind, MapSpec, Rng, SimConfig, Simulation, Source};
use std::panic::{self, AssertUnwindSafe};

/// A match played by opponents on every side, then saved.
fn played(seed: u64, kind: MapKind, size: u16, players: u8, d: Difficulty, ticks: u64) -> Save {
    let mut sim = Simulation::new(
        seed,
        SimConfig {
            map: MapSpec {
                kind,
                size,
                players,
            },
            ..SimConfig::default()
        },
    );
    let mut bots: Vec<Opponent> = (0..players)
        .map(|p| Opponent::new(p, d, seed.wrapping_add(p as u64)))
        .collect();
    while sim.tick() < ticks {
        think(&mut sim, &mut bots);
        sim.step();
    }
    Save::new(&sim, &bots, View::default(), 1_789_000_000)
}

fn think(sim: &mut Simulation, bots: &mut [Opponent]) {
    for bot in bots {
        let commands = {
            let view = FoggedView::new(sim, bot.player());
            bot.think(&view)
        };
        for c in commands {
            sim.issue_from(c, Source::Ai);
        }
    }
}

/// What the app does after loading: the match steps and the opponents
/// think, tick after tick.
fn play_on(mut save: Save, ticks: u64) {
    let end = save.sim.tick() + ticks;
    while save.sim.tick() < end {
        think(&mut save.sim, &mut save.opponents);
        save.sim.step();
    }
}

/// Reads an edited save and, if it is accepted, plays it on. `Ok(true)`
/// played on, `Ok(false)` refused, `Err` panicked with this message.
fn read_and_play(text: &str, ticks: u64) -> Result<bool, String> {
    panic::catch_unwind(AssertUnwindSafe(|| match Save::from_ron(text) {
        Err(_) => false,
        Ok(save) => {
            play_on(save, ticks);
            true
        }
    }))
    .map_err(|payload| {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "(no message)".into())
    })
}

/// Runs `cases` with the panic hook quiet, so one run reports every hole
/// at once rather than stopping at the first.
fn collect(
    cases: impl Iterator<Item = (String, String)>,
    ticks: u64,
) -> (usize, usize, Vec<String>) {
    let hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let (mut refused, mut played_on, mut failures) = (0, 0, Vec::new());
    for (label, text) in cases {
        match read_and_play(&text, ticks) {
            Ok(true) => played_on += 1,
            Ok(false) => refused += 1,
            Err(msg) => failures.push(format!("{label}: {msg}")),
        }
    }
    panic::set_hook(hook);
    (refused, played_on, failures)
}

// ---------------------------------------------------------------------------
// 1. No false refusals
// ---------------------------------------------------------------------------

/// Every save the game writes reads back, whatever the match. The water
/// maps matter most: boats, Docks and the second nav grid came after the
/// invariant checker was first written, and are where a stale invariant
/// would refuse a real match.
#[test]
fn every_save_the_game_writes_reads_back() {
    let cases: &[(MapKind, u16, u8, Difficulty, u64)] = &[
        (MapKind::Inland, 64, 2, Difficulty::Easy, 900),
        (MapKind::Inland, 96, 4, Difficulty::Standard, 1_500),
        (MapKind::Coastal, 96, 2, Difficulty::Hard, 1_500),
        (MapKind::Islands, 128, 4, Difficulty::Hard, 1_500),
        (MapKind::Highland, 96, 2, Difficulty::Standard, 1_200),
        (MapKind::Inland, 168, 8, Difficulty::Hard, 1_200),
    ];
    for (i, &(kind, size, players, d, ticks)) in cases.iter().enumerate() {
        let save = played(100 + i as u64, kind, size, players, d, ticks);
        let text = save.to_ron().expect("a save serialises");
        if let Err(e) = Save::from_ron(&text) {
            panic!(
                "a real {kind:?} save ({players} players, {d:?}, {ticks} ticks) was refused: {e}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 2. No panics — targeted
// ---------------------------------------------------------------------------

/// Replaces element `k` of the entity-store column `col`, a top-level list
/// inside `world:( … )`, with `value`.
fn set_column(text: &str, col: &str, k: usize, value: &str) -> String {
    let world = text.find("world:(").expect("a save has a world");
    let open = format!("{col}:[");
    let start = world
        + text[world..]
            .find(&open)
            .unwrap_or_else(|| panic!("no column {col}"))
        + open.len();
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
                assert!(b[i] != b']', "column {col} has only {} elements", n + 1);
                n += 1;
                elem = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
}

/// Integer values that fit somewhere and mean nothing in most places.
const EDGES: &[&str] = &[
    "0",
    "1",
    "7",
    "200",
    "255",
    "256",
    "65535",
    "65536",
    "2147483647",
    "-1",
    "-2147483648",
    "4294967295",
];

/// Every numeric column of the entity store, on a building (slot 0, the
/// first Town Center) and a unit (slot 1, a villager), set to every edge
/// value. Plus the positions and the handles, which are structured.
#[test]
fn an_edited_entity_is_refused_or_plays_on() {
    let save = played(7, MapKind::Inland, 64, 2, Difficulty::Standard, 900);
    let text = save.to_ron().expect("a save serialises");
    // The slots this test edits must be what it says they are.
    let world = save.sim.world();
    assert_eq!(
        world.kind[0],
        sim::kinds::TOWN_CENTER,
        "slot 0 should be a Town Center"
    );
    assert_eq!(
        world.kind[1],
        sim::kinds::VILLAGER,
        "slot 1 should be a villager"
    );

    const NUMERIC: &[&str] = &[
        "generation",
        "kind",
        "owner",
        "health",
        "resource",
        "facing",
        "work",
        "reload",
        "dying",
        "priority",
    ];
    let mut cases = Vec::new();
    for &slot in &[0usize, 1] {
        for &col in NUMERIC {
            for &v in EDGES {
                let label = format!("slot {slot} {col} -> {v}");
                cases.push((label, set_column(&text, col, slot, v)));
            }
        }
        for (x, y) in [
            ("2147483647", "2147483647"),
            ("-2147483648", "-2147483648"),
            ("0", "2147483647"),
        ] {
            let label = format!("slot {slot} pos -> ({x}, {y})");
            cases.push((
                label,
                set_column(&text, "pos", slot, &format!("(x:{x},y:{y})")),
            ));
        }
        let dangling = "(index:999999,generation:0)";
        let label = format!("slot {slot} inside -> {dangling}");
        cases.push((
            label,
            set_column(&text, "inside", slot, &format!("Some({dangling})")),
        ));
    }
    cases.push((
        "slot 1 order -> Gather a node that does not exist".into(),
        set_column(
            &text,
            "order",
            1,
            "Gather(node:(index:999999,generation:0),resource:Food,phase:ToNode)",
        ),
    ));
    cases.push((
        "slot 0 production -> a kind that does not exist".into(),
        set_column(
            &text,
            "production",
            0,
            "Some((queue:[(item:Unit(9999),progress:98)],rally:None))",
        ),
    ));
    cases.push((
        "live -> 0".into(),
        text.replacen(&format!("live:{}", world.len()), "live:0", 1),
    ));
    // A whole side handed to a player the match does not have: the Town
    // Center, mid-training, and the villagers who carry to it. This is what
    // reaches a deposit, which needs a gatherer and its drop-off on the
    // same side.
    let side = (0..world.owner.len())
        .filter(|&i| world.owner[i] == 0)
        .fold(text.clone(), |t, i| set_column(&t, "owner", i, "7"));
    cases.push(("every entity of player 0 -> owner 7".into(), side));

    let total = cases.len();
    let (refused, played_on, failures) = collect(cases.into_iter(), 120);
    assert!(
        played_on > total / 4,
        "only {played_on} of {total} targeted edits loaded; are they reaching the world?"
    );
    assert!(
        failures.is_empty(),
        "{} of {total} edited saves loaded and then panicked ({refused} refused, {played_on} played on):\n  {}",
        failures.len(),
        failures.join("\n  ")
    );
}

// ---------------------------------------------------------------------------
// 2. No panics — random
// ---------------------------------------------------------------------------

/// The byte span of every numeric literal in a RON text, skipping digits
/// that are part of an identifier (`Bronze2`) or a string.
fn numbers(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let (mut i, mut in_string) = (0, false);
    while i < b.len() {
        let c = b[i];
        if c == b'"' && (i == 0 || b[i - 1] != b'\\') {
            in_string = !in_string;
            i += 1;
            continue;
        }
        let starts =
            c.is_ascii_digit() || (c == b'-' && b.get(i + 1).is_some_and(u8::is_ascii_digit));
        let after_ident = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        if !in_string && starts && !after_ident {
            let start = i;
            i += 1;
            while i < b.len()
                && (b[i].is_ascii_digit()
                    || b[i] == b'.'
                    || b[i] == b'e'
                    || (b[i] == b'-' && b[i - 1] == b'e'))
            {
                i += 1;
            }
            out.push((start, i));
        } else {
            i += 1;
        }
    }
    out
}

/// A replacement for one literal: next to it, or an edge value.
fn replacement(original: &str, rng: &mut Rng) -> String {
    if original.contains('.') {
        // A float: the camera's focus, mostly.
        return ["-1.0", "0.0", "1e30", "-1e30", "3.4e38"][rng.below(5) as usize].to_string();
    }
    let n: i128 = original.parse().unwrap_or(0);
    match rng.below(4) {
        0 => (n + 1).to_string(),
        1 => (n - 1).to_string(),
        _ => EDGES[rng.below(EDGES.len() as u32) as usize].to_string(),
    }
}

/// One to three literals of a real save overwritten, anywhere in the file.
#[test]
fn a_save_edited_anywhere_is_refused_or_plays_on() {
    const CASES: usize = 600;
    let bases = [
        played(7, MapKind::Inland, 64, 2, Difficulty::Standard, 900),
        played(8, MapKind::Coastal, 96, 2, Difficulty::Hard, 900),
    ]
    .map(|s| s.to_ron().expect("a save serialises"));
    let spans: Vec<_> = bases.iter().map(|t| numbers(t)).collect();
    for s in &spans {
        assert!(
            s.len() > 10_000,
            "the literal scanner found only {} numbers in a real save — has the file's shape changed?",
            s.len()
        );
    }

    let mut rng = Rng::new(0x5a7e_f022);
    let cases = (0..CASES).map(|case| {
        let b = case % bases.len();
        let (text, spans) = (&bases[b], &spans[b]);
        let mut picked: Vec<usize> = (0..1 + rng.below(3) as usize)
            .map(|_| rng.below(spans.len() as u32) as usize)
            .collect();
        picked.sort_unstable();
        picked.dedup();
        let (mut out, mut last, mut notes) = (String::with_capacity(text.len()), 0, Vec::new());
        for &k in &picked {
            let (s, e) = spans[k];
            let value = replacement(&text[s..e], &mut rng);
            // Enough of the text before the literal to find its field.
            notes.push(format!(
                "…{}[{} -> {value}]",
                &text[s.saturating_sub(40)..s],
                &text[s..e]
            ));
            out.push_str(&text[last..s]);
            out.push_str(&value);
            last = e;
        }
        out.push_str(&text[last..]);
        (format!("case {case}, base {b}: {}", notes.join(" ")), out)
    });
    let (_refused, played_on, failures) = collect(cases, 120);
    assert!(
        played_on >= CASES / 20,
        "only {played_on} of {CASES} edited saves loaded; the edits are not reaching the snapshot"
    );
    assert!(
        failures.is_empty(),
        "{} of {CASES} edited saves loaded and then panicked:\n  {}",
        failures.len(),
        failures
            .iter()
            .take(12)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}
