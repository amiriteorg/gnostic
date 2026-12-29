//! What a set of gates found, printed for a person and written for the record.
use crate::runs::machine;
use gnostic_world::{Digest, Gate};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct Report<'a> {
    schema: u32,
    case: &'a str,
    command: String,
    refine: u32,
    source: String,
    machine: String,
    seconds: f64,
    passed: usize,
    gates: &'a [Gate],
}
/// `<case>.json` with the gates and, if there are any, `<case>-rows.json` with the raw rows.
pub fn write(
    dir: &Path,
    case: &str,
    refine: u32,
    seconds: f64,
    source: Digest,
    gates: &[Gate],
    rows: Option<String>,
) -> Result<(), String> {
    let put = |name: String, text: String| {
        std::fs::write(dir.join(&name), text + "\n").map_err(|e| format!("{name}: {e}"))
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let report = Report {
        schema: 1,
        case,
        command: std::env::args().skip(1).collect::<Vec<_>>().join(" "),
        refine,
        source: source.to_string(),
        machine: machine(),
        seconds,
        passed: gates.iter().filter(|g| g.passed()).count(),
        gates,
    };
    put(format!("{case}.json"), serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?)?;
    rows.map_or(Ok(()), |r| put(format!("{case}-rows.json"), r))
}
/// Print every gate. The first failure is repeated in full. True if there were gates and all passed.
pub fn tell(gates: &[Gate], source: Digest) -> bool {
    for g in gates {
        println!("{g}");
    }
    let passed = gates.iter().filter(|g| g.passed()).count();
    println!("{passed} of {} gates passed. Source {}", gates.len(), source.short());
    if let Some(g) = gates.iter().find(|g| !g.passed()) {
        println!(
            "First failure\n  case      {}\n  gate      {}\n  unit      {}\n  expected  {} ({:?})\n  actual    {}\n  basis     {}\n  source    {source}",
            g.case, g.name, g.unit, g.expected, g.rule, g.actual, g.basis
        );
    }
    !gates.is_empty() && passed == gates.len()
}
