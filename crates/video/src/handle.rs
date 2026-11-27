// SPDX-License-Identifier: MIT
//! The block a caller reads through the pointer `smack_open` gave it. The first
//! three fields sit where the clip's own header holds them; the frame number and
//! the four rectangle fields where copies of RAD's SDK header place them.
use core::mem::offset_of;

/// A palette's bytes: red, green and blue an entry, 256 entries.
pub const PALETTE_BYTES: usize = 768;

/// What a caller reads back: 10 fields at fixed offsets, the rest reserved.
#[repr(C)]
#[derive(Debug)]
pub struct Handle {
    reserved_head: u32,
    /// `+0x4`: pixels across.
    pub width: u32,
    /// `+0x8`: pixels down.
    pub height: u32,
    /// `+0xc`: frames in the clip.
    pub frames: u32,
    reserved_middle: [u8; 0x58],
    /// `+0x68`: 1 when the frame just painted changed the palette, else 0.
    pub palette_changed: u32,
    /// `+0x6c`: the palette as it now stands.
    pub palette: [u8; PALETTE_BYTES],
    reserved_tail: [u8; 0x8],
    /// `+0x374`: the frame `smack_do_frame` paints next, from 0, as the cursor
    /// stands: 0 at open, one on at each `smack_next_frame`, stopping at the
    /// frame count, and the frame landed on at a `smack_goto`. Read between a
    /// paint and the next move, it is the frame just painted, so a caller that
    /// stops when the frame count less it is 1 stops after the last frame.
    pub frame: u32,
    reserved_sizes: [u8; 0x8],
    /// `+0x380`: the left edge of the rectangle `smack_to_buffer_rect` last
    /// answered, in the clip's pixels.
    pub rect_left: u32,
    /// `+0x384`: its top edge.
    pub rect_top: u32,
    /// `+0x388`: its width.
    pub rect_width: u32,
    /// `+0x38c`: its height.
    pub rect_height: u32,
}

const _: () = {
    assert!(offset_of!(Handle, width) == 0x4);
    assert!(offset_of!(Handle, height) == 0x8);
    assert!(offset_of!(Handle, frames) == 0xc);
    assert!(offset_of!(Handle, palette_changed) == 0x68);
    assert!(offset_of!(Handle, palette) == 0x6c);
    assert!(offset_of!(Handle, frame) == 0x374);
    assert!(offset_of!(Handle, rect_left) == 0x380);
    assert!(offset_of!(Handle, rect_top) == 0x384);
    assert!(offset_of!(Handle, rect_width) == 0x388);
    assert!(offset_of!(Handle, rect_height) == 0x38c);
};

impl Handle {
    /// A clip's handle before its first frame.
    pub(crate) const fn new(width: u32, height: u32, frames: u32) -> Self {
        Self {
            reserved_head: 0,
            width,
            height,
            frames,
            reserved_middle: [0; 0x58],
            palette_changed: 0,
            palette: [0; PALETTE_BYTES],
            reserved_tail: [0; 0x8],
            frame: 0,
            reserved_sizes: [0; 0x8],
            rect_left: 0,
            rect_top: 0,
            rect_width: 0,
            rect_height: 0,
        }
    }
}
