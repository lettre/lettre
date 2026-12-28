use std::{
    fmt::{Display, Formatter, Result as FmtResult, Write},
    mem,
    slice::Iter,
    str::FromStr,
};

use email_encoding::headers::writer::EmailWriter;

use super::parsers;
use crate::address::{Address, AddressError};

/// Represents an email address with an optional name for the sender/recipient.
///
/// This type contains email address and the sender/recipient name (_Some Name \<user@domain.tld\>_ or _withoutname@domain.tld_).
///
/// **NOTE**: Enable feature "serde" to be able to serialize/deserialize it using [serde](https://serde.rs/).
///
/// # Examples
///
/// You can create a `Mailbox` from an optional name and an [`Address`]:
///
/// ```
/// # use lettre::{Address, message::Mailbox};
/// # use std::error::Error;
/// # fn main() -> Result<(), Box<dyn Error>> {
/// let address = Address::new("example", "email.com")?;
/// let mailbox = Mailbox::new(None, address);
/// # Ok(())
/// # }
/// ```
///
/// You can also create one from a string literal:
///
/// ```
/// # use lettre::message::Mailbox;
/// # use std::error::Error;
/// # fn main() -> Result<(), Box<dyn Error>> {
/// let mailbox: Mailbox = "John Smith <example@email.com>".parse()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialOrd, Ord, PartialEq, Eq, Hash)]
pub struct Mailbox {
    /// The name associated with the address.
    pub name: Option<String>,

    /// The email address itself.
    pub email: Address,
}

impl Mailbox {
    /// Creates a new `Mailbox` using an email address and the name of the recipient if there is one.
    ///
    /// # Examples
    ///
    /// ```
    /// use lettre::{Address, message::Mailbox};
    ///
    /// # use std::error::Error;
    /// # fn main() -> Result<(), Box<dyn Error>> {
    /// let address = Address::new("example", "email.com")?;
    /// let mailbox = Mailbox::new(None, address);
    /// # Ok(())
    /// # }
    /// ```
    pub fn new(name: Option<String>, email: Address) -> Self {
        Mailbox { name, email }
    }

    pub(crate) fn encode(&self, w: &mut EmailWriter<'_>) -> FmtResult {
        if let Some(name) = &self.name {
            email_encoding::headers::quoted_string::encode(name, w)?;
            w.space();
            w.write_char('<')?;
        }

        w.write_str(self.email.as_ref())?;

        if self.name.is_some() {
            w.write_char('>')?;
        }

        Ok(())
    }
}

impl Display for Mailbox {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        if let Some(name) = &self.name {
            let name = name.trim();
            if !name.is_empty() {
                write_word(f, name)?;
                f.write_str(" <")?;
                self.email.fmt(f)?;
                return f.write_char('>');
            }
        }
        self.email.fmt(f)
    }
}

impl<S: Into<String>, T: Into<String>> TryFrom<(S, T)> for Mailbox {
    type Error = AddressError;

    fn try_from(header: (S, T)) -> Result<Self, Self::Error> {
        let (name, address) = header;
        Ok(Mailbox::new(Some(name.into()), address.into().parse()?))
    }
}

impl FromStr for Mailbox {
    type Err = AddressError;

    fn from_str(src: &str) -> Result<Mailbox, Self::Err> {
        let (_rest, (name, (user, domain))) = parsers::mailbox(src).map_err(|_errs| {
            // TODO: improve error management
            AddressError::InvalidInput
        })?;

        let mailbox = Mailbox::new(name, Address::new(user, domain)?);

        Ok(mailbox)
    }
}

impl From<Address> for Mailbox {
    fn from(value: Address) -> Self {
        Self::new(None, value)
    }
}

/// Represents a sequence of [`Mailbox`] instances.
///
/// This type contains a sequence of mailboxes (_Some Name \<user@domain.tld\>, Another Name \<other@domain.tld\>, withoutname@domain.tld, ..._).
///
/// **NOTE**: Enable feature "serde" to be able to serialize/deserialize it using [serde](https://serde.rs/).
#[derive(Debug, Clone, PartialOrd, Ord, PartialEq, Eq, Hash)]
pub struct Mailboxes(Vec<Mailbox>);

impl Mailboxes {
    /// Creates a new list of [`Mailbox`] instances.
    ///
    /// # Examples
    ///
    /// ```
    /// use lettre::message::Mailboxes;
    /// let mailboxes = Mailboxes::new();
    /// ```
    pub fn new() -> Self {
        Mailboxes(Vec::new())
    }

    /// Adds a new [`Mailbox`] to the list, in a builder style pattern.
    ///
    /// # Examples
    ///
    /// ```
    /// use lettre::{
    ///     Address,
    ///     message::{Mailbox, Mailboxes},
    /// };
    ///
    /// # use std::error::Error;
    /// # fn main() -> Result<(), Box<dyn Error>> {
    /// let address = Address::new("example", "email.com")?;
    /// let mut mailboxes = Mailboxes::new().with(Mailbox::new(None, address));
    /// # Ok(())
    /// # }
    /// ```
    pub fn with(mut self, mbox: Mailbox) -> Self {
        self.0.push(mbox);
        self
    }

    /// Adds a new [`Mailbox`] to the list, in a `Vec::push` style pattern.
    ///
    /// # Examples
    ///
    /// ```
    /// use lettre::{
    ///     Address,
    ///     message::{Mailbox, Mailboxes},
    /// };
    ///
    /// # use std::error::Error;
    /// # fn main() -> Result<(), Box<dyn Error>> {
    /// let address = Address::new("example", "email.com")?;
    /// let mut mailboxes = Mailboxes::new();
    /// mailboxes.push(Mailbox::new(None, address));
    /// # Ok(())
    /// # }
    /// ```
    pub fn push(&mut self, mbox: Mailbox) {
        self.0.push(mbox);
    }

    /// Extracts the first [`Mailbox`] if it exists.
    ///
    /// # Examples
    ///
    /// ```
    /// use lettre::{
    ///     Address,
    ///     message::{Mailbox, Mailboxes},
    /// };
    ///
    /// # use std::error::Error;
    /// # fn main() -> Result<(), Box<dyn Error>> {
    /// let empty = Mailboxes::new();
    /// assert!(empty.into_single().is_none());
    ///
    /// let mut mailboxes = Mailboxes::new();
    /// let address = Address::new("example", "email.com")?;
    ///
    /// mailboxes.push(Mailbox::new(None, address));
    /// assert!(mailboxes.into_single().is_some());
    /// # Ok(())
    /// # }
    /// ```
    pub fn into_single(self) -> Option<Mailbox> {
        self.into()
    }

    /// Creates an iterator over the [`Mailbox`] instances that are currently stored.
    ///
    /// # Examples
    ///
    /// ```
    /// use lettre::{
    ///     Address,
    ///     message::{Mailbox, Mailboxes},
    /// };
    ///
    /// # use std::error::Error;
    /// # fn main() -> Result<(), Box<dyn Error>> {
    /// let mut mailboxes = Mailboxes::new();
    ///
    /// let address = Address::new("example", "email.com")?;
    /// mailboxes.push(Mailbox::new(None, address));
    ///
    /// let address = Address::new("example", "email.com")?;
    /// mailboxes.push(Mailbox::new(None, address));
    ///
    /// let mut iter = mailboxes.iter();
    ///
    /// assert!(iter.next().is_some());
    /// assert!(iter.next().is_some());
    ///
    /// assert!(iter.next().is_none());
    /// # Ok(())
    /// # }
    /// ```
    pub fn iter(&self) -> Iter<'_, Mailbox> {
        self.0.iter()
    }

    pub(crate) fn encode(&self, w: &mut EmailWriter<'_>) -> FmtResult {
        let mut first = true;
        for mailbox in self.iter() {
            if !mem::take(&mut first) {
                w.write_char(',')?;
                w.space();
            }

            mailbox.encode(w)?;
        }

        Ok(())
    }
}

impl Default for Mailboxes {
    fn default() -> Self {
        Self::new()
    }
}

impl From<Mailbox> for Mailboxes {
    fn from(mailbox: Mailbox) -> Self {
        Mailboxes(vec![mailbox])
    }
}

impl From<Mailboxes> for Option<Mailbox> {
    fn from(mailboxes: Mailboxes) -> Option<Mailbox> {
        mailboxes.into_iter().next()
    }
}

impl From<Vec<Mailbox>> for Mailboxes {
    fn from(vec: Vec<Mailbox>) -> Self {
        Mailboxes(vec)
    }
}

impl From<Mailboxes> for Vec<Mailbox> {
    fn from(mailboxes: Mailboxes) -> Vec<Mailbox> {
        mailboxes.0
    }
}

impl FromIterator<Mailbox> for Mailboxes {
    fn from_iter<T: IntoIterator<Item = Mailbox>>(iter: T) -> Self {
        Self(Vec::from_iter(iter))
    }
}

impl Extend<Mailbox> for Mailboxes {
    fn extend<T: IntoIterator<Item = Mailbox>>(&mut self, iter: T) {
        self.0.extend(iter);
    }
}

impl IntoIterator for Mailboxes {
    type Item = Mailbox;
    type IntoIter = ::std::vec::IntoIter<Mailbox>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl Display for Mailboxes {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        let mut iter = self.iter();

        if let Some(mbox) = iter.next() {
            mbox.fmt(f)?;

            for mbox in iter {
                f.write_str(", ")?;
                mbox.fmt(f)?;
            }
        }

        Ok(())
    }
}

impl FromStr for Mailboxes {
    type Err = AddressError;

    fn from_str(src: &str) -> Result<Self, Self::Err> {
        let mut mailboxes = Vec::new();

        let (_rest, parsed_mailboxes) = parsers::mailbox_list(src).map_err(|_errs| {
            // TODO: improve error management
            AddressError::InvalidInput
        })?;

        for (name, (user, domain)) in parsed_mailboxes {
            mailboxes.push(Mailbox::new(name, Address::new(user, domain)?));
        }

        Ok(Mailboxes(mailboxes))
    }
}

// https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.6
fn write_word(f: &mut Formatter<'_>, s: &str) -> FmtResult {
    if s.as_bytes().iter().copied().all(is_valid_atom_char) {
        f.write_str(s)
    } else {
        // Quoted string: https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.5
        f.write_char('"')?;
        for c in s.chars() {
            write_quoted_string_char(f, c)?;
        }
        f.write_char('"')?;

        Ok(())
    }
}

// https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.4
fn is_valid_atom_char(c: u8) -> bool {
    matches!(c,
		// Not really allowed but can be inserted between atoms.
		b'\t' |
		b' ' |

		b'!' |
		b'#' |
		b'$' |
		b'%' |
		b'&' |
		b'\'' |
		b'*' |
		b'+' |
		b'-' |
		b'/' |
		b'0'..=b'9' |
		b'=' |
		b'?' |
		b'A'..=b'Z' |
		b'^' |
		b'_' |
		b'`' |
		b'a'..=b'z' |
		b'{' |
		b'|' |
		b'}' |
		b'~' |

		// Not technically allowed but will be escaped into allowed characters.
		128..=255)
}

// https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.5
fn write_quoted_string_char(f: &mut Formatter<'_>, c: char) -> FmtResult {
    match c {
        // CR and LF can not appear in a quoted-string. Render them as a space
        // rather than returning an error, because `Display` is consumed through
        // the infallible `Header::display()` path where an error would turn
        // into a panic. The output is also the raw value of the address
        // headers, which is parsed again (e.g. to build the envelope), so it
        // must stay valid; only the display name is affected. The wire value
        // is RFC 2047 encoded separately (see `Mailbox::encode`).
        '\n' | '\r' => f.write_char(' '),

        // Note, not qcontent but can be put before or after any qcontent.
        '\t' | ' ' => f.write_char(c),

        c if match c as u32 {
            // NO-WS-CTL: https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.1
            1..=8 | 11 | 12 | 14..=31 | 127 |

            // The rest of the US-ASCII except \ and "
            33 |
            35..=91 |
            93..=126 |

            // Non-ascii characters will be escaped separately later.
            128.. => true,
            _ => false,
        } =>
        {
            f.write_char(c)
        }

        _ => {
            // quoted-pair https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.2
            f.write_char('\\')?;
            f.write_char(c)
        }
    }
}

#[cfg(test)]
mod test {
    use pretty_assertions::assert_eq;

    use super::{Address, Mailbox, Mailboxes};

    #[test]
    fn mailbox_format_address_only() {
        assert_eq!(
            format!(
                "{}",
                Mailbox::new(None, "kayo@example.com".parse().unwrap())
            ),
            "kayo@example.com"
        );
    }

    #[test]
    fn mailbox_format_address_with_name() {
        assert_eq!(
            format!(
                "{}",
                Mailbox::new(Some("K.".into()), "kayo@example.com".parse().unwrap())
            ),
            "\"K.\" <kayo@example.com>"
        );
    }

    #[test]
    fn mailbox_format_name_with_crlf_does_not_panic() {
        // A display name containing CR/LF must not panic when formatted (the
        // `Display` impl is reached through the infallible `Header::display()`).
        // CR/LF are rendered as spaces; the value is not allowed to contain a
        // raw newline.
        let formatted = format!(
            "{}",
            Mailbox::new(
                Some("Foo\r\nBar".into()),
                "kayo@example.com".parse().unwrap()
            )
        );
        assert_eq!(formatted, "\"Foo  Bar\" <kayo@example.com>");
        assert!(!formatted.contains('\r'));
        assert!(!formatted.contains('\n'));
    }

    #[test]
    fn mailbox_format_address_with_comma() {
        assert_eq!(
            format!(
                "{}",
                Mailbox::new(
                    Some("Last, First".into()),
                    "kayo@example.com".parse().unwrap()
                )
            ),
            r#""Last, First" <kayo@example.com>"#
        );
    }

    #[test]
    fn mailbox_format_address_with_comma_and_non_ascii() {
        assert_eq!(
            format!(
                "{}",
                Mailbox::new(
                    Some("Laşt, First".into()),
                    "kayo@example.com".parse().unwrap()
                )
            ),
            r#""Laşt, First" <kayo@example.com>"#
        );
    }

    #[test]
    fn mailbox_format_address_with_comma_and_quoted_non_ascii() {
        assert_eq!(
            format!(
                "{}",
                Mailbox::new(
                    Some(r#"Laşt, "First""#.into()),
                    "kayo@example.com".parse().unwrap()
                )
            ),
            r#""Laşt, \"First\"" <kayo@example.com>"#
        );
    }

    #[test]
    fn mailbox_format_address_with_color() {
        assert_eq!(
            format!(
                "{}",
                Mailbox::new(
                    Some("Chris's Wiki :: blog".into()),
                    "kayo@example.com".parse().unwrap()
                )
            ),
            r#""Chris's Wiki :: blog" <kayo@example.com>"#
        );
    }

    #[test]
    fn format_address_with_empty_name() {
        assert_eq!(
            format!(
                "{}",
                Mailbox::new(Some("".to_owned()), "kayo@example.com".parse().unwrap())
            ),
            "kayo@example.com"
        );
    }

    #[test]
    fn format_address_with_name_trim() {
        assert_eq!(
            format!(
                "{}",
                Mailbox::new(Some(" K. ".into()), "kayo@example.com".parse().unwrap())
            ),
            "\"K.\" <kayo@example.com>"
        );
    }

    #[test]
    fn parse_address_only() {
        assert_eq!(
            "kayo@example.com".parse(),
            Ok(Mailbox::new(None, "kayo@example.com".parse().unwrap()))
        );
    }

    #[test]
    fn parse_address_only_trim() {
        assert_eq!(
            " kayo@example.com ".parse(),
            Ok(Mailbox::new(None, "kayo@example.com".parse().unwrap()))
        );
    }

    #[test]
    fn parse_address_with_name() {
        assert_eq!(
            "K. <kayo@example.com>".parse(),
            Ok(Mailbox::new(
                Some("K.".into()),
                "kayo@example.com".parse().unwrap()
            ))
        );
    }

    #[test]
    fn parse_address_with_name_trim() {
        assert_eq!(
            " K. <kayo@example.com> ".parse(),
            Ok(Mailbox::new(
                Some("K.".into()),
                "kayo@example.com".parse().unwrap()
            ))
        );
    }

    #[test]
    fn parse_address_with_empty_name() {
        assert_eq!(
            "<kayo@example.com>".parse(),
            Ok(Mailbox::new(None, "kayo@example.com".parse().unwrap()))
        );
    }

    #[test]
    fn parse_address_with_empty_name_trim() {
        assert_eq!(
            " <kayo@example.com> ".parse(),
            Ok(Mailbox::new(None, "kayo@example.com".parse().unwrap()))
        );
    }

    #[test]
    fn parse_address_from_tuple() {
        assert_eq!(
            ("K.".to_owned(), "kayo@example.com".to_owned()).try_into(),
            Ok(Mailbox::new(
                Some("K.".into()),
                "kayo@example.com".parse().unwrap()
            ))
        );
    }

    #[test]
    fn parse_quoted_display_name_preserves_spaces() {
        assert_eq!(
            "\"Last, First\" <kayo@example.com>".parse(),
            Ok(Mailbox::new(
                Some("Last, First".into()),
                "kayo@example.com".parse().unwrap()
            ))
        );
    }

    #[test]
    fn parse_with_comments() {
        let kayo = |name: Option<&str>| {
            Mailbox::new(name.map(Into::into), "kayo@example.com".parse().unwrap())
        };

        for (src, expected) in [
            ("kayo@example.com (Kayo)", kayo(None)),
            ("(Kayo) kayo@example.com", kayo(None)),
            ("kayo@example.com (nested (comment) \\) here)", kayo(None)),
            ("K. (comment) <kayo@example.com>", kayo(Some("K."))),
            ("K. <kayo@example.com> (comment)", kayo(Some("K."))),
            ("(comment) K. <kayo@example.com>", kayo(Some("K."))),
            (
                "Kayo (middle) Doe <kayo@example.com>",
                kayo(Some("Kayo Doe")),
            ),
            ("Kayo(middle)Doe <kayo@example.com>", kayo(Some("Kayo Doe"))),
            (
                "(c) \"Doe, Kayo\" (c) <kayo@example.com>",
                kayo(Some("Doe, Kayo")),
            ),
            ("(ünïcode) Kayo <kayo@example.com>", kayo(Some("Kayo"))),
        ] {
            assert_eq!(src.parse(), Ok(expected), "{src}");
        }

        assert_eq!(
            "kayo@example.com (Kayo), K. (c) <kayo@example.com> (c)".parse(),
            Ok(Mailboxes::from(vec![kayo(None), kayo(Some("K."))]))
        );
    }

    #[test]
    fn parse_with_invalid_comments() {
        for src in [
            "kayo@example.com (unterminated",
            "kayo@example.com (unbalanced))",
            "kayo@example.com (escaped end\\)",
            "K. <kayo@example.com> (",
        ] {
            assert!(src.parse::<Mailbox>().is_err(), "{src}");
        }

        let nested = format!("{}{}", "(".repeat(100_000), ")".repeat(100_000));
        assert_eq!(
            format!("kayo@example.com {nested}").parse(),
            Ok(Mailbox::new(None, "kayo@example.com".parse().unwrap()))
        );
        assert!(
            format!("kayo@example.com {}", "(".repeat(100_000))
                .parse::<Mailbox>()
                .is_err()
        );
    }

    // A quoted local part must be kept as written, or the mailbox would
    // designate a different recipient than the same string parsed as an
    // `Address` (GHSA-62w5-58xq-p27j)
    #[test]
    fn parse_quoted_local_part_matches_address() {
        for addr in [
            r#""d "@d"#,
            r#""\"x\""@y"#,
            r#""\".\""@A"#,
            r#""a b"@example.com"#,
            r#""john..doe"@example.com"#,
            r#""abc"@example.com"#,
        ] {
            let address: Address = addr.parse().unwrap();
            for src in [
                addr.to_owned(),
                format!("<{addr}>"),
                format!("K. <{addr}>"),
                format!("\"Q, R\" <  {addr}>"),
            ] {
                let mailbox: Mailbox = src.parse().unwrap();
                assert_eq!(mailbox.email, address, "{src}");
                assert_eq!(mailbox.to_string().parse(), Ok(mailbox), "{src}");

                let mailboxes: Mailboxes = format!("{src}, x@example.com").parse().unwrap();
                assert_eq!(mailboxes.iter().next().unwrap().email, address, "{src}");
            }
        }
    }

    // A mailbox is formatted and parsed again by the address headers, so
    // every domain that `Address` accepts must be parsed here too
    #[test]
    fn parse_address_literal_matches_address() {
        for addr in [
            "user@[192.0.2.1]",
            "user@[IPv6:2001:db8::1]",
            "user@[2001:db8::1]",
            "user@2001:db8::1",
            "user@::ffff:192.0.2.1",
            "user@192.0.2.1",
            r#""a b"@[192.0.2.1]"#,
        ] {
            let address: Address = addr.parse().unwrap();
            for src in [
                addr.to_owned(),
                format!("<{addr}>"),
                format!("K. <{addr}>"),
                format!("\"Q, R\" <  {addr}>"),
            ] {
                let mailbox: Mailbox = src.parse().unwrap();
                assert_eq!(mailbox.email, address, "{src}");
                assert_eq!(mailbox.to_string().parse(), Ok(mailbox), "{src}");

                let mailboxes: Mailboxes = format!("{src}, x@example.com, {src}").parse().unwrap();
                let addresses: Vec<&Address> = mailboxes.iter().map(|m| &m.email).collect();
                let other: Address = "x@example.com".parse().unwrap();
                assert_eq!(addresses, [&address, &other, &address], "{src}");
            }
        }

        // Not an IPv6 address, and no domain either
        for src in [
            "user@2001:db8",
            "user@[192.0.2.1",
            "user@[a b]",
            "user@[a]b",
            "user@[x,y>z]",
            "user@[,x@example.com,]",
        ] {
            assert!(src.parse::<Address>().is_err(), "{src}");
            assert!(src.parse::<Mailbox>().is_err(), "{src}");
        }
    }
}
