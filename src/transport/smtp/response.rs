//! SMTP response, containing a mandatory return code and an optional text
//! message

use std::{
    fmt::{Display, Formatter, Result},
    mem, result,
    str::FromStr,
};

use nom::{
    IResult, Parser,
    branch::alt,
    bytes::streaming::{tag, take_until},
    combinator::{map, peek},
    sequence::preceded,
};

use crate::transport::smtp::{Error, error};

/// The first digit indicates severity
#[derive(PartialEq, Eq, Copy, Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Severity {
    /// 2yz
    PositiveCompletion = 2,
    /// 3yz
    PositiveIntermediate = 3,
    /// 4yz
    TransientNegativeCompletion = 4,
    /// 5yz
    PermanentNegativeCompletion = 5,
}

impl Display for Severity {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{}", *self as u8)
    }
}

/// Second digit
#[derive(PartialEq, Eq, Copy, Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Category {
    /// x0z
    Syntax = 0,
    /// x1z
    Information = 1,
    /// x2z
    Connections = 2,
    /// x3z
    Unspecified3 = 3,
    /// x4z
    Unspecified4 = 4,
    /// x5z
    MailSystem = 5,
}

impl Display for Category {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{}", *self as u8)
    }
}

/// The detail digit of a response code (third digit)
#[derive(PartialEq, Eq, Copy, Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Detail {
    #[allow(missing_docs)]
    Zero = 0,
    #[allow(missing_docs)]
    One = 1,
    #[allow(missing_docs)]
    Two = 2,
    #[allow(missing_docs)]
    Three = 3,
    #[allow(missing_docs)]
    Four = 4,
    #[allow(missing_docs)]
    Five = 5,
    #[allow(missing_docs)]
    Six = 6,
    #[allow(missing_docs)]
    Seven = 7,
    #[allow(missing_docs)]
    Eight = 8,
    #[allow(missing_docs)]
    Nine = 9,
}

impl Display for Detail {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{}", *self as u8)
    }
}

/// Represents a 3 digit SMTP response code
#[derive(PartialEq, Eq, Copy, Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Code {
    /// First digit of the response code
    pub severity: Severity,
    /// Second digit of the response code
    pub category: Category,
    /// Third digit
    pub detail: Detail,
}

impl Display for Code {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{}{}{}", self.severity, self.category, self.detail)
    }
}

impl Code {
    /// Creates a new `Code` structure
    pub fn new(severity: Severity, category: Category, detail: Detail) -> Code {
        Code {
            severity,
            category,
            detail,
        }
    }

    /// Tells if the response is positive
    pub fn is_positive(self) -> bool {
        matches!(
            self.severity,
            Severity::PositiveCompletion | Severity::PositiveIntermediate
        )
    }
}

impl From<Code> for u16 {
    fn from(code: Code) -> Self {
        code.detail as u16 + 10 * code.category as u16 + 100 * code.severity as u16
    }
}

/// Contains an SMTP reply, with separated code and message
///
/// The text message is optional, only the code is mandatory
#[derive(PartialEq, Eq, Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Response {
    /// Response code
    code: Code,
    /// Server response string (optional)
    /// Handle multiline responses
    message: Vec<String>,
}

impl FromStr for Response {
    type Err = Error;

    fn from_str(s: &str) -> result::Result<Response, Error> {
        parse_response(s.as_bytes())
            .map(|(_, r)| r)
            .map_err(|e| error::response(e.map_input(lossy)))
    }
}

impl Response {
    /// Creates a new `Response`
    pub fn new(code: Code, message: Vec<String>) -> Response {
        Response { code, message }
    }

    /// Tells if the response is positive
    pub fn is_positive(&self) -> bool {
        self.code.is_positive()
    }

    /// Tests code equality
    pub fn has_code(&self, code: u16) -> bool {
        self.code.to_string() == code.to_string()
    }

    /// Returns only the first word of the message if possible
    pub fn first_word(&self) -> Option<&str> {
        self.message
            .first()
            .and_then(|line| line.split_whitespace().next())
    }

    /// Returns only the first line of the message if possible
    pub fn first_line(&self) -> Option<&str> {
        self.message.first().map(String::as_str)
    }

    /// Response code
    pub fn code(&self) -> Code {
        self.code
    }

    /// Server response string (array of lines)
    /// Invalid UTF-8 in server replies is displayed with replacement characters.
    pub fn message(&self) -> impl Iterator<Item = &str> {
        self.message.iter().map(String::as_str)
    }

    /// The message lines joined with spaces, keeping only the first
    /// occurrence of a repeated enhanced status code.
    pub(super) fn message_joined(&self) -> String {
        let Some((first, rest)) = self.message.split_first() else {
            return String::new();
        };

        let repeated = self.enhanced_status_code();
        let mut joined = String::from(first);
        for line in rest {
            joined.push(' ');
            joined.push_str(match repeated {
                Some(code) => line
                    .strip_prefix(code)
                    .filter(|rest| rest.starts_with(' '))
                    .map_or(line.as_str(), str::trim_start),
                None => line.as_str(),
            });
        }
        joined
    }

    /// The enhanced status code the reply starts with, if it has one.
    ///
    /// RFC 2034 section 4: the code must agree with the reply code.
    fn enhanced_status_code(&self) -> Option<&str> {
        let expected_class = match self.code.severity {
            Severity::PositiveCompletion => "2",
            Severity::TransientNegativeCompletion => "4",
            Severity::PermanentNegativeCompletion => "5",
            // RFC 2034 defines classes 2, 4 and 5 only.
            Severity::PositiveIntermediate => return None,
        };

        let word = self.first_word()?;
        let (class, rest) = word.split_once('.')?;
        let (subject, detail) = rest.split_once('.')?;

        (class == expected_class
            && [subject, detail].into_iter().all(|part| {
                (1..=3).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit())
            }))
        .then_some(word)
    }
}

// Parsers (originally from tokio-smtp)

/// Decodes reply text, replacing what isn't UTF-8. A badly encoded text must
/// not keep the client from reading the reply code.
fn lossy(text: &[u8]) -> String {
    String::from_utf8_lossy(text).into_owned()
}

fn parse_code(i: &[u8]) -> IResult<&[u8], Code> {
    let (i, severity) = parse_severity(i)?;
    let (i, category) = parse_category(i)?;
    let (i, detail) = parse_detail(i)?;
    Ok((
        i,
        Code {
            severity,
            category,
            detail,
        },
    ))
}

fn parse_severity(i: &[u8]) -> IResult<&[u8], Severity> {
    alt((
        map(tag("2"), |_| Severity::PositiveCompletion),
        map(tag("3"), |_| Severity::PositiveIntermediate),
        map(tag("4"), |_| Severity::TransientNegativeCompletion),
        map(tag("5"), |_| Severity::PermanentNegativeCompletion),
    ))
    .parse(i)
}

fn parse_category(i: &[u8]) -> IResult<&[u8], Category> {
    alt((
        map(tag("0"), |_| Category::Syntax),
        map(tag("1"), |_| Category::Information),
        map(tag("2"), |_| Category::Connections),
        map(tag("3"), |_| Category::Unspecified3),
        map(tag("4"), |_| Category::Unspecified4),
        map(tag("5"), |_| Category::MailSystem),
    ))
    .parse(i)
}

fn parse_detail(i: &[u8]) -> IResult<&[u8], Detail> {
    alt((
        map(tag("0"), |_| Detail::Zero),
        map(tag("1"), |_| Detail::One),
        map(tag("2"), |_| Detail::Two),
        map(tag("3"), |_| Detail::Three),
        map(tag("4"), |_| Detail::Four),
        map(tag("5"), |_| Detail::Five),
        map(tag("6"), |_| Detail::Six),
        map(tag("7"), |_| Detail::Seven),
        map(tag("8"), |_| Detail::Eight),
        map(tag("9"), |_| Detail::Nine),
    ))
    .parse(i)
}

/// Parses a line of a reply: its code, its text, and whether it's the last
/// line of the reply
fn parse_line(i: &[u8]) -> IResult<&[u8], (Code, &[u8], bool)> {
    let (i, code) = parse_code(i)?;
    let (i, (text, last)) = alt((
        map(preceded(tag("-"), take_until("\r\n")), |text| (text, false)),
        map(preceded(tag(" "), take_until("\r\n")), |text| (text, true)),
        // RFC 5321 section 4.2: `Reply-code [ SP textstring ] CRLF`, so the
        // final line may end right after the code.
        map(peek(tag("\r\n")), |_| (&b""[..], true)),
    ))
    .parse(i)?;
    let (i, _) = tag("\r\n").parse(i)?;

    Ok((i, (code, text, last)))
}

pub(crate) fn parse_response(mut i: &[u8]) -> IResult<&[u8], Response> {
    let mut parser = ResponseParser::default();
    loop {
        let (rest, line) = parse_line(i)?;
        i = rest;
        if let Some(response) = parser.push(line)? {
            return Ok((i, response));
        }
    }
}

/// Parses a reply while it is being read, going through each of its lines
/// once.
///
/// Parsing all of what was read again after every line takes quadratic time
/// on a reply made of many short lines.
#[derive(Debug, Default)]
pub(crate) struct ResponseParser {
    /// Where the line that is being read starts in what was read of the reply
    line_start: usize,
    code: Option<Code>,
    message: Vec<String>,
}

impl ResponseParser {
    /// Parses the line that `read` was just extended with. `read` holds what
    /// was read of the reply so far, up to a `\n`.
    ///
    /// Returns the reply after its last line.
    pub(crate) fn parse(&mut self, read: &[u8]) -> result::Result<Option<Response>, Error> {
        // Only CRLF ends a line: after a bare `\n` the same line goes on
        if !read.ends_with(b"\r\n") {
            return Ok(None);
        }

        let line = &read[self.line_start..];
        self.line_start = read.len();
        parse_line(line)
            .and_then(|(_, line)| self.push(line))
            .map_err(|e| match e.map_input(lossy) {
                nom::Err::Error(e) | nom::Err::Failure(e) => error::response(e.to_string()),
                nom::Err::Incomplete(_) => error::response("incomplete response"),
            })
    }

    /// Adds a line to the reply. Returns the reply if that was its last line.
    fn push<'a>(
        &mut self,
        (code, text, last): (Code, &[u8], bool),
    ) -> result::Result<Option<Response>, nom::Err<nom::error::Error<&'a [u8]>>> {
        // Check that all codes are equal.
        if *self.code.get_or_insert(code) != code {
            return Err(nom::Err::Failure(nom::error::Error::new(
                &b""[..],
                nom::error::ErrorKind::Not,
            )));
        }

        self.message.push(lossy(text));
        Ok(last.then(|| Response {
            code,
            message: mem::take(&mut self.message),
        }))
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_multiline_error_keeps_lines_separated() {
        // Gmail's reverse-DNS rejection: every line repeats the status code.
        let raw = "550-5.7.25 [203.0.113.1] The IP address sending this message does not have a\r\n\
                   550-5.7.25 PTR record setup, or the corresponding forward DNS entry does not\r\n\
                   550 5.7.25 match the sending IP.\r\n";

        let response: Response = raw.parse().unwrap();
        let rendered = error::code_from_response(&response).to_string();

        assert!(
            rendered.ends_with(
                "5.7.25 [203.0.113.1] The IP address sending this message does not have a \
                 PTR record setup, or the corresponding forward DNS entry does not \
                 match the sending IP."
            ),
            "unexpected rendering: {rendered}"
        );
        assert_eq!(
            rendered.matches("5.7.25").count(),
            1,
            "status code repeated: {rendered}"
        );
    }

    #[test]
    fn test_multiline_message_without_enhanced_code() {
        let raw = "250-first line\r\n\
                   250 second line\r\n";

        let response: Response = raw.parse().unwrap();
        assert_eq!(response.message_joined(), "first line second line");
    }

    #[test]
    fn test_status_code_prefixing_a_longer_one_is_kept() {
        // Stripping "5.7.2" off the second line would leave a stray "5".
        let raw = "550-5.7.2 first line\r\n\
                   550 5.7.25 second line\r\n";

        let response: Response = raw.parse().unwrap();
        assert_eq!(
            response.message_joined(),
            "5.7.2 first line 5.7.25 second line"
        );
    }

    #[test]
    fn test_enhanced_code_disagreeing_with_reply_code_is_kept() {
        // Non-conformant: the classes disagree, so nothing is stripped.
        let raw = "550-4.7.1 first line\r\n\
                   550 4.7.1 second line\r\n";

        let response: Response = raw.parse().unwrap();
        assert_eq!(
            response.message_joined(),
            "4.7.1 first line 4.7.1 second line"
        );
    }

    #[test]
    fn test_severity_fmt() {
        assert_eq!(format!("{}", Severity::PositiveCompletion), "2");
    }

    #[test]
    fn test_category_fmt() {
        assert_eq!(format!("{}", Category::Unspecified4), "4");
    }

    #[test]
    fn test_code_new() {
        assert_eq!(
            Code::new(
                Severity::TransientNegativeCompletion,
                Category::Connections,
                Detail::Zero,
            ),
            Code {
                severity: Severity::TransientNegativeCompletion,
                category: Category::Connections,
                detail: Detail::Zero,
            }
        );
    }

    #[test]
    fn test_code_display() {
        let code = Code {
            severity: Severity::TransientNegativeCompletion,
            category: Category::Connections,
            detail: Detail::One,
        };

        assert_eq!(code.to_string(), "421");
    }

    #[test]
    fn test_code_to_u16() {
        let code = Code {
            severity: Severity::TransientNegativeCompletion,
            category: Category::Connections,
            detail: Detail::One,
        };
        let c: u16 = code.into();
        assert_eq!(c, 421);
    }

    #[test]
    fn test_response_from_str() {
        let raw_response = "250-me\r\n250-8BITMIME\r\n250-SIZE 42\r\n250 AUTH PLAIN CRAM-MD5\r\n";
        assert_eq!(
            raw_response.parse::<Response>().unwrap(),
            Response {
                code: Code {
                    severity: Severity::PositiveCompletion,
                    category: Category::MailSystem,
                    detail: Detail::Zero,
                },
                message: vec![
                    "me".to_owned(),
                    "8BITMIME".to_owned(),
                    "SIZE 42".to_owned(),
                    "AUTH PLAIN CRAM-MD5".to_owned(),
                ],
            }
        );

        let wrong_code = "2506-me\r\n250-8BITMIME\r\n250-SIZE 42\r\n250 AUTH PLAIN CRAM-MD5\r\n";
        assert!(wrong_code.parse::<Response>().is_err());

        let wrong_end = "250-me\r\n250-8BITMIME\r\n250-SIZE 42\r\n250-AUTH PLAIN CRAM-MD5\r\n";
        assert!(wrong_end.parse::<Response>().is_err());
    }

    #[test]
    fn test_response_is_positive() {
        assert!(
            Response::new(
                Code {
                    severity: Severity::PositiveCompletion,
                    category: Category::MailSystem,
                    detail: Detail::Zero,
                },
                vec!["me".to_owned(), "8BITMIME".to_owned(), "SIZE 42".to_owned(),],
            )
            .is_positive()
        );
        assert!(
            !Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::Zero,
                },
                vec!["me".to_owned(), "8BITMIME".to_owned(), "SIZE 42".to_owned(),],
            )
            .is_positive()
        );
    }

    #[test]
    fn test_response_has_code() {
        assert!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec!["me".to_owned(), "8BITMIME".to_owned(), "SIZE 42".to_owned(),],
            )
            .has_code(451)
        );
        assert!(
            !Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec!["me".to_owned(), "8BITMIME".to_owned(), "SIZE 42".to_owned(),],
            )
            .has_code(251)
        );
    }

    #[test]
    fn test_response_first_word() {
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec!["me".to_owned(), "8BITMIME".to_owned(), "SIZE 42".to_owned(),],
            )
            .first_word(),
            Some("me")
        );
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec![
                    "me mo".to_owned(),
                    "8BITMIME".to_owned(),
                    "SIZE 42".to_owned(),
                ],
            )
            .first_word(),
            Some("me")
        );
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec![],
            )
            .first_word(),
            None
        );
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec![" ".to_owned()],
            )
            .first_word(),
            None
        );
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec!["  ".to_owned()],
            )
            .first_word(),
            None
        );
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec!["".to_owned()],
            )
            .first_word(),
            None
        );
    }

    #[test]
    fn test_response_without_text() {
        // RFC 5321 section 4.2: the text after the reply code is optional.
        let (remaining, response) = parse_response(b"250\r\n").unwrap();
        assert!(remaining.is_empty());
        assert_eq!(
            response,
            Response::new(
                Code::new(
                    Severity::PositiveCompletion,
                    Category::MailSystem,
                    Detail::Zero,
                ),
                vec!["".to_owned()],
            )
        );
        assert_eq!(response.message_joined(), "");
    }

    #[test]
    fn test_negative_response_without_text() {
        let response: Response = "550\r\n".parse().unwrap();
        assert_eq!(
            response.code(),
            Code::new(
                Severity::PermanentNegativeCompletion,
                Category::MailSystem,
                Detail::Zero,
            )
        );
        assert!(!response.is_positive());
    }

    #[test]
    fn test_multiline_response_ending_without_text() {
        let response: Response = "250-first line\r\n250\r\n".parse().unwrap();
        assert_eq!(
            response.message().collect::<Vec<_>>(),
            vec!["first line", ""]
        );
    }

    #[test]
    fn test_response_without_text_incomplete() {
        for raw_response in ["250", "250\r"] {
            let res = parse_response(raw_response.as_bytes());
            match res {
                Err(nom::Err::Incomplete(_)) => {}
                _ => panic!("Expected incomplete response for {raw_response:?}, got {res:?}"),
            }
        }
    }

    #[test]
    fn test_response_code_followed_by_junk() {
        for raw_response in ["250x\r\n", "250\n"] {
            assert!(
                raw_response.parse::<Response>().is_err(),
                "{raw_response:?} should not parse"
            );
        }
    }

    #[test]
    fn test_response_incomplete() {
        let raw_response = "250-smtp.example.org\r\n";
        let res = parse_response(raw_response.as_bytes());
        match res {
            Err(nom::Err::Incomplete(_)) => {}
            _ => panic!("Expected incomplete response, got {res:?}"),
        }
    }

    #[test]
    fn test_response_first_line() {
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec!["me".to_owned(), "8BITMIME".to_owned(), "SIZE 42".to_owned(),],
            )
            .first_line(),
            Some("me")
        );
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec![
                    "me mo".to_owned(),
                    "8BITMIME".to_owned(),
                    "SIZE 42".to_owned(),
                ],
            )
            .first_line(),
            Some("me mo")
        );
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec![],
            )
            .first_line(),
            None
        );
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec![" ".to_owned()],
            )
            .first_line(),
            Some(" ")
        );
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec!["  ".to_owned()],
            )
            .first_line(),
            Some("  ")
        );
        assert_eq!(
            Response::new(
                Code {
                    severity: Severity::TransientNegativeCompletion,
                    category: Category::MailSystem,
                    detail: Detail::One,
                },
                vec!["".to_owned()],
            )
            .first_line(),
            Some("")
        );
    }

    // Feeds `lines` to a `ResponseParser` the way a connection does, a read
    // up to a `\n` at a time
    fn parse_lines(lines: &[&str]) -> result::Result<Option<Response>, Error> {
        let mut parser = ResponseParser::default();
        let mut read = String::new();
        for line in lines {
            read.push_str(line);
            if let Some(response) = parser.parse(read.as_bytes())? {
                return Ok(Some(response));
            }
        }
        Ok(None)
    }

    #[test]
    fn test_response_parser() {
        let response = parse_lines(&["250-first\r\n", "250-\r\n", "250 last\r\n"])
            .unwrap()
            .unwrap();
        assert_eq!(response.code().to_string(), "250");
        assert_eq!(
            response.message().collect::<Vec<_>>(),
            vec!["first", "", "last"]
        );

        // The last line is still to come
        assert!(parse_lines(&["250-first\r\n"]).unwrap().is_none());
        // Nothing is read past the last line
        assert!(parse_lines(&["250\r\n", "junk\r\n"]).unwrap().is_some());
    }

    #[test]
    fn test_response_parser_bare_line_feed() {
        // Only CRLF ends a line: what follows a bare `\n` belongs to the same
        // line, whatever it looks like
        let response = parse_lines(&["250-a\n", "250 b\n", "c\r\n", "250 d\n", "e\r\n"])
            .unwrap()
            .unwrap();
        assert_eq!(
            response.message().collect::<Vec<_>>(),
            vec!["a\n250 b\nc", "d\ne"]
        );
    }

    #[test]
    fn non_utf8_text_preserves_reply_boundaries() {
        let mut parser = ResponseParser::default();
        assert!(parser.parse(b"250-caf\xe9\r\n").unwrap().is_none());
        let reply = parser
            .parse(b"250-caf\xe9\r\n250 queued\r\n")
            .unwrap()
            .unwrap();
        assert!(reply.has_code(250));
        assert_eq!(reply.message().collect::<Vec<_>>(), ["caf�", "queued"]);

        let mut parser = ResponseParser::default();
        assert!(parser.parse(b"250-\xff\r\n").unwrap().is_none());
        assert!(parser.parse(b"250-\xff\r\n550 no\r\n").is_err());
        for bad in [b"25\xff text\r\n".as_slice(), b"250\xfftext\r\n"] {
            assert!(ResponseParser::default().parse(bad).is_err());
        }
    }

    #[test]
    fn test_response_parser_invalid() {
        // Not a reply, a code that changes, a line that goes on after its code
        for lines in [
            &["hello\r\n"][..],
            &["250-a\r\n", "251 b\r\n"],
            &["250-a\r\n", "250b\r\n"],
        ] {
            assert!(parse_lines(lines).is_err(), "{lines:?}");
        }
    }
}
