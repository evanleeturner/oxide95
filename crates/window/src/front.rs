// SPDX-License-Identifier: MIT
//! The 30 fronts: one file's window and message calls over its program's
//! [`Desk`], each answering in the file's numbers with one `imp.call`
//! line. A procedure is the program's code: a front that calls one is
//! handed the caller, which runs it by its address.

use alloc::vec;

use crate::desk::{Class, Desk, Window};
use crate::table::Row;
use crate::{Bytes, Message, Numbers, Rect, Screen, bits};

/// The messages a front queues or answers, Windows' numbers.
const WM_PAINT: u32 = 0xf;
const WM_CLOSE: u32 = 0x10;
const WM_QUIT: u32 = 0x12;
const WM_NCHITTEST: u32 = 0x84;
const WM_NCACTIVATE: u32 = 0x86;
/// The messages `CreateWindowExA` sends a window it makes and shows.
const WM_CREATE: u32 = 0x1;
const WM_MOVE: u32 = 0x3;
const WM_SIZE: u32 = 0x5;
const WM_ACTIVATE: u32 = 0x6;
const WM_SETFOCUS: u32 = 0x7;
const WM_ERASEBKGND: u32 = 0x14;
const WM_SHOWWINDOW: u32 = 0x18;
const WM_ACTIVATEAPP: u32 = 0x1c;
const WM_WINDOWPOSCHANGING: u32 = 0x46;
const WM_WINDOWPOSCHANGED: u32 = 0x47;
/// The message a window is sent after a display mode changes, `w` the
/// mode's bits, `l` its size.
const WM_DISPLAYCHANGE: u32 = 0x7e;
const WM_GETICON: u32 = 0x7f;
const WM_NCCREATE: u32 = 0x81;
const WM_NCCALCSIZE: u32 = 0x83;
const WM_NCPAINT: u32 = 0x85;
const WM_IME_SETCONTEXT: u32 = 0x281;
const WM_QUERYNEWPALETTE: u32 = 0x30f;
/// The messages a window is sent around a style it is given, `w` the
/// style's index.
const WM_STYLECHANGING: u32 = 0x7c;
const WM_STYLECHANGED: u32 = 0x7d;
/// `WM_GETICON`'s `ICON_BIG` and `ICON_SMALL`.
const ICON_BIG: u32 = 1;
const ICON_SMALL: u32 = 0;
/// `WM_IME_SETCONTEXT`'s `l`, `ISC_SHOWUIALL`: every part of the input
/// method's window shown.
const ISC_SHOWUIALL: u32 = 0xc000_000f;
/// The answer to `WM_CREATE` that refuses the window, -1.
const CREATE_REFUSED: u32 = u32::MAX;
/// The key messages `TranslateMessage` reads, and the characters it posts.
const WM_KEYDOWN: u32 = 0x100;
const WM_KEYUP: u32 = 0x101;
const WM_CHAR: u32 = 0x102;
const WM_SYSKEYDOWN: u32 = 0x104;
const WM_SYSKEYUP: u32 = 0x105;
const WM_SYSCHAR: u32 = 0x106;
/// `HTCLIENT`: every point is the client area's, the stand-in drawing no
/// frame.
const HTCLIENT: u32 = 1;
/// `PeekMessageA`'s `PM_REMOVE`.
const PM_REMOVE: u32 = 1;
/// `ShowWindow`'s `SW_HIDE`; every other command shows.
const SW_HIDE: i32 = 0;
/// `ShowWindow`'s commands that leave the focus where it is:
/// `SW_SHOWNOACTIVATE`, `SW_MINIMIZE`, `SW_SHOWMINNOACTIVE`, `SW_SHOWNA` and
/// `SW_FORCEMINIMIZE`.
const SW_LEAVING_FOCUS: [i32; 5] = [4, 6, 7, 8, 11];
/// `CW_USEDEFAULT`: the host's choice of place or size.
const CW_USEDEFAULT: i32 = i32::MIN;
/// The `GetWindowLongA` indexes the window keeps.
const GWL_WNDPROC: i32 = -4;
const GWL_STYLE: i32 = -16;
const GWL_EXSTYLE: i32 = -20;
const GWL_USERDATA: i32 = -21;
/// `SetWindowPos`' flags the desk reads.
const SWP_NOSIZE: u32 = 0x1;
const SWP_NOMOVE: u32 = 0x2;
const SWP_SHOWWINDOW: u32 = 0x40;
const SWP_HIDEWINDOW: u32 = 0x80;
/// The style bits a front reads or sets.
const WS_POPUP: u32 = 0x8000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
const WS_CAPTION: u32 = 0x00c0_0000;
const WS_BORDER: u32 = 0x0080_0000;
const WS_DLGFRAME: u32 = 0x0040_0000;
const WS_THICKFRAME: u32 = 0x0004_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
/// The extended style bits [`Front::take_screen`] takes: the window's two
/// edges.
const WS_EX_WINDOWEDGE: u32 = 0x100;
const WS_EX_CLIENTEDGE: u32 = 0x200;
/// The metrics `AdjustWindowRect` grows a rectangle by.
const SM_CYCAPTION: i32 = 4;
const SM_CXBORDER: i32 = 5;
const SM_CXDLGFRAME: i32 = 7;
const SM_CYMENU: i32 = 15;
const SM_CXFRAME: i32 = 32;

/// A style's value from its old, as [`Front::take_screen`] keeps it.
type Styled = fn(u32) -> u32;

/// The window a peek answers `WM_PAINT` for once no message waits, if `first` to
/// `last` (both 0 any) hold its number: `window` (0 any) if shown and its paint
/// not ended, the newest first, no page read naming an order.
fn paint_waiting(state: &crate::desk::State, window: u32, first: u32, last: u32) -> Option<u32> {
    if !(first == 0 && last == 0 || (first..=last).contains(&WM_PAINT)) {
        return None;
    }
    state
        .windows
        .iter()
        .rev()
        .find(|row| {
            row.shown
                && !state.painted.contains(&row.handle)
                && (window == 0 || row.handle == window)
        })
        .map(|row| row.handle)
}

/// The window the focus passes to when its holder hides or goes: the newest
/// shown window that is no child, but `leaving`; 0 for none.
fn next_focus(state: &crate::desk::State, leaving: u32) -> u32 {
    state
        .windows
        .iter()
        .rev()
        .find(|row| row.handle != leaving && row.shown && row.style & WS_CHILD == 0)
        .map_or(0, |row| row.handle)
}

/// The top-level window `window` sits in: itself for one that is no child,
/// else its parent's, up the chain; 0 for 0, for a window not here, and for
/// a child whose parent is not here.
fn top_level(state: &crate::desk::State, window: u32) -> u32 {
    let mut at = window;
    for _ in 0..=state.windows.len() {
        match state.window(at) {
            Some(row) if row.style & WS_CHILD != 0 => at = row.parent,
            Some(_) => return at,
            None => return 0,
        }
    }
    0
}

/// Two numbers in one, as a message's `l` carries a size or a point: `low`
/// in the low 16 bits, `high` in the high 16.
const fn words(low: i32, high: i32) -> u32 {
    (bits(high) << 16) | (bits(low) & 0xffff)
}

/// What `CreateWindowExA` is given.
#[derive(Clone, Copy, Debug)]
pub struct Create<'a> {
    pub ex_style: u32,
    pub class: &'a [u8],
    pub title: &'a [u8],
    pub style: u32,
    /// Left, top, width and height, each maybe `CW_USEDEFAULT`.
    pub place: [i32; 4],
    pub parent: u32,
    pub menu: u32,
    pub param: u32,
}

/// One file's window calls: its row, and its program's desk.
pub struct Front<'d, S> {
    file: &'static Row,
    desk: &'d Desk<S>,
}

impl<'d, S: Screen> Front<'d, S> {
    pub const fn new(file: &'static Row, desk: &'d Desk<S>) -> Self {
        Self { file, desk }
    }

    /// Writes the call's one line: `a`, `s` and `o` only when the call
    /// has them, as the layer's lines show them.
    fn line(&self, call: &str, arguments: &[u32], given: &[u8], wrote: &[u32], answer: u32) {
        let (a, s, o) = (Numbers(arguments), Bytes(given), Numbers(wrote));
        let v = oxide_trace::__shown!(answer);
        self.desk.screen().quiet(|| {
            match (arguments.is_empty(), given.is_empty(), wrote.is_empty()) {
                (true, true, true) => log::debug!(c = call, v:% = v, by = "window"; "imp.call"),
                (false, true, true) => log::debug!(c = call, a:% = a, v:% = v,
                    by = "window"; "imp.call"),
                (false, false, true) => {
                    log::debug!(c = call, a:% = a, s:% = s, v:% = v, by = "window"; "imp.call");
                }
                (false, true, false) => {
                    log::debug!(c = call, a:% = a, o:% = o, v:% = v, by = "window"; "imp.call");
                }
                _ => log::debug!(c = call, a:% = a, s:% = s, o:% = o, v:% = v,
                    by = "window"; "imp.call"),
            }
        });
    }

    /// The answer `GetSystemMetrics` gives `index`.
    fn metric(&self, index: i32) -> i32 {
        let (width, height) = self.desk.screen().size();
        match index {
            0 => width,
            1 => height,
            _ => self
                .file
                .metrics
                .iter()
                .find(|(at, _)| *at == index)
                .map_or(0, |(_, answer)| *answer),
        }
    }

    /// `RegisterClassA`: the class `name`, its atom; 0 for a name taken.
    /// Callers: the launcher.
    #[must_use]
    pub fn register_class(
        &self,
        style: u32,
        procedure: u32,
        extra: u32,
        icon: u32,
        name: &[u8],
    ) -> u32 {
        let mut state = self.desk.state();
        let atom = if state.class(name).is_some() {
            0
        } else {
            let atom = state.atom();
            state.classes.push(Class {
                atom,
                name: name.to_vec(),
                style,
                procedure,
                extra,
                icon,
            });
            atom
        };
        drop(state);
        self.line(
            self.file.calls.register_class,
            &[style, procedure, extra, icon],
            name,
            &[],
            atom,
        );
        atom
    }

    /// `CreateWindowExA`: a window of a registered class, its handle; 0
    /// for a class not registered. A top-level window takes
    /// `WS_CLIPSIBLINGS`, and one neither popup nor child `WS_CAPTION`, as
    /// Windows gives them. Its procedure is run by `call` with the
    /// messages a window is sent as it is made, as [`Self::made`] says; a
    /// window refused or destroyed on the way is undone, the answer 0.
    /// Callers: the shell, the game file, the launcher.
    #[must_use]
    pub fn create_window(
        &self,
        create: &Create<'_>,
        mut call: impl FnMut(u32, &Message) -> u32,
    ) -> u32 {
        let (width, height) = self.desk.screen().size();
        let [mut left, mut top, mut wide, mut high] = create.place;
        if left == CW_USEDEFAULT {
            (left, top) = (0, 0);
        }
        if wide == CW_USEDEFAULT {
            (wide, high) = (width, height);
        }
        let mut style = create.style;
        if create.parent == 0 {
            style |= WS_CLIPSIBLINGS;
            if style & (WS_POPUP | WS_CHILD) == 0 {
                style |= WS_CAPTION;
            }
        }
        let rect = Rect::sized(left, top, wide, high);
        let mut state = self.desk.state();
        let made = state
            .class(create.class)
            .map(|class| (class.procedure, class.extra));
        let handle = made.map_or(0, |(procedure, extra)| {
            let handle = state.handle();
            state.windows.push(Window {
                handle,
                class: create.class.to_vec(),
                procedure,
                rect,
                style: style & !WS_VISIBLE,
                ex_style: create.ex_style,
                user: 0,
                longs: vec![0; usize::try_from(extra / 4).unwrap_or(0)],
                title: create.title.to_vec(),
                parent: create.parent,
                shown: false,
            });
            handle
        });
        drop(state);
        let handle = if handle == 0 {
            0
        } else {
            self.made(handle, style, &mut call)
        };
        let arguments = [
            create.ex_style,
            create.style,
            bits(create.place[0]),
            bits(create.place[1]),
            bits(create.place[2]),
            bits(create.place[3]),
            create.parent,
            create.menu,
            create.param,
        ];
        self.line(
            self.file.calls.create_window,
            &arguments,
            create.class,
            &[],
            handle,
        );
        handle
    }

    /// Sends the window `handle`, made hidden for `style`, the messages a
    /// window is sent as it is made, each by `call`, in the order Wine's
    /// USER32 was measured sending them to a shown top-level popup:
    /// `WM_NCCREATE`, `WM_NCCALCSIZE`, `WM_CREATE`, then `WM_SIZE` and
    /// `WM_MOVE` with its client size and origin; then, for a `style`
    /// holding `WS_VISIBLE`, it is shown as [`Self::shown`] says. Its
    /// handle; 0 with the window undone when the procedure answers 0 to
    /// `WM_NCCREATE` or -1 to `WM_CREATE`, or destroys it on the way.
    fn made(&self, handle: u32, style: u32, call: &mut impl FnMut(u32, &Message) -> u32) -> u32 {
        let created = self
            .send(handle, WM_NCCREATE, 0, 0, &mut *call)
            .filter(|&answer| answer != 0)
            .and_then(|_| self.send(handle, WM_NCCALCSIZE, 0, 0, &mut *call))
            .and_then(|_| self.send(handle, WM_CREATE, 0, 0, &mut *call))
            .is_some_and(|answer| answer != CREATE_REFUSED);
        if !created {
            let _ = self.destroy(handle);
            return 0;
        }
        let Some((size, at)) = self.client_words(handle) else {
            return 0;
        };
        if !self.sends(handle, &[(WM_SIZE, 0, size), (WM_MOVE, 0, at)], call) {
            return 0;
        }
        if style & WS_VISIBLE == 0 {
            handle
        } else {
            self.shown(handle, call)
        }
    }

    /// Shows the window `handle` as `CreateWindowExA` does for a style
    /// holding `WS_VISIBLE`, each message sent by `call` in Wine's measured
    /// order: `WM_SHOWWINDOW` (1) and `WM_WINDOWPOSCHANGING`, the window
    /// placed on the back between them and the next; for a top-level window
    /// `WM_GETICON` for the big icon and the small, then the focus taken:
    /// `WM_QUERYNEWPALETTE`, `WM_ACTIVATEAPP` (1) when no window held the
    /// focus, `WM_NCACTIVATE` (1), `WM_ACTIVATE` (1, the window that held
    /// it), `WM_IME_SETCONTEXT` (1, `ISC_SHOWUIALL`), `WM_SETFOCUS` (the
    /// window that held it); then `WM_NCPAINT` (1), `WM_ERASEBKGND` and
    /// `WM_WINDOWPOSCHANGED`. Its handle; 0 once the procedure destroys it
    /// on the way.
    fn shown(&self, handle: u32, call: &mut impl FnMut(u32, &Message) -> u32) -> u32 {
        let kept = {
            let mut state = self.desk.state();
            let held = state.focus;
            state.window_mut(handle).map(|row| {
                row.shown = true;
                row.style |= WS_VISIBLE;
                (row.style & WS_CHILD == 0, held)
            })
        };
        let Some((top, held)) = kept else {
            return 0;
        };
        if !self.sends(
            handle,
            &[(WM_SHOWWINDOW, 1, 0), (WM_WINDOWPOSCHANGING, 0, 0)],
            call,
        ) {
            return 0;
        }
        let Some(rect) = self.desk.state().window(handle).map(|row| row.rect) else {
            return 0;
        };
        self.desk.screen().place(handle, rect, true);
        if top {
            let mut taking = vec![
                (WM_GETICON, ICON_BIG, 0),
                (WM_GETICON, ICON_SMALL, 0),
                (WM_QUERYNEWPALETTE, 0, 0),
            ];
            if held == 0 {
                taking.push((WM_ACTIVATEAPP, 1, 0));
            }
            taking.extend([
                (WM_NCACTIVATE, 1, 0),
                (WM_ACTIVATE, 1, held),
                (WM_IME_SETCONTEXT, 1, ISC_SHOWUIALL),
            ]);
            if !self.sends(handle, &taking, call) {
                return 0;
            }
            self.desk.state().focus = handle;
            if !self.sends(handle, &[(WM_SETFOCUS, held, 0)], call) {
                return 0;
            }
        }
        let painted = [
            (WM_NCPAINT, 1, 0),
            (WM_ERASEBKGND, 0, 0),
            (WM_WINDOWPOSCHANGED, 0, 0),
        ];
        if self.sends(handle, &painted, call) {
            handle
        } else {
            0
        }
    }

    /// The window's client size and origin as `WM_SIZE` and `WM_MOVE`
    /// carry them, each its width or x in the low word, its height or y in
    /// the high; `None` for a window not here.
    fn client_words(&self, window: u32) -> Option<(u32, u32)> {
        let kept = self
            .desk
            .state()
            .window(window)
            .map(|row| (row.rect, row.style));
        kept.map(|(rect, style)| {
            let (frame, caption) = self.frame(style);
            let width = (rect.right - rect.left - 2 * frame).max(0);
            let height = (rect.bottom - rect.top - 2 * frame - caption).max(0);
            (
                words(width, height),
                words(rect.left + frame, rect.top + frame + caption),
            )
        })
    }

    /// Sends `window` each of `messages`, `(message, w, l)`, by `call`, in
    /// order: false once the window is gone, the rest unsent.
    fn sends(
        &self,
        window: u32,
        messages: &[(u32, u32, u32)],
        call: &mut impl FnMut(u32, &Message) -> u32,
    ) -> bool {
        messages
            .iter()
            .all(|&(message, w, l)| self.send(window, message, w, l, &mut *call).is_some())
    }

    /// Runs `window`'s procedure by `call` with one message stamped with the
    /// back's time, its answer; `None` for a window not here. No line:
    /// `SendMessageA`'s is its front's.
    fn send(
        &self,
        window: u32,
        message: u32,
        w: u32,
        l: u32,
        call: impl FnOnce(u32, &Message) -> u32,
    ) -> Option<u32> {
        let sent = Message {
            window,
            message,
            w,
            l,
            time: self.desk.screen().now(),
            ..Message::default()
        };
        self.procedure(window)
            .map(|procedure| call(procedure, &sent))
    }

    /// `DestroyWindow`: 1, the window gone; 0 for one not here. Callers:
    /// the launcher.
    #[must_use]
    pub fn destroy_window(&self, window: u32) -> u32 {
        let answer = self.destroy(window);
        self.line(self.file.calls.destroy_window, &[window], &[], &[], answer);
        answer
    }

    fn destroy(&self, window: u32) -> u32 {
        let mut state = self.desk.state();
        let before = state.windows.len();
        state.windows.retain(|kept| kept.handle != window);
        state.painted.remove(&window);
        let gone = state.windows.len() < before;
        if gone && state.focus == window {
            state.focus = next_focus(&state, window);
        }
        drop(state);
        if gone {
            self.desk.screen().gone(window);
        }
        u32::from(gone)
    }

    /// `FindWindowA`: the newest window of the class and title asked, each
    /// `None` for any, as a new window goes on top of its type; 0 for none.
    /// Callers: the launcher.
    #[must_use]
    pub fn find_window(&self, class: Option<&[u8]>, title: Option<&[u8]>) -> u32 {
        let state = self.desk.state();
        let found = state
            .windows
            .iter()
            .rev()
            .find(|window| {
                class.is_none_or(|class| window.class.eq_ignore_ascii_case(class))
                    && title.is_none_or(|title| window.title == title)
            })
            .map_or(0, |window| window.handle);
        drop(state);
        self.line(
            self.file.calls.find_window,
            &[],
            class.unwrap_or_default(),
            &[],
            found,
        );
        found
    }

    /// `LoadIconA`: a fresh handle; an icon is drawn elsewhere, never
    /// here. Callers: the launcher.
    #[must_use]
    pub fn load_icon(&self, instance: u32, name: u32) -> u32 {
        let handle = self.desk.state().handle();
        self.line(
            self.file.calls.load_icon,
            &[instance, name],
            &[],
            &[],
            handle,
        );
        handle
    }

    /// `ShowWindow`: 1 when the window was shown before, else 0; hidden
    /// for `SW_HIDE`, else shown. A window with no parent takes the focus
    /// as it is shown, but for the commands in [`SW_LEAVING_FOCUS`]; one
    /// hidden while holding it passes it on. Callers: the shell, the game
    /// file, the launcher.
    #[must_use]
    pub fn show_window(&self, window: u32, command: i32) -> u32 {
        let answer = u32::from(self.show(window, command).is_some_and(|before| before));
        self.line(
            self.file.calls.show_window,
            &[window, bits(command)],
            &[],
            &[],
            answer,
        );
        answer
    }

    /// `ShowWindowAsync`: 1, the command started, as [`Self::show_window`]
    /// does it; 0 for a window not here. The desk has one thread, so the
    /// command is done before the answer, not posted to the window's.
    /// Callers: the game file.
    #[must_use]
    pub fn show_window_async(&self, window: u32, command: i32) -> u32 {
        let answer = u32::from(self.show(window, command).is_some());
        self.line(
            self.file.calls.show_window_async,
            &[window, bits(command)],
            &[],
            &[],
            answer,
        );
        answer
    }

    /// Shows or hides `window` as `command` says, the focus moved and the
    /// back told; whether it was shown before, `None` for a window not
    /// here.
    fn show(&self, window: u32, command: i32) -> Option<bool> {
        let shown = command != SW_HIDE;
        let mut state = self.desk.state();
        let before = state.window_mut(window).map(|row| {
            let before = row.shown;
            row.shown = shown;
            if shown {
                row.style |= WS_VISIBLE;
            } else {
                row.style &= !WS_VISIBLE;
            }
            (before, row.rect)
        });
        if shown && before.is_some_and(|(before, _)| !before) {
            state.painted.remove(&window);
        }
        let child = state
            .window(window)
            .is_none_or(|row| row.style & WS_CHILD != 0);
        if !child && shown && !SW_LEAVING_FOCUS.contains(&command) {
            state.focus = window;
        } else if !shown && state.focus == window {
            state.focus = next_focus(&state, window);
        }
        drop(state);
        if let Some((_, rect)) = before {
            self.desk.screen().place(window, rect, shown);
        }
        before.map(|(before, _)| before)
    }

    /// `SetWindowTextA`: 1, the window's title now `text`, as
    /// [`Self::find_window`] reads it; 0 for a window not here. No
    /// `WM_SETTEXT` is sent: the title is set as `DefWindowProcA` would set
    /// it, a procedure's own answer to the message never asked. Callers:
    /// the game file.
    #[must_use]
    pub fn set_window_text(&self, window: u32, text: &[u8]) -> u32 {
        let answer = {
            let mut state = self.desk.state();
            state.window_mut(window).map_or(0, |row| {
                row.title = text.to_vec();
                1
            })
        };
        self.line(
            self.file.calls.set_window_text,
            &[window],
            text,
            &[],
            answer,
        );
        answer
    }

    /// `SetWindowPos`: 1, the window moved and sized unless the flags say
    /// not, shown or hidden when they say; 0 for a window not here. The
    /// window it goes after is logged, z-order not kept. Callers: the
    /// shell, the game file.
    #[must_use]
    pub fn set_window_pos(&self, window: u32, after: u32, place: Rect, flags: u32) -> u32 {
        let mut state = self.desk.state();
        let before = state.window(window).is_some_and(|row| row.shown);
        let placed = state.window_mut(window).map(|row| {
            if flags & SWP_NOMOVE == 0 {
                let (wide, high) = (
                    row.rect.right - row.rect.left,
                    row.rect.bottom - row.rect.top,
                );
                row.rect = Rect::sized(place.left, place.top, wide, high);
            }
            if flags & SWP_NOSIZE == 0 {
                row.rect.right = row.rect.left + (place.right - place.left);
                row.rect.bottom = row.rect.top + (place.bottom - place.top);
            }
            if flags & SWP_SHOWWINDOW != 0 {
                row.shown = true;
                row.style |= WS_VISIBLE;
            } else if flags & SWP_HIDEWINDOW != 0 {
                row.shown = false;
                row.style &= !WS_VISIBLE;
            }
            (row.rect, row.shown)
        });
        if !before && placed.is_some_and(|(_, shown)| shown) {
            state.painted.remove(&window);
        }
        drop(state);
        if let Some((rect, shown)) = placed {
            self.desk.screen().place(window, rect, shown);
        }
        let answer = u32::from(placed.is_some());
        let arguments = [
            window,
            after,
            bits(place.left),
            bits(place.top),
            bits(place.right - place.left),
            bits(place.bottom - place.top),
            flags,
        ];
        self.line(self.file.calls.set_window_pos, &arguments, &[], &[], answer);
        answer
    }

    /// The frame's width and the caption's height that `style` names, by
    /// this row's metrics.
    fn frame(&self, style: u32) -> (i32, i32) {
        let frame = if style & WS_THICKFRAME != 0 {
            self.metric(SM_CXFRAME)
        } else if style & WS_DLGFRAME != 0 {
            self.metric(SM_CXDLGFRAME)
        } else if style & WS_BORDER != 0 {
            self.metric(SM_CXBORDER)
        } else {
            0
        };
        let caption = if style & WS_CAPTION == WS_CAPTION {
            self.metric(SM_CYCAPTION)
        } else {
            0
        };
        (frame, caption)
    }

    /// `AdjustWindowRect`: the window rectangle around the client area
    /// `rect`, grown by the frame, the caption and the menu the style
    /// names, by this row's metrics. Callers: the shell, the game file,
    /// the launcher.
    #[must_use]
    pub fn adjust_window_rect(&self, rect: Rect, style: u32, menu: bool) -> Rect {
        let (frame, caption) = self.frame(style);
        let bar = if menu { self.metric(SM_CYMENU) } else { 0 };
        let grown = Rect {
            left: rect.left - frame,
            top: rect.top - frame - caption - bar,
            right: rect.right + frame,
            bottom: rect.bottom + frame,
        };
        let arguments = [
            bits(rect.left),
            bits(rect.top),
            bits(rect.right),
            bits(rect.bottom),
            style,
            u32::from(menu),
        ];
        let wrote = [
            bits(grown.left),
            bits(grown.top),
            bits(grown.right),
            bits(grown.bottom),
        ];
        self.line(
            self.file.calls.adjust_window_rect,
            &arguments,
            &[],
            &wrote,
            1,
        );
        grown
    }

    /// `GetWindowRect`: the window's rectangle; `None` for a window not
    /// here. Callers: the shell, the game file.
    #[must_use]
    pub fn get_window_rect(&self, window: u32) -> Option<Rect> {
        let rect = self.desk.state().window(window).map(|row| row.rect);
        let wrote = rect.map_or([0; 4], |rect| {
            [
                bits(rect.left),
                bits(rect.top),
                bits(rect.right),
                bits(rect.bottom),
            ]
        });
        let shown = if rect.is_some() { &wrote[..] } else { &[] };
        self.line(
            self.file.calls.get_window_rect,
            &[window],
            &[],
            shown,
            u32::from(rect.is_some()),
        );
        rect
    }

    /// `SetRect`: 1, `rect` written with the 4 edges as given, none put in
    /// order; 0, nothing written, for a null `rect`. No window is read.
    /// Callers: the game file.
    #[must_use]
    pub fn set_rect(&self, rect: Option<&mut Rect>, edges: Rect) -> u32 {
        let given = [
            bits(edges.left),
            bits(edges.top),
            bits(edges.right),
            bits(edges.bottom),
        ];
        let answer = rect.map_or(0, |rect| {
            *rect = edges;
            1
        });
        let wrote = if answer == 1 { &given[..] } else { &[] };
        self.line(self.file.calls.set_rect, &given, &[], wrote, answer);
        answer
    }

    /// `GetUpdateRect`: the whole client area, `(0, 0)` to its width and
    /// height past the frame and caption its style names, while the window
    /// is shown and its paint waits, the answer 1; `None` once its paint has
    /// ended, while it is hidden, or for a window not here, the answer 0.
    /// The desk keeps no region smaller than the client area, so the whole
    /// is the answer, as a window just shown has it. What a 0 answer leaves
    /// in the caller's rectangle is the caller's: the published description
    /// names no value for it. `erase` is on the line and changes nothing, the
    /// desk sending `WM_ERASEBKGND` only as a window is made. Callers: the
    /// game file.
    #[must_use]
    pub fn get_update_rect(&self, window: u32, erase: u32) -> Option<Rect> {
        let kept = {
            let state = self.desk.state();
            state
                .window(window)
                .filter(|row| row.shown && !state.painted.contains(&row.handle))
                .map(|row| (row.rect, row.style))
        };
        let rect = kept.map(|(rect, style)| {
            let (frame, caption) = self.frame(style);
            let width = rect.right - rect.left - 2 * frame;
            let height = rect.bottom - rect.top - 2 * frame - caption;
            Rect::sized(0, 0, width.max(0), height.max(0))
        });
        let wrote = rect.map_or([0; 4], |rect| {
            [
                bits(rect.left),
                bits(rect.top),
                bits(rect.right),
                bits(rect.bottom),
            ]
        });
        let shown = if rect.is_some() { &wrote[..] } else { &[] };
        self.line(
            self.file.calls.get_update_rect,
            &[window, erase],
            &[],
            shown,
            u32::from(rect.is_some()),
        );
        rect
    }

    /// `UpdateWindow`: a shown window whose paint waits is sent `WM_PAINT`
    /// at once by `call`, its answer unread; the paint ends only as the
    /// procedure ends it, as `DefWindowProcA` does, so one it leaves waits
    /// and is sent again. A window painted, or hidden, is sent nothing. 1
    /// for a window here, 0 for one not; its line comes after the
    /// procedure's. Callers: the game file.
    #[must_use]
    pub fn update_window(&self, window: u32, call: impl FnOnce(u32, &Message) -> u32) -> u32 {
        let (here, waiting) = {
            let state = self.desk.state();
            (
                state.window(window).is_some(),
                paint_waiting(&state, window, 0, 0) == Some(window),
            )
        };
        if waiting {
            let _ = self.send(window, WM_PAINT, 0, 0, call);
        }
        let answer = u32::from(here);
        self.line(self.file.calls.update_window, &[window], &[], &[], answer);
        answer
    }

    /// Gives `window` the whole screen, as an exclusive full-screen
    /// `DirectDraw` level does to the window it is handed. Not a front: no
    /// line of its own, the level's call writing its own. Each message is
    /// sent by `call`, in the order one run's procedure was measured being
    /// sent them inside that level's call under Wine: for the style, then
    /// the extended style, `WM_STYLECHANGING` and `WM_STYLECHANGED` (`w` the
    /// index, `l` 0) around the value kept; the window placed at the
    /// screen's whole and shown, as [`Front::place_whole`] sends it; then a
    /// lone `WM_WINDOWPOSCHANGING`, a z-order call that moves and sizes
    /// nothing, with no `WM_WINDOWPOSCHANGED` after it. The values kept are
    /// a reading, the run keeping no structure: a popup with a system menu,
    /// its caption and thick frame taken, and its two edges taken from the
    /// extended style. No `WM_SIZE` was measured, the window already the
    /// screen's size, and no z-order is kept, the desk keeping none. 1; 0
    /// for a window not here or gone on the way, the rest unsent. Callers:
    /// `draw-surfaces`' level.
    #[must_use]
    pub fn take_screen(&self, window: u32, mut call: impl FnMut(u32, &Message) -> u32) -> u32 {
        let styles: [(i32, Styled); 2] = [
            (GWL_STYLE, |style| {
                (style | WS_POPUP | WS_SYSMENU) & !(WS_CAPTION | WS_THICKFRAME)
            }),
            (GWL_EXSTYLE, |style| {
                style & !(WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE)
            }),
        ];
        for (index, styled) in styles {
            let w = bits(index);
            if self
                .send(window, WM_STYLECHANGING, w, 0, &mut call)
                .is_none()
            {
                return 0;
            }
            let kept = self
                .desk
                .state()
                .window_mut(window)
                .and_then(|row| Self::long(row, index))
                .map(|long| {
                    *long = styled(*long);
                    *long
                });
            if kept.is_none()
                || self
                    .send(window, WM_STYLECHANGED, w, 0, &mut call)
                    .is_none()
            {
                return 0;
            }
        }
        let (width, height) = self.desk.screen().size();
        if !self.place_whole(window, Rect::sized(0, 0, width, height), &mut call) {
            return 0;
        }
        u32::from(
            self.send(window, WM_WINDOWPOSCHANGING, 0, 0, &mut call)
                .is_some(),
        )
    }

    /// Follows a display mode's change on `window`, as `DirectDraw`'s
    /// `SetDisplayMode` does to the window an exclusive level was handed.
    /// Not a front: no line of its own, the mode's call writing its own.
    /// Each message is sent by `call`, in the order one probe's procedure
    /// was measured being sent them inside that call under Wine: the window
    /// placed at 0,0 at the mode's size and shown, as
    /// [`Front::place_whole`] sends it, a new client size answered by
    /// `WM_SIZE` from inside the `WM_WINDOWPOSCHANGED`'s `DefWindowProcA`
    /// ([`Front::def_window_proc_by`]); then `WM_DISPLAYCHANGE`, `w` the
    /// bits, `l` the size, width low. No `WM_MOVE` is sent, none measured.
    /// The desk's screen keeps its size: `GetSystemMetrics` answers as
    /// before. 1; 0 for a window not here or gone on the way, the rest
    /// unsent. Callers: the game file's mode.
    #[must_use]
    pub fn follow_mode(
        &self,
        window: u32,
        width: i32,
        height: i32,
        bits: u32,
        mut call: impl FnMut(u32, &Message) -> u32,
    ) -> u32 {
        if !self.place_whole(window, Rect::sized(0, 0, width, height), &mut call) {
            return 0;
        }
        let size = words(width, height);
        u32::from(
            self.send(window, WM_DISPLAYCHANGE, bits, size, &mut call)
                .is_some(),
        )
    }

    /// Places `window` at `rect`, shown, as a `SetWindowPos` sends it:
    /// `WM_WINDOWPOSCHANGING`, the place kept, `WM_NCCALCSIZE` (1) and
    /// `WM_WINDOWPOSCHANGED`, each by `call`, `l` 0, the desk keeping no
    /// structure. A window whose client size the place changed is in
    /// [`State::resized`](crate::desk::State) while its
    /// `WM_WINDOWPOSCHANGED` is sent. False for a window not here or gone
    /// on the way, the rest unsent.
    fn place_whole(
        &self,
        window: u32,
        rect: Rect,
        call: &mut impl FnMut(u32, &Message) -> u32,
    ) -> bool {
        if self
            .send(window, WM_WINDOWPOSCHANGING, 0, 0, &mut *call)
            .is_none()
        {
            return false;
        }
        let size_before = self.client_words(window).map(|(size, _)| size);
        let before = {
            let mut state = self.desk.state();
            let before = state.window_mut(window).map(|row| {
                row.rect = rect;
                row.style |= WS_VISIBLE;
                core::mem::replace(&mut row.shown, true)
            });
            if before == Some(false) {
                state.painted.remove(&window);
            }
            before
        };
        if before.is_none() {
            return false;
        }
        self.desk.screen().place(window, rect, true);
        if self.send(window, WM_NCCALCSIZE, 1, 0, &mut *call).is_none() {
            return false;
        }
        let size_after = self.client_words(window).map(|(size, _)| size);
        if size_after != size_before {
            self.desk.state().resized.insert(window);
        }
        let changed = self.send(window, WM_WINDOWPOSCHANGED, 0, 0, &mut *call);
        self.desk.state().resized.remove(&window);
        changed.is_some()
    }

    /// The long `index` names: the procedure, the style, the extended
    /// style, the user's word, or a long of the class's extra bytes.
    fn long(row: &mut Window, index: i32) -> Option<&mut u32> {
        match index {
            GWL_WNDPROC => Some(&mut row.procedure),
            GWL_STYLE => Some(&mut row.style),
            GWL_EXSTYLE => Some(&mut row.ex_style),
            GWL_USERDATA => Some(&mut row.user),
            _ if index >= 0 && index % 4 == 0 => usize::try_from(index / 4)
                .ok()
                .and_then(|at| row.longs.get_mut(at)),
            _ => None,
        }
    }

    /// `GetWindowLongA`: the long `index` names; 0 for a window not here
    /// or an index it does not keep. Callers: the shell, the game file.
    #[must_use]
    pub fn get_window_long(&self, window: u32, index: i32) -> u32 {
        let mut state = self.desk.state();
        let answer = state
            .window_mut(window)
            .and_then(|row| Self::long(row, index).map(|long| *long))
            .unwrap_or(0);
        drop(state);
        self.line(
            self.file.calls.get_window_long,
            &[window, bits(index)],
            &[],
            &[],
            answer,
        );
        answer
    }

    /// `SetWindowLongA`: keeps `value` as the long `index` names, its
    /// value before the answer; 0 for a window not here or an index it
    /// does not keep. A style changed this way shows and hides nothing.
    /// Callers: the shell, the game file.
    #[must_use]
    pub fn set_window_long(&self, window: u32, index: i32, value: u32) -> u32 {
        let mut state = self.desk.state();
        let answer = state
            .window_mut(window)
            .and_then(|row| Self::long(row, index).map(|long| core::mem::replace(long, value)))
            .unwrap_or(0);
        drop(state);
        self.line(
            self.file.calls.set_window_long,
            &[window, bits(index), value],
            &[],
            &[],
            answer,
        );
        answer
    }

    /// The window's client origin on the screen: its rectangle's corner,
    /// past the frame and caption its style names. With none, the corner.
    fn origin(&self, window: u32) -> Option<(i32, i32)> {
        let kept = self
            .desk
            .state()
            .window(window)
            .map(|row| (row.rect, row.style));
        kept.map(|(rect, style)| {
            let (frame, caption) = self.frame(style);
            (rect.left + frame, rect.top + frame + caption)
        })
    }

    /// `ClientToScreen`: the client point `x`, `y` on the screen; `None`
    /// for a window not here. Callers: the shell, the game file.
    #[must_use]
    pub fn client_to_screen(&self, window: u32, x: i32, y: i32) -> Option<(i32, i32)> {
        let point = self.origin(window).map(|(left, top)| (x + left, y + top));
        self.point_line(self.file.calls.client_to_screen, window, (x, y), point);
        point
    }

    /// `ScreenToClient`: the screen point `x`, `y` in the window's client
    /// area; `None` for a window not here. Callers: the shell, the game
    /// file.
    #[must_use]
    pub fn screen_to_client(&self, window: u32, x: i32, y: i32) -> Option<(i32, i32)> {
        let point = self.origin(window).map(|(left, top)| (x - left, y - top));
        self.point_line(self.file.calls.screen_to_client, window, (x, y), point);
        point
    }

    fn point_line(&self, call: &str, window: u32, given: (i32, i32), point: Option<(i32, i32)>) {
        let wrote = point.map_or([0; 2], |(x, y)| [bits(x), bits(y)]);
        let shown = if point.is_some() { &wrote[..] } else { &[] };
        let arguments = [window, bits(given.0), bits(given.1)];
        self.line(call, &arguments, &[], shown, u32::from(point.is_some()));
    }

    /// `SetFocus`: the window holding the focus before, 0 none; the focus
    /// kept unchanged for a window not here. Callers: the shell.
    #[must_use]
    pub fn set_focus(&self, window: u32) -> u32 {
        let mut state = self.desk.state();
        let before = state.focus;
        if window == 0 || state.window(window).is_some() {
            state.focus = window;
        }
        drop(state);
        self.line(self.file.calls.set_focus, &[window], &[], &[], before);
        before
    }

    /// `GetForegroundWindow`: the top-level window that holds the focus or
    /// whose child holds it; 0 while no window holds it. Callers: the game
    /// file.
    #[must_use]
    pub fn get_foreground_window(&self) -> u32 {
        let state = self.desk.state();
        let answer = top_level(&state, state.focus);
        drop(state);
        self.line(self.file.calls.get_foreground_window, &[], &[], &[], answer);
        answer
    }

    /// `SetForegroundWindow`: 1, the focus moved to `window`'s top-level
    /// window unless that window or one of its children holds it already;
    /// 0 for a window not here and for a child whose parent is not, the
    /// focus kept. Callers: the game file.
    #[must_use]
    pub fn set_foreground_window(&self, window: u32) -> u32 {
        let mut state = self.desk.state();
        let top = top_level(&state, window);
        if top != 0 && top_level(&state, state.focus) != top {
            state.focus = top;
        }
        drop(state);
        let answer = u32::from(top != 0);
        self.line(
            self.file.calls.set_foreground_window,
            &[window],
            &[],
            &[],
            answer,
        );
        answer
    }

    /// `GetSystemMetrics`: indexes 0 and 1 the screen's width and height
    /// from the back; any other the row's answer, 0 for one it does not
    /// name. Callers: the shell, the game file, the launcher.
    #[must_use]
    pub fn get_system_metrics(&self, index: i32) -> i32 {
        let answer = self.metric(index);
        self.line(
            self.file.calls.get_system_metrics,
            &[bits(index)],
            &[],
            &[],
            bits(answer),
        );
        answer
    }

    /// `DefWindowProcA`: `WM_NCHITTEST` answers `HTCLIENT`;
    /// `WM_NCCREATE` 1, the window let be made; `WM_NCACTIVATE` 1;
    /// `WM_ERASEBKGND` 1, as Wine's answered a class with a brush, the desk
    /// keeping none to judge by and erasing nothing; `WM_CLOSE` destroys
    /// the window and answers 0; `WM_PAINT` ends its waiting paint and
    /// answers 0; any other message 0. It sends nothing: a window its
    /// placing resized is answered as [`Front::def_window_proc_by`] answers
    /// it, its `WM_SIZE` run by no procedure. Callers: the shell, the
    /// launcher.
    #[must_use]
    pub fn def_window_proc(&self, window: u32, message: u32, w: u32, l: u32) -> u32 {
        self.def_window_proc_by(window, message, w, l, |_, _| 0)
    }

    /// `DefWindowProcA`, what it sends sent by `call`: `def_window_proc`'s
    /// answers, and for `WM_WINDOWPOSCHANGED` a window its placing gave a
    /// new client size ([`Front::place_whole`]) sent `WM_SIZE`, `w` 0, `l`
    /// the client's size, as Wine's was measured sending it there; once,
    /// the window then taken out. No lock is held while `call` runs, the
    /// procedure free to call the desk again. The line comes after what it
    /// sent. Callers: the game file.
    #[must_use]
    pub fn def_window_proc_by(
        &self,
        window: u32,
        message: u32,
        w: u32,
        l: u32,
        call: impl FnOnce(u32, &Message) -> u32,
    ) -> u32 {
        if message == WM_WINDOWPOSCHANGED {
            let resized = self.desk.state().resized.remove(&window);
            let size = self.client_words(window).map(|(size, _)| size);
            if let (true, Some(size)) = (resized, size) {
                let _ = self.send(window, WM_SIZE, 0, size, call);
            }
        }
        let answer = match message {
            WM_NCHITTEST => HTCLIENT,
            WM_NCCREATE | WM_NCACTIVATE | WM_ERASEBKGND => 1,
            WM_CLOSE => {
                self.destroy(window);
                0
            }
            WM_PAINT => {
                let _ = self.desk.mark_painted(window);
                0
            }
            _ => 0,
        };
        self.line(
            self.file.calls.def_window_proc,
            &[window, message, w, l],
            &[],
            &[],
            answer,
        );
        answer
    }

    /// `PeekMessageA`: the back pumped, then the first queued message for
    /// `window` (0 any) numbered `first` to `last` (both 0 any), taken
    /// off the queue when `remove` holds `PM_REMOVE`; with none queued, a
    /// waiting paint, which `remove` leaves waiting; `None` when neither
    /// waits. Callers: the shell, the game file.
    #[must_use]
    pub fn peek_message(&self, window: u32, first: u32, last: u32, remove: u32) -> Option<Message> {
        let found = self.take(window, first, last, remove);
        let wrote = found.map(|message| message.fields()).unwrap_or_default();
        let shown = if found.is_some() { &wrote[..] } else { &[] };
        let answer = u32::from(found.is_some());
        self.line(
            self.file.calls.peek_message,
            &[window, first, last, remove],
            &[],
            shown,
            answer,
        );
        found
    }

    /// The back pumped, then the message a peek of `window`, `first` to
    /// `last` and `remove` answers, its time kept as the last message's.
    fn take(&self, window: u32, first: u32, last: u32, remove: u32) -> Option<Message> {
        self.desk.pump();
        let mut state = self.desk.state();
        let at = state.queue.iter().position(|queued| {
            (window == 0 || queued.window == window)
                && ((first == 0 && last == 0) || (first..=last).contains(&queued.message))
        });
        let found = at.and_then(|at| {
            if remove & PM_REMOVE == 0 {
                state.queue.get(at).copied()
            } else {
                state.queue.remove(at)
            }
        });
        let found = found.or_else(|| {
            paint_waiting(&state, window, first, last).map(|handle| Message {
                window: handle,
                message: WM_PAINT,
                time: self.desk.screen().now(),
                ..Message::default()
            })
        });
        if let Some(message) = found {
            state.time = message.time;
        }
        found
    }

    /// `GetMessageA`: the message a `PeekMessageA` with `PM_REMOVE` takes,
    /// a waiting paint left waiting, and its answer: 0 for `WM_QUIT`, 1 for
    /// any other. A page cannot wait, so with none waiting the answer is
    /// -1, Windows' error, and nothing is written: a caller that peeks
    /// first, as the game file's loops do, never meets the wall. Callers:
    /// the game file.
    #[must_use]
    pub fn get_message(&self, window: u32, first: u32, last: u32) -> (u32, Option<Message>) {
        let found = self.take(window, first, last, PM_REMOVE);
        let answer = found.map_or(u32::MAX, |message| u32::from(message.message != WM_QUIT));
        let wrote = found.map(|message| message.fields()).unwrap_or_default();
        let shown = if found.is_some() { &wrote[..] } else { &[] };
        self.line(
            self.file.calls.get_message,
            &[window, first, last],
            &[],
            shown,
            answer,
        );
        (answer, found)
    }

    /// `WaitMessage`: the back pumped, then 1 at once; a page cannot wait,
    /// and the program's loop peeks again. Callers: the shell, the game
    /// file.
    #[must_use]
    pub fn wait_message(&self) -> u32 {
        self.desk.pump();
        self.line(self.file.calls.wait_message, &[], &[], &[], 1);
        1
    }

    /// `TranslateMessage`: a key down's character, the back's
    /// [`Screen::character`], posted as `WM_CHAR` (`WM_SYSCHAR` from a
    /// `WM_SYSKEYDOWN`) to be taken next, as Windows reads its posted
    /// messages before its input; none for a key typing none. 1 for any of
    /// the 4 key messages, else 0, as Windows answers. Callers: the shell,
    /// the game file.
    #[must_use]
    pub fn translate_message(&self, message: &Message) -> u32 {
        let typed = match message.message {
            WM_KEYDOWN => Some(WM_CHAR),
            WM_SYSKEYDOWN => Some(WM_SYSCHAR),
            _ => None,
        };
        let character = typed.map_or(0, |_| self.desk.screen().character(message.w));
        if let (Some(posted), true) = (typed, character != 0) {
            self.desk.state().queue.push_front(Message {
                message: posted,
                w: character,
                ..*message
            });
        }
        let answer = u32::from(matches!(
            message.message,
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP
        ));
        self.line(
            self.file.calls.translate_message,
            &message.fields(),
            &[],
            &[],
            answer,
        );
        answer
    }

    /// The procedure of `window`, read before any call: the call may
    /// change the tables.
    fn procedure(&self, window: u32) -> Option<u32> {
        self.desk.state().window(window).map(|row| row.procedure)
    }

    /// `DispatchMessageA`: the window's procedure called with `message`
    /// by `call`, its answer; 0 for a window not here. Callers: the
    /// shell, the game file.
    pub fn dispatch_message(
        &self,
        message: &Message,
        call: impl FnOnce(u32, &Message) -> u32,
    ) -> u32 {
        let answer = self
            .procedure(message.window)
            .map_or(0, |procedure| call(procedure, message));
        self.line(
            self.file.calls.dispatch_message,
            &message.fields(),
            &[],
            &[],
            answer,
        );
        answer
    }

    /// `SendMessageA`: the window's procedure called at once by `call`,
    /// its answer; 0 for a window not here. Callers: the shell, the game
    /// file.
    pub fn send_message(
        &self,
        window: u32,
        message: u32,
        w: u32,
        l: u32,
        call: impl FnOnce(u32, &Message) -> u32,
    ) -> u32 {
        let answer = self.send(window, message, w, l, call).unwrap_or(0);
        self.line(
            self.file.calls.send_message,
            &[window, message, w, l],
            &[],
            &[],
            answer,
        );
        answer
    }

    /// Queues one message, stamped with the back's time and its pointer's
    /// point.
    fn queue(&self, window: u32, message: u32, w: u32, l: u32) {
        let time = self.desk.screen().now();
        let (x, y) = self.desk.screen().point();
        self.desk.state().queue.push_back(Message {
            window,
            message,
            w,
            l,
            time,
            x,
            y,
        });
    }

    /// `PostMessageA`: the message queued, 1; 0 for a window not here,
    /// window 0 the program's own queue. Callers: the shell.
    #[must_use]
    pub fn post_message(&self, window: u32, message: u32, w: u32, l: u32) -> u32 {
        let here = window == 0 || self.desk.state().window(window).is_some();
        if here {
            self.queue(window, message, w, l);
        }
        let answer = u32::from(here);
        self.line(
            self.file.calls.post_message,
            &[window, message, w, l],
            &[],
            &[],
            answer,
        );
        answer
    }

    /// `PostQuitMessage`: `WM_QUIT` queued with the code, for the loop to
    /// take. Callers: the shell, the game file.
    pub fn post_quit_message(&self, code: u32) {
        self.queue(0, WM_QUIT, code, 0);
        self.line(self.file.calls.post_quit_message, &[code], &[], &[], 0);
    }

    /// `GetMessageTime`: the time of the last message `PeekMessageA`
    /// took, 0 before any. Callers: the game file.
    #[must_use]
    pub fn get_message_time(&self) -> u32 {
        let answer = self.desk.state().time;
        self.line(self.file.calls.get_message_time, &[], &[], &[], answer);
        answer
    }
}
