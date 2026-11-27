// SPDX-License-Identifier: MIT
//! The portable part: one Direct3D object and what it makes, in a file's
//! 32-bit numbers over a `DirectDraw` stand-in's surfaces, lent by a
//! [`Lender`]. Every object is a number; no pointer crosses here but the
//! one a `Lock` hands out.
//!
//! Each method writes one `imp.call` line (`by=draw-3d`) and answers an
//! `HRESULT`, a `Release` its count; an `Execute` also writes one
//! `scene.execute` line, what its reading met. A device is made by a
//! surface's `QueryInterface` and draws on that surface; it keeps each render
//! state its executes set, as a device does across executes. Nothing is
//! drawn yet: the states and the tallies are what the drawing will read.
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::fmt;

use draw::easel::{Back, Buffer};
use draw::front::Windows;
use draw_surfaces::sdk::{
    DESC_BYTES, DESC_CAPS, DESC_FLAGS, DESC_FORMAT_BITS, DESC_FORMAT_BLUE, DESC_FORMAT_FLAGS,
    DESC_FORMAT_GREEN, DESC_FORMAT_RED, DESC_FORMAT_SIZE, DESC_SIZE, DESC_WORDS, Desc,
    FORMAT_BYTES,
};
use draw_surfaces::surfaces::Surfaces;

use crate::execute::{self, Ops, Tally};
use crate::sdk::{
    BUFFER_BYTES, BUFFER_CAPS, BUFFER_DATA, BUFFER_DESC_BYTES, BUFFER_FLAGS, BUFFER_SIZE,
    BufferDesc, CLASS_E_NOAGGREGATION, D3D_OK, D3DCOLOR_RGB, D3DDD_ALL, D3DDEB_BUFSIZE,
    D3DDEB_CAPS, D3DDEB_LPDATA, D3DDEBCAPS_SYSTEMMEMORY, D3DDEVCAPS_EXECUTESYSTEMMEMORY,
    D3DDEVCAPS_EXECUTEVIDEOMEMORY, D3DDEVCAPS_FLOATTLVERTEX, D3DDEVCAPS_TEXTURESYSTEMMEMORY,
    D3DDEVCAPS_TEXTUREVIDEOMEMORY, D3DDEVCAPS_TLVERTEXSYSTEMMEMORY, D3DDEVCAPS_TLVERTEXVIDEOMEMORY,
    D3DERR_EXECUTE_FAILED, D3DERR_EXECUTE_LOCKED, D3DERR_EXECUTE_NOT_LOCKED, D3DERR_INVALID_DEVICE,
    D3DERR_SCENE_IN_SCENE, D3DERR_SCENE_NOT_IN_SCENE, D3DERR_TEXTURE_LOAD_FAILED,
    D3DERR_VIEWPORTHASNODEVICE, D3DPBLENDCAPS_INVSRCALPHA, D3DPBLENDCAPS_ONE,
    D3DPBLENDCAPS_SRCALPHA, D3DPBLENDCAPS_ZERO, D3DPCMPCAPS_ALL, D3DPMISCCAPS_CULLNONE,
    D3DPRASTERCAPS_DITHER, D3DPRASTERCAPS_SUBPIXEL, D3DPRASTERCAPS_SUBPIXELX, D3DPRASTERCAPS_ZTEST,
    D3DPSHADECAPS_ALPHAFLATBLEND, D3DPSHADECAPS_ALPHAGOURAUDBLEND, D3DPSHADECAPS_COLORFLATRGB,
    D3DPSHADECAPS_COLORGOURAUDRGB, D3DPTADDRESSCAPS_CLAMP, D3DPTADDRESSCAPS_WRAP,
    D3DPTBLENDCAPS_COPY, D3DPTBLENDCAPS_DECAL, D3DPTBLENDCAPS_MODULATE,
    D3DPTBLENDCAPS_MODULATEALPHA, D3DPTEXTURECAPS_ALPHA, D3DPTEXTURECAPS_PERSPECTIVE,
    D3DPTEXTURECAPS_POW2, D3DPTEXTURECAPS_TRANSPARENCY, D3DPTFILTERCAPS_LINEAR,
    D3DPTFILTERCAPS_NEAREST, DATA_INSTRUCTION_LENGTH, DATA_INSTRUCTION_OFFSET, DATA_VERTEX_COUNT,
    DATA_VERTEX_OFFSET, DATA_WORDS, DDBD_16, DDERR_INVALIDPARAMS, DDERR_OUTOFMEMORY,
    DDERR_UNSUPPORTED, DDPF_ALPHAPIXELS, DDPF_RGB, DDSCAPS_TEXTURE, DDSD_CAPS, DDSD_PIXELFORMAT,
    DESC_FORMAT_ALPHA, DEVICE_BYTES, DEVICE_CAPS, DEVICE_CLIPPING, DEVICE_COLOR_MODEL,
    DEVICE_FLAGS, DEVICE_LIGHTING, DEVICE_LINE_CAPS, DEVICE_MAX_BUFFER, DEVICE_MAX_VERTICES,
    DEVICE_RENDER_DEPTH, DEVICE_SIZE, DEVICE_TRANSFORM, DEVICE_TRI_CAPS, DEVICE_WORDS,
    DEVICE_Z_DEPTH, DeviceDesc, ExecuteData, Guid, IID_IDIRECT3D, IID_IDIRECT3DHALDEVICE,
    IID_IDIRECT3DTEXTURE, PRIM_ALPHA_COMPARE, PRIM_BYTES, PRIM_DEST_BLEND, PRIM_MISC, PRIM_RASTER,
    PRIM_SHADE, PRIM_SOURCE_BLEND, PRIM_TEXTURE, PRIM_TEXTURE_ADDRESS, PRIM_TEXTURE_BLEND,
    PRIM_TEXTURE_FILTER, PRIM_Z_COMPARE, TLVERTEX_BYTES, VIEWPORT_BYTES, ViewportData,
};

/// The biggest execute buffer made, in bytes: 16 times the 64 KiB a caller
/// takes when a device names no limit.
const MOST_BYTES: u32 = 1 << 20;
/// The one device offered: its GUID, its description, its name.
pub const DEVICE: (Guid, &str, &str) = (IID_IDIRECT3DHALDEVICE, "draw-3d stand-in", "draw-3d");
/// The texture formats offered, 16 bits a pixel each, as `DDPIXELFORMAT`
/// flags then red, green, blue and alpha masks: 5-6-5, then 1-5-5-5 and
/// 4-4-4-4 with alpha. A surface here is the screen's depth, 16 bits at the
/// modes these serve.
pub const FORMATS: [[u32; 5]; 3] = [
    [DDPF_RGB, 0xf800, 0x07e0, 0x001f, 0],
    [DDPF_RGB | DDPF_ALPHAPIXELS, 0x7c00, 0x03e0, 0x001f, 0x8000],
    [DDPF_RGB | DDPF_ALPHAPIXELS, 0x0f00, 0x00f0, 0x000f, 0xf000],
];

/// The interfaces, by kind: each one's SDK name.
pub const NAMES: [&str; 5] = [
    "IDirect3D",
    "IDirect3DDevice",
    "IDirect3DViewport",
    "IDirect3DExecuteBuffer",
    "IDirect3DTexture",
];
pub const DIRECT3D: u8 = 0;
pub const DEVICE_KIND: u8 = 1;
pub const VIEWPORT: u8 = 2;
pub const BUFFER: u8 = 3;
pub const TEXTURE: u8 = 4;

/// What a [`Scene`] asks of the `DirectDraw` stand-in whose surfaces its
/// devices and textures are.
pub trait Lender {
    /// Surface `surface`'s pixels lent to `run`; `None` for no such.
    fn lend<T>(&self, surface: u32, run: impl FnOnce(&mut Buffer) -> T) -> Option<T>;
    /// Writes one line around whatever the target must keep across it.
    fn quiet(&self, line: impl FnOnce()) {
        line();
    }
}

impl<T: Lender> Lender for &T {
    fn lend<U>(&self, surface: u32, run: impl FnOnce(&mut Buffer) -> U) -> Option<U> {
        (**self).lend(surface, run)
    }

    fn quiet(&self, line: impl FnOnce()) {
        (**self).quiet(line);
    }
}

impl<B: Back, W: Windows> Lender for Surfaces<'_, B, W> {
    fn lend<T>(&self, surface: u32, run: impl FnOnce(&mut Buffer) -> T) -> Option<T> {
        self.with_surface(surface, run)
    }

    fn quiet(&self, line: impl FnOnce()) {
        Surfaces::quiet(self, line);
    }
}

/// Numbers as the line shows them, comma-joined: empty for none.
struct Numbers<'a>(&'a [u32]);

impl fmt::Display for Numbers<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, number) in self.0.iter().enumerate() {
            if at > 0 {
                f.write_str(",")?;
            }
            write!(f, "{}", oxide_trace::__shown!(*number))?;
        }
        Ok(())
    }
}

/// A GUID as the line shows it: its 4 words.
fn guid_words(guid: &Guid) -> [u32; 4] {
    let mut words = [0; 4];
    for (word, bytes) in words.iter_mut().zip(guid.chunks_exact(4)) {
        *word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    words
}

/// `words` as the bytes they lie in.
#[expect(
    unsafe_code,
    reason = "an execute buffer's words read as its bytes, one view of one memory"
)]
fn as_bytes(words: &mut [u32]) -> &mut [u8] {
    let length = words.len() * 4;
    // SAFETY: `words` is `length` bytes, aligned for the `u8` view, which any
    // bytes are valid for, and the view borrows `words` for its life alone.
    unsafe { core::slice::from_raw_parts_mut(words.as_mut_ptr().cast::<u8>(), length) }
}

/// The description the one device answers, the same as its hardware's and
/// its emulation's: what the drawing to come will do. 16-bit targets and
/// depths, transformed and lit vertices only (`D3DTLVERTEX`), no lights, no
/// clipping, lines and points not drawn; triangles flat or Gouraud, with a
/// depth test of every comparison, textures perspective-correct, nearest or
/// linear, wrapped or clamped, decal, modulate or copy, alpha by a test or
/// one blend, source alpha over its inverse.
#[must_use]
pub fn device_desc() -> DeviceDesc {
    let mut desc = [0; DEVICE_WORDS];
    desc[DEVICE_SIZE] = DEVICE_BYTES;
    desc[DEVICE_FLAGS] = D3DDD_ALL;
    desc[DEVICE_COLOR_MODEL] = D3DCOLOR_RGB;
    desc[DEVICE_CAPS] = D3DDEVCAPS_FLOATTLVERTEX
        | D3DDEVCAPS_EXECUTESYSTEMMEMORY
        | D3DDEVCAPS_EXECUTEVIDEOMEMORY
        | D3DDEVCAPS_TLVERTEXSYSTEMMEMORY
        | D3DDEVCAPS_TLVERTEXVIDEOMEMORY
        | D3DDEVCAPS_TEXTURESYSTEMMEMORY
        | D3DDEVCAPS_TEXTUREVIDEOMEMORY;
    desc[DEVICE_TRANSFORM] = 8;
    desc[DEVICE_CLIPPING] = 0;
    desc[DEVICE_LIGHTING] = 16;
    desc[DEVICE_LINE_CAPS] = PRIM_BYTES;
    let tri = DEVICE_TRI_CAPS;
    desc[tri] = PRIM_BYTES;
    desc[tri + PRIM_MISC] = D3DPMISCCAPS_CULLNONE;
    desc[tri + PRIM_RASTER] = D3DPRASTERCAPS_DITHER
        | D3DPRASTERCAPS_ZTEST
        | D3DPRASTERCAPS_SUBPIXEL
        | D3DPRASTERCAPS_SUBPIXELX;
    desc[tri + PRIM_Z_COMPARE] = D3DPCMPCAPS_ALL;
    let blends =
        D3DPBLENDCAPS_ZERO | D3DPBLENDCAPS_ONE | D3DPBLENDCAPS_SRCALPHA | D3DPBLENDCAPS_INVSRCALPHA;
    desc[tri + PRIM_SOURCE_BLEND] = blends;
    desc[tri + PRIM_DEST_BLEND] = blends;
    desc[tri + PRIM_ALPHA_COMPARE] = D3DPCMPCAPS_ALL;
    desc[tri + PRIM_SHADE] = D3DPSHADECAPS_COLORFLATRGB
        | D3DPSHADECAPS_COLORGOURAUDRGB
        | D3DPSHADECAPS_ALPHAFLATBLEND
        | D3DPSHADECAPS_ALPHAGOURAUDBLEND;
    desc[tri + PRIM_TEXTURE] = D3DPTEXTURECAPS_PERSPECTIVE
        | D3DPTEXTURECAPS_POW2
        | D3DPTEXTURECAPS_ALPHA
        | D3DPTEXTURECAPS_TRANSPARENCY;
    desc[tri + PRIM_TEXTURE_FILTER] = D3DPTFILTERCAPS_NEAREST | D3DPTFILTERCAPS_LINEAR;
    desc[tri + PRIM_TEXTURE_BLEND] = D3DPTBLENDCAPS_DECAL
        | D3DPTBLENDCAPS_MODULATE
        | D3DPTBLENDCAPS_MODULATEALPHA
        | D3DPTBLENDCAPS_COPY;
    desc[tri + PRIM_TEXTURE_ADDRESS] = D3DPTADDRESSCAPS_WRAP | D3DPTADDRESSCAPS_CLAMP;
    desc[DEVICE_RENDER_DEPTH] = DDBD_16;
    desc[DEVICE_Z_DEPTH] = DDBD_16;
    desc[DEVICE_MAX_BUFFER] = 0;
    desc[DEVICE_MAX_VERTICES] = 0xffff;
    desc
}

/// The emulation's description handed beside a hardware device's: its size
/// alone, as a caller that tells hardware by its colour model reads it.
#[must_use]
pub fn emulation_desc() -> DeviceDesc {
    let mut desc = [0; DEVICE_WORDS];
    desc[DEVICE_SIZE] = DEVICE_BYTES;
    desc
}

/// [`FORMATS`]' `at`th as the `DDSURFACEDESC` a texture format's callback
/// is handed; `None` past the last.
#[must_use]
pub fn format_desc(at: usize) -> Option<Desc> {
    let [flags, red, green, blue, alpha] = *FORMATS.get(at)?;
    let mut desc = [0; DESC_WORDS];
    desc[DESC_SIZE] = DESC_BYTES;
    desc[DESC_FLAGS] = DDSD_CAPS | DDSD_PIXELFORMAT;
    desc[DESC_CAPS] = DDSCAPS_TEXTURE;
    desc[DESC_FORMAT_SIZE] = FORMAT_BYTES;
    desc[DESC_FORMAT_FLAGS] = flags;
    desc[DESC_FORMAT_BITS] = 16;
    desc[DESC_FORMAT_RED] = red;
    desc[DESC_FORMAT_GREEN] = green;
    desc[DESC_FORMAT_BLUE] = blue;
    desc[DESC_FORMAT_ALPHA] = alpha;
    Some(desc)
}

struct Device {
    surface: u32,
    refs: u32,
    in_scene: bool,
    viewports: Vec<u32>,
    /// Each render state an execute set, by its number: the last value.
    states: BTreeMap<u32, u32>,
}

struct Viewport {
    refs: u32,
    /// The device that added it; 0 for none yet.
    device: u32,
    data: Option<ViewportData>,
}

struct Commands {
    refs: u32,
    /// Its bytes, held as words so a caller's 32-bit writes are aligned.
    words: Vec<u32>,
    bytes: u32,
    locked: bool,
    data: ExecuteData,
}

struct Texture {
    refs: u32,
    surface: u32,
}

struct State {
    next: u32,
    /// The Direct3D object's count; 0 before the first asking.
    direct3d: u32,
    devices: BTreeMap<u32, Device>,
    viewports: BTreeMap<u32, Viewport>,
    buffers: BTreeMap<u32, Commands>,
    textures: BTreeMap<u32, Texture>,
}

impl State {
    fn id(&mut self) -> u32 {
        let id = self.next;
        self.next += 1;
        id
    }
}

/// One count off `refs`: the count left.
fn drop_one(refs: &mut u32) -> u32 {
    *refs = refs.saturating_sub(1);
    *refs
}

/// One program's Direct3D object and what it made, over its `DirectDraw`
/// stand-in's surfaces.
pub struct Scene<L> {
    lender: L,
    state: RefCell<State>,
}

impl<L: Lender> Scene<L> {
    #[must_use]
    pub const fn new(lender: L) -> Self {
        Self {
            lender,
            state: RefCell::new(State {
                next: 1,
                direct3d: 0,
                devices: BTreeMap::new(),
                viewports: BTreeMap::new(),
                buffers: BTreeMap::new(),
                textures: BTreeMap::new(),
            }),
        }
    }

    #[must_use]
    pub const fn lender(&self) -> &L {
        &self.lender
    }

    /// Writes the call's one line: `a` when it takes numbers, `o` only when
    /// it wrote.
    fn line(&self, call: &str, arguments: &[u32], wrote: &[u32], answer: u32) {
        let (a, o) = (Numbers(arguments), Numbers(wrote));
        let v = oxide_trace::__shown!(answer);
        self.lender
            .quiet(|| match (arguments.is_empty(), wrote.is_empty()) {
                (true, true) => log::debug!(c = call, v:% = v, by = "draw-3d"; "imp.call"),
                (true, false) => {
                    log::debug!(c = call, o:% = o, v:% = v, by = "draw-3d"; "imp.call");
                }
                (false, true) => {
                    log::debug!(c = call, a:% = a, v:% = v, by = "draw-3d"; "imp.call");
                }
                (false, false) => {
                    log::debug!(c = call, a:% = a, o:% = o, v:% = v, by = "draw-3d"; "imp.call");
                }
            });
    }

    /// The answer of a slot with no front: `DDERR_UNSUPPORTED`, one
    /// `scene.absent` line.
    #[must_use]
    pub fn absent(&self, interface: &str, slot: u32) -> u32 {
        let i = oxide_trace::__shown!(slot);
        self.lender
            .quiet(|| log::debug!(c = interface, i:% = i; "scene.absent"));
        DDERR_UNSUPPORTED
    }

    /// A `QueryInterface` a `DirectDraw` stand-in hands on, of its object
    /// (`surface` `None`) or of a surface: the kind made and its id for
    /// `IID_IDirect3D` of the object, the one device's GUID or
    /// `IID_IDirect3DTexture` of a surface, each answering `D3D_OK`, the
    /// object's count up one; `None`, and no line, for any other.
    pub fn query(&self, surface: Option<u32>, iid: &Guid) -> Option<(u8, u32)> {
        let made = {
            let state = &mut *self.state.borrow_mut();
            match surface {
                None if *iid == IID_IDIRECT3D => {
                    state.direct3d += 1;
                    (DIRECT3D, 0)
                }
                Some(surface) if *iid == DEVICE.0 => {
                    let kept = state.devices.iter_mut().find(|(_, d)| d.surface == surface);
                    if let Some((&id, device)) = kept {
                        device.refs += 1;
                        (DEVICE_KIND, id)
                    } else {
                        let id = state.id();
                        let device = Device {
                            surface,
                            refs: 1,
                            in_scene: false,
                            viewports: Vec::new(),
                            states: BTreeMap::new(),
                        };
                        state.devices.insert(id, device);
                        (DEVICE_KIND, id)
                    }
                }
                Some(surface) if *iid == IID_IDIRECT3DTEXTURE => {
                    let kept = state
                        .textures
                        .iter_mut()
                        .find(|(_, t)| t.surface == surface);
                    if let Some((&id, texture)) = kept {
                        texture.refs += 1;
                        (TEXTURE, id)
                    } else {
                        let id = state.id();
                        state.textures.insert(id, Texture { refs: 1, surface });
                        (TEXTURE, id)
                    }
                }
                _ => return None,
            }
        };
        let [a, b, c, d] = guid_words(iid);
        match surface {
            None => self.line(
                "IDirectDraw::QueryInterface",
                &[a, b, c, d],
                &[made.1],
                D3D_OK,
            ),
            Some(surface) => self.line(
                "IDirectDrawSurface::QueryInterface",
                &[surface, a, b, c, d],
                &[made.1],
                D3D_OK,
            ),
        }
        Some(made)
    }

    /// `kind`'s `Release`: the count left; at 0 the object goes, and with an
    /// execute buffer its bytes. A kind or id not made answers 0.
    #[must_use]
    pub fn release(&self, kind: u8, id: u32) -> u32 {
        let left = {
            let state = &mut *self.state.borrow_mut();
            match kind {
                DIRECT3D => drop_one(&mut state.direct3d),
                DEVICE_KIND => release_in(&mut state.devices, id, |d| &mut d.refs),
                VIEWPORT => release_in(&mut state.viewports, id, |v| &mut v.refs),
                BUFFER => release_in(&mut state.buffers, id, |b| &mut b.refs),
                TEXTURE => release_in(&mut state.textures, id, |t| &mut t.refs),
                _ => 0,
            }
        };
        let call = match kind {
            DIRECT3D => "IDirect3D::Release",
            DEVICE_KIND => "IDirect3DDevice::Release",
            VIEWPORT => "IDirect3DViewport::Release",
            BUFFER => "IDirect3DExecuteBuffer::Release",
            _ => "IDirect3DTexture::Release",
        };
        self.line(call, &[], &[], left);
        left
    }

    /// `EnumDevices`' line, once its callback has been handed `handed`
    /// devices: `D3D_OK`; `DDERR_INVALIDPARAMS` for no callback, `None`.
    #[must_use]
    pub fn enum_devices(&self, handed: Option<u32>) -> u32 {
        self.enumerated("IDirect3D::EnumDevices", handed)
    }

    fn enumerated(&self, call: &str, handed: Option<u32>) -> u32 {
        let answer = handed.map_or(DDERR_INVALIDPARAMS, |_| D3D_OK);
        let wrote = handed.as_slice();
        self.line(call, &[], wrote, answer);
        answer
    }

    /// `CreateViewport`: `D3D_OK` and `out` the new viewport;
    /// `CLASS_E_NOAGGREGATION` for an `outer` that is not null.
    pub fn create_viewport(&self, outer: u32, out: &mut u32) -> u32 {
        let answer = if outer == 0 {
            let state = &mut *self.state.borrow_mut();
            *out = state.id();
            let viewport = Viewport {
                refs: 1,
                device: 0,
                data: None,
            };
            state.viewports.insert(*out, viewport);
            D3D_OK
        } else {
            CLASS_E_NOAGGREGATION
        };
        let wrote = if answer == D3D_OK { &[*out][..] } else { &[] };
        self.line("IDirect3D::CreateViewport", &[outer], wrote, answer);
        answer
    }

    /// `SetViewport`: `D3D_OK`, the record kept; `DDERR_INVALIDPARAMS` for a
    /// `dwSize` not `0x2c`, `D3DERR_VIEWPORTHASNODEVICE` before a device
    /// added it.
    #[must_use]
    pub fn set_viewport(&self, viewport: u32, data: &ViewportData) -> u32 {
        let answer = {
            let state = &mut *self.state.borrow_mut();
            match state.viewports.get_mut(&viewport) {
                _ if data[0] != VIEWPORT_BYTES => DDERR_INVALIDPARAMS,
                None => DDERR_INVALIDPARAMS,
                Some(kept) if kept.device == 0 => D3DERR_VIEWPORTHASNODEVICE,
                Some(kept) => {
                    kept.data = Some(*data);
                    D3D_OK
                }
            }
        };
        self.line("IDirect3DViewport::SetViewport", data, &[], answer);
        answer
    }

    /// `AddViewport`: `D3D_OK`, the viewport the device's; its count is not
    /// raised. `DDERR_INVALIDPARAMS` for no such viewport.
    #[must_use]
    pub fn add_viewport(&self, device: u32, viewport: u32) -> u32 {
        let answer = {
            let state = &mut *self.state.borrow_mut();
            match (
                state.devices.get_mut(&device),
                state.viewports.get_mut(&viewport),
            ) {
                (Some(device_kept), Some(viewport_kept)) => {
                    viewport_kept.device = device;
                    if !device_kept.viewports.contains(&viewport) {
                        device_kept.viewports.push(viewport);
                    }
                    D3D_OK
                }
                _ => DDERR_INVALIDPARAMS,
            }
        };
        self.line("IDirect3DDevice::AddViewport", &[viewport], &[], answer);
        answer
    }

    /// `EnumTextureFormats`' line, once its callback has been handed
    /// `handed` formats: `D3D_OK`; `DDERR_INVALIDPARAMS` for no callback,
    /// `None`.
    #[must_use]
    pub fn enum_texture_formats(&self, handed: Option<u32>) -> u32 {
        self.enumerated("IDirect3DDevice::EnumTextureFormats", handed)
    }

    /// `CreateExecuteBuffer`: `D3D_OK` and `out` a new buffer of the
    /// description's `dwBufferSize`, all 0. `DDERR_INVALIDPARAMS` for a
    /// description short of `0x14` bytes, without `D3DDEB_BUFSIZE`, or of no
    /// bytes; `DDERR_OUTOFMEMORY` past 1 MiB; `CLASS_E_NOAGGREGATION` for an
    /// `outer` that is not null. Its caps are not read: every buffer is the
    /// host's memory.
    pub fn create_execute_buffer(
        &self,
        device: u32,
        desc: &BufferDesc,
        out: &mut u32,
        outer: u32,
    ) -> u32 {
        let bytes = desc[BUFFER_BYTES];
        let answer = {
            let state = &mut *self.state.borrow_mut();
            if !state.devices.contains_key(&device) {
                D3DERR_INVALID_DEVICE
            } else if outer != 0 {
                CLASS_E_NOAGGREGATION
            } else if desc[BUFFER_SIZE] < BUFFER_DESC_BYTES
                || desc[BUFFER_FLAGS] & D3DDEB_BUFSIZE == 0
                || bytes == 0
            {
                DDERR_INVALIDPARAMS
            } else if bytes > MOST_BYTES {
                DDERR_OUTOFMEMORY
            } else {
                *out = state.id();
                let words = vec![0; bytes.div_ceil(4) as usize];
                let commands = Commands {
                    refs: 1,
                    words,
                    bytes,
                    locked: false,
                    data: [0; DATA_WORDS],
                };
                state.buffers.insert(*out, commands);
                D3D_OK
            }
        };
        let shown = [
            desc[BUFFER_SIZE],
            desc[BUFFER_FLAGS],
            desc[BUFFER_CAPS],
            bytes,
        ];
        let wrote = if answer == D3D_OK { &[*out][..] } else { &[] };
        self.line(
            "IDirect3DDevice::CreateExecuteBuffer",
            &shown,
            wrote,
            answer,
        );
        answer
    }

    /// `Lock`: `D3D_OK`, the description's flags, caps, size and `lpData`
    /// written, its `dwSize` kept. `D3DERR_EXECUTE_LOCKED` when locked,
    /// `DDERR_INVALIDPARAMS` for a `dwSize` short of `0x14`. On a 64-bit
    /// host `lpData` is not the address, a 32-bit word being too small: a
    /// host test writes by [`Self::with_buffer`].
    pub fn lock(&self, buffer: u32, desc: &mut BufferDesc) -> u32 {
        let answer = {
            let state = &mut *self.state.borrow_mut();
            match state.buffers.get_mut(&buffer) {
                None => DDERR_INVALIDPARAMS,
                Some(_) if desc[BUFFER_SIZE] < BUFFER_DESC_BYTES => DDERR_INVALIDPARAMS,
                Some(kept) if kept.locked => D3DERR_EXECUTE_LOCKED,
                Some(kept) => {
                    kept.locked = true;
                    desc[BUFFER_FLAGS] = D3DDEB_BUFSIZE | D3DDEB_CAPS | D3DDEB_LPDATA;
                    desc[BUFFER_CAPS] = D3DDEBCAPS_SYSTEMMEMORY;
                    desc[BUFFER_BYTES] = kept.bytes;
                    let address = kept.words.as_mut_ptr().addr();
                    desc[BUFFER_DATA] = u32::try_from(address).unwrap_or(0);
                    D3D_OK
                }
            }
        };
        let wrote = if answer == D3D_OK {
            &[desc[BUFFER_BYTES]][..]
        } else {
            &[]
        };
        self.line("IDirect3DExecuteBuffer::Lock", &[], wrote, answer);
        answer
    }

    /// `Unlock`: `D3D_OK`; `D3DERR_EXECUTE_NOT_LOCKED` when not locked.
    #[must_use]
    pub fn unlock(&self, buffer: u32) -> u32 {
        let answer = {
            let state = &mut *self.state.borrow_mut();
            match state.buffers.get_mut(&buffer) {
                Some(kept) if kept.locked => {
                    kept.locked = false;
                    D3D_OK
                }
                Some(_) => D3DERR_EXECUTE_NOT_LOCKED,
                None => DDERR_INVALIDPARAMS,
            }
        };
        self.line("IDirect3DExecuteBuffer::Unlock", &[], &[], answer);
        answer
    }

    /// `SetExecuteData`: `D3D_OK`, the record kept whole. Its `dwSize` is
    /// not read: [`Self::execute`] reads the 4 words that place the
    /// vertices and the instructions.
    #[must_use]
    pub fn set_execute_data(&self, buffer: u32, data: &ExecuteData) -> u32 {
        let answer = {
            let state = &mut *self.state.borrow_mut();
            state
                .buffers
                .get_mut(&buffer)
                .map_or(DDERR_INVALIDPARAMS, |kept| {
                    kept.data = *data;
                    D3D_OK
                })
        };
        self.line(
            "IDirect3DExecuteBuffer::SetExecuteData",
            &data[..=DATA_INSTRUCTION_LENGTH],
            &[],
            answer,
        );
        answer
    }

    /// `Execute`: reads the buffer's instructions where its execute data
    /// places them, the device keeping each render state they set, and
    /// answers `D3D_OK` with one `scene.execute` line of what the reading
    /// met. `D3DERR_EXECUTE_LOCKED` for a locked buffer;
    /// `D3DERR_EXECUTE_FAILED`, nothing read, when the data places the
    /// vertices or the instructions past the buffer's end;
    /// `DDERR_INVALIDPARAMS` for no such buffer or viewport. `flags`
    /// (`D3DEXECUTE_CLIPPED` or `UNCLIPPED`) is shown and not read: no
    /// vertex is clipped here.
    #[must_use]
    pub fn execute(&self, device: u32, buffer: u32, viewport: u32, flags: u32) -> u32 {
        let (answer, tally) = {
            let state = &mut *self.state.borrow_mut();
            let found = (
                state.devices.get_mut(&device),
                state.buffers.get_mut(&buffer),
                state.viewports.contains_key(&viewport),
            );
            match found {
                (Some(device_kept), Some(kept), true) => run(device_kept, kept),
                (None, _, _) => (D3DERR_INVALID_DEVICE, None),
                _ => (DDERR_INVALIDPARAMS, None),
            }
        };
        self.line("IDirect3DDevice::Execute", &[flags], &[], answer);
        if let Some(tally) = tally {
            self.tally(&tally);
        }
        answer
    }

    /// The `scene.execute` line of one reading.
    fn tally(&self, tally: &Tally) {
        let ops = Ops(&tally.ops);
        let (v, i) = (
            oxide_trace::__shown!(tally.vertices),
            oxide_trace::__shown!(tally.read),
        );
        let (t, s) = (
            oxide_trace::__shown!(tally.triangles),
            oxide_trace::__shown!(tally.states),
        );
        let stop = tally.stop;
        self.lender.quiet(|| {
            log::debug!(v:% = v, i:% = i, ops:% = ops, t:% = t, s:% = s, stop:% = stop; "scene.execute");
        });
    }

    /// `BeginScene`: `D3D_OK`; `D3DERR_SCENE_IN_SCENE` inside one.
    #[must_use]
    pub fn begin_scene(&self, device: u32) -> u32 {
        self.scene(device, true, "IDirect3DDevice::BeginScene")
    }

    /// `EndScene`: `D3D_OK`; `D3DERR_SCENE_NOT_IN_SCENE` outside one.
    #[must_use]
    pub fn end_scene(&self, device: u32) -> u32 {
        self.scene(device, false, "IDirect3DDevice::EndScene")
    }

    fn scene(&self, device: u32, begin: bool, call: &str) -> u32 {
        let answer = {
            let state = &mut *self.state.borrow_mut();
            match state.devices.get_mut(&device) {
                Some(kept) if kept.in_scene == begin => {
                    if begin {
                        D3DERR_SCENE_IN_SCENE
                    } else {
                        D3DERR_SCENE_NOT_IN_SCENE
                    }
                }
                Some(kept) => {
                    kept.in_scene = begin;
                    D3D_OK
                }
                None => D3DERR_INVALID_DEVICE,
            }
        };
        self.line(call, &[], &[], answer);
        answer
    }

    /// `GetHandle`: `D3D_OK` and `out` the texture's handle, its id, the
    /// same for every device. `DDERR_INVALIDPARAMS` for no such device.
    pub fn get_handle(&self, texture: u32, device: u32, out: &mut u32) -> u32 {
        let answer = {
            let state = self.state.borrow();
            if state.devices.contains_key(&device) && state.textures.contains_key(&texture) {
                *out = texture;
                D3D_OK
            } else {
                DDERR_INVALIDPARAMS
            }
        };
        let wrote = if answer == D3D_OK { &[*out][..] } else { &[] };
        self.line("IDirect3DTexture::GetHandle", &[device], wrote, answer);
        answer
    }

    /// `Load`: `D3D_OK`, the texture `from`'s surface's pixels copied onto
    /// this texture's surface; `D3DERR_TEXTURE_LOAD_FAILED` when the two
    /// differ in size or depth, `DDERR_INVALIDPARAMS` for no such texture.
    #[must_use]
    pub fn load(&self, texture: u32, from: u32) -> u32 {
        let surfaces = {
            let state = self.state.borrow();
            let surface = |id: u32| state.textures.get(&id).map(|kept| kept.surface);
            surface(texture).zip(surface(from))
        };
        let answer = surfaces.map_or(DDERR_INVALIDPARAMS, |(to, source)| {
            let read = |buffer: &mut Buffer| {
                let shape = (buffer.width, buffer.height, buffer.bits, buffer.pitch);
                (shape, buffer.pixels.clone())
            };
            let copied = self.lender.lend(source, read).and_then(|(shape, pixels)| {
                self.lender.lend(to, |buffer| {
                    let same = shape == (buffer.width, buffer.height, buffer.bits, buffer.pitch);
                    let same = same && buffer.pixels.len() == pixels.len();
                    if same {
                        buffer.pixels.copy_from_slice(&pixels);
                    }
                    same
                })
            });
            if copied == Some(true) {
                D3D_OK
            } else {
                D3DERR_TEXTURE_LOAD_FAILED
            }
        });
        self.line("IDirect3DTexture::Load", &[from], &[], answer);
        answer
    }

    /// The execute buffer's bytes lent to `run`, as a program's writes
    /// through `lpData` reach them; `None` for no such buffer.
    pub fn with_buffer<T>(&self, buffer: u32, run: impl FnOnce(&mut [u8]) -> T) -> Option<T> {
        let state = &mut *self.state.borrow_mut();
        let kept = state.buffers.get_mut(&buffer)?;
        let bytes = kept.bytes as usize;
        Some(run(&mut as_bytes(&mut kept.words)[..bytes]))
    }

    /// The render state `number` the device's executes last set; `None`
    /// for one never set or no such device.
    #[must_use]
    pub fn render_state(&self, device: u32, number: u32) -> Option<u32> {
        let state = self.state.borrow();
        state.devices.get(&device)?.states.get(&number).copied()
    }

    /// The surface a device or a texture draws on or is; `None` for no such.
    #[must_use]
    pub fn surface_of(&self, kind: u8, id: u32) -> Option<u32> {
        let state = self.state.borrow();
        match kind {
            DEVICE_KIND => state.devices.get(&id).map(|kept| kept.surface),
            TEXTURE => state.textures.get(&id).map(|kept| kept.surface),
            _ => None,
        }
    }
}

/// One count off `id`'s in `made`, which goes at 0: the count left, 0 for
/// no such.
fn release_in<T>(made: &mut BTreeMap<u32, T>, id: u32, refs: impl Fn(&mut T) -> &mut u32) -> u32 {
    let Some(kept) = made.get_mut(&id) else {
        return 0;
    };
    let left = drop_one(refs(kept));
    if left == 0 {
        made.remove(&id);
    }
    left
}

/// One execute's reading: the answer, and the tally when it read.
fn run(device: &mut Device, kept: &mut Commands) -> (u32, Option<Tally>) {
    if kept.locked {
        return (D3DERR_EXECUTE_LOCKED, None);
    }
    let place = |at: usize| usize::try_from(kept.data[at]).ok();
    let vertices = place(DATA_VERTEX_COUNT)
        .and_then(|count| count.checked_mul(TLVERTEX_BYTES as usize))
        .zip(place(DATA_VERTEX_OFFSET))
        .and_then(|(length, start)| start.checked_add(length));
    let start = place(DATA_INSTRUCTION_OFFSET);
    let end = start
        .zip(place(DATA_INSTRUCTION_LENGTH))
        .and_then(|(start, length)| start.checked_add(length));
    let bytes = kept.bytes as usize;
    let within = |end: Option<usize>| end.filter(|end| *end <= bytes);
    let (Some(_), Some(start), Some(end)) = (within(vertices), start, within(end)) else {
        return (D3DERR_EXECUTE_FAILED, None);
    };
    let instructions = &as_bytes(&mut kept.words)[start..end];
    let states = &mut device.states;
    let tally = execute::read(instructions, |number, value| {
        states.insert(number, value);
    });
    (D3D_OK, Some(tally))
}
