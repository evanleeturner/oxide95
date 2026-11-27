// SPDX-License-Identifier: MIT
//! `ddraw.h`'s numbers, the SDK's names kept, and where a description's fields
//! lie, by 32-bit word.

pub const DD_OK: u32 = 0;
/// `MAKE_DDHRESULT(10)`: a surface onto itself, or one this crate attaches
/// to nothing, any but a depth buffer.
pub const DDERR_CANNOTATTACHSURFACE: u32 = 0x8876_000a;
/// `MAKE_DDHRESULT(20)`: a part asked of a surface it is not on, or of none.
pub const DDERR_CANNOTDETACHSURFACE: u32 = 0x8876_0014;
/// `MAKE_DDHRESULT(620)`: a surface's context asked for again before its
/// `ReleaseDC`.
pub const DDERR_DCALREADYCREATED: u32 = 0x8876_026c;
/// `MAKE_DDHRESULT(120)`.
pub const DDERR_INVALIDMODE: u32 = 0x8876_0078;
/// `MAKE_DDHRESULT(130)`.
pub const DDERR_INVALIDOBJECT: u32 = 0x8876_0082;
/// `MAKE_DDHRESULT(145)`: Wine's answer for a format it does not know,
/// here any a surface does not keep.
pub const DDERR_INVALIDPIXELFORMAT: u32 = 0x8876_0091;
/// `E_INVALIDARG`.
pub const DDERR_INVALIDPARAMS: u32 = 0x8007_0057;
/// `MAKE_DDHRESULT(582)`.
pub const DDERR_NOTFLIPPABLE: u32 = 0x8876_0246;
/// `MAKE_DDHRESULT(255)`.
pub const DDERR_NOTFOUND: u32 = 0x8876_00ff;
/// `E_OUTOFMEMORY`.
pub const DDERR_OUTOFMEMORY: u32 = 0x8007_000e;
/// `MAKE_DDHRESULT(410)`: a depth buffer already on a surface, attached again.
pub const DDERR_SURFACEALREADYATTACHED: u32 = 0x8876_019a;
/// `MAKE_DDHRESULT(450)`: never answered here, nothing being lost; a caller
/// compares `IsLost`'s answer with it.
pub const DDERR_SURFACELOST: u32 = 0x8876_01c2;
/// `E_NOTIMPL`.
pub const DDERR_UNSUPPORTED: u32 = 0x8000_4001;
/// `E_NOINTERFACE`: a `QueryInterface` for an interface no stand-in serves.
pub const E_NOINTERFACE: u32 = 0x8000_4002;

pub const DDBLT_COLORFILL: u32 = 0x400;
/// A depth buffer filled with the `DDBLTFX`'s `dwFillDepth`.
pub const DDBLT_DEPTHFILL: u32 = 0x0200_0000;
/// A `Blt` by the raster operation in its `DDBLTFX`'s `dwROP`.
pub const DDBLT_ROP: u32 = 0x2_0000;
/// The raster operation that copies the source unchanged, the one `Blt`
/// performs.
pub const SRCCOPY: u32 = 0x00cc_0020;
/// `SetCooperativeLevel`'s two flags a level holds both of to take the
/// screen.
pub const DDSCL_FULLSCREEN: u32 = 0x1;
pub const DDSCL_EXCLUSIVE: u32 = 0x10;
pub const DDBLT_WAIT: u32 = 0x0100_0000;
pub const DDBLTFAST_WAIT: u32 = 0x10;
pub const DDPCAPS_8BIT: u32 = 0x4;
/// The format's `dwRGBAlphaBitMask` holds its alpha.
pub const DDPF_ALPHAPIXELS: u32 = 0x1;
pub const DDPF_PALETTEINDEXED8: u32 = 0x20;
pub const DDPF_RGB: u32 = 0x40;

pub const DDSCAPS_BACKBUFFER: u32 = 0x4;
pub const DDSCAPS_COMPLEX: u32 = 0x8;
pub const DDSCAPS_FLIP: u32 = 0x10;
pub const DDSCAPS_FRONTBUFFER: u32 = 0x20;
pub const DDSCAPS_PRIMARYSURFACE: u32 = 0x200;
pub const DDSCAPS_SYSTEMMEMORY: u32 = 0x800;
pub const DDSCAPS_VIDEOMEMORY: u32 = 0x4000;
/// A depth buffer: made with its bits, kept apart from the screen's depth.
pub const DDSCAPS_ZBUFFER: u32 = 0x2_0000;

pub const DDSD_CAPS: u32 = 0x1;
pub const DDSD_HEIGHT: u32 = 0x2;
pub const DDSD_WIDTH: u32 = 0x4;
pub const DDSD_PITCH: u32 = 0x8;
pub const DDSD_BACKBUFFERCOUNT: u32 = 0x20;
/// `dwZBufferBitDepth` holds a depth buffer's bits.
pub const DDSD_ZBUFFERBITDEPTH: u32 = 0x40;
pub const DDSD_PIXELFORMAT: u32 = 0x1000;

/// A `DDSURFACEDESC`, as a 32-bit target's memory holds it.
pub type Desc = [u32; DESC_WORDS];
pub const DESC_WORDS: usize = 27;
/// `sizeof(DDSURFACEDESC)`, its `dwSize`.
pub const DESC_BYTES: u32 = 0x6c;
pub const DESC_SIZE: usize = 0;
pub const DESC_FLAGS: usize = 1;
pub const DESC_HEIGHT: usize = 2;
pub const DESC_WIDTH: usize = 3;
pub const DESC_PITCH: usize = 4;
pub const DESC_BACK_COUNT: usize = 5;
/// `dwZBufferBitDepth`, byte offset `0x18`, a union with the mipmap count.
pub const DESC_Z_DEPTH: usize = 6;
/// The one depth a depth buffer here holds: the bits a `Direct3D` stand-in's
/// device offers, `DDBD_16`.
pub const Z_BITS: u32 = 16;
/// `lpSurface`, byte offset `0x24`.
pub const DESC_SURFACE: usize = 9;
/// The `DDPIXELFORMAT`'s `dwSize`, byte offset `0x48`.
pub const DESC_FORMAT_SIZE: usize = 18;
pub const DESC_FORMAT_FLAGS: usize = 19;
pub const DESC_FORMAT_BITS: usize = 21;
/// The `DDPIXELFORMAT`'s red, green and blue masks.
pub const DESC_FORMAT_RED: usize = 22;
pub const DESC_FORMAT_GREEN: usize = 23;
pub const DESC_FORMAT_BLUE: usize = 24;
/// `dwRGBAlphaBitMask`, read under `DDPF_ALPHAPIXELS`.
pub const DESC_FORMAT_ALPHA: usize = 25;
/// A 16-bit surface's masks, 5-6-5: the layout a 16-bit display mode
/// commonly answers; no judge row has measured Wine's.
pub const RED_565: u32 = 0xf800;
pub const GREEN_565: u32 = 0x07e0;
pub const BLUE_565: u32 = 0x001f;
/// `ddsCaps.dwCaps`, byte offset `0x68`.
pub const DESC_CAPS: usize = 26;
/// `sizeof(DDPIXELFORMAT)`.
pub const FORMAT_BYTES: u32 = 0x20;
/// A `DDPIXELFORMAT`'s words: `GetPixelFormat`'s record, and a description's
/// from `DESC_FORMAT_SIZE`.
pub const FORMAT_WORDS: usize = 8;

/// `IID_IDirectDraw2`, `ddraw.h`'s `DEFINE_GUID` as the bytes it lies in: what
/// the object's `QueryInterface` is asked for its second table.
pub const IID_IDIRECTDRAW2: [u8; 16] = [
    0xe0, 0xf3, 0xa6, 0xb3, 0x43, 0x2b, 0xcf, 0x11, 0xa2, 0xde, 0x00, 0xaa, 0x00, 0xb9, 0x33, 0x56,
];

/// A `DDBLTFX`'s words, `dwSize` 100.
pub const FX_WORDS: usize = 25;
/// `dwROP`, byte offset 8.
pub const FX_ROP: usize = 2;
/// `dwFillColor`, byte offset `0x50`, one union with `dwFillDepth`: a depth
/// fill's word too.
pub const FX_COLOUR: usize = 20;
/// A palette's entries, `DDPCAPS_8BIT`'s.
pub const PALETTE_ENTRIES: usize = 256;
