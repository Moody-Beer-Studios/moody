//! The Mac's speech recognition (`SFSpeechRecognizer`), told to stay on the Mac: a sentence is
//! never sent to Apple. English, as the voice commands are.
//!
//! What it writes comes on a queue of its own, over a channel.

use super::{Able, Dictation, Written};
use block2::RcBlock;
use eframe::egui;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_avf_audio::{AVAudioFormat, AVAudioPCMBuffer};
use objc2_foundation::{NSArray, NSBundle, NSError, NSLocale, NSOperationQueue, NSString};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask, SFSpeechRecognizer,
    SFSpeechRecognizerAuthorizationStatus as Status,
};
use std::sync::mpsc;

const LANGUAGE: &str = "en-US";
/// macOS ends an app that asks for this without saying in its Info.plist what for: one run
/// from a terminal, that is.
const REASON: &str = "NSSpeechRecognitionUsageDescription";

pub(super) struct Mac {
    ctx: egui::Context,
    recogniser: Option<Retained<SFSpeechRecognizer>>,
    sentence: Option<Sentence>,
}

struct Sentence {
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Retained<SFSpeechRecognitionTask>,
    format: Option<Retained<AVAudioFormat>>,
    written: mpsc::Receiver<Written>,
}

impl Mac {
    pub(super) fn new(ctx: egui::Context) -> Self {
        let locale = NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &NSString::from_str(LANGUAGE));
        // SAFETY: a plain initialiser; none for a language it does not know.
        let recogniser = unsafe { SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale) };
        if let Some(recogniser) = &recogniser {
            let queue = NSOperationQueue::new();
            queue.setMaxConcurrentOperationCount(1);
            // SAFETY: a queue made for it; the handlers it calls there hold a channel's end and a
            // context, both of which may be used from any thread.
            unsafe { recogniser.setQueue(&queue) };
        }
        Self { ctx, recogniser, sentence: None }
    }
}

impl Dictation for Mac {
    fn able(&self) -> Able {
        let no = |why: &str| Able::No(why.into());
        let Some(recogniser) = &self.recogniser else { return no("the Mac has no speech recognition for English") };
        if NSBundle::mainBundle().objectForInfoDictionaryKey(&NSString::from_str(REASON)).is_none() {
            return no("only the installed app may use the Mac's speech recognition");
        }
        // SAFETY: reads a state.
        match unsafe { SFSpeechRecognizer::authorizationStatus() } {
            Status::NotDetermined => return Able::NotAsked,
            Status::Authorized => {}
            _ => return no("allow Moody in System Settings › Privacy & Security › Speech Recognition"),
        }
        // SAFETY: reads a state.
        match unsafe { recogniser.supportsOnDeviceRecognition() } {
            true => Able::Yes,
            false => no("this Mac cannot write out English by itself yet: turn on Dictation in System Settings › Keyboard"),
        }
    }

    fn ask(&mut self) {
        if self.able() != Able::NotAsked {
            return;
        }
        let ctx = self.ctx.clone();
        let answered = RcBlock::new(move |_: Status| ctx.request_repaint());
        // SAFETY: the Info.plist says what for (`able`); the handler may run on any thread.
        unsafe { SFSpeechRecognizer::requestAuthorization(&answered) };
    }

    fn begin(&mut self, rate: f64, names: &[String]) {
        self.cancel();
        let Some(recogniser) = &self.recogniser else { return };
        let (tx, written) = mpsc::channel();
        let ctx = self.ctx.clone();
        let handler = RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            // SAFETY: both are null or alive while the handler runs.
            let (result, error) = unsafe { (result.as_ref(), error.as_ref()) };
            // SAFETY: reads a result.
            let (text, done) = result.map_or((String::new(), false), |r| unsafe {
                (r.bestTranscription().formattedString().to_string(), r.isFinal())
            });
            let error = error.map(|e| e.localizedDescription().to_string());
            let _ = tx.send(Written { text, done: done || error.is_some(), error });
            ctx.request_repaint();
        });
        let names: Vec<_> = names.iter().map(|n| NSString::from_str(n)).collect();
        // SAFETY: a request of its own, set up before it is handed over. The recogniser copies
        // the handler, which owns what it uses.
        let (request, task, format) = unsafe {
            let request = SFSpeechAudioBufferRecognitionRequest::new();
            request.setShouldReportPartialResults(true);
            // Without this it may be sent to Apple.
            request.setRequiresOnDeviceRecognition(true);
            request.setContextualStrings(&NSArray::from_retained_slice(&names));
            let task = recogniser.recognitionTaskWithRequest_resultHandler(&request, &handler);
            (request, task, AVAudioFormat::initStandardFormatWithSampleRate_channels(AVAudioFormat::alloc(), rate, 1))
        };
        self.sentence = Some(Sentence { request, task, format, written });
    }

    fn push(&mut self, sound: &[f32]) {
        let Some(Sentence { request, format: Some(format), .. }) = &self.sentence else { return };
        let Ok(frames) = u32::try_from(sound.len()) else { return };
        if frames == 0 {
            return;
        }
        // SAFETY: the format is the standard one, floats a channel apart, with one channel: the
        // buffer has room for `frames` floats at its first and only pointer.
        unsafe {
            let buffer = AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(AVAudioPCMBuffer::alloc(), format, frames);
            let Some(buffer) = buffer else { return };
            let channels = buffer.floatChannelData();
            if channels.is_null() {
                return;
            }
            std::ptr::copy_nonoverlapping(sound.as_ptr(), (*channels).as_ptr(), sound.len());
            buffer.setFrameLength(frames);
            request.appendAudioPCMBuffer(&buffer);
        }
    }

    fn end(&mut self) {
        if let Some(sentence) = &self.sentence {
            // SAFETY: its last call; what is appended after it is left out.
            unsafe { sentence.request.endAudio() };
        }
    }

    fn cancel(&mut self) {
        if let Some(sentence) = self.sentence.take() {
            // SAFETY: may be called in any state of the task.
            unsafe { sentence.task.cancel() };
        }
    }

    fn written(&mut self) -> Option<Written> {
        let sentence = self.sentence.as_ref()?;
        let mut last: Option<Written> = None;
        for next in sentence.written.try_iter() {
            // An error has no words: those that came before it stay.
            let text = if next.text.is_empty() { last.take().map(|l| l.text).unwrap_or_default() } else { next.text };
            last = Some(Written { text, ..next });
        }
        last
    }
}
