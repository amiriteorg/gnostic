//! Input files that are checked before anyone reads them. Nothing here opens a connection.
use gnostic_world::Digest;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub sha256: Digest,
    pub licence: String,
    pub source: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    schema: u32,
    files: BTreeMap<String, Entry>,
}
/// A folder of fixtures listed in its `index.json`.
#[derive(Clone, Debug)]
pub struct Fixtures {
    root: PathBuf,
    index: Index,
}
impl Fixtures {
    pub fn open(root: &Path) -> Result<Self, String> {
        let path = root.join("index.json");
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let index: Index = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if index.schema != 1 {
            return Err(format!("{} has schema {}, this program reads 1", path.display(), index.schema));
        }
        Ok(Self { root: root.into(), index })
    }
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.index.files.keys().map(String::as_str)
    }
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.index.files.get(name)
    }
    /// The bytes, or the reason they cannot be trusted.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        if !Path::new(name).components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(format!("'{name}' leaves the fixture folder"));
        }
        let entry = self.entry(name).ok_or(format!("'{name}' is not listed in the fixture index"))?;
        let bytes = fs::read(self.root.join(name)).map_err(|e| format!("{name}: {e}"))?;
        let found = Digest::of_bytes(&bytes);
        if found != entry.sha256 {
            return Err(format!("{name} has digest {found}, the index says {}", entry.sha256));
        }
        Ok(bytes)
    }
    /// Write a file that was worked out from the others, and list it.
    pub fn put(&mut self, name: &str, text: &str, source: &str) -> Result<(), String> {
        crate::write_whole(&self.root.join(name), text.as_bytes())?;
        let entry =
            Entry { sha256: Digest::of_bytes(text.as_bytes()), licence: "MIT".into(), source: source.into() };
        self.index.files.insert(name.into(), entry);
        let index = serde_json::to_string_pretty(&self.index).map_err(|e| e.to_string())? + "\n";
        crate::write_whole(&self.root.join("index.json"), index.as_bytes())
    }
    pub fn text(&self, name: &str) -> Result<String, String> {
        String::from_utf8(self.read(name)?).map_err(|_| format!("{name} is not text"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_listed_and_unaltered_files_are_read() {
        let dir = std::env::temp_dir().join(format!("gnostic-fixtures-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.txt"), "copper").unwrap();
        fs::write(dir.join("b.txt"), "tin").unwrap();
        let sha = Digest::of_bytes(b"copper");
        let index = format!(
            r#"{{"schema":1,"files":{{"a.txt":{{"sha256":"{sha}","licence":"MIT","source":"made here"}}}}}}"#
        );
        fs::write(dir.join("index.json"), index).unwrap();
        let f = Fixtures::open(&dir).unwrap();
        assert_eq!(f.text("a.txt").unwrap(), "copper");
        assert!(f.read("b.txt").unwrap_err().contains("not listed"));
        assert!(f.read("../a.txt").unwrap_err().contains("leaves"));
        fs::write(dir.join("a.txt"), "c0pper").unwrap();
        assert!(f.read("a.txt").unwrap_err().contains("digest"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
