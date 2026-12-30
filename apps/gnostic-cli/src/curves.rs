//! Raw curves as text, for comparison with other programs.
use gnostic_dram::{array, design::*};
use gnostic_electricity::Matched;
use std::{fmt::Write, path::Path};

pub fn write(name: &str, refine: u32, out: &Path) -> Result<(), String> {
    if refine == 0 {
        return Err("--refine starts at 1".into());
    }
    let mut text = format!("# gnostic {name}, refine {refine}, times in femtoseconds\n");
    let line = |load, text: &mut String| {
        text.push_str("time_fs,near_V,far_V\n");
        for (t, near, far) in Matched::default().trace(load, 10_000, 1_800_000, 4_000 / refine as i64) {
            writeln!(text, "{t},{near:.12e},{far:.12e}").unwrap();
        }
    };
    match name {
        "line-matched" => line(Some(50.0), &mut text),
        "line-open" => line(None, &mut text),
        "line-short" => line(Some(1e-9), &mut text),
        "bit-one" | "bit-zero" => {
            let v = if name == "bit-one" { 1.0 } else { 0.0 };
            let (d, t) = (Design::default(), Timing::default());
            let step = 10 * PS / refine as i64;
            let o = array::read(&d, &t, &[array::Columns::one(v)], array::Steps::default(), 300.0, step)
                .map_err(|e| e.to_string())?;
            let names = ["BL0", "BLB0", "cell0", "SAN", "SAP", "vdd"].map(|n| format!("dram.{n}"));
            writeln!(text, "# supply_J {:.12e}", o.supply_j).unwrap();
            let restore = o.seen.delivered("dram.vdd", t.sense, t.ras);
            writeln!(text, "# supply_during_restore_J {restore:.12e}").unwrap();
            text.push_str("time_fs,BL_V,BLB_V,cell_V,SAN_V,SAP_V,vdd_V\n");
            for (k, (tick, _)) in o.seen.curves[&names[0]].iter().enumerate() {
                write!(text, "{tick}").unwrap();
                for n in &names {
                    write!(text, ",{:.12e}", o.seen.curves[n][k].1).unwrap();
                }
                text.push('\n');
            }
        }
        // One steady cycle of the whole experiment at 300 K, with the network it ran in and the state it began from, so
        // that another program can solve the same cycle.
        "whole-cycle" => {
            use gnostic_experiments::{board_read::*, timeline::centre};
            let fixtures = gnostic_store::Fixtures::open(&crate::root().join("fixtures"))?;
            let e = gnostic_world::Experiment::from_json(EXPERIMENT).map_err(|e| e.to_string())?;
            let s = Setup::new(&e, &Derived::of(&fixtures)?, refine)?;
            let k = [s.start; 3];
            let (levels, _) = s.steady(k, &s.response(centre(k))?)?;
            let mut seen = gnostic_coupler::Recording::default();
            s.watched_cycle(k, &levels, Some(&mut seen))?;
            let given = serde_json::json!({
                "path": s.derived.path, "levels": levels, "names": LEVELS, "parameters": e.parameters,
            });
            writeln!(text, "# given {given}").unwrap();
            text.push_str("time_fs,pad_V,die_V,cell_V\n");
            let names = ["pcb.pad.V", "dram.vdd", "dram.cell0"];
            for (k, (tick, _)) in seen.curves[names[0]].iter().enumerate() {
                let v = names.map(|n| seen.curves[n][k].1);
                writeln!(text, "{tick},{:.12e},{:.12e},{:.12e}", v[0], v[1], v[2]).unwrap();
            }
        }
        "lost-below" => {
            let (d, t) = (Design::default(), Timing::default());
            text.push_str("mismatch_V,cell_V\n");
            for m in [0.0, 0.01] {
                let v = gnostic_dram::lost_below(&d, &t, m, 358.0, 10 * PS / refine as i64)?;
                writeln!(text, "{m},{v:.9}").unwrap();
            }
        }
        other => return Err(format!("no curves called '{other}'")),
    }
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))
}

/// Every recorded curve of one full read of a run, on the solver's own steps.
pub fn of_run(run: &Path, moment: usize, out: &Path) -> Result<(), String> {
    let f = gnostic_experiments::runs::Finished::open(run)?;
    let r = &f.receipt;
    let cycle = gnostic_experiments::board_read::Setup::new(&r.experiment, &r.derived, r.refine)?.cycle();
    let m =
        f.summary.moments.get(moment).ok_or_else(|| {
            format!("--moment goes from 0 to {}", f.summary.moments.len().saturating_sub(1))
        })?;
    let read = f.curves(m.tick, m.tick + cycle)?;
    let ticks: std::collections::BTreeSet<i64> = read.curves.values().flatten().map(|p| p.0).collect();
    let mut text =
        format!("# run {}, read at {} s, times in femtoseconds since it began\ntime_fs", f.digest, m.seconds);
    read.curves.keys().for_each(|n| write!(text, ",{n}").unwrap());
    for t in ticks {
        write!(text, "\n{}", t - m.tick).unwrap();
        read.curves.keys().for_each(|n| write!(text, ",{:.12e}", read.at(n, t)).unwrap());
    }
    std::fs::write(out, text + "\n").map_err(|e| format!("{}: {e}", out.display()))
}
