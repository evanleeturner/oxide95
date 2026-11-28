// SPDX-License-Identifier: MIT
//! DINPUT's object and its keyboards in a file's 32-bit numbers, over the
//! program's [`Desk`]: the portable part [`crate::com::Com`]'s tables call.
//! A front answers what a program reads back of a call, its return and what
//! it wrote; DINPUT is never rebuilt. The checks and their order are Wine's
//! DINPUT's, read from its source, none from a run.
//!
//! A device is numbered from 1 in the order it was made. Its state is the
//! keys as the pump left them, each at its [`map::dik`] code; its buffer
//! takes the keys' [`crate::Changes`] while it is acquired, from the first
//! after its `Acquire`, each key with a `DIK_` code a [`Datum`], up to its
//! `DIPROP_BUFFERSIZE`; a change past that size, or one the changes no longer
//! keep, is lost, and the next read answers [`DI_BUFFEROVERFLOW`], as Wine's
//! keeps the oldest and drops the newest. A read pumps the back first, as a
//! polled USER32 name does.
//!
//! Each call writes one `imp.call` line, `c` the method as
//! `INTERFACE::NAME`, a device's `a` its number first; a slot with no front
//! one `input.absent` line.

use alloc::collections::{BTreeMap, VecDeque};
use core::cell::RefCell;

use window::desk::Desk;
use window::{Numbers, Screen};

use crate::dinput::{
    DATA_FORMAT_SIZE, DI_BUFFEROVERFLOW, DI_NOEFFECT, DI_OK, DIERR_ACQUIRED,
    DIERR_BETADIRECTINPUTVERSION, DIERR_DEVICENOTREG, DIERR_INVALIDPARAM, DIERR_NOAGGREGATION,
    DIERR_NOTACQUIRED, DIERR_NOTBUFFERED, DIERR_NOTINITIALIZED, DIERR_OLDDIRECTINPUTVERSION,
    DIERR_UNSUPPORTED, DIGDD_PEEK, DIPH_DEVICE, DIPROP_BUFFERSIZE, DISCL_BACKGROUND,
    DISCL_EXCLUSIVE, DISCL_FOREGROUND, DISCL_NONEXCLUSIVE, E_POINTER, FORMAT_DATA_SIZE,
    FORMAT_WORDS, INFINITE, KEY_DOWN, KEYBOARD_BYTES, KEYBOARDS, OBJECT_DATA_SIZE,
    OBJECT_FORMAT_SIZE, PROP_DATA, PROP_DWORD_SIZE, PROP_HEADER_SIZE, PROP_HOW, PROP_OBJ, VERSIONS,
    guid_words,
};
use crate::{CHANGES, Input, map};

/// One buffered event as `DIDEVICEOBJECTDATA` lays it: `dwOfs` the key's
/// `DIK_` code, `dwData` `0x80` down or 0 up, `dwTimeStamp` the back's time
/// as its pump began, `dwSequence` the change's number.
pub type Datum = [u32; 4];

/// One keyboard a program made.
#[derive(Debug, Default)]
struct Device {
    refs: u32,
    /// A keyboard's data format set: its state is 256 bytes.
    formatted: bool,
    /// The level's window and flags, kept and not acted on.
    window: u32,
    level: u32,
    acquired: bool,
    /// `DIPROP_BUFFERSIZE`: the most events held; 0 unbuffered.
    buffer: u32,
    queue: VecDeque<Datum>,
    overflow: bool,
    /// The number of the next of the keys' changes this takes.
    next: u32,
}

#[derive(Debug, Default)]
struct State {
    /// The object's count: 0 before `DirectInputCreateA`, and once released.
    refs: u32,
    devices: BTreeMap<u32, Device>,
    /// The number the last device made took.
    made: u32,
}

/// One program's DINPUT object and its keyboards, over its desk.
pub struct Devices<'d, S> {
    desk: &'d Desk<Input<S>>,
    state: RefCell<State>,
}

impl<'d, S: Screen> Devices<'d, S> {
    #[must_use]
    pub fn new(desk: &'d Desk<Input<S>>) -> Self {
        Self {
            desk,
            state: RefCell::new(State::default()),
        }
    }

    #[must_use]
    pub const fn desk(&self) -> &'d Desk<Input<S>> {
        self.desk
    }

    /// The window and the flags `device`'s last `SetCooperativeLevel`
    /// kept, 0 and 0 before one; `None` for a device not made or gone.
    #[must_use]
    pub fn level(&self, device: u32) -> Option<(u32, u32)> {
        let state = self.state.borrow();
        state
            .devices
            .get(&device)
            .map(|kept| (kept.window, kept.level))
    }

    /// Writes the call's one line: `a` and `o` only when the call has them,
    /// as the USER32 fronts' lines show them.
    fn line(&self, call: &str, arguments: &[u32], wrote: &[u32], answer: u32) {
        let (a, o) = (Numbers(arguments), Numbers(wrote));
        let v = oxide_trace::__shown!(answer);
        self.desk
            .screen()
            .quiet(|| match (arguments.is_empty(), wrote.is_empty()) {
                (true, true) => log::debug!(c = call, v:% = v, by = "window-input"; "imp.call"),
                (false, true) => log::debug!(c = call, a:% = a, v:% = v,
                    by = "window-input"; "imp.call"),
                (true, false) => log::debug!(c = call, o:% = o, v:% = v,
                    by = "window-input"; "imp.call"),
                (false, false) => log::debug!(c = call, a:% = a, o:% = o, v:% = v,
                    by = "window-input"; "imp.call"),
            });
    }

    /// Runs `call` on device `device`'s state, the line written with its
    /// answer; `DIERR_NOTINITIALIZED` for a device not made or gone.
    fn on(
        &self,
        call: &str,
        arguments: &[u32],
        device: u32,
        call_on: impl FnOnce(&mut Device) -> u32,
    ) -> u32 {
        let answer = self
            .state
            .borrow_mut()
            .devices
            .get_mut(&device)
            .map_or(DIERR_NOTINITIALIZED, call_on);
        self.line(call, arguments, &[], answer);
        answer
    }

    /// The keys' changes since `device` last took them, into its buffer
    /// while it is acquired.
    fn take(&self, device: &mut Device) {
        if !device.acquired {
            return;
        }
        let changes = self.desk.screen().changes();
        let count = changes.count();
        let kept = u32::try_from(CHANGES).unwrap_or(u32::MAX);
        if count.wrapping_sub(device.next) > kept {
            device.overflow = true;
            device.next = count.wrapping_sub(kept);
        }
        let room = usize::try_from(device.buffer).unwrap_or(usize::MAX);
        while device.next != count {
            let number = device.next;
            device.next = number.wrapping_add(1);
            let Some(change) = changes.get(number) else {
                device.overflow = true;
                continue;
            };
            let code = map::dik(change.key);
            if code == 0 {
                continue;
            }
            if device.queue.len() >= room {
                device.overflow = true;
                continue;
            }
            let data = if change.down { KEY_DOWN } else { 0 };
            device
                .queue
                .push_back([u32::from(code), u32::from(data), change.time, number]);
        }
    }

    /// `DirectInputCreateA`: 0, the object made and counted once more;
    /// `DIERR_NOAGGREGATION` for an outer object, `DIERR_INVALIDPARAM` for
    /// no instance, and for `version` 0, one later than 7 and one below that
    /// is none of [`VERSIONS`], Wine's 3 answers. A second create hands the
    /// same object. The caller's word is the tables'.
    #[must_use]
    pub fn direct_input_create(&self, instance: u32, version: u32, outer: u32) -> u32 {
        let answer = if outer != 0 {
            DIERR_NOAGGREGATION
        } else if instance == 0 {
            DIERR_INVALIDPARAM
        } else if version == 0 {
            DIERR_NOTINITIALIZED
        } else if version > VERSIONS[VERSIONS.len() - 1] {
            DIERR_OLDDIRECTINPUTVERSION
        } else if !VERSIONS.contains(&version) {
            DIERR_BETADIRECTINPUTVERSION
        } else {
            let mut state = self.state.borrow_mut();
            state.refs = state.refs.saturating_add(1);
            DI_OK
        };
        self.line(
            "DINPUT!DirectInputCreateA",
            &[instance, version, outer],
            &[],
            answer,
        );
        answer
    }

    /// The object's `Release`: the count left. Its devices keep their own.
    #[must_use]
    pub fn release(&self) -> u32 {
        let left = {
            let mut state = self.state.borrow_mut();
            state.refs = state.refs.saturating_sub(1);
            state.refs
        };
        self.line("IDirectInputA::Release", &[], &[], left);
        left
    }

    /// `CreateDevice`: 0 and `id` a new keyboard's number for any of
    /// [`KEYBOARDS`]; `DIERR_DEVICENOTREG` for any other device, the mouse's
    /// included; `E_POINTER` for no GUID; `DIERR_NOTINITIALIZED` once the
    /// object is released. `outer` is shown and not read.
    #[must_use]
    pub fn create_device(&self, guid: Option<&[u8; 16]>, outer: u32, id: &mut u32) -> u32 {
        let mut arguments = [0; 5];
        let shown: &[u32] = if let Some(guid) = guid {
            arguments[..4].copy_from_slice(&guid_words(guid));
            arguments[4] = outer;
            &arguments
        } else {
            arguments[0] = outer;
            &arguments[..1]
        };
        let answer = {
            let mut state = self.state.borrow_mut();
            match guid {
                None => E_POINTER,
                Some(_) if state.refs == 0 => DIERR_NOTINITIALIZED,
                Some(guid) if KEYBOARDS.contains(guid) => {
                    state.made = state.made.wrapping_add(1);
                    *id = state.made;
                    let device = Device {
                        refs: 1,
                        ..Device::default()
                    };
                    state.devices.insert(*id, device);
                    DI_OK
                }
                Some(_) => DIERR_DEVICENOTREG,
            }
        };
        let wrote = [*id];
        let wrote: &[u32] = if answer == DI_OK { &wrote } else { &[] };
        self.line("IDirectInputA::CreateDevice", shown, wrote, answer);
        answer
    }

    /// The device's `Release`: the count left; at 0 the device goes. 0 for a
    /// device gone.
    #[must_use]
    pub fn release_device(&self, device: u32) -> u32 {
        let left = {
            let mut state = self.state.borrow_mut();
            let left = state.devices.get_mut(&device).map_or(0, |kept| {
                kept.refs = kept.refs.saturating_sub(1);
                kept.refs
            });
            if left == 0 {
                state.devices.remove(&device);
            }
            left
        };
        self.line("IDirectInputDeviceA::Release", &[device], &[], left);
        left
    }

    /// `SetDataFormat`: 0 for a keyboard's format, its header's
    /// `dwDataSize` 256; `E_POINTER` for none; `DIERR_INVALIDPARAM` for a
    /// header of other sizes, and for another data size, the named wall;
    /// `DIERR_ACQUIRED` while acquired. The header's 5 words are read, its
    /// objects are not.
    #[must_use]
    pub fn set_data_format(&self, device: u32, format: Option<&[u32; FORMAT_WORDS]>) -> u32 {
        let mut arguments = [0; FORMAT_WORDS + 1];
        arguments[0] = device;
        let shown: &[u32] = if let Some(format) = format {
            arguments[1..].copy_from_slice(format);
            &arguments
        } else {
            &arguments[..1]
        };
        self.on(
            "IDirectInputDeviceA::SetDataFormat",
            shown,
            device,
            |kept| {
                let Some(format) = format else {
                    return E_POINTER;
                };
                let keyboard = usize::try_from(format[FORMAT_DATA_SIZE]) == Ok(KEYBOARD_BYTES);
                if format[0] != DATA_FORMAT_SIZE || format[1] != OBJECT_FORMAT_SIZE {
                    DIERR_INVALIDPARAM
                } else if kept.acquired {
                    DIERR_ACQUIRED
                } else if !keyboard {
                    DIERR_INVALIDPARAM
                } else {
                    kept.formatted = true;
                    DI_OK
                }
            },
        )
    }

    /// `SetCooperativeLevel`: 0, the window and the flags kept and not acted
    /// on; `DIERR_INVALIDPARAM` for flags without exactly one of
    /// `DISCL_EXCLUSIVE` and `DISCL_NONEXCLUSIVE` and one of
    /// `DISCL_FOREGROUND` and `DISCL_BACKGROUND`; `DIERR_UNSUPPORTED` for an
    /// exclusive background keyboard; `DIERR_ACQUIRED` while acquired.
    #[must_use]
    pub fn set_cooperative_level(&self, device: u32, window: u32, flags: u32) -> u32 {
        let call = "IDirectInputDeviceA::SetCooperativeLevel";
        self.on(call, &[device, window, flags], device, |kept| {
            let one = |a: u32, b: u32| (flags & a == 0) != (flags & b == 0);
            if !one(DISCL_EXCLUSIVE, DISCL_NONEXCLUSIVE) || !one(DISCL_FOREGROUND, DISCL_BACKGROUND)
            {
                DIERR_INVALIDPARAM
            } else if flags & DISCL_EXCLUSIVE != 0 && flags & DISCL_BACKGROUND != 0 {
                DIERR_UNSUPPORTED
            } else if kept.acquired {
                DIERR_ACQUIRED
            } else {
                kept.window = window;
                kept.level = flags;
                DI_OK
            }
        })
    }

    /// `SetProperty`: for `DIPROP_BUFFERSIZE` on the whole device, 0, the
    /// buffer emptied and holding `dwData` events from now on.
    /// `DIERR_INVALIDPARAM` for no header, a header of other sizes, or an
    /// object named; `DIERR_UNSUPPORTED` for another `dwHow`, and for every
    /// other property, the named gap; `DIERR_ACQUIRED` while acquired.
    /// `header` is its first 4 words, or 5 for a `DIPROPDWORD`.
    #[must_use]
    pub fn set_property(&self, device: u32, property: u32, header: Option<&[u32]>) -> u32 {
        let mut arguments = [0; 7];
        arguments[..2].copy_from_slice(&[device, property]);
        let words = header.map_or(0, <[u32]>::len).min(5);
        if let Some(header) = header {
            arguments[2..2 + words].copy_from_slice(&header[..words]);
        }
        let shown = &arguments[..2 + words];
        self.on("IDirectInputDeviceA::SetProperty", shown, device, |kept| {
            let Some(header) = header.filter(|header| header.len() >= 4) else {
                return DIERR_INVALIDPARAM;
            };
            if header[1] != PROP_HEADER_SIZE || property != DIPROP_BUFFERSIZE {
                return if header[1] == PROP_HEADER_SIZE {
                    DIERR_UNSUPPORTED
                } else {
                    DIERR_INVALIDPARAM
                };
            }
            let Some(&size) = header
                .get(PROP_DATA)
                .filter(|_| header[0] == PROP_DWORD_SIZE)
            else {
                return DIERR_INVALIDPARAM;
            };
            if header[PROP_HOW] != DIPH_DEVICE {
                DIERR_UNSUPPORTED
            } else if header[PROP_OBJ] != 0 {
                DIERR_INVALIDPARAM
            } else if kept.acquired {
                DIERR_ACQUIRED
            } else {
                kept.buffer = size;
                kept.queue.clear();
                kept.overflow = false;
                DI_OK
            }
        })
    }

    /// `Acquire`: 0, the buffer taking the keys' changes from the next one
    /// after the back is pumped; `DI_NOEFFECT` while acquired;
    /// `DIERR_INVALIDPARAM` with no data format set.
    #[must_use]
    pub fn acquire(&self, device: u32) -> u32 {
        self.desk.pump();
        let next = self.desk.screen().changes().count();
        self.on("IDirectInputDeviceA::Acquire", &[device], device, |kept| {
            if kept.acquired {
                DI_NOEFFECT
            } else if !kept.formatted {
                DIERR_INVALIDPARAM
            } else {
                kept.acquired = true;
                kept.next = next;
                DI_OK
            }
        })
    }

    /// `Unacquire`: 0, the changes until now taken into the buffer, which
    /// keeps them, and no more; `DI_NOEFFECT` while not acquired.
    #[must_use]
    pub fn unacquire(&self, device: u32) -> u32 {
        self.desk.pump();
        self.on(
            "IDirectInputDeviceA::Unacquire",
            &[device],
            device,
            |kept| {
                if !kept.acquired {
                    return DI_NOEFFECT;
                }
                self.take(kept);
                kept.acquired = false;
                DI_OK
            },
        )
    }

    /// `GetDeviceState`: 0, the 256 bytes written into `into`, each key's at
    /// its `DIK_` code, `0x80` while it is down, else 0, as the pump left the
    /// keys. `DIERR_INVALIDPARAM` for no buffer; `DIERR_NOTACQUIRED` while
    /// not acquired; `DIERR_INVALIDPARAM` with no format, or a size not 256.
    /// The line's `o` is each byte not 0, its code then the byte.
    #[must_use]
    pub fn get_device_state(&self, device: u32, size: u32, into: Option<&mut [u8]>) -> u32 {
        self.desk.pump();
        let mut wrote = [0; 2 * KEYBOARD_BYTES];
        let mut written = 0;
        let answer = {
            let mut state = self.state.borrow_mut();
            match (state.devices.get_mut(&device), into) {
                (None, _) => DIERR_NOTINITIALIZED,
                (Some(_), None) => DIERR_INVALIDPARAM,
                (Some(kept), _) if !kept.acquired => DIERR_NOTACQUIRED,
                (Some(kept), Some(into)) if kept.formatted && into.len() == KEYBOARD_BYTES => {
                    self.take(kept);
                    into.fill(0);
                    let keys = self.desk.screen().keys();
                    for key in (0..=u8::MAX).filter(|key| keys.down[usize::from(*key)]) {
                        let code = map::dik(key);
                        if code != 0 {
                            into[usize::from(code)] = KEY_DOWN;
                        }
                    }
                    for (code, &byte) in (0u32..).zip(into.iter()).filter(|(_, byte)| **byte != 0) {
                        wrote[written] = code;
                        wrote[written + 1] = u32::from(byte);
                        written += 2;
                    }
                    DI_OK
                }
                (Some(_), Some(_)) => DIERR_INVALIDPARAM,
            }
        };
        let call = "IDirectInputDeviceA::GetDeviceState";
        self.line(call, &[device, size], &wrote[..written], answer);
        answer
    }

    /// `GetDeviceData`: 0, up to `count` of the buffer's events, oldest
    /// first, handed to `into` by their place, and `count` how many; with
    /// `DIGDD_PEEK` they stay in the buffer, else they leave it.
    /// `DI_BUFFEROVERFLOW` in place of 0 when input was lost since the last
    /// read that took. `DIERR_NOTBUFFERED` for a buffer size of 0,
    /// `DIERR_NOTACQUIRED` while not acquired, `DIERR_INVALIDPARAM` for a
    /// record smaller than `DIDEVICEOBJECTDATA`'s 16 bytes or no count. No
    /// `into` counts the events and hands none, as a flush does. The line's
    /// `o` is the count and each event's 4 words.
    #[must_use]
    pub fn get_device_data(
        &self,
        device: u32,
        size: u32,
        count: Option<&mut u32>,
        flags: u32,
        mut into: Option<&mut dyn FnMut(usize, Datum)>,
    ) -> u32 {
        self.desk.pump();
        let asked = count.as_deref().copied().unwrap_or(0);
        let mut wrote = alloc::vec::Vec::new();
        let answer = {
            let mut state = self.state.borrow_mut();
            match (state.devices.get_mut(&device), count) {
                (None, _) => DIERR_NOTINITIALIZED,
                (Some(kept), _) if kept.buffer == 0 => DIERR_NOTBUFFERED,
                (Some(kept), _) if !kept.acquired => DIERR_NOTACQUIRED,
                (Some(_), None) => DIERR_INVALIDPARAM,
                (Some(_), Some(_)) if size < OBJECT_DATA_SIZE => DIERR_INVALIDPARAM,
                (Some(kept), Some(count)) => {
                    self.take(kept);
                    let waiting = kept.queue.len();
                    let handed = if *count == INFINITE {
                        waiting
                    } else {
                        waiting.min(usize::try_from(*count).unwrap_or(usize::MAX))
                    };
                    *count = u32::try_from(handed).unwrap_or(u32::MAX);
                    wrote.push(*count);
                    for (at, datum) in kept.queue.iter().take(handed).enumerate() {
                        if let Some(into) = into.as_mut() {
                            into(at, *datum);
                        }
                        wrote.extend_from_slice(datum);
                    }
                    let answer = if kept.overflow {
                        DI_BUFFEROVERFLOW
                    } else {
                        DI_OK
                    };
                    if flags & DIGDD_PEEK == 0 {
                        kept.queue.drain(..handed);
                        kept.overflow = false;
                    }
                    answer
                }
            }
        };
        let call = "IDirectInputDeviceA::GetDeviceData";
        self.line(call, &[device, size, asked, flags], &wrote, answer);
        answer
    }

    /// A slot with no front: `DIERR_UNSUPPORTED`, one `input.absent` line
    /// naming the interface and the slot's offset.
    #[must_use]
    pub fn absent(&self, interface: &str, slot: u32) -> u32 {
        let i = oxide_trace::__shown!(slot);
        self.desk.screen().quiet(|| {
            log::debug!(c = interface, i:% = i; "input.absent");
        });
        DIERR_UNSUPPORTED
    }
}
