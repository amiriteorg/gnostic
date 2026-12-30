//! Runs on disk: what was asked, what came out, a branch from one, and two of them side by side.
use crate::board_read::{Derived, EXPERIMENT, Setup, fast};
use crate::timeline::{CycleModel, Moment, Options, Summary, run, slow};
use gnostic_coupler::{ModelSpec, Recording, Settings, Tick};
use gnostic_store::{Fixtures, RunLog, write_whole};
use gnostic_world::{Digest, Experiment};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
};

/// Generations in one chunk of the log.
const EVERY: usize = 64;

/// Everything needed to repeat a run, written before it starts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Receipt {
    pub schema: u32,
    pub experiment: Experiment,
    /// Digest of the receipt this run was branched from, and what was changed: old value and new.
    pub parent: Option<Digest>,
    pub changed: BTreeMap<String, [f64; 2]>,
    pub workload: Digest,
    pub derived: Derived,
    pub refine: u32,
    pub feedback: bool,
    pub until_s: f64,
    pub models: Vec<ModelSpec>,
    pub read_settings: Settings,
    pub slow_settings: Settings,
    /// Random numbers drawn: none.
    pub seeds: Vec<u64>,
    pub source: Digest,
    pub machine: String,
    pub evidence: String,
}

/// Who runs it: the source it was built from, and the machine.
#[derive(Clone, Debug)]
pub struct Origin {
    pub source: Digest,
    pub machine: String,
}
impl Origin {
    /// The source tree at `root`, and this machine.
    pub fn here(root: &Path) -> Result<Self, String> {
        Ok(Self { source: source(root)?, machine: machine() })
    }
}
/// One digest over every source file that can change a result.
pub fn source(root: &Path) -> Result<Digest, String> {
    let mut files = vec![root.join("Cargo.lock"), root.join("Cargo.toml")];
    let mut folders: Vec<PathBuf> =
        ["crates", "packs", "experiments", "apps"].iter().map(|d| root.join(d)).collect();
    while let Some(dir) = folders.pop() {
        for e in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let p = e.map_err(|e| e.to_string())?.path();
            if p.is_dir() {
                folders.push(p);
            } else if p.extension().is_some_and(|x| ["rs", "toml", "json", "wgsl"].iter().any(|k| x == *k)) {
                files.push(p);
            }
        }
    }
    files.sort();
    let mut all = vec![];
    for f in files {
        let bytes = std::fs::read(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        let name = name(f.strip_prefix(root).unwrap_or(&f));
        all.extend_from_slice(format!("{name} {}\n", Digest::of_bytes(&bytes)).as_bytes());
    }
    Ok(Digest::of_bytes(&all))
}

/// A file's name inside the tree, the same on every system: Windows puts another sign between folders.
fn name(inside: &Path) -> String {
    inside.display().to_string().replace('\\', "/")
}

/// Model and system, and nothing that names a person or a host.
pub fn machine() -> String {
    let ask = |program: &str, args: &[&str]| {
        Command::new(program)
            .args(args)
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    let chip = ask("sysctl", &["-n", "machdep.cpu.brand_string"]);
    let version = ask("sw_vers", &["-productVersion"]);
    format!("{} {} {chip} {version}", std::env::consts::OS, std::env::consts::ARCH).trim().into()
}

#[derive(Clone, Debug)]
pub struct Ask {
    pub refine: u32,
    pub feedback: bool,
    pub until_s: f64,
}

struct From<'a> {
    parent: Option<Digest>,
    changed: BTreeMap<String, [f64; 2]>,
    known: Vec<CycleModel>,
    derived: &'a Derived,
}

fn start(
    e: &Experiment,
    ask: &Ask,
    origin: &Origin,
    from: From,
    dir: &Path,
    say: impl FnMut(&str),
) -> Result<Summary, String> {
    let s = Setup::new(e, from.derived, ask.refine)?;
    let begin = [s.start; 3];
    let levels = [0.0; crate::board_read::LEVELS.len()];
    let receipt = Receipt {
        schema: 1,
        experiment: e.clone(),
        parent: from.parent,
        changed: from.changed,
        workload: s.workload(),
        derived: from.derived.clone(),
        refine: s.refine,
        feedback: ask.feedback,
        until_s: ask.until_s,
        models: s.parts(0, 1, &levels, s.warm(begin, 0)).iter().map(|p| p.describe()).collect(),
        read_settings: fast(),
        slow_settings: slow(),
        seeds: vec![],
        source: origin.source,
        machine: origin.machine.clone(),
        evidence: "L2 per solver; the coupled run awaits an independent reviewer before it can be L3".into(),
    };
    let text = serde_json::to_string_pretty(&receipt).map_err(|e| e.to_string())? + "\n";
    let mut log = RunLog::create(dir, &text, EVERY)?;
    let options = Options { feedback: ask.feedback, until_s: ask.until_s, known: from.known };
    let out = run(&s, &options, Some(&mut log), say);
    // Whatever was committed before a failure is kept.
    log.flush()?;
    let out = out?;
    let text = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())? + "\n";
    write_whole(&dir.join("summary.json"), text.as_bytes())?;
    Ok(out)
}

pub fn fresh(
    fixtures: &Fixtures,
    ask: &Ask,
    origin: &Origin,
    dir: &Path,
    say: impl FnMut(&str),
) -> Result<Summary, String> {
    let e = Experiment::from_json(EXPERIMENT).map_err(|e| e.to_string())?;
    let derived = Derived::of(fixtures)?;
    start(
        &e,
        ask,
        origin,
        From { parent: None, changed: BTreeMap::new(), known: vec![], derived: &derived },
        dir,
        say,
    )
}

/// The same run with some parameters changed. The parent is read and never touched.
pub fn branch(
    parent: &Path,
    set: &[(String, f64)],
    origin: &Origin,
    dir: &Path,
    say: impl FnMut(&str),
) -> Result<Summary, String> {
    let p = Finished::open(parent)?;
    if set.is_empty() {
        return Err("a branch changes at least one parameter".into());
    }
    let (mut e, mut changed) = (p.receipt.experiment.clone(), BTreeMap::new());
    for (k, v) in set {
        let old = e.parameters.get(k).copied().unwrap_or(f64::NAN);
        e = e.with(k, *v).map_err(|e| e.to_string())?;
        changed.insert(k.clone(), [old, *v]);
    }
    let r = &p.receipt;
    let ask = Ask { refine: r.refine, feedback: r.feedback, until_s: r.until_s };
    let from = From { parent: Some(p.digest), changed, known: p.summary.models.clone(), derived: &r.derived };
    start(&e, &ask, origin, from, dir, say)
}

/// A run that reached its end.
pub struct Finished {
    pub receipt: Receipt,
    pub digest: Digest,
    pub summary: Summary,
    pub log: gnostic_store::Opened,
}
impl Finished {
    pub fn open(dir: &Path) -> Result<Self, String> {
        let log = RunLog::read(dir)?;
        if let Some((bytes, why)) = &log.damaged {
            return Err(format!("{}: {bytes} bytes at the end of the log are damaged: {why}", dir.display()));
        }
        let receipt: Receipt =
            serde_json::from_str(&log.manifest).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join("summary.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|_| format!("{} did not reach its end; it has no summary", dir.display()))?;
        let summary = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self { digest: Digest::of_bytes(log.manifest.as_bytes()), receipt, summary, log })
    }
    /// Every curve between two ticks, as committed.
    pub fn curves(&self, from: Tick, to: Tick) -> Result<Recording, String> {
        let mut out = Recording::default();
        for c in self.log.chunks.iter().filter(|c| c.end > from && c.start < to) {
            for r in self.log.records(c)?.iter().filter(|r| r.start >= from && r.end <= to) {
                out.add_curves(&r.traces);
                out.events.extend_from_slice(&r.events);
            }
        }
        Ok(out)
    }
}

/// Two reads at the same instant of the same workload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub a: Moment,
    pub b: Moment,
    /// Largest difference over the cycle at equal ticks.
    pub pad_apart_mv: f64,
    pub die_apart_mv: f64,
    pub bit_line_apart_mv: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
    pub a: Digest,
    pub b: Digest,
    pub workload: Digest,
    pub differs: BTreeMap<String, [f64; 2]>,
    pub rows: Vec<Row>,
}
/// Side by side at equal physical times. Refused unless both ran the same electrical workload from the same start.
pub fn compare(a: &Finished, b: &Finished) -> Result<Comparison, String> {
    if a.summary.workload != b.summary.workload {
        let (x, y) = (a.summary.workload.short(), b.summary.workload.short());
        return Err(format!("the runs repeat different cycles ({x} and {y}), so equal times do not match"));
    }
    let (x, y) = (&a.summary.moments, &b.summary.moments);
    if !x.iter().map(|m| m.tick).eq(y.iter().map(|m| m.tick)) {
        return Err("the runs were read at different instants".into());
    }
    let cycle = Setup::new(&a.receipt.experiment, &a.receipt.derived, a.receipt.refine)?.cycle();
    let apart = |p: &Recording, q: &Recording, name: &str| {
        // Windows may end at different ticks, so both are read at the ticks of the first.
        p.curves[name].iter().map(|c| (c.1 - q.at(name, c.0)).abs()).fold(0.0, f64::max) * 1e3
    };
    let rows = x.iter().zip(y).map(|(m, n)| {
        let (p, q) = (a.curves(m.tick, m.tick + cycle)?, b.curves(m.tick, m.tick + cycle)?);
        Ok(Row {
            a: m.clone(),
            b: n.clone(),
            pad_apart_mv: apart(&p, &q, "pcb.pad.V"),
            die_apart_mv: apart(&p, &q, "dram.vdd"),
            bit_line_apart_mv: apart(&p, &q, "dram.BL.V"),
        })
    });
    let (e, f) = (&a.receipt.experiment.parameters, &b.receipt.experiment.parameters);
    Ok(Comparison {
        a: a.digest,
        b: b.digest,
        workload: a.summary.workload,
        differs: e.iter().filter(|(k, v)| f[*k] != **v).map(|(k, v)| (k.clone(), [*v, f[k]])).collect(),
        rows: rows.collect::<Result<_, String>>()?,
    })
}
impl std::fmt::Display for Comparison {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (k, [a, b]) in &self.differs {
            writeln!(f, "{k}: {a} against {b}")?;
        }
        writeln!(
            f,
            "{:<36}{}",
            "at",
            self.rows.iter().map(|r| format!("{:>20.1} s", r.a.seconds)).collect::<String>()
        )?;
        type Of = fn(&Moment) -> f64;
        let lines: [(&str, Of, usize); 10] = [
            ("board, K", |m| m.board_k, 3),
            ("package, K", |m| m.package_k, 3),
            ("die, K", |m| m.die_k, 3),
            ("pad, lowest, mV", |m| m.pad_least_v * 1e3, 3),
            ("die supply, lowest, mV", |m| m.die_least_v * 1e3, 3),
            ("bit line sensed after, ps", |m| m.sensed_ps.unwrap_or(f64::NAN), 2),
            ("cell restored after, ps", |m| m.restored_ps.unwrap_or(f64::NAN), 2),
            ("bit at the edge connector after, ps", |m| m.sent.arrives_ps, 2),
            ("margin after 64 ms, mV", |m| m.margin_after_refresh_mv, 3),
            ("one holds half its margin for, s", |m| m.holds_s, 3),
        ];
        for (name, get, places) in lines {
            write!(f, "{name:<36}")?;
            for r in &self.rows {
                let (a, b) = (get(&r.a), get(&r.b));
                write!(f, "{:>22}", format!("{a:.places$} | {b:.places$}"))?;
            }
            writeln!(f)?;
        }
        write!(f, "{:<36}", "largest gap at the pad, mV")?;
        self.rows.iter().try_for_each(|r| write!(f, "{:>22.4}", r.pad_apart_mv))?;
        writeln!(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_file_has_the_same_name_on_every_system() {
        assert_eq!(name(Path::new(r"crates\render\src\gpu.rs")), "crates/render/src/gpu.rs");
        assert_eq!(name(Path::new("crates/render/src/gpu.rs")), "crates/render/src/gpu.rs");
        // As the parts are put together on this system.
        assert_eq!(
            name(&["crates", "render", "src", "gpu.rs"].iter().collect::<PathBuf>()),
            "crates/render/src/gpu.rs"
        );
    }
}
