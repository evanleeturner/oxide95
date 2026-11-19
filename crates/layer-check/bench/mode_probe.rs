// SPDX-License-Identifier: MIT
//! What Wine sends a window while `DirectDraw` takes the screen and changes its mode, asked
//! by a 32-bit program with no crate of ours, its calls declared by hand. Built by
//! `wine.sh link`; no Cargo target. Run it on a screen bigger than the mode, as
//! `LAYER_CHECK_SCREEN=1024x768x24`, so the mode's change is a change.
//!
//! It opens a shown popup at the screen's whole, makes the object by `DirectDrawCreate`, then
//! asks `SetCooperativeLevel` (`DDSCL_FULLSCREEN | DDSCL_EXCLUSIVE | DDSCL_ALLOWMODEX`),
//! `SetDisplayMode` (640 by 480 at 16 bits) and a flipping primary with one back buffer by
//! `CreateSurface`, then hands out whatever was posted. Each call prints a `call` line before
//! it and an `answer` line after it; each message the window's procedure is sent prints a
//! `msg` line as it arrives: its depth (1 sent by the call, 2 sent inside the procedure's own
//! `DefWindowProcA`), number, `w` and `l`, and for `WM_WINDOWPOSCHANGING` and
//! `WM_WINDOWPOSCHANGED` the record's insert-after, place, size and flags as handed in. The
//! procedure hands every message to `DefWindowProcA`.
use std::ffi::c_void;
use std::process::ExitCode;
use std::sync::atomic::{AtomicU32, Ordering};

type Handle = *mut c_void;
type Procedure = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;
/// An interface: its first word the address of its table of slots.
type Object = *mut *const usize;
type Create = unsafe extern "system" fn(*const c_void, *mut Object, *mut c_void) -> u32;
type SetLevel = unsafe extern "system" fn(Object, Handle, u32) -> u32;
type SetMode = unsafe extern "system" fn(Object, u32, u32, u32) -> u32;
type MakeSurface = unsafe extern "system" fn(Object, *mut u32, *mut Object, *mut c_void) -> u32;

const WS_POPUP_VISIBLE: u32 = 0x9000_0000;
const PM_REMOVE: u32 = 1;
const WM_WINDOWPOSCHANGING: u32 = 0x46;
const WM_WINDOWPOSCHANGED: u32 = 0x47;
/// `DDSCL_FULLSCREEN | DDSCL_EXCLUSIVE | DDSCL_ALLOWMODEX`.
const LEVEL: u32 = 0x51;
const MODE: (u32, u32, u32) = (640, 480, 16);
/// The screen the window starts at, the private screen's whole.
const SCREEN: (i32, i32) = (1024, 768);
/// `IDirectDraw`'s slots, by index into its table.
const SLOT_CREATE_SURFACE: usize = 6;
const SLOT_SET_COOPERATIVE_LEVEL: usize = 20;
const SLOT_SET_DISPLAY_MODE: usize = 21;
/// A `DDSURFACEDESC`'s 27 words: its size, flags, back count and caps at these words.
const DESC_WORDS: usize = 27;
const DESC_SIZE: u32 = 108;
const DESC_FLAGS: usize = 1;
const DESC_BACKS: usize = 5;
const DESC_CAPS: usize = 26;
/// `DDSD_CAPS | DDSD_BACKBUFFERCOUNT`; `DDSCAPS_PRIMARYSURFACE | DDSCAPS_FLIP | DDSCAPS_COMPLEX`.
const PRIMARY_FLAGS: u32 = 0x21;
const PRIMARY_CAPS: u32 = 0x218;

/// Windows' `WNDCLASSA`.
#[repr(C)]
struct Class {
    style: u32,
    procedure: Procedure,
    class_extra: i32,
    window_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu_name: *const u8,
    name: *const u8,
}

/// Windows' `WINDOWPOS`.
#[repr(C)]
struct WindowPos {
    window: Handle,
    after: Handle,
    x: i32,
    y: i32,
    cx: i32,
    cy: i32,
    flags: u32,
}

/// Windows' `MSG`.
#[repr(C)]
struct Message {
    window: Handle,
    message: u32,
    w: usize,
    l: isize,
    time: u32,
    x: i32,
    y: i32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const u8) -> Handle;
    fn LoadLibraryA(name: *const u8) -> Handle;
    fn GetProcAddress(module: Handle, name: *const u8) -> *const c_void;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassA(class: *const Class) -> u16;
    fn CreateWindowExA(
        extended: u32,
        class: *const u8,
        title: *const u8,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        extra: Handle,
    ) -> Handle;
    fn DefWindowProcA(window: Handle, message: u32, w: usize, l: isize) -> isize;
    fn PeekMessageA(
        message: *mut Message,
        window: Handle,
        lowest: u32,
        highest: u32,
        remove: u32,
    ) -> i32;
    fn DispatchMessageA(message: *const Message) -> isize;
}

/// How many of the procedure's runs are open: 1 inside a message a call sent.
static DEPTH: AtomicU32 = AtomicU32::new(0);

/// Prints the message as it arrives, then hands it to `DefWindowProcA`.
unsafe extern "system" fn procedure(window: Handle, message: u32, w: usize, l: isize) -> isize {
    let depth = DEPTH.fetch_add(1, Ordering::Relaxed) + 1;
    let mut line = format!("msg d={depth} m={message:x} w={w:x} l={l:x}");
    if (message == WM_WINDOWPOSCHANGING || message == WM_WINDOWPOSCHANGED) && l != 0 {
        // SAFETY: these two messages' `l` is the `WINDOWPOS` Windows hands in.
        let pos = unsafe { &*(l as *const WindowPos) };
        line += &format!(
            " after={:?} x={} y={} cx={} cy={} flags={:x}",
            pos.after, pos.x, pos.y, pos.cx, pos.cy, pos.flags
        );
    }
    println!("{line}");
    // SAFETY: the window's own four words, passed on.
    let answer = unsafe { DefWindowProcA(window, message, w, l) };
    DEPTH.fetch_sub(1, Ordering::Relaxed);
    answer
}

/// The address in slot `index` of `object`'s table.
///
/// # Safety
/// `object` is a live interface whose table holds the slot.
unsafe fn slot(object: Object, index: usize) -> usize {
    // SAFETY: by this function's contract.
    unsafe { *(*object).add(index) }
}

fn main() -> ExitCode {
    let name = c"mode_probe".as_ptr().cast::<u8>();
    let null = std::ptr::null_mut();
    // SAFETY: each call's arguments outlive it; each slot is `IDirectDraw`'s, as `ddraw.h`
    // lays its table, called on the object it came from.
    unsafe {
        let instance = GetModuleHandleA(std::ptr::null());
        let class = Class {
            style: 0,
            procedure,
            class_extra: 0,
            window_extra: 0,
            instance,
            icon: null,
            cursor: null,
            background: null,
            menu_name: std::ptr::null(),
            name,
        };
        let atom = RegisterClassA(&raw const class);
        println!("answer RegisterClassA v={atom:x}");
        println!("call CreateWindowExA");
        let window = CreateWindowExA(
            0,
            name,
            name,
            WS_POPUP_VISIBLE,
            0,
            0,
            SCREEN.0,
            SCREEN.1,
            null,
            null,
            instance,
            null,
        );
        println!("answer CreateWindowExA v={window:?}");
        let module = LoadLibraryA(c"ddraw.dll".as_ptr().cast());
        let create = GetProcAddress(module, c"DirectDrawCreate".as_ptr().cast());
        if window.is_null() || create.is_null() {
            println!("refused window={window:?} create={create:?}");
            return ExitCode::FAILURE;
        }
        let create = core::mem::transmute::<*const c_void, Create>(create);
        let mut object: Object = std::ptr::null_mut();
        println!("call DirectDrawCreate");
        let answer = create(std::ptr::null(), &raw mut object, null);
        println!("answer DirectDrawCreate v={answer:x}");
        if answer != 0 || object.is_null() {
            return ExitCode::FAILURE;
        }
        let level = core::mem::transmute::<usize, SetLevel>(slot(object, SLOT_SET_COOPERATIVE_LEVEL));
        println!("call SetCooperativeLevel f={LEVEL:x}");
        let answer = level(object, window, LEVEL);
        println!("answer SetCooperativeLevel v={answer:x}");
        let mode = core::mem::transmute::<usize, SetMode>(slot(object, SLOT_SET_DISPLAY_MODE));
        println!("call SetDisplayMode a={},{},{}", MODE.0, MODE.1, MODE.2);
        let answer = mode(object, MODE.0, MODE.1, MODE.2);
        println!("answer SetDisplayMode v={answer:x}");
        let make = core::mem::transmute::<usize, MakeSurface>(slot(object, SLOT_CREATE_SURFACE));
        let mut desc = [0_u32; DESC_WORDS];
        desc[0] = DESC_SIZE;
        desc[DESC_FLAGS] = PRIMARY_FLAGS;
        desc[DESC_BACKS] = 1;
        desc[DESC_CAPS] = PRIMARY_CAPS;
        let mut primary: Object = std::ptr::null_mut();
        println!("call CreateSurface f={PRIMARY_FLAGS:x} caps={PRIMARY_CAPS:x}");
        let answer = make(object, desc.as_mut_ptr(), &raw mut primary, null);
        println!("answer CreateSurface v={answer:x}");
        println!("call PeekMessageA");
        let mut message = Message {
            window: null,
            message: 0,
            w: 0,
            l: 0,
            time: 0,
            x: 0,
            y: 0,
        };
        while PeekMessageA(&raw mut message, null, 0, 0, PM_REMOVE) != 0 {
            println!("posted m={:x}", message.message);
            DispatchMessageA(&raw const message);
        }
        println!("answer PeekMessageA");
    }
    ExitCode::SUCCESS
}
