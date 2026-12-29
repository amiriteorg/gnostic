//! Content identities. The same inputs always name the same run.
use crate::TimeModel;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use sha2::{Digest as _, Sha256};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Digest([u8; 32]);

impl Digest {
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }
    /// Digest of the JSON form. Floats are written in shortest round-trip form, so equal bits give equal digests.
    pub fn of<T: Serialize>(value: &T) -> Self {
        Self::of_bytes(&serde_json::to_vec(value).expect("plain data serialises"))
    }
    pub fn short(&self) -> String {
        self.to_string()[..8].to_owned()
    }
}
impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}
impl fmt::Debug for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}
impl Serialize for Digest {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Digest {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let bad = || D::Error::custom("a digest is 64 lowercase hexadecimal characters");
        if s.len() != 64 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(bad());
        }
        let mut out = [0; 32];
        for (i, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| bad())?;
        }
        Ok(Self(out))
    }
}

/// Names one run. Kept apart from other digests so that a state cannot be passed where a run is meant.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(Digest);

impl RunId {
    pub fn of(model: &str, revision: u32, time: TimeModel, parent: Option<RunId>, state: Digest) -> Self {
        Self(Digest::of(&(model, revision, time, parent, state)))
    }
    pub fn short(&self) -> String {
        self.0.short()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Snapshot;

    fn run(parent: Option<RunId>, state: f64) -> Snapshot<f64> {
        Snapshot::new("m", 1, TimeModel::Static, parent, state)
    }
    #[test]
    fn known_digest() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(Digest::of_bytes(b"abc").to_string(), abc);
        let back: Digest = serde_json::from_str(&format!("\"{abc}\"")).unwrap();
        assert_eq!(back, Digest::of_bytes(b"abc"));
        assert!(serde_json::from_str::<Digest>("\"ba78\"").is_err());
        assert!(serde_json::from_str::<Digest>(&format!("\"{}\"", abc.to_uppercase())).is_err());
    }
    #[test]
    fn run_ids_follow_content() {
        let a = run(None, 5.5e-7);
        assert_eq!(a.run, run(None, 5.5e-7).run);
        assert_ne!(a.run, run(None, f64::from_bits(5.5e-7f64.to_bits() + 1)).run, "one bit is another run");
        let b = run(Some(a.run), 5.5e-7);
        assert_ne!(a.run, b.run, "same state, different history");
        assert_eq!(a.state_digest, b.state_digest);
        assert!(b.is_intact());
        assert!(!Snapshot { state: 1.0, ..b.clone() }.is_intact());
        assert!(!Snapshot { parent: None, ..b }.is_intact());
    }
}
