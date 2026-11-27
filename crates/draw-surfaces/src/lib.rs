// SPDX-License-Identifier: MIT
//! The `DirectDraw` stand-in: the object, surfaces and palette a program reaches
//! through tables, written once over `draw`'s easel. `DirectDraw` is never
//! rebuilt: a front answers what a program reads back of a call, its return and
//! what it wrote, and draws what its pixels say. The primary surface is `draw`'s
//! screen, so a GDI call and a `DirectDraw` call see one picture.
//!
//! [`surfaces::Surfaces`] is the portable part, in a file's 32-bit numbers;
//! [`com::Com`] is the shape a program calls, the tables in `ddraw.h`'s order;
//! [`table::Row`] is one file's facts, kept in its game's rows crate; [`sdk`]
//! is `ddraw.h`'s numbers.
//!
//! The 32 fronts: `DirectDrawCreate`; the object's `SetCooperativeLevel`,
//! `SetDisplayMode`, `GetCaps`, `CreateSurface`, `CreatePalette`,
//! `RestoreDisplayMode`, `FlipToGDISurface`, `GetMonitorFrequency`,
//! `GetVerticalBlankStatus`, `Release`; the palette's `SetEntries`, `Release`;
//! the surface's `AddAttachedSurface`, `DeleteAttachedSurface`,
//! `GetAttachedSurface`, `GetSurfaceDesc`, `GetPixelFormat`, `Lock`, `Unlock`,
//! `IsLost`, `Restore`, `Flip`, `Blt`, `BltFast`, `GetDC`, `ReleaseDC`,
//! `SetPalette`, `Release`; and `IDirectDraw2`'s 3 of its own.
//!
//! The object's `QueryInterface` answers `IID_IDirectDraw2` itself, the
//! object's count one more: a second table holding the object's fronts, but
//! for its own `Release` line, a `SetDisplayMode` that takes a refresh rate
//! and flags and reads neither, and `GetAvailableVidMem`.
//!
//! A depth buffer (`DDSCAPS_ZBUFFER`) is a surface of 16 bits whatever the
//! screen's depth; attached to a surface it is counted, answered by that
//! surface's `GetAttachedSurface`, and goes when parted or when its surface
//! goes ([`surfaces::Surfaces::depth_of`]). `Blt`'s `DDBLT_DEPTHFILL` fills
//! one with the fill depth, and a colour fill onto one is refused, as Wine's.
//!
//! A plain surface's `DDSD_PIXELFORMAT` is kept at 16 bits, whatever the
//! screen's depth: any 4 sound masks, a texture's 1-5-5-5 or 4-4-4-4 among
//! them, answered back by `GetSurfaceDesc` and
//! [`surfaces::Surfaces::format_of`]; a format not kept answers
//! `DDERR_INVALIDPIXELFORMAT`.
//!
//! Every other slot of the 90 answers `DDERR_UNSUPPORTED` with one
//! `surfaces.absent` line, popping its own arguments, and is never null. Each
//! comes with its first measured caller.
//!
//! Each call writes one `imp.call` line, `c` the method as `INTERFACE::NAME`; a
//! palette's entries follow on `draw.table` lines.
//!
//! The walls, named: one object a [`surfaces::Surfaces`]; a surface asking no
//! format is the screen's depth when made, 8 bits or 16 (5-6-5), one asking 8
//! bits is made on an 8-bit screen alone, and a copying blit is of one
//! format on both sides, none converted; a depth buffer is 16 bits alone, one
//! a surface, and nothing but a depth buffer is attached; a context `GetDC`
//! lends draws as `draw`'s, its fronts' walls its own, and is refused on a
//! 16-bit surface but 5-6-5; a mode no row lists is refused; `Lock` serves the whole
//! surface alone; a write through a primary's `Lock` shows at the next present;
//! `IsLost` always answers 0, nothing here being lost; a colour key and a blit
//! effect are refused; the monitor's rate is a fixed
//! [`surfaces::MONITOR_HZ`], and the vertical blank, having no beam, turns at
//! each `GetVerticalBlankStatus`; the video memory is a fixed
//! [`surfaces::VIDEO_MEMORY`] less the screen, the surfaces made not counted;
//! a depth buffer's `GetPixelFormat` is refused; an interface is kept until its [`com::Com`] goes, so a
//! stale pointer still lands on a table; on a 64-bit host `lpSurface` is not a
//! pointer, `draw`'s own wall, so a host test writes by
//! [`surfaces::Surfaces::with_surface`].
#![cfg_attr(not(test), no_std)]

#[cfg(any(test, feature = "desk"))]
extern crate alloc;

#[cfg(any(test, feature = "desk"))]
pub mod com;
pub mod sdk;
#[cfg(any(test, feature = "desk"))]
pub mod surfaces;
pub mod table;
#[cfg(test)]
mod test_log;
#[cfg(test)]
mod tests;
