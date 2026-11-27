// SPDX-License-Identifier: MIT
//! The fronts over `draw-surfaces`' surfaces on the page's back, on the host.
//! No run has reached them yet: each answer is the reading of a caller's code,
//! a batch's calls in the order the game file's own batches make them.
#![expect(unsafe_code, reason = "calling the tables as a program does")]

use core::cell::RefCell;
use core::ffi::c_void;
use core::mem::{offset_of, size_of};
use std::collections::BTreeMap;

use draw::easel::{Buffer, Easel};
use draw::page::Page;
use draw_surfaces::com::Asked;
use draw_surfaces::sdk::{
    DD_OK, DDBLT_DEPTHFILL, DDBLT_WAIT, DDERR_INVALIDMODE, DDPF_ALPHAPIXELS, DDPF_RGB,
    DDSCAPS_SYSTEMMEMORY, DDSCAPS_ZBUFFER, DESC_BYTES, DESC_CAPS, DESC_FLAGS, DESC_FORMAT_ALPHA,
    DESC_FORMAT_BITS, DESC_FORMAT_FLAGS, DESC_FORMAT_RED, DESC_FORMAT_SIZE, DESC_HEIGHT, DESC_SIZE,
    DESC_WIDTH, DESC_WORDS, DESC_Z_DEPTH, Desc, FORMAT_BYTES,
};
use draw_surfaces::surfaces::Surfaces;
use draw_surfaces::table::Row;
use window::desk::Desk;
use window::page::Page as Host;

use crate::com::{
    BufferTable, Com, DeviceTable, Direct3DTable, Interface, TextureTable, ViewportTable,
    sdk_offset,
};
use crate::scene::{BUFFER, DEVICE, DEVICE_KIND, DIRECT3D, Lender, Scene, TEXTURE};
use crate::sdk::{
    BUFFER_BYTES, BUFFER_WORDS, BufferDesc, CLASS_E_NOAGGREGATION, D3D_OK, D3DERR_EXECUTE_FAILED,
    D3DERR_EXECUTE_LOCKED, D3DERR_EXECUTE_NOT_LOCKED, D3DERR_SCENE_IN_SCENE,
    D3DERR_SCENE_NOT_IN_SCENE, D3DERR_TEXTURE_LOAD_FAILED, D3DERR_VIEWPORTHASNODEVICE, D3DOP_EXIT,
    D3DOP_PROCESSVERTICES, D3DOP_STATERENDER, D3DOP_TRIANGLE, DATA_WORDS, DDERR_INVALIDPARAMS,
    DDERR_OUTOFMEMORY, DDERR_UNSUPPORTED, DEVICE_COLOR_MODEL, DEVICE_SIZE, DEVICE_Z_DEPTH,
    DeviceDesc, ExecuteData, Guid, IID_IDIRECT3D, IID_IDIRECT3DHALDEVICE, IID_IDIRECT3DTEXTURE,
    VIEWPORT_WORDS, ViewportData,
};
use crate::test_log::debug_lines;

static ROW: Row = Row {
    file: "test",
    levels: &[0x51],
    modes: &[(64, 32, 16)],
    refused: DDERR_INVALIDMODE,
    chain: 1,
    palette_flags: 0x44,
};

type Lent = Surfaces<'static, &'static Page, Desk<Host>>;
type Rig = Com<&'static Lent>;
type This = *mut Interface<&'static Lent>;

/// A `DirectDraw` stand-in's surfaces on a 64 by 32 screen, and a Direct3D
/// stand-in over them.
fn rig() -> (&'static Lent, &'static Rig) {
    let page: &'static Page = Box::leak(Box::new(Page::new()));
    let easel: &'static Easel<&'static Page> = Box::leak(Box::new(Easel::new(page, 64, 32)));
    let desk: &'static Desk<Host> = Box::leak(Box::new(Desk::new(Host::new(64, 32))));
    let lent: &'static Lent = Box::leak(Box::new(Surfaces::new(&ROW, easel, desk)));
    let com: &'static Rig = Box::leak(Box::new(Com::new(Scene::new(lent))));
    (lent, com)
}

/// A plain surface of `width` by `height` at the screen's depth: its id.
fn surface(lent: &Lent, width: u32, height: u32) -> u32 {
    let mut desc: Desc = [0; DESC_WORDS];
    desc[DESC_SIZE] = DESC_BYTES;
    desc[DESC_FLAGS] = 0x7;
    desc[DESC_HEIGHT] = height;
    desc[DESC_WIDTH] = width;
    desc[DESC_CAPS] = 0x40;
    let mut id = 0;
    assert_eq!(lent.create_surface(&desc, &mut id), DD_OK);
    id
}

/// The interface a `DirectDraw` stand-in's `QueryInterface` hands on.
fn query(com: &'static Rig, asked: Asked, iid: &Guid) -> This {
    let mut out: *mut c_void = core::ptr::null_mut();
    assert_eq!(com.query(asked, iid, &mut out), Some(D3D_OK));
    out.cast()
}

/// The word at `offset` of `this`'s table: what a port reads as
/// `*(*obj + off)`, on the host's own slot size.
///
/// # Safety
/// `this` is live and its table holds that slot.
unsafe fn slot(this: This, offset: usize) -> usize {
    // SAFETY: by this function's contract.
    unsafe {
        let table = (*this).table.cast::<usize>();
        *table.add(offset / 4)
    }
}

/// A slot of the shape `F`, read off `this`'s table at `offset`.
///
/// # Safety
/// As [`slot`], and `F` is the slot's shape as `d3d.h` declares it.
unsafe fn method<F: Copy>(this: This, offset: usize) -> F {
    assert_eq!(size_of::<F>(), size_of::<usize>());
    // SAFETY: by this function's contract.
    unsafe { core::mem::transmute_copy(&slot(this, offset)) }
}

type Release = unsafe extern "system" fn(This) -> u32;
type EnumDevices = unsafe extern "system" fn(This, crate::com::DevicesCallback, *mut c_void) -> u32;
type CreateViewport = unsafe extern "system" fn(This, *mut This, u32) -> u32;
type CreateBuffer = unsafe extern "system" fn(This, *mut BufferDesc, *mut This, u32) -> u32;
type Execute = unsafe extern "system" fn(This, This, This, u32) -> u32;
type AddViewport = unsafe extern "system" fn(This, This) -> u32;
type EnumFormats = unsafe extern "system" fn(This, crate::com::FormatsCallback, *mut c_void) -> u32;
type Scene0 = unsafe extern "system" fn(This) -> u32;
type SetViewport = unsafe extern "system" fn(This, *const ViewportData) -> u32;
type Lock = unsafe extern "system" fn(This, *mut BufferDesc) -> u32;
type SetData = unsafe extern "system" fn(This, *const ExecuteData) -> u32;
type GetHandle = unsafe extern "system" fn(This, This, *mut u32) -> u32;
type Load = unsafe extern "system" fn(This, This) -> u32;

thread_local! {
    /// What [`devices_seen`] was handed: each GUID, name and two descriptions.
    static DEVICES: RefCell<Vec<(Guid, String, DeviceDesc, DeviceDesc)>> =
        const { RefCell::new(Vec::new()) };
    /// What [`formats_seen`] was handed: each format's description.
    static FORMATS: RefCell<Vec<Desc>> = const { RefCell::new(Vec::new()) };
}

/// A program's `EnumDevices` callback: keeps what it is handed, goes on.
unsafe extern "system" fn devices_seen(
    guid: *mut Guid,
    _description: *mut u8,
    name: *mut u8,
    hardware: *mut DeviceDesc,
    emulation: *mut DeviceDesc,
    _context: *mut c_void,
) -> u32 {
    // SAFETY: the front hands its own records and NUL-ended text.
    let kept = unsafe {
        let name = core::ffi::CStr::from_ptr(name.cast());
        (
            *guid,
            name.to_string_lossy().into_owned(),
            *hardware,
            *emulation,
        )
    };
    DEVICES.with(|seen| seen.borrow_mut().push(kept));
    1
}

/// A program's `EnumTextureFormats` callback: keeps each, stops at the second.
unsafe extern "system" fn formats_seen(desc: *mut Desc, _context: *mut c_void) -> u32 {
    // SAFETY: the front hands its own record.
    let desc = unsafe { *desc };
    FORMATS.with(|seen| {
        let mut seen = seen.borrow_mut();
        seen.push(desc);
        u32::from(seen.len() < 2)
    })
}

/// The bytes of one instruction: its head, then its records.
fn instruction(op: u8, size: u8, records: &[&[u32]]) -> Vec<u8> {
    let count = u16::try_from(records.len()).expect("a test's few records");
    let mut bytes = vec![op, size];
    bytes.extend_from_slice(&count.to_le_bytes());
    for record in records {
        bytes.extend(record.iter().flat_map(|word| word.to_le_bytes()));
    }
    bytes
}

/// One batch as the game file's batches write it after their vertices: copy
/// the vertices, a texture's handle, a run of 2 triangles, the exit.
fn batch(vertices: u32, handle: u32) -> Vec<u8> {
    let mut bytes = instruction(D3DOP_PROCESSVERTICES, 16, &[&[2, 0, vertices, 0]]);
    bytes.extend(instruction(D3DOP_STATERENDER, 8, &[&[1, handle]]));
    bytes.extend(instruction(
        D3DOP_TRIANGLE,
        8,
        &[&[0x0001_0000, 0x0700_0002], &[0x0002_0000, 0x0700_0003]],
    ));
    bytes.extend(instruction(D3DOP_EXIT, 0, &[]));
    bytes
}

/// The object, a device and a texture by `DirectDraw`'s `QueryInterface`,
/// each asked again the same one, its count up; any other IID not served.
#[test]
fn query_interface_makes_the_object_the_device_and_textures() {
    let (lent, com) = rig();
    let target = surface(lent, 64, 32);
    let mut out: *mut c_void = core::ptr::null_mut();
    let lines = debug_lines(|| {
        let first = query(com, Asked::Object, &IID_IDIRECT3D);
        assert_eq!(first, query(com, Asked::Object, &IID_IDIRECT3D));
    });
    assert_eq!(
        lines[0],
        "imp.call c=IDirectDraw::QueryInterface a=3bba0080,11cf2421,aa001aa3,5633b900 o=0 v=0 by=draw-3d"
    );
    let device = query(com, Asked::Surface(target), &IID_IDIRECT3DHALDEVICE);
    assert_eq!(device, query(com, Asked::Surface(target), &DEVICE.0));
    let texture = query(com, Asked::Surface(target), &IID_IDIRECT3DTEXTURE);
    assert_ne!(device, texture);
    assert_eq!(
        com.query(Asked::Object, &IID_IDIRECT3DHALDEVICE, &mut out),
        None
    );
    assert_eq!(
        com.query(Asked::Surface(target), &IID_IDIRECT3D, &mut out),
        None
    );
    assert!(out.is_null());
    let scene = com.scene();
    assert_eq!(scene.surface_of(DEVICE_KIND, 1), Some(target));
    assert_eq!(scene.surface_of(TEXTURE, 2), Some(target));
    assert_eq!(scene.release(DIRECT3D, 0), 1);
    assert_eq!(scene.release(DEVICE_KIND, 1), 1);
    assert_eq!(scene.release(DEVICE_KIND, 1), 0);
    assert_eq!(scene.surface_of(DEVICE_KIND, 1), None);
}

/// The setup and one batch, slot by slot as the game file's code calls them:
/// the device found, its formats read, a viewport added and set, a buffer
/// made, then lock, write, unlock, set the data, and run it in a scene. The
/// execute keeps the texture's handle as the device's state and writes what
/// its reading met.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one setup and one batch, their calls in the order a caller makes them"
)]
fn a_batch_runs_through_the_tables_and_its_states_stay_on_the_device() {
    let (lent, com) = rig();
    let target = surface(lent, 64, 32);
    let direct3d = query(com, Asked::Object, &IID_IDIRECT3D);
    let device = query(com, Asked::Surface(target), &DEVICE.0);
    let texture = query(com, Asked::Surface(target), &IID_IDIRECT3DTEXTURE);
    // SAFETY: each slot is read off the interface it is called with, in the
    // shape `d3d.h` declares, and handed this test's own records.
    unsafe {
        let enum_devices: EnumDevices = method(direct3d, 0x10);
        assert_eq!(
            enum_devices(direct3d, devices_seen, core::ptr::null_mut()),
            D3D_OK
        );
        let (guid, name, hardware, emulation) = DEVICES.with(|seen| seen.borrow()[0].clone());
        assert_eq!(guid, IID_IDIRECT3DHALDEVICE);
        assert_eq!(name, "draw-3d");
        assert_eq!(hardware[DEVICE_SIZE], 0xac);
        assert_eq!(hardware[DEVICE_COLOR_MODEL], 2, "RGB: a hardware device");
        assert_eq!(hardware[DEVICE_Z_DEPTH], 0x400, "16-bit depths");
        assert_eq!(emulation[DEVICE_COLOR_MODEL], 0);

        let formats: EnumFormats = method(device, 0x38);
        let mut answer = 0;
        let lines = debug_lines(|| answer = formats(device, formats_seen, core::ptr::null_mut()));
        assert_eq!(answer, D3D_OK);
        assert_eq!(
            lines,
            ["imp.call c=IDirect3DDevice::EnumTextureFormats o=2 v=0 by=draw-3d"]
        );
        let first = FORMATS.with(|seen| seen.borrow()[0]);
        assert_eq!(
            (first[DESC_FORMAT_BITS], first[DESC_FORMAT_RED]),
            (16, 0xf800)
        );

        let create_viewport: CreateViewport = method(direct3d, 0x1c);
        let mut viewport: This = core::ptr::null_mut();
        assert_eq!(
            create_viewport(direct3d, &raw mut viewport, 1),
            CLASS_E_NOAGGREGATION
        );
        assert_eq!(create_viewport(direct3d, &raw mut viewport, 0), D3D_OK);
        let set_viewport: SetViewport = method(viewport, 0x14);
        let mut data: ViewportData = [0; VIEWPORT_WORDS];
        data[0] = 0x2c;
        data[3] = 64;
        data[4] = 32;
        assert_eq!(
            set_viewport(viewport, &raw const data),
            D3DERR_VIEWPORTHASNODEVICE
        );
        let add_viewport: AddViewport = method(device, 0x24);
        assert_eq!(add_viewport(device, viewport), D3D_OK);
        assert_eq!(set_viewport(viewport, &raw const data), D3D_OK);

        let create_buffer: CreateBuffer = method(device, 0x18);
        let mut desc: BufferDesc = [0x14, 1, 0, 0x1000, 0];
        let mut buffer: This = core::ptr::null_mut();
        assert_eq!(
            create_buffer(device, &raw mut desc, &raw mut buffer, 0),
            D3D_OK
        );
        let lock: Lock = method(buffer, 0x10);
        assert_eq!(lock(buffer, &raw mut desc), D3D_OK);
        assert_eq!(desc[BUFFER_BYTES], 0x1000);
        assert_eq!(lock(buffer, &raw mut desc), D3DERR_EXECUTE_LOCKED);

        let get_handle: GetHandle = method(texture, 0x10);
        let mut handle = 0;
        assert_eq!(get_handle(texture, device, &raw mut handle), D3D_OK);
        let program = batch(4, handle);
        let vertex_bytes = 4 * 32;
        let id = (*buffer).id;
        com.scene()
            .with_buffer(id, |bytes| {
                bytes[vertex_bytes..vertex_bytes + program.len()].copy_from_slice(&program);
            })
            .expect("invariant: the buffer is live");

        let unlock: Scene0 = method(buffer, 0x14);
        assert_eq!(unlock(buffer), D3D_OK);
        assert_eq!(unlock(buffer), D3DERR_EXECUTE_NOT_LOCKED);
        let set_data: SetData = method(buffer, 0x18);
        let mut execute_data: ExecuteData = [0; DATA_WORDS];
        execute_data[0] = 0x30;
        execute_data[2] = 4;
        execute_data[3] = u32::try_from(vertex_bytes).expect("a small offset");
        execute_data[4] = u32::try_from(program.len()).expect("a small batch");
        assert_eq!(set_data(buffer, &raw const execute_data), D3D_OK);

        let begin: Scene0 = method(device, 0x4c);
        let end: Scene0 = method(device, 0x50);
        let execute: Execute = method(device, 0x20);
        assert_eq!(end(device), D3DERR_SCENE_NOT_IN_SCENE);
        assert_eq!(begin(device), D3D_OK);
        assert_eq!(begin(device), D3DERR_SCENE_IN_SCENE);
        let lines = debug_lines(|| answer = execute(device, buffer, viewport, 2));
        assert_eq!(answer, D3D_OK);
        assert_eq!(
            lines,
            [
                "imp.call c=IDirect3DDevice::Execute a=2 v=0 by=draw-3d".to_owned(),
                format!(
                    "scene.execute v=4 i={:x} ops=triangle:1,staterender:1,processvertices:1,exit:1 t=2 d=0 s=1 stop=exit@{:x}",
                    program.len(),
                    program.len() - 4
                ),
            ]
        );
        assert_eq!(end(device), D3D_OK);
        assert_eq!(com.scene().render_state(1, 1), Some(handle));

        execute_data[4] = 0x1000;
        assert_eq!(set_data(buffer, &raw const execute_data), D3D_OK);
        assert_eq!(execute(device, buffer, viewport, 2), D3DERR_EXECUTE_FAILED);
        assert_eq!(lock(buffer, &raw mut desc), D3D_OK);
        assert_eq!(execute(device, buffer, viewport, 2), D3DERR_EXECUTE_LOCKED);
        assert_eq!(
            execute(device, buffer, core::ptr::null_mut(), 2),
            DDERR_INVALIDPARAMS
        );

        let release: Release = method(buffer, 0x08);
        assert_eq!(release(buffer), 0);
        assert!(com.scene().with_buffer(id, |_| ()).is_none());
    }
}

/// A buffer's description is read as the caller's code writes it: a size
/// short of `0x14`, no `D3DDEB_BUFSIZE` or no bytes refused, past 1 MiB out of
/// memory.
#[test]
fn a_buffer_is_made_only_from_a_whole_description() {
    let (lent, com) = rig();
    let target = surface(lent, 64, 32);
    let _ = query(com, Asked::Surface(target), &DEVICE.0);
    let scene = com.scene();
    let mut id = 0;
    let made = |desc: BufferDesc, id: &mut u32| scene.create_execute_buffer(1, &desc, id, 0);
    assert_eq!(made([0x10, 1, 0, 0x100, 0], &mut id), DDERR_INVALIDPARAMS);
    assert_eq!(made([0x14, 0, 0, 0x100, 0], &mut id), DDERR_INVALIDPARAMS);
    assert_eq!(made([0x14, 1, 0, 0, 0], &mut id), DDERR_INVALIDPARAMS);
    assert_eq!(made([0x14, 1, 0, 0x10_0001, 0], &mut id), DDERR_OUTOFMEMORY);
    let lines = debug_lines(|| assert_eq!(made([0x14, 1, 0, 0x101, 0], &mut id), D3D_OK));
    assert_eq!(
        lines,
        [format!(
            "imp.call c=IDirect3DDevice::CreateExecuteBuffer a=14,1,0,101 o={id:x} v=0 by=draw-3d"
        )]
    );
    let length = scene
        .with_buffer(id, |bytes| bytes.len())
        .expect("invariant: the buffer is live");
    assert_eq!(length, 0x101);
    let mut desc = [0; BUFFER_WORDS];
    desc[0] = 0x14;
    assert_eq!(scene.lock(id, &mut desc), D3D_OK);
    assert_eq!(desc[1..4], [7, 1, 0x101]);
    assert_eq!(scene.release(BUFFER, id), 0);
}

/// A texture's `Load` copies its source's pixels when the two match in size
/// and depth, as the game file's upload copies a system-memory surface onto
/// one in video memory; a mismatch fails, nothing copied.
#[test]
fn a_texture_load_copies_a_matching_surface() {
    let (lent, com) = rig();
    let target = surface(lent, 64, 32);
    let (from, to, small) = (
        surface(lent, 8, 8),
        surface(lent, 8, 8),
        surface(lent, 4, 4),
    );
    lent.with_surface(from, |buffer| buffer.pixels.fill(0x5a))
        .expect("invariant: the surface is live");
    let device = query(com, Asked::Surface(target), &DEVICE.0);
    let source = query(com, Asked::Surface(from), &IID_IDIRECT3DTEXTURE);
    let texture = query(com, Asked::Surface(to), &IID_IDIRECT3DTEXTURE);
    let tiny = query(com, Asked::Surface(small), &IID_IDIRECT3DTEXTURE);
    // SAFETY: each slot is read off the interface it is called with, in the
    // shape `d3d.h` declares.
    unsafe {
        let load: Load = method(texture, 0x18);
        assert_eq!(load(texture, source), D3D_OK);
        assert_eq!(load(tiny, source), D3DERR_TEXTURE_LOAD_FAILED);
        assert_eq!(load(texture, core::ptr::null_mut()), DDERR_INVALIDPARAMS);
        let get_handle: GetHandle = method(texture, 0x10);
        let mut handle = 0;
        assert_eq!(
            get_handle(texture, core::ptr::null_mut(), &raw mut handle),
            DDERR_INVALIDPARAMS
        );
        assert_eq!(get_handle(texture, device, &raw mut handle), D3D_OK);
        assert_ne!(handle, 0);
    }
    let copied = lent.with_surface(to, |buffer| buffer.pixels.iter().all(|byte| *byte == 0x5a));
    assert_eq!(copied, Some(true));
    let untouched = lent.with_surface(small, |buffer| buffer.pixels.iter().all(|byte| *byte == 0));
    assert_eq!(untouched, Some(true));
}

/// A slot with no front answers unsupported with its line, popping its own.
#[test]
fn a_slot_with_no_front_is_absent_and_says_so() {
    let (lent, com) = rig();
    let target = surface(lent, 64, 32);
    let device = query(com, Asked::Surface(target), &DEVICE.0);
    // SAFETY: the slot read off the interface it is called with, its shape
    // the stub's, 1 argument past `this`.
    unsafe {
        let get_stats: unsafe extern "system" fn(This, u32) -> u32 = method(device, 0x1c);
        let mut answer = 0;
        let lines = debug_lines(|| answer = get_stats(device, 0));
        assert_eq!(answer, DDERR_UNSUPPORTED);
        assert_eq!(lines, ["scene.absent c=IDirect3DDevice i=1c"]);
    }
}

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

/// All 65 of the first Direct3D's 5 tables, as Wine's `d3d.h` declares them:
/// each slot's offset and its arguments, `this` counted, so `stdcall` pops
/// right.
#[test]
fn every_slot_stands_at_its_sdk_offset_with_its_arguments() {
    assert_eq!(offset_of!(Interface<()>, table), 0);
    slots!(Direct3DTable:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, initialize 0x0c 2,
        enum_devices 0x10 3, create_light 0x14 3, create_material 0x18 3,
        create_viewport 0x1c 3, find_device 0x20 3,
    );
    slots!(DeviceTable:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, initialize 0x0c 4,
        get_caps 0x10 3, swap_texture_handles 0x14 3, create_execute_buffer 0x18 4,
        get_stats 0x1c 2, execute 0x20 4, add_viewport 0x24 2, delete_viewport 0x28 2,
        next_viewport 0x2c 4, pick 0x30 5, get_pick_records 0x34 3,
        enum_texture_formats 0x38 3, create_matrix 0x3c 2, set_matrix 0x40 3,
        get_matrix 0x44 3, delete_matrix 0x48 2, begin_scene 0x4c 1, end_scene 0x50 1,
        get_direct3d 0x54 2,
    );
    slots!(ViewportTable:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, initialize 0x0c 2,
        get_viewport 0x10 2, set_viewport 0x14 2, transform_vertices 0x18 5,
        light_elements 0x1c 3, set_background 0x20 2, get_background 0x24 3,
        set_background_depth 0x28 2, get_background_depth 0x2c 3, clear 0x30 4,
        add_light 0x34 2, delete_light 0x38 2, next_light 0x3c 4,
    );
    slots!(BufferTable:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, initialize 0x0c 3,
        lock 0x10 2, unlock 0x14 1, set_execute_data 0x18 2, get_execute_data 0x1c 2,
        validate 0x20 5, optimize 0x24 2,
    );
    slots!(TextureTable:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, initialize 0x0c 3,
        get_handle 0x10 3, palette_changed 0x14 3, load 0x18 2, unload 0x1c 1,
    );
}

/// Pictures a test lends by number, one depth buffer attached to one.
struct Pictures {
    buffers: RefCell<BTreeMap<u32, Buffer>>,
    /// The target, then the depth buffer attached to it.
    attached: (u32, u32),
}

impl Lender for Pictures {
    fn lend<T>(&self, surface: u32, run: impl FnOnce(&mut Buffer) -> T) -> Option<T> {
        self.buffers.borrow_mut().get_mut(&surface).map(run)
    }

    fn depth(&self, target: u32) -> Option<u32> {
        (target == self.attached.0).then_some(self.attached.1)
    }
}

/// A 16-bit picture's pixel at `x`, `y`.
fn value(buffer: &Buffer, x: u32, y: u32) -> u16 {
    let at = (y * buffer.pitch + x * 2) as usize;
    u16::from_le_bytes([buffer.pixels[at], buffer.pixels[at + 1]])
}

/// A batch as a caller's code writes one, read through the scene: 4
/// vertices copied to the pool's third place on, a texture's handle, decal,
/// flat, no culling, one square in 2 triangles. The texture's one pixel is
/// drawn where the square stands, right and bottom edges left out; its
/// depth is written back to the buffer attached to the target, and `d`
/// counts the 2 drawn.
#[test]
fn a_batch_draws_its_texture_on_the_device_surface_and_keeps_its_depth() {
    let (target, depth, texture) = (1, 2, 3);
    let mut buffers = BTreeMap::new();
    for (id, side) in [(target, 8), (depth, 8), (texture, 1)] {
        let picture = Buffer::sized_bits(side, side, false, 16).expect("a small picture");
        buffers.insert(id, picture);
    }
    buffers.get_mut(&depth).expect("made").pixels.fill(0xff);
    let green = 0x07e0_u16.to_le_bytes();
    buffers.get_mut(&texture).expect("made").pixels[..2].copy_from_slice(&green);
    let pictures = Pictures {
        buffers: RefCell::new(buffers),
        attached: (target, depth),
    };
    let scene = Scene::new(pictures);
    let (_, device) = scene.query(Some(target), &DEVICE.0).expect("the device");
    let (_, made) = scene
        .query(Some(texture), &IID_IDIRECT3DTEXTURE)
        .expect("a texture");
    let (mut viewport, mut buffer, mut handle) = (0, 0, 0);
    assert_eq!(scene.create_viewport(0, &mut viewport), D3D_OK);
    assert_eq!(scene.add_viewport(device, viewport), D3D_OK);
    let desc: BufferDesc = [0x14, 1, 0, 0x400, 0];
    assert_eq!(
        scene.create_execute_buffer(device, &desc, &mut buffer, 0),
        D3D_OK
    );
    assert_eq!(scene.get_handle(made, device, &mut handle), D3D_OK);

    let (near, one, half) = (0.25_f32.to_bits(), 1.0_f32.to_bits(), 0.5_f32.to_bits());
    let corner = |x: f32, y: f32| [x.to_bits(), y.to_bits(), near, one, !0, 0, half, half];
    let mut vertices: Vec<u32> = [(2.0, 2.0), (6.0, 2.0), (6.0, 6.0), (2.0, 6.0)]
        .into_iter()
        .flat_map(|(x, y)| corner(x, y))
        .collect();
    vertices.resize(6 * 8, 0);
    let mut program = instruction(D3DOP_PROCESSVERTICES, 16, &[&[2, 0x0002_0000, 4, 0]]);
    program.extend(instruction(
        D3DOP_STATERENDER,
        8,
        &[&[1, handle], &[21, 1], &[9, 1], &[22, 1]],
    ));
    program.extend(instruction(
        D3DOP_TRIANGLE,
        8,
        &[&[0x0003_0002, 4], &[0x0004_0002, 5]],
    ));
    program.extend(instruction(D3DOP_EXIT, 0, &[]));
    let vertex_bytes: Vec<u8> = vertices
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    scene
        .with_buffer(buffer, |bytes| {
            bytes[..vertex_bytes.len()].copy_from_slice(&vertex_bytes);
            bytes[vertex_bytes.len()..vertex_bytes.len() + program.len()].copy_from_slice(&program);
        })
        .expect("invariant: the buffer is live");
    let mut data: ExecuteData = [0; DATA_WORDS];
    data[0] = 0x30;
    data[2] = 6;
    data[3] = u32::try_from(vertex_bytes.len()).expect("a small offset");
    data[4] = u32::try_from(program.len()).expect("a small batch");
    assert_eq!(scene.set_execute_data(buffer, &data), D3D_OK);

    let mut answer = 0;
    let lines = debug_lines(|| answer = scene.execute(device, buffer, viewport, 2));
    assert_eq!(answer, D3D_OK);
    assert!(lines[1].contains(" t=2 d=2 s=4 "), "{}", lines[1]);
    let buffers = scene.lender().buffers.borrow();
    let (drawn, depths) = (&buffers[&target], &buffers[&depth]);
    for (x, y) in [(2, 2), (5, 2), (5, 5), (2, 5), (3, 4)] {
        assert_eq!(value(drawn, x, y), 0x07e0, "inside at {x}, {y}");
        assert_eq!(value(depths, x, y), 16384, "the depth at {x}, {y}");
    }
    for (x, y) in [(1, 1), (6, 2), (2, 6), (6, 6)] {
        assert_eq!(value(drawn, x, y), 0, "outside at {x}, {y}");
        assert_eq!(value(depths, x, y), 0xffff);
    }
    assert_eq!(
        value(&buffers[&texture], 0, 0),
        0x07e0,
        "the texture untouched"
    );
}

/// A surface of `side` by `side` from `desc`'s flags, caps and format: its id.
fn made(lent: &Lent, mut desc: Desc, side: u32) -> u32 {
    desc[DESC_SIZE] = DESC_BYTES;
    desc[DESC_HEIGHT] = side;
    desc[DESC_WIDTH] = side;
    let mut id = 0;
    assert_eq!(lent.create_surface(&desc, &mut id), DD_OK);
    id
}

/// A 1 by 1 texture of 1-5-5-5 as a 3D upload's code lays one (flags
/// `0x1007`, caps `0x1800`), its one pixel `value`: its id.
fn one_five(lent: &Lent, value: u16) -> u32 {
    let mut desc: Desc = [0; DESC_WORDS];
    desc[DESC_FLAGS] = 0x1007;
    desc[DESC_CAPS] = 0x1800;
    desc[DESC_FORMAT_SIZE] = FORMAT_BYTES;
    desc[DESC_FORMAT_FLAGS] = DDPF_RGB | DDPF_ALPHAPIXELS;
    desc[DESC_FORMAT_BITS] = 16;
    desc[DESC_FORMAT_RED..=DESC_FORMAT_ALPHA].copy_from_slice(&[0x7c00, 0x03e0, 0x001f, 0x8000]);
    let texture = made(lent, desc, 1);
    lent.with_surface(texture, |buffer| {
        buffer.pixels[..2].copy_from_slice(&value.to_le_bytes());
    })
    .expect("invariant: the surface is live");
    texture
}

/// One execute on `device` of `vertices` then `program`, in a fresh viewport
/// and buffer, as a caller's code writes one: its answer.
fn run(scene: &Scene<&'static Lent>, device: u32, vertices: &[u32], program: &[u8]) -> u32 {
    let (mut viewport, mut buffer) = (0, 0);
    assert_eq!(scene.create_viewport(0, &mut viewport), D3D_OK);
    assert_eq!(scene.add_viewport(device, viewport), D3D_OK);
    let desc: BufferDesc = [0x14, 1, 0, 0x400, 0];
    assert_eq!(
        scene.create_execute_buffer(device, &desc, &mut buffer, 0),
        D3D_OK
    );
    let vertex_bytes: Vec<u8> = vertices
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    scene
        .with_buffer(buffer, |bytes| {
            bytes[..vertex_bytes.len()].copy_from_slice(&vertex_bytes);
            bytes[vertex_bytes.len()..vertex_bytes.len() + program.len()].copy_from_slice(program);
        })
        .expect("invariant: the buffer is live");
    let mut data: ExecuteData = [0; DATA_WORDS];
    data[0] = 0x30;
    data[2] = u32::try_from(vertices.len() / 8).expect("a few vertices");
    data[3] = u32::try_from(vertex_bytes.len()).expect("a small offset");
    data[4] = u32::try_from(program.len()).expect("a small batch");
    assert_eq!(scene.set_execute_data(buffer, &data), D3D_OK);
    scene.execute(device, buffer, viewport, 2)
}

/// The reading of a 3D setup's code and a batch's, on a `DirectDraw`
/// stand-in's own surfaces at 16 bits: a depth buffer attached to the target
/// and cleared to `0xffff`, its left half then filled nearer, and two
/// 1-5-5-5 textures. A square at depth 0.25 in the opaque texture lands on
/// the right half alone, the left half's depth being nearer. A second
/// square over the right half, nearer still, in the see-through texture
/// under an alpha test, lands nowhere: its texel's alpha is 0. Read as 5-6-5
/// with no depth buffer, as before, both would land whole.
#[test]
fn a_batch_on_real_surfaces_is_depth_tested_and_reads_its_textures_alpha() {
    let (lent, com) = rig();
    assert_eq!(lent.set_display_mode(64, 32, 16), DD_OK);
    let target = surface(lent, 8, 8);
    let mut desc: Desc = [0; DESC_WORDS];
    desc[DESC_FLAGS] = 0x47;
    desc[DESC_Z_DEPTH] = 16;
    desc[DESC_CAPS] = DDSCAPS_ZBUFFER | DDSCAPS_SYSTEMMEMORY;
    let depth = made(lent, desc, 8);
    assert_eq!(lent.add_attached_surface(target, depth), DD_OK);
    let fill = DDBLT_DEPTHFILL | DDBLT_WAIT;
    assert_eq!(lent.blt(depth, None, (0, None), fill, 0xffff, 0), DD_OK);
    let nearer = Some([0, 0, 4, 8]);
    assert_eq!(lent.blt(depth, nearer, (0, None), fill, 0x2000, 0), DD_OK);
    let (opaque, clear) = (one_five(lent, 0x83e0), one_five(lent, 0x7c00));

    let scene = com.scene();
    let (_, device) = scene.query(Some(target), &DEVICE.0).expect("the device");
    let mut handles = [0; 2];
    for (texture, handle) in [opaque, clear].into_iter().zip(&mut handles) {
        let (_, made) = scene
            .query(Some(texture), &IID_IDIRECT3DTEXTURE)
            .expect("a texture");
        assert_eq!(scene.get_handle(made, device, handle), D3D_OK);
    }
    let (one, half) = (1.0_f32.to_bits(), 0.5_f32.to_bits());
    let square = |left: f32, z: f32| {
        [(left, 2.0), (6.0, 2.0), (6.0, 6.0), (left, 6.0)]
            .into_iter()
            .flat_map(move |(x, y): (f32, f32)| {
                [
                    x.to_bits(),
                    y.to_bits(),
                    z.to_bits(),
                    one,
                    !0,
                    0,
                    half,
                    half,
                ]
            })
    };
    let vertices: Vec<u32> = square(2.0, 0.25).chain(square(4.0, 0.125)).collect();
    let mut program = instruction(D3DOP_PROCESSVERTICES, 16, &[&[2, 0, 8, 0]]);
    let decal = [&[1, handles[0]][..], &[21, 1], &[9, 1], &[22, 1]];
    program.extend(instruction(D3DOP_STATERENDER, 8, &decal));
    let first = [&[0x0001_0000, 2][..], &[0x0002_0000, 3]];
    program.extend(instruction(D3DOP_TRIANGLE, 8, &first));
    let tested = [&[1, handles[1]][..], &[15, 1], &[25, 5], &[24, 0]];
    program.extend(instruction(D3DOP_STATERENDER, 8, &tested));
    let second = [&[0x0005_0004, 6][..], &[0x0006_0004, 7]];
    program.extend(instruction(D3DOP_TRIANGLE, 8, &second));
    program.extend(instruction(D3DOP_EXIT, 0, &[]));
    assert_eq!(run(scene, device, &vertices, &program), D3D_OK);

    let at = |surface: u32, x: u32, y: u32| {
        lent.with_surface(surface, |buffer| value(buffer, x, y))
            .expect("invariant: the surface is live")
    };
    for (x, y) in [(4, 2), (5, 5)] {
        assert_eq!(at(target, x, y), 0x07e0, "the opaque green at {x}, {y}");
        assert_eq!(at(depth, x, y), 16384, "its depth at {x}, {y}");
    }
    for (x, y) in [(2, 2), (3, 5)] {
        assert_eq!(at(target, x, y), 0, "behind the nearer half at {x}, {y}");
        assert_eq!(at(depth, x, y), 0x2000, "the nearer half's at {x}, {y}");
    }
    for (x, y) in [(7, 1), (6, 6)] {
        assert_eq!(at(target, x, y), 0, "outside at {x}, {y}");
        assert_eq!(at(depth, x, y), 0xffff, "the clear's at {x}, {y}");
    }
}
