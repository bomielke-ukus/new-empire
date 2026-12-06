//! Only the tiers of the buildings' looks in use (`docs/look/buildings.md`,
//! "Memory", "Only the tiers in use"): a match starts with the early look
//! of each architecture in play, loads an architecture's late look as a
//! side of it nears the end of its research of the Bronze Age, and lets
//! the early look go once no
//! side of that architecture, and no building the viewer remembers of it,
//! is drawn in it. Each change is an atlas built on a thread of its own
//! ([`ArtJob`]) and swapped in when done, so the frame pays only the upload;
//! until then the atlas the game has draws every building, in the tier it
//! holds ([`view::sprites::Atlas::variant`]).

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use view::sprites::{Atlas, Loadout, SkinSpec, Tiers};

/// How long before a side's research of the Bronze Age ends, in ticks, its
/// architecture's late tier is loaded ([`view::sprites::Tiers::coming`]):
/// twenty seconds of the game, many times what the load takes in the
/// background, so the advance finds it loaded.
pub(crate) const COMING_LEAD: u32 = 20 * sim::TICKS_PER_SECOND;

/// How often, in ticks, the fog's memories are read again for the early
/// looks they hold, while they are what keeps an early tier loaded.
pub(crate) const REMEMBERED_EVERY: u64 = 20;

/// An atlas being built in the background for a loadout.
pub(crate) struct ArtJob {
    handle: JoinHandle<Built>,
}

/// A finished [`ArtJob`].
pub(crate) struct Built {
    /// What it holds.
    pub loadout: Loadout,
    pub atlas: Atlas,
    /// How long reading and decoding the sets took, and packing the atlas.
    pub decode: Duration,
    pub pack: Duration,
    /// From the start to the end of the job.
    pub took: Duration,
}

impl ArtJob {
    /// Starts building the atlas for `loadout` with the new art on, its
    /// pictures baked for `skin`, no page wider than `max_side`, on a thread
    /// of its own using all but one of the machine's cores (the game's
    /// thread keeps one).
    pub fn start(loadout: Loadout, max_side: u32, skin: SkinSpec) -> ArtJob {
        ArtJob::start_after(loadout, max_side, skin, None)
    }

    /// [`ArtJob::start`], the building waiting for `gate` to be sent to
    /// (or dropped) if there is one: for the tests, to hold a job back.
    pub fn start_after(
        loadout: Loadout,
        max_side: u32,
        skin: SkinSpec,
        gate: Option<std::sync::mpsc::Receiver<()>>,
    ) -> ArtJob {
        let started = Instant::now();
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .saturating_sub(1)
            .max(1);
        let handle = std::thread::Builder::new()
            .name("art".into())
            .spawn(move || {
                if let Some(gate) = gate {
                    let _ = gate.recv();
                }
                let (atlas, decode, pack) = view::sheets::with_threads(threads, || {
                    crate::build_atlas(true, loadout, max_side, skin)
                });
                Built {
                    loadout,
                    atlas,
                    decode,
                    pack,
                    took: started.elapsed(),
                }
            })
            .expect("start the art thread");
        ArtJob { handle }
    }

    /// Whether the atlas is built: [`ArtJob::wait`] will not block.
    pub fn is_finished(&self) -> bool {
        self.handle.is_finished()
    }

    /// The built atlas, waiting for it if it is not done.
    pub fn wait(self) -> Built {
        self.handle.join().expect("the art thread panicked")
    }
}

/// The tiers an atlas holding `have` should hold, given those `need`ed to
/// draw the match as it stands and those `coming` (a side finishing its
/// research of the Bronze Age): those, and every late tier it holds already. A late tier is
/// never let go in a match, as no side goes back an age: so an advance
/// abandoned and begun again loads it once, and a match of four sides
/// reaching the Bronze Age one after another loads each architecture's
/// late tier once and lets its early tier go once.
pub(crate) fn wanted(have: Tiers, need: Tiers, coming: Tiers) -> Tiers {
    need.union(coming).union(have.intersect(Tiers::LATE))
}

/// Whether a built atlas holding `built` may replace one holding `have`
/// when `need` is what the match is drawn in now: it holds the same
/// architectures, every unit `have` does (a unit may have turned up and
/// been loaded meanwhile), and every tier needed that `have` holds. One
/// that would lose a look drawn now is let go, and another started.
pub(crate) fn may_replace(built: Loadout, have: Loadout, need: Tiers) -> bool {
    built.archs == have.archs
        && built.units.covers(have.units)
        && built.tiers.covers(need.intersect(have.tiers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use view::sprites::Architectures;

    /// Greek (0) and Egyptian (1) in a tier each.
    fn t(sides: &[(u8, u8)]) -> Tiers {
        sides.iter().fold(Tiers::NONE, |t, &(arch, age)| {
            t.union(Tiers::for_age(arch, age))
        })
    }

    #[test]
    fn a_late_tier_once_loaded_is_kept_and_an_early_one_let_go() {
        let both = t(&[(0, 0), (0, 2)]);
        // The Greeks reached the Bronze Age: their early tier goes.
        assert_eq!(wanted(both, t(&[(0, 2)]), Tiers::NONE), t(&[(0, 2)]));
        // A research abandoned: the late tier loaded for it stays.
        assert_eq!(wanted(both, t(&[(0, 1)]), Tiers::NONE), both);
        // Coming: loaded beside the early.
        assert_eq!(wanted(t(&[(0, 0)]), t(&[(0, 1)]), t(&[(0, 2)])), both);
    }

    /// Four sides of three architectures reaching the Bronze Age one after
    /// another: each architecture's late tier is loaded once and its early
    /// tier let go once, whatever the order; two changes at once go into
    /// one reload.
    #[test]
    fn staggered_advances_load_each_tier_once() {
        // The sides' architectures: two Greek, an Egyptian, a Mesopotamian.
        let archs = [0u8, 0, 1, 2];
        // (side, what happens): 'c' its research nears its end, 'b' it
        // reaches the Bronze Age; several at once in one step.
        let steps: &[&[(usize, char)]] = &[
            &[(0, 'c')],
            &[(0, 'b')],
            &[(2, 'c')],
            &[(1, 'c')],
            &[(1, 'b'), (2, 'b')],
            &[(3, 'c')],
            &[(3, 'b')],
        ];
        let mut ages = [0u8; 4];
        let mut coming = [false; 4];
        let need = |ages: &[u8; 4]| {
            (0..4).fold(Tiers::NONE, |t, s| {
                t.union(Tiers::for_age(archs[s], ages[s]))
            })
        };
        let mut have = need(&ages);
        let mut reloads = 0;
        for step in steps {
            for &(side, what) in *step {
                match what {
                    'c' => coming[side] = true,
                    _ => {
                        ages[side] = 2;
                        coming[side] = false;
                    }
                }
            }
            let soon = (0..4)
                .filter(|&s| coming[s])
                .fold(Tiers::NONE, |t, s| t.union(Tiers::for_age(archs[s], 2)));
            // Settle: as the game does, a job at a time until nothing changes.
            loop {
                let want = wanted(have, need(&ages), soon);
                if want == have {
                    break;
                }
                have = want;
                reloads += 1;
            }
            // Every tier drawn is held.
            assert!(have.covers(need(&ages)));
        }
        // Late loaded and early let go, once each, for three architectures;
        // the Greeks' and Egyptians' early tiers going in the same step went
        // in one reload.
        assert_eq!(reloads, 5);
        assert_eq!(
            have,
            Tiers::for_age(0, 2)
                .union(Tiers::for_age(1, 2))
                .union(Tiers::for_age(2, 2))
        );
    }

    #[test]
    fn a_built_atlas_replaces_only_if_it_loses_nothing_drawn() {
        let archs = Architectures::FIRST.with(1);
        let have = Loadout::from(archs).with_tiers(t(&[(0, 0), (1, 0)]));
        let grown = have.with_tiers(t(&[(0, 0), (0, 2), (1, 0)]));
        assert!(may_replace(grown, have, t(&[(0, 0), (1, 0)])));
        assert!(may_replace(grown, have, t(&[(0, 2), (1, 0)])));
        // Built without the Egyptians' early tier, which is still drawn.
        let stale = have.with_tiers(t(&[(0, 2), (1, 2)]));
        assert!(!may_replace(stale, have, t(&[(0, 2), (1, 0)])));
        // Another architecture, or a unit short.
        let other = Loadout::from(Architectures::FIRST).with_tiers(t(&[(0, 0)]));
        assert!(!may_replace(other, have, t(&[(0, 0)])));
        let mut short = grown;
        short.units = view::sprites::Units::NONE;
        assert!(!may_replace(short, have, t(&[(0, 0), (1, 0)])));
    }
}
