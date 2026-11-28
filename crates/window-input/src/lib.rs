// SPDX-License-Identifier: MIT
//! The window stand-in's input: the USER32 names a
//! program asks of its keyboard and its pointer, written once over the
//! `window` crate's desk. Windows' input stack is never rebuilt: a front answers what
//! the program reads back of a call, its return and what it wrote, and
//! nothing more.
//!
//! The portable part every target shares is [`Keys`]: the 256 keys down
//! and toggled (the pointer's 3 buttons at 1, 2 and 4), the pointer's
//! point, its clip, the shown count, the lock, the capture and the cursor's
//! handle. [`Input`] keeps it beside
//! a back and is itself a [`Screen`]: each event the back raised is applied
//! to the keys before the desk queues it. Events in, the keys out.
//!
//! The 13 fronts, in [`front::Front`]: `GetCursorPos`, `SetCursorPos`,
//! `ShowCursor`, `LoadCursorA`, `ClipCursor`, `GetAsyncKeyState`,
//! `GetKeyState`, `MapVirtualKeyA`, `GetFocus`, `GetKeyboardState`,
//! `SetCapture`, `ReleaseCapture` and `SetCursor`. `GetFocus` reads the
//! focus `window`'s desk keeps. The last 5 have the desk's front alone,
//! each `user32` front coming with its first measured run under Wine; the
//! last 4 are read from their callers' code, no run having reached them. Each
//! front's doc names its callers
//! by file: the shell, the game file, the launcher; a game's rows crate
//! names the files. The key map, [`map`], answers `MapVirtualKeyA`'s
//! character, `TranslateMessage`'s through [`Screen::character`], and a key
//! message's scan code through [`Screen::scan`]; the point goes on every
//! message through [`Screen::point`].
//! The remap rows, [`remap`], name each chord a browser keeps from a page
//! and the chord the page reads in its place.
//!
//! Names a game imports that no row serves yet have no front, as 3 names in
//! `window`: each comes with its first measured caller.
//!
//! DINPUT's keyboard is answered from the same keys, in [`devices::Devices`]
//! (the portable part, a file's 32-bit numbers) and [`com::Com`] (the tables
//! a program calls, `dinput.h`'s order; its numbers in [`dinput`]). The 11
//! fronts: `DirectInputCreateA`; the object's `CreateDevice` and `Release`;
//! the device's `SetProperty`, `Acquire`, `Unacquire`, `GetDeviceState`,
//! `GetDeviceData`, `SetDataFormat`, `SetCooperativeLevel` and `Release`.
//! The device's state is 256 bytes, each key's at its `DIK_` code
//! ([`map::dik`]), `0x80` while it is down; its buffer is the keys'
//! [`Changes`], each a key gone down or up, taken while it is acquired. Every
//! other slot answers `DIERR_UNSUPPORTED` with one `input.absent` line and is
//! never null: each comes with its first measured caller. They are read from
//! a caller's code and Wine's DINPUT, no run having reached them: the desk's
//! alone, with no `user32` back.
//!
//! DINPUT's walls, named: one keyboard is made, for `GUID_SysKeyboard` and
//! its 2 emulated names, and no other device, the mouse's included; a
//! keyboard's data format is taken by its header alone, its 256 bytes each
//! key's at its `DIK_` code as `c_dfDIKeyboard` lays them, its objects
//! unread; only `DIPROP_BUFFERSIZE` is set; the level is kept and not acted
//! on, so nothing here is lost or taken by another program and
//! `DIERR_INPUTLOST` is never answered; a buffered reader more than
//! [`CHANGES`] changes behind has lost the oldest, its next read
//! `DI_BUFFEROVERFLOW`.
//!
//! Each call writes one `imp.call` line, as the layer's without the
//! caller: `c` the row's name, `a` the call's numbers, `s` the name it was
//! given, `o` what it wrote, `v` its answer; a key state's `v` its 16 bits.
//!
//! The walls, named: the virtual cursor lives here, so under a lock the
//! host's pointer is the back's to hide and hold, and unlocked
//! `SetCursorPos` moves the kept point until the host's pointer moves
//! again; `GetKeyState` reads the keys as the last pump left them, not as
//! of the last message taken, and `GetKeyboardState` with it; a cursor is
//! a handle and nothing more, drawing being another crate's; the capture is
//! kept and answered, and nothing else: the desk sends the pointer's
//! messages as it did before, and sends no `WM_CAPTURECHANGED`.
//!
//! The crate names no game and nothing of any one target, so it builds for
//! `wasm32-unknown-unknown`; a game's facts live in its rows crate.
#![cfg_attr(not(test), no_std)]

#[cfg(any(test, feature = "desk"))]
extern crate alloc;

#[cfg(any(test, feature = "desk"))]
pub mod com;
#[cfg(any(test, feature = "desk"))]
pub mod devices;
pub mod dinput;
#[cfg(test)]
mod dinput_tests;
#[cfg(any(test, feature = "desk"))]
pub mod front;
pub mod map;
pub mod remap;
pub mod table;
#[cfg(test)]
mod test_log;
#[cfg(test)]
mod tests;
#[cfg(all(feature = "user32", target_arch = "x86", target_os = "windows"))]
pub mod user32;

use core::cell::{Ref, RefCell, RefMut};

use window::{Event, Rect, Screen};

/// `VK_SHIFT`: while it is down a letter types its capital.
const VK_SHIFT: usize = 0x10;

/// The keys and the pointer as the events left them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    /// Each virtual key down now, the pointer's buttons at 1, 2 and 4.
    pub down: [bool; 256],
    /// Each key's toggle: flipped at each press, held while up.
    pub toggled: [bool; 256],
    /// The pointer's point on the screen.
    pub point: (i32, i32),
    /// The rectangle the point is held in, right and bottom one past the
    /// last point; `None` for the whole screen.
    pub clip: Option<Rect>,
    /// `ShowCursor`'s display count: the pointer drawn while 0 or more.
    pub shown: i32,
    /// The pointer locked: the point kept here and moved by motion alone,
    /// the host's pointer the back's to hide and hold.
    pub locked: bool,
    /// The screen's width and height, which hold the point with no clip.
    pub screen: (i32, i32),
    /// The window the pointer is captured to, `SetCapture`'s; 0 none.
    pub capture: u32,
    /// The cursor's handle, `SetCursor`'s; 0 none, as before the first.
    pub cursor: u32,
}

impl Keys {
    /// No key down or toggled, the point at the origin, no clip, the
    /// count 0, unlocked, no capture and no cursor, on a screen `size`
    /// pixels.
    #[must_use]
    pub const fn new(size: (i32, i32)) -> Self {
        Self {
            down: [false; 256],
            toggled: [false; 256],
            point: (0, 0),
            clip: None,
            shown: 0,
            locked: false,
            screen: size,
            capture: 0,
            cursor: 0,
        }
    }

    /// `event` applied: a key or a button pressed or let go; every key let
    /// go when the host's window loses the user's attention, the toggles
    /// kept; the host's pointer followed while unlocked, its motion while
    /// locked, the point held in the clip either way.
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Key { key, down, .. } | Event::Button { key, down, .. } => {
                let at = usize::from(key);
                if down && !self.down[at] {
                    self.toggled[at] = !self.toggled[at];
                }
                self.down[at] = down;
            }
            Event::Active { active: false, .. } => self.down = [false; 256],
            Event::Pointer { x, y, .. } if !self.locked => self.point = self.held(x, y),
            Event::Motion { dx, dy } if self.locked => {
                let (x, y) = self.point;
                self.point = self.held(x.saturating_add(dx), y.saturating_add(dy));
            }
            _ => {}
        }
    }

    /// The point `x`, `y` held in the clip, or in the screen with none.
    #[must_use]
    pub fn held(&self, x: i32, y: i32) -> (i32, i32) {
        let (width, height) = self.screen;
        let bound = self.clip.unwrap_or(Rect::sized(0, 0, width, height));
        (
            x.clamp(bound.left, (bound.right - 1).max(bound.left)),
            y.clamp(bound.top, (bound.bottom - 1).max(bound.top)),
        )
    }
}

/// How many changes [`Changes`] keeps, a power of 2 so a change's number
/// finds its place across the count's wrap.
pub const CHANGES: usize = 256;

const _: () = assert!(CHANGES.is_power_of_two() && CHANGES <= 1 << 16);

/// One key or button gone down or up, as a pump took it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// The virtual key, a button at 1, 2 or 4.
    pub key: u8,
    /// Down, or up.
    pub down: bool,
    /// The back's time as the pump began, in milliseconds.
    pub time: u32,
}

/// The keys' last [`CHANGES`] changes, each numbered in the order it came: a
/// key gone down that was up, or up that was down, a held key's repeat not
/// counted, and on a blur each key down gone up. A buffered reader keeps the
/// number of the next it takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changes {
    kept: [Change; CHANGES],
    count: u32,
}

impl Changes {
    /// None yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            kept: [Change {
                key: 0,
                down: false,
                time: 0,
            }; CHANGES],
            count: 0,
        }
    }

    /// The number the next change takes: how many have come, wrapping.
    #[must_use]
    pub const fn count(&self) -> u32 {
        self.count
    }

    /// The change numbered `number` while it is kept; `None` once
    /// [`CHANGES`] later ones have come, or before it has.
    #[must_use]
    pub fn get(&self, number: u32) -> Option<Change> {
        let behind = self.count.wrapping_sub(number);
        let kept = usize::try_from(behind).is_ok_and(|behind| (1..=CHANGES).contains(&behind));
        kept.then(|| self.kept[number as usize % CHANGES])
    }

    fn push(&mut self, change: Change) {
        self.kept[self.count as usize % CHANGES] = change;
        self.count = self.count.wrapping_add(1);
    }

    /// The changes `event` makes to `keys` before they take it, at `time`.
    fn note(&mut self, keys: &Keys, event: Event, time: u32) {
        match event {
            Event::Key { key, down, .. } | Event::Button { key, down, .. }
                if keys.down[usize::from(key)] != down =>
            {
                self.push(Change { key, down, time });
            }
            Event::Active { active: false, .. } => {
                for key in (0..=u8::MAX).filter(|key| keys.down[usize::from(*key)]) {
                    self.push(Change {
                        key,
                        down: false,
                        time,
                    });
                }
            }
            _ => {}
        }
    }
}

impl Default for Changes {
    fn default() -> Self {
        Self::new()
    }
}

/// A back with the keys kept beside it: itself a [`Screen`], its pump the
/// back's with each event applied to the keys before the desk takes it, and
/// each change to them numbered in [`Changes`].
/// A program's desk is made over it: `Desk::new(Input::new(back))`.
pub struct Input<S> {
    back: S,
    keys: RefCell<Keys>,
    changes: RefCell<Changes>,
}

impl<S: Screen> Input<S> {
    /// `back` with the keys fresh, on its screen's size.
    pub fn new(back: S) -> Self {
        let keys = Keys::new(back.size());
        Self {
            back,
            keys: RefCell::new(keys),
            changes: RefCell::new(Changes::new()),
        }
    }

    /// The keys' changes, to read: a buffered reader's source.
    pub fn changes(&self) -> Ref<'_, Changes> {
        self.changes.borrow()
    }

    /// The back, its script's to feed.
    pub const fn back(&self) -> &S {
        &self.back
    }

    /// The keys, to read: a back's script reads the lock and the shown
    /// count here.
    pub fn keys(&self) -> Ref<'_, Keys> {
        self.keys.borrow()
    }

    /// The keys, to change; never held across a line.
    pub fn keys_mut(&self) -> RefMut<'_, Keys> {
        self.keys.borrow_mut()
    }
}

impl<S: Screen> Screen for Input<S> {
    fn size(&self) -> (i32, i32) {
        self.back.size()
    }

    fn place(&self, window: u32, rect: Rect, shown: bool) {
        self.back.place(window, rect, shown);
    }

    fn gone(&self, window: u32) {
        self.back.gone(window);
    }

    fn pump(&self, into: &mut dyn FnMut(Event)) {
        let time = self.back.now();
        self.back.pump(&mut |event| {
            let mut keys = self.keys.borrow_mut();
            self.changes.borrow_mut().note(&keys, event, time);
            keys.apply(event);
            drop(keys);
            into(event);
        });
    }

    fn now(&self) -> u32 {
        self.back.now()
    }

    fn quiet(&self, line: impl FnOnce()) {
        self.back.quiet(line);
    }

    /// The key map's character for `key`, Shift as the keys stand.
    fn character(&self, key: u32) -> u32 {
        let shift = self.keys.borrow().down[VK_SHIFT];
        u8::try_from(key).map_or(0, |key| map::character(key, shift))
    }

    /// The key map's scan code for `key`.
    fn scan(&self, key: u32) -> u32 {
        u8::try_from(key).map_or(0, map::scan)
    }

    /// The pointer's point as the events and the fronts left it.
    fn point(&self) -> (i32, i32) {
        self.keys.borrow().point
    }
}
