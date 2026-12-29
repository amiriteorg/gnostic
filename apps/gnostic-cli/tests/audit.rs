//! The audit has to fail when the baseline is not the one that was received.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().map(Result::unwrap) {
        let (a, b) = (e.path(), to.join(e.file_name()));
        if a.is_dir() {
            copy(&a, &b);
        } else {
            fs::copy(&a, &b).unwrap();
            let mut p = fs::metadata(&b).unwrap().permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            p.set_readonly(false);
            fs::set_permissions(&b, p).unwrap();
        }
    }
}
fn audit(dir: &Path, stops: &str) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_gnostic-cli"))
        .args(["audit", dir.to_str().unwrap(), "--expect-stops", stops])
        .output()
        .unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap())
}

#[test]
fn an_altered_baseline_fails_the_audit() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/browser");
    let dir: PathBuf = std::env::temp_dir().join(format!("gnostic-audit-{}", std::process::id()));
    _ = fs::remove_dir_all(&dir);
    copy(&from, &dir);
    let (code, text) = audit(&dir, "52");
    assert_eq!(code, 0, "{text}");
    let (code, text) = audit(&dir, "51");
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("First failure") && text.contains("expected  51") && text.contains("actual    52"),
        "{text}"
    );

    // One byte of the source register, then one missing screenshot.
    let register = dir.join("inputs/gnostic-source-register.csv");
    let good = fs::read(&register).unwrap();
    let mut bad = good.clone();
    bad[200] ^= 1;
    fs::write(&register, bad).unwrap();
    let (code, text) = audit(&dir, "52");
    assert_eq!(code, 1, "{text}");
    fs::write(&register, good).unwrap();
    let shot = fs::read_dir(dir.join("baseline")).unwrap().map(|e| e.unwrap().path());
    let shot = shot.filter(|p| p.extension().is_some_and(|e| e == "jpg")).min().unwrap();
    fs::remove_file(shot).unwrap();
    let (code, text) = audit(&dir, "52");
    assert_ne!(code, 0, "{text}");
    fs::remove_dir_all(&dir).unwrap();
}
