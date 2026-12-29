//! Runs on disk: a branch leaves its parent alone, and what is read back is what was computed.
use gnostic_experiments::runs::{Ask, Finished, Origin, branch, compare, fresh};
use gnostic_store::Fixtures;
use gnostic_world::Digest;
use std::path::{Path, PathBuf};

fn everything_in(dir: &Path) -> Digest {
    let (mut folders, mut files) = (vec![dir.to_path_buf()], vec![]);
    while let Some(d) = folders.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() { folders.push(p) } else { files.push(p) }
        }
    }
    files.sort();
    let all: Vec<_> = files
        .iter()
        .map(|f| (f.display().to_string(), Digest::of_bytes(&std::fs::read(f).unwrap())))
        .collect();
    Digest::of(&all)
}

#[test]
fn a_branch_can_be_compared_undone_and_reloaded() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixtures = Fixtures::open(&root.join("fixtures")).unwrap();
    let dir = std::env::temp_dir().join(format!("gnostic-runs-{}", std::process::id()));
    let at = |n: &str| -> PathBuf { dir.join(n) };
    let origin = Origin { source: Digest::of(&"test"), machine: "test".into() };
    let ask = Ask { refine: 1, feedback: true, until_s: 10.0 };
    let base = fresh(&fixtures, &ask, &origin, &at("base"), |_| {}).unwrap();
    let untouched = everything_in(&at("base"));
    let go = |from: &str, k: &str, v: f64, to: &str| {
        branch(&at(from), &[(k.to_string(), v)], &origin, &at(to), |_| {})
    };

    let cooled = go("base", "heat.h_W_m2K", 200.0, "cooled").unwrap();
    assert!(cooled.last().die_k < base.last().die_k);
    let back = go("cooled", "heat.h_W_m2K", 10.0, "back").unwrap();
    assert_eq!(back.observables(), base.observables(), "cooling set back gives the first run");
    go("base", "dram.ones_ratio", 0.25, "other").unwrap();

    // Only from disk from here on: nothing of the run is in memory any more.
    let open = |n: &str| Finished::open(&at(n)).unwrap();
    let (a, b) = (open("base"), open("cooled"));
    assert_eq!(a.summary, base);
    assert_eq!(b.receipt.parent, Some(a.digest));
    assert_eq!(b.receipt.changed["heat.h_W_m2K"], [10.0, 200.0]);
    let c = compare(&a, &b).unwrap();
    assert_eq!(c.rows.len(), 2);
    assert_eq!(c.rows[0].pad_apart_mv, 0.0, "both start the same");
    assert!(c.rows[1].pad_apart_mv > 0.0);
    assert!(compare(&a, &open("back")).unwrap().rows.iter().all(|r| r.pad_apart_mv == 0.0));
    let m = &a.summary.moments[1];
    let seen = a.curves(m.tick, m.tick + 46_000_000).unwrap();
    assert_eq!(seen.least("pcb.pad.V"), m.pad_least_v, "the log holds the curve the summary speaks of");

    let refused = compare(&a, &open("other")).unwrap_err();
    assert!(refused.contains("different cycles"), "{refused}");
    assert!(go("base", "heat.h_W_m2K", 25.0, "cooled").is_err(), "a run is never written over");
    assert!(go("base", "heat.h", 25.0, "typo").is_err());
    assert!(go("base", "supply.voltage_V", 3.0, "wild").is_err());
    std::fs::remove_file(at("back").join("summary.json")).unwrap();
    assert!(Finished::open(&at("back")).is_err_and(|e| e.contains("did not reach its end")));
    assert_eq!(everything_in(&at("base")), untouched, "branches never touch their parent");
    std::fs::remove_dir_all(&dir).unwrap();
}
