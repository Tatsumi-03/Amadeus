use crate::ffi::Output;
use crate::render::{Renderer, Source, Start};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

enum Command {
    Play { source: Source, at: f64, paused: bool },
    SetNext(Option<Source>),
    Pause,
    Resume,
    Seek(f64),
    Volume(f32),
    Stop,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// This track can now be heard.
    Started(u64),
    /// The last track ended and nothing was lined up after it.
    Finished,
    Failed { token: u64, reason: String },
    /// There is no working sound output. The engine keeps trying.
    NoOutput(String),
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub token: Option<u64>,
    pub position: f64,
    pub length: f64,
    pub playing: bool,
    /// Times the output ran dry while playing. Anything above zero was an audible gap.
    pub underruns: u64,
    pub output_rate: u32,
}

pub struct Engine {
    commands: Sender<Command>,
    status: Arc<Mutex<Status>>,
}

impl Engine {
    pub fn new(on_event: impl Fn(Event) + Send + 'static) -> Self {
        Self::start(false, on_event)
    }
    /// Keeps real time but makes no sound.
    pub fn silent(on_event: impl Fn(Event) + Send + 'static) -> Self {
        Self::start(true, on_event)
    }
    fn start(silent: bool, on_event: impl Fn(Event) + Send + 'static) -> Self {
        let (commands, inbox) = channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let shared = status.clone();
        std::thread::Builder::new()
            .name("amadeus-sound".into())
            .spawn(move || Worker::new(silent, Box::new(on_event), shared).run(inbox))
            .expect("start the sound thread");
        Self { commands, status }
    }
    fn send(&self, c: Command) {
        let _ = self.commands.send(c);
    }
    pub fn play(&self, source: Source, at: f64, paused: bool) {
        self.send(Command::Play { source, at, paused });
    }
    /// The track to join on when the current one ends. Safe to change at any time.
    pub fn set_next(&self, next: Option<Source>) {
        self.send(Command::SetNext(next));
    }
    pub fn pause(&self) {
        self.send(Command::Pause);
    }
    pub fn resume(&self) {
        self.send(Command::Resume);
    }
    pub fn seek(&self, seconds: f64) {
        self.send(Command::Seek(seconds));
    }
    /// 0 to 1, as shown on the slider.
    pub fn set_volume(&self, v: f32) {
        self.send(Command::Volume(v));
    }
    pub fn stop(&self) {
        self.send(Command::Stop);
    }
    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }
}

struct Segment {
    start: Start,
    source: Source,
}

struct Worker {
    silent: bool,
    emit: Box<dyn Fn(Event) + Send>,
    shared: Arc<Mutex<Status>>,
    output: Option<Output>,
    retry_at: Instant,
    renderer: Renderer,
    /// Samples made but not yet accepted by the output.
    pending: Vec<f32>,
    /// `played()` value that matches the renderer's frame 0.
    base: u64,
    /// Tracks in the stream. The front one is being heard.
    segments: VecDeque<Segment>,
    next: Option<Source>,
    decoding: bool,
    playing: bool,
    volume: f32,
    announced: Option<u64>,
}

impl Worker {
    fn new(silent: bool, emit: Box<dyn Fn(Event) + Send>, shared: Arc<Mutex<Status>>) -> Self {
        Self {
            silent,
            emit,
            shared,
            output: None,
            retry_at: Instant::now(),
            renderer: Renderer::new(48000),
            pending: Vec::new(),
            base: 0,
            segments: VecDeque::new(),
            next: None,
            decoding: false,
            playing: false,
            volume: 1.0,
            announced: None,
        }
    }

    fn run(mut self, inbox: Receiver<Command>) {
        loop {
            // Nothing to keep filled while idle, so wake rarely.
            let wait = if self.segments.is_empty() { 250 } else if self.playing { 15 } else { 50 };
            match inbox.recv_timeout(Duration::from_millis(wait)) {
                Ok(c) => {
                    self.handle(c);
                    while let Ok(c) = inbox.try_recv() {
                        self.handle(c);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.watch_output();
            self.fill();
            self.follow();
        }
    }

    fn handle(&mut self, c: Command) {
        match c {
            Command::Play { source, at, paused } => {
                self.playing = !paused;
                self.next = None;
                self.announced = None;
                self.restart(source, at);
            }
            Command::SetNext(next) => {
                // The old choice may already be in the stream. If so, go back to the track being heard.
                let joined = self.segments.get(1).map(|s| s.source.clone());
                self.next = next;
                if let Some(joined) = joined
                    && self.next.as_ref() != Some(&joined)
                {
                    let (source, at) = self.here().expect("a joined track follows a current one");
                    self.restart(source, at);
                } else if self.segments.len() > 1 {
                    self.next = None;
                }
            }
            Command::Pause => {
                self.playing = false;
                if let Some(o) = &self.output {
                    o.pause();
                }
            }
            Command::Resume => {
                self.playing = !self.segments.is_empty();
                if let (true, Some(o)) = (self.playing, &self.output) {
                    o.play();
                }
            }
            Command::Seek(to) => {
                if let Some((source, _)) = self.here() {
                    self.keep_joined_as_next();
                    self.restart(source, to.max(0.0));
                }
            }
            Command::Volume(v) => {
                self.volume = v.clamp(0.0, 1.0);
                self.apply_volume();
            }
            Command::Stop => self.stop(),
        }
    }

    fn apply_volume(&self) {
        // Hearing is closer to cubic than linear, so the slider's middle sounds like half.
        if let Some(o) = &self.output {
            o.set_volume(self.volume.powi(3));
        }
    }

    fn stop(&mut self) {
        self.playing = false;
        self.decoding = false;
        self.segments.clear();
        self.pending.clear();
        self.next = None;
        self.renderer.drop_current();
        if let Some(o) = &self.output {
            o.clear();
        }
    }

    /// The track being heard, and the position in it.
    fn here(&self) -> Option<(Source, f64)> {
        let s = self.segments.front()?;
        Some((s.source.clone(), self.position()))
    }

    fn heard(&self) -> u64 {
        self.output.as_ref().map_or(0, |o| o.played().saturating_sub(self.base))
    }

    fn position(&self) -> f64 {
        let (Some(s), Some(o)) = (self.segments.front(), &self.output) else {
            return self.segments.front().map_or(0.0, |s| s.start.offset);
        };
        s.start.offset + self.heard().saturating_sub(s.start.at) as f64 / o.rate() as f64
    }

    /// A seek throws the stream away, so a track already joined on has to be lined up again.
    fn keep_joined_as_next(&mut self) {
        if let Some(s) = self.segments.get(1) {
            self.next = Some(s.source.clone());
        }
    }

    /// Throws the stream away and starts a new one at `at` seconds into `source`.
    fn restart(&mut self, source: Source, at: f64) {
        if self.output.is_none() {
            self.open_output();
        }
        self.segments.clear();
        self.pending.clear();
        if let Some(o) = &self.output {
            o.clear();
            o.set_ended(false);
            self.base = o.played();
            self.renderer = Renderer::new(o.rate());
        }
        self.begin(source, at);
        self.fill();
        if let (true, Some(o)) = (self.playing && !self.segments.is_empty(), &self.output) {
            o.play();
        }
    }

    fn begin(&mut self, source: Source, at: f64) {
        match self.renderer.begin(source.clone(), at, &mut self.pending) {
            Ok(start) => {
                self.segments.push_back(Segment { start, source });
                self.decoding = true;
            }
            Err(e) => {
                self.decoding = false;
                (self.emit)(Event::Failed { token: source.token, reason: format!("{e:#}") });
            }
        }
    }

    fn open_output(&mut self) {
        match Output::open(self.silent) {
            Ok(o) => {
                self.output = Some(o);
                self.apply_volume();
            }
            Err(e) => {
                self.retry_at = Instant::now() + Duration::from_secs(1);
                (self.emit)(Event::NoOutput(format!("{e:#}")));
            }
        }
    }

    /// Windows may move or lose the output. Reopen at the new one's own rate and carry on.
    fn watch_output(&mut self) {
        let changed = self.output.as_ref().is_some_and(|o| o.take_changed());
        let retry = self.output.is_none() && !self.segments.is_empty() && Instant::now() >= self.retry_at;
        if !(changed || retry) {
            return;
        }
        let here = self.here();
        self.keep_joined_as_next();
        self.output = None;
        self.open_output();
        if self.output.is_none() {
            // Remember the place, so playback resumes there when an output returns.
            self.pending.clear();
            self.segments.truncate(1);
            if let (Some(s), Some((_, at))) = (self.segments.front_mut(), here) {
                s.start.offset = at;
                s.start.at = 0;
            }
        } else if let Some((source, at)) = here {
            self.restart(source, at);
        }
    }

    fn fill(&mut self) {
        while self.output.is_some() {
            if !self.pending.is_empty() {
                let o = self.output.as_ref().expect("checked above");
                let n = o.write(&self.pending);
                self.pending.drain(..2 * n);
                if !self.pending.is_empty() {
                    return;
                }
            }
            if self.decoding {
                match self.renderer.render(&mut self.pending) {
                    Ok(true) => continue,
                    Ok(false) => {}
                    Err(e) => {
                        let token = self.segments.back().map_or(0, |s| s.source.token);
                        (self.emit)(Event::Failed { token, reason: format!("{e:#}") });
                        self.renderer.drop_current();
                    }
                }
                self.decoding = false;
            }
            if self.segments.is_empty() {
                return;
            }
            let o = self.output.as_ref().expect("checked above");
            match self.next.take() {
                Some(next) => {
                    o.set_ended(false);
                    self.begin(next, 0.0);
                    if !self.decoding && self.next.is_none() {
                        return;
                    }
                }
                None => {
                    if self.renderer.flush(&mut self.pending).is_err() || self.pending.is_empty() {
                        o.set_ended(true);
                        return;
                    }
                }
            }
        }
    }

    /// Reports which track is being heard, and where.
    fn follow(&mut self) {
        let heard = self.heard();
        while self.segments.get(1).is_some_and(|s| s.start.at <= heard) {
            self.segments.pop_front();
        }
        if let Some(s) = self.segments.front()
            && self.announced != Some(s.source.token)
        {
            self.announced = Some(s.source.token);
            (self.emit)(Event::Started(s.source.token));
        }
        let drained = self.output.as_ref().is_some_and(|o| o.room() as u32 >= o.rate() - 1);
        if self.playing && !self.decoding && self.pending.is_empty() && self.segments.len() == 1 && self.next.is_none() && drained {
            self.stop();
            self.announced = None;
            (self.emit)(Event::Finished);
        }
        *self.shared.lock().unwrap() = Status {
            token: self.segments.front().map(|s| s.source.token),
            position: self.position(),
            length: self.segments.front().map_or(0.0, |s| s.start.length),
            playing: self.playing,
            underruns: self.output.as_ref().map_or(0, |o| o.underruns()),
            output_rate: self.output.as_ref().map_or(0, |o| o.rate()),
        };
    }
}
