// SPDX-License-Identifier: MIT
//! A playing buffer through the real mixer to an output that keeps what it is handed: the
//! way a program's sound reaches a device, a sink in the device's place, on a clock the
//! test holds. The numbers were worked by hand before the code first ran. The mix runs at
//! 44,100 Hz, so 10,000 microseconds is 441 of its frames; the lead of 46,440 microseconds
//! is 2,048 frames at 44,100 Hz, 1,024 at 22,050 and 512 at 11,025.
//!
//! What a host owes the pair is read here too: the buffers pumped at least once a lead,
//! and one empty door of its own if its output is to stay open across a buffer's new door.

use std::iter::repeat_n;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sound_buffers::buffers::{Back, Buffers, Shape};
use sound_buffers::mix_back::MixBack;
use sound_buffers::sdk::{DS_OK, DSBPLAY_LOOPING, WAVE_FORMAT_PCM, WaveFormat};
use sound_mix::output::Output;
use sound_mix::{Front, Host};

static MIX_ROW: sound_mix::table::Row = sound_mix::table::Row {
    file: "a program",
    module: "MSS32",
};
static ROW: sound_buffers::table::Row = sound_buffers::table::Row {
    file: "a program",
    levels: &[2],
};

/// The clock the mix and the buffers both read, moved by the test.
#[derive(Clone, Default)]
struct Held(Arc<AtomicU64>);

impl Host for Held {
    fn now_us(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }

    fn call_back(&self, _callback: u32, _handle: u32) {}

    fn read_file(&self, _name: &str) -> Option<u32> {
        None
    }

    fn free_block(&self, _block: u32) {}
}

#[derive(Default)]
struct Seen {
    frames: Vec<i16>,
    opens: u32,
    closes: u32,
}

/// The device's place: it takes every frame and keeps it, and counts its opens and closes.
#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Seen>>);

impl Sink {
    fn frames(&self) -> Vec<i16> {
        self.0
            .lock()
            .expect("no test panics holding this")
            .frames
            .clone()
    }

    fn opens_and_closes(&self) -> (u32, u32) {
        let seen = self.0.lock().expect("no test panics holding this");
        (seen.opens, seen.closes)
    }
}

impl Output for Sink {
    fn open(&mut self, rate_hz: u32) -> u32 {
        self.0.lock().expect("no test panics holding this").opens += 1;
        rate_hz
    }

    fn room(&self) -> usize {
        usize::MAX
    }

    fn write(&mut self, frames: &[i16]) {
        self.0
            .lock()
            .expect("no test panics holding this")
            .frames
            .extend_from_slice(frames);
    }

    fn close(&mut self) {
        self.0.lock().expect("no test panics holding this").closes += 1;
    }
}

/// One program's mixer over a sink, on a held clock.
struct Rig {
    held: Held,
    sink: Sink,
    mix: Front<Held, Sink>,
}

impl Rig {
    fn new() -> Self {
        let (held, sink) = (Held::default(), Sink::default());
        let mix = Front::new(&MIX_ROW, held.clone(), sink.clone());
        Self { held, sink, mix }
    }

    /// The program's buffers over this mixer, the object made.
    fn buffers(&self) -> Buffers<MixBack<'_, Held, Sink, impl Fn() -> u64>> {
        let clock = self.held.clone();
        let buffers = Buffers::new(&ROW, MixBack::new(&self.mix, move || clock.now_us()));
        assert_eq!(buffers.direct_sound_create(0, true, 0), DS_OK);
        buffers
    }

    fn at(&self, now_us: u64) {
        self.held.0.store(now_us, Ordering::Relaxed);
    }

    /// A host's frame: the clock moved, the buffers pumped, then the mix.
    fn step(&self, buffers: &Buffers<impl Back>, now_us: u64) {
        self.at(now_us);
        buffers.pump();
        self.mix.pump();
    }
}

const fn wave(rate_hz: u32, channels: u16, bits: u16) -> WaveFormat {
    let block = channels * bits / 8;
    WaveFormat {
        tag: WAVE_FORMAT_PCM,
        channels,
        rate_hz,
        bytes_per_second: rate_hz * block as u32,
        block_align: block,
        bits,
        extra: 0,
    }
}

/// A buffer of `format` holding `bytes`, made and written as a program would.
fn planted(buffers: &Buffers<impl Back>, format: WaveFormat, bytes: &[u8]) -> u32 {
    let shape = Shape {
        flags: 0,
        bytes: u32::try_from(bytes.len()).expect("a test's buffer fits 32 bits"),
        format: Some(format),
    };
    let id = buffers
        .create_sound_buffer(Some(shape), true, 0)
        .expect("a good shape");
    buffers
        .with_bytes(id, |cells| {
            for (cell, byte) in cells.iter().zip(bytes) {
                cell.set(*byte);
            }
        })
        .expect("it is live");
    id
}

/// 16-bit samples as a buffer's bytes.
fn little(values: impl IntoIterator<Item = i16>) -> Vec<u8> {
    values.into_iter().flat_map(i16::to_le_bytes).collect()
}

/// A frame's own number, so the sink shows which frame it heard.
fn ramp(frame: u64) -> i16 {
    i16::try_from(frame % 30_000).expect("under 30,000")
}

/// Mono values as the sink's stereo frames.
fn both(values: impl IntoIterator<Item = i16>) -> Vec<i16> {
    values
        .into_iter()
        .flat_map(|value| [value, value])
        .collect()
}

/// `count` frames of one held pair.
fn held(left: i16, right: i16, count: usize) -> Vec<i16> {
    [left, right].repeat(count)
}

/// 10,000 at -20 dB is 999 on both sides, 0.1 being 6,553 of 65,536 in the fixed point;
/// panned 2,000 right at full volume, the left alone drops to 999. A change reaches the
/// frames not yet with the door: at 10,000 microseconds the door holds frames to 2,489,
/// the lead past the clock's 441, so the sink hears the old gain to there and the new
/// one after, 1,921 frames of it by 100,000 microseconds.
#[test]
fn volume_and_pan_reach_the_sink_a_lead_late() {
    let rig = Rig::new();
    let buffers = rig.buffers();
    let buffer = planted(
        &buffers,
        wave(44_100, 1, 16),
        &little(repeat_n(10_000, 8_820)),
    );
    assert_eq!(buffers.set_volume(buffer, -2_000), DS_OK);
    assert_eq!(buffers.play(buffer, 0), DS_OK);
    rig.step(&buffers, 10_000);
    assert_eq!(rig.sink.frames(), held(999, 999, 441));

    assert_eq!(buffers.set_volume(buffer, 0), DS_OK);
    assert_eq!(buffers.set_pan(buffer, 2_000), DS_OK);
    for now_us in (20_000..=100_000).step_by(10_000) {
        rig.step(&buffers, now_us);
    }
    let mut wanted = held(999, 999, 2_489);
    wanted.extend(held(999, 10_000, 1_921));
    assert_eq!(rig.sink.frames(), wanted);
}

/// At 22,050 Hz a buffer's frame fills 2 of the mix's, so the mix's frame k sounds frame
/// k / 2. At 50,000 microseconds the mix has sounded 2,205 frames, the last of them frame
/// 1,102, where the clock stands (1,102.5). `SetFrequency` to 11,025 goes on from that
/// frame by a new door, each frame now filling 4 of the mix's, so frame 1,102 sounds once
/// more at the seam: the clock's frame, not one past it.
#[test]
fn a_buffers_rate_sets_how_many_mix_frames_each_of_its_frames_fills() {
    let rig = Rig::new();
    let buffers = rig.buffers();
    let buffer = planted(&buffers, wave(22_050, 1, 16), &little((0..4_410).map(ramp)));
    assert_eq!(buffers.play(buffer, 0), DS_OK);
    for now_us in (10_000..=50_000).step_by(10_000) {
        rig.step(&buffers, now_us);
    }
    assert_eq!(buffers.set_frequency(buffer, 11_025), DS_OK);
    for now_us in (60_000..=100_000).step_by(10_000) {
        rig.step(&buffers, now_us);
    }
    let before = (0..2_205).map(|frame| ramp(frame / 2));
    let after = (0..2_205).map(|frame| ramp(1_102 + frame / 4));
    assert_eq!(rig.sink.frames(), both(before.chain(after)));
}

/// 8-bit stereo at 11,025 Hz, a ring of 100 frames, looping. Each byte sounds as
/// `(b - 128) << 8` and each frame fills 4 of the mix's, so by 100,000 microseconds the
/// mix's 4,410 frames have crossed the ring's seam 11 times, with no gap and no repeat.
/// `Stop` takes what the door held, and the sink hears nothing more.
#[test]
fn a_looping_8_bit_ring_goes_round_in_the_sink_and_stop_ends_it() {
    let rig = Rig::new();
    let buffers = rig.buffers();
    let bytes: Vec<u8> = (0..100)
        .flat_map(|frame| [128 + frame, 128 - frame])
        .collect();
    let buffer = planted(&buffers, wave(11_025, 2, 8), &bytes);
    assert_eq!(buffers.play(buffer, DSBPLAY_LOOPING), DS_OK);
    for now_us in (10_000..=100_000).step_by(10_000) {
        rig.step(&buffers, now_us);
    }
    let wanted: Vec<i16> = (0..4_410_u32)
        .flat_map(|frame| {
            let value = i16::try_from(frame / 4 % 100).expect("under 100") << 8;
            [value, -value]
        })
        .collect();
    assert_eq!(rig.sink.frames(), wanted);

    assert_eq!(buffers.stop(buffer), DS_OK);
    rig.step(&buffers, 200_000);
    assert_eq!(rig.sink.frames(), wanted);
}

/// At 44,100 Hz a buffer's frame is one of the mix's. By 20,000 microseconds the mix has
/// sounded frames 0 to 881; `SetCurrentPosition` to byte 10,000, frame 5,000, goes on from
/// there at once, and what the old door held is never heard.
#[test]
fn a_position_set_while_playing_is_where_the_sink_goes_on() {
    let rig = Rig::new();
    let buffers = rig.buffers();
    let buffer = planted(
        &buffers,
        wave(44_100, 1, 16),
        &little((0..10_000).map(ramp)),
    );
    assert_eq!(buffers.play(buffer, 0), DS_OK);
    rig.step(&buffers, 10_000);
    rig.step(&buffers, 20_000);
    assert_eq!(buffers.set_current_position(buffer, 10_000), DS_OK);
    rig.step(&buffers, 30_000);
    rig.step(&buffers, 40_000);
    let wanted = both((0..882).map(ramp).chain((5_000..5_882).map(ramp)));
    assert_eq!(rig.sink.frames(), wanted);
}

/// 1,000 frames at 44,100 Hz, valued 1 to 1,000 so that none reads as silence, end at 22,676
/// microseconds, the first whole microsecond past 22,675.7. The mix sounds them in its passes
/// to 10,000, 20,000 and 30,000 microseconds; the last pass fills its 441 frames with the 118
/// left and 323 of silence, and from then the mix writes nothing.
#[test]
fn a_buffer_not_looping_is_heard_once_and_then_the_mix_is_quiet() {
    let rig = Rig::new();
    let buffers = rig.buffers();
    let buffer = planted(
        &buffers,
        wave(44_100, 1, 16),
        &little((1..=1_000).map(ramp)),
    );
    assert_eq!(buffers.play(buffer, 0), DS_OK);
    for now_us in (10_000..=100_000).step_by(10_000) {
        rig.step(&buffers, now_us);
    }
    assert_eq!(buffers.get_status(buffer, true), Ok(0));
    let mut wanted = both((1..=1_000).map(ramp));
    wanted.extend(held(0, 0, 323));
    assert_eq!(rig.sink.frames(), wanted);
}

/// A host pumping at 30 frames a second, 33,333 microseconds apart, stays inside the
/// lead: a second's buffer reaches the sink whole, 44,099 frames by 999,990
/// microseconds, each the buffer's own and in order.
#[test]
fn a_host_pumping_at_30_a_second_leaves_no_gap() {
    let rig = Rig::new();
    let buffers = rig.buffers();
    let buffer = planted(
        &buffers,
        wave(44_100, 1, 16),
        &little((0..44_100).map(ramp)),
    );
    assert_eq!(buffers.play(buffer, 0), DS_OK);
    for frame in 1..=30 {
        rig.step(&buffers, frame * 33_333);
    }
    assert_eq!(rig.sink.frames(), both((0..44_099).map(ramp)));
}

/// The mix pumped alone, as a pump thread would pump it: the door has only the lead the
/// buffer handed it at `Play`, frames 0 to 2,047. The mix sounds them in its passes to
/// 50,000 microseconds, 2,205 frames, the last 157 silence, and then writes nothing, the
/// door empty. The buffers' own pump at 100,000 passes over what the clock passed and
/// hands on the lead from frame 4,410, so the sound comes back where the clock is and
/// never lags.
#[test]
fn a_buffer_pumped_by_the_mix_alone_is_heard_for_its_lead_and_no_more() {
    let rig = Rig::new();
    let buffers = rig.buffers();
    let buffer = planted(
        &buffers,
        wave(44_100, 1, 16),
        &little((0..44_100).map(ramp)),
    );
    assert_eq!(buffers.play(buffer, 0), DS_OK);
    for now_us in (10_000..=100_000).step_by(10_000) {
        rig.at(now_us);
        rig.mix.pump();
    }
    let mut wanted = both((0..2_048).map(ramp));
    wanted.extend(held(0, 0, 157));
    assert_eq!(rig.sink.frames(), wanted);

    rig.step(&buffers, 100_000);
    assert_eq!(
        rig.sink.frames(),
        wanted,
        "the lead goes to the door, unmixed"
    );
    rig.step(&buffers, 110_000);
    wanted.extend(both((4_410..4_851).map(ramp)));
    assert_eq!(rig.sink.frames(), wanted);
}

/// The mixer closes its output with its last door, and a buffer's new course is a new
/// door opened after the old one closed: so a `SetFrequency` on the one buffer playing
/// closes the output and opens it again, where a device would drop what it held. One
/// empty door the host holds keeps the output open there, and adds no sound. The frames:
/// 441 at the buffer's own rate, then from the clock's frame 441 at half the rate.
#[test]
fn the_last_door_takes_the_output_and_an_empty_door_the_host_holds_keeps_it() {
    let run = |spare: bool| {
        let rig = Rig::new();
        let buffers = rig.buffers();
        if spare {
            rig.mix.stream_open(44_100, 2);
        }
        let buffer = planted(&buffers, wave(44_100, 1, 16), &little((0..4_410).map(ramp)));
        assert_eq!(buffers.play(buffer, 0), DS_OK);
        rig.step(&buffers, 10_000);
        assert_eq!(buffers.set_frequency(buffer, 22_050), DS_OK);
        rig.step(&buffers, 20_000);
        (rig.sink.opens_and_closes(), rig.sink.frames())
    };
    let (alone, heard_alone) = run(false);
    let (kept_open, heard_kept_open) = run(true);
    assert_eq!(alone, (2, 1), "closed and opened again");
    assert_eq!(kept_open, (1, 0), "open throughout");
    assert_eq!(heard_kept_open, heard_alone);
    let after = (0..441).map(|frame| ramp(441 + frame / 2));
    assert_eq!(heard_alone, both((0..441).map(ramp).chain(after)));
}
