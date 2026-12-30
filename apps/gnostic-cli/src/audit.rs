//! E01: is the browser baseline the one that was received, is all of it accounted for, and may we use it?
use crate::zip;
use gnostic_world::{Digest, Gate};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileMark {
    path: String,
    bytes: usize,
    sha256: Digest,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stop {
    /// Stable name, used instead of the prototype's numbers.
    id: String,
    pack: String,
    chapter: usize,
    stop: usize,
    name: String,
    title: String,
    reference: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    written_by: String,
    inputs: Vec<FileMark>,
    waived: Vec<String>,
    archive: Vec<FileMark>,
    stops: Vec<Stop>,
}
#[derive(Deserialize)]
struct Review {
    classes: BTreeMap<String, String>,
    basis: BTreeMap<String, String>,
    stops: BTreeMap<String, Reviewed>,
    failures: Vec<Expected>,
}
#[derive(Deserialize)]
struct Reviewed {
    update: String,
}
#[derive(Deserialize)]
struct Expected {
    id: String,
    basis: String,
}
#[derive(Deserialize)]
struct Capture {
    network_requests: Vec<String>,
    rows: Vec<Shot>,
}
#[derive(Deserialize)]
struct Shot {
    chapter: usize,
    stop: usize,
    title: String,
    clock: String,
    file: String,
    png_sha256: Digest,
    jpg_sha256: Digest,
}
#[derive(Serialize, Deserialize)]
struct Licences {
    schema: u32,
    /// Licences that may be linked into an MIT program.
    allowed: Vec<String>,
    crates: Vec<Crate>,
    items: Vec<Item>,
}
#[derive(Serialize, Deserialize, PartialEq, PartialOrd, Eq, Ord, Clone)]
struct Crate {
    name: String,
    version: String,
    licence: String,
}
#[derive(Serialize, Deserialize)]
struct Item {
    name: String,
    licence: String,
    use_: String,
    /// Files in this repository that the item covers.
    #[serde(default)]
    files: Vec<String>,
}

const INPUTS: [&str; 2] = ["inputs/gnostic-studio.zip", "inputs/gnostic-source-register.csv"];
const WAIVED: [&str; 3] = ["gnostic-3D.html", "gnostic-seven.html", "gnostic-rings.html"];

fn mark(path: &str, data: &[u8]) -> FileMark {
    FileMark { path: path.into(), bytes: data.len(), sha256: Digest::of_bytes(data) }
}
fn read(p: &Path) -> Result<Vec<u8>, String> {
    fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}
fn json<T: for<'a> Deserialize<'a>>(p: &Path) -> Result<T, String> {
    serde_json::from_slice(&read(p)?).map_err(|e| format!("{}: {e}", p.display()))
}

/// The chapter table in main.js: rows of quoted strings, one row to a line.
fn stops_in_source(js: &str) -> Vec<Stop> {
    let mut out = vec![];
    for line in js.lines().filter(|l| l.starts_with("['")) {
        let body = line.trim_start_matches("['");
        let cells: Vec<&str> = body.split("','").collect();
        let [chapter, stops, titles, _, _, _, link, ..] = cells[..] else { continue };
        let k = out.len() / 4;
        for (j, (s, t)) in stops.split('|').zip(titles.split('|')).enumerate() {
            let pack = chapter.to_lowercase();
            out.push(Stop {
                id: format!("{pack}/{}", s.to_lowercase()),
                pack,
                chapter: k,
                stop: j,
                name: s.into(),
                title: t.into(),
                reference: link.split('\'').next().unwrap_or_default().into(),
            });
        }
    }
    out
}
/// The same names as the docket lists them: "P08 · DRAM · DIMM / Bank / Row / Cell".
fn stops_in_docket(text: &str) -> Vec<String> {
    let row = |l: &str| {
        let [code, pack, stops] = l.split(" · ").collect::<Vec<_>>()[..] else { return None };
        let n = code.strip_prefix('P')?;
        (n.len() == 2 && n.parse::<u8>().is_ok()).then(|| {
            stops
                .split(" / ")
                .map(|s| format!("{}/{}", pack.to_lowercase(), s.to_lowercase()))
                .collect::<Vec<_>>()
        })
    };
    text.lines().filter_map(row).flatten().collect()
}
/// Rows of a comma-separated file with quoted cells.
pub fn csv(text: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => cell.extend(chars.next()),
            '"' => quoted = !quoted,
            ',' if !quoted => row.push(std::mem::take(&mut cell)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            '\r' if !quoted => {}
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

fn manifest(dir: &Path) -> Result<Manifest, String> {
    let zip = read(&dir.join(INPUTS[0]))?;
    let members = zip::members(&zip)?;
    let js =
        members.iter().find(|m| m.path == "engine/main.js").ok_or("the archive has no engine/main.js")?;
    Ok(Manifest {
        schema: 1,
        written_by: "gnostic-cli audit --write, from the archive itself".into(),
        inputs: INPUTS.iter().map(|p| Ok(mark(p, &read(&dir.join(p))?))).collect::<Result<_, String>>()?,
        waived: WAIVED.map(String::from).to_vec(),
        archive: members.iter().map(|m| mark(&m.path, &m.data)).collect(),
        stops: stops_in_source(&String::from_utf8_lossy(&js.data)),
    })
}

pub fn write(dir: &Path) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&manifest(dir)?).expect("plain data serialises") + "\n";
    fs::write(dir.join("manifest.json"), text).map_err(|e| e.to_string())
}

pub fn audit(dir: &Path, root: &Path, expected: usize) -> Result<Vec<Gate>, String> {
    let (kept, now): (Manifest, _) = (json(&dir.join("manifest.json"))?, manifest(dir)?);
    let review: Review = json(&dir.join("review.json"))?;
    let capture: Capture = json(&dir.join("baseline/capture.json"))?;
    let docket = String::from_utf8_lossy(&read(&root.join("docs/docket-03.md"))?).into_owned();
    let mut g = vec![];
    let mut holds = |name: &str, yes: bool, basis: &str| g.push(Gate::holds("baseline", name, yes, basis));
    holds("both inputs match their recorded sha256", kept.inputs == now.inputs, "sha256");
    holds("every archive member matches its recorded sha256", kept.archive == now.archive, "sha256");
    let ids: BTreeSet<_> = kept.stops.iter().map(|s| &s.id).collect();
    holds(
        "stops recorded are the stops in engine/main.js",
        kept.stops == now.stops,
        "parsed from the archive",
    );
    let listed = stops_in_docket(&docket);
    holds(
        "stops agree with docket 03 section 6, in order",
        listed.iter().eq(kept.stops.iter().map(|s| &s.id)),
        "docket 03",
    );
    let packs: BTreeMap<_, usize> = kept.stops.iter().fold(BTreeMap::new(), |mut m, s| {
        *m.entry(&s.pack).or_default() += 1;
        m
    });
    holds("13 packs with 4 stops each", packs.len() == 13 && packs.values().all(|n| *n == 4), "docket 03");
    g.push(Gate::within(
        "baseline",
        "unique stops",
        "1",
        expected as f64,
        ids.len() as f64,
        0.0,
        "--expect-stops",
    ));

    let mut holds = |name: &str, yes: bool, basis: &str| g.push(Gate::holds("baseline", name, yes, basis));
    let shots_match = capture.rows.len() == kept.stops.len()
        && capture
            .rows
            .iter()
            .zip(&kept.stops)
            .all(|(r, s)| (r.chapter, r.stop, &r.title) == (s.chapter, s.stop, &s.title));
    holds("one check(chapter, stop) picture for each stop", shots_match, "capture.json");
    let intact = capture.rows.iter().all(|r| {
        read(&dir.join("baseline").join(&r.file)).is_ok_and(|d| Digest::of_bytes(&d) == r.jpg_sha256)
    });
    holds("every picture matches its recorded sha256", intact, "sha256");
    let distinct: BTreeSet<_> = capture.rows.iter().map(|r| r.png_sha256).collect();
    holds("no two stops look the same", distinct.len() == kept.stops.len(), "sha256 of the pixels");
    holds(
        "the rebuilt page asked the network for nothing",
        capture.network_requests.is_empty(),
        "captured offline",
    );
    holds(
        "every stop has an update class",
        review.stops.len() == ids.len()
            && review.stops.iter().all(|(k, r)| ids.contains(k) && review.classes.contains_key(&r.update)),
        "review.json",
    );
    // The page's own clock says whether anything runs. Only the recorded pixel-clock fault may disagree.
    let odd: Vec<_> = capture
        .rows
        .iter()
        .zip(&kept.stops)
        .filter(|(r, s)| (r.clock == "Static") != (review.stops[&s.id].update == "static"))
        .map(|(_, s)| s.id.as_str())
        .collect();
    holds(
        "class 'static' agrees with the page, one known fault aside",
        odd == ["camera/pixel"],
        "capture.json",
    );
    let faults: BTreeSet<_> = review.failures.iter().map(|f| &f.id).collect();
    holds(
        "expected failures are listed once each with their basis",
        !faults.is_empty()
            && faults.len() == review.failures.len()
            && review.failures.iter().all(|f| review.basis.contains_key(&f.basis)),
        "review.json",
    );

    let rows = csv(&String::from_utf8_lossy(&read(&dir.join(INPUTS[1]))?));
    let count = |role: &str| rows.iter().filter(|r| r[1] == role).count() as f64;
    let links: BTreeSet<_> = rows[1..].iter().map(|r| &r[3]).collect();
    for (name, want, have) in [
        ("source register: rows", 106.0, rows.len() as f64 - 1.0),
        ("source register: unique links", 106.0, links.len() as f64),
        ("source register: papers", 28.0, count("Paper")),
        ("source register: theses", 1.0, count("Thesis")),
    ] {
        g.push(Gate::within("sources", name, "1", want, have, 0.0, "docket 03, research index"));
    }
    g.extend(licences(root)?);
    Ok(g)
}

fn licences(root: &Path) -> Result<Vec<Gate>, String> {
    let reg: Licences = json(&root.join("fixtures/sources/licences.json"))?;
    let lock = String::from_utf8_lossy(&read(&root.join("Cargo.lock"))?).into_owned();
    let field = |block: &str, k: &str| {
        block
            .lines()
            .find_map(|l| Some(l.strip_prefix(k)?.strip_prefix(" = \"")?.trim_end_matches('"').to_owned()))
    };
    let locked: BTreeSet<_> = lock
        .split("[[package]]")
        .filter(|b| b.contains("\nsource = "))
        .filter_map(|b| Some((field(b, "name")?, field(b, "version")?)))
        .collect();
    let known: BTreeSet<_> = reg.crates.iter().map(|c| (c.name.clone(), c.version.clone())).collect();
    let refused: Vec<_> = reg.crates.iter().filter(|c| !permits(&c.licence, &reg.allowed)).collect();
    for c in &refused {
        eprintln!("licence needs a decision: {} {} is {}", c.name, c.version, c.licence);
    }
    let missing: Vec<_> = locked.symmetric_difference(&known).map(|(n, v)| format!("{n} {v}")).collect();
    if !missing.is_empty() {
        let some = missing.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
        eprintln!("{} crates differ between Cargo.lock and the register: {some} ...", missing.len());
    }
    let covered: BTreeSet<_> = reg.items.iter().flat_map(|i| &i.files).cloned().collect();
    let mut loose = vec![];
    for dir in ["assets/fonts", "fixtures/browser/inputs", "bench/E05/look/nk"] {
        for f in fs::read_dir(root.join(dir)).map_err(|e| format!("{dir}: {e}"))?.flatten() {
            let path = format!("{dir}/{}", f.file_name().to_string_lossy());
            if !path.ends_with(".DS_Store") && !covered.contains(&path) {
                loose.push(path);
            }
        }
    }
    let yes = |n: &str, y: bool, b: &str| Gate::holds("licences", n, y, b);
    Ok(vec![
        yes("every locked crate is in the register, and nothing else", locked == known, "Cargo.lock"),
        yes("every linked crate may be used in an MIT program", refused.is_empty(), "SPDX expressions"),
        yes("every outside file has an entry", loose.is_empty(), "licences.json"),
    ])
}

/// Whether an SPDX expression can be met with allowed licences only. "OR" gives a choice, "AND" does not.
fn permits(expression: &str, allowed: &[String]) -> bool {
    fn any(t: &mut std::iter::Peekable<std::vec::IntoIter<String>>, a: &[String]) -> bool {
        let mut ok = all(t, a);
        while t.next_if(|x| x == "OR").is_some() {
            ok |= all(t, a);
        }
        ok
    }
    fn all(t: &mut std::iter::Peekable<std::vec::IntoIter<String>>, a: &[String]) -> bool {
        let mut ok = one(t, a);
        while t.next_if(|x| x == "AND").is_some() {
            ok &= one(t, a);
        }
        ok
    }
    fn one(t: &mut std::iter::Peekable<std::vec::IntoIter<String>>, a: &[String]) -> bool {
        match t.next().as_deref() {
            Some("(") => {
                let ok = any(t, a);
                t.next();
                ok
            }
            Some(name) => {
                let mut name = name.to_owned();
                if t.next_if(|x| x == "WITH").is_some() {
                    name = format!("{name} WITH {}", t.next().unwrap_or_default());
                }
                a.contains(&name)
            }
            None => false,
        }
    }
    let spaced = expression.replace('(', " ( ").replace(')', " ) ").replace('/', " OR ");
    let words: Vec<String> = spaced.split_whitespace().map(String::from).collect();
    !words.is_empty() && any(&mut words.into_iter().peekable(), allowed)
}

/// Rebuild the crate list from cargo's own metadata. Keeps the hand-written entries.
pub fn write_licences(root: &Path) -> Result<usize, String> {
    let out = std::process::Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--locked", "--offline"])
        .current_dir(root)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("run 'cargo fetch' first. cargo said: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let mut crates: Vec<Crate> = meta["packages"]
        .as_array()
        .ok_or("cargo gave no package list")?
        .iter()
        .filter(|p| !p["source"].is_null())
        .map(|p| Crate {
            name: p["name"].as_str().unwrap_or_default().into(),
            version: p["version"].as_str().unwrap_or_default().into(),
            licence: p["license"].as_str().unwrap_or("none declared").into(),
        })
        .collect();
    crates.sort();
    let path = root.join("fixtures/sources/licences.json");
    let mut reg: Licences = json(&path)?;
    let n = crates.len();
    reg.crates = crates;
    let text = serde_json::to_string_pretty(&reg).expect("plain data serialises") + "\n";
    fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_cells_keep_their_commas() {
        let rows = csv("\u{feff}a,b\r\n\"x, \"\"y\"\"\",2\r\n");
        assert_eq!(rows, vec![vec!["a", "b"], vec!["x, \"y\"", "2"]]);
    }
    #[test]
    fn licence_expressions_follow_or_and_and() {
        let a: Vec<String> = ["MIT", "Zlib", "Unicode-3.0"].map(String::from).to_vec();
        for (e, ok) in [
            ("MIT OR Apache-2.0", true),
            ("MIT/Apache-2.0", true),
            ("(MIT OR Apache-2.0) AND Unicode-3.0", true),
            ("MIT AND GPL-3.0-only", false),
            ("GPL-3.0-only", false),
            ("Apache-2.0 WITH LLVM-exception OR MIT", true),
            ("none declared", false),
            ("", false),
        ] {
            assert_eq!(permits(e, &a), ok, "{e}");
        }
    }
    #[test]
    fn stops_are_read_from_both_texts() {
        let js = "const data=[\n['DRAM','DIMM|Bank|Row|Cell','A|B|C|D','x|y','k','notes','https://a.b/c'],\n";
        let s = stops_in_source(js);
        assert_eq!((s.len(), s[3].id.as_str(), s[1].title.as_str()), (4, "dram/cell", "B"));
        assert_eq!(s[0].reference, "https://a.b/c");
        assert_eq!(
            stops_in_docket("P08 · DRAM · DIMM / Bank / Row / Cell\nP8 · x · y"),
            s.iter().map(|s| s.id.clone()).collect::<Vec<_>>()
        );
    }
}
