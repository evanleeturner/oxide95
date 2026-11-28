// SPDX-License-Identifier: MIT
//! The shape a program calls: an interface whose first word is its table, the
//! tables in `dinput.h`'s order, each slot `extern "system"`, stdcall on a
//! 32-bit Windows, so a front pops its own arguments as the caller expects.
//!
//! A program reads `*(*object + offset)` and calls it with the object first.
//! Every slot holds a function: a served one its front, the others a stub of
//! the slot's argument count ([`Devices::absent`]), never null.
//!
//! [`Com::direct_input_create`] is where a target's exported
//! `DirectInputCreateA` lands. A [`Com`] lives as long as the program, hence
//! its `'static`. The tables are `IDirectInputA`'s 8 and
//! `IDirectInputDeviceA`'s 18; each of the device's stands at the same place
//! in `IDirectInputDevice2A`, which adds 9 after them.
//!
//! A pointer a program hands is null or its own memory, read and written
//! whole words at any alignment, as a global's 4 bytes may be.
#![expect(
    unsafe_code,
    reason = "the seam a program's raw calls land on: each front reads its pointers"
)]

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use core::cell::RefCell;
use core::mem::{offset_of, size_of};

use window::Screen;

use crate::devices::{Datum, Devices};
use crate::dinput::{DI_OK, E_POINTER, FORMAT_WORDS, KEYBOARD_BYTES, PROP_DWORD_SIZE};

const OBJECT: u8 = 0;
const DEVICE: u8 = 1;
/// Each interface's SDK name, by its kind.
const NAMES: [&str; 2] = ["IDirectInputA", "IDirectInputDeviceA"];

type This<S> = *mut Interface<S>;
/// A slot's function by its arguments, `this` counted.
type Absent1<S> = unsafe extern "system" fn(This<S>) -> u32;
type Absent2<S> = unsafe extern "system" fn(This<S>, u32) -> u32;
type Absent3<S> = unsafe extern "system" fn(This<S>, u32, u32) -> u32;
type Absent4<S> = unsafe extern "system" fn(This<S>, u32, u32, u32) -> u32;
type Absent5<S> = unsafe extern "system" fn(This<S>, u32, u32, u32, u32) -> u32;

/// The interfaces handed out, by kind and id; a box's address never moves.
type Made<S> = BTreeMap<(u8, u32), Box<Interface<S>>>;

/// The object or a device as a program holds it: the table first.
#[repr(C)]
pub struct Interface<S: 'static> {
    pub(crate) table: *const (),
    com: *const Com<S>,
    id: u32,
}

/// One program's [`Devices`] and the interfaces handed out for them.
pub struct Com<S: 'static> {
    devices: Devices<'static, S>,
    made: RefCell<Made<S>>,
}

impl<S: Screen + 'static> Com<S> {
    #[must_use]
    pub fn new(devices: Devices<'static, S>) -> Self {
        Self {
            devices,
            made: RefCell::new(BTreeMap::new()),
        }
    }

    #[must_use]
    pub const fn devices(&self) -> &Devices<'static, S> {
        &self.devices
    }

    /// The one interface of `kind`'s `id`, made at its first asking and kept
    /// until this goes, so a program's stale pointer still lands on a table.
    fn interface(&'static self, kind: u8, id: u32) -> This<S> {
        let table = match kind {
            OBJECT => core::ptr::from_ref(ObjectTable::<S>::STATIC).cast(),
            _ => core::ptr::from_ref(DeviceTable::<S>::STATIC).cast(),
        };
        let mut made = self.made.borrow_mut();
        let kept = made.entry((kind, id)).or_insert_with(|| {
            Box::new(Interface {
                table,
                com: self,
                id,
            })
        });
        &raw mut **kept
    }

    /// `DirectInputCreateA`: [`Devices::direct_input_create`]'s answer, `out`
    /// the object when it is 0, else null; `E_POINTER` for a null `out`.
    ///
    /// # Safety
    /// `out` is null or the place of a word the caller owns, at any alignment.
    pub unsafe fn direct_input_create(
        &'static self,
        instance: u32,
        version: u32,
        out: *mut This<S>,
        outer: u32,
    ) -> u32 {
        if out.is_null() {
            return E_POINTER;
        }
        let answer = self.devices.direct_input_create(instance, version, outer);
        let object = if answer == DI_OK {
            self.interface(OBJECT, 0)
        } else {
            core::ptr::null_mut()
        };
        // SAFETY: not null, and the caller's word by this function's contract.
        unsafe { out.write_unaligned(object) };
        answer
    }
}

/// The program's interface behind `this`: its [`Com`] and its id.
///
/// # Safety
/// `this` came from [`Com::interface`], whose box lives as long as its
/// `'static` [`Com`].
unsafe fn parts<S: 'static>(this: This<S>) -> (&'static Com<S>, u32) {
    // SAFETY: by this function's contract `this` is a live `Interface`, and its
    // `com` is the `'static` that made it.
    unsafe { (&*(*this).com, (*this).id) }
}

/// The `count` words at `at`, at any alignment.
///
/// # Safety
/// `at` holds `count` words.
unsafe fn read<const N: usize>(at: *const u32) -> [u32; N] {
    let mut words = [0; N];
    for (index, word) in words.iter_mut().enumerate() {
        // SAFETY: inside the `N` words by this function's contract.
        *word = unsafe { at.add(index).read_unaligned() };
    }
    words
}

/// The answer of a slot with no front.
///
/// # Safety
/// As [`parts`].
unsafe fn absent<S: Screen + 'static>(this: This<S>, kind: u8, slot: u32) -> u32 {
    // SAFETY: passed on from this function's contract.
    let (com, _) = unsafe { parts(this) };
    com.devices.absent(NAMES[kind as usize], slot)
}

/// A stub by its argument count, each popped by `extern "system"`.
macro_rules! stubs {
    ($($name:ident($($arg:ident),*);)*) => {$(
        unsafe extern "system" fn $name<S: Screen + 'static, const KIND: u8, const SLOT: u32>(
            this: This<S>,
            $($arg: u32,)*
        ) -> u32 {
            $(let _ = $arg;)*
            // SAFETY: a program calls a slot with the interface it read it from.
            unsafe { absent(this, KIND, SLOT) }
        }
    )*};
}

stubs! {
    absent1();
    absent2(a);
    absent3(a, b);
    absent4(a, b, c);
    absent5(a, b, c, d);
}

/// A byte offset in a table as `dinput.h` numbers it, a slot being 4 bytes on
/// the 32-bit targets a program's calls come from.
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
        $stub::<S, $kind, { sdk_offset(offset_of!($table<()>, $slot)) }>
    };
}

/// `CreateDevice`'s slot: the device's GUID, the caller's word, `pUnkOuter`.
type CreateDeviceFn<S> =
    unsafe extern "system" fn(This<S>, *const [u8; 16], *mut This<S>, u32) -> u32;

/// `IDirectInputA`'s table: `dinput.h`'s 8 in order.
#[repr(C)]
pub struct ObjectTable<S: 'static> {
    pub query_interface: Absent3<S>,
    pub add_ref: Absent1<S>,
    pub release: Absent1<S>,
    pub create_device: CreateDeviceFn<S>,
    pub enum_devices: Absent5<S>,
    pub get_device_status: Absent2<S>,
    pub run_control_panel: Absent3<S>,
    pub initialize: Absent3<S>,
}

impl<S: Screen + 'static> ObjectTable<S> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: stub!(absent3, OBJECT, ObjectTable, query_interface),
        add_ref: stub!(absent1, OBJECT, ObjectTable, add_ref),
        release: object_release::<S>,
        create_device: object_create_device::<S>,
        enum_devices: stub!(absent5, OBJECT, ObjectTable, enum_devices),
        get_device_status: stub!(absent2, OBJECT, ObjectTable, get_device_status),
        run_control_panel: stub!(absent3, OBJECT, ObjectTable, run_control_panel),
        initialize: stub!(absent3, OBJECT, ObjectTable, initialize),
    };
}

/// `IDirectInputDeviceA`'s table: `dinput.h`'s 18 in order.
#[repr(C)]
pub struct DeviceTable<S: 'static> {
    pub query_interface: Absent3<S>,
    pub add_ref: Absent1<S>,
    pub release: Absent1<S>,
    pub get_capabilities: Absent2<S>,
    pub enum_objects: Absent4<S>,
    pub get_property: Absent3<S>,
    pub set_property: unsafe extern "system" fn(This<S>, u32, *const u32) -> u32,
    pub acquire: Absent1<S>,
    pub unacquire: Absent1<S>,
    pub get_device_state: unsafe extern "system" fn(This<S>, u32, *mut u8) -> u32,
    pub get_device_data: unsafe extern "system" fn(This<S>, u32, *mut u8, *mut u32, u32) -> u32,
    pub set_data_format: unsafe extern "system" fn(This<S>, *const u32) -> u32,
    pub set_event_notification: Absent2<S>,
    pub set_cooperative_level: Absent3<S>,
    pub get_object_info: Absent4<S>,
    pub get_device_info: Absent2<S>,
    pub run_control_panel: Absent3<S>,
    pub initialize: Absent4<S>,
}

impl<S: Screen + 'static> DeviceTable<S> {
    /// The table a program reads, promoted to live as long as the program.
    const STATIC: &'static Self = &Self::FRONTS;
    const FRONTS: Self = Self {
        query_interface: stub!(absent3, DEVICE, DeviceTable, query_interface),
        add_ref: stub!(absent1, DEVICE, DeviceTable, add_ref),
        release: device_release::<S>,
        get_capabilities: stub!(absent2, DEVICE, DeviceTable, get_capabilities),
        enum_objects: stub!(absent4, DEVICE, DeviceTable, enum_objects),
        get_property: stub!(absent3, DEVICE, DeviceTable, get_property),
        set_property: device_set_property::<S>,
        acquire: device_acquire::<S>,
        unacquire: device_unacquire::<S>,
        get_device_state: device_get_device_state::<S>,
        get_device_data: device_get_device_data::<S>,
        set_data_format: device_set_data_format::<S>,
        set_event_notification: stub!(absent2, DEVICE, DeviceTable, set_event_notification),
        set_cooperative_level: device_set_cooperative_level::<S>,
        get_object_info: stub!(absent4, DEVICE, DeviceTable, get_object_info),
        get_device_info: stub!(absent2, DEVICE, DeviceTable, get_device_info),
        run_control_panel: stub!(absent3, DEVICE, DeviceTable, run_control_panel),
        initialize: stub!(absent4, DEVICE, DeviceTable, initialize),
    };
}

/// Each served slot at `dinput.h`'s offset, a program's stack holding what its
/// declaration says. A 32-bit target's alone: the host's test reads all 26.
#[cfg(target_arch = "x86")]
const _: () = {
    type O = ObjectTable<()>;
    type D = DeviceTable<()>;
    assert!(offset_of!(Interface<()>, table) == 0);
    assert!(size_of::<O>() == 0x20);
    assert!(size_of::<D>() == 0x48);
    assert!(offset_of!(O, release) == 0x08);
    assert!(offset_of!(O, create_device) == 0x0c);
    assert!(offset_of!(D, release) == 0x08);
    assert!(offset_of!(D, set_property) == 0x18);
    assert!(offset_of!(D, acquire) == 0x1c);
    assert!(offset_of!(D, unacquire) == 0x20);
    assert!(offset_of!(D, get_device_state) == 0x24);
    assert!(offset_of!(D, get_device_data) == 0x28);
    assert!(offset_of!(D, set_data_format) == 0x2c);
    assert!(offset_of!(D, set_cooperative_level) == 0x34);
};

// The fronts: each takes the interface the program read its slot from, as
// `parts` asks; a pointer it hands is null or its own memory.

unsafe extern "system" fn object_release<S: Screen + 'static>(this: This<S>) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, _) = unsafe { parts(this) };
    com.devices.release()
}

/// `CreateDevice`: `out` the new keyboard's interface when the answer is 0,
/// else null; `E_POINTER` for a null `out`.
unsafe extern "system" fn object_create_device<S: Screen + 'static>(
    this: This<S>,
    guid: *const [u8; 16],
    out: *mut This<S>,
    outer: u32,
) -> u32 {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: see the fronts' note above; a GUID is 16 bytes, aligned to 1.
    let (com, guid) = unsafe { (parts(this).0, guid.as_ref()) };
    let mut id = 0;
    let answer = com.devices.create_device(guid, outer, &mut id);
    let device = if answer == DI_OK {
        com.interface(DEVICE, id)
    } else {
        core::ptr::null_mut()
    };
    // SAFETY: not null, and the caller's word.
    unsafe { out.write_unaligned(device) };
    answer
}

unsafe extern "system" fn device_release<S: Screen + 'static>(this: This<S>) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.devices.release_device(id)
}

/// `SetProperty`: the header's 4 words, 5 when its `dwSize` is a
/// `DIPROPDWORD`'s.
unsafe extern "system" fn device_set_property<S: Screen + 'static>(
    this: This<S>,
    property: u32,
    header: *const u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    if header.is_null() {
        return com.devices.set_property(id, property, None);
    }
    // SAFETY: a header is 4 words, and its `dwSize` says when a fifth follows.
    let words: [u32; 5] = unsafe {
        let mut words = [0; 5];
        words[..4].copy_from_slice(&read::<4>(header));
        if words[0] == PROP_DWORD_SIZE {
            words[4] = header.add(4).read_unaligned();
        }
        words
    };
    let length = if words[0] == PROP_DWORD_SIZE { 5 } else { 4 };
    com.devices
        .set_property(id, property, Some(&words[..length]))
}

unsafe extern "system" fn device_acquire<S: Screen + 'static>(this: This<S>) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.devices.acquire(id)
}

unsafe extern "system" fn device_unacquire<S: Screen + 'static>(this: This<S>) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.devices.unacquire(id)
}

/// `GetDeviceState`: the caller's `size` bytes, lent whole only when they are
/// a keyboard's 256; any other size is lent none and refused.
unsafe extern "system" fn device_get_device_state<S: Screen + 'static>(
    this: This<S>,
    size: u32,
    data: *mut u8,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    let length = if usize::try_from(size) == Ok(KEYBOARD_BYTES) {
        KEYBOARD_BYTES
    } else {
        0
    };
    // SAFETY: not null, and `size` bytes the caller's by the method's
    // contract; lent at most those.
    let into = (!data.is_null()).then(|| unsafe { core::slice::from_raw_parts_mut(data, length) });
    com.devices.get_device_state(id, size, into)
}

/// `GetDeviceData`: each event's 4 words written at its place, `size` bytes
/// apart, the rest of a longer record left; the count read and written back.
unsafe extern "system" fn device_get_device_data<S: Screen + 'static>(
    this: This<S>,
    size: u32,
    data: *mut u8,
    count: *mut u32,
    flags: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    // SAFETY: null or the caller's word.
    let mut kept = (!count.is_null()).then(|| unsafe { count.read_unaligned() });
    let stride = usize::try_from(size).unwrap_or(0);
    let mut write = |at: usize, datum: Datum| {
        // SAFETY: the caller's array holds the count it asked for, each
        // record `size` bytes, so event `at`'s 16 bytes lie inside it.
        unsafe {
            let record = data.add(at * stride);
            for (index, word) in datum.into_iter().enumerate() {
                let bytes = word.to_ne_bytes();
                core::ptr::copy_nonoverlapping(bytes.as_ptr(), record.add(index * 4), 4);
            }
        }
    };
    let into: Option<&mut dyn FnMut(usize, Datum)> = if data.is_null() {
        None
    } else {
        Some(&mut write)
    };
    let answer = com
        .devices
        .get_device_data(id, size, kept.as_mut(), flags, into);
    if let Some(kept) = kept {
        // SAFETY: not null, and the caller's word.
        unsafe { count.write_unaligned(kept) };
    }
    answer
}

/// `SetDataFormat`: the format's first 5 words.
unsafe extern "system" fn device_set_data_format<S: Screen + 'static>(
    this: This<S>,
    format: *const u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    // SAFETY: a `DIDATAFORMAT` begins with these 5 words.
    let words = (!format.is_null()).then(|| unsafe { read::<FORMAT_WORDS>(format) });
    com.devices.set_data_format(id, words.as_ref())
}

unsafe extern "system" fn device_set_cooperative_level<S: Screen + 'static>(
    this: This<S>,
    window: u32,
    flags: u32,
) -> u32 {
    // SAFETY: see the fronts' note above.
    let (com, id) = unsafe { parts(this) };
    com.devices.set_cooperative_level(id, window, flags)
}
