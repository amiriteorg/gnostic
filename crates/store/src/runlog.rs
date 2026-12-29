//! A run on disk: a log that only grows, and objects named by their content.
//!
//! `run.json` says what is being run. Each line of `log.jsonl` commits one chunk of generations together with every
//! participant's state at its end, and starts with a digest of the rest of the line. Objects are written before the
//! line that names them, so a crash can only lose the last, unfinished chunk.
use gnostic_coupler::{Event, Generation, Ledger, Signal, StateRef, Tick};
use gnostic_world::Digest;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// What stays of one generation. Its states are kept only where a chunk ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub number: u64,
    pub start: Tick,
    pub end: Tick,
    pub iterations: u32,
    pub residual: f64,
    pub worst: String,
    pub local_error: f64,
    pub doubled: Option<f64>,
    pub rejected: u32,
    pub events: Vec<Event>,
    pub ledgers: BTreeMap<String, Ledger>,
    pub traces: BTreeMap<String, Signal>,
}
impl From<Generation> for Record {
    fn from(g: Generation) -> Self {
        Self {
            number: g.number,
            start: g.start,
            end: g.end,
            iterations: g.iterations,
            residual: g.residual,
            worst: g.worst,
            local_error: g.local_error,
            doubled: g.doubled,
            rejected: g.rejected,
            events: g.events,
            ledgers: g.ledgers,
            traces: g.traces,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chunk {
    pub first: u64,
    pub last: u64,
    pub start: Tick,
    pub end: Tick,
    pub records: Digest,
    pub states: BTreeMap<String, Digest>,
}

pub struct RunLog {
    dir: PathBuf,
    every: usize,
    pending: Vec<Record>,
    states: Vec<StateRef>,
}
/// What could be read back.
#[derive(Debug)]
pub struct Opened {
    pub manifest: String,
    pub chunks: Vec<Chunk>,
    /// Bytes of an unfinished or damaged end, and why they were not used.
    pub damaged: Option<(usize, String)>,
    dir: PathBuf,
}

type Res<T> = Result<T, String>;
fn say<T>(r: std::io::Result<T>, p: &Path) -> Res<T> {
    r.map_err(|e| format!("{}: {e}", p.display()))
}
/// Write beside the target, then move into place, so that no reader sees half a file.
pub fn write_whole(path: &Path, bytes: &[u8]) -> Res<()> {
    let part = path.with_extension("part");
    let mut f = say(fs::File::create(&part), &part)?;
    say(f.write_all(bytes), &part)?;
    say(f.sync_data(), &part)?;
    say(fs::rename(&part, path), path)
}
fn object(dir: &Path, d: &Digest) -> PathBuf {
    let name = d.to_string();
    dir.join("objects").join(&name[..2]).join(&name[2..])
}
fn put(dir: &Path, bytes: &[u8]) -> Res<Digest> {
    let d = Digest::of_bytes(bytes);
    let path = object(dir, &d);
    if !path.exists() {
        say(fs::create_dir_all(path.parent().unwrap()), &path)?;
        write_whole(&path, bytes)?;
    }
    Ok(d)
}
fn get(dir: &Path, d: &Digest) -> Res<String> {
    let path = object(dir, d);
    let text = say(fs::read_to_string(&path), &path)?;
    if Digest::of_bytes(text.as_bytes()) == *d {
        Ok(text)
    } else {
        Err(format!("object {} was altered", d.short()))
    }
}

impl RunLog {
    /// Start a new run. An existing folder is never written over.
    pub fn create(dir: &Path, manifest: &str, every: usize) -> Res<Self> {
        if dir.join("run.json").exists() || dir.join("log.jsonl").exists() {
            return Err(format!("{} already holds a run", dir.display()));
        }
        say(fs::create_dir_all(dir), dir)?;
        write_whole(&dir.join("run.json"), manifest.as_bytes())?;
        Ok(Self { dir: dir.into(), every: every.max(1), pending: vec![], states: vec![] })
    }
    pub fn push(&mut self, g: Generation) -> Res<()> {
        self.states.clone_from(&g.states);
        self.pending.push(g.into());
        if self.pending.len() >= self.every { self.flush() } else { Ok(()) }
    }
    /// Commit whatever is waiting.
    pub fn flush(&mut self) -> Res<()> {
        let (Some(a), Some(b)) = (self.pending.first(), self.pending.last()) else { return Ok(()) };
        let text = serde_json::to_string(&self.pending).map_err(|e| e.to_string())?;
        let mut states = BTreeMap::new();
        for s in &self.states {
            let text = serde_json::to_string(s).map_err(|e| e.to_string())?;
            states.insert(s.participant.clone(), put(&self.dir, text.as_bytes())?);
        }
        let chunk = Chunk {
            first: a.number,
            last: b.number,
            start: a.start,
            end: b.end,
            records: put(&self.dir, text.as_bytes())?,
            states,
        };
        let line = serde_json::to_string(&chunk).map_err(|e| e.to_string())?;
        let path = self.dir.join("log.jsonl");
        let mut f = say(fs::OpenOptions::new().create(true).append(true).open(&path), &path)?;
        say(f.write_all(format!("{} {line}\n", Digest::of_bytes(line.as_bytes())).as_bytes()), &path)?;
        say(f.sync_data(), &path)?;
        self.pending.clear();
        Ok(())
    }
    /// Read a run without changing it.
    pub fn read(dir: &Path) -> Res<Opened> {
        let path = dir.join("run.json");
        let manifest = say(fs::read_to_string(&path), &path)?;
        let bytes = fs::read(dir.join("log.jsonl")).unwrap_or_default();
        let (mut chunks, mut at, mut damaged): (Vec<Chunk>, _, _) = (vec![], 0, None);
        while at < bytes.len() {
            let end = bytes[at..].iter().position(|b| *b == b'\n').map(|k| at + k);
            let parsed = end.ok_or("the last line is not finished".to_string()).and_then(|end| {
                let line = std::str::from_utf8(&bytes[at..end]).map_err(|e| e.to_string())?;
                let (sum, body) = line.split_once(' ').ok_or("a line has no digest")?;
                if Digest::of_bytes(body.as_bytes()).to_string() != sum {
                    return Err("a line does not match its digest".into());
                }
                let c: Chunk = serde_json::from_str(body).map_err(|e| e.to_string())?;
                if c.first != chunks.last().map_or(c.first, |l| l.last + 1) {
                    return Err(format!("generation {} does not follow the one before", c.first));
                }
                // A line counts only if everything it names is there.
                for d in c.states.values().chain([&c.records]) {
                    get(dir, d)?;
                }
                Ok((c, end + 1))
            });
            match parsed {
                Ok((c, next)) => {
                    chunks.push(c);
                    at = next;
                }
                Err(e) => {
                    damaged = Some((bytes.len() - at, e));
                    break;
                }
            }
        }
        Ok(Opened { manifest, chunks, damaged, dir: dir.into() })
    }
    /// Open a run to carry on with it. A damaged end is moved aside, and the log ends at the last complete chunk.
    pub fn recover(dir: &Path, every: usize) -> Res<(Self, Opened)> {
        let o = Self::read(dir)?;
        if let Some((tail, _)) = &o.damaged {
            let path = dir.join("log.jsonl");
            let bytes = say(fs::read(&path), &path)?;
            let keep = bytes.len() - tail;
            write_whole(&dir.join("log.damaged"), &bytes[keep..])?;
            write_whole(&path, &bytes[..keep])?;
        }
        Ok((Self { dir: dir.into(), every: every.max(1), pending: vec![], states: vec![] }, o))
    }
}
impl Opened {
    pub fn records(&self, c: &Chunk) -> Res<Vec<Record>> {
        serde_json::from_str(&get(&self.dir, &c.records)?).map_err(|e| e.to_string())
    }
    pub fn states(&self, c: &Chunk) -> Res<Vec<StateRef>> {
        c.states
            .values()
            .map(|d| serde_json::from_str(&get(&self.dir, d)?).map_err(|e| e.to_string()))
            .collect()
    }
}
