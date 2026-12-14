use std::{fmt, time::SystemTime};

use jiff::{
    Timestamp,
    fmt::rfc2822,
    tz::{Offset as JiffOffset, TimeZone},
};

use super::{Header, HeaderName, HeaderValue};
use crate::BoxError;

const OBSOLETE_ZONES: [&str; 10] = [
    "ut", "gmt", "est", "edt", "cst", "cdt", "mst", "mdt", "pst", "pdt",
];

/// UTC offset of a [`Date`], in minutes east of UTC
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Offset(i16);

impl Offset {
    /// UTC (`+0000`)
    pub const UTC: Self = Self(0);

    /// Build from minutes east of UTC
    ///
    /// Returns an error for magnitudes above 1439 (23:59).
    pub fn from_minutes(minutes: i16) -> Result<Self, BoxError> {
        if (-1439..=1439).contains(&minutes) {
            Ok(Self(minutes))
        } else {
            Err("offset out of range".into())
        }
    }

    /// Minutes east of UTC
    pub fn minutes(self) -> i16 {
        self.0
    }
}

impl fmt::Display for Offset {
    /// Formats the offset as a numeric `±HHMM` zone
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let minutes = self.0.unsigned_abs();
        let sign = if self.0 < 0 { '-' } else { '+' };
        write!(f, "{}{:02}{:02}", sign, minutes / 60, minutes % 60)
    }
}

/// Convert a [`SystemTime`] to a [`Timestamp`] at whole-second precision
fn timestamp_from_system_time(st: SystemTime) -> Timestamp {
    let timestamp =
        Timestamp::try_from(st).expect("date is outside the range supported by RFC 2822");
    Timestamp::from_second(timestamp.as_second()).expect("truncated timestamp is in range")
}

/// Message `Date` header
///
/// Defined in [RFC2822](https://tools.ietf.org/html/rfc2822#section-3.3)
///
/// Carries the UTC offset at which the message was sent alongside the instant, rendered as a numeric `±HHMM` zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    timestamp: Timestamp,
    offset: Offset,
}

impl Date {
    /// Build a `Date` from [`SystemTime`], in UTC
    pub fn new(st: SystemTime) -> Self {
        Self {
            timestamp: timestamp_from_system_time(st),
            offset: Offset::UTC,
        }
    }

    /// Build a `Date` from [`SystemTime`] at a given UTC [`Offset`]
    ///
    /// The wall-clock time and weekday are derived from the instant shifted by `offset`.
    pub fn new_with_offset(st: SystemTime, offset: Offset) -> Self {
        Self {
            timestamp: timestamp_from_system_time(st),
            offset,
        }
    }

    /// Get the current date
    ///
    /// Shortcut for `Date::new(SystemTime::now())`
    pub fn now() -> Self {
        Self::new(crate::time::now())
    }

    /// Get the UTC offset of this date
    pub fn offset(self) -> Offset {
        self.offset
    }
}

/// Remove trailing RFC 2822 comments, including nested ones
fn strip_trailing_comments(mut s: &str) -> &str {
    loop {
        let trimmed = s.trim_end();
        if !trimmed.ends_with(')') {
            return trimmed;
        }
        let mut depth = 0usize;
        let mut start = None;
        for (i, ch) in trimmed.char_indices().rev() {
            match ch {
                ')' => depth += 1,
                '(' => {
                    depth -= 1;
                    if depth == 0 {
                        start = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        match start {
            Some(i) => s = &trimmed[..i],
            None => return trimmed,
        }
    }
}

/// Reject `-0000` and zones whose meaning is unknown
fn validate_zone(s: &str) -> Result<(), BoxError> {
    let s = strip_trailing_comments(s);
    if s.ends_with("-0000") {
        return Err("-0000 (unknown local time) is not supported".into());
    }
    let zone = s
        .rsplit_once(char::is_whitespace)
        .map_or(s, |(_, zone)| zone);
    if zone.starts_with('+') || zone.starts_with('-') {
        return Ok(());
    }
    if !zone.is_empty()
        && zone.chars().all(|c| c.is_ascii_alphabetic())
        && !OBSOLETE_ZONES
            .iter()
            .any(|known| zone.eq_ignore_ascii_case(known))
    {
        return Err(format!("unsupported time zone: {zone}").into());
    }
    Ok(())
}

impl Header for Date {
    fn name() -> HeaderName {
        HeaderName::new_from_ascii_str("Date")
    }

    fn parse(s: &str) -> Result<Self, BoxError> {
        let s = s.trim();
        validate_zone(s)?;
        let zdt = rfc2822::parse(s)?;
        Ok(Self {
            timestamp: zdt.timestamp(),
            offset: Offset::from_minutes((zdt.offset().seconds() / 60) as i16)?,
        })
    }

    fn display(&self) -> HeaderValue {
        let offset = JiffOffset::from_seconds(i32::from(self.offset.minutes()) * 60)
            .expect("validated offset is in range");
        let zdt = self.timestamp.to_zoned_datetime(TimeZone::fixed(offset));
        let val = zdt.strftime("%a, %d %b %Y %H:%M:%S %z").to_string();
        HeaderValue::dangerous_new_pre_encoded(Self::name(), val.clone(), val)
    }
}

impl From<SystemTime> for Date {
    fn from(st: SystemTime) -> Self {
        Self::new(st)
    }
}

impl From<Date> for SystemTime {
    fn from(this: Date) -> SystemTime {
        SystemTime::try_from(this.timestamp)
            .expect("date is outside the range supported by SystemTime")
    }
}

#[cfg(test)]
mod test {
    use std::time::{Duration, SystemTime};

    use pretty_assertions::assert_eq;

    use super::{Date, Offset};
    use crate::message::header::{HeaderName, HeaderValue, Headers};

    #[test]
    fn format_date() {
        let mut headers = Headers::new();

        // Tue, 15 Nov 1994 08:12:31 GMT
        headers.set(Date::from(
            SystemTime::UNIX_EPOCH + Duration::from_secs(784887151),
        ));

        assert_eq!(
            headers.to_string(),
            "Date: Tue, 15 Nov 1994 08:12:31 +0000\r\n".to_owned()
        );

        // Tue, 15 Nov 1994 08:12:32 GMT
        headers.set(Date::from(
            SystemTime::UNIX_EPOCH + Duration::from_secs(784887152),
        ));

        assert_eq!(
            headers.to_string(),
            "Date: Tue, 15 Nov 1994 08:12:32 +0000\r\n"
        );
    }

    #[test]
    fn parse_date() {
        let mut headers = Headers::new();

        headers.insert_raw(HeaderValue::new(
            HeaderName::new_from_ascii_str("Date"),
            "Tue, 15 Nov 1994 08:12:31 +0000".to_owned(),
        ));

        assert_eq!(
            headers.get::<Date>(),
            Some(Date::from(
                SystemTime::UNIX_EPOCH + Duration::from_secs(784887151),
            ))
        );

        headers.insert_raw(HeaderValue::new(
            HeaderName::new_from_ascii_str("Date"),
            "Tue, 15 Nov 1994 08:12:32 +0000".to_owned(),
        ));

        assert_eq!(
            headers.get::<Date>(),
            Some(Date::from(
                SystemTime::UNIX_EPOCH + Duration::from_secs(784887152),
            ))
        );
    }

    #[test]
    fn format_date_with_offset() {
        let mut headers = Headers::new();
        headers.set(Date::new_with_offset(
            SystemTime::UNIX_EPOCH + Duration::from_secs(784887151),
            Offset::from_minutes(480).unwrap(),
        ));
        assert_eq!(
            headers.to_string(),
            "Date: Tue, 15 Nov 1994 16:12:31 +0800\r\n".to_owned()
        );
    }

    #[test]
    fn format_date_with_negative_offset_crossing_midnight() {
        let mut headers = Headers::new();
        headers.set(Date::new_with_offset(
            SystemTime::UNIX_EPOCH + Duration::from_secs(784887151),
            Offset::from_minutes(-600).unwrap(),
        ));
        assert_eq!(
            headers.to_string(),
            "Date: Mon, 14 Nov 1994 22:12:31 -1000\r\n".to_owned()
        );
    }

    #[test]
    fn parse_date_with_offset() {
        let mut headers = Headers::new();
        headers.insert_raw(HeaderValue::new(
            HeaderName::new_from_ascii_str("Date"),
            "Wed, 01 Jan 2025 00:00:00 +0800".to_owned(),
        ));
        assert_eq!(
            headers.get::<Date>(),
            Some(Date::new_with_offset(
                SystemTime::UNIX_EPOCH + Duration::from_secs(1735660800),
                Offset::from_minutes(480).unwrap(),
            ))
        );
        headers.set(headers.get::<Date>().unwrap());
        assert_eq!(
            headers.to_string(),
            "Date: Wed, 01 Jan 2025 00:00:00 +0800\r\n".to_owned()
        );
    }

    #[test]
    fn parse_rejects_unknown_local_time() {
        let mut headers = Headers::new();
        headers.insert_raw(HeaderValue::new(
            HeaderName::new_from_ascii_str("Date"),
            "Tue, 15 Nov 1994 08:12:31 -0000".to_owned(),
        ));
        assert_eq!(headers.get::<Date>(), None);
    }

    #[test]
    fn parse_rejects_unknown_local_time_with_comment() {
        let mut headers = Headers::new();
        headers.insert_raw(HeaderValue::new(
            HeaderName::new_from_ascii_str("Date"),
            "Tue, 15 Nov 1994 08:12:31 -0000 (UTC)".to_owned(),
        ));
        assert_eq!(headers.get::<Date>(), None);
    }

    #[test]
    fn parse_accepts_obsolete_zone() {
        let mut headers = Headers::new();
        headers.insert_raw(HeaderValue::new(
            HeaderName::new_from_ascii_str("Date"),
            "Tue, 15 Nov 1994 08:12:31 EST".to_owned(),
        ));
        assert_eq!(
            headers.get::<Date>(),
            Some(Date::new_with_offset(
                SystemTime::UNIX_EPOCH + Duration::from_secs(784887151 + 5 * 3600),
                Offset::from_minutes(-300).unwrap(),
            ))
        );
        headers.set(headers.get::<Date>().unwrap());
        assert_eq!(
            headers.to_string(),
            "Date: Tue, 15 Nov 1994 08:12:31 -0500\r\n".to_owned()
        );
    }

    #[test]
    fn parse_rejects_unknown_zone() {
        let mut headers = Headers::new();
        headers.insert_raw(HeaderValue::new(
            HeaderName::new_from_ascii_str("Date"),
            "Tue, 15 Nov 1994 08:12:31 XYZ".to_owned(),
        ));
        assert_eq!(headers.get::<Date>(), None);
    }

    #[test]
    fn parse_rejects_asctime() {
        let mut headers = Headers::new();
        headers.insert_raw(HeaderValue::new(
            HeaderName::new_from_ascii_str("Date"),
            "Tue Nov 15 08:12:31 1994".to_owned(),
        ));
        assert_eq!(headers.get::<Date>(), None);
    }

    #[test]
    fn system_time_roundtrip_with_offset() {
        let instant = SystemTime::UNIX_EPOCH + Duration::from_secs(1735660800);
        assert_eq!(
            SystemTime::from(Date::new_with_offset(
                instant,
                Offset::from_minutes(480).unwrap(),
            )),
            instant
        );
    }

    #[test]
    fn date_truncates_subseconds() {
        let instant = SystemTime::UNIX_EPOCH + Duration::from_millis(1_500);
        assert_eq!(
            SystemTime::from(Date::new(instant)),
            SystemTime::UNIX_EPOCH + Duration::from_secs(1)
        );
    }

    #[test]
    fn offset_from_minutes_range() {
        assert_eq!(Offset::from_minutes(1439).unwrap().minutes(), 1439);
        assert_eq!(Offset::from_minutes(-1439).unwrap().minutes(), -1439);
        assert!(Offset::from_minutes(1440).is_err());
        assert!(Offset::from_minutes(-1440).is_err());
    }

    #[test]
    fn parse_non_ascii_date_does_not_panic() {
        let mut headers = Headers::new();
        headers.insert_raw(HeaderValue::new(
            HeaderName::new_from_ascii_str("Date"),
            "ééééé".to_owned(),
        ));
        assert_eq!(headers.get::<Date>(), None);
    }
}
