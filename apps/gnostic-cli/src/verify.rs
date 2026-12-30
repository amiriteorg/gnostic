//! Runs the gates of one case or of all of them, and writes what a reader needs to repeat it.
use gnostic_experiments::{report, runs::source};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

pub struct Options {
    pub refine: u32,
    pub report: Option<PathBuf>,
    pub ledgers: bool,
}
pub const CASES: [&str; 8] = ["line", "dram", "r01", "board", "board-read-01", "optics", "look", "outline"];

pub fn verify(case: &str, o: &Options, root: &Path) -> Result<bool, String> {
    if o.refine == 0 {
        return Err("--refine starts at 1".into());
    }
    let list: Vec<&str> = if case == "all" { CASES.to_vec() } else { vec![case] };
    if let Some(bad) = list.iter().find(|c| !CASES.contains(c)) {
        return Err(format!("no case '{bad}'; there are {}", CASES.join(", ")));
    }
    let source = source(root)?;
    let mut all = vec![];
    for case in list {
        let clock = Instant::now();
        let mut rows = None;
        let gates = match case {
            "line" => gnostic_electricity::verify(o.refine),
            "dram" => gnostic_dram::verify(o.refine)?,
            "board" => {
                gnostic_board::verify(&gnostic_store::Fixtures::open(&root.join("fixtures"))?, o.refine)?
            }
            "r01" => {
                let (r, g) = gnostic_experiments::r01::verify()?;
                rows = Some(serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?);
                g
            }
            "board-read-01" => {
                let fixtures = gnostic_store::Fixtures::open(&root.join("fixtures"))?;
                let (r, g) = gnostic_experiments::qualify::verify(&fixtures, o.refine)?;
                rows = Some(serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?);
                g
            }
            "optics" => {
                let fixtures = gnostic_store::Fixtures::open(&root.join("fixtures"))?;
                let outside = root.join("bench/E05/r02");
                let (r, g) = gnostic_optics::verify(&fixtures, &outside, o.refine)?;
                rows = Some(serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?);
                g
            }
            "look" => {
                let fixtures = gnostic_store::Fixtures::open(&root.join("fixtures"))?;
                let (r, g) = crate::look::verify(&fixtures, o.refine)?;
                rows = Some(serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?);
                g
            }
            "outline" => crate::outline::verify(&gnostic_store::Fixtures::open(&root.join("fixtures"))?)?,
            _ => unreachable!(),
        };
        // Pictures exchange no energy, so there is nothing to account for.
        if o.ledgers
            && !["optics", "look", "outline"].contains(&case)
            && !gates
                .iter()
                .any(|g| g.name.contains("out of balance") || g.name.contains("against volts x amperes"))
        {
            return Err(format!("{case} has no energy ledger gate"));
        }
        if let Some(dir) = &o.report {
            report::write(dir, case, o.refine, clock.elapsed().as_secs_f64(), source, &gates, rows)?;
        }
        all.extend(gates);
    }
    Ok(report::tell(&all, source))
}
