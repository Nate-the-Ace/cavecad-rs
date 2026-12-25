//! The cave void built by the app itself instead of the page's worker: the same engine (`cave_wasm::native`) as native
//! code, on several cores. The engine is one per thread, so one thread is kept for it (`engine`); commands only pass it
//! messages. The page asks for the next news (`void_next`) and gets it when there is some, so it is never sent more than
//! it can draw. Phones and tablets say `unsupported` and the page keeps its worker (`apps/web/src/lib/void.svelte.ts`).

#[cfg(desktop)]
pub use native::Engine;
use tauri::ipc::{Request, Response};

/// Nothing to keep where the page builds it.
#[cfg(not(desktop))]
#[derive(Default)]
pub struct Engine;

/// Takes a clip's depth file (the body; `x-key` and `x-sha`, `%`-escaped, in headers).
#[tauri::command]
pub async fn void_depth(
    engine: tauri::State<'_, Engine>,
    request: Request<'_>,
) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let (key, sha) = (
            crate::header(&request, "x-key")?,
            crate::header(&request, "x-sha")?,
        );
        let bytes = crate::body(&request)?.to_vec();
        engine.tell(native::Msg::Depth { key, sha, bytes })
    }
    #[cfg(not(desktop))]
    {
        let _ = (engine, request);
        Err("unsupported".into())
    }
}

/// Starts a build, ending the one before. The body: the length of the ask (4 bytes, little-endian), the ask (JSON), then
/// the cave's ops.
#[tauri::command]
pub async fn void_begin(
    engine: tauri::State<'_, Engine>,
    request: Request<'_>,
) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let (ask, ops) = native::read_begin(crate::body(&request)?)?;
        engine.tell(native::Msg::Begin { ask, ops })
    }
    #[cfg(not(desktop))]
    {
        let _ = (engine, request);
        Err("unsupported".into())
    }
}

/// The next news of build `run`, when there is some (see `native::frame` for its bytes). An error when the build was
/// ended or replaced meanwhile.
#[tauri::command]
pub async fn void_next(engine: tauri::State<'_, Engine>, run: u64) -> Result<Response, String> {
    #[cfg(desktop)]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        engine.tell(native::Msg::Next { run, tx })?;
        rx.await
            .map(Response::new)
            .map_err(|_| "that build has ended".to_string())
    }
    #[cfg(not(desktop))]
    {
        let _ = (engine, run);
        Err("unsupported".into())
    }
}

/// Ends the build, if there is one.
#[tauri::command]
pub async fn void_stop(engine: tauri::State<'_, Engine>) -> Result<(), String> {
    #[cfg(desktop)]
    {
        engine.tell(native::Msg::Stop)
    }
    #[cfg(not(desktop))]
    {
        let _ = engine;
        Ok(())
    }
}

#[cfg(desktop)]
mod native {
    use cave_wasm::native as void;
    use serde::{Deserialize, Serialize};
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::{Duration, Instant};
    use tokio::sync::oneshot;

    /// News is sent at most this often while building.
    const NEWS: Duration = Duration::from_millis(100);
    /// Patches are sent at most this often, and never so often that the page spends more than a sixth of its time on them.
    const DRAW: Duration = Duration::from_millis(400);
    /// The most sent at once. The page stands still while it takes a message in, so a large passage goes in pieces.
    const PIECE: usize = 4 << 20;
    /// About how long the engine works before it looks for messages.
    const TURN: Duration = Duration::from_millis(60);

    /// The cores: all but two, which stay free for the window and the person's other programs.
    struct Cores(usize);

    impl Cores {
        fn new() -> Self {
            let all = std::thread::available_parallelism().map_or(1, |n| n.get());
            Cores(all.saturating_sub(2).max(1))
        }
    }

    impl void::Crew for Cores {
        fn hands(&self) -> usize {
            self.0
        }
        fn run(&self, count: usize, job: &(dyn Fn(usize) + Sync)) {
            let hands = self.0.min(count);
            if hands <= 1 {
                return (0..count).for_each(job);
            }
            let next = AtomicUsize::new(0);
            let work = || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= count {
                        return;
                    }
                    job(i);
                }
            };
            std::thread::scope(|s| {
                for _ in 1..hands {
                    s.spawn(work);
                }
                work();
            });
        }
    }

    /// What to build, as the page asks.
    #[derive(Clone, Debug, Deserialize, PartialEq)]
    pub struct Ask {
        /// The page's number for this build.
        pub run: u64,
        adjusted: bool,
        filter: String,
        /// Whether `filter` hides part of the cave (the shown part is then built as well, and drawn).
        filtered: bool,
        cell: f64,
        mode: String,
        /// The depth files that count; any other is forgotten.
        depth: Vec<String>,
    }

    /// What the engine's thread is told.
    pub enum Msg {
        Depth {
            key: String,
            sha: String,
            bytes: Vec<u8>,
        },
        Begin {
            ask: Ask,
            ops: String,
        },
        Next {
            run: u64,
            tx: oneshot::Sender<Vec<u8>>,
        },
        Stop,
    }

    /// The door to the engine's thread, which starts with the first message.
    #[derive(Default)]
    pub struct Engine(Mutex<Option<Sender<Msg>>>);

    impl Engine {
        pub fn tell(&self, msg: Msg) -> Result<(), String> {
            let mut at = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if at.is_none() {
                let (tx, rx) = channel();
                std::thread::Builder::new()
                    .name("cave void".into())
                    .stack_size(8 << 20)
                    .spawn(move || engine(rx))
                    .map_err(|e| e.to_string())?;
                *at = Some(tx);
            }
            // a thread that has gone stays gone: the page turns to its worker
            at.as_ref()
                .and_then(|tx| tx.send(msg).ok())
                .ok_or_else(|| "the void engine has stopped".into())
        }
    }

    /// Reads a `void_begin` body.
    pub fn read_begin(body: &[u8]) -> Result<(Ask, String), String> {
        let bad = || "unreadable void request".to_string();
        let (len, rest) = body.split_first_chunk::<4>().ok_or_else(bad)?;
        let len = u32::from_le_bytes(*len) as usize;
        let (ask, ops) = rest.split_at_checked(len).ok_or_else(bad)?;
        let ask = serde_json::from_slice(ask).map_err(|e| e.to_string())?;
        Ok((ask, String::from_utf8(ops.to_vec()).map_err(|_| bad())?))
    }

    /// The head of a piece of news.
    #[derive(Serialize)]
    struct Head<'a> {
        run: u64,
        progress: f64,
        /// Built, and everything to draw has been sent: the last news.
        finished: bool,
        /// The whole cave's numbers, and the shown part's (JSON texts).
        whole: Option<String>,
        shown: Option<String>,
        error: Option<&'a str>,
        /// What the bytes after the head are a piece of; none when there is nothing new to draw.
        piece: Option<Piece<'a>>,
    }

    /// Part of something to draw.
    #[derive(Serialize)]
    struct Piece<'a> {
        /// `tube` (the plain passage, sent once, before the first patches) or `patches` (all those finished so far).
        kind: &'static str,
        /// Where these bytes go, and how many there are when it is whole.
        at: usize,
        total: usize,
        /// Numbers in each of the three buffers it begins with (positions, normals, colours: little-endian singles).
        /// After them, in `patches`, a byte per triangle of the tube: 1 where a patch is drawn instead.
        floats: usize,
        filled: usize,
        notes: &'a str,
    }

    /// Something to draw, on its way.
    struct Parcel {
        kind: &'static str,
        bytes: Vec<u8>,
        at: usize,
        floats: usize,
        filled: usize,
        notes: String,
    }

    impl Parcel {
        fn new(kind: &'static str, buffers: &[Vec<f32>; 3], hidden: &[u8]) -> Self {
            let floats = buffers[0].len();
            let mut bytes = Vec::with_capacity(floats * 12 + hidden.len());
            for x in buffers.iter().flatten() {
                bytes.extend(x.to_le_bytes());
            }
            bytes.extend(hidden);
            Parcel {
                kind,
                bytes,
                at: 0,
                floats,
                filled: 0,
                notes: "[]".into(),
            }
        }
    }

    /// News as bytes: the head's length (4 bytes, little-endian), the head (JSON), the piece.
    fn frame(head: &Head, piece: &[u8]) -> Vec<u8> {
        let text = serde_json::to_vec(head).unwrap_or_default();
        let mut out = Vec::with_capacity(4 + text.len() + piece.len());
        out.extend((text.len() as u32).to_le_bytes());
        out.extend(text);
        out.extend(piece);
        out
    }

    /// The build being made.
    struct Job {
        ask: Ask,
        error: Option<String>,
        progress: f64,
        finished: bool,
        /// Patches finished in the build that is drawn.
        drawn: usize,
        /// Patches in the parcel last made.
        sent: usize,
        parcels: VecDeque<Parcel>,
        /// When the last patches were made up, and how long the page took over them (known once it asks again).
        made: Option<Instant>,
        took: Duration,
        told: Option<Instant>,
        /// The last news has gone out: there is no more.
        over: bool,
    }

    impl Job {
        fn new(ask: Ask, error: Option<String>) -> Self {
            Job {
                ask,
                error,
                progress: 0.0,
                finished: false,
                drawn: 0,
                sent: 0,
                parcels: VecDeque::new(),
                made: None,
                took: Duration::ZERO,
                told: None,
                over: false,
            }
        }

        fn building(&self) -> bool {
            !self.finished && self.error.is_none()
        }

        fn scopes(&self) -> &'static [&'static str] {
            if self.ask.filtered {
                &["all", "shown"]
            } else {
                &["all"]
            }
        }

        fn work(&mut self, units: usize, crew: &Cores) {
            let (mut done, mut total) = (0, 0);
            self.finished = true;
            for s in self.scopes() {
                let p = void::step(s, units, crew);
                done += p.done;
                total += p.total;
                self.drawn = p.drawn; // the last scope is the one drawn
                self.finished &= p.finished;
            }
            self.progress = if total > 0 {
                done as f64 / total as f64
            } else {
                0.0
            };
        }

        /// The page asks: it is done with what it was sent before.
        fn asked(&mut self) {
            if self.parcels.is_empty()
                && self.took.is_zero()
                && let Some(made) = self.made
            {
                self.took = made.elapsed();
            }
        }

        /// Makes up what there is to draw, when there is something new and the page has had time for it. The page draws
        /// the plain tube itself until then, so a cave whose clips change nothing is never sent any.
        fn pack(&mut self) {
            let rested = self
                .made
                .is_none_or(|m| m.elapsed() >= DRAW.max(self.took * 6));
            if !self.parcels.is_empty() || self.drawn == self.sent || !(self.finished || rested) {
                return;
            }
            let scope = if self.ask.filtered { "shown" } else { "all" };
            if self.sent == 0 {
                let t = void::tube(scope);
                self.parcels.push_back(Parcel {
                    filled: t.filled,
                    notes: t.notes,
                    ..Parcel::new("tube", &t.buffers, &[])
                });
            }
            let (hidden, buffers) = void::patches(scope, &self.ask.mode);
            self.parcels
                .push_back(Parcel::new("patches", &buffers, &hidden));
            (self.sent, self.made, self.took) = (self.drawn, Some(Instant::now()), Duration::ZERO);
        }

        fn due(&self) -> bool {
            !self.building()
                || !self.parcels.is_empty()
                || self.told.is_none_or(|t| t.elapsed() >= NEWS)
        }

        fn news(&mut self) -> Vec<u8> {
            self.told = Some(Instant::now());
            let sound = self.error.is_none();
            let more = self.parcels.len() > 1
                || self
                    .parcels
                    .front()
                    .is_some_and(|p| p.bytes.len() - p.at > PIECE);
            self.over = !sound || (self.finished && !more && self.sent == self.drawn);
            let (piece, bytes): (Option<Piece>, &[u8]) = match self.parcels.front() {
                Some(p) => {
                    let end = (p.at + PIECE).min(p.bytes.len());
                    let piece = Piece {
                        kind: p.kind,
                        at: p.at,
                        total: p.bytes.len(),
                        floats: p.floats,
                        filled: p.filled,
                        notes: &p.notes,
                    };
                    (Some(piece), &p.bytes[p.at..end])
                }
                None => (None, &[]),
            };
            let out = frame(
                &Head {
                    run: self.ask.run,
                    progress: self.progress,
                    finished: sound && self.over,
                    whole: sound.then(|| void::stats("all")),
                    shown: (sound && self.ask.filtered).then(|| void::stats("shown")),
                    error: self.error.as_deref(),
                    piece,
                },
                bytes,
            );
            if let Some(p) = self.parcels.front_mut() {
                p.at += PIECE;
                if p.at >= p.bytes.len() {
                    self.parcels.pop_front();
                }
            }
            out
        }
    }

    /// The engine's thread: takes messages, and builds whenever there is a build to do.
    fn engine(rx: Receiver<Msg>) {
        let crew = Cores::new();
        let mut opened = String::new();
        let mut held: HashMap<String, String> = HashMap::new(); // depth key -> clip sha
        let mut job: Option<Job> = None;
        let mut waiting: Option<oneshot::Sender<Vec<u8>>> = None;
        let mut units = crew.0 * 4;
        loop {
            let busy = job.as_ref().is_some_and(Job::building);
            let msg = if busy {
                rx.try_recv().ok()
            } else {
                match rx.recv() {
                    Ok(m) => Some(m),
                    Err(_) => return,
                }
            };
            match msg {
                Some(Msg::Depth { key, sha, bytes }) => {
                    if held.get(&key) != Some(&sha) {
                        // one that cannot be read is left out, as in the page's worker
                        let _ = void::depth_load(&key, &bytes, &sha);
                        held.insert(key, sha);
                    }
                }
                Some(Msg::Begin { ask, ops }) => {
                    if job.as_ref().is_some_and(|j| j.ask.run > ask.run) {
                        continue; // overtaken by a newer one on the way here
                    }
                    waiting = None;
                    let mut error = None;
                    if ops != opened {
                        error = void::open(&ops).err();
                        opened = if error.is_none() { ops } else { String::new() };
                    }
                    let keep: HashSet<&String> = ask.depth.iter().collect();
                    held.retain(|k, _| {
                        let stays = keep.contains(k);
                        if !stays {
                            void::depth_drop(k);
                        }
                        stays
                    });
                    if error.is_none() {
                        void::begin("all", ask.adjusted, "{}", ask.cell);
                        if ask.filtered {
                            void::begin("shown", ask.adjusted, &ask.filter, ask.cell);
                        }
                    }
                    job = Some(Job::new(ask, error));
                }
                Some(Msg::Next { run, tx }) => {
                    // for another build, or one with nothing more to say: dropped, which tells the page
                    if let Some(j) = job.as_mut().filter(|j| j.ask.run == run && !j.over) {
                        j.asked();
                        waiting = Some(tx);
                    }
                }
                Some(Msg::Stop) => (job, waiting) = (None, None),
                None => {
                    if let Some(j) = &mut job {
                        let t = Instant::now();
                        j.work(units, &crew);
                        let took = t.elapsed();
                        if took < TURN / 2 {
                            units = (units * 2).min(4096);
                        } else if took > TURN * 2 {
                            units = (units / 2).max(crew.0);
                        }
                    }
                }
            }
            if let Some(j) = &mut job
                && waiting.is_some()
            {
                if j.error.is_none() {
                    j.pack();
                }
                if j.due()
                    && let Some(tx) = waiting.take()
                {
                    let _ = tx.send(j.news());
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn ask(run: u64) -> Ask {
            Ask {
                run,
                adjusted: true,
                filter: "{}".into(),
                filtered: false,
                cell: 0.05,
                mode: "surface".into(),
                depth: Vec::new(),
            }
        }

        /// The ops of a test cave.
        fn ops() -> String {
            cave_wasm::open_demo(include_str!(
                "../../../../crates/cave-survey/tests/golden/PlumblinePit.json"
            ));
            cave_wasm::sync_snapshot()
        }

        fn next(e: &Engine, run: u64) -> Option<(serde_json::Value, usize)> {
            let (tx, rx) = oneshot::channel();
            e.tell(Msg::Next { run, tx }).unwrap();
            let bytes = rx.blocking_recv().ok()?;
            let len = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
            let head = serde_json::from_slice(&bytes[4..4 + len]).unwrap();
            Some((head, bytes.len() - 4 - len))
        }

        #[test]
        fn a_begin_body_is_read_back() {
            let text = br#"{"run":7,"adjusted":true,"filter":"{}","filtered":false,"cell":0.05,"mode":"surface","depth":[]}"#;
            let mut body = (text.len() as u32).to_le_bytes().to_vec();
            body.extend(text);
            body.extend(b"[]");
            assert_eq!(read_begin(&body).unwrap(), (ask(7), "[]".to_string()));
            assert!(read_begin(&body[..20]).is_err());
            assert!(read_begin(&[1]).is_err());
        }

        #[test]
        fn a_cave_is_built_and_a_newer_build_ends_the_older() {
            let (e, ops) = (Engine::default(), ops());
            e.tell(Msg::Begin {
                ask: ask(1),
                ops: ops.clone(),
            })
            .unwrap();
            let (first, bytes) = next(&e, 1).unwrap();
            assert_eq!(first["run"], 1);
            assert_eq!(bytes, 0, "the page draws the plain tube itself");
            e.tell(Msg::Begin {
                ask: ask(2),
                ops: ops.clone(),
            })
            .unwrap();
            assert!(next(&e, 1).is_none(), "the older build has ended");
            let last = loop {
                let (head, bytes) = next(&e, 2).unwrap();
                assert_eq!(
                    bytes, 0,
                    "no clip changed anything: nothing to draw is sent"
                );
                if head["finished"] == true {
                    break head;
                }
            };
            assert_eq!(last["progress"], 1.0);
            assert!(next(&e, 2).is_none(), "nothing more to say");
            // the page's own way, one core and one unit at a time, comes to the same numbers
            assert_eq!(cave_wasm::sync_load(&ops), "ok");
            void::begin("all", true, "{}", 0.05);
            while !void::step("all", 1, &Cores(1)).finished {}
            assert_eq!(last["whole"], void::stats("all"));
        }

        #[test]
        fn a_large_parcel_goes_in_pieces_and_the_last_news_comes_with_its_end() {
            let mut j = Job::new(ask(1), None);
            let floats = PIECE / 12 + 9; // three buffers of it: a little over one piece
            let buffers = [1.0f32, 2.0, 3.0].map(|x| vec![x; floats]);
            j.parcels.push_back(Parcel::new("tube", &buffers, &[]));
            j.parcels
                .push_back(Parcel::new("patches", &buffers, &[1, 0]));
            (j.finished, j.drawn, j.sent) = (true, 4, 4);
            let mut got: HashMap<String, Vec<u8>> = HashMap::new();
            let mut count = 0;
            while !j.over {
                let news = j.news();
                count += 1;
                let len = u32::from_le_bytes(news[..4].try_into().unwrap()) as usize;
                let head: serde_json::Value = serde_json::from_slice(&news[4..4 + len]).unwrap();
                let bytes = &news[4 + len..];
                assert!(bytes.len() <= PIECE);
                assert_eq!(head["finished"], count == 4);
                let kind = head["piece"]["kind"].as_str().unwrap().to_string();
                let whole = got.entry(kind).or_default();
                assert_eq!(head["piece"]["at"], whole.len());
                whole.extend(bytes);
            }
            assert_eq!(got["tube"].len(), floats * 12);
            assert_eq!(got["patches"].len(), floats * 12 + 2);
            assert_eq!(got["patches"][floats * 12..], [1, 0]);
        }

        #[test]
        fn a_cave_that_cannot_be_read_says_so_and_the_next_one_works() {
            let e = Engine::default();
            e.tell(Msg::Begin {
                ask: ask(1),
                ops: "nonsense".into(),
            })
            .unwrap();
            assert!(next(&e, 1).unwrap().0["error"].is_string());
            e.tell(Msg::Begin {
                ask: ask(2),
                ops: "[]".into(),
            })
            .unwrap();
            assert!(next(&e, 2).unwrap().0["error"].is_null());
            e.tell(Msg::Stop).unwrap();
            assert!(next(&e, 2).is_none());
        }
    }
}
