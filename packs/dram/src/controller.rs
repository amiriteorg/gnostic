//! From an address to commands, and the rules those commands have to keep.
use crate::{
    array::{Columns, Status, Steps, read},
    design::{Design, PS, TICK_S, Timing},
};
use gnostic_coupler::Tick;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub bank: u32,
    pub row: u32,
    /// Column of the byte's lowest bit.
    pub column: u32,
}
/// How many of each there are. Far smaller than a real part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shape {
    pub banks: u32,
    pub rows: u32,
    pub columns: u32,
}
impl Shape {
    pub fn bytes(&self) -> u32 {
        self.banks * self.rows * self.columns / 8
    }
    /// Low bits pick the byte in the row, then the bank, then the row, so neighbouring rows sit in different banks.
    pub fn place(&self, address: u32) -> Option<Place> {
        let wide = self.columns / 8;
        (address < self.bytes()).then(|| Place {
            column: address % wide * 8,
            bank: address / wide % self.banks,
            row: address / wide / self.banks,
        })
    }
    pub fn address(&self, p: Place) -> u32 {
        (p.row * self.banks + p.bank) * (self.columns / 8) + p.column / 8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Activate { bank: u32, row: u32 },
    Read { bank: u32, column: u32 },
    Precharge { bank: u32 },
}
/// Which rule a command broke, how long it had to wait and how long it did.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Illegal {
    pub index: usize,
    pub command: Command,
    pub rule: String,
    pub needed: Tick,
    pub actual: Tick,
}
impl fmt::Display for Illegal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "command {} ({:?}): {}", self.index, self.command, self.rule)?;
        if self.needed > 0 {
            write!(f, ", needs {} ps and got {} ps", self.needed / PS, self.actual / PS)?;
        }
        Ok(())
    }
}

/// Check a command list in time order. `banks` start closed and at rest.
pub fn check(list: &[(Tick, Command)], t: &Timing, shape: Shape) -> Result<(), Illegal> {
    #[derive(Clone, Copy)]
    struct Bank {
        open: Option<u32>,
        opened: Tick,
        closed: Tick,
    }
    let long_ago = -1_000_000_000_000;
    let mut banks = vec![Bank { open: None, opened: long_ago, closed: long_ago }; shape.banks as usize];
    let mut last = Tick::MIN;
    for (index, &(at, command)) in list.iter().enumerate() {
        let no =
            |rule: &str, needed, actual| Err(Illegal { index, command, rule: rule.into(), needed, actual });
        if at < last {
            return no("commands are out of order", 0, 0);
        }
        last = at;
        let (Command::Activate { bank, .. } | Command::Read { bank, .. } | Command::Precharge { bank }) =
            command;
        let Some(b) = banks.get_mut(bank as usize) else { return no("there is no such bank", 0, 0) };
        match command {
            Command::Activate { row, .. } => {
                if row >= shape.rows {
                    return no("there is no such row", 0, 0);
                }
                if b.open.is_some() {
                    return no("the bank already has an open row", 0, 0);
                }
                if at - b.closed < t.rp {
                    return no("tRP, closing to opening", t.rp, at - b.closed);
                }
                (b.open, b.opened) = (Some(row), at);
            }
            Command::Read { column, .. } => {
                if column + 8 > shape.columns {
                    return no("there is no such column", 0, 0);
                }
                if b.open.is_none() {
                    return no("the bank has no open row", 0, 0);
                }
                if at - b.opened < t.rcd {
                    return no("tRCD, opening to reading", t.rcd, at - b.opened);
                }
            }
            Command::Precharge { .. } => {
                if b.open.is_some() && at - b.opened < t.ras {
                    return no("tRAS, opening to closing", t.ras, at - b.opened);
                }
                (b.open, b.closed) = (None, at);
            }
        }
    }
    Ok(())
}

/// The charge in every cell, and when each row was last refreshed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub shape: Shape,
    pub cells: Vec<f64>,
    pub refreshed_s: Vec<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub address: u32,
    pub place: Place,
    pub commands: Vec<(Tick, Command)>,
    pub byte: u8,
    pub margins_v: Vec<f64>,
    pub cells_before_v: Vec<f64>,
    pub cells_after_v: Vec<f64>,
    pub ready_s: f64,
    pub status: Status,
    /// The row had waited longer than its refresh interval. The data may still be good.
    pub overdue: bool,
}
impl Memory {
    pub fn new(shape: Shape, d: &Design, bytes: impl Fn(u32) -> u8) -> Self {
        let mut cells = vec![0.0; (shape.banks * shape.rows * shape.columns) as usize];
        for a in 0..shape.bytes() {
            let first = Self::first(shape, shape.place(a).unwrap());
            for bit in 0..8 {
                cells[first + bit] = if bytes(a) >> bit & 1 == 1 { d.supply_v } else { 0.0 };
            }
        }
        Self { shape, cells, refreshed_s: vec![0.0; (shape.banks * shape.rows) as usize] }
    }
    fn first(s: Shape, p: Place) -> usize {
        ((p.bank * s.rows + p.row) * s.columns + p.column) as usize
    }
    /// Read one byte at `now_s`: eight cells, eight bit line pairs, eight amplifiers, solved together.
    pub fn read(
        &mut self,
        d: &Design,
        t: &Timing,
        address: u32,
        now_s: f64,
        kelvin: f64,
    ) -> Result<Reply, String> {
        let place = self.shape.place(address).ok_or(format!("address {address} is past the end"))?;
        let Place { bank, row, column } = place;
        let commands = vec![
            (0, Command::Activate { bank, row }),
            (t.rcd, Command::Read { bank, column }),
            (t.ras, Command::Precharge { bank }),
        ];
        check(&commands, t, self.shape).map_err(|e| e.to_string())?;
        let (first, line) = (Self::first(self.shape, place), (bank * self.shape.rows + row) as usize);
        let waited = now_s - self.refreshed_s[line];
        let before: Vec<f64> =
            self.cells[first..first + 8].iter().map(|v| d.idle(*v, waited, kelvin)).collect();
        let columns: Vec<Columns> = before.iter().map(|v| Columns::one(*v)).collect();
        let o = read(d, t, &columns, Steps::default(), kelvin, 10 * PS).map_err(|e| e.to_string())?;
        let bits: Vec<_> = (0..8).map(|k| o.bit(d, t, k, 0)).collect();
        for (k, b) in bits.iter().enumerate() {
            self.cells[first + k] = b.cell_v;
        }
        self.refreshed_s[line] = now_s;
        let worst = bits.iter().map(|b| b.status).find(|s| *s != Status::Ok).unwrap_or(Status::Ok);
        Ok(Reply {
            address,
            place,
            commands,
            byte: bits.iter().enumerate().map(|(k, b)| (b.value as u8) << k).sum(),
            margins_v: bits.iter().map(|b| b.margin_v).collect(),
            cells_before_v: before,
            cells_after_v: bits.iter().map(|b| b.cell_v).collect(),
            ready_s: t.rcd as f64 * TICK_S,
            status: worst,
            overdue: waited > t.refresh_s,
        })
    }
}
