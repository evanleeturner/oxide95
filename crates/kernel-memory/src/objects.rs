// SPDX-License-Identifier: MIT
//! KERNEL32's memory objects: `LocalAlloc`, `LocalFree`, `GlobalAlloc`,
//! `GlobalFree`, `GlobalLock`, `GlobalUnlock` and `GlobalHandle`, one
//! front over the crate's [`Memory`] seam. Microsoft calls the two
//! families "essentially the same": a memory object, its handle, and a
//! lock count. So one table serves all 7 names, and either free releases
//! either family's object; the line names the call. Each call writes one
//! `imp.call` line: `c` the import, `a` its arguments, `h` the heap, `v`
//! the value returned, and `e` the last error where the call wrote one.
//!
//! | Call | Answer |
//! | --- | --- |
//! | `LocalAlloc`, `GlobalAlloc` | a new handle, or null with `ERROR_NOT_ENOUGH_MEMORY` (8) |
//! | `LocalFree`, `GlobalFree` | null, a locked object included; null in, null out; an unknown handle answers itself with `ERROR_INVALID_HANDLE` (6) |
//! | `GlobalLock` | fixed: the handle; movable: the block, its count up by 1; discarded: null; unknown: null with 6 |
//! | `GlobalUnlock` | fixed: TRUE; still locked: TRUE; now unlocked: 0 with `NO_ERROR`; already unlocked: 0 with `ERROR_NOT_LOCKED` (158); unknown: 0 with 6 |
//! | `GlobalHandle` | a fixed object's pointer: itself; a movable object's block: its handle; any other: null with 6 |
//!
//! The rules, from each call's Microsoft Learn page (read 11-18, for
//! meaning only), the values from `windows` 0.62.2:
//!
//! - **The flags served:** fixed (0), `MOVEABLE` (0x2) and `ZEROINIT`
//!   (0x40), one value in both families. Microsoft ignores the rest ("They
//!   are ignored."), and so does the front; the line's `a` still shows
//!   them.
//! - **A fixed object's handle is its pointer:** "the value of the
//!   returned pointer is equal to the value of the specified handle." Its
//!   lock count stays 0.
//! - **A movable object's handle is never a block's address.** It is the
//!   address of a 4-byte slot the memory hands out and takes back with
//!   the object, so no handle equals a pointer on any back. Nothing is
//!   kept in the slot: what Windows keeps behind its handles is not
//!   claimed. Zero bytes gives a handle "marked as discarded", with no
//!   block.
//! - **Nothing moves.** The front never compacts, so a movable block keeps
//!   the address its first lock answered.
//! - **The last error is the stand-in's choice wherever Microsoft names
//!   none:** 8 for a refused block, 6 for an unknown handle or pointer.
//!   `ERROR_NOT_LOCKED` and `NO_ERROR` are Microsoft's own, `GlobalUnlock`'s.
//!   A discarded object's lock writes none.

use alloc::collections::BTreeMap;
use core::cell::RefCell;
use core::ptr::null_mut;

use oxide_trace::{Args, Shown};

use crate::Memory;

/// `GMEM_MOVEABLE`, and `LMEM_MOVEABLE`: one value.
const MOVABLE: u32 = 0x2;
/// `GMEM_ZEROINIT`, and `LMEM_ZEROINIT`: one value.
const ZERO_INIT: u32 = 0x40;
const NO_ERROR: u32 = 0;
const ERROR_INVALID_HANDLE: u32 = 6;
const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
const ERROR_NOT_LOCKED: u32 = 158;
/// The bytes a movable object's handle takes: one 32-bit word.
const SLOT: u32 = 4;

/// One live memory object.
struct Object {
    /// The block; null for a movable object of zero bytes, the discarded.
    block: *mut u8,
    /// The slot whose address is a movable object's handle; null for a
    /// fixed object, whose handle is its block.
    slot: *mut u8,
    /// The lock count: a fixed object's stays 0.
    locks: u32,
}

impl Object {
    fn handle(&self) -> *mut u8 {
        if self.slot.is_null() {
            self.block
        } else {
            self.slot
        }
    }
}

/// The memory objects of one memory: each live object's block, handle
/// and lock count, kept by handle.
pub struct MemoryObjects<M> {
    memory: M,
    objects: RefCell<BTreeMap<usize, Object>>,
}

impl<M: Memory> MemoryObjects<M> {
    pub const fn new(memory: M) -> Self {
        Self {
            memory,
            objects: RefCell::new(BTreeMap::new()),
        }
    }

    /// The memory the objects' blocks come from.
    pub const fn memory(&self) -> &M {
        &self.memory
    }

    /// `LocalAlloc`: a new object of `bytes`, fixed or movable by `flags`.
    pub fn local_alloc(&self, flags: u32, bytes: u32) -> *mut u8 {
        self.alloc("KERNEL32!LocalAlloc", flags, bytes)
    }

    /// `GlobalAlloc`: as [`MemoryObjects::local_alloc`].
    pub fn global_alloc(&self, flags: u32, bytes: u32) -> *mut u8 {
        self.alloc("KERNEL32!GlobalAlloc", flags, bytes)
    }

    /// `LocalFree`: the object released; null on success.
    pub fn local_free(&self, handle: *mut u8) -> *mut u8 {
        self.free("KERNEL32!LocalFree", handle)
    }

    /// `GlobalFree`: as [`MemoryObjects::local_free`].
    pub fn global_free(&self, handle: *mut u8) -> *mut u8 {
        self.free("KERNEL32!GlobalFree", handle)
    }

    /// `GlobalLock`: the object's first byte; a movable object's count up
    /// by 1.
    pub fn global_lock(&self, handle: *mut u8) -> *mut u8 {
        let answer = match self.objects.borrow_mut().get_mut(&handle.addr()) {
            None => None,
            Some(object) if object.slot.is_null() => Some(object.block),
            Some(object) if object.block.is_null() => Some(null_mut()),
            Some(object) => {
                object.locks = object.locks.saturating_add(1);
                Some(object.block)
            }
        };
        let (pointer, error) = answer.map_or((null_mut(), Some(ERROR_INVALID_HANDLE)), |pointer| {
            (pointer, None)
        });
        self.answer(
            "KERNEL32!GlobalLock",
            [oxide_trace::__shown!(handle)],
            &oxide_trace::__shown!(pointer),
            error,
        );
        pointer
    }

    /// `GlobalUnlock`: a movable object's count down by 1; nonzero while
    /// it stays locked.
    pub fn global_unlock(&self, handle: *mut u8) -> i32 {
        let (answer, error) = match self.objects.borrow_mut().get_mut(&handle.addr()) {
            None => (0, Some(ERROR_INVALID_HANDLE)),
            Some(object) if object.slot.is_null() => (1, None),
            Some(object) if object.locks == 0 => (0, Some(ERROR_NOT_LOCKED)),
            Some(object) => {
                object.locks -= 1;
                if object.locks == 0 {
                    (0, Some(NO_ERROR))
                } else {
                    (1, None)
                }
            }
        };
        self.answer(
            "KERNEL32!GlobalUnlock",
            [oxide_trace::__shown!(handle)],
            &oxide_trace::__shown!(answer),
            error,
        );
        answer
    }

    /// `GlobalHandle`: the handle of the object whose block starts at
    /// `pointer`.
    pub fn global_handle(&self, pointer: *mut u8) -> *mut u8 {
        let found = if pointer.is_null() {
            None
        } else {
            self.objects
                .borrow()
                .values()
                .find(|object| object.block == pointer)
                .map(Object::handle)
        };
        let (handle, error) = found.map_or((null_mut(), Some(ERROR_INVALID_HANDLE)), |handle| {
            (handle, None)
        });
        self.answer(
            "KERNEL32!GlobalHandle",
            [oxide_trace::__shown!(pointer)],
            &oxide_trace::__shown!(handle),
            error,
        );
        handle
    }

    /// Both families' alloc: a fixed object's handle is its block, a
    /// movable one's its slot.
    fn alloc(&self, name: &'static str, flags: u32, bytes: u32) -> *mut u8 {
        let zeroed = flags & ZERO_INIT != 0;
        let object = if flags & MOVABLE == 0 {
            self.fixed(bytes, zeroed)
        } else {
            self.movable(bytes, zeroed)
        };
        let handle = object.map_or(null_mut(), |object| {
            let handle = object.handle();
            self.objects.borrow_mut().insert(handle.addr(), object);
            handle
        });
        let error = handle.is_null().then_some(ERROR_NOT_ENOUGH_MEMORY);
        self.answer(
            name,
            [oxide_trace::__shown!(flags), oxide_trace::__shown!(bytes)],
            &oxide_trace::__shown!(handle),
            error,
        );
        handle
    }

    fn fixed(&self, bytes: u32, zeroed: bool) -> Option<Object> {
        let block = self.memory.alloc(bytes, zeroed);
        (!block.is_null()).then_some(Object {
            block,
            slot: null_mut(),
            locks: 0,
        })
    }

    /// A slot, then the block; a refused block gives the slot back.
    #[allow(
        unsafe_code,
        reason = "the slot goes back through the seam's own unsafe call"
    )]
    fn movable(&self, bytes: u32, zeroed: bool) -> Option<Object> {
        let slot = self.memory.alloc(SLOT, false);
        if slot.is_null() {
            return None;
        }
        let block = if bytes == 0 {
            null_mut()
        } else {
            self.memory.alloc(bytes, zeroed)
        };
        if bytes != 0 && block.is_null() {
            // SAFETY: the slot came from this memory just above and is
            // released once, here.
            unsafe { self.memory.release(slot) };
            return None;
        }
        Some(Object {
            block,
            slot,
            locks: 0,
        })
    }

    /// Both families' free: the object's block and slot released.
    fn free(&self, name: &'static str, handle: *mut u8) -> *mut u8 {
        let (answer, error) = if handle.is_null() {
            (null_mut(), None)
        } else {
            let removed = self.objects.borrow_mut().remove(&handle.addr());
            match removed {
                Some(object) => {
                    self.release(&object);
                    (null_mut(), None)
                }
                None => (handle, Some(ERROR_INVALID_HANDLE)),
            }
        };
        self.answer(
            name,
            [oxide_trace::__shown!(handle)],
            &oxide_trace::__shown!(answer),
            error,
        );
        answer
    }

    /// An object's block and slot handed back, whichever it has.
    #[allow(
        unsafe_code,
        reason = "the blocks go back through the seam's own unsafe call"
    )]
    fn release(&self, object: &Object) {
        for block in [object.block, object.slot] {
            if !block.is_null() {
                // SAFETY: the table holds only blocks this memory made, and
                // the object left it before this release, so none goes
                // back twice.
                unsafe { self.memory.release(block) };
            }
        }
    }

    /// Writes `error` as the last error, if the call wrote one, then the
    /// call's line around it.
    fn answer<const N: usize>(
        &self,
        name: &'static str,
        arguments: [Shown<'_>; N],
        value: &Shown<'_>,
        error: Option<u32>,
    ) {
        if let Some(code) = error {
            self.memory.fail(code);
        }
        let heap = self.memory.heap();
        self.memory.quiet(|| match error {
            Some(code) => log::debug!(
                c = name, a:% = Args(arguments), h:% = oxide_trace::__shown!(heap),
                v:% = value, e:% = oxide_trace::__shown!(code), by = "kernel-memory"; "imp.call"
            ),
            None => log::debug!(
                c = name, a:% = Args(arguments), h:% = oxide_trace::__shown!(heap),
                v:% = value, by = "kernel-memory"; "imp.call"
            ),
        });
    }
}
