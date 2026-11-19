// SPDX-License-Identifier: MIT
//! A frame's packed sound: starting values, then a byte tree for each byte
//! of a sample and the deltas read through them. Both packed widths have
//! code; the rest is refused by name.
//!
//! An 8-bit sample rides as the high byte of a 16-bit one, its top bit
//! flipped: `(s - 128) << 8`, the widening the decoder compared against
//! answers. A delta that wraps the byte then wraps the word alike, so one
//! loop serves both widths.
use alloc::vec::Vec;

use crate::bits::Bits;
use crate::tree::ByteTree;
use crate::{Part, Refused, Track};

/// Unpacks one chunk, from its unpacked-length field on, to interleaved
/// samples, left first. A chunk whose first bit says no data gives none.
pub(crate) fn unpack(chunk: &[u8], track: &Track) -> Result<Vec<i16>, Refused> {
    let (length, packed) = chunk
        .split_first_chunk::<4>()
        .ok_or(Refused::Truncated(Part::Sound))?;
    let length = u32::from_le_bytes(*length);
    if length > track.largest_unpacked {
        return Err(Refused::SoundTooLarge);
    }
    let channels = usize::from(track.channels);
    let sixteen = track.bits == 16;
    let width = u32::from(track.bits / 8);
    let wanted = (length / width) as usize;
    if length % width != 0 || wanted % channels != 0 {
        return Err(Refused::SoundChunk);
    }
    let mut bits = Bits::new(packed, Part::Sound);
    if !bits.bit()? {
        return Ok(Vec::new());
    }
    let stereo = bits.bit()?;
    if stereo != (channels == 2) || bits.bit()? != sixteen {
        return Err(Refused::SoundChunk);
    }
    let left = trees(&mut bits, sixteen)?;
    let right = if stereo {
        trees(&mut bits, sixteen)?
    } else {
        (ByteTree::absent(), ByteTree::absent())
    };
    let mut last_right = 0;
    if stereo {
        last_right = base(&mut bits, sixteen)?;
    }
    let mut last_left = base(&mut bits, sixteen)?;
    let mut samples = Vec::with_capacity(wanted);
    if wanted == 0 {
        return Ok(samples);
    }
    samples.push(last_left);
    if stereo {
        samples.push(last_right);
    }
    while samples.len() < wanted {
        last_left = last_left.wrapping_add(delta(&left, &mut bits)?);
        samples.push(last_left);
        if stereo {
            last_right = last_right.wrapping_add(delta(&right, &mut bits)?);
            samples.push(last_right);
        }
    }
    Ok(samples)
}

/// A channel's trees, low byte's then high byte's; an 8-bit track stores
/// the high byte's alone.
fn trees(bits: &mut Bits<'_>, sixteen: bool) -> Result<(ByteTree, ByteTree), Refused> {
    let low = if sixteen {
        ByteTree::read(bits)?
    } else {
        ByteTree::absent()
    };
    Ok((low, ByteTree::read(bits)?))
}

/// A channel's starting value, its high byte first; an 8-bit track stores
/// one unsigned byte, widened here.
fn base(bits: &mut Bits<'_>, sixteen: bool) -> Result<i16, Refused> {
    let high = bits.byte()?;
    if !sixteen {
        return Ok(i16::from_le_bytes([0, high ^ 0x80]));
    }
    let low = bits.byte()?;
    Ok(i16::from_le_bytes([low, high]))
}

/// A channel's next change, its low byte first; an absent low tree reads
/// no bits and answers 0.
fn delta(trees: &(ByteTree, ByteTree), bits: &mut Bits<'_>) -> Result<i16, Refused> {
    let low = trees.0.decode(bits)?;
    let high = trees.1.decode(bits)?;
    Ok(i16::from_le_bytes([low, high]))
}
