// SPDX-License-Identifier: MIT
//! `dinput.h`'s numbers, the SDK's names kept, and the sizes of its records
//! on the 32-bit targets a program's calls come from.

pub const DI_OK: u32 = 0;
/// `S_FALSE`: an `Acquire` of a device acquired, an `Unacquire` of one not.
pub const DI_NOEFFECT: u32 = 1;
/// `S_FALSE`: a buffered read after the buffer lost input.
pub const DI_BUFFEROVERFLOW: u32 = 1;
/// `ERROR_OLD_WIN_VERSION` as an `HRESULT`: a version later than 7.
pub const DIERR_OLDDIRECTINPUTVERSION: u32 = 0x8007_047e;
/// `ERROR_RMODE_APP` as an `HRESULT`: a version below 7 that none was.
pub const DIERR_BETADIRECTINPUTVERSION: u32 = 0x8007_0481;
/// `REGDB_E_CLASSNOTREG`: a device no stand-in makes.
pub const DIERR_DEVICENOTREG: u32 = 0x8004_0154;
/// `E_INVALIDARG`.
pub const DIERR_INVALIDPARAM: u32 = 0x8007_0057;
/// `ERROR_NOT_READY` as an `HRESULT`: version 0, or an object or device not
/// made or gone.
pub const DIERR_NOTINITIALIZED: u32 = 0x8007_0015;
/// `CLASS_E_NOAGGREGATION`: an outer object handed.
pub const DIERR_NOAGGREGATION: u32 = 0x8004_0110;
/// `E_NOTIMPL`: a slot or a property with no front.
pub const DIERR_UNSUPPORTED: u32 = 0x8000_4001;
/// `ERROR_READ_FAULT` as an `HRESULT`: never answered here, nothing being
/// lost; a caller compares a read's answer with it.
pub const DIERR_INPUTLOST: u32 = 0x8007_001e;
/// `ERROR_BUSY` as an `HRESULT`: a change asked of a device acquired.
pub const DIERR_ACQUIRED: u32 = 0x8007_00aa;
/// `ERROR_INVALID_ACCESS` as an `HRESULT`: a read of a device not acquired.
pub const DIERR_NOTACQUIRED: u32 = 0x8007_000c;
/// A buffered read of a device whose buffer size is 0.
pub const DIERR_NOTBUFFERED: u32 = 0x8004_0207;
/// A null pointer where a record or a word is asked, as Wine answers it.
pub const E_POINTER: u32 = 0x8000_4003;

/// The versions `DirectInputCreateA` takes, Wine's 3 to 7: one later
/// answers [`DIERR_OLDDIRECTINPUTVERSION`], another below
/// [`DIERR_BETADIRECTINPUTVERSION`], 0 [`DIERR_NOTINITIALIZED`].
pub const VERSIONS: [u32; 7] = [0x0300, 0x0500, 0x050a, 0x05b2, 0x0602, 0x061a, 0x0700];

pub const DISCL_EXCLUSIVE: u32 = 0x1;
pub const DISCL_NONEXCLUSIVE: u32 = 0x2;
pub const DISCL_FOREGROUND: u32 = 0x4;
pub const DISCL_BACKGROUND: u32 = 0x8;
/// `GetDeviceData`'s flag: the events read and left in the buffer.
pub const DIGDD_PEEK: u32 = 0x1;
/// `MAKEDIPROP(1)`: the property is its number, not a GUID's place.
pub const DIPROP_BUFFERSIZE: u32 = 1;
/// A property header's `dwHow` for the device as a whole.
pub const DIPH_DEVICE: u32 = 0;
/// `GetDeviceData`'s count for every event waiting.
pub const INFINITE: u32 = u32::MAX;

/// `sizeof(DIDATAFORMAT)`: 5 words and a pointer.
pub const DATA_FORMAT_SIZE: u32 = 0x18;
/// `sizeof(DIOBJECTDATAFORMAT)`: a pointer and 3 words.
pub const OBJECT_FORMAT_SIZE: u32 = 0x10;
/// The words of a `DIDATAFORMAT` read: `dwSize`, `dwObjSize`, `dwFlags`,
/// `dwDataSize` and `dwNumObjs`; `rgodf` is not.
pub const FORMAT_WORDS: usize = 5;
pub const FORMAT_DATA_SIZE: usize = 3;
/// `sizeof(DIPROPHEADER)`.
pub const PROP_HEADER_SIZE: u32 = 0x10;
/// `sizeof(DIPROPDWORD)`: the header and `dwData`.
pub const PROP_DWORD_SIZE: u32 = 0x14;
/// The words of a `DIPROPDWORD`: `dwSize`, `dwHeaderSize`, `dwObj`, `dwHow`,
/// `dwData`.
pub const PROP_DWORD_WORDS: usize = 5;
pub const PROP_OBJ: usize = 2;
pub const PROP_HOW: usize = 3;
pub const PROP_DATA: usize = 4;
/// `sizeof(DIDEVICEOBJECTDATA)` before version 8: `dwOfs`, `dwData`,
/// `dwTimeStamp`, `dwSequence`.
pub const OBJECT_DATA_SIZE: u32 = 0x10;
/// The bytes of a keyboard's state, `c_dfDIKeyboard`'s `dwDataSize`.
pub const KEYBOARD_BYTES: usize = 256;
/// A key's byte, and an event's `dwData`, while it is down.
pub const KEY_DOWN: u8 = 0x80;

/// A GUID's 16 bytes as `DEFINE_GUID` writes it: the first 3 fields
/// little-endian, then the 8 bytes.
#[must_use]
pub const fn guid(first: u32, second: u16, third: u16, last: [u8; 8]) -> [u8; 16] {
    let mut bytes = [0; 16];
    let (head, middle, tail) = (
        first.to_le_bytes(),
        second.to_le_bytes(),
        third.to_le_bytes(),
    );
    let mut at = 0;
    while at < 4 {
        bytes[at] = head[at];
        at += 1;
    }
    bytes[4] = middle[0];
    bytes[5] = middle[1];
    bytes[6] = tail[0];
    bytes[7] = tail[1];
    let mut at = 0;
    while at < 8 {
        bytes[8 + at] = last[at];
        at += 1;
    }
    bytes
}

/// The last 8 bytes every system device's GUID shares.
const SYSTEM: [u8; 8] = [0xbf, 0xc7, 0x44, 0x45, 0x53, 0x54, 0x00, 0x00];

pub const GUID_SYS_MOUSE: [u8; 16] = guid(0x6f1d_2b60, 0xd5a0, 0x11cf, SYSTEM);
pub const GUID_SYS_KEYBOARD: [u8; 16] = guid(0x6f1d_2b61, 0xd5a0, 0x11cf, SYSTEM);
pub const GUID_SYS_KEYBOARD_EM: [u8; 16] = guid(0x6f1d_2b82, 0xd5a0, 0x11cf, SYSTEM);
pub const GUID_SYS_KEYBOARD_EM2: [u8; 16] = guid(0x6f1d_2b83, 0xd5a0, 0x11cf, SYSTEM);
/// The keyboard's 3 names, each made a keyboard, as Wine's `CreateDevice`.
pub const KEYBOARDS: [[u8; 16]; 3] = [
    GUID_SYS_KEYBOARD,
    GUID_SYS_KEYBOARD_EM,
    GUID_SYS_KEYBOARD_EM2,
];

/// A GUID's 16 bytes as the 4 little-endian words a line shows.
#[must_use]
pub fn guid_words(guid: &[u8; 16]) -> [u32; 4] {
    let mut words = [0; 4];
    for (word, bytes) in words.iter_mut().zip(guid.chunks_exact(4)) {
        *word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    words
}
