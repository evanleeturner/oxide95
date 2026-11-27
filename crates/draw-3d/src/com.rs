// SPDX-License-Identifier: MIT
//! The shape a program calls: an interface whose first word is its table, the
//! tables in `d3d.h`'s order, each slot `extern "system"`, stdcall on a 32-bit
//! Windows, so a front pops its own arguments as the caller expects.
//!
//! A program reads `*(*object + offset)` and calls it with the object first.
//! Every slot holds a function: a served one its front, the others a stub of
//! the slot's argument count ([`crate::scene::Scene::absent`]), never null.
//!
//! No program makes a Direct3D object by an export: it asks a `DirectDraw`
//! object or surface's `QueryInterface`, which hands the asking to
//! [`Com::query`] (`draw_surfaces::com::Com::with_query`). A [`Com`] lives as
//! long as the program, hence its `'static`.
#![expect(
    unsafe_code,
    reason = "the seam a program's raw calls land on: each front reads its pointers"
)]

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use core::cell::RefCell;
use core::ffi::c_void;
use core::mem::{offset_of, size_of};

use draw_surfaces::com::Asked;
use draw_surfaces::sdk::Desc;

use crate::scene::{
    BUFFER, DEVICE, DEVICE_KIND, DIRECT3D, FORMATS, Lender, NAMES, Scene, TEXTURE, VIEWPORT,
    device_desc, emulation_desc, format_desc,
};
use crate::sdk::{
    BufferDesc, D3D_OK, D3DENUMRET_OK, DDERR_INVALIDPARAMS, DeviceDesc, ExecuteData, Guid,
    ViewportData,
};

type This<L> = *mut Interface<L>;
/// A slot's function by its arguments, `this` counted.
type Absent1<L> = unsafe extern "system" fn(This<L>) -> u32;
type Absent2<L> = unsafe extern "system" fn(This<L>, u32) -> u32;
type Absent3<L> = unsafe extern "system" fn(This<L>, u32, u32) -> u32;
type Absent4<L> = unsafe extern "system" fn(This<L>, u32, u32, u32) -> u32;
type Absent5<L> = unsafe extern "system" fn(This<L>, u32, u32, u32, u32) -> u32;

/// A program's `EnumDevices` callback, `LPD3DENUMDEVICESCALLBACK`: the
/// device's GUID, its description and name as text, its hardware's and its
/// emulation's descriptions, the program's context.
pub type DevicesCallback = unsafe extern "system" fn(
    *mut Guid,
    *mut u8,
    *mut u8,
    *mut DeviceDesc,
    *mut DeviceDesc,
    *mut c_void,
) -> u32;

/// A program's `EnumTextureFormats` callback,
/// `LPD3DENUMTEXTUREFORMATSCALLBACK`: a format's surface description, the
/// program's context.
pub type FormatsCallback = unsafe extern "system" fn(*mut Desc, *mut c_void) -> u32;

/// The interfaces handed out, by kind and id; a box's address never moves.
type Made<L> = BTreeMap<(u8, u32), Box<Interface<L>>>;

/// One Direct3D object, device, viewport, execute buffer or texture as a
/// program holds it: the table first.
#[repr(C)]
pub struct Interface<L: 'static> {
    pub(crate) table: *const (),
    com: *const Com<L>,
    pub(crate) id: u32,
}

/// One program's [`Scene`] and the interfaces handed out for it.
pub struct Com<L: 'static> {
    scene: Scene<L>,
    made: RefCell<Made<L>>,
}

impl<L: Lender + 'static> Com<L> {
    #[must_use]
    pub const fn new(scene: Scene<L>) -> Self {
        Self {
            scene,
            made: RefCell::new(BTreeMap::new()),
        }
    }

    #[must_use]
    pub const fn scene(&self) -> &Scene<L> {
        &self.scene
    }

    /// The one interface of `kind`'s `id`, made at its first asking and kept
    /// until this goes, so a program's stale pointer still lands on a table.
    fn interface(&'static self, kind: u8, id: u32) -> This<L> {
        let table = match kind {
            DIRECT3D => core::ptr::from_ref(Direct3DTable::<L>::STATIC).cast(),
            DEVICE_KIND => core::ptr::from_ref(DeviceTable::<L>::STATIC).cast(),
            VIEWPORT => core::ptr::from_ref(ViewportTable::<L>::STATIC).cast(),
            BUFFER => core::ptr::from_ref(BufferTable::<L>::STATIC).cast(),
            _ => core::ptr::from_ref(TextureTable::<L>::STATIC).cast(),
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

    /// A `DirectDraw` stand-in's `QueryInterface` handed on, the shape of
    /// `draw_surfaces::com::Query`: `Some(D3D_OK)` and `out` the interface
    /// for an IID [`Scene::query`] serves, `None` and `out` untouched for any
    /// other.
    pub fn query(&'static self, asked: Asked, iid: &Guid, out: &mut *mut c_void) -> Option<u32> {
        let surface = match asked {
            Asked::Object => None,
            Asked::Surface(id) => Some(id),
        };
        let (kind, id) = self.scene.query(surface, iid)?;
        *out = self.interface(kind, id).cast();
        Some(D3D_OK)
    }
}

/// The program's interface behind `this`: its [`Com`] and its id.
///
/// # Safety
/// `this` came from [`Com::interface`], whose box lives as long as its
/// `'static` [`Com`].
unsafe fn parts<L: 'static>(this: This<L>) -> (&'static Com<L>, u32) {
    // SAFETY: by this function's contract `this` is a live `Interface`, and
    // its `com` is the `'static` that made it.
    unsafe { (&*(*this).com, (*this).id) }
}

/// The id of an interface a program hands over, 0 for null: an id no kind
/// but the Direct3D object holds, and no front takes that one.
///
/// # Safety
/// `other` is null or as [`parts`] asks.
unsafe fn id_of<L: 'static>(other: This<L>) -> u32 {
    // SAFETY: not null, and a live `Interface` by this function's contract.
    unsafe { other.as_ref() }.map_or(0, |kept| kept.id)
}

/// `text` as the NUL-ended bytes a callback reads, cut to fit.
fn text<const N: usize>(text: &str) -> [u8; N] {
    let mut bytes = [0; N];
    for (place, byte) in bytes[..N - 1].iter_mut().zip(text.bytes()) {
        *place = byte;
    }
    bytes
}

/// A stub by its argument count, each popped by `extern "system"`.
macro_rules! stubs {
    ($($name:ident($($arg:ident),*);)*) => {$(
        unsafe extern "system" fn $name<L: Lender + 'static, const KIND: u8, const SLOT: u32>(
            this: This<L>,
            $($arg: u32,)*
        ) -> u32 {
            $(let _ = $arg;)*
            // SAFETY: a program calls a slot with the interface it read it from.
            let (com, _) = unsafe { parts(this) };
            com.scene.absent(NAMES[KIND as usize], SLOT)
        }
    )*};
}

stubs! {
    absent1();
    absent2(a);
    absent3(a, b);
    absent4(a, b, c);
    absent5(a, b, c, d);
}

/// A byte offset in a table as `d3d.h` numbers it, a slot being 4 bytes on
/// the 32-bit targets a program's calls come from.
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
        $stub::<L, $kind, { sdk_offset(offset_of!($table<()>, $slot)) }>
    };
}

/// `IDirect3D`'s table: `d3d.h`'s 9 in order.
#[repr(C)]
pub struct Direct3DTable<L: 'static> {
    pub query_interface: Absent3<L>,
    pub add_ref: Absent1<L>,
    pub release: Absent1<L>,
    pub initialize: Absent2<L>,
    pub enum_devices:
        unsafe extern "system" fn(This<L>, Option<DevicesCallback>, *mut c_void) -> u32,
    pub create_light: Absent3<L>,
    pub create_material: Absent3<L>,
    pub create_viewport: unsafe extern "system" fn(This<L>, *mut This<L>, u32) -> u32,
    pub find_device: Absent3<L>,
}

impl<L: Lender + 'static> Direct3DTable<L> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: stub!(absent3, DIRECT3D, Direct3DTable, query_interface),
        add_ref: stub!(absent1, DIRECT3D, Direct3DTable, add_ref),
        release: release::<L, DIRECT3D>,
        initialize: stub!(absent2, DIRECT3D, Direct3DTable, initialize),
        enum_devices: direct3d_enum_devices::<L>,
        create_light: stub!(absent3, DIRECT3D, Direct3DTable, create_light),
        create_material: stub!(absent3, DIRECT3D, Direct3DTable, create_material),
        create_viewport: direct3d_create_viewport::<L>,
        find_device: stub!(absent3, DIRECT3D, Direct3DTable, find_device),
    };
}

/// `IDirect3DDevice`'s table: `d3d.h`'s 22 in order.
#[repr(C)]
pub struct DeviceTable<L: 'static> {
    pub query_interface: Absent3<L>,
    pub add_ref: Absent1<L>,
    pub release: Absent1<L>,
    pub initialize: Absent4<L>,
    pub get_caps: Absent3<L>,
    pub swap_texture_handles: Absent3<L>,
    pub create_execute_buffer:
        unsafe extern "system" fn(This<L>, *mut BufferDesc, *mut This<L>, u32) -> u32,
    pub get_stats: Absent2<L>,
    pub execute: unsafe extern "system" fn(This<L>, This<L>, This<L>, u32) -> u32,
    pub add_viewport: unsafe extern "system" fn(This<L>, This<L>) -> u32,
    pub delete_viewport: Absent2<L>,
    pub next_viewport: Absent4<L>,
    pub pick: Absent5<L>,
    pub get_pick_records: Absent3<L>,
    pub enum_texture_formats:
        unsafe extern "system" fn(This<L>, Option<FormatsCallback>, *mut c_void) -> u32,
    pub create_matrix: Absent2<L>,
    pub set_matrix: Absent3<L>,
    pub get_matrix: Absent3<L>,
    pub delete_matrix: Absent2<L>,
    pub begin_scene: Absent1<L>,
    pub end_scene: Absent1<L>,
    pub get_direct3d: Absent2<L>,
}

impl<L: Lender + 'static> DeviceTable<L> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: stub!(absent3, DEVICE_KIND, DeviceTable, query_interface),
        add_ref: stub!(absent1, DEVICE_KIND, DeviceTable, add_ref),
        release: release::<L, DEVICE_KIND>,
        initialize: stub!(absent4, DEVICE_KIND, DeviceTable, initialize),
        get_caps: stub!(absent3, DEVICE_KIND, DeviceTable, get_caps),
        swap_texture_handles: stub!(absent3, DEVICE_KIND, DeviceTable, swap_texture_handles),
        create_execute_buffer: device_create_execute_buffer::<L>,
        get_stats: stub!(absent2, DEVICE_KIND, DeviceTable, get_stats),
        execute: device_execute::<L>,
        add_viewport: device_add_viewport::<L>,
        delete_viewport: stub!(absent2, DEVICE_KIND, DeviceTable, delete_viewport),
        next_viewport: stub!(absent4, DEVICE_KIND, DeviceTable, next_viewport),
        pick: stub!(absent5, DEVICE_KIND, DeviceTable, pick),
        get_pick_records: stub!(absent3, DEVICE_KIND, DeviceTable, get_pick_records),
        enum_texture_formats: device_enum_texture_formats::<L>,
        create_matrix: stub!(absent2, DEVICE_KIND, DeviceTable, create_matrix),
        set_matrix: stub!(absent3, DEVICE_KIND, DeviceTable, set_matrix),
        get_matrix: stub!(absent3, DEVICE_KIND, DeviceTable, get_matrix),
        delete_matrix: stub!(absent2, DEVICE_KIND, DeviceTable, delete_matrix),
        begin_scene: device_begin_scene::<L>,
        end_scene: device_end_scene::<L>,
        get_direct3d: stub!(absent2, DEVICE_KIND, DeviceTable, get_direct3d),
    };
}

/// `IDirect3DViewport`'s table: `d3d.h`'s 16 in order.
#[repr(C)]
pub struct ViewportTable<L: 'static> {
    pub query_interface: Absent3<L>,
    pub add_ref: Absent1<L>,
    pub release: Absent1<L>,
    pub initialize: Absent2<L>,
    pub get_viewport: Absent2<L>,
    pub set_viewport: unsafe extern "system" fn(This<L>, *const ViewportData) -> u32,
    pub transform_vertices: Absent5<L>,
    pub light_elements: Absent3<L>,
    pub set_background: Absent2<L>,
    pub get_background: Absent3<L>,
    pub set_background_depth: Absent2<L>,
    pub get_background_depth: Absent3<L>,
    pub clear: Absent4<L>,
    pub add_light: Absent2<L>,
    pub delete_light: Absent2<L>,
    pub next_light: Absent4<L>,
}

impl<L: Lender + 'static> ViewportTable<L> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: stub!(absent3, VIEWPORT, ViewportTable, query_interface),
        add_ref: stub!(absent1, VIEWPORT, ViewportTable, add_ref),
        release: release::<L, VIEWPORT>,
        initialize: stub!(absent2, VIEWPORT, ViewportTable, initialize),
        get_viewport: stub!(absent2, VIEWPORT, ViewportTable, get_viewport),
        set_viewport: viewport_set_viewport::<L>,
        transform_vertices: stub!(absent5, VIEWPORT, ViewportTable, transform_vertices),
        light_elements: stub!(absent3, VIEWPORT, ViewportTable, light_elements),
        set_background: stub!(absent2, VIEWPORT, ViewportTable, set_background),
        get_background: stub!(absent3, VIEWPORT, ViewportTable, get_background),
        set_background_depth: stub!(absent2, VIEWPORT, ViewportTable, set_background_depth),
        get_background_depth: stub!(absent3, VIEWPORT, ViewportTable, get_background_depth),
        clear: stub!(absent4, VIEWPORT, ViewportTable, clear),
        add_light: stub!(absent2, VIEWPORT, ViewportTable, add_light),
        delete_light: stub!(absent2, VIEWPORT, ViewportTable, delete_light),
        next_light: stub!(absent4, VIEWPORT, ViewportTable, next_light),
    };
}

/// `IDirect3DExecuteBuffer`'s table: `d3d.h`'s 10 in order.
#[repr(C)]
pub struct BufferTable<L: 'static> {
    pub query_interface: Absent3<L>,
    pub add_ref: Absent1<L>,
    pub release: Absent1<L>,
    pub initialize: Absent3<L>,
    pub lock: unsafe extern "system" fn(This<L>, *mut BufferDesc) -> u32,
    pub unlock: Absent1<L>,
    pub set_execute_data: unsafe extern "system" fn(This<L>, *const ExecuteData) -> u32,
    pub get_execute_data: Absent2<L>,
    pub validate: Absent5<L>,
    pub optimize: Absent2<L>,
}

impl<L: Lender + 'static> BufferTable<L> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: stub!(absent3, BUFFER, BufferTable, query_interface),
        add_ref: stub!(absent1, BUFFER, BufferTable, add_ref),
        release: release::<L, BUFFER>,
        initialize: stub!(absent3, BUFFER, BufferTable, initialize),
        lock: buffer_lock::<L>,
        unlock: buffer_unlock::<L>,
        set_execute_data: buffer_set_execute_data::<L>,
        get_execute_data: stub!(absent2, BUFFER, BufferTable, get_execute_data),
        validate: stub!(absent5, BUFFER, BufferTable, validate),
        optimize: stub!(absent2, BUFFER, BufferTable, optimize),
    };
}

/// `IDirect3DTexture`'s table: `d3d.h`'s 8 in order.
#[repr(C)]
pub struct TextureTable<L: 'static> {
    pub query_interface: Absent3<L>,
    pub add_ref: Absent1<L>,
    pub release: Absent1<L>,
    pub initialize: Absent3<L>,
    pub get_handle: unsafe extern "system" fn(This<L>, This<L>, *mut u32) -> u32,
    pub palette_changed: Absent3<L>,
    pub load: unsafe extern "system" fn(This<L>, This<L>) -> u32,
    pub unload: Absent1<L>,
}

impl<L: Lender + 'static> TextureTable<L> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: stub!(absent3, TEXTURE, TextureTable, query_interface),
        add_ref: stub!(absent1, TEXTURE, TextureTable, add_ref),
        release: release::<L, TEXTURE>,
        initialize: stub!(absent3, TEXTURE, TextureTable, initialize),
        get_handle: texture_get_handle::<L>,
        palette_changed: stub!(absent3, TEXTURE, TextureTable, palette_changed),
        load: texture_load::<L>,
        unload: stub!(absent1, TEXTURE, TextureTable, unload),
    };
}

/// Each served slot at `d3d.h`'s offset, a program's stack holding what its
/// declaration says. A 32-bit target's alone: the host's test reads them all.
#[cfg(target_arch = "x86")]
const _: () = {
    type O = Direct3DTable<()>;
    type D = DeviceTable<()>;
    type V = ViewportTable<()>;
    type B = BufferTable<()>;
    type T = TextureTable<()>;
    assert!(offset_of!(Interface<()>, table) == 0);
    assert!(offset_of!(O, release) == 0x08);
    assert!(offset_of!(O, enum_devices) == 0x10);
    assert!(offset_of!(O, create_viewport) == 0x1c);
    assert!(offset_of!(D, release) == 0x08);
    assert!(offset_of!(D, create_execute_buffer) == 0x18);
    assert!(offset_of!(D, execute) == 0x20);
    assert!(offset_of!(D, add_viewport) == 0x24);
    assert!(offset_of!(D, enum_texture_formats) == 0x38);
    assert!(offset_of!(D, begin_scene) == 0x4c);
    assert!(offset_of!(D, end_scene) == 0x50);
    assert!(offset_of!(V, release) == 0x08);
    assert!(offset_of!(V, set_viewport) == 0x14);
    assert!(offset_of!(B, release) == 0x08);
    assert!(offset_of!(B, lock) == 0x10);
    assert!(offset_of!(B, unlock) == 0x14);
    assert!(offset_of!(B, set_execute_data) == 0x18);
    assert!(offset_of!(T, release) == 0x08);
    assert!(offset_of!(T, get_handle) == 0x10);
    assert!(offset_of!(T, load) == 0x18);
};

// The fronts: each takes the interface the program read its slot from, as
// `parts` asks; a pointer it hands is null or its own memory, aligned to 32
// bits, or an interface this crate handed it.

unsafe extern "system" fn release<L: Lender + 'static, const KIND: u8>(this: This<L>) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.scene.release(KIND, id)
}

unsafe extern "system" fn direct3d_enum_devices<L: Lender + 'static>(
    this: This<L>,
    callback: Option<DevicesCallback>,
    context: *mut c_void,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, _) = unsafe { parts(this) };
    let Some(callback) = callback else {
        return com.scene.enum_devices(None);
    };
    let (mut guid, mut hardware, mut emulation) = (DEVICE.0, device_desc(), emulation_desc());
    let mut description = text::<64>(DEVICE.1);
    let mut name = text::<32>(DEVICE.2);
    // SAFETY: the program's callback, of the SDK's shape, handed this call's
    // own records, which outlive it; it answers go on or stop, the same here
    // with one device.
    let _ = unsafe {
        callback(
            &raw mut guid,
            description.as_mut_ptr(),
            name.as_mut_ptr(),
            &raw mut hardware,
            &raw mut emulation,
            context,
        )
    };
    com.scene.enum_devices(Some(1))
}

unsafe extern "system" fn direct3d_create_viewport<L: Lender + 'static>(
    this: This<L>,
    out: *mut This<L>,
    outer: u32,
) -> u32 {
    if out.is_null() {
        return DDERR_INVALIDPARAMS;
    }
    // SAFETY: see the fronts' note above.
    let (com, _) = unsafe { parts(this) };
    let mut id = 0;
    let answer = com.scene.create_viewport(outer, &mut id);
    if answer == D3D_OK {
        // SAFETY: not null, and the caller's word.
        unsafe { *out = com.interface(VIEWPORT, id) };
    }
    answer
}

unsafe extern "system" fn device_create_execute_buffer<L: Lender + 'static>(
    this: This<L>,
    desc: *mut BufferDesc,
    out: *mut This<L>,
    outer: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, device), desc) = unsafe { (parts(this), desc.as_ref()) };
    let Some(desc) = desc.filter(|_| !out.is_null()) else {
        return DDERR_INVALIDPARAMS;
    };
    let mut id = 0;
    let answer = com
        .scene
        .create_execute_buffer(device, desc, &mut id, outer);
    if answer == D3D_OK {
        // SAFETY: not null, and the caller's word.
        unsafe { *out = com.interface(BUFFER, id) };
    }
    answer
}

unsafe extern "system" fn device_execute<L: Lender + 'static>(
    this: This<L>,
    buffer: This<L>,
    viewport: This<L>,
    flags: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, device), buffer, viewport) =
        unsafe { (parts(this), id_of(buffer), id_of(viewport)) };
    com.scene.execute(device, buffer, viewport, flags)
}

unsafe extern "system" fn device_add_viewport<L: Lender + 'static>(
    this: This<L>,
    viewport: This<L>,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, device), viewport) = unsafe { (parts(this), id_of(viewport)) };
    com.scene.add_viewport(device, viewport)
}

unsafe extern "system" fn device_enum_texture_formats<L: Lender + 'static>(
    this: This<L>,
    callback: Option<FormatsCallback>,
    context: *mut c_void,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, _) = unsafe { parts(this) };
    let Some(callback) = callback else {
        return com.scene.enum_texture_formats(None);
    };
    let mut handed = 0;
    for at in 0..FORMATS.len() {
        let Some(mut desc) = format_desc(at) else {
            break;
        };
        handed += 1;
        // SAFETY: the program's callback, of the SDK's shape, handed this
        // call's own record, which outlives it.
        let answer = unsafe { callback(&raw mut desc, context) };
        if answer != D3DENUMRET_OK {
            break;
        }
    }
    com.scene.enum_texture_formats(Some(handed))
}

unsafe extern "system" fn device_begin_scene<L: Lender + 'static>(this: This<L>) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, device) = unsafe { parts(this) };
    com.scene.begin_scene(device)
}

unsafe extern "system" fn device_end_scene<L: Lender + 'static>(this: This<L>) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, device) = unsafe { parts(this) };
    com.scene.end_scene(device)
}

unsafe extern "system" fn viewport_set_viewport<L: Lender + 'static>(
    this: This<L>,
    data: *const ViewportData,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, viewport), data) = unsafe { (parts(this), data.as_ref()) };
    data.map_or(DDERR_INVALIDPARAMS, |data| {
        com.scene.set_viewport(viewport, data)
    })
}

unsafe extern "system" fn buffer_lock<L: Lender + 'static>(
    this: This<L>,
    desc: *mut BufferDesc,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, buffer), desc) = unsafe { (parts(this), desc.as_mut()) };
    desc.map_or(DDERR_INVALIDPARAMS, |desc| com.scene.lock(buffer, desc))
}

unsafe extern "system" fn buffer_unlock<L: Lender + 'static>(this: This<L>) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, buffer) = unsafe { parts(this) };
    com.scene.unlock(buffer)
}

unsafe extern "system" fn buffer_set_execute_data<L: Lender + 'static>(
    this: This<L>,
    data: *const ExecuteData,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, buffer), data) = unsafe { (parts(this), data.as_ref()) };
    data.map_or(DDERR_INVALIDPARAMS, |data| {
        com.scene.set_execute_data(buffer, data)
    })
}

unsafe extern "system" fn texture_get_handle<L: Lender + 'static>(
    this: This<L>,
    device: This<L>,
    out: *mut u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, texture), device, out) = unsafe { (parts(this), id_of(device), out.as_mut()) };
    out.map_or(DDERR_INVALIDPARAMS, |out| {
        com.scene.get_handle(texture, device, out)
    })
}

unsafe extern "system" fn texture_load<L: Lender + 'static>(this: This<L>, from: This<L>) -> u32 {
    // SAFETY: see the fronts' note above.
    let ((com, texture), from) = unsafe { (parts(this), id_of(from)) };
    com.scene.load(texture, from)
}
