//! A song made ready for a show (#425): the sound of each output it plays to, a file each, and
//! what its tracks send to MIDI ports, as the arrangement plays it. On stage no plug-in runs.

use crate::render::{Headless, ready, write};
use moody_core::setlist::{SetFile, key};
use moody_engine::Audio;
use moody_engine::render::{
    Depth, Format, MidiFiles, Normalize, Outcome, RangeSpec, Source, SourceSpec, outputs_of, ports_of, song_of, tracks_of,
};
use moody_model::setlist::{LEAD, Part, Prepared, PreparedAudio, PreparedMidi, SETLIST_FORMAT, SetSong, parts_of, tempo_of};
use moody_model::{Midi, PPQ, key_at_bar};
use std::fs;

/// Prepares `song` of the setlist `file`. `with` says where the plug-ins and the caches are; what
/// is rendered and how is not its to say. What was prepared before stays until this is done, and
/// when it fails.
pub fn prepare_song(file: &SetFile, song: &SetSong, with: &Headless, say: &mut dyn FnMut(&str)) -> Result<Prepared, String> {
    let (store, project) = file.open(song)?;
    let outputs = outputs_of(&project);
    let name = |source: Source| match source {
        Source::Master => "Music".to_string(),
        Source::Track(id) => project.track(id).map(|t| t.props.name.clone()).unwrap_or_default(),
    };
    let sources = outputs.iter().map(|(source, _)| match *source {
        Source::Master => SourceSpec::Master,
        Source::Track(id) => SourceSpec::Track(name(*source), Some(id)),
    });
    let arrangement = project.props.arrangements.iter().find(|a| Some(a.id) == song.arrangement);
    let range = arrangement.map_or(RangeSpec::Song, |a| RangeSpec::Arrangement(a.name.clone(), Some(a.id)));

    let to = file.prepared_dir(song.id);
    let part = to.with_added_extension("part");
    // One left by a Moody that was stopped here.
    let _ = fs::remove_dir_all(&part);
    fs::create_dir_all(&part).map_err(|e| format!("{}: {e}", part.display()))?;
    let ask = Headless {
        project: store.document(),
        preset: None,
        sources: sources.collect(),
        ranges: vec![range],
        format: Some(Format::Wav),
        // Nothing is cut off that is over 0 dB in a stem and not in the mix.
        bits: Some(Depth::Float32),
        rate: Some(None),
        tail: Some(None),
        through_master: false,
        stem_fx: Some(true),
        normalize: Some(Normalize::Off),
        mono: false,
        midi: Some(MidiFiles::No),
        pattern: Some("{source}".into()),
        out: Some(part.clone()),
        count_in: Some(LEAD),
        check: false,
        ..with.clone()
    };
    let made = (|| {
        let ready = ready(&ask, say)?;
        let job = &ready.job;
        let first = job.files.first().ok_or_else(|| {
            let whys = ready
                .results
                .iter()
                .filter_map(|r| if let Outcome::Failed(why) = &r.outcome { Some(why.as_str()) } else { None });
            format!("“{}” cannot be prepared: {}", song.name, whys.collect::<Vec<_>>().join("; "))
        })?;
        // The tempo, the bars and the MIDI as a `.mid` of the whole song beside these files has them.
        let mut whole = first.clone();
        whole.source = Source::Master;
        let heard = &job.project;
        let conducted = song_of(heard, &whole);
        let ports = ports_of(heard);
        let tracks = tracks_of(heard, Source::Master);
        let midi = tracks.iter().zip(&conducted.tracks).filter(|(t, _)| ports.iter().any(|p| p.id == t.id));
        let midi = midi.filter_map(|(t, part)| {
            Some(PreparedMidi { name: part.name.clone(), out: t.props.midi_out.clone()?, midi: Midi::new(part.clip.clone()) })
        });
        let midi: Vec<PreparedMidi> = midi.collect();
        let tempo = tempo_of(&conducted).map_err(|e| e.to_string())?;
        let lead = (tempo.beat_of_bar(LEAD) * PPQ as f64).round() as i64;
        let parts = parts_of(&heard.props, song.arrangement, whole.to);
        let parts = parts.into_iter().map(|p| Part { from: p.from + lead, to: p.to + lead, ..p }).collect();
        let starts = whole.route.first().map_or(whole.from, |leg| leg.0);
        let bar = heard.props.tempo.bar_at_secs(starts + 1e-6).floor() as u32;
        let mut prepared = Prepared {
            format: SETLIST_FORMAT,
            key: key(&project, song),
            arrangement: arrangement.map(|a| a.name.clone()).unwrap_or_default(),
            lead,
            len: conducted.len,
            tempo,
            starts_in: key_at_bar(&heard.props.keys, bar).map(|k| k.key),
            parts,
            audio: Vec::new(),
            midi,
        };

        // A job may leave a source out, so each file is told by what it is of.
        let of: Vec<Source> = job.files.iter().map(|f| f.source).collect();
        let refused = ready.results.len();
        for (n, result) in write(&ask, ready, say)?.into_iter().enumerate() {
            if let Outcome::Failed(why) = &result.outcome {
                return Err(format!("“{}” is not prepared: {}: {why}", song.name, result.name));
            }
            let source = of[n - refused];
            let audio = Audio::load_wav(&result.path).map_err(|e| e.to_string())?;
            let output = outputs.iter().find(|(s, _)| *s == source).and_then(|(_, output)| *output);
            prepared.audio.push(PreparedAudio {
                name: name(source),
                file: result.path.file_name().unwrap_or_default().to_string_lossy().to_string(),
                output,
                hash: String::new(),
                rate: audio.rate,
                channels: audio.channels.len() as u16,
                frames: audio.frames() as u64,
            });
        }
        file.take_in(song.id, prepared, &part).map_err(|e| e.to_string())
    })();
    if made.is_err() {
        let _ = fs::remove_dir_all(&part);
    }
    made
}
