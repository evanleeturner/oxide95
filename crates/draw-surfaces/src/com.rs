// SPDX-License-Identifier: MIT
//! The shape a program calls: an interface whose first word is its table, the
//! tables in `ddraw.h`'s order, each slot `extern "system"`, stdcall on a 32-bit
//! Windows, so a front pops its own arguments as the caller expects.
//!
//! A program reads `*(*object + offset)` and calls it with the object first.
//! Every slot holds a function: a served one its front, the others a stub of the
//! slot's argument count ([`crate::surfaces::Surfaces::absent`]), never null.
//!
//! [`Com::direct_draw_create`] is where a target's exported `DirectDrawCreate`
//! lands. A [`Com`] lives as long as the program, hence its `'static`.
//!
//! The object's `QueryInterface` answers `IID_IDirectDraw2` itself, its
//! second table ([`Object2Table`]). Otherwise the object's and a surface's
//! `QueryInterface` are absent until a program hands a [`Query`]
//! ([`Com::with_query`]): another stand-in's, which serves the interfaces it
//! makes (Direct3D's, `draw-3d`'s) and leaves the others to this crate's
//! `E_NOINTERFACE`.
#![expect(
    unsafe_code,
    reason = "the seam a program's raw calls land on: each front reads its pointers"
)]

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use core::cell::{Cell, RefCell};
use core::ffi::c_void;
use core::mem::{offset_of, size_of};

use draw::easel::Back;
use draw::front::Windows;

use crate::sdk::{
    DD_OK, DDBLT_COLORFILL, DDBLT_DEPTHFILL, DDBLT_ROP, DDERR_INVALIDPARAMS, DDPCAPS_8BIT,
    DDSCL_EXCLUSIVE, DDSCL_FULLSCREEN, Desc, FORMAT_WORDS, FX_COLOUR, FX_ROP, FX_WORDS,
    IID_IDIRECTDRAW2, PALETTE_ENTRIES,
};
use crate::surfaces::Surfaces;

const OBJECT: u8 = 0;
const SURFACE: u8 = 1;
const PALETTE: u8 = 2;
/// The object again, through its `IDirectDraw2` table: one id, 0.
const OBJECT2: u8 = 3;
/// Each interface's SDK name, by its kind.
const NAMES: [&str; 4] = [
    "IDirectDraw",
    "IDirectDrawSurface",
    "IDirectDrawPalette",
    "IDirectDraw2",
];

/// A Windows `RECT`.
type Rect = [i32; 4];
type This<B, W> = *mut Interface<B, W>;
/// A slot's function by its arguments, `this` counted.
type Absent1<B, W> = unsafe extern "system" fn(This<B, W>) -> u32;
type Absent2<B, W> = unsafe extern "system" fn(This<B, W>, u32) -> u32;
type Absent3<B, W> = unsafe extern "system" fn(This<B, W>, u32, u32) -> u32;
type Absent4<B, W> = unsafe extern "system" fn(This<B, W>, u32, u32, u32) -> u32;
type Absent5<B, W> = unsafe extern "system" fn(This<B, W>, u32, u32, u32, u32) -> u32;
type Absent6<B, W> = unsafe extern "system" fn(This<B, W>, u32, u32, u32, u32, u32) -> u32;

/// What a program's window does as it takes an exclusive full-screen level,
/// handed the window and the flags and run before the level answers: the
/// program's own, as only it runs its window's procedure.
pub type Level = fn(window: u32, flags: u32);

/// What a program's window does as the display mode changes under its
/// exclusive full-screen level, handed that level's window and the mode and
/// run after the screen is made, before the mode answers: the program's own,
/// as only it runs its window's procedure.
pub type Mode = fn(window: u32, width: u32, height: u32, bits: u32);

/// What a `QueryInterface` was asked of: the object, or a surface by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Object,
    Surface(u32),
}

/// What another stand-in answers a `QueryInterface` of the object or a
/// surface: handed what was asked, the IID's 16 bytes and the caller's word,
/// `Some(answer)` when it served the IID and wrote the word, `None` when it
/// serves no such interface and left the word alone.
pub type Query = fn(asked: Asked, iid: &[u8; 16], out: &mut *mut c_void) -> Option<u32>;

/// The interfaces handed out, by kind and id; a box's address never moves.
type Made<B, W> = BTreeMap<(u8, u32), Box<Interface<B, W>>>;

/// One object, surface or palette as a program holds it: the table first.
#[repr(C)]
pub struct Interface<B: 'static, W: 'static> {
    pub(crate) table: *const (),
    com: *const Com<B, W>,
    id: u32,
}

/// One program's [`Surfaces`] and the interfaces handed out for them.
pub struct Com<B: 'static, W: 'static> {
    surfaces: Surfaces<'static, B, W>,
    made: RefCell<Made<B, W>>,
    level: Option<Level>,
    mode: Option<Mode>,
    query: Option<Query>,
    /// The window the last `SetCooperativeLevel` answered `DD_OK` with both
    /// `DDSCL_FULLSCREEN` and `DDSCL_EXCLUSIVE`; 0 after any other level.
    taken: Cell<u32>,
}

impl<B: Back + 'static, W: Windows + 'static> Com<B, W> {
    #[must_use]
    pub fn new(surfaces: Surfaces<'static, B, W>) -> Self {
        Self {
            surfaces,
            made: RefCell::new(BTreeMap::new()),
            level: None,
            mode: None,
            query: None,
            taken: Cell::new(0),
        }
    }

    /// A [`Com`] whose `SetCooperativeLevel`, for flags a row holds that hold
    /// both `DDSCL_FULLSCREEN` and `DDSCL_EXCLUSIVE`, runs `level` with the
    /// window before it answers.
    #[must_use]
    pub fn with_level(surfaces: Surfaces<'static, B, W>, level: Level) -> Self {
        Self {
            level: Some(level),
            ..Self::new(surfaces)
        }
    }

    /// This [`Com`], its `SetDisplayMode`, answered `DD_OK` while an
    /// exclusive full-screen level holds a window, running `mode` with that
    /// window and the mode after the screen is made, before its line.
    #[must_use]
    pub fn with_mode(self, mode: Mode) -> Self {
        Self {
            mode: Some(mode),
            ..self
        }
    }

    /// This [`Com`], the object's and each surface's `QueryInterface` asking
    /// `query` first: what it serves is its answer; any other IID answers
    /// `E_NOINTERFACE`, the caller's word null.
    #[must_use]
    pub fn with_query(self, query: Query) -> Self {
        Self {
            query: Some(query),
            ..self
        }
    }

    #[must_use]
    pub const fn surfaces(&self) -> &Surfaces<'static, B, W> {
        &self.surfaces
    }

    /// The one interface of `kind`'s `id`, made at its first asking and kept until
    /// this goes, so a program's stale pointer still lands on a table.
    fn interface(&'static self, kind: u8, id: u32) -> This<B, W> {
        let table = match kind {
            OBJECT => core::ptr::from_ref(ObjectTable::<B, W>::STATIC).cast(),
            SURFACE => core::ptr::from_ref(SurfaceTable::<B, W>::STATIC).cast(),
            OBJECT2 => core::ptr::from_ref(Object2Table::<B, W>::STATIC).cast(),
            _ => core::ptr::from_ref(PaletteTable::<B, W>::STATIC).cast(),
        };
        let mut made = self.made.borrow_mut();
        let kept = made.entry((kind, id)).or_insert_with(|| {
            Box::new(Interface {
                table,
                com: self,
                id,
            })
        });
        &raw mut **kept
    }

    /// `DirectDrawCreate`: 0 and `out` the object; `DDERR_INVALIDPARAMS` for a null
    /// `out`. `guid` and `outer` are shown and not read.
    ///
    /// # Safety
    /// `out` is null or points at a word the caller owns.
    pub unsafe fn direct_draw_create(
        &'static self,
        guid: u32,
        out: *mut This<B, W>,
        outer: u32,
    ) -> u32 {
        if out.is_null() {
            return DDERR_INVALIDPARAMS;
        }
        let answer = self.surfaces.direct_draw_create(guid, outer);
        // SAFETY: not null, and the caller's word by this function's contract.
        unsafe { *out = self.interface(OBJECT, 0) };
        answer
    }
}

/// The program's interface behind `this`: its [`Com`] and its id.
///
/// # Safety
/// `this` came from [`Com::interface`], whose box lives as long as its `'static`
/// [`Com`].
unsafe fn parts<B: 'static, W: 'static>(this: This<B, W>) -> (&'static Com<B, W>, u32) {
    // SAFETY: by this function's contract `this` is a live `Interface`, and its
    // `com` is the `'static` that made it.
    unsafe { (&*(*this).com, (*this).id) }
}

/// The id of a surface a program hands over, 0 for null.
///
/// # Safety
/// `surface` is null or as [`parts`] asks.
unsafe fn id_of<B: 'static, W: 'static>(surface: This<B, W>) -> u32 {
    // SAFETY: not null, and a live `Interface` by this function's contract.
    unsafe { surface.as_ref() }.map_or(0, |kept| kept.id)
}

/// The caller's `count` entries, none for a null `entries`.
///
/// # Safety
/// `entries` is null or holds `count` 32-bit words, aligned.
unsafe fn words<'a>(entries: *const u32, count: usize) -> &'a [u32] {
    if entries.is_null() {
        return &[];
    }
    // SAFETY: not null and holding `count` by this function's contract.
    unsafe { core::slice::from_raw_parts(entries, count) }
}

/// The answer of a slot with no front.
///
/// # Safety
/// As [`parts`].
unsafe fn absent<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    kind: u8,
    slot: u32,
) -> u32 {
    // SAFETY: passed on from this function's contract.
    let (com, _) = unsafe { parts(this) };
    com.surfaces.absent(NAMES[kind as usize], slot)
}

/// A stub by its argument count, each popped by `extern "system"`.
macro_rules! stubs {
    ($($name:ident($($arg:ident),*);)*) => {$(
        unsafe extern "system" fn $name<
            B: Back + 'static,
            W: Windows + 'static,
            const KIND: u8,
            const SLOT: u32,
        >(
            this: This<B, W>,
            $($arg: u32,)*
        ) -> u32 {
            $(let _ = $arg;)*
            // SAFETY: a program calls a slot with the interface it read it from.
            unsafe { absent(this, KIND, SLOT) }
        }
    )*};
}

stubs! {
    absent1();
    absent2(a);
    absent3(a, b);
    absent4(a, b, c);
    absent5(a, b, c, d);
    absent6(a, b, c, d, e);
}

/// A byte offset in a table as `ddraw.h` numbers it, a slot being 4 bytes on the
/// 32-bit targets a program's calls come from.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a table's offsets are below 0x100"
)]
pub(crate) const fn sdk_offset(at: usize) -> u32 {
    (at / size_of::<usize>() * 4) as u32
}

/// A stub for a table's named slot, its `SLOT` read off that slot's place.
macro_rules! stub {
    ($stub:ident, $kind:expr, $table:ident, $slot:ident) => {
        $stub::<B, W, $kind, { sdk_offset(offset_of!($table<(), ()>, $slot)) }>
    };
}

/// `QueryInterface`'s slot: the IID, then the caller's word.
type QueryFn<B, W> =
    unsafe extern "system" fn(This<B, W>, *const [u8; 16], *mut *mut c_void) -> u32;

/// `IDirectDraw`'s table: `ddraw.h`'s 23 in order.
#[repr(C)]
pub struct ObjectTable<B: 'static, W: 'static> {
    pub query_interface: QueryFn<B, W>,
    pub add_ref: Absent1<B, W>,
    pub release: Absent1<B, W>,
    pub compact: Absent1<B, W>,
    pub create_clipper: Absent4<B, W>,
    pub create_palette: CreatePaletteFn<B, W>,
    pub create_surface: CreateSurfaceFn<B, W>,
    pub duplicate_surface: Absent3<B, W>,
    pub enum_display_modes: Absent5<B, W>,
    pub enum_surfaces: Absent5<B, W>,
    pub flip_to_gdi_surface: Absent1<B, W>,
    pub get_caps: GetCapsFn<B, W>,
    pub get_display_mode: Absent2<B, W>,
    pub get_four_cc_codes: Absent3<B, W>,
    pub get_gdi_surface: Absent2<B, W>,
    pub get_monitor_frequency: WordFn<B, W>,
    pub get_scan_line: Absent2<B, W>,
    pub get_vertical_blank_status: WordFn<B, W>,
    pub initialize: Absent2<B, W>,
    pub restore_display_mode: Absent1<B, W>,
    pub set_cooperative_level: Absent3<B, W>,
    pub set_display_mode: Absent4<B, W>,
    pub wait_for_vertical_blank: Absent3<B, W>,
}

/// `GetCaps`' slot: the driver's caps record, then the emulation's.
type GetCapsFn<B, W> = unsafe extern "system" fn(This<B, W>, *mut [u32; 2], *mut [u32; 2]) -> u32;
/// A slot that writes one word: `GetMonitorFrequency`'s, `GetVerticalBlankStatus`'s.
type WordFn<B, W> = unsafe extern "system" fn(This<B, W>, *mut u32) -> u32;
/// `CreatePalette`'s slot: the flags, the entries, the caller's word, `pUnkOuter`.
type CreatePaletteFn<B, W> =
    unsafe extern "system" fn(This<B, W>, u32, *const u32, *mut This<B, W>, u32) -> u32;
/// `CreateSurface`'s slot: the description, the caller's word, `pUnkOuter`.
type CreateSurfaceFn<B, W> =
    unsafe extern "system" fn(This<B, W>, *const Desc, *mut This<B, W>, u32) -> u32;

impl<B: Back + 'static, W: Windows + 'static> ObjectTable<B, W> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: object_query_interface::<B, W>,
        add_ref: stub!(absent1, OBJECT, ObjectTable, add_ref),
        release: object_release::<B, W>,
        compact: stub!(absent1, OBJECT, ObjectTable, compact),
        create_clipper: stub!(absent4, OBJECT, ObjectTable, create_clipper),
        create_palette: object_create_palette::<B, W>,
        create_surface: object_create_surface::<B, W>,
        duplicate_surface: stub!(absent3, OBJECT, ObjectTable, duplicate_surface),
        enum_display_modes: stub!(absent5, OBJECT, ObjectTable, enum_display_modes),
        enum_surfaces: stub!(absent5, OBJECT, ObjectTable, enum_surfaces),
        flip_to_gdi_surface: object_flip_to_gdi_surface::<B, W>,
        get_caps: object_get_caps::<B, W>,
        get_display_mode: stub!(absent2, OBJECT, ObjectTable, get_display_mode),
        get_four_cc_codes: stub!(absent3, OBJECT, ObjectTable, get_four_cc_codes),
        get_gdi_surface: stub!(absent2, OBJECT, ObjectTable, get_gdi_surface),
        get_monitor_frequency: object_get_monitor_frequency::<B, W>,
        get_scan_line: stub!(absent2, OBJECT, ObjectTable, get_scan_line),
        get_vertical_blank_status: object_get_vertical_blank_status::<B, W>,
        initialize: stub!(absent2, OBJECT, ObjectTable, initialize),
        restore_display_mode: object_restore_display_mode::<B, W>,
        set_cooperative_level: object_set_cooperative_level::<B, W>,
        set_display_mode: object_set_display_mode::<B, W>,
        wait_for_vertical_blank: stub!(absent3, OBJECT, ObjectTable, wait_for_vertical_blank),
    };
}

/// `IDirectDraw2`'s table: `ddraw.h`'s 24 in order. The object's 23, but
/// `SetDisplayMode` takes a refresh rate and flags, and `GetAvailableVidMem`
/// is added. Each served slot is the object's own front but those 3 and
/// `Release`, whose line names this table.
#[repr(C)]
pub struct Object2Table<B: 'static, W: 'static> {
    pub query_interface: QueryFn<B, W>,
    pub add_ref: Absent1<B, W>,
    pub release: Absent1<B, W>,
    pub compact: Absent1<B, W>,
    pub create_clipper: Absent4<B, W>,
    pub create_palette: CreatePaletteFn<B, W>,
    pub create_surface: CreateSurfaceFn<B, W>,
    pub duplicate_surface: Absent3<B, W>,
    pub enum_display_modes: Absent5<B, W>,
    pub enum_surfaces: Absent5<B, W>,
    pub flip_to_gdi_surface: Absent1<B, W>,
    pub get_caps: GetCapsFn<B, W>,
    pub get_display_mode: Absent2<B, W>,
    pub get_four_cc_codes: Absent3<B, W>,
    pub get_gdi_surface: Absent2<B, W>,
    pub get_monitor_frequency: WordFn<B, W>,
    pub get_scan_line: Absent2<B, W>,
    pub get_vertical_blank_status: WordFn<B, W>,
    pub initialize: Absent2<B, W>,
    pub restore_display_mode: Absent1<B, W>,
    pub set_cooperative_level: Absent3<B, W>,
    pub set_display_mode: unsafe extern "system" fn(This<B, W>, u32, u32, u32, u32, u32) -> u32,
    pub wait_for_vertical_blank: Absent3<B, W>,
    pub get_available_vid_mem:
        unsafe extern "system" fn(This<B, W>, *const u32, *mut u32, *mut u32) -> u32,
}

impl<B: Back + 'static, W: Windows + 'static> Object2Table<B, W> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: object_query_interface::<B, W>,
        add_ref: stub!(absent1, OBJECT2, Object2Table, add_ref),
        release: object2_release::<B, W>,
        compact: stub!(absent1, OBJECT2, Object2Table, compact),
        create_clipper: stub!(absent4, OBJECT2, Object2Table, create_clipper),
        create_palette: object_create_palette::<B, W>,
        create_surface: object_create_surface::<B, W>,
        duplicate_surface: stub!(absent3, OBJECT2, Object2Table, duplicate_surface),
        enum_display_modes: stub!(absent5, OBJECT2, Object2Table, enum_display_modes),
        enum_surfaces: stub!(absent5, OBJECT2, Object2Table, enum_surfaces),
        flip_to_gdi_surface: object_flip_to_gdi_surface::<B, W>,
        get_caps: object_get_caps::<B, W>,
        get_display_mode: stub!(absent2, OBJECT2, Object2Table, get_display_mode),
        get_four_cc_codes: stub!(absent3, OBJECT2, Object2Table, get_four_cc_codes),
        get_gdi_surface: stub!(absent2, OBJECT2, Object2Table, get_gdi_surface),
        get_monitor_frequency: object_get_monitor_frequency::<B, W>,
        get_scan_line: stub!(absent2, OBJECT2, Object2Table, get_scan_line),
        get_vertical_blank_status: object_get_vertical_blank_status::<B, W>,
        initialize: stub!(absent2, OBJECT2, Object2Table, initialize),
        restore_display_mode: object_restore_display_mode::<B, W>,
        set_cooperative_level: object_set_cooperative_level::<B, W>,
        set_display_mode: object2_set_display_mode::<B, W>,
        wait_for_vertical_blank: stub!(absent3, OBJECT2, Object2Table, wait_for_vertical_blank),
        get_available_vid_mem: object2_get_available_vid_mem::<B, W>,
    };
}

/// `IDirectDrawSurface`'s table: `ddraw.h`'s 36 in order.
#[repr(C)]
pub struct SurfaceTable<B: 'static, W: 'static> {
    pub query_interface: QueryFn<B, W>,
    pub add_ref: Absent1<B, W>,
    pub release: Absent1<B, W>,
    pub add_attached_surface: unsafe extern "system" fn(This<B, W>, This<B, W>) -> u32,
    pub add_overlay_dirty_rect: Absent2<B, W>,
    pub blt: unsafe extern "system" fn(
        This<B, W>,
        *const Rect,
        This<B, W>,
        *const Rect,
        u32,
        *const [u32; FX_WORDS],
    ) -> u32,
    pub blt_batch: Absent4<B, W>,
    pub blt_fast:
        unsafe extern "system" fn(This<B, W>, u32, u32, This<B, W>, *const Rect, u32) -> u32,
    pub delete_attached_surface: unsafe extern "system" fn(This<B, W>, u32, This<B, W>) -> u32,
    pub enum_attached_surfaces: Absent3<B, W>,
    pub enum_overlay_z_orders: Absent4<B, W>,
    pub flip: unsafe extern "system" fn(This<B, W>, This<B, W>, u32) -> u32,
    pub get_attached_surface:
        unsafe extern "system" fn(This<B, W>, *const u32, *mut This<B, W>) -> u32,
    pub get_blt_status: Absent2<B, W>,
    pub get_caps: Absent2<B, W>,
    pub get_clipper: Absent2<B, W>,
    pub get_color_key: Absent3<B, W>,
    pub get_dc: unsafe extern "system" fn(This<B, W>, *mut u32) -> u32,
    pub get_flip_status: Absent2<B, W>,
    pub get_overlay_position: Absent3<B, W>,
    pub get_palette: Absent2<B, W>,
    pub get_pixel_format: unsafe extern "system" fn(This<B, W>, *mut [u32; FORMAT_WORDS]) -> u32,
    pub get_surface_desc: unsafe extern "system" fn(This<B, W>, *mut Desc) -> u32,
    pub initialize: Absent3<B, W>,
    pub is_lost: Absent1<B, W>,
    pub lock: unsafe extern "system" fn(This<B, W>, *const Rect, *mut Desc, u32, u32) -> u32,
    pub release_dc: unsafe extern "system" fn(This<B, W>, u32) -> u32,
    pub restore: Absent1<B, W>,
    pub set_clipper: Absent2<B, W>,
    pub set_color_key: Absent3<B, W>,
    pub set_overlay_position: Absent3<B, W>,
    pub set_palette: unsafe extern "system" fn(This<B, W>, This<B, W>) -> u32,
    pub unlock: Absent2<B, W>,
    pub update_overlay: Absent6<B, W>,
    pub update_overlay_display: Absent2<B, W>,
    pub update_overlay_z_order: Absent3<B, W>,
}

impl<B: Back + 'static, W: Windows + 'static> SurfaceTable<B, W> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: surface_query_interface::<B, W>,
        add_ref: stub!(absent1, SURFACE, SurfaceTable, add_ref),
        release: surface_release::<B, W>,
        add_attached_surface: surface_add_attached_surface::<B, W>,
        add_overlay_dirty_rect: stub!(absent2, SURFACE, SurfaceTable, add_overlay_dirty_rect),
        blt: surface_blt::<B, W>,
        blt_batch: stub!(absent4, SURFACE, SurfaceTable, blt_batch),
        blt_fast: surface_blt_fast::<B, W>,
        delete_attached_surface: surface_delete_attached_surface::<B, W>,
        enum_attached_surfaces: stub!(absent3, SURFACE, SurfaceTable, enum_attached_surfaces),
        enum_overlay_z_orders: stub!(absent4, SURFACE, SurfaceTable, enum_overlay_z_orders),
        flip: surface_flip::<B, W>,
        get_attached_surface: surface_get_attached_surface::<B, W>,
        get_blt_status: stub!(absent2, SURFACE, SurfaceTable, get_blt_status),
        get_caps: stub!(absent2, SURFACE, SurfaceTable, get_caps),
        get_clipper: stub!(absent2, SURFACE, SurfaceTable, get_clipper),
        get_color_key: stub!(absent3, SURFACE, SurfaceTable, get_color_key),
        get_dc: surface_get_dc::<B, W>,
        get_flip_status: stub!(absent2, SURFACE, SurfaceTable, get_flip_status),
        get_overlay_position: stub!(absent3, SURFACE, SurfaceTable, get_overlay_position),
        get_palette: stub!(absent2, SURFACE, SurfaceTable, get_palette),
        get_pixel_format: surface_get_pixel_format::<B, W>,
        get_surface_desc: surface_get_surface_desc::<B, W>,
        initialize: stub!(absent3, SURFACE, SurfaceTable, initialize),
        is_lost: surface_is_lost::<B, W>,
        lock: surface_lock::<B, W>,
        release_dc: surface_release_dc::<B, W>,
        restore: surface_restore::<B, W>,
        set_clipper: stub!(absent2, SURFACE, SurfaceTable, set_clipper),
        set_color_key: stub!(absent3, SURFACE, SurfaceTable, set_color_key),
        set_overlay_position: stub!(absent3, SURFACE, SurfaceTable, set_overlay_position),
        set_palette: surface_set_palette::<B, W>,
        unlock: surface_unlock::<B, W>,
        update_overlay: stub!(absent6, SURFACE, SurfaceTable, update_overlay),
        update_overlay_display: stub!(absent2, SURFACE, SurfaceTable, update_overlay_display),
        update_overlay_z_order: stub!(absent3, SURFACE, SurfaceTable, update_overlay_z_order),
    };
}

/// `IDirectDrawPalette`'s table: `ddraw.h`'s 7 in order.
#[repr(C)]
pub struct PaletteTable<B: 'static, W: 'static> {
    pub query_interface: Absent3<B, W>,
    pub add_ref: Absent1<B, W>,
    pub release: Absent1<B, W>,
    pub get_caps: Absent2<B, W>,
    pub get_entries: Absent5<B, W>,
    pub initialize: Absent4<B, W>,
    pub set_entries: unsafe extern "system" fn(This<B, W>, u32, u32, u32, *const u32) -> u32,
}

impl<B: Back + 'static, W: Windows + 'static> PaletteTable<B, W> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: stub!(absent3, PALETTE, PaletteTable, query_interface),
        add_ref: stub!(absent1, PALETTE, PaletteTable, add_ref),
        release: palette_release::<B, W>,
        get_caps: stub!(absent2, PALETTE, PaletteTable, get_caps),
        get_entries: stub!(absent5, PALETTE, PaletteTable, get_entries),
        initialize: stub!(absent4, PALETTE, PaletteTable, initialize),
        set_entries: palette_set_entries::<B, W>,
    };
}

/// Each served slot at `ddraw.h`'s offset, a program's stack holding what its
/// declaration says. A 32-bit target's alone: the host's test reads all 66.
#[cfg(target_arch = "x86")]
const _: () = {
    type O = ObjectTable<(), ()>;
    type D = SurfaceTable<(), ()>;
    type P = PaletteTable<(), ()>;
    type O2 = Object2Table<(), ()>;
    assert!(offset_of!(Interface<(), ()>, table) == 0);
    assert!(offset_of!(O, query_interface) == 0);
    assert!(offset_of!(D, query_interface) == 0);
    assert!(offset_of!(O, release) == 0x08);
    assert!(offset_of!(O, create_palette) == 0x14);
    assert!(offset_of!(O, create_surface) == 0x18);
    assert!(offset_of!(O, flip_to_gdi_surface) == 0x28);
    assert!(offset_of!(O, get_caps) == 0x2c);
    assert!(offset_of!(O, get_monitor_frequency) == 0x3c);
    assert!(offset_of!(O, get_vertical_blank_status) == 0x44);
    assert!(offset_of!(O, restore_display_mode) == 0x4c);
    assert!(offset_of!(O2, query_interface) == 0);
    assert!(offset_of!(O2, release) == 0x08);
    assert!(offset_of!(O2, set_display_mode) == 0x54);
    assert!(offset_of!(O2, get_available_vid_mem) == 0x5c);
    assert!(offset_of!(D, get_pixel_format) == 0x54);
    assert!(offset_of!(O, set_cooperative_level) == 0x50);
    assert!(offset_of!(O, set_display_mode) == 0x54);
    assert!(offset_of!(D, release) == 0x08);
    assert!(offset_of!(D, add_attached_surface) == 0x0c);
    assert!(offset_of!(D, blt) == 0x14);
    assert!(offset_of!(D, blt_fast) == 0x1c);
    assert!(offset_of!(D, delete_attached_surface) == 0x20);
    assert!(offset_of!(D, flip) == 0x2c);
    assert!(offset_of!(D, get_attached_surface) == 0x30);
    assert!(offset_of!(D, get_surface_desc) == 0x58);
    assert!(offset_of!(D, is_lost) == 0x60);
    assert!(offset_of!(D, lock) == 0x64);
    assert!(offset_of!(D, restore) == 0x6c);
    assert!(offset_of!(D, set_palette) == 0x7c);
    assert!(offset_of!(D, unlock) == 0x80);
    assert!(offset_of!(P, release) == 0x08);
    assert!(offset_of!(P, set_entries) == 0x18);
};

// The fronts: each takes the interface the program read its slot from, as `parts`
// asks; a pointer it hands is null or its own memory, aligned to 32 bits, as the
// callers' records and locals all are.

/// A `QueryInterface` of the object or a surface: absent with no [`Query`];
/// else the query's answer, or `E_NOINTERFACE` and the word null.
/// `DDERR_INVALIDPARAMS` for a null IID or word.
///
/// # Safety
/// `iid` and `out` are null or the caller's own, `out` a pointer's word.
unsafe fn query_interface<B: Back + 'static, W: Windows + 'static>(
    com: &'static Com<B, W>,
    asked: Asked,
    iid: *const [u8; 16],
    out: *mut *mut c_void,
) -> u32 {
    let kind = if asked == Asked::Object {
        OBJECT
    } else {
        SURFACE
    };
    // SAFETY: null or the caller's own, by this function's contract.
    let (iid, out) = unsafe { (iid.as_ref(), out.as_mut()) };
    if asked == Asked::Object && iid == Some(&IID_IDIRECTDRAW2) {
        let Some(out) = out else {
            return DDERR_INVALIDPARAMS;
        };
        *out = com.interface(OBJECT2, 0).cast();
        return com
            .surfaces
            .query_direct_draw2(iid_words(&IID_IDIRECTDRAW2));
    }
    let Some(query) = com.query else {
        return com.surfaces.absent(NAMES[kind as usize], 0);
    };
    let (Some(iid), Some(out)) = (iid, out) else {
        return DDERR_INVALIDPARAMS;
    };
    if let Some(answer) = query(asked, iid, out) {
        return answer;
    }
    *out = core::ptr::null_mut();
    let surface = match asked {
        Asked::Object => None,
        Asked::Surface(id) => Some(id),
    };
    com.surfaces.query_refused(surface, iid_words(iid))
}

/// An IID's 16 bytes as the 4 little-endian words a line shows.
fn iid_words(iid: &[u8; 16]) -> [u32; 4] {
    let mut words = [0; 4];
    for (word, bytes) in words.iter_mut().zip(iid.chunks_exact(4)) {
        *word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    words
}

unsafe extern "system" fn object_query_interface<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    iid: *const [u8; 16],
    out: *mut *mut c_void,
) -> u32 {
    // SAFETY: see the fronts' note above; `iid` and `out` are the caller's.
    unsafe { query_interface(parts(this).0, Asked::Object, iid, out) }
}

unsafe extern "system" fn surface_query_interface<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    iid: *const [u8; 16],
    out: *mut *mut c_void,
) -> u32 {
    // SAFETY: see the fronts' note above; `iid` and `out` are the caller's.
    unsafe {
        let (com, id) = parts(this);
        query_interface(com, Asked::Surface(id), iid, out)
    }
}

unsafe extern "system" fn object_release<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, _) = unsafe { parts(this) };
    com.surfaces.release()
}

unsafe extern "system" fn object_create_palette<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    flags: u32,
    entries: *const u32,
    out: *mut This<B, W>,
    _outer: u32,
) -> u32 {
    if out.is_null() {
        return DDERR_INVALIDPARAMS;
    }
    // SAFETY: see the fronts' note above; `DDPCAPS_8BIT` promises 256 entries.
    let (com, entries) = unsafe {
        let count = if flags & DDPCAPS_8BIT == 0 {
            0
        } else {
            PALETTE_ENTRIES
        };
        (parts(this).0, words(entries, count))
    };
    let mut id = 0;
    let answer = com.surfaces.create_palette(flags, entries, &mut id);
    if answer == DD_OK {
        // SAFETY: not null, and the caller's word.
        unsafe { *out = com.interface(PALETTE, id) };
    }
    answer
}

unsafe extern "system" fn object_create_surface<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    desc: *const Desc,
    out: *mut This<B, W>,
    _outer: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, desc) = unsafe { (parts(this).0, desc.as_ref()) };
    let Some(desc) = desc.filter(|_| !out.is_null()) else {
        return DDERR_INVALIDPARAMS;
    };
    let mut id = 0;
    let answer = com.surfaces.create_surface(desc, &mut id);
    if answer == DD_OK {
        // SAFETY: not null, and the caller's word.
        unsafe { *out = com.interface(SURFACE, id) };
    }
    answer
}

unsafe extern "system" fn object_get_caps<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    driver: *mut [u32; 2],
    hel: *mut [u32; 2],
) -> u32 {
    // SAFETY: see the fronts' note above; a caps record is past 2 words long.
    let (com, driver, hel) = unsafe { (parts(this).0, driver.as_mut(), hel.as_mut()) };
    com.surfaces.get_caps(driver, hel)
}

unsafe extern "system" fn object_restore_display_mode<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, _) = unsafe { parts(this) };
    com.surfaces.restore_display_mode()
}

unsafe extern "system" fn object_set_cooperative_level<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    window: u32,
    flags: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, _) = unsafe { parts(this) };
    let taking = DDSCL_FULLSCREEN | DDSCL_EXCLUSIVE;
    let level = com
        .level
        .filter(|_| flags & taking == taking && com.surfaces.knows_level(flags));
    if let Some(level) = level {
        level(window, flags);
    }
    let answer = com.surfaces.set_cooperative_level(window, flags);
    let took = flags & taking == taking && answer == DD_OK;
    com.taken.set(if took { window } else { 0 });
    answer
}

unsafe extern "system" fn object_set_display_mode<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    width: u32,
    height: u32,
    bits: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, _) = unsafe { parts(this) };
    let taken = com.taken.get();
    let mode = com.mode.filter(|_| taken != 0);
    com.surfaces.set_display_mode_then(width, height, bits, || {
        if let Some(mode) = mode {
            mode(taken, width, height, bits);
        }
    })
}

unsafe extern "system" fn object_flip_to_gdi_surface<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, _) = unsafe { parts(this) };
    com.surfaces.flip_to_gdi_surface()
}

unsafe extern "system" fn object_get_monitor_frequency<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    out: *mut u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, out) = unsafe { (parts(this).0, out.as_mut()) };
    out.map_or(DDERR_INVALIDPARAMS, |out| {
        com.surfaces.get_monitor_frequency(out)
    })
}

unsafe extern "system" fn object_get_vertical_blank_status<
    B: Back + 'static,
    W: Windows + 'static,
>(
    this: This<B, W>,
    out: *mut u32,
) -> u32 {
    // SAFETY: see the fronts' note above; a `BOOL` is one word.
    let (com, out) = unsafe { (parts(this).0, out.as_mut()) };
    out.map_or(DDERR_INVALIDPARAMS, |out| {
        com.surfaces.get_vertical_blank_status(out)
    })
}

unsafe extern "system" fn object2_release<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, _) = unsafe { parts(this) };
    com.surfaces.release_direct_draw2()
}

/// `IDirectDraw2::SetDisplayMode`: the object's, the refresh rate and the
/// flags not read, no screen here having a rate.
unsafe extern "system" fn object2_set_display_mode<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    width: u32,
    height: u32,
    bits: u32,
    _refresh: u32,
    _flags: u32,
) -> u32 {
    // SAFETY: see the fronts' note above; the same interface, handed on.
    unsafe { object_set_display_mode(this, width, height, bits) }
}

unsafe extern "system" fn object2_get_available_vid_mem<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    caps: *const u32,
    total: *mut u32,
    free: *mut u32,
) -> u32 {
    // SAFETY: see the fronts' note above; a `DDSCAPS` is one word.
    let (com, caps, total, free) = unsafe {
        let caps = caps.as_ref().copied().unwrap_or(0);
        (parts(this).0, caps, total.as_mut(), free.as_mut())
    };
    com.surfaces.get_available_vid_mem(caps, total, free)
}

unsafe extern "system" fn surface_release<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.surfaces.release_surface(id)
}

unsafe extern "system" fn surface_add_attached_surface<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    attached: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, id), attached) = unsafe { (parts(this), id_of(attached)) };
    com.surfaces.add_attached_surface(id, attached)
}

unsafe extern "system" fn surface_delete_attached_surface<
    B: Back + 'static,
    W: Windows + 'static,
>(
    this: This<B, W>,
    flags: u32,
    attached: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, id), attached) = unsafe { (parts(this), id_of(attached)) };
    com.surfaces.delete_attached_surface(id, flags, attached)
}

unsafe extern "system" fn surface_blt<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    to: *const Rect,
    source: This<B, W>,
    from: *const Rect,
    flags: u32,
    fx: *const [u32; FX_WORDS],
) -> u32 {
    let fills = DDBLT_COLORFILL | DDBLT_DEPTHFILL;
    // SAFETY: see the fronts' note above; a fill's or a raster operation's
    // caller hands a `DDBLTFX`.
    let ((com, id), to, source, from, fx) = unsafe {
        let fx = fx.as_ref().filter(|_| flags & (fills | DDBLT_ROP) != 0);
        (
            parts(this),
            to.as_ref().copied(),
            id_of(source),
            from.as_ref().copied(),
            fx,
        )
    };
    let word = |flag: u32, at: usize| fx.filter(|_| flags & flag != 0).map_or(0, |fx| fx[at]);
    // A colour fill's colour and a depth fill's depth lie in one place.
    let (colour, rop) = (word(fills, FX_COLOUR), word(DDBLT_ROP, FX_ROP));
    com.surfaces.blt(id, to, (source, from), flags, colour, rop)
}

unsafe extern "system" fn surface_blt_fast<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    x: u32,
    y: u32,
    source: This<B, W>,
    from: *const Rect,
    flags: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, id), source, from) = unsafe { (parts(this), id_of(source), from.as_ref().copied()) };
    com.surfaces.blt_fast((id, x, y), source, from, flags)
}

unsafe extern "system" fn surface_flip<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    over: This<B, W>,
    flags: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, id), over) = unsafe { (parts(this), id_of(over)) };
    com.surfaces.flip(id, over, flags)
}

unsafe extern "system" fn surface_get_attached_surface<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    caps: *const u32,
    out: *mut This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above; a `DDSCAPS` is one word.
    let ((com, id), caps) = unsafe { (parts(this), caps.as_ref().copied()) };
    let Some(caps) = caps.filter(|_| !out.is_null()) else {
        return DDERR_INVALIDPARAMS;
    };
    let mut next = 0;
    let answer = com.surfaces.get_attached_surface(id, caps, &mut next);
    if answer == DD_OK {
        // SAFETY: not null, and the caller's word.
        unsafe { *out = com.interface(SURFACE, next) };
    }
    answer
}

unsafe extern "system" fn surface_get_surface_desc<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    desc: *mut Desc,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, id), desc) = unsafe { (parts(this), desc.as_mut()) };
    desc.map_or(DDERR_INVALIDPARAMS, |desc| {
        com.surfaces.get_surface_desc(id, desc)
    })
}

unsafe extern "system" fn surface_get_pixel_format<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    format: *mut [u32; FORMAT_WORDS],
) -> u32 {
    // SAFETY: see the fronts' note above; a `DDPIXELFORMAT` is 8 words.
    let ((com, id), format) = unsafe { (parts(this), format.as_mut()) };
    format.map_or(DDERR_INVALIDPARAMS, |format| {
        com.surfaces.get_pixel_format(id, format)
    })
}

unsafe extern "system" fn surface_get_dc<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    out: *mut u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, id), out) = unsafe { (parts(this), out.as_mut()) };
    out.map_or(DDERR_INVALIDPARAMS, |out| com.surfaces.get_dc(id, out))
}

unsafe extern "system" fn surface_release_dc<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    dc: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.surfaces.release_dc(id, dc)
}

unsafe extern "system" fn surface_is_lost<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.surfaces.is_lost(id)
}

unsafe extern "system" fn surface_lock<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    rect: *const Rect,
    desc: *mut Desc,
    flags: u32,
    _event: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, id), rect, desc) = unsafe { (parts(this), rect.as_ref().copied(), desc.as_mut()) };
    desc.map_or(DDERR_INVALIDPARAMS, |desc| {
        com.surfaces.lock(id, rect, desc, flags)
    })
}

unsafe extern "system" fn surface_restore<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.surfaces.restore(id)
}

unsafe extern "system" fn surface_set_palette<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    palette: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, id), palette) = unsafe { (parts(this), id_of(palette)) };
    com.surfaces.set_palette(id, palette)
}

unsafe extern "system" fn surface_unlock<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    _data: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.surfaces.unlock(id)
}

unsafe extern "system" fn palette_release<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.surfaces.release_palette(id)
}

unsafe extern "system" fn palette_set_entries<B: Back + 'static, W: Windows + 'static>(
    this: This<B, W>,
    flags: u32,
    start: u32,
    count: u32,
    entries: *const u32,
) -> u32 {
    let count = (count as usize).min(PALETTE_ENTRIES);
    // SAFETY: see the fronts' note above; the caller's `count` at most 256.
    let ((com, id), entries) = unsafe { (parts(this), words(entries, count)) };
    com.surfaces.set_entries(id, flags, start, entries)
}
