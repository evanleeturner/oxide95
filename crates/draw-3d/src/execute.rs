// SPDX-License-Identifier: MIT
//! The reader: an execute buffer's instructions, as `d3dtypes.h` lays them.
//! Each is a 4-byte `D3DINSTRUCTION`, `bOpcode`, `bSize` and `wCount`, then
//! `wCount` records of `bSize` bytes each. The reading ends at `D3DOP_EXIT`,
//! at the instructions' end, or at the first instruction it cannot read,
//! named in its [`Stop`]: it never reads past the bytes it is handed.
//!
//! [`read`] tallies the instructions and hands each render state, vertex
//! process and triangle record on in its order, as a [`Met`]; it draws
//! nothing itself. A `D3DOP_BRANCHFORWARD` is counted and not
//! taken, no execute status being kept, so the reading goes on past it as a
//! branch whose test fails does.

use core::fmt;

use crate::sdk::{
    D3DOP_EXIT, D3DOP_PROCESSVERTICES, D3DOP_STATERENDER, D3DOP_TRIANGLE, LAST_OP, OP_NAMES,
    RECORD_BYTES,
};

/// The bytes of a `D3DINSTRUCTION`.
const HEAD_BYTES: usize = 4;

/// Where a reading stopped, each place a byte offset in the instructions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// A `D3DOP_EXIT`.
    Exit(u32),
    /// The instructions' end, no exit met.
    End,
    /// An instruction, or its records, running past the instructions' end.
    Short(u32),
    /// An opcode the first Direct3D does not number: the place, the opcode.
    Unknown(u32, u8),
    /// A record smaller than its opcode's: the place, the `bSize`.
    Small(u32, u8),
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Exit(at) => write!(f, "exit@{at:x}"),
            Self::End => f.write_str("end"),
            Self::Short(at) => write!(f, "short@{at:x}"),
            Self::Unknown(at, op) => write!(f, "unknown@{at:x}:{op:x}"),
            Self::Small(at, size) => write!(f, "small@{at:x}:{size:x}"),
        }
    }
}

/// One instruction: its opcode, its records' size and count, its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instruction<'a> {
    pub op: u8,
    pub size: u8,
    pub count: u16,
    pub at: u32,
    records: &'a [u8],
}

impl<'a> Instruction<'a> {
    /// Its `count` records, `size` bytes each.
    pub fn records(&self) -> impl Iterator<Item = &'a [u8]> + use<'a> {
        self.records.chunks_exact(usize::from(self.size).max(1))
    }
}

/// An execute buffer's instructions, in order, up to where [`Self::stop`]
/// says the reading stopped.
pub struct Instructions<'a> {
    bytes: &'a [u8],
    at: usize,
    stop: Option<Stop>,
}

impl<'a> Instructions<'a> {
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            stop: None,
        }
    }

    /// Where the reading stopped; `None` while it has not.
    #[must_use]
    pub const fn stop(&self) -> Option<Stop> {
        self.stop
    }

    /// The bytes read so far, every instruction met whole.
    #[must_use]
    pub fn read(&self) -> u32 {
        u32::try_from(self.at).unwrap_or(u32::MAX)
    }

    fn stopped(&mut self, stop: Stop) -> Option<Instruction<'a>> {
        self.stop = Some(stop);
        None
    }
}

impl<'a> Iterator for Instructions<'a> {
    type Item = Instruction<'a>;

    fn next(&mut self) -> Option<Instruction<'a>> {
        if self.stop.is_some() {
            return None;
        }
        let at = self.at;
        let place = self.read();
        if at >= self.bytes.len() {
            return self.stopped(Stop::End);
        }
        let Some(&[op, size, low, high]) = self.bytes.get(at..at + HEAD_BYTES) else {
            return self.stopped(Stop::Short(place));
        };
        let count = u16::from_le_bytes([low, high]);
        let Some(&least) = RECORD_BYTES.get(usize::from(op)).filter(|_| op != 0) else {
            return self.stopped(Stop::Unknown(place, op));
        };
        if count > 0 && size < least {
            return self.stopped(Stop::Small(place, size));
        }
        let start = at + HEAD_BYTES;
        let end = start + usize::from(size) * usize::from(count);
        let Some(records) = self.bytes.get(start..end) else {
            return self.stopped(Stop::Short(place));
        };
        self.at = end;
        if op == D3DOP_EXIT {
            self.stop = Some(Stop::Exit(place));
        }
        Some(Instruction {
            op,
            size,
            count,
            at: place,
            records,
        })
    }
}

/// A record's little-endian word at byte `at`, 0 past its end.
fn word(record: &[u8], at: usize) -> u32 {
    let mut bytes = [0; 4];
    if let Some(found) = record.get(at..at + 4) {
        bytes.copy_from_slice(found);
    }
    u32::from_le_bytes(bytes)
}

/// A record's little-endian half-word at byte `at`, 0 past its end.
fn half(record: &[u8], at: usize) -> u16 {
    record
        .get(at..at + 2)
        .map_or(0, |found| u16::from_le_bytes([found[0], found[1]]))
}

/// A `D3DSTATE`: its state's number and its value's word.
#[must_use]
pub fn state(record: &[u8]) -> (u32, u32) {
    (word(record, 0), word(record, 4))
}

/// A `D3DTRIANGLE`: its 3 vertices, then its flags.
#[must_use]
pub fn triangle(record: &[u8]) -> [u16; 4] {
    [
        half(record, 0),
        half(record, 2),
        half(record, 4),
        half(record, 6),
    ]
}

/// A `D3DPROCESSVERTICES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Process {
    pub flags: u32,
    pub start: u16,
    pub dest: u16,
    pub count: u32,
}

#[must_use]
pub fn process(record: &[u8]) -> Process {
    Process {
        flags: word(record, 0),
        start: half(record, 4),
        dest: half(record, 6),
        count: word(record, 8),
    }
}

/// One record a reading hands on, in the buffer's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Met {
    /// A `D3DOP_STATERENDER` record: the state's number, its value.
    State(u32, u32),
    /// A `D3DOP_PROCESSVERTICES` record.
    Process(Process),
    /// A `D3DOP_TRIANGLE` record: its 3 vertices, then its flags.
    Triangle([u16; 4]),
}

/// What one reading met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tally {
    /// The instructions read, by opcode.
    pub ops: [u32; LAST_OP as usize + 1],
    /// The `D3DTRIANGLE` records.
    pub triangles: u32,
    /// The render states set, each `D3DOP_STATERENDER` record one.
    pub states: u32,
    /// The vertices the `D3DOP_PROCESSVERTICES` records name.
    pub vertices: u32,
    /// The bytes read, every instruction met whole.
    pub read: u32,
    pub stop: Stop,
}

/// Reads `bytes`, an execute buffer's instructions, handing each render
/// state, vertex process and triangle record to `met`, in order.
pub fn read(bytes: &[u8], mut met: impl FnMut(Met)) -> Tally {
    let mut tally = Tally {
        ops: [0; LAST_OP as usize + 1],
        triangles: 0,
        states: 0,
        vertices: 0,
        read: 0,
        stop: Stop::End,
    };
    let mut instructions = Instructions::new(bytes);
    for instruction in instructions.by_ref() {
        let kept = &mut tally.ops[usize::from(instruction.op)];
        *kept = kept.wrapping_add(1);
        match instruction.op {
            D3DOP_STATERENDER => {
                for record in instruction.records() {
                    let (number, value) = state(record);
                    met(Met::State(number, value));
                    tally.states = tally.states.wrapping_add(1);
                }
            }
            D3DOP_TRIANGLE => {
                for record in instruction.records() {
                    met(Met::Triangle(triangle(record)));
                }
                tally.triangles = tally.triangles.wrapping_add(u32::from(instruction.count));
            }
            D3DOP_PROCESSVERTICES => {
                for record in instruction.records() {
                    let process = process(record);
                    met(Met::Process(process));
                    tally.vertices = tally.vertices.wrapping_add(process.count);
                }
            }
            _ => {}
        }
    }
    tally.read = instructions.read();
    tally.stop = instructions.stop().unwrap_or(Stop::End);
    tally
}

/// A tally's instructions as a line shows them: `name:count` by opcode,
/// comma-joined, the count in hex; those it met none of left out.
pub struct Ops<'a>(pub &'a [u32; LAST_OP as usize + 1]);

impl fmt::Display for Ops<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let met = OP_NAMES.iter().zip(self.0).filter(|(_, count)| **count > 0);
        for (at, (name, count)) in met.enumerate() {
            if at > 0 {
                f.write_str(",")?;
            }
            write!(f, "{name}:{count:x}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Instructions, Met, Ops, Process, Stop, read, triangle};
    use crate::sdk::{
        D3DOP_EXIT, D3DOP_PROCESSVERTICES, D3DOP_STATERENDER, D3DOP_TRIANGLE, LAST_OP,
    };

    /// One instruction's bytes: its head, then its records.
    fn instruction(op: u8, size: u8, records: &[&[u8]]) -> Vec<u8> {
        let count = u16::try_from(records.len()).expect("a test's few records");
        let mut bytes = vec![op, size];
        bytes.extend_from_slice(&count.to_le_bytes());
        for record in records {
            bytes.extend_from_slice(record);
        }
        bytes
    }

    fn words(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|word| word.to_le_bytes()).collect()
    }

    fn halves(halves: &[u16]) -> Vec<u8> {
        halves.iter().flat_map(|half| half.to_le_bytes()).collect()
    }

    /// A batch in the order a caller writes one: the vertices copied, a
    /// texture's state, a run of 2 triangles, the exit.
    fn batch() -> Vec<u8> {
        let mut bytes = instruction(D3DOP_PROCESSVERTICES, 16, &[&words(&[2, 0, 4, 0])]);
        bytes.extend(instruction(D3DOP_STATERENDER, 8, &[&words(&[1, 7])]));
        bytes.extend(instruction(
            D3DOP_TRIANGLE,
            8,
            &[&halves(&[0, 1, 2, 0x700]), &halves(&[0, 2, 3, 0x700])],
        ));
        bytes.extend(instruction(D3DOP_EXIT, 0, &[]));
        bytes
    }

    #[test]
    fn a_batch_reads_to_its_exit_and_hands_its_records_on_in_order() {
        let mut bytes = batch();
        let exit = u32::try_from(bytes.len() - 4).expect("a short batch");
        bytes.extend_from_slice(&[0xff; 8]);
        let mut met = Vec::new();
        let tally = read(&bytes, |record| met.push(record));
        let process = Process {
            flags: 2,
            start: 0,
            dest: 0,
            count: 4,
        };
        assert_eq!(
            met,
            [
                Met::Process(process),
                Met::State(1, 7),
                Met::Triangle([0, 1, 2, 0x700]),
                Met::Triangle([0, 2, 3, 0x700]),
            ]
        );
        assert_eq!(tally.stop, Stop::Exit(exit));
        assert_eq!(tally.read, exit + 4, "nothing past the exit is read");
        assert_eq!((tally.triangles, tally.states, tally.vertices), (2, 1, 4));
        let mut ops = [0; LAST_OP as usize + 1];
        for op in [
            D3DOP_PROCESSVERTICES,
            D3DOP_STATERENDER,
            D3DOP_TRIANGLE,
            D3DOP_EXIT,
        ] {
            ops[usize::from(op)] = 1;
        }
        assert_eq!(tally.ops, ops);
        assert_eq!(
            Ops(&tally.ops).to_string(),
            "triangle:1,staterender:1,processvertices:1,exit:1"
        );
    }

    #[test]
    fn a_triangle_record_is_its_vertices_then_its_flags() {
        let bytes = batch();
        let found = Instructions::new(&bytes)
            .find(|instruction| instruction.op == D3DOP_TRIANGLE)
            .expect("the batch holds a triangle run");
        let records: Vec<_> = found.records().map(triangle).collect();
        assert_eq!(records, [[0, 1, 2, 0x700], [0, 2, 3, 0x700]]);
    }

    #[test]
    fn a_reading_with_no_exit_stops_at_the_end() {
        let bytes = instruction(D3DOP_STATERENDER, 8, &[&words(&[9, 2])]);
        let tally = read(&bytes, |_| {});
        assert_eq!(tally.stop, Stop::End);
        assert_eq!(tally.read, 12);
        assert_eq!(read(&[], |_| {}).stop, Stop::End);
    }

    #[test]
    fn a_reading_stops_where_it_cannot_read_and_names_why() {
        let mut short = instruction(D3DOP_STATERENDER, 8, &[&words(&[9, 2])]);
        short.truncate(10);
        assert_eq!(read(&short, |_| {}).stop, Stop::Short(0));
        assert_eq!(read(&[1, 4], |_| {}).stop, Stop::Short(0));

        let mut unknown = instruction(D3DOP_EXIT, 0, &[]);
        unknown[0] = 0x20;
        assert_eq!(read(&unknown, |_| {}).stop, Stop::Unknown(0, 0x20));
        unknown[0] = 0;
        assert_eq!(read(&unknown, |_| {}).stop, Stop::Unknown(0, 0));

        let mut small = batch();
        small[1] = 8;
        let tally = read(&small, |_| {});
        assert_eq!(tally.stop, Stop::Small(0, 8));
        assert_eq!(tally.read, 0);
        assert_eq!(Stop::Small(0, 8).to_string(), "small@0:8");
    }

    #[test]
    fn an_empty_run_of_any_size_is_read_over() {
        let mut bytes = instruction(D3DOP_TRIANGLE, 0, &[]);
        bytes.extend(instruction(D3DOP_EXIT, 0, &[]));
        let tally = read(&bytes, |_| {});
        assert_eq!((tally.stop, tally.triangles), (Stop::Exit(4), 0));
    }
}
