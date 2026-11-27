// SPDX-License-Identifier: MIT
//! `wsprintfA` on a row of no game, in its own test binary so its log
//! sink is the one logger: the lib's `rows.rs` installs its own. Each fence is a relationship the call's
//! Microsoft Learn page states; each want is a value the front's own DEBUG
//! lines showed (`scene`, read by `format_lines`), never a target's: no
//! Windows run stands behind these. The line shows numbers in hex: `e=7a`
//! is 122.

mod test_log;

use std::cell::Cell;

use Argument::{Number, Text, Wide};
use kernel_text::table::{Calls, Errors, Row};
use kernel_text::{Argument, Front, MAX_BUFFER, Portable, Wanted, wanted};
use test_log::debug_lines;

thread_local! {
    static ERROR: Cell<u32> = const { Cell::new(0) };
}

fn keep(code: u32) {
    ERROR.with(|error| error.set(code));
}

/// The lib tests' row of no game: its names are never read here.
static ROW: Row = Row {
    file: "test",
    calls: Calls {
        ansi_code_page: "acp",
        oem_code_page: "oemcp",
        code_page_info: "cpinfo",
        to_wide: "to_wide",
        to_bytes: "to_bytes",
        string_type: "type",
        string_type_w: "type_w",
        map_string: "map",
        map_string_w: "map_w",
        compare: "compare",
        compare_w: "compare_w",
        locale_info: "info",
        locale_info_w: "info_w",
    },
    ansi: 1252,
    oem: 437,
    locale: 0x409,
    locale_info: &[(0x1004, "1252")],
    errors: Errors {
        invalid_parameter: 87,
        insufficient_buffer: 122,
        invalid_flags: 1004,
    },
};

fn front() -> Front<Portable> {
    Front::new(&ROW, Portable::new(keep))
}

/// The lines `scene` wrote, as the run showed them.
const FORMAT_LINES: [&str; 8] = [
    r#"imp.call c=USER32!wsprintfA a=fffffffb,fffffffb,1f,beef,1234 s="%d %u %#x %X %p" v=20 o="-5 4294967291 0x1f BEEF 00001234" e=0 by=kernel-text"#,
    r#"imp.call c=USER32!wsprintfA a=2a,2a,ffffffd6,2a,7,0,abcdef,ab s=[%5d][%-5d][%05d][%-05d][%.3d][%.0d][%.3s][%-4s|] v=30 o="[   42][42   ][-0042][42000][007][0][abc][ab  |]" e=0 by=kernel-text"#,
    r#"imp.call c=USER32!wsprintfA a=1 s="100%% %f %-5q" v=8 o="100% f q" e=0 by=kernel-text"#,
    r#"imp.call c=USER32!wsprintfA a=ffff,1ffff,ab,cd s="%hd %hu %lx %IX" v=e o="-1 65535 ab CD" e=0 by=kernel-text"#,
    r"imp.call c=USER32!wsprintfA a=41,62,e9,20ac,0,x\x2cy,\u20ac\u002c\u0100,z s=%c%hc%C%lc%c|%s|%S|%ls v=e o=Ab\xe9\x80|x,y|\x80,?|z e=0 by=kernel-text",
    r"imp.call c=USER32!wsprintfA a=overflowing s=%s v=7 o=overflo e=7a by=kernel-text",
    r#"imp.call c=USER32!wsprintfA a=5 s="%d and %d" v=6 o="5 and " e=57 by=kernel-text"#,
    r#"imp.call c=USER32!wsprintfA a=1 s=%s v=0 o="" e=57 by=kernel-text"#,
];

/// A signed word as the stack holds it.
fn signed(number: i32) -> Argument<'static> {
    Number(u32::from_ne_bytes(number.to_ne_bytes()))
}

/// The bytes stored up to the null, the answer, and the error left, the
/// error cleared first; the buffer is `size` bytes.
fn sized(size: usize, format: &[u8], arguments: &[Argument<'_>]) -> (Vec<u8>, i32, u32) {
    keep(0);
    let mut out = vec![0xAA_u8; size];
    let value = front().format(&mut out, format, arguments);
    let end = out.iter().position(|byte| *byte == 0).unwrap_or(out.len());
    out.truncate(end);
    (out, value, ERROR.with(Cell::get))
}

fn formatted(format: &[u8], arguments: &[Argument<'_>]) -> (Vec<u8>, i32, u32) {
    sized(MAX_BUFFER, format, arguments)
}

/// One run over the page's rules: the signs and the bases, the flags,
/// width and precision, the types the page does not list, the characters
/// and the wide texts through 1252, a short buffer, a missing argument and
/// one of the wrong kind.
fn scene() {
    formatted(
        b"%d %u %#x %X %p",
        &[
            signed(-5),
            signed(-5),
            Number(31),
            Number(0xbeef),
            Number(0x1234),
        ],
    );
    formatted(
        b"[%5d][%-5d][%05d][%-05d][%.3d][%.0d][%.3s][%-4s|]",
        &[
            Number(42),
            Number(42),
            signed(-42),
            Number(42),
            Number(7),
            Number(0),
            Text(b"abcdef"),
            Text(b"ab"),
        ],
    );
    formatted(b"100%% %f %-5q", &[Number(1)]);
    formatted(
        b"%hd %hu %lx %IX",
        &[Number(0xffff), Number(0x1_ffff), Number(0xab), Number(0xcd)],
    );
    let euro = [0x20ac_u16, u16::from(b','), 0x0100];
    formatted(
        b"%c%hc%C%lc%c|%s|%S|%ls",
        &[
            Number(u32::from(b'A')),
            Number(u32::from(b'b')),
            Number(0xe9),
            Number(0x20ac),
            Number(0),
            Text(b"x,y"),
            Wide(&euro),
            Wide(&[u16::from(b'z')]),
        ],
    );
    sized(8, b"%s", &[Text(b"overflowing")]);
    formatted(b"%d and %d", &[Number(5)]);
    formatted(b"%s", &[Number(1)]);
}

#[test]
fn format_lines() {
    let lines = debug_lines(scene);
    for line in &lines {
        println!("{line}");
    }
    assert_eq!(lines, FORMAT_LINES);
}

/// The answer is the count stored, up to the null.
#[test]
fn the_answer_is_the_output_up_to_its_null() {
    let got = [
        formatted(b"", &[]),
        formatted(b"plain", &[]),
        formatted(b"%s=%d", &[Text(b"key"), Number(12)]),
    ]
    .map(|(out, value, error)| (usize::try_from(value) == Ok(out.len()), error));
    assert_eq!(got, [(true, 0); 3]);
}

/// `%d` is signed, `%u` the same word unsigned, `%#x` prefixed `0x`.
#[test]
fn signed_unsigned_and_prefixed_hex() {
    let got = [
        formatted(b"%d", &[signed(-5)]).0,
        formatted(b"%u", &[signed(-5)]).0,
        formatted(b"%#x", &[Number(31)]).0,
    ];
    assert_eq!(
        got,
        [b"-5".to_vec(), b"4294967291".to_vec(), b"0x1f".to_vec()]
    );
}

/// The width pads on the side `-` names with the byte `0` names, and
/// never cuts; the precision is a number's fewest digits and a text's
/// most characters.
#[test]
fn width_flags_and_precision() {
    let got = formatted(
        b"[%5d][%-5d][%05d][%2d][%.3d][%.3s][%.9s]",
        &[
            Number(42),
            Number(42),
            Number(42),
            Number(12345),
            Number(7),
            Text(b"abcdef"),
            Text(b"ab"),
        ],
    );
    let want = b"[   42][42   ][00042][12345][007][abc][ab]";
    assert_eq!(got, (want.to_vec(), 42, 0));
}

/// `%%` gives one `%`, and takes no argument.
#[test]
fn two_percents_give_one() {
    assert_eq!(formatted(b"%%%d", &[Number(3)]), (b"%3".to_vec(), 2, 0));
}

/// A 2,000-byte text stores 1,023 bytes and the null: the answer is below
/// the expected length, and the row's too-small-buffer error is kept.
#[test]
fn a_long_text_stops_at_the_cap() {
    let long = vec![b'a'; 2000];
    let (out, value, error) = formatted(b"%s", &[Text(&long)]);
    let got = (out.len(), value, error);
    assert_eq!(got, (1023, 1023, ROW.errors.insufficient_buffer));
}

/// `%S` of a wide text comes out through code page 1252, a unit 1252
/// lacks as its default byte.
#[test]
fn a_wide_text_goes_through_1252() {
    let units = [u16::from(b'c'), 0x00e9, 0x20ac, 0x0100];
    let got = formatted(b"%S", &[Wide(&units)]);
    assert_eq!(got, (b"c\xe9\x80?".to_vec(), 4, 0));
}

/// The refusals: a type the page does not list writes its character and
/// takes no argument; an argument missing or of the wrong kind stops the
/// output with the row's bad-argument error.
#[test]
fn unlisted_types_and_wrong_arguments() {
    let got = [
        formatted(b"%f%d", &[Number(9)]),
        formatted(b"%d and %d", &[Number(5)]),
        formatted(b"[%s]", &[Number(1)]),
    ];
    let bad = ROW.errors.invalid_parameter;
    let want = [
        (b"f9".to_vec(), 2, 0),
        (b"5 and ".to_vec(), 6, bad),
        (b"[".to_vec(), 1, bad),
    ];
    assert_eq!(got, want);
}

/// `wanted` reads the fields as `format` does: a listed type takes one
/// argument of its kind, whatever its flags, width, precision and prefix;
/// `%%`, an unlisted type and a `%` at the end take none.
#[test]
fn wanted_reads_the_fields_as_format_does() {
    let got: Vec<Wanted> = wanted(b"%-#08.3lx %% %f %hs %S %ls %hS %c %5.2s %p %").collect();
    assert_eq!(
        got,
        [
            Wanted::Number,
            Wanted::Text,
            Wanted::Wide,
            Wanted::Wide,
            Wanted::Text,
            Wanted::Number,
            Wanted::Text,
            Wanted::Number,
        ]
    );
}
