//! Joins the queue, the sound engine and the library. The interface reads this and calls it.

use amadeus_audio::{Engine, Event, Source, Status, fingerprint};
use amadeus_core::library::Library;
use amadeus_core::queue::{Queue, Repeat, Step};
use amadeus_core::scan::scan;
use amadeus_core::store::{Play, Store};
use amadeus_core::{Track, TrackId};
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{Context, SharedString};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const TICK: Duration = Duration::from_millis(250);

pub struct Player {
    engine: Engine,
    store: Store,
    data_dir: PathBuf,
    pub library: Library,
    pub queue: Queue,
    pub status: Status,
    pub volume: f32,
    /// Files read and files to read, while a scan runs.
    pub scanning: Option<(usize, usize)>,
    pub message: Option<SharedString>,
    tokens: u64,
    current: u64,
    /// What the sound engine has been told to join on next.
    lined_up: Option<(u64, Step, TrackId)>,
    next_failed: bool,
    failures: u32,
    started_at: i64,
    heard: f64,
    last_tick: Instant,
    last_saved: Instant,
}

impl Player {
    pub fn new(data_dir: PathBuf, cx: &mut Context<Self>) -> anyhow::Result<Self> {
        let store = Store::open(&data_dir.join("library.db"))?;
        let library = Library::load(&store)?;
        let queue: Queue = store.state("queue")?.unwrap_or_default();
        let volume = store.state("volume")?.unwrap_or(0.8);
        let position: f64 = store.state("position")?.unwrap_or(0.0);

        let (send, mut events) = unbounded();
        let on_event = move |e| drop(send.unbounded_send(e));
        // For trying the app out without making noise.
        let engine = if std::env::var_os("AMADEUS_SILENT").is_some() { Engine::silent(on_event) } else { Engine::new(on_event) };
        engine.set_volume(volume);
        cx.spawn(async move |this, cx| {
            while let Some(e) = events.next().await {
                if this.update(cx, |p, cx| p.on_event(e, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |p, cx| p.tick(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();

        let mut player = Self {
            engine,
            store,
            data_dir,
            library,
            queue,
            status: Status::default(),
            volume,
            scanning: None,
            message: None,
            tokens: 0,
            current: 0,
            lined_up: None,
            next_failed: false,
            failures: 0,
            started_at: 0,
            heard: 0.0,
            last_tick: Instant::now(),
            last_saved: Instant::now(),
        };
        if player.queue.current().is_some() {
            player.start(position, true);
        }
        player.rescan(cx);
        Ok(player)
    }

    pub fn track(&self) -> Option<&Track> {
        self.library.tracks.get(&self.queue.current()?)
    }
    pub fn has_folders(&self) -> bool {
        self.store.folders().is_ok_and(|f| !f.is_empty())
    }
    pub fn position(&self) -> f64 {
        if self.status.token == Some(self.current) { self.status.position } else { 0.0 }
    }
    pub fn length(&self) -> f64 {
        if self.status.token == Some(self.current) && self.status.length > 0.0 {
            return self.status.length;
        }
        self.track().map_or(0.0, |t| t.tags.seconds)
    }

    // ---- the library ----

    pub fn add_folders(&mut self, folders: Vec<PathBuf>, cx: &mut Context<Self>) {
        for f in folders {
            if let Err(e) = self.store.add_folder(&f) {
                self.say(format!("Couldn't add {}: {e}", f.display()), cx);
            }
        }
        self.rescan(cx);
    }

    pub fn rescan(&mut self, cx: &mut Context<Self>) {
        if self.scanning.is_some() || !self.has_folders() {
            return;
        }
        self.scanning = Some((0, 0));
        let (send, mut progress) = unbounded();
        let path = self.data_dir.join("library.db");
        let work = cx.background_executor().spawn(async move {
            let mut store = Store::open(&path)?;
            scan(&mut store, &fingerprint, &mut |done, total| drop(send.unbounded_send((done, total))))
        });
        cx.spawn(async move |this, cx| {
            let mut shown = 0;
            while let Some((done, total)) = progress.next().await {
                let updated = this.update(cx, |p, cx| {
                    p.scanning = Some((done, total));
                    // The grid grows as files are read, less often as it gets bigger.
                    if done >= shown * 2 && done > 0 {
                        shown = done;
                        p.reload(cx);
                    }
                    cx.notify();
                });
                if updated.is_err() {
                    return;
                }
            }
            let result = work.await;
            let _ = this.update(cx, |p, cx| {
                p.scanning = None;
                if let Err(e) = result {
                    p.say(format!("Couldn't read the music folder: {e:#}"), cx);
                }
                p.reload(cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        match Library::load(&self.store) {
            Ok(l) => self.library = l,
            Err(e) => self.say(format!("Couldn't open the library: {e:#}"), cx),
        }
        cx.notify();
    }

    pub fn say(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        self.message = Some(text.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(8)).await;
            let _ = this.update(cx, |p, cx| {
                if p.message.as_ref() == Some(&text) {
                    p.message = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // ---- playing ----

    pub fn play_album(&mut self, album: usize, start: usize, cx: &mut Context<Self>) {
        let Some(a) = self.library.albums.get(album) else { return };
        let (tracks, name) = (a.tracks.iter().map(|t| t.1).collect(), a.title.clone());
        self.play(tracks, start, name, true, cx);
    }

    pub fn play(&mut self, tracks: Vec<TrackId>, start: usize, name: String, is_album: bool, cx: &mut Context<Self>) {
        self.record(false);
        self.queue.play(tracks, start, name, is_album);
        self.failures = 0;
        self.start(0.0, false);
        cx.notify();
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.queue.current().is_none() {
            // Everything had finished, so start the lineup again.
            if self.queue.next(true).is_some() {
                self.skip(cx);
            }
        } else if self.status.token != Some(self.current) {
            self.start(0.0, false);
        } else if self.status.playing {
            self.engine.pause();
        } else {
            self.engine.resume();
        }
        cx.notify();
    }

    pub fn skip(&mut self, cx: &mut Context<Self>) {
        self.record(false);
        match self.queue.next(true) {
            Some((step, _)) => {
                self.queue.take(step);
                self.start(0.0, false);
            }
            None => {
                self.queue.finish();
                self.engine.stop();
            }
        }
        cx.notify();
    }

    /// Restarts the track, or goes back one if it has only just begun.
    pub fn previous(&mut self, cx: &mut Context<Self>) {
        if self.position() > 3.0 {
            return self.seek(0.0, cx);
        }
        self.record(false);
        if self.queue.previous().is_some() || self.queue.current().is_some() {
            self.start(0.0, false);
        }
        cx.notify();
    }

    pub fn jump(&mut self, pick: bool, i: usize, cx: &mut Context<Self>) {
        self.record(false);
        self.queue.jump(pick, i);
        self.start(0.0, false);
        cx.notify();
    }

    pub fn seek(&mut self, to: f64, cx: &mut Context<Self>) {
        self.engine.seek(to);
        self.status.position = to;
        cx.notify();
    }

    pub fn set_volume(&mut self, v: f32, cx: &mut Context<Self>) {
        self.volume = v.clamp(0.0, 1.0);
        self.engine.set_volume(self.volume);
        cx.notify();
    }

    /// Any change to what comes next goes through here, so the sound engine always knows about it.
    pub fn change_queue(&mut self, change: impl FnOnce(&mut Queue), cx: &mut Context<Self>) {
        change(&mut self.queue);
        self.line_up();
        self.save();
        cx.notify();
    }

    pub fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.change_queue(
            |q| {
                q.repeat = match q.repeat {
                    Repeat::Off => Repeat::Lineup,
                    Repeat::Lineup => Repeat::Track,
                    Repeat::Track => Repeat::Off,
                }
            },
            cx,
        );
    }

    fn source(&mut self, track: TrackId) -> Option<Source> {
        let t = self.library.tracks.get(&track)?;
        self.tokens += 1;
        let whole_album = self.queue.lineup_is_album && !self.queue.shuffle();
        Some(Source { token: self.tokens, path: t.path.clone(), gain: t.tags.levels.multiplier(whole_album) })
    }

    fn start(&mut self, at: f64, paused: bool) {
        self.lined_up = None;
        self.next_failed = false;
        let Some(track) = self.queue.current() else { return };
        let Some(source) = self.source(track) else { return };
        self.begin_listen(source.token);
        self.engine.play(source, at, paused);
        self.status.token = Some(self.current);
        self.status.position = at;
        self.status.length = 0.0;
        self.status.playing = !paused;
        self.line_up();
        self.save();
    }

    fn line_up(&mut self) {
        let want = self.queue.next(false);
        if want == self.lined_up.map(|(_, s, t)| (s, t)) {
            return;
        }
        self.next_failed = false;
        self.lined_up = None;
        let source = want.and_then(|(_, t)| self.source(t));
        if let (Some((step, track)), Some(s)) = (want, &source) {
            self.lined_up = Some((s.token, step, track));
        }
        self.engine.set_next(source);
    }

    fn on_event(&mut self, e: Event, cx: &mut Context<Self>) {
        match e {
            Event::Started(token) => {
                self.failures = 0;
                if let Some((next, step, _)) = self.lined_up
                    && next == token
                {
                    self.record(true);
                    self.queue.take(step);
                    self.begin_listen(token);
                    self.lined_up = None;
                    self.line_up();
                    self.save();
                }
            }
            Event::Finished => {
                self.record(true);
                if self.next_failed {
                    self.skip(cx);
                } else {
                    self.queue.finish();
                    self.save();
                }
            }
            Event::Failed { token, reason } => {
                let is_next = self.lined_up.is_some_and(|l| l.0 == token);
                let track = if is_next { self.lined_up.map(|l| l.2) } else { self.queue.current() };
                let name = track.and_then(|t| self.library.tracks.get(&t)).map_or_else(String::new, |t| t.tags.title.clone());
                eprintln!("{name}: {reason}");
                self.say(format!("Skipped “{name}” because it couldn't be played."), cx);
                if is_next {
                    self.next_failed = true;
                } else if token == self.current {
                    self.failures += 1;
                    if self.failures < 10 {
                        self.skip(cx);
                    } else {
                        self.engine.stop();
                        self.say("Stopped, because ten tracks in a row couldn't be played.", cx);
                    }
                }
            }
            Event::NoOutput(reason) => {
                eprintln!("{reason}");
                self.say("No speakers or headphones found. Music resumes when you connect some.", cx);
            }
        }
        self.status = self.engine.status();
        cx.notify();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let passed = self.last_tick.elapsed().as_secs_f64();
        self.last_tick = Instant::now();
        let was_playing = self.status.playing;
        let gaps = self.status.underruns;
        self.status = self.engine.status();
        if self.status.underruns > gaps {
            eprintln!("the sound ran dry {} times", self.status.underruns);
        }
        if self.status.playing && self.status.token == Some(self.current) {
            self.heard += passed.min(1.0);
        }
        if self.status.playing && self.last_saved.elapsed() > Duration::from_secs(5) {
            self.save();
        }
        if self.status.playing || was_playing {
            cx.notify();
        }
    }

    // ---- remembering ----

    fn begin_listen(&mut self, token: u64) {
        self.current = token;
        self.heard = 0.0;
        self.started_at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    }

    fn record(&mut self, finished: bool) {
        let heard = std::mem::take(&mut self.heard);
        let Some(track) = self.queue.current().filter(|_| heard > 0.0) else { return };
        let play = Play {
            track,
            started_at: self.started_at,
            heard,
            finished,
            was_pick: self.queue.current_is_pick(),
            lineup: self.queue.lineup_name.clone(),
            lineup_is_album: self.queue.lineup_is_album,
            shuffled: self.queue.shuffle(),
        };
        if let Err(e) = self.store.record(&play) {
            eprintln!("couldn't record a play: {e:#}");
        }
    }

    fn save(&mut self) {
        self.last_saved = Instant::now();
        let saved = self
            .store
            .set_state("queue", &self.queue)
            .and_then(|_| self.store.set_state("position", &self.position()))
            .and_then(|_| self.store.set_state("volume", &self.volume));
        if let Err(e) = saved {
            eprintln!("couldn't save the queue: {e:#}");
        }
    }

    pub fn closing(&mut self) {
        self.save();
        self.record(false);
    }
}
