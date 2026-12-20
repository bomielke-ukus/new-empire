//! The recordings (`docs/sound/recordings.md`): files under
//! `assets/sounds/`, named for each cue and layer in a manifest,
//! `sounds.ron`, that replace the synthesised placeholders cue by cue. A
//! cue the manifest does not list, or whose files are missing or will not
//! decode, keeps its placeholder, so the set can grow one sound at a time
//! and a broken file never silences the game.
//!
//! Everything is decoded here, once, when the game loads: OGG Vorbis or
//! WAV, mono or stereo, through Symphonia, with each packet's trim (the
//! encoder's delay and padding) left out, so a loop is exactly as long as
//! it was made and loops without a gap (a test holds the title theme to
//! its sample). Nothing is decoded on the audio thread.
//!
//! With no `assets/sounds` at all, nothing changes: every cue keeps its
//! placeholder, as before there were recordings.

use crate::{Bus, Clip, Cue, Layer, Library, GAIN_JITTER};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Component, Path};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::TrackType;
use symphonia::core::io::MediaSourceStream;

/// The manifest's file name, in the sounds folder.
pub const MANIFEST: &str = "sounds.ron";

/// The loudness (LUFS) a bus's sounds may be made to, inclusive: the
/// window `scripts/check-sound.sh` holds the measured loudness to, and
/// the declared targets here. One-shots are measured as active loudness
/// (BS.1770 gating on 100 ms blocks), loops as integrated loudness.
pub const fn loudness_window(bus: Bus) -> (f32, f32) {
    match bus {
        // From a quiet click to the alarm and the fanfares.
        Bus::Ui => (-30.0, -14.0),
        // The barks: a narrow window, they must sit together.
        Bus::Voice => (-23.0, -16.0),
        // From an ambient bed (which plays at a third of its level again)
        // to a siege stone landing.
        Bus::World => (-30.0, -14.0),
        // The score, before the bus volume.
        Bus::Music => (-24.0, -17.0),
    }
}

/// `assets/sounds/sounds.ron`: the files for each cue or layer.
#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    /// The rate the files were made at.
    pub rate: u32,
    /// By cue or layer name ([`Cue::name`], [`Layer::name`]).
    pub sounds: BTreeMap<String, Entry>,
}

/// One cue's or layer's recordings.
#[derive(Clone, Debug, Deserialize)]
pub struct Entry {
    /// The bus it plays on: must be the cue's own; the check holds its
    /// loudness to that bus's window.
    pub bus: Bus,
    /// A trim in the game, decibels, without a re-render.
    #[serde(default)]
    pub gain_db: f32,
    /// The loudness it was made to, LUFS.
    pub target: f32,
    /// Whether it is a loop (a layer) rather than a one-shot (a cue).
    #[serde(default)]
    pub looped: bool,
    /// Its variations, relative to the sounds folder, in order.
    pub files: Vec<String>,
    /// The render's fingerprint (`tools/sound/render_all.py`).
    #[serde(default)]
    pub hash: String,
}

/// What a name in the manifest is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Named {
    /// A cue's variations.
    Cue(Cue),
    /// A layer's loop.
    Layer(Layer),
}

impl Named {
    /// The cue or layer of that name.
    pub fn from_name(name: &str) -> Option<Named> {
        Cue::from_name(name)
            .map(Named::Cue)
            .or_else(|| Layer::from_name(name).map(Named::Layer))
    }

    /// Its bus.
    pub fn bus(self) -> Bus {
        match self {
            Named::Cue(c) => c.bus(),
            Named::Layer(l) => l.bus(),
        }
    }
}

/// Reads a manifest.
pub fn parse(text: &str) -> Result<Manifest, String> {
    ron::from_str(text).map_err(|e| format!("{MANIFEST}: {e}"))
}

/// Everything wrong with a manifest, against the files under `dir`: a
/// name that is no cue or layer, a bus not the cue's own, a one-shot
/// marked as a loop or a loop as a one-shot, no files or a missing one, a
/// path outside the folder, a trim out of reason, a target outside its
/// bus's window, an acknowledgment without three to five variations
/// (`docs/05` §5.1). Empty: it is good.
pub fn validate(manifest: &Manifest, dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for (name, e) in &manifest.sounds {
        let Some(named) = Named::from_name(name) else {
            out.push(format!("{name}: not the name of a cue or a layer"));
            continue;
        };
        if e.bus != named.bus() {
            out.push(format!(
                "{name}: on the {:?} bus, but the cue plays on {:?}",
                e.bus,
                named.bus()
            ));
        }
        let layer = matches!(named, Named::Layer(_));
        if e.looped != layer {
            out.push(format!(
                "{name}: {} must {}be looped",
                if layer { "a layer" } else { "a cue" },
                if layer { "" } else { "not " }
            ));
        }
        if e.files.is_empty() {
            out.push(format!("{name}: no files"));
        }
        if layer && e.files.len() > 1 {
            out.push(format!(
                "{name}: a layer is one loop, not {}",
                e.files.len()
            ));
        }
        if let Named::Cue(Cue::Ack(_)) = named {
            if !(3..=5).contains(&e.files.len()) {
                out.push(format!(
                    "{name}: an acknowledgment has 3 to 5 variations, not {}",
                    e.files.len()
                ));
            }
        }
        for f in &e.files {
            let rel = Path::new(f);
            if rel.is_absolute() || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
                out.push(format!("{name}: {f}: not a path inside the sounds folder"));
            } else if !dir.join(rel).is_file() {
                out.push(format!("{name}: {f}: missing"));
            }
        }
        if !(-24.0..=12.0).contains(&e.gain_db) {
            out.push(format!("{name}: gain_db {} out of reason", e.gain_db));
        }
        let (lo, hi) = loudness_window(e.bus);
        if !(lo..=hi).contains(&e.target) {
            out.push(format!(
                "{name}: made to {} LUFS, outside the {:?} bus's {lo} to {hi}",
                e.target, e.bus
            ));
        }
    }
    out
}

/// Decodes a recording: OGG Vorbis or WAV, mono or stereo (more channels:
/// the first two). The encoder's padding is trimmed, packet by packet.
pub fn decode(path: &Path) -> Result<Clip, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let err = |e: symphonia::core::errors::Error| format!("{}: {e}", path.display());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|x| x.to_str()) {
        hint.with_extension(ext);
    }
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, Default::default(), Default::default())
        .map_err(err)?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| format!("{}: no audio track", path.display()))?;
    let id = track.id;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
        return Err(format!("{}: not audio", path.display()));
    };
    let rate = params
        .sample_rate
        .ok_or_else(|| format!("{}: no sample rate", path.display()))?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &Default::default())
        .map_err(err)?;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let mut stereo = false;
    let mut interleaved: Vec<f32> = Vec::new();
    while let Some(packet) = format.next_packet().map_err(err)? {
        if packet.track_id != id {
            continue;
        }
        let buffer = decoder.decode(&packet).map_err(err)?;
        let channels = buffer.num_planes().max(1);
        stereo |= channels > 1;
        let frames = buffer.frames();
        interleaved.clear();
        buffer.copy_to_vec_interleaved(&mut interleaved);
        // The packet's padding, frames at its start and end that are not
        // part of the sound: Symphonia's decoders drop it themselves
        // (what is left is the packet's duration); one that did not would
        // hand back the duration and the trim both, and the trim goes.
        let (start, end) = (
            packet.trim_start.get() as usize,
            packet.trim_end.get() as usize,
        );
        let (skip, keep) = if frames == packet.dur.get() as usize + start + end {
            (start, frames - start - end)
        } else {
            (0, frames)
        };
        for f in skip..skip + keep {
            let l = interleaved[f * channels];
            left.push(l);
            right.push(if channels > 1 {
                interleaved[f * channels + 1]
            } else {
                l
            });
        }
    }
    if left.is_empty() {
        return Err(format!("{}: no samples", path.display()));
    }
    Ok(Clip {
        rate,
        samples: left.into(),
        right: stereo.then(|| right.into()),
    })
}

/// What loading the recordings did.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The cues and layers now playing recordings, by name.
    pub replaced: Vec<String>,
    /// What was wrong: each one a cue left on its placeholder, or a file
    /// left out of its variations.
    pub problems: Vec<String>,
}

/// Loads the recordings under `dir` over the library's placeholders, as
/// the manifest lists them: every file decoded now, its trim applied, a
/// one-shot made mono (the mixer places it), a little level variation
/// allowed ([`GAIN_JITTER`]). Without a manifest, a folder per cue of
/// `.wav` or `.ogg` files, in name order, as before the manifest. Without
/// the folder, nothing.
pub fn load(dir: &Path, library: &mut Library) -> Report {
    let mut report = Report::default();
    let path = dir.join(MANIFEST);
    let manifest = match std::fs::read_to_string(&path) {
        Ok(text) => match parse(&text) {
            Ok(m) => m,
            Err(e) => {
                report.problems.push(e);
                return report;
            }
        },
        Err(_) => folders(dir),
    };
    for (name, entry) in &manifest.sounds {
        let Some(named) = Named::from_name(name) else {
            report
                .problems
                .push(format!("{name}: not the name of a cue or a layer"));
            continue;
        };
        let gain = 10f32.powf(entry.gain_db / 20.0);
        let mut clips = Vec::new();
        for f in &entry.files {
            match decode(&dir.join(f)) {
                Ok(clip) => clips.push(scaled(clip, gain, matches!(named, Named::Cue(_)))),
                Err(e) => report.problems.push(e),
            }
        }
        if clips.is_empty() {
            report
                .problems
                .push(format!("{name}: nothing decoded, the placeholder stays"));
            continue;
        }
        match named {
            Named::Cue(cue) => {
                library.insert(cue, clips);
                library.set_gain_jitter(cue, GAIN_JITTER);
            }
            Named::Layer(layer) => library.insert_layer(layer, clips.swap_remove(0)),
        }
        report.replaced.push(name.clone());
    }
    report
}

/// A clip at a gain, made mono if it is a one-shot.
fn scaled(clip: Clip, gain: f32, mono: bool) -> Clip {
    match (&clip.right, mono) {
        (Some(right), true) => Clip::mono(
            clip.rate,
            clip.samples
                .iter()
                .zip(right.iter())
                .map(|(l, r)| (l + r) * 0.5 * gain)
                .collect(),
        ),
        _ => Clip {
            rate: clip.rate,
            samples: clip.samples.iter().map(|s| s * gain).collect(),
            right: clip
                .right
                .as_ref()
                .map(|r| r.iter().map(|s| s * gain).collect()),
        },
    }
}

/// The manifest a folder per cue implies: its `.wav` and `.ogg` files in
/// name order, at no trim.
fn folders(dir: &Path) -> Manifest {
    let mut sounds = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Manifest { rate: 0, sounds };
    };
    let mut names: Vec<_> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    names.sort();
    for name in names {
        let Some(named) = Named::from_name(&name) else {
            continue;
        };
        let mut files: Vec<String> = std::fs::read_dir(dir.join(&name))
            .map(|d| {
                d.flatten()
                    .filter_map(|e| e.file_name().to_str().map(str::to_string))
                    .filter(|f| f.ends_with(".wav") || f.ends_with(".ogg"))
                    .map(|f| format!("{name}/{f}"))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        if files.is_empty() {
            continue;
        }
        sounds.insert(
            name,
            Entry {
                bus: named.bus(),
                gain_db: 0.0,
                target: 0.0,
                looped: matches!(named, Named::Layer(_)),
                files,
                hash: String::new(),
            },
        );
    }
    Manifest { rate: 0, sounds }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{placeholder, Mixer, Task};
    use sim::Class;
    use std::path::PathBuf;

    /// A 16-bit PCM WAV, mono, at 44.1 kHz.
    fn wav(path: &Path, samples: &[f32]) {
        let mut b = Vec::new();
        let data = samples.len() as u32 * 2;
        b.extend(b"RIFF");
        b.extend((36 + data).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(44_100u32.to_le_bytes());
        b.extend((44_100u32 * 2).to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend(data.to_le_bytes());
        for s in samples {
            b.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b).unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("audio-recordings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn tone(n: usize, level: f32) -> Vec<f32> {
        (0..n).map(|i| level * (i as f32 * 0.05).sin()).collect()
    }

    /// The repository's own sounds folder.
    fn assets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sounds")
    }

    /// A manifest's cues replace their placeholders with their files, at
    /// their trim; a cue whose only file is missing keeps its placeholder
    /// and says so; a name that is no cue is reported; the rest of the
    /// placeholders are untouched.
    #[test]
    fn recordings_replace_placeholders_cue_by_cue_and_fall_back() {
        let dir = scratch("load");
        for v in 0..3 {
            wav(
                &dir.join(format!("hit-unit/hit-unit_{v}.wav")),
                &tone(4410, 0.5),
            );
        }
        wav(&dir.join("click/click_0.wav"), &tone(441, 0.5));
        std::fs::write(
            dir.join(MANIFEST),
            r#"(rate: 44100, sounds: {
                "hit-unit": (bus: World, target: -20.0, files: ["hit-unit/hit-unit_0.wav", "hit-unit/hit-unit_1.wav", "hit-unit/hit-unit_2.wav"]),
                "click": (bus: Ui, gain_db: -6.0206, target: -27.0, files: ["click/click_0.wav"]),
                "poor": (bus: Ui, target: -21.0, files: ["poor/poor_0.wav"]),
                "kazoo": (bus: Ui, target: -21.0, files: []),
            })"#,
        )
        .unwrap();
        let mut lib = placeholder::library();
        let before = lib.clone();
        let report = load(&dir, &mut lib);
        assert_eq!(report.replaced, vec!["click", "hit-unit"]);
        assert!(report.problems.iter().any(|p| p.contains("kazoo")));
        assert!(report
            .problems
            .iter()
            .any(|p| p.contains("poor/poor_0.wav")));
        let hit = Cue::Hit { building: false };
        assert_eq!(lib.variants(hit), 3);
        let c = lib.clip(hit, 0).unwrap();
        assert_eq!((c.rate, c.samples.len()), (44_100, 4410), "decoded whole");
        let click = lib.clip(Cue::Click, 0).unwrap();
        let peak = click.samples.iter().fold(0f32, |m, s| m.max(s.abs()));
        assert!((peak - 0.25).abs() < 0.01, "-6 dB of 0.5: {peak}");
        assert_eq!(lib.gain_jitter(Cue::Click), GAIN_JITTER);
        // The cue whose file is missing keeps its placeholder, as do all
        // the cues not listed.
        for cue in [Cue::Poor, Cue::Alarm, Cue::Work(Task::Chop)] {
            assert_eq!(
                lib.clip(cue, 0).unwrap().samples,
                before.clip(cue, 0).unwrap().samples,
                "{cue:?}"
            );
            assert_eq!(lib.gain_jitter(cue), 0.0);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// No folder: nothing changes, nothing is reported, exactly the game
    /// before recordings. A folder with no manifest: the cue folders'
    /// files, in name order. A manifest that does not parse: reported,
    /// and every placeholder kept.
    #[test]
    fn without_recordings_the_placeholders_stay() {
        let mut lib = placeholder::library();
        let report = load(Path::new("/nonexistent/assets/sounds"), &mut lib);
        assert!(report.replaced.is_empty() && report.problems.is_empty());
        assert_eq!(
            lib.variants(Cue::Click),
            placeholder::library().variants(Cue::Click)
        );
        let dir = scratch("folders");
        wav(&dir.join("alarm/b.wav"), &tone(100, 0.5));
        wav(&dir.join("alarm/a.wav"), &tone(200, 0.5));
        wav(&dir.join("notacue/a.wav"), &tone(200, 0.5));
        let report = load(&dir, &mut lib);
        assert_eq!(report.replaced, vec!["alarm"]);
        assert_eq!(
            lib.clip(Cue::Alarm, 0).unwrap().samples.len(),
            200,
            "a.wav first"
        );
        std::fs::write(dir.join(MANIFEST), "(rate: 44100, sounds: {").unwrap();
        let mut lib = placeholder::library();
        let report = load(&dir, &mut lib);
        assert!(report.replaced.is_empty());
        assert_eq!(report.problems.len(), 1, "{:?}", report.problems);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The validator catches each kind of mistake.
    #[test]
    fn the_manifest_validator_catches_mistakes() {
        let dir = scratch("validate");
        wav(&dir.join("ack-villager/a.wav"), &tone(100, 0.5));
        let m = parse(
            r#"(rate: 44100, sounds: {
                "ack-villager": (bus: Ui, target: -19.0, files: ["ack-villager/a.wav", "../x.wav"]),
                "stem-title": (bus: Music, target: -40.0, files: ["stem-title/a.ogg"]),
                "nothing": (bus: Ui, target: -20.0, files: ["a.wav"]),
                "click": (bus: Ui, gain_db: 40.0, target: -27.0, looped: true, files: []),
            })"#,
        )
        .unwrap();
        let problems = validate(&m, &dir).join("\n");
        for needle in [
            "ack-villager: on the Ui bus",
            "3 to 5 variations",
            "../x.wav: not a path inside",
            "stem-title: a layer must be looped",
            "stem-title/a.ogg: missing",
            "outside the Music bus's",
            "nothing: not the name",
            "click: a cue must not be looped",
            "click: no files",
            "gain_db 40 out of reason",
        ] {
            assert!(problems.contains(needle), "{needle} in:\n{problems}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The committed sounds: the manifest is valid; every file decodes, a
    /// one-shot mono at 44.1 kHz and under a few seconds, the title theme
    /// stereo and exactly the length it was composed to (36 bars at 84 a
    /// minute: the Vorbis padding trimmed, so it loops without a gap); and
    /// every listed cue is replaced.
    #[test]
    fn the_committed_recordings_are_valid_and_decode() {
        let dir = assets();
        let Ok(text) = std::fs::read_to_string(dir.join(MANIFEST)) else {
            return; // a checkout without the sounds: nothing to check
        };
        let m = parse(&text).unwrap();
        let problems = validate(&m, &dir);
        assert!(problems.is_empty(), "{problems:#?}");
        let mut lib = placeholder::library();
        let report = load(&dir, &mut lib);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
        assert_eq!(report.replaced.len(), m.sounds.len());
        for (name, e) in &m.sounds {
            match Named::from_name(name).unwrap() {
                Named::Cue(cue) => {
                    assert_eq!(lib.variants(cue), e.files.len(), "{name}");
                    for v in 0..e.files.len() {
                        let c = lib.clip(cue, v).unwrap();
                        assert!(c.right.is_none(), "{name}: a one-shot is mono");
                        assert_eq!(c.rate, 44_100);
                        assert!((20..=6000).contains(&c.duration_ms()), "{name}");
                    }
                }
                Named::Layer(layer) => {
                    let c = lib.layer(layer).unwrap();
                    assert!(c.right.is_some(), "{name}: a loop is stereo");
                    assert_eq!(c.right.as_ref().unwrap().len(), c.samples.len());
                }
            }
        }
        if let Some(title) = lib
            .layer(Layer::Title)
            .filter(|_| m.sounds.contains_key("stem-title"))
        {
            // 36 bars of four beats at 84 a minute, at 44.1 kHz.
            assert_eq!(title.samples.len(), 36 * 4 * 60 * 44_100 / 84);
            // The seam: the last sample runs on into the first.
            let (a, b) = (title.samples[title.samples.len() - 1], title.samples[0]);
            assert!((a - b).abs() < 0.05, "seam {a} -> {b}");
        }
    }

    /// A recorded cue's variations never repeat back to back, all are
    /// heard, and each play is a little different in level as well as
    /// pitch, never louder than it was made.
    #[test]
    fn recorded_variations_rotate_without_repeats_and_vary_in_level() {
        let mut lib = placeholder::library();
        let chop = Cue::Work(Task::Chop);
        lib.insert(
            chop,
            (0..4)
                .map(|v| Clip::mono(44_100, tone(441 + v, 0.5)))
                .collect(),
        );
        lib.set_gain_jitter(chop, GAIN_JITTER);
        let mut m = Mixer::new(lib);
        let mut last = None;
        let mut seen = [0usize; 4];
        let mut gains = Vec::new();
        for i in 0..400u64 {
            let p = m.cue(chop, None, i * 1000).unwrap();
            assert_ne!(Some(p.variant), last, "play {i}");
            last = Some(p.variant);
            seen[p.variant] += 1;
            assert!(p.gain <= 1.0 && p.gain >= 1.0 - GAIN_JITTER, "{}", p.gain);
            gains.push(p.gain);
        }
        assert!(seen.iter().all(|&n| n > 60), "all four heard: {seen:?}");
        assert!(gains.iter().any(|g| (g - gains[0]).abs() > 0.005));
        // The voiced classes include the ships now: a crew answers.
        assert!(Cue::all().contains(&Cue::Ack(Class::Ship)));
    }

    type Point = (f32, f32);

    /// A busy battle's loudest second, summed as the device would sum it
    /// (every play the mixer lets through, at its gain, pan and rate, on
    /// its bus at the default volumes, over the title theme at the music
    /// bus's 70%): it stays under full scale. Twelve blows, six more
    /// landing (arrows have no cue of their own: blows again), two stones
    /// from the engines, four falls, a building down, the alarm, barks,
    /// all within one second, the listener in the middle of it.
    #[test]
    fn a_busy_battle_does_not_clip() {
        let mut lib = placeholder::library();
        load(&assets(), &mut lib);
        let mut m = Mixer::new(lib.clone());
        let rate = 44_100usize;
        let mut mix = vec![(0f32, 0f32); rate * 4];
        let volume = |bus: Bus| if bus == Bus::Music { 0.7 } else { 1.0 };
        let mut add = |clip: &Clip, at: usize, gain: f32, pan: f32, speed: f32| {
            // kira's panning: centre is unity, a side up to +3 dB.
            let mixv = (pan.clamp(-1.0, 1.0) + 1.0) * 0.5;
            let (gl, gr) = (
                (1.0 - mixv).sqrt() * std::f32::consts::SQRT_2,
                mixv.sqrt() * std::f32::consts::SQRT_2,
            );
            let (gl, gr) = if pan == 0.0 { (1.0, 1.0) } else { (gl, gr) };
            let step = speed * clip.rate as f32 / rate as f32;
            let right = clip.right.as_deref().unwrap_or(&clip.samples);
            let mut pos = 0f32;
            let mut i = at;
            while (pos as usize) + 1 < clip.samples.len() && i < mix.len() {
                let k = pos as usize;
                let f = pos - k as f32;
                let l = clip.samples[k] * (1.0 - f) + clip.samples[k + 1] * f;
                let r = right[k] * (1.0 - f) + right[k + 1] * f;
                mix[i].0 += l * gain * gl;
                mix[i].1 += r * gain * gr;
                pos += step;
                i += 1;
            }
        };
        if let Some(title) = lib.layer(Layer::Title) {
            // The theme's loudest second, wherever it is.
            let len = title.samples.len();
            let loudest = (0..len.saturating_sub(rate))
                .step_by(rate / 4)
                .max_by_key(|&s| {
                    (title.samples[s..s + rate]
                        .iter()
                        .fold(0f32, |m, x| m.max(x.abs()))
                        * 1e6) as u64
                })
                .unwrap_or(0);
            let slice = Clip {
                rate: title.rate,
                samples: title.samples[loudest..(loudest + 4 * rate).min(len)].into(),
                right: title
                    .right
                    .as_ref()
                    .map(|r| r[loudest..(loudest + 4 * rate).min(len)].into()),
            };
            add(&slice, 0, volume(Bus::Music), 0.0, 1.0);
        }
        let mut seed = 12345u64;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        let mut wants: Vec<(Cue, bool)> = Vec::new();
        wants.extend((0..18).map(|_| (Cue::Hit { building: false }, true)));
        wants.extend((0..3).map(|_| (Cue::Hit { building: true }, true)));
        wants.extend((0..2).map(|_| (Cue::Impact, true)));
        wants.extend((0..4).map(|_| (Cue::Death(Class::Infantry), true)));
        wants.push((Cue::Death(Class::Building), true));
        wants.push((Cue::Alarm, false));
        wants.push((Cue::Ack(Class::Infantry), false));
        wants.push((Cue::Select(Class::Cavalry), false));
        // When and where each is asked for, in time order (the mixer's
        // clock only goes forward).
        let mut asks: Vec<(u64, Cue, Option<Point>)> = wants
            .into_iter()
            .map(|(cue, placed)| {
                let at_ms = (rnd() * 1000.0) as u64;
                let at = placed.then(|| ((rnd() - 0.5) * 900.0, (rnd() - 0.5) * 500.0));
                (at_ms, cue, at)
            })
            .collect();
        asks.sort_by_key(|a| a.0);
        let mut played = 0;
        for (at_ms, cue, at) in asks {
            if let Some(p) = m.cue(cue, at, at_ms) {
                let clip = m.library().clip(p.cue, p.variant).unwrap().clone();
                add(
                    &clip,
                    at_ms as usize * rate / 1000,
                    p.gain * volume(p.bus),
                    p.pan,
                    p.rate,
                );
                played += 1;
            }
        }
        assert!(played >= 15, "{played}");
        let peak = mix
            .iter()
            .fold(0f32, |m, (l, r)| m.max(l.abs()).max(r.abs()));
        assert!(peak < 1.0, "the battle clips: peak {peak}");
    }
}
