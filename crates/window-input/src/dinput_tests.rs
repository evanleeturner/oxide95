// SPDX-License-Identifier: MIT
//! DINPUT's fronts on the page's back, on the host, its keys kept by
//! [`Input`]. No run has reached them: each answer is DINPUT's contract as
//! Wine's source reads it, and the setup is the one a caller's code asks;
//! the keys pressed are examples of the `DIK_` map, not any program's.
use core::mem::{offset_of, size_of};

use window::Event;
use window::desk::Desk;
use window::page::Page;

use crate::com::{Com, DeviceTable, Interface, ObjectTable, sdk_offset};
use crate::devices::{Datum, Devices};
use crate::dinput::{
    DI_BUFFEROVERFLOW, DI_NOEFFECT, DI_OK, DIERR_ACQUIRED, DIERR_BETADIRECTINPUTVERSION,
    DIERR_DEVICENOTREG, DIERR_INVALIDPARAM, DIERR_NOAGGREGATION, DIERR_NOTACQUIRED,
    DIERR_NOTBUFFERED, DIERR_NOTINITIALIZED, DIERR_OLDDIRECTINPUTVERSION, DIERR_UNSUPPORTED,
    DIGDD_PEEK, DIPH_DEVICE, DIPROP_BUFFERSIZE, DISCL_BACKGROUND, DISCL_EXCLUSIVE,
    DISCL_FOREGROUND, DISCL_NONEXCLUSIVE, E_POINTER, GUID_SYS_KEYBOARD, GUID_SYS_KEYBOARD_EM,
    GUID_SYS_KEYBOARD_EM2, GUID_SYS_MOUSE, INFINITE, KEY_DOWN, KEYBOARD_BYTES, guid,
};
use crate::test_log::debug_lines;
use crate::{CHANGES, Change, Changes, Input, map};

/// A window the desk would hand out: kept by a level, never read.
const WINDOW: u32 = 0x0001_0001;
/// An instance handle, a program's image base.
const INSTANCE: u32 = 0x0040_0000;
/// `c_dfDIKeyboard`'s header: `dwSize`, `dwObjSize`, `DIDF_RELAXIS`, 256
/// bytes, 256 objects.
const KEYBOARD_FORMAT: [u32; 5] = [0x18, 0x10, 2, 0x100, 0x100];
/// A `DIPROPDWORD`'s header for the whole device.
const BUFFER: [u32; 4] = [0x14, 0x10, 0, DIPH_DEVICE];
/// `VK_SHIFT`, `VK_UP`, `VK_LWIN`, and 2 letters.
const VK_SHIFT: u8 = 0x10;
const VK_UP: u8 = 0x26;
const VK_LWIN: u8 = 0x5b;
const VK_A: u8 = b'A';
const VK_W: u8 = b'W';

type Rig = Devices<'static, Page>;

/// The page's back, 640 by 480, its keys kept, and the object over it.
fn devices() -> Rig {
    let desk: &'static Desk<Input<Page>> =
        Box::leak(Box::new(Desk::new(Input::new(Page::new(0x280, 0x1e0)))));
    Devices::new(desk)
}

/// `size` events of buffer, as a `DIPROPDWORD`.
fn buffer(size: u32) -> [u32; 5] {
    [BUFFER[0], BUFFER[1], BUFFER[2], BUFFER[3], size]
}

/// The object made, a keyboard made, its format set, its level non-exclusive
/// and foreground, its buffer `size` events, and acquired: a caller's setup,
/// each step answering 0.
fn keyboard(devices: &Rig, size: u32) -> u32 {
    assert_eq!(devices.direct_input_create(INSTANCE, 0x0500, 0), DI_OK);
    let mut id = 0;
    assert_eq!(
        devices.create_device(Some(&GUID_SYS_KEYBOARD), 0, &mut id),
        DI_OK
    );
    assert_eq!(devices.set_data_format(id, Some(&KEYBOARD_FORMAT)), DI_OK);
    let level = DISCL_NONEXCLUSIVE | DISCL_FOREGROUND;
    assert_eq!(devices.set_cooperative_level(id, WINDOW, level), DI_OK);
    let property = buffer(size);
    assert_eq!(
        devices.set_property(id, DIPROP_BUFFERSIZE, Some(&property)),
        DI_OK
    );
    assert_eq!(devices.acquire(id), DI_OK);
    id
}

/// A key `key` down or up in the window.
const fn key(key: u8, down: bool) -> Event {
    Event::Key {
        window: WINDOW,
        key,
        down,
    }
}

/// `event` handed to the back, for the next pump.
fn hand(devices: &Rig, event: Event) {
    devices.desk().screen().back().hand(event);
}

/// `GetDeviceData` of up to `count` events with `flags`: its answer, the
/// count written, and the events handed.
fn data(devices: &Rig, device: u32, count: u32, flags: u32) -> (u32, u32, Vec<Datum>) {
    let mut count = count;
    let mut handed = Vec::new();
    let mut into = |at: usize, datum: Datum| {
        assert_eq!(at, handed.len());
        handed.push(datum);
    };
    let answer = devices.get_device_data(device, 0x10, Some(&mut count), flags, Some(&mut into));
    (answer, count, handed)
}

/// The 256 bytes of `device`'s state and the answer.
fn state(devices: &Rig, device: u32) -> (u32, [u8; KEYBOARD_BYTES]) {
    let mut bytes = [0x55; KEYBOARD_BYTES];
    let answer = devices.get_device_state(device, 0x100, Some(&mut bytes));
    (answer, bytes)
}

/// The places of the bytes not 0.
fn down(bytes: &[u8; KEYBOARD_BYTES]) -> Vec<usize> {
    (0..KEYBOARD_BYTES).filter(|at| bytes[*at] != 0).collect()
}

/// A slot's function, by its arguments, `this` counted.
trait Arguments {
    const COUNT: usize;
}

macro_rules! arguments {
    ($count:literal: $($a:ident),*) => {
        impl<R, $($a),*> Arguments for unsafe extern "system" fn($($a),*) -> R {
            const COUNT: usize = $count;
        }
    };
}
arguments!(1: A);
arguments!(2: A, C);
arguments!(3: A, C, D);
arguments!(4: A, C, D, E);
arguments!(5: A, C, D, E, F);

fn count<T, F: Arguments>(_: fn(&T) -> &F) -> usize {
    F::COUNT
}

macro_rules! slots {
    ($table:ident: $($field:ident $offset:literal $arguments:literal,)*) => {
        let mut seen = 0;
        $(
            assert_eq!(
                sdk_offset(offset_of!($table<()>, $field)),
                $offset,
                stringify!($field)
            );
            assert_eq!(
                count(|table: &$table<()>| &table.$field),
                $arguments,
                stringify!($field)
            );
            seen += 1;
        )*
        assert_eq!(size_of::<$table<()>>(), seen * size_of::<usize>());
    };
}

/// All 26 of `dinput.h`'s `IDirectInputA` and `IDirectInputDeviceA`, read
/// from Wine's header: each slot's offset and its arguments, `this` counted,
/// so `stdcall` pops right.
#[test]
fn every_slot_stands_at_its_sdk_offset_with_its_arguments() {
    assert_eq!(offset_of!(Interface<()>, table), 0);
    slots!(ObjectTable:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, create_device 0x0c 4,
        enum_devices 0x10 5, get_device_status 0x14 2, run_control_panel 0x18 3,
        initialize 0x1c 3,
    );
    slots!(DeviceTable:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, get_capabilities 0x0c 2,
        enum_objects 0x10 4, get_property 0x14 3, set_property 0x18 3, acquire 0x1c 1,
        unacquire 0x20 1, get_device_state 0x24 3, get_device_data 0x28 5,
        set_data_format 0x2c 2, set_event_notification 0x30 2, set_cooperative_level 0x34 3,
        get_object_info 0x38 4, get_device_info 0x3c 2, run_control_panel 0x40 3,
        initialize 0x44 4,
    );
}

/// The crate's doc names every DINPUT front.
#[test]
fn the_crate_doc_names_every_dinput_front() {
    let doc = include_str!("lib.rs");
    for name in [
        "`DirectInputCreateA`",
        "`CreateDevice`",
        "`SetProperty`",
        "`Acquire`",
        "`Unacquire`",
        "`GetDeviceState`",
        "`GetDeviceData`",
        "`SetDataFormat`",
        "`SetCooperativeLevel`",
        "`Release`",
    ] {
        assert!(doc.contains(name), "{name}");
    }
}

/// Wine's `Initialize`: versions 3 to 7 answer 0, a later one
/// `DIERR_OLDDIRECTINPUTVERSION`, one between that none was
/// `DIERR_BETADIRECTINPUTVERSION`, 0 `DIERR_NOTINITIALIZED`; no instance and
/// an outer object are refused first. Each call one line.
#[test]
fn the_creator_takes_wines_versions_and_refuses_the_rest() {
    let devices = devices();
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        for version in [0x0300, 0x0500, 0x0700, 0x0800, 0x0400, 0] {
            answers.push(devices.direct_input_create(INSTANCE, version, 0));
        }
        answers.push(devices.direct_input_create(0, 0x0500, 0));
        answers.push(devices.direct_input_create(INSTANCE, 0x0500, 0x1234));
    });
    assert_eq!(
        answers,
        [
            DI_OK,
            DI_OK,
            DI_OK,
            DIERR_OLDDIRECTINPUTVERSION,
            DIERR_BETADIRECTINPUTVERSION,
            DIERR_NOTINITIALIZED,
            DIERR_INVALIDPARAM,
            DIERR_NOAGGREGATION,
        ]
    );
    assert_eq!(
        lines[0],
        "imp.call c=DINPUT!DirectInputCreateA a=400000,300,0 v=0 by=window-input"
    );
    assert_eq!(
        lines[3],
        "imp.call c=DINPUT!DirectInputCreateA a=400000,800,0 v=8007047e by=window-input"
    );
    assert_eq!(lines.len(), 8);
    // The 3 creates counted the one object 3 times.
    assert_eq!([devices.release(), devices.release()], [2, 1]);
    let lines = debug_lines(|| assert_eq!(devices.release(), 0));
    assert_eq!(
        lines,
        ["imp.call c=IDirectInputA::Release v=0 by=window-input"]
    );
}

/// Wine's `CreateDevice`: `GUID_SysKeyboard` and its 2 emulated names each
/// make a keyboard, numbered from 1; the mouse, the wall, and any other GUID
/// answer `DIERR_DEVICENOTREG`; no GUID `E_POINTER`; once the object is
/// released `DIERR_NOTINITIALIZED`.
#[test]
fn create_device_makes_a_keyboard_for_its_3_names_and_nothing_else() {
    let devices = devices();
    assert_eq!(devices.direct_input_create(INSTANCE, 0x0500, 0), DI_OK);
    let mut made = Vec::new();
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        for name in [
            GUID_SYS_KEYBOARD,
            GUID_SYS_KEYBOARD_EM,
            GUID_SYS_KEYBOARD_EM2,
            GUID_SYS_MOUSE,
            guid(0x1234_5678, 1, 2, [0; 8]),
        ] {
            let mut id = 0;
            answers.push(devices.create_device(Some(&name), 0, &mut id));
            made.push(id);
        }
        let mut id = 0;
        answers.push(devices.create_device(None, 0, &mut id));
    });
    assert_eq!(
        answers,
        [
            DI_OK,
            DI_OK,
            DI_OK,
            DIERR_DEVICENOTREG,
            DIERR_DEVICENOTREG,
            E_POINTER
        ]
    );
    assert_eq!(made, [1, 2, 3, 0, 0]);
    assert_eq!(
        lines[0],
        "imp.call c=IDirectInputA::CreateDevice a=6f1d2b61,11cfd5a0,4544c7bf,5453,0 o=1 v=0 by=window-input"
    );
    assert_eq!(
        lines[3],
        "imp.call c=IDirectInputA::CreateDevice a=6f1d2b60,11cfd5a0,4544c7bf,5453,0 v=80040154 by=window-input"
    );
    assert_eq!(
        lines[5],
        "imp.call c=IDirectInputA::CreateDevice a=0 v=80004003 by=window-input"
    );
    assert_eq!(devices.release(), 0);
    let mut id = 0;
    assert_eq!(
        devices.create_device(Some(&GUID_SYS_KEYBOARD), 0, &mut id),
        DIERR_NOTINITIALIZED
    );
}

/// A caller's setup, each step one line answering 0: the object, the
/// keyboard, its format, its level, its buffer, its acquire.
#[test]
fn a_setup_as_a_caller_asks_answers_0_at_each_step() {
    let devices = devices();
    let mut id = 0;
    let lines = debug_lines(|| id = keyboard(&devices, 0x10));
    assert_eq!(id, 1);
    assert_eq!(
        lines,
        [
            "imp.call c=DINPUT!DirectInputCreateA a=400000,500,0 v=0 by=window-input",
            "imp.call c=IDirectInputA::CreateDevice a=6f1d2b61,11cfd5a0,4544c7bf,5453,0 o=1 v=0 by=window-input",
            "imp.call c=IDirectInputDeviceA::SetDataFormat a=1,18,10,2,100,100 v=0 by=window-input",
            "imp.call c=IDirectInputDeviceA::SetCooperativeLevel a=1,10001,6 v=0 by=window-input",
            "imp.call c=IDirectInputDeviceA::SetProperty a=1,1,14,10,0,0,10 v=0 by=window-input",
            "imp.call c=IDirectInputDeviceA::Acquire a=1 v=0 by=window-input",
        ]
    );
    assert_eq!(devices.level(id), Some((WINDOW, 6)));
}

/// The state is 256 bytes, each key's at its `DIK_` code, `0x80` while it
/// is down: A at `0x1E`, Shift at `0x2A` (the left, the map's gap), Up at
/// `0xC8`; a key with no row (the left Windows key) and a pointer button
/// none. Every other byte is written 0. The pump the read makes takes what
/// the back raised.
#[test]
fn the_state_is_256_bytes_each_key_at_its_dik_code() {
    let devices = devices();
    let id = keyboard(&devices, 0);
    for event in [
        key(VK_A, true),
        key(VK_SHIFT, true),
        key(VK_UP, true),
        key(VK_LWIN, true),
        Event::Button {
            window: WINDOW,
            key: 1,
            down: true,
        },
    ] {
        hand(&devices, event);
    }
    let mut read = (0, [0; KEYBOARD_BYTES]);
    let lines = debug_lines(|| read = state(&devices, id));
    assert_eq!(read.0, DI_OK);
    assert_eq!(down(&read.1), [0x1e, 0x2a, 0xc8]);
    assert!(down(&read.1).iter().all(|at| read.1[*at] == KEY_DOWN));
    assert_eq!(
        lines,
        [
            "imp.call c=IDirectInputDeviceA::GetDeviceState a=1,100 o=1e,80,2a,80,c8,80 v=0 by=window-input"
        ]
    );
    hand(&devices, key(VK_A, false));
    let (answer, bytes) = state(&devices, id);
    assert_eq!(answer, DI_OK);
    assert_eq!(down(&bytes), [0x2a, 0xc8]);
}

/// The buffer takes each change from the one after its `Acquire`: a key
/// down before it is not taken, its going up is. A held key's repeat is no
/// change. A peek leaves the oldest; a read without it takes; an empty
/// buffer answers 0 with a count of 0. Each event its `DIK_` code, `0x80`
/// down or 0 up, the pump's time and the change's number.
#[test]
fn the_buffer_takes_each_change_from_the_acquire_and_a_peek_leaves_it() {
    let devices = devices();
    assert_eq!(devices.direct_input_create(INSTANCE, 0x0500, 0), DI_OK);
    let mut id = 0;
    assert_eq!(
        devices.create_device(Some(&GUID_SYS_KEYBOARD), 0, &mut id),
        DI_OK
    );
    assert_eq!(devices.set_data_format(id, Some(&KEYBOARD_FORMAT)), DI_OK);
    assert_eq!(
        devices.set_property(id, DIPROP_BUFFERSIZE, Some(&buffer(8))),
        DI_OK
    );
    hand(&devices, key(VK_A, true));
    assert_eq!(devices.acquire(id), DI_OK);
    devices.desk().screen().back().frame(0x64);
    for event in [
        key(VK_A, false),
        key(VK_W, true),
        key(VK_W, true),
        key(VK_W, false),
    ] {
        hand(&devices, event);
    }
    let up = [0x1e, 0, 0x64, 1];
    let mut peeked = (0, 0, Vec::new());
    let lines = debug_lines(|| peeked = data(&devices, id, 1, DIGDD_PEEK));
    assert_eq!(peeked, (DI_OK, 1, vec![up]));
    assert_eq!(
        lines,
        [
            "imp.call c=IDirectInputDeviceA::GetDeviceData a=1,10,1,1 o=1,1e,0,64,1 v=0 by=window-input"
        ]
    );
    assert_eq!(data(&devices, id, 1, DIGDD_PEEK), (DI_OK, 1, vec![up]));
    assert_eq!(data(&devices, id, 1, 0), (DI_OK, 1, vec![up]));
    assert_eq!(
        data(&devices, id, INFINITE, 0),
        (DI_OK, 2, vec![[0x11, 0x80, 0x64, 2], [0x11, 0, 0x64, 3]])
    );
    assert_eq!(data(&devices, id, 1, 0), (DI_OK, 0, vec![]));
}

/// A full buffer keeps the oldest and drops the newest, as Wine's; the next
/// read that takes answers `DI_BUFFEROVERFLOW`, and the one after 0. A
/// reader more than 256 changes behind has the last 256 and the same
/// answer. No `into` counts the events and hands none.
#[test]
fn a_full_buffer_keeps_the_oldest_and_says_it_overflowed() {
    let devices = devices();
    let id = keyboard(&devices, 2);
    for event in [key(VK_A, true), key(VK_A, false), key(VK_W, true)] {
        hand(&devices, event);
    }
    let (answer, count, events) = data(&devices, id, INFINITE, 0);
    assert_eq!((answer, count), (DI_BUFFEROVERFLOW, 2));
    assert_eq!(events, [[0x1e, 0x80, 0, 0], [0x1e, 0, 0, 1]]);
    assert_eq!(data(&devices, id, INFINITE, 0), (DI_OK, 0, vec![]));

    let devices = self::devices();
    let id = keyboard(&devices, 0x1000);
    for at in 0..300 {
        hand(&devices, key(VK_A, at % 2 == 0));
    }
    let mut count = INFINITE;
    let answer = devices.get_device_data(id, 0x10, Some(&mut count), DIGDD_PEEK, None);
    assert_eq!((answer, count), (DI_BUFFEROVERFLOW, 0x100));
    let (answer, count, events) = data(&devices, id, INFINITE, 0);
    assert_eq!((answer, count), (DI_BUFFEROVERFLOW, 0x100));
    assert_eq!(events[0], [0x1e, 0x80, 0, 300 - 0x100]);
    assert_eq!(data(&devices, id, INFINITE, 0), (DI_OK, 0, vec![]));
}

/// A blur lets every key go: the state reads none down, and the buffer takes
/// each key's going up, in key order.
#[test]
fn a_blur_lets_every_key_go_in_the_state_and_the_buffer() {
    let devices = devices();
    let id = keyboard(&devices, 8);
    for event in [
        key(VK_W, true),
        key(VK_A, true),
        Event::Active {
            window: WINDOW,
            active: false,
        },
    ] {
        hand(&devices, event);
    }
    let (answer, bytes) = state(&devices, id);
    assert_eq!(answer, DI_OK);
    assert_eq!(down(&bytes), [0usize; 0]);
    let (answer, count, events) = data(&devices, id, INFINITE, 0);
    assert_eq!((answer, count), (DI_OK, 4));
    assert_eq!(
        events
            .iter()
            .map(|event| [event[0], event[1]])
            .collect::<Vec<_>>(),
        [[0x11, 0x80], [0x1e, 0x80], [0x1e, 0], [0x11, 0]]
    );
}

/// Wine's refusals: a read of a device not acquired, an `Acquire` before a
/// format, a buffered read with no buffer, a record under 16 bytes, no
/// count, a state not 256 bytes or no buffer, and any change while
/// acquired. A second `Acquire` and a second `Unacquire` answer
/// `DI_NOEFFECT`. A format whose state is not 256 bytes is refused, the
/// wall; a header of other sizes too, and none is `E_POINTER`.
#[test]
fn refusals_before_the_device_is_ready_and_while_it_is_acquired() {
    let devices = devices();
    assert_eq!(devices.direct_input_create(INSTANCE, 0x0500, 0), DI_OK);
    let mut id = 0;
    assert_eq!(
        devices.create_device(Some(&GUID_SYS_KEYBOARD), 0, &mut id),
        DI_OK
    );
    assert_eq!(devices.acquire(id), DIERR_INVALIDPARAM);
    assert_eq!(state(&devices, id).0, DIERR_NOTACQUIRED);
    assert_eq!(devices.set_data_format(id, None), E_POINTER);
    let mut small = KEYBOARD_FORMAT;
    small[3] = 0x10;
    assert_eq!(
        devices.set_data_format(id, Some(&small)),
        DIERR_INVALIDPARAM
    );
    let mut sized = KEYBOARD_FORMAT;
    sized[1] = 0x18;
    assert_eq!(
        devices.set_data_format(id, Some(&sized)),
        DIERR_INVALIDPARAM
    );
    assert_eq!(devices.set_data_format(id, Some(&KEYBOARD_FORMAT)), DI_OK);
    assert_eq!(devices.acquire(id), DI_OK);
    assert_eq!(data(&devices, id, 1, 0).0, DIERR_NOTBUFFERED);
    let mut bytes = [0; KEYBOARD_BYTES];
    assert_eq!(
        devices.get_device_state(id, 0x80, Some(&mut bytes[..0x80])),
        DIERR_INVALIDPARAM
    );
    assert_eq!(
        devices.get_device_state(id, 0x100, None),
        DIERR_INVALIDPARAM
    );
    assert_eq!(devices.acquire(id), DI_NOEFFECT);
    assert_eq!(
        devices.set_data_format(id, Some(&KEYBOARD_FORMAT)),
        DIERR_ACQUIRED
    );
    assert_eq!(
        devices.set_cooperative_level(id, WINDOW, DISCL_NONEXCLUSIVE | DISCL_FOREGROUND),
        DIERR_ACQUIRED
    );
    assert_eq!(
        devices.set_property(id, DIPROP_BUFFERSIZE, Some(&buffer(4))),
        DIERR_ACQUIRED
    );
    assert_eq!(devices.unacquire(id), DI_OK);
    assert_eq!(devices.unacquire(id), DI_NOEFFECT);
    assert_eq!(
        devices.set_property(id, DIPROP_BUFFERSIZE, Some(&buffer(4))),
        DI_OK
    );
    assert_eq!(data(&devices, id, 1, 0).0, DIERR_NOTACQUIRED);
    assert_eq!(devices.acquire(id), DI_OK);
    let mut count = 1;
    let short = devices.get_device_data(id, 8, Some(&mut count), 0, None);
    assert_eq!(short, DIERR_INVALIDPARAM);
    assert_eq!(
        devices.get_device_data(id, 0x10, None, 0, None),
        DIERR_INVALIDPARAM
    );
}

/// Wine's level checks: exactly one of exclusive and non-exclusive and one
/// of foreground and background, else `DIERR_INVALIDPARAM`; an exclusive
/// background keyboard `DIERR_UNSUPPORTED`. And its property checks: no
/// header or a header of other sizes, an object named, `DIERR_INVALIDPARAM`;
/// another `dwHow` or another property `DIERR_UNSUPPORTED`, the gap.
#[test]
fn levels_and_properties_are_checked_as_wines() {
    let devices = devices();
    assert_eq!(devices.direct_input_create(INSTANCE, 0x0500, 0), DI_OK);
    let mut id = 0;
    assert_eq!(
        devices.create_device(Some(&GUID_SYS_KEYBOARD), 0, &mut id),
        DI_OK
    );
    let answers: Vec<u32> = [
        0,
        DISCL_EXCLUSIVE | DISCL_NONEXCLUSIVE | DISCL_FOREGROUND,
        DISCL_NONEXCLUSIVE,
        DISCL_NONEXCLUSIVE | DISCL_FOREGROUND | DISCL_BACKGROUND,
        DISCL_EXCLUSIVE | DISCL_BACKGROUND,
        DISCL_EXCLUSIVE | DISCL_FOREGROUND,
        DISCL_NONEXCLUSIVE | DISCL_BACKGROUND,
    ]
    .into_iter()
    .map(|flags| devices.set_cooperative_level(id, WINDOW, flags))
    .collect();
    assert_eq!(
        answers,
        [
            DIERR_INVALIDPARAM,
            DIERR_INVALIDPARAM,
            DIERR_INVALIDPARAM,
            DIERR_INVALIDPARAM,
            DIERR_UNSUPPORTED,
            DI_OK,
            DI_OK
        ]
    );
    assert_eq!(devices.level(id), Some((WINDOW, 0xa)));
    let property =
        |property: u32, header: Option<&[u32]>| devices.set_property(id, property, header);
    assert_eq!(property(DIPROP_BUFFERSIZE, None), DIERR_INVALIDPARAM);
    assert_eq!(
        property(DIPROP_BUFFERSIZE, Some(&[0x14, 0xc, 0, 0, 8])),
        DIERR_INVALIDPARAM
    );
    assert_eq!(property(2, Some(&buffer(0))), DIERR_UNSUPPORTED);
    assert_eq!(
        property(DIPROP_BUFFERSIZE, Some(&[0x10, 0x10, 0, 0])),
        DIERR_INVALIDPARAM
    );
    assert_eq!(
        property(DIPROP_BUFFERSIZE, Some(&[0x14, 0x10, 0, 1, 8])),
        DIERR_UNSUPPORTED
    );
    assert_eq!(
        property(DIPROP_BUFFERSIZE, Some(&[0x14, 0x10, 4, 0, 8])),
        DIERR_INVALIDPARAM
    );
    assert_eq!(property(DIPROP_BUFFERSIZE, Some(&buffer(8))), DI_OK);
}

/// A device's `Release` counts down; at 0 it goes, and a call on it answers
/// `DIERR_NOTINITIALIZED` with its line; a second `Release` 0.
#[test]
fn a_released_device_goes_and_a_call_on_it_answers_not_initialized() {
    let devices = devices();
    let id = keyboard(&devices, 4);
    let lines = debug_lines(|| assert_eq!(devices.release_device(id), 0));
    assert_eq!(
        lines,
        ["imp.call c=IDirectInputDeviceA::Release a=1 v=0 by=window-input"]
    );
    let lines = debug_lines(|| assert_eq!(devices.unacquire(id), DIERR_NOTINITIALIZED));
    assert_eq!(
        lines,
        ["imp.call c=IDirectInputDeviceA::Unacquire a=1 v=80070015 by=window-input"]
    );
    assert_eq!(state(&devices, id).0, DIERR_NOTINITIALIZED);
    assert_eq!(data(&devices, id, 1, 0).0, DIERR_NOTINITIALIZED);
    assert_eq!(devices.release_device(id), 0);
    assert_eq!(devices.level(id), None);
}

type ComRig = Com<Page>;
type This = *mut Interface<Page>;
type Bare = unsafe extern "system" fn(This) -> u32;
type CreateDevice = unsafe extern "system" fn(This, *const [u8; 16], *mut This, u32) -> u32;
type Words = unsafe extern "system" fn(This, *const u32) -> u32;
type Two = unsafe extern "system" fn(This, u32, u32) -> u32;
type Property = unsafe extern "system" fn(This, u32, *const u32) -> u32;
type GetState = unsafe extern "system" fn(This, u32, *mut u8) -> u32;
type GetData = unsafe extern "system" fn(This, u32, *mut u8, *mut u32, u32) -> u32;
type One = unsafe extern "system" fn(This, u32) -> u32;
type Four = unsafe extern "system" fn(This, u32, u32, u32, u32) -> u32;

#[expect(unsafe_code, reason = "the created word is this test's own")]
fn com() -> (&'static ComRig, This) {
    let com: &'static ComRig = Box::leak(Box::new(Com::new(devices())));
    let mut object: This = core::ptr::null_mut();
    // SAFETY: `object` is this test's own word.
    let answer = unsafe { com.direct_input_create(INSTANCE, 0x0500, &raw mut object, 0) };
    assert_eq!(answer, DI_OK);
    assert!(!object.is_null());
    (com, object)
}

/// The word at `offset` of `this`'s table: what a caller reads as
/// `*(*obj + off)`, on the host's own slot size.
///
/// # Safety
/// `this` is live and its table holds that slot.
#[expect(unsafe_code, reason = "reading a table as a program does")]
unsafe fn slot(this: This, offset: usize) -> usize {
    // SAFETY: by this function's contract.
    unsafe {
        let table = (*this).table.cast::<usize>();
        *table.add(offset / 4)
    }
}

/// The tables by offset, as a caller's setup and reads call them, with its
/// own records: the device made through the object's `0x0c`, its format,
/// level, buffer and acquire through `0x2c`, `0x34`, `0x18` and `0x1c`; its
/// state through `0x24` and a peek then a take through `0x28`; then
/// `0x20`, and `0x08` on the device and the object. A failed create and a
/// mouse write null; a null word is `E_POINTER`.
#[test]
#[expect(unsafe_code, reason = "calling the tables as a program does")]
fn the_tables_serve_a_callers_calls_by_offset() {
    let (com, object) = com();
    let mut device: This = core::ptr::null_mut();
    // SAFETY: each slot is called with the interface it was read from and
    // this test's own records.
    unsafe {
        let create: CreateDevice = core::mem::transmute(slot(object, 0x0c));
        let keyboard = GUID_SYS_KEYBOARD;
        assert_eq!(
            create(object, &raw const keyboard, &raw mut device, 0),
            DI_OK
        );
        assert!(!device.is_null());
        assert_ne!((*device).table, (*object).table);
        let mouse = GUID_SYS_MOUSE;
        let mut none: This = core::ptr::dangling_mut();
        assert_eq!(
            create(object, &raw const mouse, &raw mut none, 0),
            DIERR_DEVICENOTREG
        );
        assert!(none.is_null());
        let nowhere = core::ptr::null_mut();
        assert_eq!(create(object, &raw const keyboard, nowhere, 0), E_POINTER);

        let format: Words = core::mem::transmute(slot(device, 0x2c));
        let record = [0x18, 0x10, 2, 0x100, 0x100, 0];
        assert_eq!(format(device, record.as_ptr()), DI_OK);
        let level: Two = core::mem::transmute(slot(device, 0x34));
        assert_eq!(
            level(device, WINDOW, DISCL_NONEXCLUSIVE | DISCL_FOREGROUND),
            DI_OK
        );
        let property: Property = core::mem::transmute(slot(device, 0x18));
        let size = buffer(0x10);
        assert_eq!(property(device, DIPROP_BUFFERSIZE, size.as_ptr()), DI_OK);
        let acquire: Bare = core::mem::transmute(slot(device, 0x1c));
        assert_eq!(acquire(device), DI_OK);

        com.devices().desk().screen().back().hand(key(VK_A, true));
        let get_state: GetState = core::mem::transmute(slot(device, 0x24));
        let mut bytes = [0u8; KEYBOARD_BYTES];
        assert_eq!(get_state(device, 0x100, bytes.as_mut_ptr()), DI_OK);
        assert_eq!(down(&bytes), [0x1e]);

        let get_data: GetData = core::mem::transmute(slot(device, 0x28));
        let mut event = [0u32; 4];
        let mut count = 1;
        let at = event.as_mut_ptr().cast::<u8>();
        assert_eq!(
            get_data(device, 0x10, at, &raw mut count, DIGDD_PEEK),
            DI_OK
        );
        assert_eq!((count, event), (1, [0x1e, 0x80, 0, 0]));
        let mut event = [0u32; 4];
        let at = event.as_mut_ptr().cast::<u8>();
        assert_eq!(get_data(device, 0x10, at, &raw mut count, 0), DI_OK);
        assert_eq!((count, event), (1, [0x1e, 0x80, 0, 0]));
        assert_eq!(get_data(device, 0x10, at, &raw mut count, 0), DI_OK);
        assert_eq!(count, 0);

        let unacquire: Bare = core::mem::transmute(slot(device, 0x20));
        assert_eq!(unacquire(device), DI_OK);
        let release: Bare = core::mem::transmute(slot(device, 0x08));
        assert_eq!(release(device), 0);
        let release: Bare = core::mem::transmute(slot(object, 0x08));
        assert_eq!(release(object), 0);

        let mut failed: This = core::ptr::dangling_mut();
        assert_eq!(
            com.direct_input_create(INSTANCE, 0x0800, &raw mut failed, 0),
            DIERR_OLDDIRECTINPUTVERSION
        );
        assert!(failed.is_null());
        assert_eq!(
            com.direct_input_create(INSTANCE, 0x0500, core::ptr::null_mut(), 0),
            E_POINTER
        );
    }
}

/// A slot with no front answers `DIERR_UNSUPPORTED`, popping its own
/// arguments, with one `input.absent` line naming its interface and offset.
#[test]
#[expect(unsafe_code, reason = "calling the tables as a program does")]
fn a_slot_with_no_front_answers_unsupported_with_its_line() {
    let (_, object) = com();
    let mut device: This = core::ptr::null_mut();
    // SAFETY: as above.
    unsafe {
        let create: CreateDevice = core::mem::transmute(slot(object, 0x0c));
        let keyboard = GUID_SYS_KEYBOARD;
        assert_eq!(
            create(object, &raw const keyboard, &raw mut device, 0),
            DI_OK
        );
        let caps: One = core::mem::transmute(slot(device, 0x0c));
        let mut answer = 0;
        let lines = debug_lines(|| answer = caps(device, 0));
        assert_eq!(answer, DIERR_UNSUPPORTED);
        assert_eq!(lines, ["input.absent c=IDirectInputDeviceA i=c"]);
        let enumerate: Four = core::mem::transmute(slot(object, 0x10));
        let lines = debug_lines(|| answer = enumerate(object, 0, 0, 0, 0));
        assert_eq!(answer, DIERR_UNSUPPORTED);
        assert_eq!(lines, ["input.absent c=IDirectInputA i=10"]);
    }
}

/// A key's `DIK_` code is its scan code, the `0xE0` prefix bit 7, as
/// `dinput.h` numbers them; a key with no scan code has none.
#[test]
fn dik_codes_are_the_scan_codes_with_the_prefix_in_bit_7() {
    let codes: Vec<u8> = [
        0x1b, b'\r', VK_SHIFT, 0x11, 0x12, VK_A, VK_W, b'Z', VK_UP, 0x6f, 0x2e, VK_LWIN, 1,
    ]
    .into_iter()
    .map(map::dik)
    .collect();
    // DIK_ESCAPE, DIK_RETURN, DIK_LSHIFT, DIK_LCONTROL, DIK_LMENU, DIK_A,
    // DIK_W, DIK_Z, DIK_UP, DIK_DIVIDE, DIK_DELETE, none, none.
    assert_eq!(
        codes,
        [
            0x01, 0x1c, 0x2a, 0x1d, 0x38, 0x1e, 0x11, 0x2c, 0xc8, 0xb5, 0xd3, 0, 0
        ]
    );
}

/// The changes keep the last 256 by number across the count's wrap: the
/// oldest past that and one not yet come are `None`.
#[test]
fn changes_keep_the_last_256_across_the_counts_wrap() {
    let mut changes = Changes::new();
    changes.count = u32::MAX - 1;
    let start = changes.count();
    let total = u32::try_from(CHANGES).unwrap_or(u32::MAX) + 4;
    for number in 0..total {
        changes.push(Change {
            key: VK_A,
            down: number % 2 == 0,
            time: number,
        });
    }
    assert_eq!(changes.count(), start.wrapping_add(total));
    assert_eq!(changes.get(start), None);
    assert_eq!(changes.get(start.wrapping_add(3)), None);
    let oldest = changes.get(start.wrapping_add(4));
    assert_eq!(oldest.map(|change| change.time), Some(4));
    let newest = changes.get(start.wrapping_add(total - 1));
    assert_eq!(newest.map(|change| change.time), Some(total - 1));
    assert_eq!(changes.get(start.wrapping_add(total)), None);
}
