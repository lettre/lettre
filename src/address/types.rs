//! Representation of an email address

use std::{
    error::Error,
    ffi::OsStr,
    fmt::{Display, Formatter, Result as FmtResult},
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    str::FromStr,
};

use email_address::EmailAddress;
use idna::domain_to_ascii;

/// The longest domain that `email_address` accepts, in bytes.
const DOMAIN_MAX_LENGTH: usize = 254;

/// Represents an email address with a user and a domain name.
///
/// This type holds a valid email address (_user@domain.tld_) as it was
/// given: it is not brought to a canonical form, so that `a@EXAMPLE.com`
/// and `a@example.com` are two different addresses.
///
/// **NOTE**: Enable feature "serde" to be able to serialize/deserialize it using [serde](https://serde.rs/).
///
/// # Examples
///
/// You can create an `Address` from a user and a domain:
///
/// ```
/// use lettre::Address;
///
/// # use std::error::Error;
/// # fn main() -> Result<(), Box<dyn Error>> {
/// let address = Address::new("user", "email.com")?;
/// assert_eq!(address.user(), "user");
/// assert_eq!(address.domain(), "email.com");
/// # Ok(())
/// # }
/// ```
///
/// You can also create an `Address` from a string literal by parsing it:
///
/// ```
/// use lettre::Address;
///
/// # use std::error::Error;
/// # fn main() -> Result<(), Box<dyn Error>> {
/// let address = "user@email.com".parse::<Address>()?;
/// assert_eq!(address.user(), "user");
/// assert_eq!(address.domain(), "email.com");
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialOrd, Ord, PartialEq, Eq, Hash)]
pub struct Address {
    /// Complete address
    serialized: String,
    /// Index into `serialized` before the '@'
    at_start: usize,
}

impl Address {
    /// Creates a new email address from a user and domain.
    ///
    /// # Examples
    ///
    /// ```
    /// use lettre::Address;
    ///
    /// # use std::error::Error;
    /// # fn main() -> Result<(), Box<dyn Error>> {
    /// let address = Address::new("user", "email.com")?;
    /// let expected = "user@email.com".parse::<Address>()?;
    /// assert_eq!(expected, address);
    /// # Ok(())
    /// # }
    /// ```
    pub fn new<U: AsRef<str>, D: AsRef<str>>(user: U, domain: D) -> Result<Self, AddressError> {
        (user, domain).try_into()
    }

    /// Creates a new email address from a user and domain, without validation.
    ///
    /// # Danger
    ///
    /// Use this method only if you are completely sure your input is _known_ and valid, but rejected by the parser.
    /// Do not use this method if the contents of either `user` or `domain` are unknown and/or obtained from user input.
    ///
    /// Prefer using [`Address::new()`] instead if possible.
    ///
    /// The message builder reads the addresses of a message back from its
    /// headers. A header with an address that [`Address::new()`] would
    /// reject can't be read back: its recipients are left out of the
    /// envelope made for the message, which is only an error when none is
    /// left.
    ///
    /// # Examples
    ///
    /// ```
    /// use lettre::Address;
    ///
    /// # use std::error::Error;
    /// # fn main() -> Result<(), Box<dyn Error>> {
    /// let address = Address::new_dangerous(
    ///     "a_very_long_email_address_that_would_normally_be_rejected_but_it_is_valid_trust_me",
    ///     "email.com",
    /// );
    /// assert_eq!(
    ///     address.user(),
    ///     "a_very_long_email_address_that_would_normally_be_rejected_but_it_is_valid_trust_me"
    /// );
    /// assert_eq!(address.domain(), "email.com");
    /// # Ok(())
    /// # }
    /// ```
    pub fn new_dangerous<U: AsRef<str>, D: AsRef<str>>(user: U, domain: D) -> Self {
        // same body as TryFrom impl without checks
        let user = user.as_ref();
        let domain = domain.as_ref();
        let serialized = format!("{user}@{domain}");
        Address {
            serialized,
            at_start: user.len(),
        }
    }

    /// Gets the user portion of the `Address`.
    ///
    /// # Examples
    ///
    /// ```
    /// use lettre::Address;
    ///
    /// # use std::error::Error;
    /// # fn main() -> Result<(), Box<dyn Error>> {
    /// let address = Address::new("user", "email.com")?;
    /// assert_eq!(address.user(), "user");
    /// # Ok(())
    /// # }
    /// ```
    pub fn user(&self) -> &str {
        &self.serialized[..self.at_start]
    }

    /// Gets the domain portion of the `Address`.
    ///
    /// # Examples
    ///
    /// ```
    /// use lettre::Address;
    ///
    /// # use std::error::Error;
    /// # fn main() -> Result<(), Box<dyn Error>> {
    /// let address = Address::new("user", "email.com")?;
    /// assert_eq!(address.domain(), "email.com");
    /// # Ok(())
    /// # }
    /// ```
    pub fn domain(&self) -> &str {
        &self.serialized[self.at_start + 1..]
    }

    pub(super) fn check_user(user: &str) -> Result<(), AddressError> {
        if EmailAddress::is_valid_local_part(user) && !user.contains(is_non_ascii_space_or_control)
        {
            Ok(())
        } else {
            Err(AddressError::InvalidUser)
        }
    }

    pub(super) fn check_domain(domain: &str) -> Result<(), AddressError> {
        // The address keeps the domain as it was given, while the mapping
        // makes some characters go away: check the length before it
        if domain.len() > DOMAIN_MAX_LENGTH {
            return Err(AddressError::InvalidDomain);
        }

        if domain.contains(is_non_ascii_space_or_control) {
            return Err(AddressError::InvalidDomain);
        }

        Address::check_domain_ascii(domain).or_else(|_| {
            // The address keeps the domain as it was given, which the
            // mailbox parser has to read back. The mapping can make an
            // ASCII character that isn't part of a domain go away: `<`
            // followed by U+0338 is normalized to U+226E
            if domain.contains(|c: char| c.is_ascii() && c != '.' && !is_ascii_atext(c)) {
                return Err(AddressError::InvalidDomain);
            }

            domain_to_ascii(domain)
                .map_err(|_| AddressError::InvalidDomain)
                .and_then(|domain| {
                    // Only a host name can be internationalized: the mapping
                    // must not turn the domain into an IP address or an
                    // address literal
                    if EmailAddress::is_valid_domain(&domain)
                        && !domain.starts_with('[')
                        && domain.parse::<IpAddr>().is_err()
                    {
                        Ok(())
                    } else {
                        Err(AddressError::InvalidDomain)
                    }
                })
        })
    }

    fn check_domain_ascii(domain: &str) -> Result<(), AddressError> {
        // `email_address` takes characters outside of ASCII as they are:
        // only their mapping tells whether they make a host name
        if !domain.is_ascii() {
            return Err(AddressError::InvalidDomain);
        }

        // Address literal: an IP address between brackets
        if let Some(literal) = domain
            .strip_prefix('[')
            .and_then(|literal| literal.strip_suffix(']'))
        {
            // The tag of an IPv6 address is optional
            let ipv6 = match literal.split_at_checked("IPv6:".len()) {
                Some((tag, ipv6)) if tag.eq_ignore_ascii_case("IPv6:") => ipv6,
                _ => literal,
            };

            return if literal.parse::<Ipv4Addr>().is_ok() || ipv6.parse::<Ipv6Addr>().is_ok() {
                Ok(())
            } else {
                Err(AddressError::InvalidDomain)
            };
        }

        // Domain
        if EmailAddress::is_valid_domain(domain) {
            return Ok(());
        }

        // IP
        if domain.parse::<IpAddr>().is_ok() {
            return Ok(());
        }

        Err(AddressError::InvalidDomain)
    }

    #[cfg(feature = "smtp-transport")]
    /// Check if the address contains non-ascii chars
    pub(super) fn is_ascii(&self) -> bool {
        self.serialized.is_ascii()
    }
}

impl Display for Address {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(&self.serialized)
    }
}

impl FromStr for Address {
    type Err = AddressError;

    fn from_str(val: &str) -> Result<Self, AddressError> {
        let at_start = check_address(val)?;
        Ok(Address {
            serialized: val.into(),
            at_start,
        })
    }
}

impl<U, D> TryFrom<(U, D)> for Address
where
    U: AsRef<str>,
    D: AsRef<str>,
{
    type Error = AddressError;

    fn try_from((user, domain): (U, D)) -> Result<Self, Self::Error> {
        let user = user.as_ref();
        Address::check_user(user)?;

        let domain = domain.as_ref();
        Address::check_domain(domain)?;

        let serialized = format!("{user}@{domain}");
        Ok(Address {
            serialized,
            at_start: user.len(),
        })
    }
}

impl TryFrom<String> for Address {
    type Error = AddressError;

    fn try_from(serialized: String) -> Result<Self, AddressError> {
        let at_start = check_address(&serialized)?;
        Ok(Address {
            serialized,
            at_start,
        })
    }
}

impl AsRef<str> for Address {
    fn as_ref(&self) -> &str {
        &self.serialized
    }
}

impl AsRef<OsStr> for Address {
    fn as_ref(&self) -> &OsStr {
        self.serialized.as_ref()
    }
}

/// White space and control characters outside of ASCII.
///
/// The mailbox parser takes the white space around an address as not being
/// part of it, so an address starting with it would be read back as another
/// one. `email_address` takes every character outside of ASCII.
fn is_non_ascii_space_or_control(c: char) -> bool {
    !c.is_ascii() && (c.is_whitespace() || c.is_control())
}

/// The ASCII characters that an atom is made of.
///
/// With the dot, they are the only ones of ASCII that the mailbox parser
/// reads as part of a domain, unless it is an address literal.
fn is_ascii_atext(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!#$%&'*+-/=?^_`{|}~".contains(c)
}

fn check_address(val: &str) -> Result<usize, AddressError> {
    let mut parts = val.rsplitn(2, '@');
    let domain = parts.next().ok_or(AddressError::MissingParts)?;
    let user = parts.next().ok_or(AddressError::MissingParts)?;

    Address::check_user(user)?;
    Address::check_domain(domain)?;
    Ok(user.len())
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[non_exhaustive]
/// Errors in email addresses parsing
pub enum AddressError {
    /// Missing domain or user
    MissingParts,
    /// Unbalanced angle bracket
    Unbalanced,
    /// Invalid email user
    InvalidUser,
    /// Invalid email domain
    InvalidDomain,
    /// Invalid input found
    InvalidInput,
}

impl Error for AddressError {}

impl Display for AddressError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            AddressError::MissingParts => f.write_str("Missing domain or user"),
            AddressError::Unbalanced => f.write_str("Unbalanced angle bracket"),
            AddressError::InvalidUser => f.write_str("Invalid email user"),
            AddressError::InvalidDomain => f.write_str("Invalid email domain"),
            AddressError::InvalidInput => f.write_str("Invalid input"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_address() {
        let addr_str = "something@example.com";
        let addr = Address::from_str(addr_str).unwrap();
        let addr2 = Address::new("something", "example.com").unwrap();
        assert_eq!(addr, addr2);
        assert_eq!(addr.user(), "something");
        assert_eq!(addr.domain(), "example.com");
        assert_eq!(addr2.user(), "something");
        assert_eq!(addr2.domain(), "example.com");
    }

    #[test]
    fn ascii_address_ipv4() {
        let addr_str = "something@1.1.1.1";
        let addr = Address::from_str(addr_str).unwrap();
        let addr2 = Address::new("something", "1.1.1.1").unwrap();
        assert_eq!(addr, addr2);
        assert_eq!(addr.user(), "something");
        assert_eq!(addr.domain(), "1.1.1.1");
        assert_eq!(addr2.user(), "something");
        assert_eq!(addr2.domain(), "1.1.1.1");
    }

    #[test]
    fn ascii_address_ipv6() {
        let addr_str = "something@[2606:4700:4700::1111]";
        let addr = Address::from_str(addr_str).unwrap();
        let addr2 = Address::new("something", "[2606:4700:4700::1111]").unwrap();
        assert_eq!(addr, addr2);
        assert_eq!(addr.user(), "something");
        assert_eq!(addr.domain(), "[2606:4700:4700::1111]");
        assert_eq!(addr2.user(), "something");
        assert_eq!(addr2.domain(), "[2606:4700:4700::1111]");
    }

    #[test]
    fn address_literal_from_mapping() {
        // Full width brackets are mapped to `[` and `]` when the domain is
        // checked as an internationalized one, but they don't make an
        // address literal
        assert!(Address::from_str("something@\u{ff3b}192.0.2.1\u{ff3d}").is_err());
        assert!(Address::new("something", "\u{ff3b}::1\u{ff3d}").is_err());
        assert!(Address::new("something", "[192.0.2.1\u{ff3d}").is_err());
        // The same goes for a full width colon, which doesn't make an IPv6
        // address
        assert!(Address::new("something", "2001:db8\u{ff1a}:1").is_err());

        // Internationalized host names and address literals are still valid
        assert!(Address::from_str("something@\u{4f8b}\u{3048}.jp").is_ok());
        assert!(Address::from_str("something@\u{ff45}xample\u{ff0e}com").is_ok());
        assert!(Address::from_str("something@[192.0.2.1]").is_ok());
    }

    #[test]
    fn ascii_character_hidden_by_mapping() {
        // `<` and `>` are joined with a following U+0338 when the domain is
        // checked as an internationalized one, which leaves a host name,
        // but the address would keep them: it could not be parsed back
        // from an address header
        assert!(Address::new("something", "a<\u{338}b.com").is_err());
        assert!(Address::from_str("something@a>\u{338}b.com").is_err());
        assert!(Address::new("something", "<\u{ad}\u{338}.com").is_err());

        // The ASCII characters of a host name are fine
        assert!(Address::new("something", "b\u{fc}cher-2.example").is_ok());
    }

    #[test]
    fn domain_only_valid_before_mapping() {
        // `email_address` takes these as they are, while they are mapped to
        // `a0,b.com`, `a@b.com` and `1.2.3.4`
        assert!(Address::new("something", "a\u{1f101}b.com").is_err());
        assert!(Address::new("something", "a\u{ff20}b.com").is_err());
        assert!(Address::from_str("something@\u{ff11}.\u{ff12}.\u{ff13}.\u{ff14}").is_err());

        // Soft hyphens go away with the mapping, but not from the address
        let domain = format!("exa{}mple.com", "\u{ad}".repeat(300));
        assert!(Address::new("something", domain).is_err());
    }

    #[test]
    fn address_literal() {
        for domain in [
            "[192.0.2.1]",
            "[IPv6:2001:db8::1]",
            "[ipv6:::1]",
            "[2001:db8::1]",
            "[::ffff:192.0.2.1]",
        ] {
            assert!(Address::new("something", domain).is_ok(), "{domain}");
            let address = format!("something@{domain}");
            assert_eq!(Address::from_str(&address).unwrap().domain(), domain);
        }

        // Not an IP address between the brackets
        for domain in [
            "[]",
            "[example.com]",
            "[999.0.2.1]",
            "[IPv6:192.0.2.1]",
            "[IPv6:]",
            "[IPv6:example]",
            "[x@example.com]",
            "[,x@example.com,]",
            "[250.250.250.a:@]",
            "[192.0.2.1",
            "192.0.2.1]",
        ] {
            assert!(Address::new("something", domain).is_err(), "{domain}");
            // The same goes for a parsed address (#1161)
            let address = format!("something@{domain}");
            assert!(Address::from_str(&address).is_err(), "{address}");
        }
    }

    #[test]
    fn host_name_characters() {
        // Only letters, digits and hyphens make the labels of a host name
        for domain in ["exa_mple.com", "exa!mple.com", "a=b.com"] {
            assert!(Address::new("something", domain).is_err(), "{domain}");
            let address = format!("something@{domain}");
            assert!(Address::from_str(&address).is_err(), "{address}");
        }

        // `email_address` also takes the first and the last character
        // of a label to be alphanumeric
        for domain in ["-a.com", "a-.com"] {
            assert!(Address::new("something", domain).is_err(), "{domain}");
            let address = format!("something@{domain}");
            assert!(Address::from_str(&address).is_err(), "{address}");
        }

        assert!(Address::new("something", "exa-mple-2.com").is_ok());
        assert!(Address::new("something", "xn--bcher-kva.example").is_ok());
        assert!(Address::new("something", "localhost").is_ok());
    }

    #[test]
    fn non_ascii_white_space() {
        // NO-BREAK SPACE, NEXT LINE, LINE SEPARATOR and IDEOGRAPHIC SPACE
        for c in ['\u{a0}', '\u{85}', '\u{2028}', '\u{3000}'] {
            assert!(Address::from_str(&format!("{c}something@example.com")).is_err());
            assert!(Address::from_str(&format!("some{c}thing@example.com")).is_err());
            assert!(Address::from_str(&format!("\"some{c}thing\"@example.com")).is_err());
            assert!(Address::new("something", format!("exa{c}mple.com")).is_err());
            assert!(Address::new("something", format!("[192.0.2.1{c}]")).is_err());
            // `email_address` takes it like any other character outside of ASCII
            assert!(is_non_ascii_space_or_control(c));
        }

        // Other characters outside of ASCII, and the white space of ASCII
        // in a quoted local part, are fine
        assert!(Address::from_str("s\u{f6}mething@example.com").is_ok());
        assert!(Address::from_str("\"some thing\"@example.com").is_ok());
        assert!(!is_non_ascii_space_or_control('\u{f6}'));
        assert!(!is_non_ascii_space_or_control(' '));
    }

    #[test]
    fn check_parts() {
        assert!(Address::check_user("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").is_err());
        assert!(
            Address::check_domain("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.com").is_err()
        );
    }

    #[test]
    fn test_unchecked() {
        let user =
            "a_very_long_email_address_that_would_normally_be_rejected_but_it_is_valid_trust_me";
        let domain = "maybe_valid.com";
        let address = Address::new_dangerous(user, domain);
        assert_eq!(address.user(), user);
        assert_eq!(address.domain(), domain);
    }
}
