// SPDX-License-Identifier: MIT
//! `time`: the seconds since 1970-01-01 00:00:00 UTC, as the library
//! worked them out from the host's local clock and its own zone rules.
//!
//! The library never read a UTC clock for `time`. It read the local clock
//! (Win32's `GetLocalTime`), asked the host's zone call whether daylight
//! time was in force (at most once a UTC minute, the answer kept for calls
//! in the same minute: [`FlagCache`]), and turned the local date and time
//! back into UTC by the zone its `_tzset` had settled on at the first such
//! call ([`zone`]): the `TZ` variable when set, else the host's zone
//! record. The arithmetic is [`local_to_time`]: whole days since 1970 from
//! the date, the time of day, the zone's standard bias, and the daylight
//! bias when the flag says daylight time. This crate holds that arithmetic
//! and those rules; a program's front reads the clock, the zone record
//! and `TZ` from its host and hands them in.
//!
//! The C standard leaves `time_t`'s encoding to the library and asks
//! `time` for -1 only when no time is available. The library, kept as
//! found, differs in these ways:
//!
//! - The answer is a signed 32-bit count of seconds. A date before 1970 or
//!   after 2038 answers -1, and from 2038-01-19 03:14:08 UTC on the count
//!   wraps to negative numbers, as the library's 32-bit arithmetic did.
//! - Every fourth year is a leap year, right from 1901 to 2099.
//! - The UTC answer is only as right as the zone rules agree with the
//!   clock. A `TZ` set to a zone other than the host's gives the host's
//!   local time the other zone's bias; a `TZ` in the Unix form
//!   (`America/Chicago`) parses as zero hours with daylight time on.
//! - With `TZ` set, the daylight flag still comes from the host's zone
//!   call, and the daylight bias is the library's default of one hour.
//!
//! Daylight time, 1997 against today. While the host's zone call answers,
//! its own state decides whether daylight time is in force, so the host's
//! current rules apply. Only when that call fails does the library's own
//! test ([`is_in_dst`]) decide, from the zone record's transition dates
//! when `_tzset` read one, else from the United States rule of 1987 to
//! 2006: daylight time from the first Sunday of April at 02:00 to the last
//! Sunday of October at 02:00. Since 2007 the United States rule runs from
//! the second Sunday of March to the first Sunday of November, so the
//! fallback is three to five weeks short at each end. With `TZ` unset and
//! no zone record the library assumed the Pacific zone (`PST8PDT`).

/// A date and time laid out as Win32's `SYSTEMTIME`: eight 16-bit words.
/// The zone record's transition dates use the same layout: a `year` of 0
/// there means `day` is the week of the month (1 to 4, 5 the last) and
/// `day_of_week` the day (0 Sunday); any other year means `day` is the
/// day of the month.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateTime {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

/// The host's zone record: Win32's `TIME_ZONE_INFORMATION` without its
/// two names, which `time` never reads. Biases are in minutes, added to
/// local time to give UTC.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZoneRecord {
    pub bias: i32,
    pub standard_date: DateTime,
    pub standard_bias: i32,
    pub daylight_date: DateTime,
    pub daylight_bias: i32,
}

/// The zone call's answer when it fails, Win32's `TIME_ZONE_ID_INVALID`.
pub const ZONE_INVALID: u32 = 0xffff_ffff;

/// The zone call's answer while daylight time is in force, Win32's
/// `TIME_ZONE_ID_DAYLIGHT`.
pub const ZONE_DAYLIGHT: u32 = 2;

/// Whether the local clock reads daylight time, as `time` decided it.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DstFlag {
    /// The zone call failed: the library's own test decides.
    Unknown = -1,
    /// Standard time, also the answer whenever the record is in doubt.
    #[default]
    Standard = 0,
    /// Daylight time.
    Daylight = 1,
}

/// The library's zone, as its `_tzset` left it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zone {
    /// `_timezone`: seconds added to local standard time to give UTC.
    pub timezone: i32,
    /// `_daylight`: nonzero when the zone keeps daylight time. From `TZ`
    /// it is the byte after the bias, as a signed `char`, as found.
    pub daylight: i32,
    /// `_dstbias`: seconds added in daylight time, -3600 for one hour.
    pub dst_bias: i32,
    /// When daylight time starts, in the zone record's form.
    pub start: DateTime,
    /// When standard time starts again, in daylight time's own clock.
    pub end: DateTime,
}

/// The United States rule of 1987 to 2006, the library's fallback: the
/// first Sunday of April at 02:00.
const US_START: DateTime = DateTime {
    year: 0,
    month: 4,
    day_of_week: 0,
    day: 1,
    hour: 2,
    minute: 0,
    second: 0,
    milliseconds: 0,
};

/// The fallback's end: the last Sunday of October at 02:00.
const US_END: DateTime = DateTime {
    month: 10,
    day: 5,
    ..US_START
};

impl Zone {
    /// The library's zone before `_tzset` changes it, and what it keeps
    /// when `TZ` is empty or unset with no zone record: Pacific time,
    /// eight hours west, daylight time by the fallback rule.
    pub const DEFAULT: Zone = Zone {
        timezone: 8 * 3600,
        daylight: 1,
        dst_bias: -3600,
        start: US_START,
        end: US_END,
    };
}

/// The first year the library answers, as years since 1900.
const BASE_YEAR: i32 = 70;

/// The last year the library answers, as years since 1900 (2038).
const MAX_YEAR: i32 = 138;

/// The leap years from 1900 to 1969, taken back off the count.
const LEAP_YEAR_ADJUST: i32 = 17;

/// 1970-01-01's day of the week, a Thursday (0 is Sunday).
const BASE_DOW: i32 = 4;

/// A day's milliseconds.
const DAY_MS: i32 = 86_400_000;

/// The year day (0 for January 1) of each month's last day, from the day
/// before January: the library's table for common years.
const DAYS: [i32; 13] = [-1, 30, 58, 89, 119, 150, 180, 211, 242, 272, 303, 333, 364];

/// The same for leap years.
const LEAP_DAYS: [i32; 13] = [-1, 30, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334, 365];

/// `_tzset`'s choice of zone: `TZ` when it is set (the variable's bytes,
/// up to any NUL), else the host's zone record as `read` answers it, read
/// only then, as the library read it. An empty `TZ`, or no `TZ` and no
/// record, keeps [`Zone::DEFAULT`].
pub fn zone(tz: Option<&[u8]>, read: impl FnOnce() -> Option<ZoneRecord>) -> Zone {
    match tz.map(|tz| tz.split(|&byte| byte == 0).next().unwrap_or_default()) {
        None => read().map_or(Zone::DEFAULT, |record| from_record(&record)),
        Some([]) => Zone::DEFAULT,
        Some(tz) => from_tz(tz),
    }
}

/// The zone from the host's zone record. The standard bias counts only
/// when the record names a standard date, and daylight time only when it
/// names a daylight date and a nonzero daylight bias; the daylight bias is
/// then counted from the standard bias, since that is already in
/// `timezone`. The transition dates are the record's own.
#[must_use]
pub fn from_record(record: &ZoneRecord) -> Zone {
    let mut timezone = record.bias.wrapping_mul(60);
    if record.standard_date.month != 0 {
        timezone = timezone.wrapping_add(record.standard_bias.wrapping_mul(60));
    }
    let (daylight, dst_bias) = if record.daylight_date.month != 0 && record.daylight_bias != 0 {
        (
            1,
            record
                .daylight_bias
                .wrapping_sub(record.standard_bias)
                .wrapping_mul(60),
        )
    } else {
        (0, 0)
    };
    Zone {
        timezone,
        daylight,
        dst_bias,
        start: record.daylight_date,
        end: record.standard_date,
    }
}

/// The zone from a `TZ` value of the form `NNN[+|-]hh[:mm[:ss]][DDD]`:
/// three bytes of name, skipped whole; a `-` for a zone east of UTC; the
/// hours, minutes and seconds west, each read as C's `atol` reads them;
/// then any byte at all turns daylight time on. The daylight bias and the
/// transition dates stay the defaults: one hour, by the fallback rule.
///
/// Kept as found: the bias is read with `atol`, which skips leading white
/// space and takes a sign, but the walk past it skips only `+` and digits,
/// so a space or a second sign there is read as the daylight name. A value
/// shorter than its three-byte name made the library read past its end;
/// here the missing bytes read as the end.
#[must_use]
pub fn from_tz(tz: &[u8]) -> Zone {
    let at = |index: usize| tz.get(index).copied().unwrap_or(0);
    let rest = |index: usize| tz.get(index..).unwrap_or_default();
    let mut index = 3;
    let east = at(index) == b'-';
    if east {
        index += 1;
    }
    let mut timezone = atol(rest(index)).wrapping_mul(3600);
    while at(index) == b'+' || at(index).is_ascii_digit() {
        index += 1;
    }
    if at(index) == b':' {
        index += 1;
        timezone = timezone.wrapping_add(atol(rest(index)).wrapping_mul(60));
        while at(index).is_ascii_digit() {
            index += 1;
        }
        if at(index) == b':' {
            index += 1;
            timezone = timezone.wrapping_add(atol(rest(index)));
            while at(index).is_ascii_digit() {
                index += 1;
            }
        }
    }
    if east {
        timezone = timezone.wrapping_neg();
    }
    let daylight = i32::from(i8::from_ne_bytes([at(index)]));
    Zone {
        timezone,
        daylight,
        ..Zone::DEFAULT
    }
}

/// C's `atol` in the C locale, as the library's: white space skipped, one
/// sign, then digits, wrapping at 32 bits with no check.
fn atol(text: &[u8]) -> i32 {
    let at = |index: usize| text.get(index).copied().unwrap_or(0);
    let mut index = 0;
    while matches!(at(index), b' ' | 0x09..=0x0d) {
        index += 1;
    }
    let sign = at(index);
    if sign == b'-' || sign == b'+' {
        index += 1;
    }
    let mut total = 0_i32;
    while at(index).is_ascii_digit() {
        total = total
            .wrapping_mul(10)
            .wrapping_add(i32::from(at(index) - b'0'));
        index += 1;
    }
    if sign == b'-' {
        total.wrapping_neg()
    } else {
        total
    }
}

/// `time`'s daylight flag from the host's zone call: its answer `state`
/// and the record it filled. Daylight only when the call says so and the
/// record names a daylight date and bias; standard when in doubt; unknown
/// when the call failed.
#[must_use]
pub fn dst_flag(state: u32, record: &ZoneRecord) -> DstFlag {
    if state == ZONE_INVALID {
        DstFlag::Unknown
    } else if state == ZONE_DAYLIGHT && record.daylight_date.month != 0 && record.daylight_bias != 0
    {
        DstFlag::Daylight
    } else {
        DstFlag::Standard
    }
}

/// `time`'s one-minute memory of the daylight flag, keyed by the UTC
/// clock's year, month, day, hour and minute: a call in the minute the
/// last call read the zone in reuses its flag, unread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FlagCache {
    minute: Option<[u16; 5]>,
    flag: DstFlag,
}

impl FlagCache {
    /// No minute read yet.
    #[must_use]
    pub const fn new() -> Self {
        FlagCache {
            minute: None,
            flag: DstFlag::Standard,
        }
    }

    /// The flag for the UTC clock reading `utc`: the kept one in the same
    /// minute, else `read`'s, kept for that minute.
    pub fn flag(&mut self, utc: &DateTime, read: impl FnOnce() -> DstFlag) -> DstFlag {
        let minute = [utc.year, utc.month, utc.day, utc.hour, utc.minute];
        if self.minute != Some(minute) {
            self.flag = read();
            self.minute = Some(minute);
        }
        self.flag
    }
}

/// The library's `__loctotime_t`: the local date and time `local` (its
/// day of the week and milliseconds unread) to seconds since 1970 UTC, by
/// `zone`'s bias, adding its daylight bias when `flag` says daylight time
/// or, unknown, when the zone keeps daylight time and [`is_in_dst`] says
/// so. Answers -1 for a year before 1970 or after 2038, and for a month
/// the library's table has no row for (past 13, or 0); the day, hour,
/// minute and second are not checked, as the library did not.
#[must_use]
pub fn local_to_time(local: &DateTime, flag: DstFlag, zone: &Zone) -> i32 {
    let year = i32::from(local.year) - 1900;
    if !(BASE_YEAR..=MAX_YEAR).contains(&year) {
        return -1;
    }
    let Some(&before) = DAYS.get(usize::from(local.month).wrapping_sub(1)) else {
        return -1;
    };
    let mut year_day = i32::from(local.day) + before;
    if year % 4 == 0 && local.month > 2 {
        year_day += 1;
    }
    let (hour, minute, second) = (
        i32::from(local.hour),
        i32::from(local.minute),
        i32::from(local.second),
    );
    let days = (year - BASE_YEAR) * 365 + ((year - 1) >> 2) - LEAP_YEAR_ADJUST + year_day;
    let hours = days.wrapping_mul(24).wrapping_add(hour);
    let seconds = hours
        .wrapping_mul(60)
        .wrapping_add(minute)
        .wrapping_mul(60)
        .wrapping_add(second);
    let mut time = seconds.wrapping_add(zone.timezone);
    let daylight = match flag {
        DstFlag::Daylight => true,
        DstFlag::Standard => false,
        DstFlag::Unknown => {
            zone.daylight != 0 && is_in_dst(zone, year, year_day, hour, minute, second)
        }
    };
    if daylight {
        time = time.wrapping_add(zone.dst_bias);
    }
    time
}

/// The library's `_isindst`: whether the local time at `hour`, `minute`
/// and `second` of year day `year_day` (0 for January 1) of `year` (years
/// since 1900) is daylight time by `zone`'s transition dates. Both dates
/// are found for the year asked; the end, given in daylight time's clock,
/// is moved back by the daylight bias into standard time's, and may move
/// to the day before. A start later in the year than the end is the
/// southern ordering, daylight time spanning the new year.
///
/// The library handed this test the hour alone, leaving its minute and
/// second fields as they lay (as remembered, not measured); here the
/// caller's minute and second count, which gives the same answer for
/// every transition on the hour. A transition date whose month the
/// library's table has no row for answers standard time here, where the
/// library read outside its table.
#[must_use]
pub fn is_in_dst(
    zone: &Zone,
    year: i32,
    year_day: i32,
    hour: i32,
    minute: i32,
    second: i32,
) -> bool {
    if zone.daylight == 0 {
        return false;
    }
    let (Some((start_day, start_ms)), Some((end_day, end_ms))) = (
        transition(&zone.start, year, None),
        transition(&zone.end, year, Some(zone.dst_bias)),
    ) else {
        return false;
    };
    if start_day < end_day {
        if year_day < start_day || year_day > end_day {
            return false;
        }
        if year_day > start_day && year_day < end_day {
            return true;
        }
    } else {
        if year_day < end_day || year_day > start_day {
            return true;
        }
        if year_day > end_day && year_day < start_day {
            return false;
        }
    }
    let ms = second
        .wrapping_add(minute.wrapping_mul(60))
        .wrapping_add(hour.wrapping_mul(3600))
        .wrapping_mul(1000);
    if year_day == start_day {
        ms >= start_ms
    } else {
        ms < end_ms
    }
}

/// The library's `cvtdate`: a transition `date` in `year` (since 1900) as
/// its year day and its milliseconds into that day. For the end of
/// daylight time `end_bias` is the daylight bias, applied with the day
/// moved when the milliseconds leave the day; for the start it is `None`.
fn transition(date: &DateTime, year: i32, end_bias: Option<i32>) -> Option<(i32, i32)> {
    let table = if year % 4 == 0 { &LEAP_DAYS } else { &DAYS };
    let month = usize::from(date.month);
    let before = *table.get(month.wrapping_sub(1))?;
    let mut year_day = if date.year == 0 {
        let first = before + 1;
        let first_dow = (first + (year - BASE_YEAR) * 365 + ((year - 1) >> 2) - LEAP_YEAR_ADJUST
            + BASE_DOW)
            % 7;
        let (dow, week) = (i32::from(date.day_of_week), i32::from(date.day));
        let weeks = if first_dow <= dow { week - 1 } else { week };
        let mut year_day = first + (dow - first_dow) + weeks * 7;
        if week == 5 && year_day > *table.get(month)? {
            year_day -= 7;
        }
        year_day
    } else {
        before + i32::from(date.day)
    };
    let clock = i32::from(date.second) + 60 * (i32::from(date.minute) + 60 * i32::from(date.hour));
    let mut ms = i32::from(date.milliseconds).wrapping_add(clock.wrapping_mul(1000));
    if let Some(bias) = end_bias {
        ms = ms.wrapping_add(bias.wrapping_mul(1000));
        if ms < 0 {
            ms += DAY_MS;
            year_day -= 1;
        } else if ms >= DAY_MS {
            ms -= DAY_MS;
            year_day += 1;
        }
    }
    Some((year_day, ms))
}

#[cfg(test)]
mod tests {
    use super::{
        DateTime, DstFlag, FlagCache, ZONE_DAYLIGHT, ZONE_INVALID, Zone, ZoneRecord, dst_flag,
        from_record, from_tz, is_in_dst, local_to_time, zone,
    };

    fn at(year: u16, month: u16, day: u16, hour: u16, minute: u16, second: u16) -> DateTime {
        DateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
            ..DateTime::default()
        }
    }

    /// A rule date in the record's week-of-month form.
    fn rule(month: u16, week: u16, hour: u16) -> DateTime {
        DateTime {
            month,
            day: week,
            hour,
            ..DateTime::default()
        }
    }

    const UTC: Zone = Zone {
        timezone: 0,
        daylight: 0,
        dst_bias: 0,
        ..Zone::DEFAULT
    };

    /// The United States' Central zone as a host of today records it.
    fn central() -> ZoneRecord {
        ZoneRecord {
            bias: 360,
            standard_date: rule(11, 1, 2),
            standard_bias: 0,
            daylight_date: rule(3, 2, 2),
            daylight_bias: -60,
        }
    }

    #[test]
    fn utc_dates() {
        assert_eq!(
            local_to_time(&at(1970, 1, 1, 0, 0, 0), DstFlag::Standard, &UTC),
            0
        );
        assert_eq!(
            local_to_time(&at(2000, 1, 1, 0, 0, 0), DstFlag::Standard, &UTC),
            946_684_800
        );
        assert_eq!(
            local_to_time(&at(1972, 3, 1, 0, 0, 0), DstFlag::Standard, &UTC),
            790 * 86_400
        );
    }

    /// Before 1970 and after 2038: -1. The last second of 2^31 and the wrap.
    #[test]
    fn range_and_wrap() {
        assert_eq!(
            local_to_time(&at(1969, 12, 31, 23, 59, 59), DstFlag::Standard, &UTC),
            -1
        );
        assert_eq!(
            local_to_time(&at(2039, 1, 1, 0, 0, 0), DstFlag::Standard, &UTC),
            -1
        );
        assert_eq!(
            local_to_time(&at(2038, 1, 19, 3, 14, 7), DstFlag::Standard, &UTC),
            i32::MAX
        );
        assert_eq!(
            local_to_time(&at(2038, 1, 19, 3, 14, 8), DstFlag::Standard, &UTC),
            i32::MIN
        );
        assert_eq!(
            local_to_time(&at(2026, 0, 1, 0, 0, 0), DstFlag::Standard, &UTC),
            -1
        );
        assert_eq!(
            local_to_time(&at(2026, 14, 1, 0, 0, 0), DstFlag::Standard, &UTC),
            -1
        );
    }

    /// The host's record: local time plus the bias, less an hour in daylight time.
    #[test]
    fn host_zone_record() {
        let zone = from_record(&central());
        assert_eq!(
            zone,
            Zone {
                timezone: 21_600,
                daylight: 1,
                dst_bias: -3600,
                start: rule(3, 2, 2),
                end: rule(11, 1, 2)
            }
        );
        assert_eq!(
            local_to_time(&at(2026, 7, 4, 12, 0, 0), DstFlag::Daylight, &zone),
            1_783_184_400
        );
        assert_eq!(
            local_to_time(&at(2026, 1, 15, 12, 0, 0), DstFlag::Standard, &zone),
            1_768_500_000
        );
    }

    /// A record with no daylight date, or a daylight bias of 0: no daylight
    /// time. The standard bias counts only with a standard date.
    #[test]
    fn record_without_daylight() {
        let none = ZoneRecord {
            bias: 420,
            standard_bias: 15,
            ..ZoneRecord::default()
        };
        assert_eq!(
            from_record(&none),
            Zone {
                timezone: 25_200,
                daylight: 0,
                dst_bias: 0,
                ..from_record(&none)
            }
        );
        let flat = ZoneRecord {
            daylight_bias: 0,
            standard_bias: 10,
            ..central()
        };
        let zone = from_record(&flat);
        assert_eq!(
            (zone.timezone, zone.daylight, zone.dst_bias),
            (22_200, 0, 0)
        );
        let odd = ZoneRecord {
            standard_bias: 10,
            daylight_bias: -50,
            ..central()
        };
        assert_eq!(from_record(&odd).dst_bias, -3600);
    }

    #[test]
    fn tz_values() {
        let tz = |text: &str| from_tz(text.as_bytes());
        assert_eq!(
            tz("EST5EDT"),
            Zone {
                timezone: 18_000,
                daylight: i32::from(b'E'),
                ..Zone::DEFAULT
            }
        );
        assert_eq!(tz("PST8").timezone, 28_800);
        assert_eq!(tz("PST8").daylight, 0);
        assert_eq!(
            tz("GMT0"),
            Zone {
                timezone: 0,
                daylight: 0,
                ..Zone::DEFAULT
            }
        );
        assert_eq!(tz("IST-5:30").timezone, -19_800);
        assert_eq!(
            tz("AAA+3:15:20BBB"),
            Zone {
                timezone: 11_720,
                daylight: i32::from(b'B'),
                ..Zone::DEFAULT
            }
        );
        // The Unix form: zero hours, and 'r' turns daylight time on.
        assert_eq!(
            tz("America/Chicago"),
            Zone {
                timezone: 0,
                daylight: i32::from(b'r'),
                ..Zone::DEFAULT
            }
        );
        // atol skips the space, the walk does not: the space is the name.
        assert_eq!(
            tz("EST 5EDT"),
            Zone {
                timezone: 18_000,
                daylight: i32::from(b' '),
                ..Zone::DEFAULT
            }
        );
        // Shorter than its name: the end.
        assert_eq!(
            tz("AB"),
            Zone {
                timezone: 0,
                daylight: 0,
                ..Zone::DEFAULT
            }
        );
        // A byte past 0x7f is a signed char.
        assert_eq!(from_tz(b"EST5\xe9").daylight, -23);
    }

    #[test]
    fn tzset_choice() {
        let record = central();
        assert_eq!(zone(None, || Some(record)), from_record(&record));
        assert_eq!(zone(None, || None), Zone::DEFAULT);
        assert_eq!(
            zone(Some(&b""[..]), || unreachable!("TZ set: no record read")),
            Zone::DEFAULT
        );
        assert_eq!(
            zone(Some(&b"\0EST5"[..]), || unreachable!(
                "TZ set: no record read"
            )),
            Zone::DEFAULT
        );
        assert_eq!(
            zone(Some(&b"EST5EDT"[..]), || unreachable!(
                "TZ set: no record read"
            ))
            .timezone,
            18_000
        );
    }

    #[test]
    fn flag_from_the_zone_call() {
        let record = central();
        assert_eq!(dst_flag(ZONE_DAYLIGHT, &record), DstFlag::Daylight);
        assert_eq!(dst_flag(1, &record), DstFlag::Standard);
        assert_eq!(dst_flag(0, &record), DstFlag::Standard);
        assert_eq!(dst_flag(ZONE_INVALID, &record), DstFlag::Unknown);
        let no_bias = ZoneRecord {
            daylight_bias: 0,
            ..record
        };
        assert_eq!(dst_flag(ZONE_DAYLIGHT, &no_bias), DstFlag::Standard);
        let no_date = ZoneRecord {
            daylight_date: DateTime::default(),
            ..record
        };
        assert_eq!(dst_flag(ZONE_DAYLIGHT, &no_date), DstFlag::Standard);
    }

    #[test]
    fn flag_kept_for_a_minute() {
        let mut cache = FlagCache::new();
        let mut reads = 0;
        let mut read = |flag| {
            reads += 1;
            flag
        };
        assert_eq!(
            cache.flag(&at(2026, 3, 8, 7, 59, 10), || read(DstFlag::Standard)),
            DstFlag::Standard
        );
        assert_eq!(
            cache.flag(&at(2026, 3, 8, 7, 59, 59), || read(DstFlag::Daylight)),
            DstFlag::Standard
        );
        assert_eq!(
            cache.flag(&at(2026, 3, 8, 8, 0, 0), || read(DstFlag::Daylight)),
            DstFlag::Daylight
        );
        assert_eq!(reads, 2);
    }

    /// The 1997 fallback in 1997: 6 April (year day 95) from 02:00 to 26
    /// October (year day 298) until 01:00 standard time.
    #[test]
    fn fallback_rule_in_1997() {
        let zone = Zone::DEFAULT;
        assert!(!is_in_dst(&zone, 97, 94, 12, 0, 0));
        assert!(!is_in_dst(&zone, 97, 95, 1, 59, 59));
        assert!(is_in_dst(&zone, 97, 95, 2, 0, 0));
        assert!(is_in_dst(&zone, 97, 200, 0, 0, 0));
        assert!(is_in_dst(&zone, 97, 298, 0, 59, 59));
        assert!(!is_in_dst(&zone, 97, 298, 1, 0, 0));
        assert!(!is_in_dst(&zone, 97, 299, 0, 0, 0));
        // 1997-04-06 01:00 Pacific standard is 09:00 UTC; 03:00 daylight is 10:00.
        assert_eq!(
            local_to_time(&at(1997, 4, 6, 1, 0, 0), DstFlag::Unknown, &zone),
            860_317_200
        );
        assert_eq!(
            local_to_time(&at(1997, 4, 6, 3, 0, 0), DstFlag::Unknown, &zone),
            860_317_200 + 3600
        );
    }

    /// The fallback against today's rule in 2026: 20 March (year day 78)
    /// is daylight time today and standard time by the 1997 rule, which
    /// starts 5 April (94) and ends 25 October (297).
    #[test]
    fn fallback_rule_in_2026() {
        let zone = Zone::DEFAULT;
        assert!(!is_in_dst(&zone, 126, 78, 12, 0, 0));
        assert!(!is_in_dst(&zone, 126, 93, 12, 0, 0));
        assert!(is_in_dst(&zone, 126, 94, 2, 0, 0));
        assert!(is_in_dst(&zone, 126, 297, 0, 30, 0));
        assert!(!is_in_dst(&zone, 126, 298, 12, 0, 0));
        // Today's rule, from the record: 8 March (66) to 1 November (304).
        let today = from_record(&central());
        assert!(is_in_dst(&today, 126, 78, 12, 0, 0));
        assert!(!is_in_dst(&today, 126, 66, 1, 59, 59));
        assert!(is_in_dst(&today, 126, 66, 2, 0, 0));
        assert!(is_in_dst(&today, 126, 304, 0, 59, 59));
        assert!(!is_in_dst(&today, 126, 304, 1, 0, 0));
    }

    /// A leap year's fallback: 7 April (97) to 27 October (300) in 2024.
    #[test]
    fn fallback_rule_in_a_leap_year() {
        let zone = Zone::DEFAULT;
        assert!(!is_in_dst(&zone, 124, 96, 12, 0, 0));
        assert!(is_in_dst(&zone, 124, 97, 2, 0, 0));
        assert!(is_in_dst(&zone, 124, 300, 0, 0, 0));
        assert!(!is_in_dst(&zone, 124, 300, 1, 0, 0));
    }

    /// The southern ordering: daylight time from October to April spans
    /// the new year.
    #[test]
    fn southern_ordering() {
        let record = ZoneRecord {
            bias: -600,
            standard_date: rule(4, 1, 3),
            standard_bias: 0,
            daylight_date: rule(10, 1, 2),
            daylight_bias: -60,
        };
        let zone = from_record(&record);
        assert!(is_in_dst(&zone, 126, 10, 12, 0, 0));
        assert!(!is_in_dst(&zone, 126, 160, 12, 0, 0));
        assert!(is_in_dst(&zone, 126, 360, 12, 0, 0));
    }

    /// A record date in the day-of-month form (its year nonzero).
    #[test]
    fn absolute_transition_dates() {
        let record = ZoneRecord {
            daylight_date: DateTime {
                year: 1,
                month: 4,
                day: 15,
                hour: 2,
                ..DateTime::default()
            },
            standard_date: DateTime {
                year: 1,
                month: 9,
                day: 30,
                hour: 2,
                ..DateTime::default()
            },
            ..central()
        };
        let zone = from_record(&record);
        // 15 April is year day 104 in a common year, 105 in a leap year.
        assert!(!is_in_dst(&zone, 126, 103, 12, 0, 0));
        assert!(is_in_dst(&zone, 126, 104, 2, 0, 0));
        assert!(!is_in_dst(&zone, 124, 104, 12, 0, 0));
        assert!(is_in_dst(&zone, 124, 105, 2, 0, 0));
    }

    /// Unknown flag with a zone that keeps no daylight time: standard.
    #[test]
    fn unknown_without_daylight() {
        let zone = Zone {
            daylight: 0,
            ..Zone::DEFAULT
        };
        assert_eq!(
            local_to_time(&at(1997, 7, 1, 12, 0, 0), DstFlag::Unknown, &zone),
            local_to_time(&at(1997, 7, 1, 12, 0, 0), DstFlag::Standard, &zone)
        );
    }
}
