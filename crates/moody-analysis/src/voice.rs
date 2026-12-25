//! Voice commands: hears a fixed list of spoken commands in a microphone's sound as it comes
//! in, on this computer, with a guitar playing or not.
//!
//! A small network (`net`) spells out the words it knows and marks all other speech as
//! something else. A command counts when its words are said on their own: with nothing said
//! right before or after, "stop" is a command and "we stop here" is not.

mod net;
mod words;

pub use words::Command;

use moody_dsp::resample::{Kernel, Quality};
use net::{Net, STEP, WORDS};

/// How likely a word must be to be spelled at all, and every word of a command for it to be done
/// and not only asked about.
const SPELLED: f32 = 0.3;
const SURE: f32 = 0.5;
/// The silence after the last word before a command counts, in seconds; after one that could go
/// on ("from nine to twenty"); and after half of one ("from nine to").
const QUIET: f64 = 0.24;
const QUIET_LONGER: f64 = 0.6;
const QUIET_HALFWAY: f64 = 1.0;
/// Speech that is no command, this long before one, makes it part of a sentence.
const APART: f64 = 0.7;
/// How long before a word is first spelled it began: half of them are spelled within 0.52 s,
/// "another take" within 0.62. Rather too long, so that nothing of it is in the take.
const WORD: f64 = 0.65;

/// Something that was said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub command: Command,
    /// Whether it was heard well enough to be done; else it is only to be asked about.
    pub sure: bool,
    /// Whether "Moody" was said before it.
    pub named: bool,
    /// How many seconds before the end of the sound given so far it began.
    pub ago: f64,
}

struct Word {
    /// Its place among `WORDS`, or none for another word.
    word: Option<usize>,
    likely: f32,
    /// When it was first spelled, and last.
    from: f64,
    at: f64,
}

pub struct Listener {
    net: Net,
    /// From the microphone's rate to the network's; none where they are the same.
    kernel: Option<Kernel>,
    ratio: f64,
    /// Sound at the microphone's rate, and where in it the next sample is read.
    sound: Vec<f32>,
    pos: f64,
    /// The seconds heard so far, and those answered.
    given: f64,
    answered: f64,
    said: Vec<Word>,
    /// What the last answer was, so that a word that lasts is one word.
    last: usize,
    /// When something that was no command was last said.
    other: f64,
    /// When the "Moody" that begins what is being said was said, until it is asked for.
    called: Option<f64>,
}

impl Listener {
    /// For a microphone at `rate`.
    pub fn new(rate: f64) -> Self {
        let same = (rate - net::RATE).abs() < 0.5;
        let kernel = (!same).then(|| Kernel::new(rate, net::RATE, Quality::Realtime));
        let pos = 0.0;
        let (said, sound) = (Vec::new(), Vec::new());
        Self {
            net: Net::new(),
            kernel,
            ratio: rate / net::RATE,
            sound,
            pos,
            given: 0.0,
            answered: 0.0,
            said,
            last: 0,
            other: f64::NEG_INFINITY,
            called: None,
        }
    }

    /// Hears the next stretch of sound, mono; what was said in it, once it is certain that
    /// nothing follows.
    pub fn hear(&mut self, sound: &[f32]) -> Vec<Heard> {
        self.given += sound.len() as f64 / (self.ratio * net::RATE);
        let mut answers = Vec::new();
        match &self.kernel {
            None => self.net.push(sound, |a| answers.push(best(a))),
            Some(kernel) => {
                self.sound.extend_from_slice(sound);
                let mut out = Vec::new();
                while self.pos + kernel.half_width() as f64 + 1.0 < self.sound.len() as f64 {
                    out.push(kernel.sample(&self.sound, self.pos));
                    self.pos += self.ratio;
                }
                let done = (self.pos as usize).saturating_sub(kernel.half_width() + 1);
                self.sound.drain(..done);
                self.pos -= done as f64;
                self.net.push(&out, |a| answers.push(best(a)));
            }
        }
        answers.into_iter().filter_map(|(answer, likely)| self.answer(answer, likely)).collect()
    }

    /// How many seconds before the end of the sound given so far a "Moody" began that something
    /// may be asked with; once for each. It is only as sure as a word is spelled: whoever writes
    /// out what follows checks it.
    pub fn called(&mut self) -> Option<f64> {
        self.called.take().map(|at| self.given - at)
    }

    /// One answer of the network, `STEP` after the one before.
    fn answer(&mut self, answer: usize, likely: f32) -> Option<Heard> {
        self.answered += STEP;
        let now = self.answered;
        let answer = if likely < SPELLED { 0 } else { answer };
        if answer > 0 {
            let word = answer.checked_sub(2);
            match self.said.last_mut().filter(|_| self.last == answer) {
                Some(said) => (said.likely, said.at) = (said.likely.max(likely), now),
                None => {
                    self.said.push(Word { word, likely, from: now, at: now });
                    // First, or after one word that is not known ("hey").
                    let first = matches!(&self.said[..], [_] | [Word { word: None, .. }, _]);
                    if first && word.is_some_and(|w| WORDS[w] == "moody") && self.said[0].from - self.other > APART {
                        self.called = Some(now - WORD);
                    }
                }
            }
        }
        self.last = answer;
        let last = self.said.last()?.at;
        // One word that is not known before a range is taken for its "from".
        let unclear = self.said.len() > 1 && self.said[0].word.is_none();
        let known = &self.said[usize::from(unclear)..];
        let words: Option<Vec<&str>> = known.iter().map(|w| w.word.map(|w| WORDS[w])).collect();
        let named = words.as_ref().is_some_and(|w| w[0] == "moody");
        let words = words.map(|w| if named { w[1..].to_vec() } else { w });
        let goes_on = words.as_ref().is_some_and(|w| w.is_empty() || Command::may_go_on(w));
        let command = words.and_then(|w| Command::of(&w)).filter(|c| !unclear || matches!(c, Command::Range(..)));
        let quiet = match (goes_on, command) {
            (false, _) => QUIET,
            (true, Some(_)) => QUIET_LONGER,
            (true, None) => QUIET_HALFWAY,
        };
        if now - last < quiet {
            return None;
        }
        let said = std::mem::take(&mut self.said);
        let began = said[0].from - WORD;
        let alone = said[0].from - self.other > APART;
        let Some(command) = command.filter(|_| alone) else {
            self.other = last;
            return None;
        };
        let sure = said.iter().all(|w| w.likely >= SURE);
        Some(Heard { command, sure, named, ago: self.given - began })
    }
}

fn best(answers: &[f32]) -> (usize, f32) {
    let all = answers.iter().copied().enumerate();
    all.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default()
}
