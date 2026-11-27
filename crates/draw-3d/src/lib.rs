// SPDX-License-Identifier: MIT
//! The Direct3D stand-in: the first Direct3D's object, device, viewports,
//! execute buffers and textures a program reaches through tables, over a
//! `DirectDraw` stand-in's surfaces (`draw-surfaces`). Direct3D is never
//! rebuilt: a front answers what a program reads back of a call, its return
//! and what it wrote.
//!
//! [`execute`] is the reader, an execute buffer's instructions, on any
//! target and with no allocator; [`scene::Scene`] is the portable part, in a
//! file's 32-bit numbers; [`com::Com`] is the shape a program calls, the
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
//! what its reading met.
//!
//! The walls, named: nothing is drawn yet, an `Execute` reading its
//! instructions and keeping the render states they set, and the drawing the
//! next step; one device is offered, a hardware one, its description what
//! that drawing will serve ([`scene::device_desc`]); 3 texture formats, all
//! 16 bits; a branch is never taken; an execute's vertices are placed, not
//! read; an interface is kept until its [`com::Com`] goes, so a stale
//! pointer still lands on a table; on a 64-bit host a `Lock`'s `lpData` is
//! not a pointer, so a host test writes by [`scene::Scene::with_buffer`].
#![cfg_attr(not(test), no_std)]

#[cfg(any(test, feature = "desk"))]
extern crate alloc;

#[cfg(any(test, feature = "desk"))]
pub mod com;
pub mod execute;
#[cfg(any(test, feature = "desk"))]
pub mod scene;
pub mod sdk;
#[cfg(test)]
mod test_log;
#[cfg(test)]
mod tests;
