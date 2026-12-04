// SPDX-License-Identifier: MIT
//! The portable part every target shares: the class table, the window
//! table and the message queue, kept for one program and read by each of
//! its files' fronts. A back raises events; the desk queues them as the
//! program's messages, a key as its key message, the pointer as its mouse
//! messages.

use alloc::collections::{BTreeSet, VecDeque};
use alloc::vec::Vec;
use core::cell::{RefCell, RefMut};

use crate::{Event, Message, Rect, Screen, bits};

/// `WM_CLOSE`, `WM_ACTIVATEAPP`, `WM_COMMAND`, the 4 key messages and the 7
/// mouse messages, the messages an [`Event`] queues.
const WM_CLOSE: u32 = 0x10;
const WM_ACTIVATEAPP: u32 = 0x1c;
const WM_KEYDOWN: u32 = 0x100;
const WM_KEYUP: u32 = 0x101;
const WM_SYSKEYDOWN: u32 = 0x104;
const WM_SYSKEYUP: u32 = 0x105;
const WM_COMMAND: u32 = 0x111;
const WM_MOUSEMOVE: u32 = 0x200;
const WM_LBUTTONDOWN: u32 = 0x201;
const WM_LBUTTONUP: u32 = 0x202;
const WM_RBUTTONDOWN: u32 = 0x204;
const WM_RBUTTONUP: u32 = 0x205;
const WM_MBUTTONDOWN: u32 = 0x207;
const WM_MBUTTONUP: u32 = 0x208;
/// `WM_MOUSELAST`, the last of the mouse messages a window is sent.
const WM_MOUSELAST: u32 = 0x209;
/// `VK_MENU`, Alt: while it is down a key's message is its `WM_SYS` form.
const VK_MENU: u8 = 0x12;
/// `VK_SHIFT` and `VK_CONTROL`, the 2 keys a mouse message's `w` carries,
/// as `MK_SHIFT` and `MK_CONTROL`.
const VK_SHIFT: u8 = 0x10;
const VK_CONTROL: u8 = 0x11;
const MK_SHIFT: u32 = 4;
const MK_CONTROL: u32 = 8;
/// The first window handle: never 0, which every call reads as none.
const FIRST_HANDLE: u32 = 0x0001_0020;
/// The first class atom, where Windows numbers a program's own classes.
const FIRST_ATOM: u32 = 0xc000;

/// One registered class: what a window made of it starts with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Class {
    pub atom: u32,
    pub name: Vec<u8>,
    pub style: u32,
    /// The procedure's address, as the program gave it.
    pub procedure: u32,
    /// The bytes each window keeps for `GetWindowLongA` past its own.
    pub extra: u32,
    pub icon: u32,
}

/// One window: its handle, its class, its procedure, its rectangle, its
/// longs, its title, shown or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub handle: u32,
    pub class: Vec<u8>,
    pub procedure: u32,
    pub rect: Rect,
    pub style: u32,
    pub ex_style: u32,
    /// `GWL_USERDATA`.
    pub user: u32,
    /// The class's extra bytes, as 4-byte longs from offset 0.
    pub longs: Vec<u32>,
    pub title: Vec<u8>,
    pub parent: u32,
    pub shown: bool,
}

/// The tables and the queue.
#[derive(Debug, Default)]
pub struct State {
    pub classes: Vec<Class>,
    pub windows: Vec<Window>,
    pub queue: VecDeque<Message>,
    /// The handle the next window or icon takes.
    pub next: u32,
    /// The window holding the focus, 0 none.
    pub focus: u32,
    /// The time of the last message `PeekMessageA` took.
    pub time: u32,
    /// The keys down as the queued key messages left them, oldest first:
    /// all let go when the host's window loses the user's attention.
    pub held: Vec<u8>,
    /// The pointer's buttons down as the queued button messages left them,
    /// as `MK_` bits (1 left, 2 right, 0x10 middle): all let go with the keys.
    pub buttons: u32,
    /// The pointer's point on the screen as the last [`Event::Pointer`] left
    /// it, the origin before any: where a button message says it was pressed.
    pub pointer: (i32, i32),
    /// The windows whose paint has ended since they were last shown: a shown
    /// window not here has `WM_PAINT` waiting, as a real window keeps it until
    /// it is marked.
    pub painted: BTreeSet<u32>,
    /// The windows a placing has given a new client size, from just before
    /// their `WM_WINDOWPOSCHANGED` is sent until it returns: the
    /// `DefWindowProcA` that answers it sends them `WM_SIZE`.
    pub resized: BTreeSet<u32>,
}

impl State {
    /// The window `handle`, `None` for one not here.
    #[must_use]
    pub fn window(&self, handle: u32) -> Option<&Window> {
        self.windows.iter().find(|window| window.handle == handle)
    }

    /// The window `handle`, to change.
    pub fn window_mut(&mut self, handle: u32) -> Option<&mut Window> {
        self.windows
            .iter_mut()
            .find(|window| window.handle == handle)
    }

    /// The class named `name`, its case ignored as Windows ignores it.
    #[must_use]
    pub fn class(&self, name: &[u8]) -> Option<&Class> {
        self.classes
            .iter()
            .find(|class| class.name.eq_ignore_ascii_case(name))
    }

    /// A fresh handle, never 0 and never one given before.
    pub fn handle(&mut self) -> u32 {
        if self.next == 0 {
            self.next = FIRST_HANDLE;
        }
        let handle = self.next;
        self.next += 2;
        handle
    }

    /// The atom the next class takes.
    #[must_use]
    pub fn atom(&self) -> u32 {
        FIRST_ATOM + u32::try_from(self.classes.len()).unwrap_or(u32::MAX - FIRST_ATOM)
    }

    /// The message and its `l` for `key` going down or up, the held keys
    /// changed after: `l` the repeat 1, bit 29 Alt down (or the key Alt),
    /// bit 30 the key down before (every up), bit 31 an up.
    fn key(&mut self, key: u8, down: bool) -> (u32, u32) {
        let before = self.held.contains(&key);
        let alt = key == VK_MENU || self.held.contains(&VK_MENU);
        let message = match (alt, down) {
            (false, true) => WM_KEYDOWN,
            (false, false) => WM_KEYUP,
            (true, true) => WM_SYSKEYDOWN,
            (true, false) => WM_SYSKEYUP,
        };
        if !down {
            self.held.retain(|held| *held != key);
        } else if !before {
            self.held.push(key);
        }
        let l =
            1 | u32::from(alt) << 29 | u32::from(before || !down) << 30 | u32::from(!down) << 31;
        (message, l)
    }

    /// The message for the pointer's button `key` (1 left, 2 right, 4
    /// middle) going down or up, the buttons changed after; `None`, and
    /// nothing changed, for any other button, which has no message here.
    fn button(&mut self, key: u8, down: bool) -> Option<u32> {
        let (bit, pressed, let_go) = match key {
            1 => (1, WM_LBUTTONDOWN, WM_LBUTTONUP),
            2 => (2, WM_RBUTTONDOWN, WM_RBUTTONUP),
            4 => (0x10, WM_MBUTTONDOWN, WM_MBUTTONUP),
            _ => return None,
        };
        if down {
            self.buttons |= bit;
            Some(pressed)
        } else {
            self.buttons &= !bit;
            Some(let_go)
        }
    }

    /// A mouse message's two words as the buttons and keys stand now: `w`
    /// the buttons down with Shift and Ctrl, as `MK_` bits; `l` the
    /// pointer's point from `window`'s corner, x the low word and y the
    /// high, each its low 16 bits, so a point left of or above the corner
    /// reads negative. A window not here has its corner at the origin.
    fn mouse_words(&self, window: u32) -> (u32, u32) {
        let mut w = self.buttons;
        if self.held.contains(&VK_SHIFT) {
            w |= MK_SHIFT;
        }
        if self.held.contains(&VK_CONTROL) {
            w |= MK_CONTROL;
        }
        let (left, top) = self
            .window(window)
            .map_or((0, 0), |window| (window.rect.left, window.rect.top));
        let (x, y) = self.pointer;
        let l = (bits(x.wrapping_sub(left)) & 0xffff) | (bits(y.wrapping_sub(top)) << 16);
        (w, l)
    }

    /// Takes out the newest mouse message queued for `window` when it is a
    /// move, as Windows combines moves: a program that never takes them
    /// holds one after each button message, and never a move from before
    /// a press after it.
    fn combine_move(&mut self, window: u32) {
        let newest = self.queue.iter().rposition(|queued| {
            queued.window == window && (WM_MOUSEMOVE..=WM_MOUSELAST).contains(&queued.message)
        });
        let Some(at) = newest else {
            return;
        };
        if self
            .queue
            .get(at)
            .is_some_and(|queued| queued.message == WM_MOUSEMOVE)
        {
            self.queue.remove(at);
        }
    }
}

/// One program's windows: the tables and the queue, and the back that
/// shows them.
pub struct Desk<S> {
    screen: S,
    state: RefCell<State>,
}

impl<S: Screen> Desk<S> {
    pub fn new(screen: S) -> Self {
        Self {
            screen,
            state: RefCell::new(State::default()),
        }
    }

    pub const fn screen(&self) -> &S {
        &self.screen
    }

    /// The tables, to read or change; never held across a procedure's
    /// call, which may call a front again.
    pub fn state(&self) -> RefMut<'_, State> {
        self.state.borrow_mut()
    }

    /// Marks `window` as painted, its waiting `WM_PAINT` ended until it is next
    /// shown; `false` for no such window. A window left unmarked answers a
    /// paint on every peek.
    #[must_use]
    pub fn mark_painted(&self, window: u32) -> bool {
        let mut state = self.state();
        let here = state.window(window).is_some();
        if here {
            state.painted.insert(window);
        }
        here
    }

    /// Queues each event the back raised since the last pump as the
    /// program's message, stamped with the back's time and its pointer's
    /// point. Every event is applied before any is queued, so a batch's
    /// messages all carry its last point. The pointer queues `WM_MOUSEMOVE`
    /// to its window, the newest mouse message there replaced when it is a
    /// move; a left, right or middle button its down or up message, `w`
    /// the buttons after it and `l` the last point before it. Any other
    /// button, a double click's own message and the pointer's motion queue
    /// nothing: a locked pointer is polled. Losing the user's attention
    /// lets the keys and the buttons go.
    pub fn pump(&self) {
        let mut events = Vec::new();
        self.screen.pump(&mut |event| events.push(event));
        let time = self.screen.now();
        let (x, y) = self.screen.point();
        let mut state = self.state();
        for event in events {
            let (window, message, w, l) = match event {
                Event::Close { window } => (window, WM_CLOSE, 0, 0),
                Event::Active { window, active } => {
                    if !active {
                        state.held.clear();
                        state.buttons = 0;
                    }
                    (window, WM_ACTIVATEAPP, u32::from(active), 0)
                }
                Event::Key { window, key, down } => {
                    let (message, l) = state.key(key, down);
                    let scan = self.screen.scan(u32::from(key));
                    (window, message, u32::from(key), l | scan << 16)
                }
                Event::Command { window, id } => (window, WM_COMMAND, u32::from(id), 0),
                Event::Button { window, key, down } => {
                    let Some(message) = state.button(key, down) else {
                        continue;
                    };
                    let (w, l) = state.mouse_words(window);
                    (window, message, w, l)
                }
                Event::Pointer { window, x, y } => {
                    state.pointer = (x, y);
                    state.combine_move(window);
                    let (w, l) = state.mouse_words(window);
                    (window, WM_MOUSEMOVE, w, l)
                }
                Event::Motion { .. } => continue,
            };
            state.queue.push_back(Message {
                window,
                message,
                w,
                l,
                time,
                x,
                y,
            });
        }
    }
}
