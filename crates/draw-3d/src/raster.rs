// SPDX-License-Identifier: MIT
//! The drawing: one triangle of transformed and lit vertices
//! (`D3DTLVERTEX`) onto a 16-bit picture, by a device's render states, with
//! no allocator, on any target. Direct3D is not rebuilt: each rule is the
//! SDK's as its documents give it, read here; no run has measured one yet.
//!
//! A pixel is drawn where its centre, at whole coordinates as the first
//! Direct3D places it, lies inside the triangle or on a top or left edge.
//! Depth, colour, specular and fog go straight across the screen; texture
//! coordinates go across it divided by `rhw` when `TEXTUREPERSPECTIVE` is
//! set. Each pixel then passes, in order: the texture's blend, the specular
//! add, the fog, the alpha test, the depth test, the blend with what is
//! there. Its depth is written only when it passed and `ZWRITEENABLE` is set.
//!
//! The walls, named: no dither, each part cut to its top bits; points and
//! wireframe draw nothing; exponential fog draws none; no mipmaps, so a
//! `MIP` filter is its level's filter, the magnifying or minifying one
//! picked once a triangle by its texels against its pixels; `WRAPU`,
//! `WRAPV`, `ANTIALIAS`, `STIPPLEDALPHA`, `SUBPIXEL` and `MONOENABLE` are
//! kept and not read; the target's edges clip, the viewport's do not.

use crate::sdk::{
    D3DBLEND_BOTHINVSRCALPHA, D3DBLEND_BOTHSRCALPHA, D3DBLEND_DESTALPHA, D3DBLEND_DESTCOLOR,
    D3DBLEND_INVDESTALPHA, D3DBLEND_INVDESTCOLOR, D3DBLEND_INVSRCALPHA, D3DBLEND_INVSRCCOLOR,
    D3DBLEND_ONE, D3DBLEND_SRCALPHA, D3DBLEND_SRCALPHASAT, D3DBLEND_SRCCOLOR, D3DBLEND_ZERO,
    D3DCMP_ALWAYS, D3DCMP_EQUAL, D3DCMP_GREATER, D3DCMP_GREATEREQUAL, D3DCMP_LESS,
    D3DCMP_LESSEQUAL, D3DCMP_NEVER, D3DCMP_NOTEQUAL, D3DCULL_CCW, D3DCULL_CW, D3DFILL_SOLID,
    D3DFILTER_NEAREST, D3DFOG_LINEAR, D3DFOG_NONE, D3DRENDERSTATE_ALPHAFUNC,
    D3DRENDERSTATE_ALPHAREF, D3DRENDERSTATE_ALPHATESTENABLE, D3DRENDERSTATE_BLENDENABLE,
    D3DRENDERSTATE_CULLMODE, D3DRENDERSTATE_DESTBLEND, D3DRENDERSTATE_FILLMODE,
    D3DRENDERSTATE_FOGCOLOR, D3DRENDERSTATE_FOGENABLE, D3DRENDERSTATE_FOGTABLEEND,
    D3DRENDERSTATE_FOGTABLEMODE, D3DRENDERSTATE_FOGTABLESTART, D3DRENDERSTATE_SHADEMODE,
    D3DRENDERSTATE_SPECULARENABLE, D3DRENDERSTATE_SRCBLEND, D3DRENDERSTATE_TEXTUREADDRESS,
    D3DRENDERSTATE_TEXTUREHANDLE, D3DRENDERSTATE_TEXTUREMAG, D3DRENDERSTATE_TEXTUREMAPBLEND,
    D3DRENDERSTATE_TEXTUREMIN, D3DRENDERSTATE_TEXTUREPERSPECTIVE, D3DRENDERSTATE_ZENABLE,
    D3DRENDERSTATE_ZFUNC, D3DRENDERSTATE_ZWRITEENABLE, D3DSHADE_FLAT, D3DSHADE_GOURAUD,
    D3DTADDRESS_MIRROR, D3DTADDRESS_WRAP, D3DTBLEND_COPY, D3DTBLEND_DECAL, D3DTBLEND_DECALALPHA,
    D3DTBLEND_MODULATE, D3DTBLEND_MODULATEALPHA, TLVERTEX_BYTES,
};

/// A colour's parts, alpha, red, green, blue, each 0 to 255, as a
/// `D3DCOLOR`'s bytes lie from its top.
pub type Color = [u8; 4];

/// A 16-bit pixel's masks: red, green, blue, and alpha, 0 for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub red: u32,
    pub green: u32,
    pub blue: u32,
    pub alpha: u32,
}

impl Format {
    /// 5-6-5, no alpha: a 16-bit surface's when its description asks none.
    pub const FIVE_SIX_FIVE: Self = Self {
        red: 0xf800,
        green: 0x07e0,
        blue: 0x001f,
        alpha: 0,
    };

    /// The pixel `value`'s colour: each part widened by its own top bits, as
    /// `draw` widens 5-6-5; alpha 255 with no mask.
    #[must_use]
    pub fn read(&self, value: u16) -> Color {
        let value = u32::from(value);
        let alpha = if self.alpha == 0 {
            255
        } else {
            widen(value, self.alpha)
        };
        [
            alpha,
            widen(value, self.red),
            widen(value, self.green),
            widen(value, self.blue),
        ]
    }

    /// The pixel `color` draws as: each part cut to its top bits.
    #[must_use]
    pub fn write(&self, [alpha, red, green, blue]: Color) -> u16 {
        let value = cut(alpha, self.alpha) | cut(red, self.red) | cut(green, self.green);
        u16::try_from(value | cut(blue, self.blue)).unwrap_or(0)
    }
}

/// The part of `value` under `mask` as 0 to 255, its bits repeated from the
/// top down.
fn widen(value: u32, mask: u32) -> u8 {
    let bits = mask.count_ones();
    if bits == 0 {
        return 0;
    }
    let part = (value & mask) >> mask.trailing_zeros();
    if bits >= 8 {
        return u8::try_from((part >> (bits - 8)) & 0xff).unwrap_or(0);
    }
    let mut out = part << (8 - bits);
    let mut filled = bits;
    while filled < 8 {
        out |= out >> filled;
        filled *= 2;
    }
    u8::try_from(out & 0xff).unwrap_or(0)
}

/// `part`, 0 to 255, cut to `mask`'s bits and laid under it.
fn cut(part: u8, mask: u32) -> u32 {
    let bits = mask.count_ones();
    if bits == 0 {
        return 0;
    }
    let part = u32::from(part);
    let kept = if bits >= 8 {
        part << (bits - 8)
    } else {
        part >> (8 - bits)
    };
    (kept << mask.trailing_zeros()) & mask
}

/// A picture's shape: its size, its row's bytes, which way its rows lie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub bottom_up: bool,
}

impl Shape {
    /// Where pixel `x`, `y`'s two bytes start in `length` bytes; `None`
    /// outside the picture or past the bytes.
    fn at(&self, x: u32, y: u32, length: usize) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let row = if self.bottom_up {
            self.height - 1 - y
        } else {
            y
        };
        let at = u64::from(row) * u64::from(self.pitch) + u64::from(x) * 2;
        let at = usize::try_from(at).ok()?;
        (at + 2 <= length).then_some(at)
    }
}

/// A 16-bit picture's pixels to write: a target, or a depth buffer, each
/// pixel its depth, 0 the nearest.
pub struct Plane<'a> {
    pub shape: Shape,
    pub pixels: &'a mut [u8],
}

impl Plane<'_> {
    /// The same pixels, lent again for a shorter while.
    pub fn again(&mut self) -> Plane<'_> {
        Plane {
            shape: self.shape,
            pixels: self.pixels,
        }
    }

    #[must_use]
    pub fn get(&self, x: u32, y: u32) -> Option<u16> {
        let at = self.shape.at(x, y, self.pixels.len())?;
        Some(u16::from_le_bytes([self.pixels[at], self.pixels[at + 1]]))
    }

    /// Sets pixel `x`, `y`; nothing outside the picture.
    pub fn set(&mut self, x: u32, y: u32, value: u16) {
        if let Some(at) = self.shape.at(x, y, self.pixels.len()) {
            self.pixels[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
    }
}

/// A 16-bit texture's pixels to read, and the format they hold.
pub struct Image<'a> {
    pub shape: Shape,
    pub pixels: &'a [u8],
    pub format: Format,
}

impl Image<'_> {
    /// The texel at `x`, `y`, both already within the picture; black and
    /// clear past its bytes.
    fn texel(&self, x: u32, y: u32) -> Color {
        self.shape.at(x, y, self.pixels.len()).map_or([0; 4], |at| {
            self.format
                .read(u16::from_le_bytes([self.pixels[at], self.pixels[at + 1]]))
        })
    }
}

/// A `D3DTLVERTEX`: its place on the screen, its depth and `rhw`, its
/// colour and specular as `D3DCOLOR`s, its texture coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rhw: f32,
    pub color: u32,
    pub specular: u32,
    pub u: f32,
    pub v: f32,
}

impl Vertex {
    /// The vertex `bytes` start with; `None` for fewer than 32.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let bytes = bytes.get(..TLVERTEX_BYTES as usize)?;
        let word = |at: usize| {
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let float = |at: usize| f32::from_bits(word(at));
        Some(Self {
            x: float(0),
            y: float(4),
            z: float(8),
            rhw: float(12),
            color: word(16),
            specular: word(20),
            u: float(24),
            v: float(28),
        })
    }
}

/// The value a render state never set reads as, the common reading of the
/// SDK's defaults; the first states a program sets are its own.
#[must_use]
pub const fn default_state(number: u32) -> u32 {
    match number {
        D3DRENDERSTATE_TEXTUREADDRESS => D3DTADDRESS_WRAP,
        D3DRENDERSTATE_ZENABLE | D3DRENDERSTATE_ZWRITEENABLE => 1,
        D3DRENDERSTATE_FILLMODE => D3DFILL_SOLID,
        D3DRENDERSTATE_SHADEMODE => D3DSHADE_GOURAUD,
        D3DRENDERSTATE_TEXTUREMAG | D3DRENDERSTATE_TEXTUREMIN => D3DFILTER_NEAREST,
        D3DRENDERSTATE_SRCBLEND => D3DBLEND_ONE,
        D3DRENDERSTATE_DESTBLEND => D3DBLEND_ZERO,
        D3DRENDERSTATE_TEXTUREMAPBLEND => D3DTBLEND_MODULATE,
        D3DRENDERSTATE_CULLMODE => D3DCULL_CCW,
        D3DRENDERSTATE_ZFUNC => D3DCMP_LESSEQUAL,
        D3DRENDERSTATE_ALPHAFUNC => D3DCMP_ALWAYS,
        D3DRENDERSTATE_FOGTABLEEND => 0x3f80_0000,
        _ => 0,
    }
}

/// The render states one triangle is drawn by, each read once.
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each a render state that is on or off, as the SDK's"
)]
pub struct States {
    /// The texture's handle, 0 for none.
    pub texture: u32,
    pub address: u32,
    pub perspective: bool,
    pub z_enable: bool,
    pub z_write: bool,
    pub z_func: u32,
    pub fill: u32,
    pub shade: u32,
    pub alpha_test: bool,
    pub alpha_func: u32,
    /// Read as 0 to 255. A caller that never sets it, 0, reads the same as
    /// a `D3DFIXED`.
    pub alpha_ref: u32,
    pub mag: u32,
    pub min: u32,
    pub blend: bool,
    pub source: u32,
    pub dest: u32,
    pub map_blend: u32,
    pub cull: u32,
    pub specular: bool,
    pub fog: bool,
    /// A `D3DCOLOR`; its alpha is not read.
    pub fog_color: u32,
    pub fog_mode: u32,
    pub fog_start: f32,
    pub fog_end: f32,
}

impl States {
    /// The states as `set` holds them, each one never set its
    /// [`default_state`].
    #[must_use]
    pub fn read(set: impl Fn(u32) -> Option<u32>) -> Self {
        let get = |number| set(number).unwrap_or(default_state(number));
        let on = |number| get(number) != 0;
        Self {
            texture: get(D3DRENDERSTATE_TEXTUREHANDLE),
            address: get(D3DRENDERSTATE_TEXTUREADDRESS),
            perspective: on(D3DRENDERSTATE_TEXTUREPERSPECTIVE),
            z_enable: on(D3DRENDERSTATE_ZENABLE),
            z_write: on(D3DRENDERSTATE_ZWRITEENABLE),
            z_func: get(D3DRENDERSTATE_ZFUNC),
            fill: get(D3DRENDERSTATE_FILLMODE),
            shade: get(D3DRENDERSTATE_SHADEMODE),
            alpha_test: on(D3DRENDERSTATE_ALPHATESTENABLE),
            alpha_func: get(D3DRENDERSTATE_ALPHAFUNC),
            alpha_ref: get(D3DRENDERSTATE_ALPHAREF),
            mag: get(D3DRENDERSTATE_TEXTUREMAG),
            min: get(D3DRENDERSTATE_TEXTUREMIN),
            blend: on(D3DRENDERSTATE_BLENDENABLE),
            source: get(D3DRENDERSTATE_SRCBLEND),
            dest: get(D3DRENDERSTATE_DESTBLEND),
            map_blend: get(D3DRENDERSTATE_TEXTUREMAPBLEND),
            cull: get(D3DRENDERSTATE_CULLMODE),
            specular: on(D3DRENDERSTATE_SPECULARENABLE),
            fog: on(D3DRENDERSTATE_FOGENABLE),
            fog_color: get(D3DRENDERSTATE_FOGCOLOR),
            fog_mode: get(D3DRENDERSTATE_FOGTABLEMODE),
            fog_start: f32::from_bits(get(D3DRENDERSTATE_FOGTABLESTART)),
            fog_end: f32::from_bits(get(D3DRENDERSTATE_FOGTABLEEND)),
        }
    }
}

/// `x` rounded down, saturating at `i64`'s ends; 0 for not a number.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "a float's whole part, saturating, as `as` makes it"
)]
fn floor(x: f32) -> i64 {
    let whole = x as i64;
    if (whole as f32) > x { whole - 1 } else { whole }
}

fn ceil(x: f32) -> i64 {
    floor(-x).saturating_neg()
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a pixel's place, far inside a float's exact range"
)]
const fn float(n: i64) -> f32 {
    n as f32
}

/// `x`, 0 to 1, as 0 to 255, rounded.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0 to 255 first"
)]
fn byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// `z`, 0 to 1, as a 16-bit depth, rounded.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0 to 65535 first"
)]
fn depth_of(z: f32) -> u16 {
    (z.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16
}

/// `a` times `b`, each 0 to 255, as 0 to 255, rounded.
fn times(a: u8, b: u8) -> u8 {
    u8::try_from((u32::from(a) * u32::from(b) + 127) / 255).unwrap_or(u8::MAX)
}

/// `a` where `weight` is 255, `b` where it is 0, between them between.
fn mix(a: u8, b: u8, weight: u8) -> u8 {
    let (a, b, weight) = (u32::from(a), u32::from(b), u32::from(weight));
    u8::try_from((a * weight + b * (255 - weight) + 127) / 255).unwrap_or(u8::MAX)
}

/// The edge from `a` to `b` against the point `x`, `y`: above 0 on the
/// inside of a triangle whose corners run clockwise on the screen.
fn edge(a: &Vertex, b: &Vertex, x: f32, y: f32) -> f32 {
    (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
}

/// A top edge, flat with the inside below, or a left one, going up.
fn top_left(from: &Vertex, to: &Vertex) -> bool {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    (dy == 0.0 && dx > 0.0) || dy < 0.0
}

/// `compare` met by `new` against `kept`; `ALWAYS` and any number not
/// `D3DCMPFUNC`'s passes.
const fn passes(compare: u32, new: u32, kept: u32) -> bool {
    match compare {
        D3DCMP_NEVER => false,
        D3DCMP_LESS => new < kept,
        D3DCMP_EQUAL => new == kept,
        D3DCMP_LESSEQUAL => new <= kept,
        D3DCMP_GREATER => new > kept,
        D3DCMP_NOTEQUAL => new != kept,
        D3DCMP_GREATEREQUAL => new >= kept,
        _ => true,
    }
}

/// Texel `at` along a side of `size` texels, by the address mode: wrapped,
/// mirrored, or for `CLAMP` and any other, held at the edge.
fn address(at: i64, size: u32, mode: u32) -> u32 {
    let size_wide = i64::from(size);
    let at = match mode {
        D3DTADDRESS_WRAP => at.rem_euclid(size_wide),
        D3DTADDRESS_MIRROR => {
            let turn = at.rem_euclid(2 * size_wide);
            if turn >= size_wide {
                2 * size_wide - 1 - turn
            } else {
                turn
            }
        }
        _ => at.clamp(0, size_wide - 1),
    };
    u32::try_from(at).unwrap_or(0)
}

/// The texture's colour at `u`, `v`: the nearest texel, or 4 mixed.
fn sample(image: &Image<'_>, u: f32, v: f32, linear: bool, mode: u32) -> Color {
    let Shape { width, height, .. } = image.shape;
    let (along, down) = (u * float(width.into()), v * float(height.into()));
    if !linear {
        let x = address(floor(along), width, mode);
        return image.texel(x, address(floor(down), height, mode));
    }
    let (along, down) = (along - 0.5, down - 0.5);
    let (left, top) = (floor(along), floor(down));
    let (right_weight, low_weight) = (along - float(left), down - float(top));
    let (x0, x1) = (address(left, width, mode), address(left + 1, width, mode));
    let (y0, y1) = (address(top, height, mode), address(top + 1, height, mode));
    let corners = [
        image.texel(x0, y0),
        image.texel(x1, y0),
        image.texel(x0, y1),
        image.texel(x1, y1),
    ];
    let mut out = [0; 4];
    for (part, slot) in out.iter_mut().enumerate() {
        let [up_left, up_right, down_left, down_right] =
            corners.map(|texel| f32::from(texel[part]));
        let high = up_left + (up_right - up_left) * right_weight;
        let low = down_left + (down_right - down_left) * right_weight;
        *slot = byte((high + (low - high) * low_weight) / 255.0);
    }
    out
}

/// The texture's blend of `texel` over the diffuse `color`; a mode the
/// first Direct3D does not number blends as `MODULATE`.
fn map_blend(mode: u32, texel: Color, color: Color, alpha: bool) -> Color {
    let [ta, tr, tg, tb] = texel;
    let [ca, cr, cg, cb] = color;
    match mode {
        D3DTBLEND_DECAL | D3DTBLEND_COPY => texel,
        D3DTBLEND_DECALALPHA => [ca, mix(tr, cr, ta), mix(tg, cg, ta), mix(tb, cb, ta)],
        D3DTBLEND_MODULATEALPHA => [times(ta, ca), times(tr, cr), times(tg, cg), times(tb, cb)],
        _ => {
            let a = if alpha { ta } else { ca };
            [a, times(tr, cr), times(tg, cg), times(tb, cb)]
        }
    }
}

/// A blend's factor for each part of `source` and `dest`; a number not
/// `D3DBLEND`'s is `ONE`.
fn factor(kind: u32, source: Color, dest: Color) -> Color {
    let inverse = |color: Color| color.map(|part| 255 - part);
    match kind {
        D3DBLEND_ZERO => [0; 4],
        D3DBLEND_SRCCOLOR => source,
        D3DBLEND_INVSRCCOLOR => inverse(source),
        D3DBLEND_SRCALPHA => [source[0]; 4],
        D3DBLEND_INVSRCALPHA => [255 - source[0]; 4],
        D3DBLEND_DESTALPHA => [dest[0]; 4],
        D3DBLEND_INVDESTALPHA => [255 - dest[0]; 4],
        D3DBLEND_DESTCOLOR => dest,
        D3DBLEND_INVDESTCOLOR => inverse(dest),
        D3DBLEND_SRCALPHASAT => {
            let most = source[0].min(255 - dest[0]);
            [255, most, most, most]
        }
        _ => [255; 4],
    }
}

/// `source` blended over `dest` by the two factors the states name.
fn blend(states: &States, source: Color, dest: Color) -> Color {
    let (from, to) = match states.source {
        D3DBLEND_BOTHSRCALPHA => (D3DBLEND_SRCALPHA, D3DBLEND_INVSRCALPHA),
        D3DBLEND_BOTHINVSRCALPHA => (D3DBLEND_INVSRCALPHA, D3DBLEND_SRCALPHA),
        from => (from, states.dest),
    };
    let (from, to) = (factor(from, source, dest), factor(to, source, dest));
    let mut out = [0; 4];
    for (part, slot) in out.iter_mut().enumerate() {
        let sum = u32::from(source[part]) * u32::from(from[part])
            + u32::from(dest[part]) * u32::from(to[part]);
        *slot = u8::try_from((sum + 127) / 255).unwrap_or(u8::MAX);
    }
    out
}

/// The fog's weight at depth `z`, 255 for none: linear by the table, or the
/// specular's alpha with no table; exponential fog none.
fn fog_weight(states: &States, z: f32, specular_alpha: u8) -> u8 {
    match states.fog_mode {
        D3DFOG_NONE => specular_alpha,
        D3DFOG_LINEAR => {
            let span = states.fog_end - states.fog_start;
            if span > 0.0 {
                byte((states.fog_end - z) / span)
            } else if z < states.fog_start {
                255
            } else {
                0
            }
        }
        _ => 255,
    }
}

/// One corner's parts as floats: colour, then specular, alpha first.
fn parts(vertex: &Vertex) -> [f32; 8] {
    let [a, r, g, b] = vertex.color.to_be_bytes().map(f32::from);
    let [sa, sr, sg, sb] = vertex.specular.to_be_bytes().map(f32::from);
    [a, r, g, b, sa, sr, sg, sb]
}

/// The weights' mix of the 3 corners' `values`.
fn across(weights: [f32; 3], values: [f32; 3]) -> f32 {
    weights[0] * values[0] + weights[1] * values[1] + weights[2] * values[2]
}

/// Where a triangle's texture is read: the coordinates at each corner, and
/// whether they go across divided by `rhw`.
struct Mapping<'a, 'b> {
    image: &'a Image<'b>,
    linear: bool,
    perspective: bool,
}

impl Mapping<'_, '_> {
    fn of<'a, 'b>(
        image: &'a Image<'b>,
        states: &States,
        corners: &[Vertex; 3],
        area: f32,
    ) -> Mapping<'a, 'b> {
        let [a, b, c] = corners;
        let texels = ((b.u - a.u) * (c.v - a.v) - (c.u - a.u) * (b.v - a.v))
            * float(image.shape.width.into())
            * float(image.shape.height.into());
        let texels = if texels < 0.0 { -texels } else { texels };
        let filter = if texels > area {
            states.min
        } else {
            states.mag
        };
        let perspective = states.perspective
            && corners
                .iter()
                .all(|corner| corner.rhw > 0.0 && corner.rhw.is_finite());
        Mapping {
            image,
            linear: filter % 2 == 0 && filter != 0,
            perspective,
        }
    }

    fn at(&self, weights: [f32; 3], corners: &[Vertex; 3], mode: u32) -> Color {
        let rhw = corners.map(|corner| corner.rhw);
        let along = corners.map(|corner| corner.u);
        let down = corners.map(|corner| corner.v);
        let (u, v) = if self.perspective {
            let q = across(weights, rhw);
            let u = across(weights, [0, 1, 2].map(|at| along[at] * rhw[at]));
            let v = across(weights, [0, 1, 2].map(|at| down[at] * rhw[at]));
            (u / q, v / q)
        } else {
            (across(weights, along), across(weights, down))
        };
        sample(self.image, u, v, self.linear, mode)
    }
}

/// What a triangle is drawn onto: the target and its format, the depth
/// buffer when one is attached, and the texture its handle names.
pub struct Canvas<'a> {
    pub target: Plane<'a>,
    pub format: Format,
    pub depth: Option<Plane<'a>>,
    pub texture: Option<&'a Image<'a>>,
}

/// One triangle drawn onto `canvas` by `states`: `true` when it was
/// drawn, though it may cover no pixel; `false`, nothing touched, for a
/// fill but solid, no area, a corner not a number, or a winding culled.
/// `CULL_CCW` drops a triangle whose corners run counter-clockwise on the
/// screen, `CULL_CW` one whose run clockwise. A flat one takes its first
/// corner's colour and specular.
pub fn triangle(canvas: &mut Canvas<'_>, states: &States, corners: [Vertex; 3]) -> bool {
    if states.fill != D3DFILL_SOLID {
        return false;
    }
    let [first, mut second, mut third] = corners;
    let area = edge(&first, &second, third.x, third.y);
    let culled = match states.cull {
        D3DCULL_CW => area > 0.0,
        D3DCULL_CCW => area < 0.0,
        _ => false,
    };
    if !area.is_finite() || area == 0.0 || culled {
        return false;
    }
    if area < 0.0 {
        core::mem::swap(&mut second, &mut third);
    }
    let corners = [first, second, third];
    let area = if area < 0.0 { -area } else { area };
    let Shape { width, height, .. } = canvas.target.shape;
    if width == 0 || height == 0 {
        return true;
    }
    let low = |pick: fn(&Vertex) -> f32| corners.iter().map(pick).fold(f32::MAX, f32::min);
    let high = |pick: fn(&Vertex) -> f32| corners.iter().map(pick).fold(f32::MIN, f32::max);
    let left = ceil(low(|corner| corner.x)).max(0);
    let right = floor(high(|corner| corner.x)).min(i64::from(width) - 1);
    let top = ceil(low(|corner| corner.y)).max(0);
    let bottom = floor(high(|corner| corner.y)).min(i64::from(height) - 1);
    let mapping = canvas
        .texture
        .filter(|image| image.shape.width > 0 && image.shape.height > 0)
        .map(|image| Mapping::of(image, states, &corners, area));
    let shades = corners.map(|corner| parts(&corner));
    let flat = parts(&first);
    let edges = [
        (&corners[1], &corners[2]),
        (&corners[2], &corners[0]),
        (&corners[0], &corners[1]),
    ];
    for y in top..=bottom {
        for x in left..=right {
            let (px, py) = (float(x), float(y));
            let mut weights = [0.0; 3];
            let mut inside = true;
            for (weight, (from, to)) in weights.iter_mut().zip(edges) {
                let side = edge(from, to, px, py);
                inside &= side > 0.0 || (side == 0.0 && top_left(from, to));
                *weight = side / area;
            }
            if inside {
                let (x, y) = (u32::try_from(x).unwrap_or(0), u32::try_from(y).unwrap_or(0));
                pixel(
                    canvas,
                    states,
                    (x, y),
                    weights,
                    &corners,
                    &shades,
                    &flat,
                    mapping.as_ref(),
                );
            }
        }
    }
    true
}

/// One pixel of a triangle, through every test in order.
#[expect(
    clippy::too_many_arguments,
    reason = "one pixel's place and weights, and what its triangle read once"
)]
fn pixel(
    canvas: &mut Canvas<'_>,
    states: &States,
    (x, y): (u32, u32),
    weights: [f32; 3],
    corners: &[Vertex; 3],
    shades: &[[f32; 8]; 3],
    flat: &[f32; 8],
    mapping: Option<&Mapping<'_, '_>>,
) {
    let z = across(weights, [corners[0].z, corners[1].z, corners[2].z]);
    let mut shade = [0; 8];
    for (part, slot) in shade.iter_mut().enumerate() {
        let value = if states.shade == D3DSHADE_FLAT {
            flat[part]
        } else {
            across(weights, [shades[0][part], shades[1][part], shades[2][part]])
        };
        *slot = byte(value / 255.0);
    }
    let [alpha, red, green, blue, specular_alpha, sr, sg, sb] = shade;
    let mut color = [alpha, red, green, blue];
    if let Some(mapping) = mapping {
        let texel = mapping.at(weights, corners, states.address);
        let alpha = mapping.image.format.alpha != 0;
        color = map_blend(states.map_blend, texel, color, alpha);
    }
    if states.specular {
        let [alpha, red, green, blue] = color;
        let (red, green) = (red.saturating_add(sr), green.saturating_add(sg));
        color = [alpha, red, green, blue.saturating_add(sb)];
    }
    if states.fog {
        let weight = fog_weight(states, z, specular_alpha);
        let [_, fr, fg, fb] = states.fog_color.to_be_bytes();
        let [alpha, red, green, blue] = color;
        let (red, green) = (mix(red, fr, weight), mix(green, fg, weight));
        color = [alpha, red, green, mix(blue, fb, weight)];
    }
    if states.alpha_test && !passes(states.alpha_func, color[0].into(), states.alpha_ref) {
        return;
    }
    let depth = depth_of(z);
    let tested = canvas.depth.as_ref().filter(|_| states.z_enable);
    let kept = tested.and_then(|plane| plane.get(x, y));
    if kept.is_some_and(|kept| !passes(states.z_func, depth.into(), kept.into())) {
        return;
    }
    if states.blend {
        let Some(there) = canvas.target.get(x, y) else {
            return;
        };
        color = blend(states, color, canvas.format.read(there));
    }
    canvas.target.set(x, y, canvas.format.write(color));
    if let Some(plane) = canvas
        .depth
        .as_mut()
        .filter(|_| states.z_enable && states.z_write)
    {
        plane.set(x, y, depth);
    }
}

#[cfg(test)]
mod tests {
    use super::{Canvas, Format, Image, Plane, Shape, States, Vertex, default_state, triangle};
    use crate::sdk::{
        D3DBLEND_INVSRCALPHA, D3DBLEND_SRCALPHA, D3DCMP_NOTEQUAL, D3DCULL_CCW, D3DCULL_CW,
        D3DCULL_NONE, D3DFOG_LINEAR, D3DSHADE_FLAT, D3DTBLEND_MODULATE,
    };

    const SIDE: u32 = 8;

    fn shape() -> Shape {
        Shape {
            width: SIDE,
            height: SIDE,
            pitch: SIDE * 2,
            bottom_up: false,
        }
    }

    fn pixels() -> Vec<u8> {
        vec![0; (SIDE * SIDE * 2) as usize]
    }

    /// The states a never-set device draws by, culling none.
    fn states() -> States {
        let mut states = States::read(|_| None);
        states.cull = D3DCULL_NONE;
        states
    }

    fn corner(x: f32, y: f32, color: u32) -> Vertex {
        Vertex {
            x,
            y,
            z: 0.5,
            rhw: 1.0,
            color,
            ..Vertex::default()
        }
    }

    /// Draws `corners` by `states` on `target`: what [`triangle`] answered.
    fn draw(target: &mut [u8], states: &States, corners: [Vertex; 3]) -> bool {
        let target = Plane {
            shape: shape(),
            pixels: target,
        };
        let mut canvas = Canvas {
            target,
            format: Format::FIVE_SIX_FIVE,
            depth: None,
            texture: None,
        };
        triangle(&mut canvas, states, corners)
    }

    /// The places of the pixels not 0, row by row.
    fn lit(pixels: &[u8]) -> Vec<(u32, u32)> {
        let plane = Plane {
            shape: shape(),
            pixels: &mut pixels.to_vec(),
        };
        let mut found = Vec::new();
        for y in 0..SIDE {
            for x in 0..SIDE {
                if plane.get(x, y) != Some(0) {
                    found.push((x, y));
                }
            }
        }
        found
    }

    /// A pixel's centre is its whole place: inside, or on a top or left
    /// edge, it is drawn; on the long edge it is not. Either winding draws
    /// the same with no culling.
    #[test]
    fn a_pixel_is_drawn_inside_or_on_a_top_or_left_edge() {
        let white = 0xffff_ffff;
        let mut target = pixels();
        let corners = [
            corner(0.0, 0.0, white),
            corner(4.0, 0.0, white),
            corner(0.0, 4.0, white),
        ];
        assert!(draw(&mut target, &states(), corners));
        let mut want = Vec::new();
        for y in 0..4 {
            for x in 0..4 - y {
                want.push((x, y));
            }
        }
        assert_eq!(lit(&target), want, "10 pixels, the long edge left out");
        let mut other = pixels();
        let [a, b, c] = corners;
        assert!(draw(&mut other, &states(), [a, c, b]));
        assert_eq!(other, target);
        let plane = Plane {
            shape: shape(),
            pixels: &mut target,
        };
        assert_eq!(plane.get(0, 0), Some(0xffff));
    }

    /// `CULL_CCW`, the default, drops the corners running counter-clockwise
    /// on the screen; `CULL_CW` the clockwise ones.
    #[test]
    fn each_cull_drops_its_own_winding() {
        let clockwise = [
            corner(0.0, 0.0, !0),
            corner(4.0, 0.0, !0),
            corner(0.0, 4.0, !0),
        ];
        let [a, b, c] = clockwise;
        let counter = [a, c, b];
        let mut states = states();
        assert_eq!(default_state(22), D3DCULL_CCW);
        states.cull = D3DCULL_CCW;
        assert!(!draw(&mut pixels(), &states, counter));
        assert!(draw(&mut pixels(), &states, clockwise));
        states.cull = D3DCULL_CW;
        assert!(!draw(&mut pixels(), &states, clockwise));
        let mut target = pixels();
        assert!(draw(&mut target, &states, counter));
        assert_eq!(lit(&target).len(), 10);
    }

    /// Gouraud mixes the corners' colours, each corner's own where it
    /// stands; flat takes the first corner's everywhere.
    #[test]
    fn gouraud_mixes_the_corners_and_flat_takes_the_first() {
        let corners = [
            corner(0.0, 0.0, 0xffff_0000),
            corner(6.0, 0.0, 0xff00_ff00),
            corner(0.0, 6.0, 0xff00_00ff),
        ];
        let mut target = pixels();
        assert!(draw(&mut target, &states(), corners));
        let plane = Plane {
            shape: shape(),
            pixels: &mut target,
        };
        assert_eq!(plane.get(0, 0), Some(0xf800), "red at the first corner");
        let middle = Format::FIVE_SIX_FIVE.read(plane.get(2, 2).expect("inside"));
        assert_eq!(
            middle,
            [255, 82, 85, 82],
            "a third of each: 85 cut to its bits"
        );
        let mut flat = states();
        flat.shade = D3DSHADE_FLAT;
        let mut target = pixels();
        assert!(draw(&mut target, &flat, corners));
        let plane = Plane {
            shape: shape(),
            pixels: &mut target,
        };
        assert_eq!(plane.get(2, 2), Some(0xf800));
    }

    /// With a depth buffer, the nearer triangle stays in either order and
    /// its depth is written; with `ZWRITEENABLE` off nothing is written.
    #[test]
    fn the_depth_test_keeps_the_nearer_in_either_order() {
        let square = |z: f32, color: u32| {
            [
                Vertex {
                    z,
                    ..corner(0.0, 0.0, color)
                },
                Vertex {
                    z,
                    ..corner(8.0, 0.0, color)
                },
                Vertex {
                    z,
                    ..corner(0.0, 8.0, color)
                },
            ]
        };
        let near = square(0.25, 0xffff_0000);
        let far = square(0.75, 0xff00_00ff);
        let run = |order: [[Vertex; 3]; 2], states: &States| {
            let mut target = pixels();
            let mut depth = vec![0xff_u8; (SIDE * SIDE * 2) as usize];
            {
                let mut target = Plane {
                    shape: shape(),
                    pixels: &mut target,
                };
                let mut depth = Plane {
                    shape: shape(),
                    pixels: &mut depth,
                };
                for corners in order {
                    let mut canvas = Canvas {
                        target: target.again(),
                        format: Format::FIVE_SIX_FIVE,
                        depth: Some(depth.again()),
                        texture: None,
                    };
                    assert!(triangle(&mut canvas, states, corners));
                }
            }
            let target = Plane {
                shape: shape(),
                pixels: &mut target,
            };
            let depth = Plane {
                shape: shape(),
                pixels: &mut depth,
            };
            (target.get(1, 1), depth.get(1, 1))
        };
        let states = states();
        assert_eq!(run([far, near], &states), (Some(0xf800), Some(16384)));
        assert_eq!(run([near, far], &states), (Some(0xf800), Some(16384)));
        let mut unwritten = states;
        unwritten.z_write = false;
        assert_eq!(
            run([near, far], &unwritten),
            (Some(0x001f), Some(0xffff)),
            "the far one passes a depth never written"
        );
    }

    /// A 2 by 2 texture of 1-5-5-5 across a square, nearest: each texel
    /// 2 by 2 pixels, modulated by white; its clear texel fails the alpha
    /// test `NOTEQUAL` 0 and leaves its pixels as they were.
    #[test]
    fn a_texture_modulates_and_its_clear_texel_fails_the_alpha_test() {
        let format = Format {
            red: 0x7c00,
            green: 0x03e0,
            blue: 0x001f,
            alpha: 0x8000,
        };
        let texels: [u16; 4] = [0x7c00, 0xfc00, 0x83e0, 0x801f];
        let bytes: Vec<u8> = texels
            .iter()
            .flat_map(|texel| texel.to_le_bytes())
            .collect();
        let image = Image {
            shape: Shape {
                width: 2,
                height: 2,
                pitch: 4,
                bottom_up: false,
            },
            pixels: &bytes,
            format,
        };
        let mut states = states();
        states.texture = 1;
        states.map_blend = D3DTBLEND_MODULATE;
        states.alpha_test = true;
        states.alpha_func = D3DCMP_NOTEQUAL;
        let at = |x: f32, y: f32, u: f32, v: f32| Vertex {
            u,
            v,
            ..corner(x, y, 0xffff_ffff)
        };
        let mut target = pixels();
        {
            let mut plane = Plane {
                shape: shape(),
                pixels: &mut target,
            };
            let halves = [
                [
                    at(0.0, 0.0, 0.0, 0.0),
                    at(4.0, 0.0, 1.0, 0.0),
                    at(4.0, 4.0, 1.0, 1.0),
                ],
                [
                    at(0.0, 0.0, 0.0, 0.0),
                    at(4.0, 4.0, 1.0, 1.0),
                    at(0.0, 4.0, 0.0, 1.0),
                ],
            ];
            for corners in halves {
                let mut canvas = Canvas {
                    target: plane.again(),
                    format: Format::FIVE_SIX_FIVE,
                    depth: None,
                    texture: Some(&image),
                };
                assert!(triangle(&mut canvas, &states, corners));
            }
        }
        let plane = Plane {
            shape: shape(),
            pixels: &mut target,
        };
        let row = |y| [0, 1, 2, 3].map(|x| plane.get(x, y).expect("inside"));
        assert_eq!(row(0), [0, 0, 0xf800, 0xf800], "clear, then red");
        assert_eq!(row(1), [0, 0, 0xf800, 0xf800]);
        assert_eq!(row(2), [0x07e0, 0x07e0, 0x001f, 0x001f], "green, blue");
        assert_eq!(row(3), [0x07e0, 0x07e0, 0x001f, 0x001f]);
    }

    /// Source alpha over its inverse: half-clear red over blue.
    #[test]
    fn a_blend_mixes_source_alpha_over_what_is_there() {
        let mut target: Vec<u8> = (0..SIDE * SIDE)
            .flat_map(|_| 0x001f_u16.to_le_bytes())
            .collect();
        let mut states = states();
        states.blend = true;
        states.source = D3DBLEND_SRCALPHA;
        states.dest = D3DBLEND_INVSRCALPHA;
        let red = 0x80ff_0000;
        let corners = [
            corner(0.0, 0.0, red),
            corner(4.0, 0.0, red),
            corner(0.0, 4.0, red),
        ];
        assert!(draw(&mut target, &states, corners));
        let plane = Plane {
            shape: shape(),
            pixels: &mut target,
        };
        assert_eq!(plane.get(0, 0), Some(0x800f), "red 128, blue 127, cut");
        assert_eq!(plane.get(7, 7), Some(0x001f), "outside, as it was");
    }

    /// Linear table fog from 0 to 1: at depth one half, white goes half to
    /// the fog's black.
    #[test]
    fn linear_fog_mixes_toward_its_colour_by_depth() {
        let mut states = states();
        states.fog = true;
        states.fog_mode = D3DFOG_LINEAR;
        states.fog_start = 0.0;
        states.fog_end = 1.0;
        let white = 0xffff_ffff;
        let corners = [
            corner(0.0, 0.0, white),
            corner(4.0, 0.0, white),
            corner(0.0, 4.0, white),
        ];
        let mut target = pixels();
        assert!(draw(&mut target, &states, corners));
        let plane = Plane {
            shape: shape(),
            pixels: &mut target,
        };
        assert_eq!(plane.get(0, 0), Some(0x8410), "128 a part, cut");
    }

    /// A triangle of no area, or a corner not a number, touches nothing.
    #[test]
    fn a_triangle_of_no_area_draws_nothing() {
        let mut target = pixels();
        let line = [
            corner(0.0, 0.0, !0),
            corner(2.0, 2.0, !0),
            corner(4.0, 4.0, !0),
        ];
        assert!(!draw(&mut target, &states(), line));
        let lost = [
            corner(f32::NAN, 0.0, !0),
            corner(4.0, 0.0, !0),
            corner(0.0, 4.0, !0),
        ];
        assert!(!draw(&mut target, &states(), lost));
        assert_eq!(lit(&target), Vec::<(u32, u32)>::new());
    }
}
