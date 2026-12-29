//! Reads the members of a plain zip archive in memory. Nothing is unpacked to disk.
use flate2::read::DeflateDecoder;
use std::io::Read;

pub struct Member {
    pub path: String,
    pub data: Vec<u8>,
}

pub fn members(zip: &[u8]) -> Result<Vec<Member>, String> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(zip.get(i..i + 2)?.try_into().ok()?) as usize);
    let u32_at = |i: usize| Some(u32::from_le_bytes(zip.get(i..i + 4)?.try_into().ok()?) as usize);
    let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or("no end record")?;
    let read = || -> Option<Result<Vec<Member>, String>> {
        let (count, mut at, mut out) = (u16_at(end + 10)?, u32_at(end + 16)?, vec![]);
        for _ in 0..count {
            if zip.get(at..at + 4)? != b"PK\x01\x02" {
                return Some(Err("a directory entry is damaged".into()));
            }
            let (method, packed, size) = (u16_at(at + 10)?, u32_at(at + 20)?, u32_at(at + 24)?);
            let (name, extra, note) = (u16_at(at + 28)?, u16_at(at + 30)?, u16_at(at + 32)?);
            let path = String::from_utf8_lossy(zip.get(at + 46..at + 46 + name)?).into_owned();
            let local = u32_at(at + 42)?;
            let body = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
            let raw = zip.get(body..body + packed)?;
            let mut data = Vec::with_capacity(size);
            match method {
                0 => data.extend_from_slice(raw),
                8 => {
                    if let Err(e) = DeflateDecoder::new(raw).take(size as u64 + 1).read_to_end(&mut data) {
                        return Some(Err(format!("{path}: {e}")));
                    }
                }
                m => return Some(Err(format!("{path}: compression method {m} is not supported"))),
            }
            if data.len() != size {
                return Some(Err(format!("{path}: {} bytes, expected {size}", data.len())));
            }
            if path.starts_with('/') || path.split('/').any(|p| p == "..") {
                return Some(Err(format!("{path}: unsafe path")));
            }
            out.push(Member { path, data });
            at += 46 + name + extra + note;
        }
        Some(Ok(out))
    };
    read().ok_or("the archive ends early")?
}
