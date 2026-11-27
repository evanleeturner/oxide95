// SPDX-License-Identifier: MIT
//! The Direct3D stand-in: the first Direct3D's object, device, viewports,
//! execute buffers and textures a program reaches through tables, over a
//! `DirectDraw` stand-in's surfaces (`draw-surfaces`). Direct3D is never
//! rebuilt: a front answers what a program reads back of a call, its return
//! and what it wrote.
//!
//! [`execute`] is the reader, an execute buffer's instructions, on any
//! target and with no allocator; [`raster`] is the drawing, one triangle by
//! a device's render states, the same; [`scene::Scene`] is the portable
//! part, in a file's 32-bit numbers; [`com::Com`] is the shape a program calls, the
//! tables in `d3d.h`'s order; [`sdk`] is the headers' numbers.
//!
//! No export makes the object: a program asks a `DirectDraw` object's
//! `QueryInterface` for `IID_IDirect3D`, and a surface's for the one device
//! [`scene::DEVICE`] or for `IID_IDirect3DTexture`, which
//! `draw-surfaces` hands to [`com::Com::query`].
//!
//! The 19 fronts: the object's `Release`, `EnumDevices`, `CreateViewport`;
//! the device's `Release`, `CreateExecuteBuffer`, `Execute`, `AddViewport`,
//! `EnumTextureFormats`, `BeginScene`, `EndScene`; the viewport's `Release`,
//! `SetViewport`; the execute buffer's `Release`, `Lock`, `Unlock`,
//! `SetExecuteData`; the texture's `Release`, `GetHandle`, `Load`.
//!
//! Every other slot of the 65 answers `DDERR_UNSUPPORTED` with one
//! `scene.absent` line, popping its own arguments, and is never null.
//!
//! Each call writes one `imp.call` line, `c` the method as
//! `INTERFACE::NAME`; an `Execute` also writes one `scene.execute` line,
//! what its reading met and the triangles it drew.
//!
//! The walls, named: one device is offered, a hardware one, its
//! description what [`raster`] draws ([`scene::device_desc`]); 3 texture
//! formats, all 16 bits, though a `DirectDraw` stand-in's surface keeps
//! 5-6-5 alone, so a texture reads opaque; no depth buffer is attached to
//! its surfaces yet, so nothing is depth-tested; an 8-bit target is not
//! drawn on; only `PROCESSVERTICES`' copy places vertices; a branch is
//! never taken; [`raster`]'s own walls; an interface is kept until its
//! [`com::Com`] goes, so a stale pointer still lands on a table; on a
//! 64-bit host a `Lock`'s `lpData` is not a pointer, so a host test writes
//! by [`scene::Scene::with_buffer`].
#![cfg_attr(not(test), no_std)]

#[cfg(any(test, feature = "desk"))]
extern crate alloc;

#[cfg(any(test, feature = "desk"))]
pub mod com;
pub mod execute;
pub mod raster;
#[cfg(any(test, feature = "desk"))]
pub mod scene;
pub mod sdk;
#[cfg(test)]
mod test_log;
#[cfg(test)]
mod tests;
