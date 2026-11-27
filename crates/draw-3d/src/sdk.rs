// SPDX-License-Identifier: MIT
//! `d3d.h`, `d3dtypes.h` and `d3dcaps.h`'s numbers for the first Direct3D
//! interfaces, the SDK's names kept, and where a record's fields lie, by
//! 32-bit word. Read from Wine's headers (`include/d3d.h`, `d3dtypes.h`,
//! `d3dcaps.h`); no Microsoft file was read.

/// `D3D_OK`, `DD_OK`'s alias.
pub const D3D_OK: u32 = 0;

/// `MAKE_DDHRESULT(code)`: the facility Direct3D's errors share with
/// `DirectDraw`'s.
const fn ddhresult(code: u32) -> u32 {
    0x8876_0000 | code
}

/// `MAKE_DDHRESULT(705)`.
pub const D3DERR_INVALID_DEVICE: u32 = ddhresult(705);
/// `MAKE_DDHRESULT(710)`.
pub const D3DERR_EXECUTE_CREATE_FAILED: u32 = ddhresult(710);
/// `MAKE_DDHRESULT(714)`: a buffer locked again, or run while locked.
pub const D3DERR_EXECUTE_LOCKED: u32 = ddhresult(714);
/// `MAKE_DDHRESULT(715)`: a buffer unlocked while not locked.
pub const D3DERR_EXECUTE_NOT_LOCKED: u32 = ddhresult(715);
/// `MAKE_DDHRESULT(716)`.
pub const D3DERR_EXECUTE_FAILED: u32 = ddhresult(716);
/// `MAKE_DDHRESULT(725)`.
pub const D3DERR_TEXTURE_LOAD_FAILED: u32 = ddhresult(725);
/// `MAKE_DDHRESULT(760)`: a scene begun inside a scene.
pub const D3DERR_SCENE_IN_SCENE: u32 = ddhresult(760);
/// `MAKE_DDHRESULT(761)`: a scene ended outside one.
pub const D3DERR_SCENE_NOT_IN_SCENE: u32 = ddhresult(761);
/// `MAKE_DDHRESULT(774)`: a viewport set before a device holds it.
pub const D3DERR_VIEWPORTHASNODEVICE: u32 = ddhresult(774);
/// `E_INVALIDARG`, `DDERR_INVALIDPARAMS`.
pub const DDERR_INVALIDPARAMS: u32 = 0x8007_0057;
/// `E_OUTOFMEMORY`, `DDERR_OUTOFMEMORY`.
pub const DDERR_OUTOFMEMORY: u32 = 0x8007_000e;
/// `E_NOTIMPL`, `DDERR_UNSUPPORTED`: a slot with no front.
pub const DDERR_UNSUPPORTED: u32 = 0x8000_4001;
/// `CLASS_E_NOAGGREGATION`: the object takes no outer `IUnknown`.
pub const CLASS_E_NOAGGREGATION: u32 = 0x8004_0110;

/// A GUID as a 32-bit target's memory holds it: `Data1` to `Data3` little
/// endian, then `Data4`'s 8 bytes.
pub type Guid = [u8; 16];

/// `DEFINE_GUID`'s numbers as the bytes they lie in.
const fn guid(first: u32, second: u16, third: u16, rest: [u8; 8]) -> Guid {
    let (a, b, c) = (
        first.to_le_bytes(),
        second.to_le_bytes(),
        third.to_le_bytes(),
    );
    [
        a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], rest[0], rest[1], rest[2], rest[3],
        rest[4], rest[5], rest[6], rest[7],
    ]
}

/// `IID_IDirect3D`: what a `DirectDraw` object's `QueryInterface` is asked
/// for Direct3D.
pub const IID_IDIRECT3D: Guid = guid(
    0x3bba_0080,
    0x2421,
    0x11cf,
    [0xa3, 0x1a, 0x00, 0xaa, 0x00, 0xb9, 0x33, 0x56],
);
/// `IID_IDirect3DHALDevice`: the one device offered, asked of a surface.
pub const IID_IDIRECT3DHALDEVICE: Guid = guid(
    0x84e6_3de0,
    0x46aa,
    0x11cf,
    [0x81, 0x6f, 0x00, 0x00, 0xc0, 0x20, 0x15, 0x6e],
);
/// `IID_IDirect3DTexture`: a surface's texture.
pub const IID_IDIRECT3DTEXTURE: Guid = guid(
    0x2cdc_d9e0,
    0x25a0,
    0x11cf,
    [0xa3, 0x1a, 0x00, 0xaa, 0x00, 0xb9, 0x33, 0x56],
);

/// `D3DENUMRET_OK`: a callback's "go on".
pub const D3DENUMRET_OK: u32 = 1;

/// The first Direct3D's `D3DDEVICEDESC`, through `dwMaxVertexCount`,
/// `0xac` bytes.
pub type DeviceDesc = [u32; DEVICE_WORDS];
pub const DEVICE_WORDS: usize = 43;
pub const DEVICE_BYTES: u32 = 0xac;
pub const DEVICE_SIZE: usize = 0;
pub const DEVICE_FLAGS: usize = 1;
pub const DEVICE_COLOR_MODEL: usize = 2;
pub const DEVICE_CAPS: usize = 3;
/// `dtcTransformCaps`, a `D3DTRANSFORMCAPS`: its size, then its caps.
pub const DEVICE_TRANSFORM: usize = 4;
pub const DEVICE_CLIPPING: usize = 6;
/// `dlcLightingCaps`, a `D3DLIGHTINGCAPS`: size, caps, model, lights.
pub const DEVICE_LIGHTING: usize = 7;
/// `dpcLineCaps`, a `D3DPRIMCAPS` of [`PRIM_WORDS`].
pub const DEVICE_LINE_CAPS: usize = 11;
/// `dpcTriCaps`, a `D3DPRIMCAPS` of [`PRIM_WORDS`].
pub const DEVICE_TRI_CAPS: usize = 25;
pub const DEVICE_RENDER_DEPTH: usize = 39;
pub const DEVICE_Z_DEPTH: usize = 40;
pub const DEVICE_MAX_BUFFER: usize = 41;
pub const DEVICE_MAX_VERTICES: usize = 42;

/// A `D3DPRIMCAPS`'s words, `dwSize` first, and its bytes.
pub const PRIM_WORDS: usize = 14;
pub const PRIM_BYTES: u32 = 0x38;
pub const PRIM_MISC: usize = 1;
pub const PRIM_RASTER: usize = 2;
pub const PRIM_Z_COMPARE: usize = 3;
pub const PRIM_SOURCE_BLEND: usize = 4;
pub const PRIM_DEST_BLEND: usize = 5;
pub const PRIM_ALPHA_COMPARE: usize = 6;
pub const PRIM_SHADE: usize = 7;
pub const PRIM_TEXTURE: usize = 8;
pub const PRIM_TEXTURE_FILTER: usize = 9;
pub const PRIM_TEXTURE_BLEND: usize = 10;
pub const PRIM_TEXTURE_ADDRESS: usize = 11;

/// Every `D3DDD_*` flag of the first description, `COLORMODEL` to
/// `MAXVERTEXCOUNT`.
pub const D3DDD_ALL: u32 = 0x7ff;
pub const D3DCOLOR_RGB: u32 = 2;
pub const D3DDEVCAPS_FLOATTLVERTEX: u32 = 0x1;
pub const D3DDEVCAPS_EXECUTESYSTEMMEMORY: u32 = 0x10;
pub const D3DDEVCAPS_EXECUTEVIDEOMEMORY: u32 = 0x20;
pub const D3DDEVCAPS_TLVERTEXSYSTEMMEMORY: u32 = 0x40;
pub const D3DDEVCAPS_TLVERTEXVIDEOMEMORY: u32 = 0x80;
pub const D3DDEVCAPS_TEXTURESYSTEMMEMORY: u32 = 0x100;
pub const D3DDEVCAPS_TEXTUREVIDEOMEMORY: u32 = 0x200;
pub const D3DPMISCCAPS_CULLNONE: u32 = 0x10;
pub const D3DPRASTERCAPS_DITHER: u32 = 0x1;
pub const D3DPRASTERCAPS_ZTEST: u32 = 0x10;
pub const D3DPRASTERCAPS_SUBPIXEL: u32 = 0x20;
pub const D3DPRASTERCAPS_SUBPIXELX: u32 = 0x40;
/// Every `D3DPCMPCAPS_*`, `NEVER` to `ALWAYS`.
pub const D3DPCMPCAPS_ALL: u32 = 0xff;
pub const D3DPBLENDCAPS_ZERO: u32 = 0x1;
pub const D3DPBLENDCAPS_ONE: u32 = 0x2;
pub const D3DPBLENDCAPS_SRCALPHA: u32 = 0x10;
pub const D3DPBLENDCAPS_INVSRCALPHA: u32 = 0x20;
pub const D3DPSHADECAPS_COLORFLATRGB: u32 = 0x2;
pub const D3DPSHADECAPS_COLORGOURAUDRGB: u32 = 0x8;
pub const D3DPSHADECAPS_ALPHAFLATBLEND: u32 = 0x1000;
pub const D3DPSHADECAPS_ALPHAGOURAUDBLEND: u32 = 0x4000;
pub const D3DPTEXTURECAPS_PERSPECTIVE: u32 = 0x1;
pub const D3DPTEXTURECAPS_POW2: u32 = 0x2;
pub const D3DPTEXTURECAPS_ALPHA: u32 = 0x4;
pub const D3DPTEXTURECAPS_TRANSPARENCY: u32 = 0x8;
pub const D3DPTFILTERCAPS_NEAREST: u32 = 0x1;
pub const D3DPTFILTERCAPS_LINEAR: u32 = 0x2;
pub const D3DPTBLENDCAPS_DECAL: u32 = 0x1;
pub const D3DPTBLENDCAPS_MODULATE: u32 = 0x2;
pub const D3DPTBLENDCAPS_MODULATEALPHA: u32 = 0x8;
pub const D3DPTBLENDCAPS_COPY: u32 = 0x40;
pub const D3DPTADDRESSCAPS_WRAP: u32 = 0x1;
pub const D3DPTADDRESSCAPS_CLAMP: u32 = 0x4;
/// `ddraw.h`'s `DDBD_16`: a 16-bit depth, for the screen and the depth
/// buffer alike.
pub const DDBD_16: u32 = 0x400;

/// A `D3DEXECUTEBUFFERDESC`, `0x14` bytes.
pub type BufferDesc = [u32; BUFFER_WORDS];
pub const BUFFER_WORDS: usize = 5;
pub const BUFFER_DESC_BYTES: u32 = 0x14;
pub const BUFFER_SIZE: usize = 0;
pub const BUFFER_FLAGS: usize = 1;
pub const BUFFER_CAPS: usize = 2;
pub const BUFFER_BYTES: usize = 3;
/// `lpData`, byte offset `0x10`.
pub const BUFFER_DATA: usize = 4;
pub const D3DDEB_BUFSIZE: u32 = 0x1;
pub const D3DDEB_CAPS: u32 = 0x2;
pub const D3DDEB_LPDATA: u32 = 0x4;
pub const D3DDEBCAPS_SYSTEMMEMORY: u32 = 0x1;

/// A `D3DEXECUTEDATA`, `0x30` bytes: its `D3DSTATUS` the last 6 words.
pub type ExecuteData = [u32; DATA_WORDS];
pub const DATA_WORDS: usize = 12;
pub const DATA_VERTEX_OFFSET: usize = 1;
pub const DATA_VERTEX_COUNT: usize = 2;
pub const DATA_INSTRUCTION_OFFSET: usize = 3;
pub const DATA_INSTRUCTION_LENGTH: usize = 4;

/// A `D3DVIEWPORT`, `0x2c` bytes: `dwSize`, the 4 edges, then 6 floats.
pub type ViewportData = [u32; VIEWPORT_WORDS];
pub const VIEWPORT_WORDS: usize = 11;
pub const VIEWPORT_BYTES: u32 = 0x2c;

/// A `D3DTLVERTEX`'s bytes: `sx`, `sy`, `sz`, `rhw`, `color`, `specular`,
/// `tu`, `tv`.
pub const TLVERTEX_BYTES: u32 = 32;

/// `D3DOPCODE`'s numbers, `D3DOP_POINT` to `D3DOP_SETSTATUS`.
pub const D3DOP_POINT: u8 = 1;
pub const D3DOP_LINE: u8 = 2;
pub const D3DOP_TRIANGLE: u8 = 3;
pub const D3DOP_MATRIXLOAD: u8 = 4;
pub const D3DOP_MATRIXMULTIPLY: u8 = 5;
pub const D3DOP_STATETRANSFORM: u8 = 6;
pub const D3DOP_STATELIGHT: u8 = 7;
pub const D3DOP_STATERENDER: u8 = 8;
pub const D3DOP_PROCESSVERTICES: u8 = 9;
pub const D3DOP_TEXTURELOAD: u8 = 10;
pub const D3DOP_EXIT: u8 = 11;
pub const D3DOP_BRANCHFORWARD: u8 = 12;
pub const D3DOP_SPAN: u8 = 13;
pub const D3DOP_SETSTATUS: u8 = 14;
/// The last opcode the first Direct3D numbers.
pub const LAST_OP: u8 = D3DOP_SETSTATUS;

/// Each opcode's record, in bytes, by its number: `D3DPOINT`, `D3DLINE`,
/// `D3DTRIANGLE`, `D3DMATRIXLOAD`, `D3DMATRIXMULTIPLY`, 3 `D3DSTATE`s,
/// `D3DPROCESSVERTICES`, `D3DTEXTURELOAD`, none for `EXIT`, `D3DBRANCH`,
/// `D3DSPAN`, `D3DSTATUS`.
pub const RECORD_BYTES: [u8; LAST_OP as usize + 1] =
    [0, 4, 4, 8, 8, 12, 8, 8, 8, 16, 8, 0, 16, 4, 24];
/// Each opcode's SDK name, lower case, by its number; 0 has none.
pub const OP_NAMES: [&str; LAST_OP as usize + 1] = [
    "",
    "point",
    "line",
    "triangle",
    "matrixload",
    "matrixmultiply",
    "statetransform",
    "statelight",
    "staterender",
    "processvertices",
    "textureload",
    "exit",
    "branchforward",
    "span",
    "setstatus",
];

/// `D3DRENDERSTATE_TEXTUREHANDLE`, the first render state.
pub const D3DRENDERSTATE_TEXTUREHANDLE: u32 = 1;
/// The first Direct3D's `D3DRENDERSTATETYPE` numbers the drawing reads.
pub const D3DRENDERSTATE_TEXTUREADDRESS: u32 = 3;
pub const D3DRENDERSTATE_TEXTUREPERSPECTIVE: u32 = 4;
pub const D3DRENDERSTATE_ZENABLE: u32 = 7;
pub const D3DRENDERSTATE_FILLMODE: u32 = 8;
pub const D3DRENDERSTATE_SHADEMODE: u32 = 9;
pub const D3DRENDERSTATE_ZWRITEENABLE: u32 = 14;
pub const D3DRENDERSTATE_ALPHATESTENABLE: u32 = 15;
pub const D3DRENDERSTATE_TEXTUREMAG: u32 = 17;
pub const D3DRENDERSTATE_TEXTUREMIN: u32 = 18;
pub const D3DRENDERSTATE_SRCBLEND: u32 = 19;
pub const D3DRENDERSTATE_DESTBLEND: u32 = 20;
pub const D3DRENDERSTATE_TEXTUREMAPBLEND: u32 = 21;
pub const D3DRENDERSTATE_CULLMODE: u32 = 22;
pub const D3DRENDERSTATE_ZFUNC: u32 = 23;
pub const D3DRENDERSTATE_ALPHAREF: u32 = 24;
pub const D3DRENDERSTATE_ALPHAFUNC: u32 = 25;
pub const D3DRENDERSTATE_BLENDENABLE: u32 = 27;
pub const D3DRENDERSTATE_FOGENABLE: u32 = 28;
pub const D3DRENDERSTATE_SPECULARENABLE: u32 = 29;
pub const D3DRENDERSTATE_FOGCOLOR: u32 = 34;
pub const D3DRENDERSTATE_FOGTABLEMODE: u32 = 35;
/// A `D3DVALUE`, a float's bits, as `FOGTABLEEND`.
pub const D3DRENDERSTATE_FOGTABLESTART: u32 = 36;
pub const D3DRENDERSTATE_FOGTABLEEND: u32 = 37;

/// `D3DCMPFUNC`.
pub const D3DCMP_NEVER: u32 = 1;
pub const D3DCMP_LESS: u32 = 2;
pub const D3DCMP_EQUAL: u32 = 3;
pub const D3DCMP_LESSEQUAL: u32 = 4;
pub const D3DCMP_GREATER: u32 = 5;
pub const D3DCMP_NOTEQUAL: u32 = 6;
pub const D3DCMP_GREATEREQUAL: u32 = 7;
pub const D3DCMP_ALWAYS: u32 = 8;
/// `D3DBLEND`.
pub const D3DBLEND_ZERO: u32 = 1;
pub const D3DBLEND_ONE: u32 = 2;
pub const D3DBLEND_SRCCOLOR: u32 = 3;
pub const D3DBLEND_INVSRCCOLOR: u32 = 4;
pub const D3DBLEND_SRCALPHA: u32 = 5;
pub const D3DBLEND_INVSRCALPHA: u32 = 6;
pub const D3DBLEND_DESTALPHA: u32 = 7;
pub const D3DBLEND_INVDESTALPHA: u32 = 8;
pub const D3DBLEND_DESTCOLOR: u32 = 9;
pub const D3DBLEND_INVDESTCOLOR: u32 = 10;
pub const D3DBLEND_SRCALPHASAT: u32 = 11;
pub const D3DBLEND_BOTHSRCALPHA: u32 = 12;
pub const D3DBLEND_BOTHINVSRCALPHA: u32 = 13;
/// `D3DTEXTUREBLEND`.
pub const D3DTBLEND_DECAL: u32 = 1;
pub const D3DTBLEND_MODULATE: u32 = 2;
pub const D3DTBLEND_DECALALPHA: u32 = 3;
pub const D3DTBLEND_MODULATEALPHA: u32 = 4;
pub const D3DTBLEND_COPY: u32 = 7;
/// `D3DTEXTUREFILTER`: the even ones, `LINEAR`, `MIPLINEAR` and
/// `LINEARMIPLINEAR`, mix 4 texels.
pub const D3DFILTER_NEAREST: u32 = 1;
pub const D3DFILTER_LINEAR: u32 = 2;
/// `D3DTEXTUREADDRESS`.
pub const D3DTADDRESS_WRAP: u32 = 1;
pub const D3DTADDRESS_MIRROR: u32 = 2;
pub const D3DTADDRESS_CLAMP: u32 = 3;
/// `D3DSHADEMODE`.
pub const D3DSHADE_FLAT: u32 = 1;
pub const D3DSHADE_GOURAUD: u32 = 2;
/// `D3DFILLMODE`'s solid fill, the one drawn.
pub const D3DFILL_SOLID: u32 = 3;
/// `D3DCULL`.
pub const D3DCULL_NONE: u32 = 1;
pub const D3DCULL_CW: u32 = 2;
pub const D3DCULL_CCW: u32 = 3;
/// `D3DFOGMODE`.
pub const D3DFOG_NONE: u32 = 0;
pub const D3DFOG_LINEAR: u32 = 3;

/// `D3DPROCESSVERTICES_*`: the operation, under its mask, and the copy, the
/// one a transformed and lit vertex takes.
pub const D3DPROCESSVERTICES_COPY: u32 = 2;
pub const D3DPROCESSVERTICES_OPMASK: u32 = 7;
/// `D3DPRASTERCAPS_FOGTABLE`: fog by a pixel's depth.
pub const D3DPRASTERCAPS_FOGTABLE: u32 = 0x100;

/// `ddraw.h`'s caps and flags a texture format's description holds.
pub const DDSD_CAPS: u32 = 0x1;
pub const DDSD_PIXELFORMAT: u32 = 0x1000;
pub const DDSCAPS_TEXTURE: u32 = 0x1000;
pub const DDPF_ALPHAPIXELS: u32 = 0x1;
pub const DDPF_RGB: u32 = 0x40;
/// A `DDPIXELFORMAT`'s alpha mask, byte offset `0x64` of a
/// `DDSURFACEDESC`: the word after the blue mask.
pub const DESC_FORMAT_ALPHA: usize = 25;
