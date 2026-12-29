//! Reads the part of GDSII that this project's layouts use, and refuses the rest.
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// Corners in drawing units.
    Polygon { layer: [i16; 2], corners: Vec<[i32; 2]> },
    /// `count` copies along x and along y.
    Copies { of: String, at: [i32; 2], pitch: [f64; 2], count: [u32; 2] },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// Metres per drawing unit.
    pub unit: f64,
    pub cells: BTreeMap<String, Vec<Item>>,
}

fn real(b: &[u8]) -> f64 {
    let sign = if b[0] & 0x80 != 0 { -1.0 } else { 1.0 };
    let power = (b[0] & 0x7f) as i32 - 64;
    let digits = b[1..8].iter().fold(0u64, |v, x| v << 8 | *x as u64);
    sign * digits as f64 / 2f64.powi(56) * 16f64.powi(power)
}
fn text(b: &[u8]) -> Result<String, String> {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8(b[..end].to_vec()).map_err(|_| "a name is not text".into())
}

impl Layout {
    pub fn read(data: &[u8]) -> Result<Self, String> {
        let mut out = Self { unit: 0.0, cells: BTreeMap::new() };
        let mut at = 0;
        let mut cell: Option<(String, Vec<Item>)> = None;
        // The element being read: its kind, layer, name, corners and counts.
        let mut kind = 0u8;
        let (mut layer, mut name, mut xy, mut grid) = ([0i16; 2], String::new(), vec![], [1u32; 2]);
        loop {
            let head = data.get(at..at + 4).ok_or("the layout ends too early")?;
            let size = u16::from_be_bytes([head[0], head[1]]) as usize;
            if size < 4 {
                return Err(format!("a record of {size} bytes at {at}"));
            }
            let body = data.get(at + 4..at + size).ok_or("the layout ends too early")?;
            at += size;
            let shorts = || body.as_chunks::<2>().0.iter().map(|b| i16::from_be_bytes(*b));
            match head[2] {
                // Header, dates, library name, properties.
                0x00 | 0x01 | 0x02 | 0x2b | 0x2c => {}
                0x03 if body.len() == 16 => out.unit = real(&body[8..]),
                0x04 => break,
                0x05 => cell = Some((String::new(), vec![])),
                0x06 => cell.as_mut().ok_or("a name outside a cell")?.0 = text(body)?,
                0x07 => {
                    let (name, items) = cell.take().ok_or("a cell ends that never began")?;
                    if out.cells.insert(name.clone(), items).is_some() {
                        return Err(format!("cell {name} appears twice"));
                    }
                }
                0x08 | 0x0a | 0x0b => {
                    (kind, layer, xy, grid) = (head[2], [0; 2], vec![], [1; 2]);
                }
                0x0d => layer[0] = shorts().next().ok_or("an empty layer number")?,
                0x0e => layer[1] = shorts().next().ok_or("an empty data type")?,
                0x10 => {
                    let v: Vec<i32> =
                        body.as_chunks::<4>().0.iter().map(|b| i32::from_be_bytes(*b)).collect();
                    xy = v.as_chunks::<2>().0.to_vec();
                }
                0x11 => {
                    let items = &mut cell.as_mut().ok_or("an element outside a cell")?.1;
                    let first = *xy.first().ok_or("an element without a place")?;
                    items.push(match kind {
                        0x08 => {
                            if xy.len() < 4 || xy.last() != Some(&first) {
                                return Err("an outline that does not close".into());
                            }
                            xy.pop();
                            Item::Polygon { layer, corners: std::mem::take(&mut xy) }
                        }
                        0x0a => Item::Copies { of: name.clone(), at: first, pitch: [0.0; 2], count: [1; 2] },
                        _ => {
                            let [_, a, b] = xy[..] else { return Err("an array needs three places".into()) };
                            if a[1] != first[1] || b[0] != first[0] || grid.contains(&0) {
                                return Err("only arrays along x and y are supported".into());
                            }
                            let pitch = [
                                (a[0] - first[0]) as f64 / grid[0] as f64,
                                (b[1] - first[1]) as f64 / grid[1] as f64,
                            ];
                            Item::Copies { of: name.clone(), at: first, pitch, count: grid }
                        }
                    });
                }
                0x12 => name = text(body)?,
                0x13 => {
                    let v: Vec<i16> = shorts().collect();
                    let [a, b] = v[..] else { return Err("an array needs two counts".into()) };
                    grid = [a, b].map(|n| n.max(0) as u32);
                }
                0x1a if body.iter().all(|b| *b == 0) => {}
                other => return Err(format!("record {other:#04x} is not supported")),
            }
        }
        if !(out.unit > 0.0 && out.unit < 1e-3) {
            return Err(format!("a drawing unit of {} m", out.unit));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reals_in_base_sixteen() {
        // 0.001 and 1e-9, as every layout with nanometre units begins.
        assert!((real(&[0x3e, 0x41, 0x89, 0x37, 0x4b, 0xc6, 0xa7, 0xf0]) - 1e-3).abs() < 1e-18);
        assert!((real(&[0x39, 0x44, 0xb8, 0x2f, 0xa0, 0x9b, 0x5a, 0x54]) - 1e-9).abs() < 1e-24);
    }
    #[test]
    fn broken_files_are_refused() {
        for bad in [&[][..], &[0, 2, 0, 0], &[0, 4, 0x09, 0, 0, 4, 4, 0], &[0, 200, 8, 0]] {
            assert!(Layout::read(bad).is_err());
        }
    }
}
