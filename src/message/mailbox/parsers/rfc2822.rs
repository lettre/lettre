//! Partial parsers implementation of [RFC2822]: Internet Message
//! Format.
//!
//! [RFC2822]: https://datatracker.ietf.org/doc/html/rfc2822

use std::net::Ipv6Addr;

use nom::{
    IResult, Parser,
    branch::alt,
    bytes::complete::{take_while, take_while1},
    character::complete::{char, one_of, satisfy},
    combinator::{eof, map, opt, recognize, verify},
    multi::{fold_many0, many0, many1, separated_list0},
    sequence::{delimited, pair, preceded, separated_pair, terminated},
};

use super::{rfc2234, rfc5336};

// 3.2.1. Primitive Tokens
// https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.1

// NO-WS-CTL       =       %d1-8 /         ; US-ASCII control characters
//                         %d11 /          ;  that do not include the
//                         %d12 /          ;  carriage return, line feed,
//                         %d14-31 /       ;  and white space characters
//                         %d127
fn no_ws_ctl(input: &str) -> IResult<&str, char> {
    satisfy(|c| matches!(u32::from(c), 1..=8 | 11 | 12 | 14..=31 | 127)).parse(input)
}

// text            =       %d1-9 /         ; Characters excluding CR and LF
//                         %d11 /
//                         %d12 /
//                         %d14-127 /
//                         obs-text
fn text(input: &str) -> IResult<&str, char> {
    satisfy(|c| matches!(u32::from(c), 1..=9 | 11 | 12 | 14..=127)).parse(input)
}

// 3.2.2. Quoted characters
// https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.2

// quoted-pair     =       ("\" text) / obs-qp
fn quoted_pair(input: &str) -> IResult<&str, char> {
    preceded(char('\\'), text).parse(input)
}

// 3.2.3. Folding white space and comments
// https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.3

// FWS             =       ([*WSP CRLF] 1*WSP) /   ; Folding white space
//                         obs-FWS
pub(super) fn fws(input: &str) -> IResult<&str, Option<char>> {
    terminated(opt(rfc2234::wsp), take_while(|c| c == ' ' || c == '\t')).parse(input)
}

// ctext           =       NO-WS-CTL /     ; Non white space controls
//
//                         %d33-39 /       ; The rest of the US-ASCII
//                         %d42-91 /       ;  characters not including "(",
//                         %d93-126        ;  ")", or "\"
fn is_ctext(c: char) -> bool {
    matches!(u32::from(c), 1..=8 | 11 | 12 | 14..=31 | 33..=39 | 42..=91 | 93..=127)
        // also allow non ASCII UTF8 chars
        || !c.is_ascii()
}

// ccontent        =       ctext / quoted-pair / comment
// comment         =       "(" *([FWS] ccontent) [FWS] ")"
//
// Comments nest, so they are scanned with a depth counter instead of a
// recursive parser, which would overflow the stack on deeply nested input.
fn comment(input: &str) -> IResult<&str, ()> {
    let error = || nom::Err::Error(nom::error::Error::new(input, nom::error::ErrorKind::Char));

    let mut chars = input.char_indices();
    if !matches!(chars.next(), Some((_, '('))) {
        return Err(error());
    }

    let mut depth = 1_usize;
    while let Some((i, c)) = chars.next() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Ok((&input[i + 1..], ()));
                }
            }
            '\\' => match chars.next() {
                Some((_, c)) if matches!(u32::from(c), 1..=9 | 11 | 12 | 14..) => {}
                _ => return Err(error()),
            },
            ' ' | '\t' => {}
            c if is_ctext(c) => {}
            _ => return Err(error()),
        }
    }

    // unterminated comment
    Err(error())
}

// CFWS            =       *([FWS] comment) (([FWS] comment) / FWS)
//
// Comments carry no meaning and are skipped. Like white space, they separate
// words, so `Some(' ')` is returned when only a comment was found.
pub(super) fn cfws(input: &str) -> IResult<&str, Option<char>> {
    let (mut input, mut ws) = fws(input)?;
    while let Ok((rest, ())) = comment(input) {
        let (rest, _) = fws(rest)?;
        input = rest;
        ws = ws.or(Some(' '));
    }

    Ok((input, ws))
}

// 3.2.4. Atom
// https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.4

// atext           =       ALPHA / DIGIT / ; Any character except controls,
//                         "!" / "#" /     ;  SP, and specials.
//                         "$" / "%" /     ;  Used for atoms
//                         "&" / "'" /
//                         "*" / "+" /
//                         "-" / "/" /
//                         "=" / "?" /
//                         "^" / "_" /
//                         "`" / "{" /
//                         "|" / "}" /
//                         "~"
pub(super) fn atext(input: &str) -> IResult<&str, char> {
    alt((
        rfc2234::alpha,
        rfc2234::digit,
        one_of("!#$%&'*+-/=?^_`{|}~"),
        // also allow non ASCII UTF8 chars
        rfc5336::utf8_non_ascii,
    ))
    .parse(input)
}

// atom            =       [CFWS] 1*atext [CFWS]
pub(super) fn atom(input: &str) -> IResult<&str, String> {
    preceded(cfws, map(recognize(many1(atext)), str::to_owned)).parse(input)
}

// dot-atom        =       [CFWS] dot-atom-text [CFWS]
pub(super) fn dot_atom(input: &str) -> IResult<&str, String> {
    preceded(cfws, dot_atom_text).parse(input)
}

// dot-atom-text   =       1*atext *("." 1*atext)
pub(super) fn dot_atom_text(input: &str) -> IResult<&str, String> {
    map(
        recognize(pair(many1(atext), many0(pair(char('.'), many1(atext))))),
        str::to_owned,
    )
    .parse(input)
}

// 3.2.5. Quoted strings
// https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.5

// qtext           =       NO-WS-CTL /     ; Non white space controls
//
//                         %d33 /          ; The rest of the US-ASCII
//                         %d35-91 /       ;  characters not including "\"
//                         %d93-126        ;  or the quote character
fn qtext(input: &str) -> IResult<&str, char> {
    alt((
        satisfy(|c| matches!(u32::from(c), 33 | 35..=91 | 93..=126)),
        no_ws_ctl,
    ))
    .parse(input)
}

// qcontent        =       qtext / quoted-pair
pub(super) fn qcontent(input: &str) -> IResult<&str, char> {
    alt((qtext, quoted_pair, rfc5336::utf8_non_ascii)).parse(input)
}

// quoted-string   =       [CFWS]
//                         DQUOTE *([FWS] qcontent) [FWS] DQUOTE
//                         [CFWS]
fn quoted_string(input: &str) -> IResult<&str, String> {
    delimited(
        rfc2234::dquote,
        fold_many0(pair(fws, qcontent), String::new, |mut acc, (ws, c)| {
            if let Some(ws_char) = ws {
                acc.push(ws_char);
            }
            acc.push(c);
            acc
        }),
        preceded(fws, rfc2234::dquote),
    )
    .parse(input)
}

// 3.2.6. Miscellaneous tokens
// https://datatracker.ietf.org/doc/html/rfc2822#section-3.2.6

// word            =       atom / quoted-string
fn word(input: &str) -> IResult<&str, String> {
    preceded(cfws, alt((quoted_string, atom))).parse(input)
}

// phrase          =       1*word / obs-phrase
fn phrase(input: &str) -> IResult<&str, String> {
    alt((obs_phrase, map(many1(word), |words| words.join(" ")))).parse(input)
}

// 3.4. Address Specification
// https://datatracker.ietf.org/doc/html/rfc2822#section-3.4

// mailbox         =       name-addr / addr-spec
pub(crate) fn mailbox(input: &str) -> IResult<&str, (Option<String>, (String, String))> {
    delimited(
        take_while(char::is_whitespace),
        alt((
            name_addr,
            map(terminated(addr_spec, cfws), |addr| (None, addr)),
        )),
        (take_while(char::is_whitespace), eof),
    )
    .parse(input)
}

// name-addr       =       [display-name] angle-addr
fn name_addr(input: &str) -> IResult<&str, (Option<String>, (String, String))> {
    pair(opt(display_name), angle_addr).parse(input)
}

// angle-addr      =       [CFWS] "<" addr-spec ">" [CFWS] / obs-angle-addr
fn angle_addr(input: &str) -> IResult<&str, (String, String)> {
    delimited((cfws, char('<')), addr_spec, (char('>'), cfws)).parse(input)
}

// display-name    =       phrase
fn display_name(input: &str) -> IResult<&str, String> {
    phrase(input)
}

// mailbox-list    =       (mailbox *("," mailbox)) / obs-mbox-list
#[allow(clippy::type_complexity)]
pub(crate) fn mailbox_list(input: &str) -> IResult<&str, Vec<(Option<String>, (String, String))>> {
    terminated(
        separated_list0(
            delimited(
                take_while(char::is_whitespace),
                char(','),
                take_while(char::is_whitespace),
            ),
            alt((
                name_addr,
                map(terminated(addr_spec, cfws), |addr| (None, addr)),
            )),
        ),
        eof,
    )
    .parse(input)
}

// 3.4.1. Addr-spec specification
// https://datatracker.ietf.org/doc/html/rfc2822#section-3.4.1

// addr-spec       =       local-part "@" domain
pub(super) fn addr_spec(input: &str) -> IResult<&str, (String, String)> {
    separated_pair(local_part, char('@'), domain).parse(input)
}

// local-part      =       dot-atom / quoted-string / obs-local-part
//
// Quoted forms are kept exactly as written (quotes, quoted-pairs and
// whitespace included): their unescaped content is a different local part,
// which would make `Mailbox::from_str` disagree with `Address::from_str` on
// who the recipient is. Only the leading CFWS is not part of the address.
pub(super) fn local_part(input: &str) -> IResult<&str, String> {
    alt((
        dot_atom,
        preceded(cfws, map(recognize(quoted_string), str::to_owned)),
        preceded(cfws, map(recognize(obs_local_part), str::to_owned)),
    ))
    .parse(input)
}

// domain          =       dot-atom / domain-literal / obs-domain
//
// Every domain that `Address` accepts has to be accepted here too, or a
// mailbox that was formatted could not be parsed back. That includes an
// IPv6 address without the brackets of a domain-literal, which isn't part
// of the RFC.
pub(super) fn domain(input: &str) -> IResult<&str, String> {
    alt((ipv6_address, dot_atom, domain_literal, obs_domain)).parse(input)
}

// domain-literal  =       [CFWS] "[" *([FWS] dcontent) [FWS] "]" [CFWS]
//
// Kept exactly as written, like the quoted forms of the local part.
fn domain_literal(input: &str) -> IResult<&str, String> {
    preceded(
        cfws,
        map(
            recognize(delimited(char('['), take_while(is_dtext), char(']'))),
            str::to_owned,
        ),
    )
    .parse(input)
}

// dtext           =       NO-WS-CTL /     ; Non white space controls
//
//                         %d33-90 /       ; The rest of the US-ASCII
//                         %d94-126        ;  characters not including "[",
//                                         ;  "]", or "\"
fn is_dtext(c: char) -> bool {
    // also allow non ASCII UTF8 chars, but no control characters
    matches!(u32::from(c), 33..=90 | 94..=126) || !c.is_ascii()
}

fn ipv6_address(input: &str) -> IResult<&str, String> {
    preceded(
        cfws,
        map(
            verify(
                take_while1(|c: char| c.is_ascii_hexdigit() || matches!(c, ':' | '.')),
                |address: &str| address.parse::<Ipv6Addr>().is_ok(),
            ),
            str::to_owned,
        ),
    )
    .parse(input)
}

// 4.1. Miscellaneous obsolete tokens
// https://datatracker.ietf.org/doc/html/rfc2822#section-4.1

// obs-phrase      =       word *(word / "." / CFWS)
fn obs_phrase(input: &str) -> IResult<&str, String> {
    map(
        pair(
            word,
            many0(pair(
                opt(cfws),
                alt((word, map(char('.'), |c| c.to_string()))),
            )),
        ),
        |(mut result, rest)| {
            for (ws, part) in rest {
                if ws.flatten().is_some() {
                    result.push(' ');
                }
                result.push_str(&part);
            }
            result
        },
    )
    .parse(input)
}

// 4.4. Obsolete Addressing
// https://datatracker.ietf.org/doc/html/rfc2822#section-4.4

// obs-local-part  =       word *("." word)
pub(super) fn obs_local_part(input: &str) -> IResult<&str, String> {
    map(
        pair(word, many0(pair(char('.'), word))),
        |(mut result, rest)| {
            for (_, word) in rest {
                result.push('.');
                result.push_str(&word);
            }
            result
        },
    )
    .parse(input)
}

// obs-domain      =       atom *("." atom)
pub(super) fn obs_domain(input: &str) -> IResult<&str, String> {
    map(
        pair(atom, many0(pair(char('.'), atom))),
        |(mut result, rest)| {
            for (_, atom) in rest {
                result.push('.');
                result.push_str(&atom);
            }
            result
        },
    )
    .parse(input)
}
