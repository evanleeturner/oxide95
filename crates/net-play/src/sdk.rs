// SPDX-License-Identifier: MIT
//! `dplay.h`'s answers, flags, GUIDs and session description, the SDK's names
//! kept. The names and what each means are Microsoft's DirectX reference for
//! the two creators, for `Open`, `Close` and `GetCaps`, and its return values
//! page; the generic COM numbers are Microsoft's COM error codes page; the
//! `DirectPlay` numbers, which no Microsoft page read here gives, are the
//! header's `MAKE_DPHRESULT(n)` under `DirectPlay`'s facility, `0x877`, and its
//! flags' `#define`s. The GUIDs are the header's `DEFINE_GUID` numbers, laid
//! out as a GUID lies in memory.

/// `DP_OK`, COM's `S_OK`.
pub const DP_OK: u32 = 0;
/// `DPERR_UNAVAILABLE`, `MAKE_DPHRESULT(250)`: no `DirectPlay` object could
/// be made.
pub const DPERR_UNAVAILABLE: u32 = 0x8877_00fa;
/// `DPERR_INVALIDOBJECT`, `MAKE_DPHRESULT(130)`: a call on an object already
/// released.
pub const DPERR_INVALIDOBJECT: u32 = 0x8877_0082;
/// `DPERR_INVALIDPARAMS`, COM's `E_INVALIDARG`.
pub const DPERR_INVALIDPARAMS: u32 = 0x8007_0057;
/// `DPERR_OUTOFMEMORY`, COM's `E_OUTOFMEMORY`.
pub const DPERR_OUTOFMEMORY: u32 = 0x8007_000e;
/// `DPERR_UNSUPPORTED`, COM's `E_NOTIMPL`: a slot with no front.
pub const DPERR_UNSUPPORTED: u32 = 0x8000_4001;
/// `DPERR_NOINTERFACE`, COM's `E_NOINTERFACE`: a `QueryInterface` for an
/// interface not served.
pub const DPERR_NOINTERFACE: u32 = 0x8000_4002;
/// `CLASS_E_NOAGGREGATION`: the object takes no outer `IUnknown`.
pub const CLASS_E_NOAGGREGATION: u32 = 0x8004_0110;
/// `DPERR_ALREADYINITIALIZED`, `MAKE_DPHRESULT(5)`: "This object is already
/// initialized"; `Open`'s page, a session already open on the object.
pub const DPERR_ALREADYINITIALIZED: u32 = 0x8877_0005;
/// `DPERR_INVALIDFLAGS`, `MAKE_DPHRESULT(120)`: "The flags passed to this
/// method are invalid."
pub const DPERR_INVALIDFLAGS: u32 = 0x8877_0078;
/// `DPERR_NOCONNECTION`, `MAKE_DPHRESULT(170)`: "No communication link was
/// established."
pub const DPERR_NOCONNECTION: u32 = 0x8877_00aa;
/// `DPERR_NOSESSIONS`, `MAKE_DPHRESULT(220)`: "There are no existing sessions
/// for this game."
pub const DPERR_NOSESSIONS: u32 = 0x8877_00dc;
/// `DPERR_TIMEOUT`, `MAKE_DPHRESULT(240)`: "The operation could not be
/// completed in the specified time."
pub const DPERR_TIMEOUT: u32 = 0x8877_00f0;
/// `DPERR_NONEWPLAYERS`, `MAKE_DPHRESULT(330)`: "The session is not accepting
/// any new players."
pub const DPERR_NONEWPLAYERS: u32 = 0x8877_014a;

/// `Open`'s flags: one and only one.
pub const DPOPEN_JOIN: u32 = 0x01;
pub const DPOPEN_CREATE: u32 = 0x02;
/// `DPOPEN_RETURNSTATUS`, `DPENUMSESSIONS_RETURNSTATUS`'s number: no dialog,
/// `DPERR_CONNECTING` until the connection is made.
pub const DPOPEN_RETURNSTATUS: u32 = 0x80;

/// A `DPSESSIONDESC2`'s flags, the ones a front judges.
pub const DPSESSION_NEWPLAYERSDISABLED: u32 = 0x0001;
pub const DPSESSION_MIGRATEHOST: u32 = 0x0004;
pub const DPSESSION_JOINDISABLED: u32 = 0x0020;
pub const DPSESSION_KEEPALIVE: u32 = 0x0040;
pub const DPSESSION_SECURESERVER: u32 = 0x0100;
pub const DPSESSION_PRIVATE: u32 = 0x0200;
pub const DPSESSION_PASSWORDREQUIRED: u32 = 0x0400;
pub const DPSESSION_MULTICASTSERVER: u32 = 0x0800;
pub const DPSESSION_CLIENTSERVER: u32 = 0x1000;

/// `GetCaps`' one flag: the capabilities for guaranteed messages.
pub const DPGETCAPS_GUARANTEED: u32 = 0x01;
/// A `DPCAPS`' flags, the ones a front sets.
pub const DPCAPS_ISHOST: u32 = 0x02;
pub const DPCAPS_GUARANTEEDSUPPORTED: u32 = 0x40;

/// `sizeof(DPSESSIONDESC2)` on a 32-bit target, the `dwSize` a program sets.
pub const SESSION_DESC_BYTES: u32 = 0x50;
/// `sizeof(DPCAPS)`, 10 words on every target.
pub const CAPS_BYTES: u32 = 0x28;

/// A `DPSESSIONDESC2` as a program lays it, its two texts pointers: 0x50
/// bytes on a 32-bit target. The ANSI interface's, so each text is ANSI.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SessionDesc {
    pub size: u32,
    pub flags: u32,
    pub instance: [u8; 16],
    pub application: [u8; 16],
    pub max_players: u32,
    pub current_players: u32,
    pub name: *const u8,
    pub password: *const u8,
    pub reserved: [u32; 2],
    pub user: [u32; 4],
}

// The description's shape against `dplay.h`: its words' offsets, and on a
// 32-bit target its texts' and its size.
const _: () = {
    use core::mem::{offset_of, size_of};
    assert!(offset_of!(SessionDesc, instance) == 0x08);
    assert!(offset_of!(SessionDesc, application) == 0x18);
    assert!(offset_of!(SessionDesc, max_players) == 0x28);
    if size_of::<usize>() == 4 {
        assert!(offset_of!(SessionDesc, name) == 0x30);
        assert!(offset_of!(SessionDesc, password) == 0x34);
        assert!(size_of::<SessionDesc>() == SESSION_DESC_BYTES as usize);
    }
};

/// A GUID's 16 bytes from `DEFINE_GUID`'s numbers: the first 3 little-endian,
/// the last 8 as they are.
const fn guid(first: u32, second: u16, third: u16, last: [u8; 8]) -> [u8; 16] {
    let a = first.to_le_bytes();
    let b = second.to_le_bytes();
    let c = third.to_le_bytes();
    [
        a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], last[0], last[1], last[2], last[3],
        last[4], last[5], last[6], last[7],
    ]
}

/// `IID_IDirectPlay`: the creator's interface, and what its `QueryInterface`
/// answers itself for.
pub const IID_IDIRECTPLAY: [u8; 16] = guid(
    0x5454_e9a0,
    0xdb65,
    0x11ce,
    [0x92, 0x1c, 0x00, 0xaa, 0x00, 0x6c, 0x49, 0x72],
);
/// `IID_IDirectPlay2A`: the session object, ANSI text.
pub const IID_IDIRECTPLAY2A: [u8; 16] = guid(
    0x9d46_0580,
    0xa822,
    0x11cf,
    [0x96, 0x0c, 0x00, 0x80, 0xc7, 0x53, 0x4e, 0x82],
);
/// `IID_IDirectPlay3A`: the session object, ANSI text, `IDirectPlay2A`'s 32
/// slots and 15 more.
pub const IID_IDIRECTPLAY3A: [u8; 16] = guid(
    0x133e_fe41,
    0x32dc,
    0x11d0,
    [0x9c, 0xfb, 0x00, 0xa0, 0xc9, 0x0a, 0x43, 0xcb],
);

/// `DPSPGUID_IPX`, the header's `{685BC400-9D2C-11cf-A9CD-00AA006886E3}`.
pub const DPSPGUID_IPX: [u8; 16] = guid(
    0x685b_c400,
    0x9d2c,
    0x11cf,
    [0xa9, 0xcd, 0x00, 0xaa, 0x00, 0x68, 0x86, 0xe3],
);
/// `DPSPGUID_TCPIP`, the header's `{36E95EE0-8577-11cf-960C-0080C7534E82}`.
pub const DPSPGUID_TCPIP: [u8; 16] = guid(
    0x36e9_5ee0,
    0x8577,
    0x11cf,
    [0x96, 0x0c, 0x00, 0x80, 0xc7, 0x53, 0x4e, 0x82],
);
/// `DPSPGUID_SERIAL`, the header's `{0F1D6860-88D9-11cf-9C4E-00A0C905425E}`.
pub const DPSPGUID_SERIAL: [u8; 16] = guid(
    0x0f1d_6860,
    0x88d9,
    0x11cf,
    [0x9c, 0x4e, 0x00, 0xa0, 0xc9, 0x05, 0x42, 0x5e],
);
/// `DPSPGUID_MODEM`, the header's `{44EAA760-CB68-11cf-9C4E-00A0C905425E}`.
pub const DPSPGUID_MODEM: [u8; 16] = guid(
    0x44ea_a760,
    0xcb68,
    0x11cf,
    [0x9c, 0x4e, 0x00, 0xa0, 0xc9, 0x05, 0x42, 0x5e],
);

/// The service providers a creator binds, the 4 `DirectPlay` shipped with, as
/// the header names them; every one is served by the same transport.
pub const PROVIDERS: [[u8; 16]; 4] = [
    DPSPGUID_IPX,
    DPSPGUID_TCPIP,
    DPSPGUID_SERIAL,
    DPSPGUID_MODEM,
];
