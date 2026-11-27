// SPDX-License-Identifier: MIT
//! The `.rsrc` read: one resource's bytes out of a PE file's bytes, portable,
//! with no allocator. A menu's or a box's template is read from the module on
//! the player's disc at run time, never stored.
//!
//! Calls: [`find`] `(image, kind, id) -> Option<&[u8]>`, by numbers; [`find_key`]
//! the same by [`Key`]s, a name or a number; [`locate`] where a resource's
//! data entry lies, the number `FindResourceA` answers past its module's
//! handle, and [`data`] the bytes' place and size that entry holds. A file's
//! bytes as they lie on the disc, not as a loader maps them; the addresses
//! [`locate`] and [`data`] answer are counted from the file's base, as a
//! loader maps it. PE32 alone, the one form measured. Bad bytes answer `None`,
//! never a panic.

/// `RT_MENU`.
pub const MENU: u32 = 4;
/// `RT_DIALOG`.
pub const DIALOG: u32 = 5;

/// The high bit of a directory entry's offset: another directory.
const SUBDIRECTORY: u32 = 0x8000_0000;

fn word(bytes: &[u8], at: usize) -> Option<u16> {
    let found = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes(found.try_into().ok()?))
}

fn long(bytes: &[u8], at: usize) -> Option<u32> {
    let found = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(found.try_into().ok()?))
}

fn place(bytes: &[u8], at: usize) -> Option<usize> {
    usize::try_from(long(bytes, at)?).ok()
}

/// The resource directory's bytes to the section's end, and its address: the
/// addresses inside it are counted from the file's base, not from the section.
fn section(image: &[u8]) -> Option<(&[u8], u32)> {
    let pe = place(image, 0x3c)?;
    if image.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    let optional = pe.checked_add(24)?;
    if word(image, optional)? != 0x10b {
        return None;
    }
    let address = long(image, optional.checked_add(112)?)?;
    let table = optional.checked_add(usize::from(word(image, pe.checked_add(20)?)?))?;
    (0..usize::from(word(image, pe.checked_add(6)?)?)).find_map(|index| {
        let row = table.checked_add(index.checked_mul(40)?)?;
        let start = long(image, row.checked_add(12)?)?;
        let size = long(image, row.checked_add(16)?)?;
        let raw = place(image, row.checked_add(20)?)?;
        let inside = address.checked_sub(start).filter(|inside| *inside < size)?;
        let from = raw.checked_add(usize::try_from(inside).ok()?)?;
        let to = raw.checked_add(usize::try_from(size).ok()?)?;
        Some((image.get(from..to)?, address))
    })
}

/// A resource's kind or name as a caller gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key<'a> {
    /// A number, `MAKEINTRESOURCE`'s.
    Id(u32),
    /// A name's ANSI bytes, its NUL left out. It matches a name the file
    /// holds with ASCII's case ignored, as the resource compiler keeps a name
    /// in capitals; a unit past ASCII matches nothing, the stand-in's reading.
    /// `#` and decimal digits name the number they spell, as Microsoft's page
    /// for `FindResourceA` reads them.
    Name(&'a [u8]),
}

impl Key<'_> {
    /// A `#` and its digits as the number they spell; any other key as it is.
    fn plain(self) -> Self {
        if let Key::Name([b'#', digits @ ..]) = self {
            let number = (!digits.is_empty()).then_some(digits).and_then(|digits| {
                digits.iter().try_fold(0_u32, |sum, digit| {
                    digit
                        .is_ascii_digit()
                        .then(|| sum.checked_mul(10)?.checked_add(u32::from(digit - b'0')))?
                })
            });
            if let Some(number) = number {
                return Key::Id(number);
            }
        }
        self
    }
}

/// Whether the name at `at` in the directory, a length in units and then its
/// UTF-16 units, is `name`, ASCII's case ignored.
fn named(directory: &[u8], at: usize, name: &[u8]) -> Option<bool> {
    if usize::from(word(directory, at)?) != name.len() {
        return Some(false);
    }
    for (index, byte) in name.iter().enumerate() {
        let unit = word(
            directory,
            at.checked_add(2)?.checked_add(index.checked_mul(2)?)?,
        )?;
        let same = u8::try_from(unit)
            .ok()
            .filter(u8::is_ascii)
            .is_some_and(|unit| unit.eq_ignore_ascii_case(byte));
        if !same {
            return Some(false);
        }
    }
    Some(true)
}

/// The offset the entry `key` names holds in the directory at `at`: a
/// number among the numbered entries, a name among the named; `key` `None`
/// takes the directory's first entry, as a language's level is read here.
fn entry(directory: &[u8], at: usize, key: Option<Key<'_>>) -> Option<u32> {
    let named_count = usize::from(word(directory, at.checked_add(12)?)?);
    let numbered = usize::from(word(directory, at.checked_add(14)?)?);
    let row = |index: usize| at.checked_add(16)?.checked_add(index.checked_mul(8)?);
    match key {
        None => long(directory, row(0)?.checked_add(4)?),
        Some(Key::Id(id)) => (named_count..named_count + numbered).find_map(|index| {
            let row = row(index)?;
            (long(directory, row)? == id).then(|| long(directory, row.checked_add(4)?))?
        }),
        Some(Key::Name(name)) => (0..named_count).find_map(|index| {
            let row = row(index)?;
            let label = long(directory, row)?;
            let text = usize::try_from(label & !SUBDIRECTORY).ok()?;
            let found = label & SUBDIRECTORY != 0 && named(directory, text, name)?;
            found.then(|| long(directory, row.checked_add(4)?))?
        }),
    }
}

/// The directory an entry's offset points at; `None` for a leaf.
fn inner(offset: u32) -> Option<usize> {
    if offset & SUBDIRECTORY == 0 {
        return None;
    }
    usize::try_from(offset & !SUBDIRECTORY).ok()
}

/// What a file lacks, as [`locate`] tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lacks {
    /// The bytes are no PE32 file, or hold no resource directory.
    File,
    /// The directory lists no such kind.
    Kind,
    /// The kind lists no such name, or the name no language.
    Name,
}

/// The leaf entry's offset in the directory: resource `kind`, `name`, in the
/// first language its directory lists.
fn leaf(directory: &[u8], kind: Key<'_>, name: Key<'_>) -> Result<usize, Lacks> {
    let ids = entry(directory, 0, Some(kind.plain()))
        .and_then(inner)
        .ok_or(Lacks::Kind)?;
    let languages = entry(directory, ids, Some(name.plain()))
        .and_then(inner)
        .ok_or(Lacks::Name)?;
    let leaf = entry(directory, languages, None)
        .filter(|leaf| leaf & SUBDIRECTORY == 0)
        .ok_or(Lacks::Name)?;
    usize::try_from(leaf).map_err(|_| Lacks::Name)
}

/// The bytes the data entry at `leaf` in the directory names.
fn bytes(directory: &[u8], address: u32, leaf: usize) -> Option<&[u8]> {
    let from = long(directory, leaf)?.checked_sub(address)?;
    let from = usize::try_from(from).ok()?;
    let size = place(directory, leaf.checked_add(4)?)?;
    directory.get(from..from.checked_add(size)?)
}

/// The bytes of resource `kind`, `id` in the PE file `image`, in the first
/// language its directory lists; `None` for bytes that are no PE32 file or a
/// resource it lacks.
#[must_use]
pub fn find(image: &[u8], kind: u32, id: u32) -> Option<&[u8]> {
    find_key(image, Key::Id(kind), Key::Id(id))
}

/// [`find`] by keys: resource `kind`, `name`, each a number or a name.
#[must_use]
pub fn find_key<'i>(image: &'i [u8], kind: Key<'_>, name: Key<'_>) -> Option<&'i [u8]> {
    let (directory, address) = section(image)?;
    bytes(directory, address, leaf(directory, kind, name).ok()?)
}

/// Where resource `kind`, `name` lies in the PE file `image`: the address of
/// its data entry, counted from the file's base. An entry whose bytes lie
/// outside the section answers [`Lacks::Name`], as [`find`] answers `None`.
pub fn locate(image: &[u8], kind: Key<'_>, name: Key<'_>) -> Result<u32, Lacks> {
    let (directory, address) = section(image).ok_or(Lacks::File)?;
    let leaf = leaf(directory, kind, name)?;
    bytes(directory, address, leaf).ok_or(Lacks::Name)?;
    address
        .checked_add(u32::try_from(leaf).map_err(|_| Lacks::Name)?)
        .ok_or(Lacks::Name)
}

/// The data entry at `entry`, an address counted from the file's base as
/// [`locate`] answers one: its bytes' address, counted the same way, and their
/// size; `None` for an address outside the resource directory or bytes
/// outside the section. Any 16 bytes inside the directory read as an entry:
/// the stand-in does not walk the tree to prove `entry` a leaf.
#[must_use]
pub fn data(image: &[u8], entry: u32) -> Option<(u32, u32)> {
    let (directory, address) = section(image)?;
    let leaf = usize::try_from(entry.checked_sub(address)?).ok()?;
    let found = bytes(directory, address, leaf)?;
    Some((long(directory, leaf)?, u32::try_from(found.len()).ok()?))
}

#[cfg(test)]
mod tests {
    use super::{DIALOG, Key, Lacks, MENU, data, find, find_key, locate};
    use crate::plant::{Label, image, labelled};

    #[test]
    fn a_planted_resource_is_found_by_its_kind_and_its_id() {
        let file = image(&[
            (MENU, 7, b"seven"),
            (DIALOG, 9, b"nine"),
            (MENU, 8, b"eight"),
        ]);
        assert_eq!(find(&file, MENU, 7), Some(&b"seven"[..]));
        assert_eq!(find(&file, MENU, 8), Some(&b"eight"[..]));
        assert_eq!(find(&file, DIALOG, 9), Some(&b"nine"[..]));
    }

    #[test]
    fn a_kind_or_an_id_the_file_lacks_answers_none() {
        let file = image(&[(MENU, 7, b"seven")]);
        assert_eq!(find(&file, DIALOG, 7), None);
        assert_eq!(find(&file, MENU, 8), None);
    }

    #[test]
    fn bad_bytes_answer_none_and_never_panic() {
        assert_eq!(find(b"", MENU, 7), None);
        assert_eq!(find(&[0xff; 0x400], MENU, 7), None);
        let file = image(&[(MENU, 7, b"seven")]);
        for end in 0..file.len() {
            assert_ne!(find(&file[..end], MENU, 7), Some(&b"wrong"[..]));
        }
        let mut bent = file.clone();
        bent[0x200 + 20] ^= 0xff;
        assert_eq!(find(&bent, MENU, 7), None);
    }

    /// `RT_BITMAP`.
    const BITMAP: u32 = 2;

    #[test]
    fn a_name_is_found_with_its_case_ignored_and_a_number_by_its_pound_sign() {
        let file = labelled(&[
            (BITMAP, Label::Name("PALETTE"), b"colours"),
            (BITMAP, Label::Number(12), b"twelve"),
            (MENU, Label::Name("MAIN"), b"menu"),
        ]);
        let bitmap = Key::Id(BITMAP);
        assert_eq!(
            find_key(&file, bitmap, Key::Name(b"palette")),
            Some(&b"colours"[..])
        );
        assert_eq!(
            find_key(&file, bitmap, Key::Name(b"PALETTE")),
            Some(&b"colours"[..])
        );
        assert_eq!(
            find_key(&file, bitmap, Key::Name(b"#12")),
            Some(&b"twelve"[..])
        );
        assert_eq!(find_key(&file, bitmap, Key::Id(12)), Some(&b"twelve"[..]));
        assert_eq!(
            find_key(&file, Key::Name(b"#4"), Key::Name(b"main")),
            Some(&b"menu"[..])
        );
        assert_eq!(find_key(&file, bitmap, Key::Name(b"PALETT")), None);
        assert_eq!(find_key(&file, bitmap, Key::Name(b"#")), None);
        assert_eq!(find_key(&file, bitmap, Key::Name(b"#1x")), None);
        assert_eq!(find_key(&file, bitmap, Key::Name(b"MAIN")), None);
    }

    #[test]
    fn locate_names_what_is_lacking_and_data_reads_its_entry_back() {
        let file = labelled(&[(BITMAP, Label::Name("PALETTE"), b"colours")]);
        let entry = locate(&file, Key::Id(BITMAP), Key::Name(b"Palette"));
        let (address, size) = entry
            .ok()
            .and_then(|entry| data(&file, entry))
            .unwrap_or_default();
        let at = usize::try_from(address - 0x1000 + 0x200).unwrap_or(usize::MAX);
        assert_eq!((file.get(at..at + 7), size), (Some(&b"colours"[..]), 7));
        assert_eq!(
            locate(&file, Key::Id(MENU), Key::Name(b"PALETTE")),
            Err(Lacks::Kind)
        );
        assert_eq!(
            locate(&file, Key::Id(BITMAP), Key::Name(b"OTHER")),
            Err(Lacks::Name)
        );
        assert_eq!(locate(b"", Key::Id(BITMAP), Key::Id(1)), Err(Lacks::File));
        assert_eq!(data(&file, 0), None);
    }
}
