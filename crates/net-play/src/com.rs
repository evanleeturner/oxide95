// SPDX-License-Identifier: MIT
//! The shape a program calls: an interface whose first word is its table, the
//! tables in `dplay.h`'s order, each slot `extern "system"`, stdcall on a 32-bit
//! Windows, so a front pops its own arguments as the caller expects.
//!
//! A program reads `*(*object + offset)` and calls it with the object first.
//! Every slot holds a function: a served one its front, the others a stub of the
//! slot's argument count ([`crate::Front::absent`]), never null.
//!
//! [`Com::direct_play_create`] is where a target's exported `DirectPlayCreate`
//! lands. It hands out the creator's interface, [`PlayTable`]; that one's
//! `QueryInterface` hands out the session's, [`SessionTable`]. A [`Com`] lives as
//! long as the program, hence its `'static`, and keeps every interface it made,
//! so a pointer to an object released still lands on a table.
//!
//! The session's `Open` reads the program's `DPSESSIONDESC2` whole only when its
//! first word is a 32-bit description's size, 0x50, and its name only for a
//! create, up to its NUL or [`NAME_MAX`] bytes; `GetCaps` reads the record's
//! first word, and writes all 10 only on `DP_OK`.
#![expect(
    unsafe_code,
    reason = "the seam a program's raw calls land on: each front reads its pointers"
)]

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use core::cell::RefCell;
use core::ffi::c_void;
use core::mem::{offset_of, size_of};

use alloc::vec::Vec;

use crate::sdk::{CAPS_BYTES, DP_OK, DPOPEN_CREATE, SESSION_DESC_BYTES, SessionDesc};
use crate::wire::NAME_MAX;
use crate::{Asked, Back, Front, Kind};

const PLAY: u8 = 0;
const SESSION: u8 = 1;

/// The kind a stub's tag names.
const fn kind_of(tag: u8) -> Kind {
    if tag == PLAY {
        Kind::Play
    } else {
        Kind::Session
    }
}

pub type This<B> = *mut Interface<B>;
/// A slot's function by its arguments, `this` counted.
type Absent1<B> = unsafe extern "system" fn(This<B>) -> u32;
type Absent2<B> = unsafe extern "system" fn(This<B>, u32) -> u32;
type Absent3<B> = unsafe extern "system" fn(This<B>, u32, u32) -> u32;
type Absent4<B> = unsafe extern "system" fn(This<B>, u32, u32, u32) -> u32;
type Absent5<B> = unsafe extern "system" fn(This<B>, u32, u32, u32, u32) -> u32;
type Absent6<B> = unsafe extern "system" fn(This<B>, u32, u32, u32, u32, u32) -> u32;
type Absent7<B> = unsafe extern "system" fn(This<B>, u32, u32, u32, u32, u32, u32) -> u32;
/// `QueryInterface`: the IID, the word for the answer.
type Query<B> = unsafe extern "system" fn(This<B>, *const [u8; 16], *mut *mut c_void) -> u32;
/// `AddRef` and `Release`: the count after.
type Count<B> = unsafe extern "system" fn(This<B>) -> u32;
/// The session's `Open`: the description, the flags.
type Open<B> = unsafe extern "system" fn(This<B>, *const SessionDesc, u32) -> u32;
/// The session's `Close`.
type Close<B> = unsafe extern "system" fn(This<B>) -> u32;
/// The session's `GetCaps`: the record, the flags.
type Caps<B> = unsafe extern "system" fn(This<B>, *mut [u32; 10], u32) -> u32;

/// The interfaces handed out, by kind and object; a box's address never moves.
type Made<B> = BTreeMap<(Kind, u32), Box<Interface<B>>>;

/// An object's interface as a program holds it: the table first.
#[repr(C)]
pub struct Interface<B: 'static> {
    pub(crate) table: *const (),
    com: *const Com<B>,
    kind: Kind,
    object: u32,
}

/// One program's [`Front`] and the interfaces handed out for its objects.
pub struct Com<B: 'static> {
    front: Front<B>,
    made: RefCell<Made<B>>,
}

impl<B: Back + 'static> Com<B> {
    #[must_use]
    pub const fn new(front: Front<B>) -> Self {
        Self {
            front,
            made: RefCell::new(BTreeMap::new()),
        }
    }

    #[must_use]
    pub const fn front(&self) -> &Front<B> {
        &self.front
    }

    /// The one interface of `kind` on `object`, made at its first asking and
    /// kept until this goes.
    fn interface(&'static self, kind: Kind, object: u32) -> This<B> {
        let table = match kind {
            Kind::Play => core::ptr::from_ref(PlayTable::<B>::STATIC).cast(),
            Kind::Session => core::ptr::from_ref(SessionTable::<B>::STATIC).cast(),
        };
        let mut made = self.made.borrow_mut();
        let kept = made.entry((kind, object)).or_insert_with(|| {
            Box::new(Interface {
                table,
                com: self,
                kind,
                object,
            })
        });
        &raw mut **kept
    }

    /// `DirectPlayCreate`, as [`Front::direct_play_create`] answers it: on
    /// `DP_OK`, `out` the creator's interface; else `out` null. The GUID's bytes
    /// are read only over a transport, so a target with none reads nothing of it.
    ///
    /// # Safety
    /// `guid` is null or points at 16 bytes the caller owns; `out` is null or
    /// points at a word the caller owns.
    pub unsafe fn direct_play_create(
        &'static self,
        guid: *const [u8; 16],
        out: *mut This<B>,
        outer: u32,
    ) -> u32 {
        let provider = if self.front.back.transport() && !guid.is_null() {
            // SAFETY: not null, so the caller's 16 bytes by this function's
            // contract; read unaligned, as a caller's GUID may lie anywhere.
            Some(unsafe { guid.read_unaligned() })
        } else {
            None
        };
        let mut object = 0;
        let handed = (!out.is_null()).then_some(&mut object);
        let answer = self
            .front
            .direct_play_create(word(guid), provider.as_ref(), handed, outer);
        let interface = if answer == DP_OK {
            self.interface(Kind::Play, object)
        } else {
            core::ptr::null_mut()
        };
        // SAFETY: null or the caller's word, by this function's contract.
        unsafe { put(out, interface) };
        answer
    }
}

/// A pointer as the 32-bit word a line shows; past 32 bits, all ones.
fn word<T>(pointer: *const T) -> u32 {
    u32::try_from(pointer.addr()).unwrap_or(u32::MAX)
}

/// Writes `value` through `out`, unless it is null.
///
/// # Safety
/// `out` is null or points at a word the caller owns.
unsafe fn put<T>(out: *mut T, value: T) {
    if !out.is_null() {
        // SAFETY: not null, and the caller's by this function's contract.
        unsafe { out.write_unaligned(value) };
    }
}

/// The program's interface behind `this`: its [`Com`], its kind, its object.
///
/// # Safety
/// `this` came from [`Com::interface`], whose box lives as long as its `'static`
/// [`Com`].
unsafe fn parts<B: 'static>(this: This<B>) -> (&'static Com<B>, Kind, u32) {
    // SAFETY: by this function's contract `this` is a live `Interface`, and its
    // `com` is the `'static` that made it.
    unsafe { (&*(*this).com, (*this).kind, (*this).object) }
}

/// A stub by its argument count, each popped by `extern "system"`.
macro_rules! stubs {
    ($($name:ident($($arg:ident),*);)*) => {$(
        unsafe extern "system" fn $name<B: Back + 'static, const KIND: u8, const SLOT: u32>(
            this: This<B>,
            $($arg: u32,)*
        ) -> u32 {
            $(let _ = $arg;)*
            // SAFETY: a program calls a slot with the interface it read it from.
            let (com, _, _) = unsafe { parts(this) };
            com.front.absent(kind_of(KIND), SLOT)
        }
    )*};
}

stubs! {
    absent1();
    absent2(a);
    absent3(a, b);
    absent4(a, b, c);
    absent5(a, b, c, d);
    absent6(a, b, c, d, e);
    absent7(a, b, c, d, e, f);
}

/// A byte offset in a table as `dplay.h` numbers it, a slot being 4 bytes on the
/// 32-bit targets a program's calls come from.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a table's offsets are below 0x100"
)]
pub(crate) const fn sdk_offset(at: usize) -> u32 {
    (at / size_of::<usize>() * 4) as u32
}

/// A stub for a table's named slot, its `SLOT` read off that slot's place.
macro_rules! stub {
    ($stub:ident, $kind:expr, $table:ident, $slot:ident) => {
        $stub::<B, $kind, { sdk_offset(offset_of!($table<()>, $slot)) }>
    };
}

/// `IDirectPlay`'s table: `dplay.h`'s 25 in order.
#[repr(C)]
pub struct PlayTable<B: 'static> {
    pub query_interface: Query<B>,
    pub add_ref: Count<B>,
    pub release: Count<B>,
    pub add_player_to_group: Absent3<B>,
    pub close: Absent1<B>,
    pub create_player: Absent5<B>,
    pub create_group: Absent4<B>,
    pub delete_player_from_group: Absent3<B>,
    pub destroy_player: Absent2<B>,
    pub destroy_group: Absent2<B>,
    pub enable_new_players: Absent2<B>,
    pub enum_group_players: Absent5<B>,
    pub enum_groups: Absent5<B>,
    pub enum_players: Absent5<B>,
    pub enum_sessions: Absent6<B>,
    pub get_caps: Absent2<B>,
    pub get_message_count: Absent3<B>,
    pub get_player_caps: Absent3<B>,
    pub get_player_name: Absent6<B>,
    pub initialize: Absent2<B>,
    pub open: Absent2<B>,
    pub receive: Absent6<B>,
    pub save_session: Absent2<B>,
    pub send: Absent6<B>,
    pub set_player_name: Absent4<B>,
}

impl<B: Back + 'static> PlayTable<B> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: query_interface::<B>,
        add_ref: add_ref::<B>,
        release: release::<B>,
        add_player_to_group: stub!(absent3, PLAY, PlayTable, add_player_to_group),
        close: stub!(absent1, PLAY, PlayTable, close),
        create_player: stub!(absent5, PLAY, PlayTable, create_player),
        create_group: stub!(absent4, PLAY, PlayTable, create_group),
        delete_player_from_group: stub!(absent3, PLAY, PlayTable, delete_player_from_group),
        destroy_player: stub!(absent2, PLAY, PlayTable, destroy_player),
        destroy_group: stub!(absent2, PLAY, PlayTable, destroy_group),
        enable_new_players: stub!(absent2, PLAY, PlayTable, enable_new_players),
        enum_group_players: stub!(absent5, PLAY, PlayTable, enum_group_players),
        enum_groups: stub!(absent5, PLAY, PlayTable, enum_groups),
        enum_players: stub!(absent5, PLAY, PlayTable, enum_players),
        enum_sessions: stub!(absent6, PLAY, PlayTable, enum_sessions),
        get_caps: stub!(absent2, PLAY, PlayTable, get_caps),
        get_message_count: stub!(absent3, PLAY, PlayTable, get_message_count),
        get_player_caps: stub!(absent3, PLAY, PlayTable, get_player_caps),
        get_player_name: stub!(absent6, PLAY, PlayTable, get_player_name),
        initialize: stub!(absent2, PLAY, PlayTable, initialize),
        open: stub!(absent2, PLAY, PlayTable, open),
        receive: stub!(absent6, PLAY, PlayTable, receive),
        save_session: stub!(absent2, PLAY, PlayTable, save_session),
        send: stub!(absent6, PLAY, PlayTable, send),
        set_player_name: stub!(absent4, PLAY, PlayTable, set_player_name),
    };
}

/// `IDirectPlay3A`'s table: `dplay.h`'s 47 in order, the first 32
/// `IDirectPlay2`'s.
#[repr(C)]
pub struct SessionTable<B: 'static> {
    pub query_interface: Query<B>,
    pub add_ref: Count<B>,
    pub release: Count<B>,
    pub add_player_to_group: Absent3<B>,
    pub close: Close<B>,
    pub create_group: Absent6<B>,
    pub create_player: Absent7<B>,
    pub delete_player_from_group: Absent3<B>,
    pub destroy_group: Absent2<B>,
    pub destroy_player: Absent2<B>,
    pub enum_group_players: Absent6<B>,
    pub enum_groups: Absent5<B>,
    pub enum_players: Absent5<B>,
    pub enum_sessions: Absent6<B>,
    pub get_caps: Caps<B>,
    pub get_group_data: Absent5<B>,
    pub get_group_name: Absent4<B>,
    pub get_message_count: Absent3<B>,
    pub get_player_address: Absent4<B>,
    pub get_player_caps: Absent4<B>,
    pub get_player_data: Absent5<B>,
    pub get_player_name: Absent4<B>,
    pub get_session_desc: Absent3<B>,
    pub initialize: Absent2<B>,
    pub open: Open<B>,
    pub receive: Absent6<B>,
    pub send: Absent6<B>,
    pub set_group_data: Absent5<B>,
    pub set_group_name: Absent4<B>,
    pub set_player_data: Absent5<B>,
    pub set_player_name: Absent4<B>,
    pub set_session_desc: Absent3<B>,
    pub add_group_to_group: Absent3<B>,
    pub create_group_in_group: Absent7<B>,
    pub delete_group_from_group: Absent3<B>,
    pub enum_connections: Absent5<B>,
    pub enum_groups_in_group: Absent6<B>,
    pub get_group_connection_settings: Absent5<B>,
    pub initialize_connection: Absent3<B>,
    pub secure_open: Absent5<B>,
    pub send_chat_message: Absent5<B>,
    pub set_group_connection_settings: Absent4<B>,
    pub start_session: Absent3<B>,
    pub get_group_flags: Absent3<B>,
    pub get_group_parent: Absent3<B>,
    pub get_player_account: Absent5<B>,
    pub get_player_flags: Absent3<B>,
}

impl<B: Back + 'static> SessionTable<B> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: query_interface::<B>,
        add_ref: add_ref::<B>,
        release: release::<B>,
        add_player_to_group: stub!(absent3, SESSION, SessionTable, add_player_to_group),
        close: session_close::<B>,
        create_group: stub!(absent6, SESSION, SessionTable, create_group),
        create_player: stub!(absent7, SESSION, SessionTable, create_player),
        delete_player_from_group: stub!(absent3, SESSION, SessionTable, delete_player_from_group),
        destroy_group: stub!(absent2, SESSION, SessionTable, destroy_group),
        destroy_player: stub!(absent2, SESSION, SessionTable, destroy_player),
        enum_group_players: stub!(absent6, SESSION, SessionTable, enum_group_players),
        enum_groups: stub!(absent5, SESSION, SessionTable, enum_groups),
        enum_players: stub!(absent5, SESSION, SessionTable, enum_players),
        enum_sessions: stub!(absent6, SESSION, SessionTable, enum_sessions),
        get_caps: session_get_caps::<B>,
        get_group_data: stub!(absent5, SESSION, SessionTable, get_group_data),
        get_group_name: stub!(absent4, SESSION, SessionTable, get_group_name),
        get_message_count: stub!(absent3, SESSION, SessionTable, get_message_count),
        get_player_address: stub!(absent4, SESSION, SessionTable, get_player_address),
        get_player_caps: stub!(absent4, SESSION, SessionTable, get_player_caps),
        get_player_data: stub!(absent5, SESSION, SessionTable, get_player_data),
        get_player_name: stub!(absent4, SESSION, SessionTable, get_player_name),
        get_session_desc: stub!(absent3, SESSION, SessionTable, get_session_desc),
        initialize: stub!(absent2, SESSION, SessionTable, initialize),
        open: session_open::<B>,
        receive: stub!(absent6, SESSION, SessionTable, receive),
        send: stub!(absent6, SESSION, SessionTable, send),
        set_group_data: stub!(absent5, SESSION, SessionTable, set_group_data),
        set_group_name: stub!(absent4, SESSION, SessionTable, set_group_name),
        set_player_data: stub!(absent5, SESSION, SessionTable, set_player_data),
        set_player_name: stub!(absent4, SESSION, SessionTable, set_player_name),
        set_session_desc: stub!(absent3, SESSION, SessionTable, set_session_desc),
        add_group_to_group: stub!(absent3, SESSION, SessionTable, add_group_to_group),
        create_group_in_group: stub!(absent7, SESSION, SessionTable, create_group_in_group),
        delete_group_from_group: stub!(absent3, SESSION, SessionTable, delete_group_from_group),
        enum_connections: stub!(absent5, SESSION, SessionTable, enum_connections),
        enum_groups_in_group: stub!(absent6, SESSION, SessionTable, enum_groups_in_group),
        get_group_connection_settings: stub!(
            absent5,
            SESSION,
            SessionTable,
            get_group_connection_settings
        ),
        initialize_connection: stub!(absent3, SESSION, SessionTable, initialize_connection),
        secure_open: stub!(absent5, SESSION, SessionTable, secure_open),
        send_chat_message: stub!(absent5, SESSION, SessionTable, send_chat_message),
        set_group_connection_settings: stub!(
            absent4,
            SESSION,
            SessionTable,
            set_group_connection_settings
        ),
        start_session: stub!(absent3, SESSION, SessionTable, start_session),
        get_group_flags: stub!(absent3, SESSION, SessionTable, get_group_flags),
        get_group_parent: stub!(absent3, SESSION, SessionTable, get_group_parent),
        get_player_account: stub!(absent5, SESSION, SessionTable, get_player_account),
        get_player_flags: stub!(absent3, SESSION, SessionTable, get_player_flags),
    };
}

// The tables' shape against `dplay.h`: each slot's offset as a 32-bit program
// reads it, the ones a program is known to call named.
const _: () = {
    assert!(size_of::<PlayTable<()>>() == 25 * size_of::<usize>());
    assert!(size_of::<SessionTable<()>>() == 47 * size_of::<usize>());
    assert!(sdk_offset(offset_of!(PlayTable<()>, release)) == 0x08);
    assert!(sdk_offset(offset_of!(PlayTable<()>, set_player_name)) == 0x60);
    assert!(sdk_offset(offset_of!(SessionTable<()>, release)) == 0x08);
    assert!(sdk_offset(offset_of!(SessionTable<()>, add_player_to_group)) == 0x0c);
    assert!(sdk_offset(offset_of!(SessionTable<()>, close)) == 0x10);
    assert!(sdk_offset(offset_of!(SessionTable<()>, create_group)) == 0x14);
    assert!(sdk_offset(offset_of!(SessionTable<()>, create_player)) == 0x18);
    assert!(sdk_offset(offset_of!(SessionTable<()>, delete_player_from_group)) == 0x1c);
    assert!(sdk_offset(offset_of!(SessionTable<()>, destroy_group)) == 0x20);
    assert!(sdk_offset(offset_of!(SessionTable<()>, destroy_player)) == 0x24);
    assert!(sdk_offset(offset_of!(SessionTable<()>, enum_players)) == 0x30);
    assert!(sdk_offset(offset_of!(SessionTable<()>, enum_sessions)) == 0x34);
    assert!(sdk_offset(offset_of!(SessionTable<()>, get_caps)) == 0x38);
    assert!(sdk_offset(offset_of!(SessionTable<()>, open)) == 0x60);
    assert!(sdk_offset(offset_of!(SessionTable<()>, receive)) == 0x64);
    assert!(sdk_offset(offset_of!(SessionTable<()>, send)) == 0x68);
    assert!(sdk_offset(offset_of!(SessionTable<()>, set_player_name)) == 0x78);
    assert!(sdk_offset(offset_of!(SessionTable<()>, set_session_desc)) == 0x7c);
    assert!(sdk_offset(offset_of!(SessionTable<()>, get_player_flags)) == 0xb8);
};

// The fronts: each takes the interface the program read its slot from, as
// `parts` asks.

/// `QueryInterface`, on either table: on `DP_OK`, `out` the interface asked;
/// else `out` null, when it is handed.
///
/// # Safety
/// `this` as [`parts`] asks; `iid` null or the caller's 16 bytes; `out` null or
/// the caller's word.
unsafe extern "system" fn query_interface<B: Back + 'static>(
    this: This<B>,
    iid: *const [u8; 16],
    out: *mut *mut c_void,
) -> u32 {
    // SAFETY: a program calls a slot with the interface it read it from.
    let (com, kind, object) = unsafe { parts(this) };
    // SAFETY: null or the caller's 16 bytes, by this function's contract; read
    // unaligned, as a caller's GUID may lie anywhere.
    let iid = (!iid.is_null()).then(|| unsafe { iid.read_unaligned() });
    let (answer, interface) =
        match com
            .front
            .query_interface(kind, object, iid.as_ref(), !out.is_null())
        {
            Ok(asked) => (DP_OK, com.interface(asked, object).cast()),
            Err(code) => (code, core::ptr::null_mut()),
        };
    // SAFETY: null or the caller's word, by this function's contract.
    unsafe { put(out, interface) };
    answer
}

/// `AddRef`, on either table.
///
/// # Safety
/// As [`parts`].
unsafe extern "system" fn add_ref<B: Back + 'static>(this: This<B>) -> u32 {
    // SAFETY: a program calls a slot with the interface it read it from.
    let (com, kind, object) = unsafe { parts(this) };
    com.front.add_ref(kind, object)
}

/// `Release`, on either table.
///
/// # Safety
/// As [`parts`].
unsafe extern "system" fn release<B: Back + 'static>(this: This<B>) -> u32 {
    // SAFETY: a program calls a slot with the interface it read it from.
    let (com, kind, object) = unsafe { parts(this) };
    com.front.release(kind, object)
}

/// What `desc` holds, `None` for null: whole only when its first word is a
/// 32-bit description's size, else that word alone; the name only for a
/// `create`.
///
/// # Safety
/// `desc` is null or holds that first word, and holds the whole description
/// when the word is 0x50; its name, read for a create, is null or a text the
/// caller owns, ended by a NUL or at least [`NAME_MAX`] bytes long.
unsafe fn asked_at(desc: *const SessionDesc, create: bool) -> Option<Asked> {
    if desc.is_null() {
        return None;
    }
    // SAFETY: not null, so its first word by this function's contract.
    let size = unsafe { desc.cast::<u32>().read_unaligned() };
    if size != SESSION_DESC_BYTES {
        return Some(Asked {
            size,
            ..Asked::default()
        });
    }
    // SAFETY: whole, its size being a description's, by this function's
    // contract.
    let whole = unsafe { desc.read_unaligned() };
    let name = if create {
        // SAFETY: passed on from this function's contract.
        unsafe { text_at(whole.name) }
    } else {
        Vec::new()
    };
    Some(Asked {
        size,
        flags: whole.flags,
        instance: whole.instance,
        application: whole.application,
        max_players: whole.max_players,
        name,
        password: !whole.password.is_null(),
        reserved: whole.reserved,
    })
}

/// The ANSI text at `text` up to its NUL, at most [`NAME_MAX`] bytes; empty for
/// null.
///
/// # Safety
/// `text` is null or the caller's, ended by a NUL or at least [`NAME_MAX`]
/// bytes long.
unsafe fn text_at(text: *const u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    if text.is_null() {
        return bytes;
    }
    for at in 0..NAME_MAX as usize {
        // SAFETY: before the NUL or within `NAME_MAX`, by this function's
        // contract.
        let byte = unsafe { text.add(at).read() };
        if byte == 0 {
            break;
        }
        bytes.push(byte);
    }
    bytes
}

/// `Open`, the session's: as [`Front::open`] answers it.
///
/// # Safety
/// `this` as [`parts`] asks; `desc` as [`asked_at`] asks.
unsafe extern "system" fn session_open<B: Back + 'static>(
    this: This<B>,
    desc: *const SessionDesc,
    flags: u32,
) -> u32 {
    // SAFETY: a program calls a slot with the interface it read it from.
    let (com, _, object) = unsafe { parts(this) };
    // SAFETY: a program hands a description of its own, or null.
    let asked = unsafe { asked_at(desc, flags == DPOPEN_CREATE) };
    com.front.open(object, asked.as_ref(), flags)
}

/// `Close`, the session's: as [`Front::close`] answers it.
///
/// # Safety
/// As [`parts`].
unsafe extern "system" fn session_close<B: Back + 'static>(this: This<B>) -> u32 {
    // SAFETY: a program calls a slot with the interface it read it from.
    let (com, _, object) = unsafe { parts(this) };
    com.front.close(object)
}

/// `GetCaps`, the session's: as [`Front::get_caps`] answers it, the record's
/// size read first, the whole written only on `DP_OK`.
///
/// # Safety
/// `this` as [`parts`] asks; `caps` null or the caller's 10 words.
unsafe extern "system" fn session_get_caps<B: Back + 'static>(
    this: This<B>,
    caps: *mut [u32; 10],
    flags: u32,
) -> u32 {
    // SAFETY: a program calls a slot with the interface it read it from.
    let (com, _, object) = unsafe { parts(this) };
    if caps.is_null() {
        return com.front.get_caps(object, None, flags);
    }
    let mut record = [0; 10];
    // SAFETY: not null, so the caller's 10 words by this function's contract.
    record[0] = unsafe { caps.cast::<u32>().read_unaligned() };
    let answer = com.front.get_caps(object, Some(&mut record), flags);
    if answer == DP_OK {
        debug_assert_eq!(record[0], CAPS_BYTES);
        // SAFETY: as above.
        unsafe { caps.write_unaligned(record) };
    }
    answer
}
