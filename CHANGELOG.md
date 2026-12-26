<a name="v0.11.27"></a>
### v0.11.27 (2026-12-27)

This release switches the message builder from `fastrand` to `getrandom`: MIME
boundaries and `Message-ID`s are now generated from the system source of
cryptographic randomness instead of a non-cryptographic RNG, ensuring that
`Message-ID`s are unique and that MIME boundaries cannot be guessed or
collided with.

The `dkim` dependencies `rsa`, `sha2` and `ed25519-dalek` have been upgraded
to their latest major releases, clearing [RUSTSEC-2023-0071] and
[RUSTSEC-2026-0620]. Because the new versions of these dependencies have a
higher MSRV, `dkim` now requires Rust 1.88, while the MSRV of the rest of
lettre stays at 1.85.

We also now recommend `rustls` over `native-tls` as the TLS backend, and plan
to make it the default in lettre v0.12. If you currently use `native-tls` and
would like to switch to `rustls` already, replace `native-tls` or
`tokio1-native-tls` with `rustls`, `tokio1-rustls` or `async-std1-rustls`, and
enable a [crypto backend] such as `aws-lc-rs` along with a [verifier] such as
`rustls-platform-verifier`.

#### Upgrade notes

* The `dkim` feature requires Rust 1.88, while the MSRV of the rest stays at 1.85 ([0cb021a])
* Addresses are refused when a label of their domain holds an ASCII character that isn't a letter, a digit or a hyphen ([1524bec] and [35c3709])
* On `wasm32-unknown-unknown` and `wasm64-unknown-unknown`, the `builder` feature now fails to compile without the `web` feature: `getrandom` has no default source of randomness on these targets, so you must either enable `web` (to use JavaScript's `crypto.getRandomValues` via `getrandom/wasm_js`) or configure a [`getrandom` backend] ([d7cfe5c])

#### Bug Fixes

* Read MIME boundaries and `Message-ID`s from the system source of randomness instead of `fastrand` ([d7cfe5c])

#### Misc

* Upgrade `email_address` to v0.3 ([1524bec])
* Upgrade `sha2` to v0.11 and `rsa` to v0.10 ([53e19fc])
* Upgrade `ed25519-dalek` to v3 ([32586db])
* Introduce the `rustls` backend before `native-tls` in the docs ([e05be4d])
* Recommend `rustls` with `aws-lc-rs` in the README example ([aa06d39])
* Drop the unused `glob` and `walkdir` dev-dependencies ([4af521b])
* Update the `maud_html` example to Maud v0.28 ([3d0bf1a])

[0cb021a]: https://github.com/lettre/lettre/commit/0cb021ac0f0bd542df31d2e205b246f4eac81fca
[1524bec]: https://github.com/lettre/lettre/commit/1524bec34d0e6a0b6a7c08d34b116d3f0c900d64
[35c3709]: https://github.com/lettre/lettre/commit/35c370901f03f3ec28372c7d8c08d95e31e03f5e
[d7cfe5c]: https://github.com/lettre/lettre/commit/d7cfe5c6d75180c3ca96391a82a053c11bafbdb5
[53e19fc]: https://github.com/lettre/lettre/commit/53e19fc321483e3c5bb6cbde5c1c8210f084ea04
[32586db]: https://github.com/lettre/lettre/commit/32586db0484890c983775018aa7acd220acd7a37
[e05be4d]: https://github.com/lettre/lettre/commit/e05be4dc336c1a6d428dd5a3aeed0d1221758660
[aa06d39]: https://github.com/lettre/lettre/commit/aa06d3967a5e36c8b071132e46799ccb0077becc
[4af521b]: https://github.com/lettre/lettre/commit/4af521b720c9b93b486cefd846535189febc792d
[3d0bf1a]: https://github.com/lettre/lettre/commit/3d0bf1aff2e117665b84a9ef95e7bce492ef999d
[RUSTSEC-2023-0071]: https://rustsec.org/advisories/RUSTSEC-2023-0071
[RUSTSEC-2026-0620]: https://rustsec.org/advisories/RUSTSEC-2026-0620
[crypto backend]: https://docs.rs/lettre/0.11.27/lettre/index.html#rustls-crypto-backends
[verifier]: https://docs.rs/lettre/0.11.27/lettre/index.html#rustls-certificate-verification-backend
[`getrandom` backend]: https://docs.rs/getrandom/0.4/getrandom/#webassembly-support

<a name="v0.11.26"></a>
### v0.11.26 (2026-12-09)

This release fixes security issues in the SMTP and file transports and in the
message builder. The most serious ones let text that an application passes on
to lettre send SMTP commands of its own or inject headers, and let a misspelt
TLS parameter in a connection URL give a transport without TLS. We recommend
that everyone updates to the latest patch release.

To fix them lettre got stricter in the few places listed in the upgrade notes.
That technically makes for breaking changes, but we expect most projects not to
be affected by them.

If you still use the `rustls-tls`, `tokio1-rustls-tls` or
`async-std1-rustls-tls` features, deprecated since v0.11.14, read the
[v0.11.14 release notes](#v0.11.14) to migrate away from them: they enable
`ring`, which this release deprecates.

#### Upgrade notes

* SMTP commands that aren't a single line are refused, including for example a `hello_name` with a line break in it
* Connection URLs with a query parameter other than `tls`, a second `tls` parameter or a fragment are refused
* `FileTransport::read` and `AsyncFileTransport::read` refuse an id that, with its extension, isn't a single file name, like one with a path separator in it
* Addresses are refused when their address literal isn't an IP address, or when their internationalized domain isn't a valid host name
* On `wasm32-unknown-unknown` and `wasm64-unknown-unknown`, building a multipart message or generating a `Message-ID` panics without the `web` feature: without it, the generator of their boundaries and ids starts from the same seed in every run, which makes them predictable. Enable `web`, call `fastrand::seed` with random data, or set the `Content-Type` of multiparts, boundary included, and the `Message-ID` yourself
* The `ring` feature is deprecated, as rustls is deprecating its `ring` crypto provider, which has no post-quantum key exchange. Switch to a provider that has it, like `aws-lc-rs`, or bring your own with `rustls-no-provider`, like `rustls-graviola`

#### Security

* Fix SMTP command injection through text passed on to a command, like the argument of `VRFY` or the `hello_name` ([7e8c6d7])
* Fix header injection through a CR or LF in a header name ([GHSA-78ph-rwjq-v9cp] and [5d95184])
* Fix header values with control characters that some software takes for line breaks ([1f4431e])
* Fix predictable MIME boundaries and `Message-ID`s on `wasm32-unknown-unknown` and `wasm64-unknown-unknown`, which let the text of one part of a multipart message add parts of its own ([GHSA-8wxc-r622-4fhx] and [5fe0d81])
* Fix quadratic time converting the line endings of a body made of many short lines ([GHSA-gmj6-vvh3-fc3j] and [77556cb])
* Fix connection URLs with a misspelt `tls` parameter or a fragment giving a transport without TLS ([26768d3] and [34aa93f])
* Fix `STARTTLS` being skipped with servers that announce it in lower case ([3ddb89d])
* Fix `FileTransport::read` and `AsyncFileTransport::read` reading emails outside of the directory of the transport ([a7e5c91])
* Fix addresses with an internationalized domain or an address literal that lettre accepted but couldn't read back from the headers, leaving their recipients out of the envelope ([#1161], [7f4e6db], [15fb55d], [5d04b38], [5aecf2f] and [9027107])
* Fix the encoding of control characters in the values of `MAIL FROM` and `RCPT TO` parameters ([4015119])

#### Misc

* Deprecate the `ring` feature ([386f1ba])
* Bump minimum supported `email-encoding` to v0.4.4 ([bab2804])
* Bump minimum supported `email_address` to v0.2.5 ([7f4e6db])

[7e8c6d7]: https://github.com/lettre/lettre/commit/7e8c6d78f9a7b2b1ba827a465638f4b0d3b60e82
[5d95184]: https://github.com/lettre/lettre/commit/5d9518476d5e8eb78bda82db7fad71302562d1eb
[1f4431e]: https://github.com/lettre/lettre/commit/1f4431ee79c3a8d3e388ad790bbeb6351ccb3c40
[5fe0d81]: https://github.com/lettre/lettre/commit/5fe0d818c17b0680139969720bfa40ec0885b8e8
[77556cb]: https://github.com/lettre/lettre/commit/77556cb3c355b15e0b85bc34a5dd257540aed738
[26768d3]: https://github.com/lettre/lettre/commit/26768d32ae962c65c8b85df187a1e875e631a617
[34aa93f]: https://github.com/lettre/lettre/commit/34aa93f1a1845d338fb01d4fed3e187b537c5189
[3ddb89d]: https://github.com/lettre/lettre/commit/3ddb89dd051ece2c1d17b201abdbb9b440577f8d
[a7e5c91]: https://github.com/lettre/lettre/commit/a7e5c9119315e1cde8a0bd0763fec0613afd00a9
[7f4e6db]: https://github.com/lettre/lettre/commit/7f4e6db3b0a369cb167a88e7707171118abcec22
[15fb55d]: https://github.com/lettre/lettre/commit/15fb55defb47cd6e8265b8871f7ddf74bfecc552
[5d04b38]: https://github.com/lettre/lettre/commit/5d04b3833ae0a216a274eb8b736b37119c88e9dd
[5aecf2f]: https://github.com/lettre/lettre/commit/5aecf2f63bf572bab22453b1224d910ae6da0d32
[9027107]: https://github.com/lettre/lettre/commit/9027107ccd82060c954dd44bda10f8f6c730da56
[4015119]: https://github.com/lettre/lettre/commit/401511998e93b6ad721c7e20bd628b9654391e9a
[386f1ba]: https://github.com/lettre/lettre/commit/386f1ba3122771f9838ff1b6b0da2b533abcd00c
[bab2804]: https://github.com/lettre/lettre/commit/bab280421473c6a4dc6f047949f4e7a3ff65d180
[#1161]: https://github.com/lettre/lettre/issues/1161
[GHSA-78ph-rwjq-v9cp]: https://github.com/lettre/lettre/security/advisories/GHSA-78ph-rwjq-v9cp
[GHSA-8wxc-r622-4fhx]: https://github.com/lettre/lettre/security/advisories/GHSA-8wxc-r622-4fhx
[GHSA-gmj6-vvh3-fc3j]: https://github.com/lettre/lettre/security/advisories/GHSA-gmj6-vvh3-fc3j

<a name="v0.11.25"></a>
### v0.11.25 (2026-12-02)

#### Upgrade notes

* With `rustls` enabled, `Certificate::from_pem` fails for a PEM in which rustls finds no certificate. That includes a certificate under the old `X509 CERTIFICATE` label, which OpenSSL and BoringSSL read and rustls doesn't
* Messages built with `MessageBuilder::body` have a `MIME-Version: 1.0` header, written after the headers set before the call to `body`

#### Bug Fixes

* Refuse a PEM without certificates in `Certificate::from_pem` with `rustls` ([83a7425])
* Write the `MIME-Version: 1.0` header in messages built with `MessageBuilder::body`, as `multipart` and `singlepart` already did ([414e7af])
* Fix deserializing an `Address` from its `{ user, domain }` form with deserializers that can't borrow the strings from their input, like `serde_json::from_reader` ([4fad203])
* Accept `"name": null` when deserializing a `Mailbox` ([4fad203])
* Don't quote the display name of a `Mailbox` because of the digit `9` ([48a79e1])

#### Misc

* Avoid reallocations in `Message::formatted`, `SinglePart::formatted` and `MultiPart::formatted` by allocating the exact size up front ([#1189])
* Fix building the unit tests with `smtp-transport` and no TLS backend ([2d57a25])
* Document the private key formats that `DkimSigningKey::new` accepts ([d93f9f3])
* Document when `MessageBuilder::body` and `SinglePartBuilder::body` panic ([ececa87])
* Clarify that `PoolConfig::max_size` limits the idle connections kept in the pool, not the open ones ([92c02ae])
* Document that the password of `Credentials` is the access token with `Mechanism::Xoauth2` ([cbbf57e])
* Document which replies make an SMTP `Error` transient or permanent ([#940] and [c092ce8])
* Fix `html_root_url` pointing to the page of the crate on docs.rs instead of the documentation ([a7a35cb])
* Fix inaccuracies and typos throughout the docs, the README and the examples ([#1187])

[83a7425]: https://github.com/lettre/lettre/commit/83a74254463fa2f2cb9b6f07dbab1f53ab0d08ae
[414e7af]: https://github.com/lettre/lettre/commit/414e7aff4f7a4d2ef8a52f9a8d2f4353b8f46785
[4fad203]: https://github.com/lettre/lettre/commit/4fad2034374ce2060f6c1338ed5317aa48df49fd
[48a79e1]: https://github.com/lettre/lettre/commit/48a79e1378a1caff7873a9084ad86f2a2a3d4f68
[2d57a25]: https://github.com/lettre/lettre/commit/2d57a25cfc4e24554fe39ab2cdc7dc44f07041f2
[d93f9f3]: https://github.com/lettre/lettre/commit/d93f9f3c90e9336829d61dfc46dafc0f6cc14b6d
[ececa87]: https://github.com/lettre/lettre/commit/ececa879f1caee8bf330bce9b479f83d9c890543
[92c02ae]: https://github.com/lettre/lettre/commit/92c02ae2ec16339e039b448e8d61e74e8ac17fee
[cbbf57e]: https://github.com/lettre/lettre/commit/cbbf57e57dfcd324bc5e1f3ffa938a53fc244dcc
[c092ce8]: https://github.com/lettre/lettre/commit/c092ce8609829e2142f091d1a152f1d961125981
[a7a35cb]: https://github.com/lettre/lettre/commit/a7a35cb3a59535deb7c0ac7afc9fcb30a32dc935
[#940]: https://github.com/lettre/lettre/issues/940
[#1187]: https://github.com/lettre/lettre/pull/1187
[#1189]: https://github.com/lettre/lettre/pull/1189

<a name="v0.11.24"></a>
### v0.11.24 (2026-11-17)

This release fixes security issues in the SMTP transport and in the message
builder. The most serious ones let a man-in-the-middle forge the replies read
after `STARTTLS`, let message content with bare CR or LF line endings inject
SMTP commands, and had messages for an address with a quoted local part sent to
a different address. The others let a server exhaust memory, keep a CPU core
busy or cause a panic. We recommend that everyone updates to the latest patch
release.

To fix them lettre got stricter in the few places listed in the upgrade notes.
That technically makes for breaking changes, but we expect most projects not to
be affected by them.

#### Upgrade notes

* Addresses with white space or control characters outside of ASCII are rejected
* `Mailbox::from_str` keeps a quoted local part as it was written, like `Address::from_str` does: `"d "@example.com` is no longer turned into `d@example.com`. Quoted local parts are now validated the way `Address::from_str` validates them
* Connecting fails when the server sends anything after its reply to `STARTTLS` and before the TLS handshake
* Sending fails when the reply to `DATA`, or to the message content, is not of the expected class
* The `Display` implementation of `Mailbox` writes a CR or LF in the display name as a space

#### Security

* Fix `STARTTLS` response injection, where replies sent in cleartext before the TLS handshake were read as if they came over TLS ([GHSA-q3jf-wmp2-47pg] and [b404122])
* Fix SMTP command injection through message content with bare CR or LF line endings, which was sent without dot-stuffing ([3d9a6e6])
* Fix `Mailbox::from_str` changing a quoted local part, which had messages sent to a different address than the one given ([GHSA-62w5-58xq-p27j] and [f4d5abc])
* Check the class of the replies to `DATA` and to the message content, so that a reply read out of turn can't have the content read as commands or a rejected message reported as sent ([04e3ac3])
* Fix unbounded memory use reading an SMTP reply line that never ends ([GHSA-pmvc-x69f-5p9f] and [075849f])
* Fix quadratic time parsing an SMTP reply made of many short lines ([GHSA-pmvc-x69f-5p9f] and [8146136])
* Fix panic formatting a `Mailbox` with a CR or LF in its display name ([0ad883c])
* Fix panic on an `EHLO` reply line made of white space only ([GHSA-23wm-4vvw-r7p2] and [4a58794])

#### Features

* Add `allow_partial_recipients` to the SMTP transport builders, to still send a message when the server rejects some of its recipients ([#1169])

#### Bug Fixes

* Keep a raw `Date` header with a timezone other than UTC instead of replacing it with the current date ([#1162])
* Don't add an empty line to messages ending with CRLF when sending them via SMTP ([#1175])
* Fix building with `rustls-platform-verifier` on Android ([#1178])
* Don't close pooled connections after every message with the `async-std` SMTP transport ([#1179])
* Cap the memory allocated up front when deserializing an `Envelope` ([#1180])
* Only reuse pooled SMTP connections that reply `250` to `NOOP` ([#1181])
* Fix TLS with `AsyncSmtpTransport` when `tokio1-boring-tls` is the only TLS feature enabled ([#1183])
* Fix stack overflow in relaxed DKIM header canonicalization when built without optimizations ([#1184])
* Keep the private key out of the `Debug` output of `DkimSigningKey` and `DkimConfig` ([#1184])
* Keep the credentials out of the `Debug` output of the SMTP `Auth` command ([#1184])
* Accept SMTP replies without text after the reply code ([#1182])
* Fix panic when using or closing an SMTP connection after its TLS upgrade failed ([#1186])
* Accept SMTP reply lines longer than 1000 bytes, as sent by Microsoft 365 ([#1168] and [075849f])
* Reject white space and control characters outside of ASCII in addresses ([b2b3abf])

#### Misc

* Set `TCP_NODELAY` on SMTP connections ([#1159])
* Fix building with `-Z direct-minimal-versions` ([#1174])
* Bump minimum supported `email-encoding` to v0.4.3 ([#1174])
* Bump minimum supported `tokio` to v1.18.2 ([#1174])
* Fix the default port of `smtp://` URLs in the `from_url` docs ([#1177])
* Fix stated MSRV in README and crate docs ([4483c42])
* Report security issues through GitHub's private vulnerability reporting ([#1164])

[4483c42]: https://github.com/lettre/lettre/commit/4483c42681d78a3e9bcd238baf7cb5efc8b54478
[b404122]: https://github.com/lettre/lettre/commit/b404122f1b51cdfa32662661849aa3a22e02af38
[3d9a6e6]: https://github.com/lettre/lettre/commit/3d9a6e6a467c6ce00bd39ada6aa1a00e57540a1d
[f4d5abc]: https://github.com/lettre/lettre/commit/f4d5abc67072c5f35c5cccac6370e94a842cb26c
[04e3ac3]: https://github.com/lettre/lettre/commit/04e3ac38b7e17de648efc54aa3c97a1657c38f9c
[075849f]: https://github.com/lettre/lettre/commit/075849fb9f2c956202aaaf2ff73e41f995d02f35
[8146136]: https://github.com/lettre/lettre/commit/8146136e076950375f56f148f65d0204a175bd2e
[0ad883c]: https://github.com/lettre/lettre/commit/0ad883cdb20c256ab29c9d002fd4cc55c5d8abfe
[4a58794]: https://github.com/lettre/lettre/commit/4a58794b672542d5bfea5a40505bb20627122086
[b2b3abf]: https://github.com/lettre/lettre/commit/b2b3abfa878052121d741780f5e95185e7c01c9c
[#1159]: https://github.com/lettre/lettre/pull/1159
[#1162]: https://github.com/lettre/lettre/pull/1162
[#1164]: https://github.com/lettre/lettre/pull/1164
[#1168]: https://github.com/lettre/lettre/issues/1168
[#1169]: https://github.com/lettre/lettre/pull/1169
[#1174]: https://github.com/lettre/lettre/pull/1174
[#1175]: https://github.com/lettre/lettre/pull/1175
[#1177]: https://github.com/lettre/lettre/pull/1177
[#1178]: https://github.com/lettre/lettre/pull/1178
[#1179]: https://github.com/lettre/lettre/pull/1179
[#1180]: https://github.com/lettre/lettre/pull/1180
[#1181]: https://github.com/lettre/lettre/pull/1181
[#1182]: https://github.com/lettre/lettre/pull/1182
[#1183]: https://github.com/lettre/lettre/pull/1183
[#1184]: https://github.com/lettre/lettre/pull/1184
[#1186]: https://github.com/lettre/lettre/pull/1186
[GHSA-23wm-4vvw-r7p2]: https://github.com/lettre/lettre/security/advisories/GHSA-23wm-4vvw-r7p2
[GHSA-62w5-58xq-p27j]: https://github.com/lettre/lettre/security/advisories/GHSA-62w5-58xq-p27j
[GHSA-pmvc-x69f-5p9f]: https://github.com/lettre/lettre/security/advisories/GHSA-pmvc-x69f-5p9f
[GHSA-q3jf-wmp2-47pg]: https://github.com/lettre/lettre/security/advisories/GHSA-q3jf-wmp2-47pg

<a name="v0.11.23"></a>
### v0.11.23 (2026-08-03)

#### Bug Fixes

* Separate lines of multiline SMTP error replies ([#1153])

#### Misc

* Upgrade `base64` to v0.23 ([#1152])

[#1152]: https://github.com/lettre/lettre/pull/1152
[#1153]: https://github.com/lettre/lettre/pull/1153

<a name="v0.11.22"></a>
### v0.11.22 (2026-05-14)

#### Security

* Fix inverted TLS hostname verification flag in `boring-tls` backend that silently disabled hostname verification ([f5efffc])

#### Bug Fixes

* Cap `read_response` buffer to prevent unbounded memory growth ([#1143])

#### Misc

* Upgrade `rustls-platform-verifier` to v0.7 ([#1136])

[f5efffc]: https://github.com/lettre/lettre/commit/f5efffc88360dbdbfcef80f465e42d5bce68ca35
[#1136]: https://github.com/lettre/lettre/pull/1136
[#1143]: https://github.com/lettre/lettre/pull/1143

<a name="v0.11.21"></a>
### v0.11.21 (2026-04-04)

#### Features

* Add `rustls-no-provider` support ([#1134])
* Add `message_iter` to `AsyncConnection` and `Connection` ([#1116])

[#1116]: https://github.com/lettre/lettre/pull/1116
[#1134]: https://github.com/lettre/lettre/pull/1134
[#1136]: https://github.com/lettre/lettre/pull/1136
[#1143]: https://github.com/lettre/lettre/pull/1143

<a name="v0.11.20"></a>
### v0.11.20 (2026-03-28)

#### Upgrade notes

* MSRV is now 1.85 ([#1130])

#### Features

* Add `Address::new_dangerous` ([#1107])

#### Misc

* Replace `chumsky` with `nom` for email address parsing ([#1099])
* Upgrade to Rust 2024 edition ([#1130])
* Upgrade `boring` and `tokio-boring` to v5 ([#1130])

[#1099]: https://github.com/lettre/lettre/pull/1099
[#1107]: https://github.com/lettre/lettre/pull/1107
[#1130]: https://github.com/lettre/lettre/pull/1130

<a name="v0.11.19"></a>
### v0.11.19 (2025-10-08)

#### Features

* Add raw header setter to `MessageBuilder` ([#1108])

#### Misc

* Fix README example ([#1114])
* Replace custom `static_assert!` macro with `std::assert!` ([#1112])

[#1108]: https://github.com/lettre/lettre/pull/1108
[#1112]: https://github.com/lettre/lettre/pull/1112
[#1114]: https://github.com/lettre/lettre/pull/1114

<a name="v0.11.18"></a>
### v0.11.18 (2025-07-28)

#### Features

* Allow inline attachments to be named ([#1101])

#### Misc

* Upgrade `socket2` to v0.6 ([#1098])

[#1098]: https://github.com/lettre/lettre/pull/1098
[#1101]: https://github.com/lettre/lettre/pull/1101

<a name="v0.11.17"></a>
### v0.11.17 (2025-06-06)

#### Features

* Add support for `rustls-platform-verifier` ([#1081])

#### Misc

* Change readme example to use `Mailbox::new` instead of string parsing ([#1090])
* Replace futures-util `Mutex` with std `Mutex` in `AsyncStubTransport` ([#1091])
* Avoid duplicate `abort_concurrent` implementation ([#1092])

[#1081]: https://github.com/lettre/lettre/pull/1081
[#1090]: https://github.com/lettre/lettre/pull/1090
[#1091]: https://github.com/lettre/lettre/pull/1091
[#1092]: https://github.com/lettre/lettre/pull/1092

<a name="v0.11.16"></a>
### v0.11.16 (2025-05-12)

#### Features

* Always implement `Clone` for `AsyncFileTransport` ([#1075])

#### Changes

* `Tls`, `CertificateStore`, `TlsParameters`, `TlsParametersBuilder`, `Certificate` and `Identity`
  are now marked as deprecated when no TLS backend is enabled. They will be properly feature gated
  in lettre v0.12 ([#1084])

#### Misc

* Gate `web-time` behind `cfg(target_arch = "wasm32")]` ([#1086])
* Add missing `#[doc(cfg(...))]` attributes ([#1086])
* Upgrade `webpki-roots` to v1 ([#1088])
* Cleanup internal `TlsParameters` and `(Async)NetworkStream` structures ([#1082])
* Feature gate internal `TransportBuilder::tls` to avoid recursive call site warnings ([#1083])
* Fix workaround for embedding cargo script in rustdoc output ([#1077])
* Fix `clippy::io_other_error` warnings ([#1078])
* Upgrade semver compatible dependencies ([#1076], [#1079], [#1080])

[#1075]: https://github.com/lettre/lettre/pull/1075
[#1076]: https://github.com/lettre/lettre/pull/1076
[#1077]: https://github.com/lettre/lettre/pull/1077
[#1078]: https://github.com/lettre/lettre/pull/1078
[#1079]: https://github.com/lettre/lettre/pull/1079
[#1080]: https://github.com/lettre/lettre/pull/1080
[#1082]: https://github.com/lettre/lettre/pull/1082
[#1083]: https://github.com/lettre/lettre/pull/1083
[#1084]: https://github.com/lettre/lettre/pull/1084
[#1086]: https://github.com/lettre/lettre/pull/1086
[#1088]: https://github.com/lettre/lettre/pull/1088

<a name="v0.11.15"></a>
### v0.11.15 (2025-03-10)

#### Upgrade notes

* MSRV is now 1.74 ([#1060])

#### Features

* Add controlled shutdown methods ([#1045], [#1068])

#### Misc

* Deny `unreachable_pub` lint ([#1058])
* Bump minimum supported `rustls` ([#1063])
* Bump minimum supported `serde` ([#1064])
* Upgrade semver compatible dependencies ([#1067])
* Upgrade `email-encoding` to v0.4 ([#1069])

[#1045]: https://github.com/lettre/lettre/pull/1045
[#1058]: https://github.com/lettre/lettre/pull/1058
[#1060]: https://github.com/lettre/lettre/pull/1060
[#1063]: https://github.com/lettre/lettre/pull/1063
[#1064]: https://github.com/lettre/lettre/pull/1064
[#1067]: https://github.com/lettre/lettre/pull/1067
[#1068]: https://github.com/lettre/lettre/pull/1068
[#1069]: https://github.com/lettre/lettre/pull/1069

<a name="v0.11.14"></a>
### v0.11.14 (2025-02-23)

This release deprecates the `rustls-tls`, `tokio1-rustls-tls` and `async-std1-rustls-tls`
features, which will be removed in lettre v0.12.

rustls users should start migrating to the `rustls`, `tokio1-rustls` and
`async-std1-rustls` features. Unlike the deprecated _*rustls-tls_ features,
which automatically enabled the `ring` and `webpki-roots` backends, the new
features do not. To complete the migration, users must either enable the
`aws-lc-rs` or the `ring` feature. Additionally, those who rely on `webpki-roots`
for TLS certificate verification must now explicitly enable its feature.
Users of `rustls-native-certs` do not need to enable `webpki-roots`.

Find out more about the new features via the [lettre rustls docs].

#### Features

* Make it possible to use different `rustls` crypto providers and TLS verifiers ([#1054])

#### Bug fixes

* Use the same `rustls` crypto provider everywhere ([#1055])

#### Misc

* Deprecate `AsyncNetworkStream` being public ([#1059])
* Upgrade `nom` to v8 ([#1048])
* Drop `rustls-pemfile` in favor of `rustls-pki-types` APIs ([#1050])
* Ban direct use of `std::time::SystemTime::now` via clippy ([#1043])
* Drop direct dependency on `rustls-pki-types` ([#1051])
* Remove artifact from `web-time` refactor ([#1049])
* Fix warnings with `rustls-native-certs` when `tracing` is disabled ([#1053])
* Bump license year ([#1057])
* Cleanup `Cargo.toml` style ([#1047])

[lettre rustls docs]: https://docs.rs/lettre/0.11.14/lettre/index.html#smtp-over-tls-via-the-rustls-crate
[#1043]: https://github.com/lettre/lettre/pull/1043
[#1047]: https://github.com/lettre/lettre/pull/1047
[#1048]: https://github.com/lettre/lettre/pull/1048
[#1049]: https://github.com/lettre/lettre/pull/1049
[#1050]: https://github.com/lettre/lettre/pull/1050
[#1051]: https://github.com/lettre/lettre/pull/1051
[#1053]: https://github.com/lettre/lettre/pull/1053
[#1054]: https://github.com/lettre/lettre/pull/1054
[#1055]: https://github.com/lettre/lettre/pull/1055
[#1057]: https://github.com/lettre/lettre/pull/1057
[#1059]: https://github.com/lettre/lettre/pull/1059

<a name="v0.11.13"></a>
### v0.11.13 (2025-02-17)

#### Features

* Add WASM support ([#1037], [#1042])
* Add method to get the TLS verify result with BoringSSL ([#1039])

#### Bug fixes

* Synchronous pool shutdowns being arbitrarily delayed ([#1041])

[#1037]: https://github.com/lettre/lettre/pull/1037
[#1039]: https://github.com/lettre/lettre/pull/1039
[#1041]: https://github.com/lettre/lettre/pull/1041
[#1042]: https://github.com/lettre/lettre/pull/1042

<a name="v0.11.12"></a>
### v0.11.12 (2025-02-02)

#### Misc

* Warn against manually configuring `port` and `tls` on SMTP transport builder ([#1014])
* Document variants of `Tls` enum ([#1015])
* Fix rustdoc warnings ([#1016])
* Add `ContentType::TEXT_PLAIN` to `Message` builder examples ([#1017])
* Document `SmtpTransport` and `AsyncSmtpTransport` ([#1018])
* Fix typo in transport builder `credentials` method ([#1019])
* Document required system dependencies for OpenSSL ([#1030])
* Improve docs for the `transport::smtp` module ([#1031])
* Improve docs for smtp transport builder `from_url` ([#1032])
* Replace `assert!` with `?` on `send` examples ([#1033])
* Warn on more pedantic clippy lints and fix them ([#1035], [#1036])

[#1014]: https://github.com/lettre/lettre/pull/1014
[#1015]: https://github.com/lettre/lettre/pull/1015
[#1016]: https://github.com/lettre/lettre/pull/1016
[#1017]: https://github.com/lettre/lettre/pull/1017
[#1018]: https://github.com/lettre/lettre/pull/1018
[#1019]: https://github.com/lettre/lettre/pull/1019
[#1030]: https://github.com/lettre/lettre/pull/1030
[#1031]: https://github.com/lettre/lettre/pull/1031
[#1032]: https://github.com/lettre/lettre/pull/1032
[#1033]: https://github.com/lettre/lettre/pull/1033
[#1035]: https://github.com/lettre/lettre/pull/1035
[#1036]: https://github.com/lettre/lettre/pull/1036

<a name="v0.11.11"></a>
### v0.11.11 (2024-12-05)

#### Upgrade notes

* MSRV is now 1.71 ([#1008])

#### Bug fixes

* Fix off-by-one error reaching the minimum number of configured pooled connections ([#1012])

#### Misc

* Fix clippy warnings ([#1009])
* Fix `-Zminimal-versions` build ([#1007])

[#1007]: https://github.com/lettre/lettre/pull/1007
[#1008]: https://github.com/lettre/lettre/pull/1008
[#1009]: https://github.com/lettre/lettre/pull/1009
[#1012]: https://github.com/lettre/lettre/pull/1012

<a name="v0.11.10"></a>
### v0.11.10 (2024-10-23)

#### Bug fixes

* Ignore disconnect errors when `pool` feature of SMTP transport is disabled ([#999])
* Use case insensitive comparisons for matching login challenge requests ([#1000])

[#999]: https://github.com/lettre/lettre/pull/999
[#1000]: https://github.com/lettre/lettre/pull/1000

<a name="v0.11.9"></a>
### v0.11.9 (2024-09-13)

#### Bug fixes

* Fix feature gate for `accept_invalid_hostnames` for rustls ([#988])
* Fix parsing `Mailbox` with trailing spaces ([#986])

#### Misc

* Bump `rustls-native-certs` to v0.8 ([#992])
* Make getting started example in readme complete ([#990])

[#988]: https://github.com/lettre/lettre/pull/988
[#986]: https://github.com/lettre/lettre/pull/986
[#990]: https://github.com/lettre/lettre/pull/990
[#992]: https://github.com/lettre/lettre/pull/992

<a name="v0.11.8"></a>
### v0.11.8 (2024-09-03)

#### Features

* Add mTLS support ([#974])
* Implement `accept_invalid_hostnames` for rustls ([#977])
* Provide certificate chain for peer certificates when using `rustls` or `boring-tls` ([#976])

#### Changes

* Make `HeaderName` comparisons via `PartialEq` case insensitive ([#980])

#### Misc

* Fix clippy warnings ([#979])
* Replace manual impl of `#[non_exhaustive]` for `InvalidHeaderName` ([#981])

[#974]: https://github.com/lettre/lettre/pull/974
[#976]: https://github.com/lettre/lettre/pull/976
[#977]: https://github.com/lettre/lettre/pull/977
[#980]: https://github.com/lettre/lettre/pull/980
[#981]: https://github.com/lettre/lettre/pull/981

<a name="v0.11.7"></a>
### v0.11.7 (2024-04-23)

#### Misc

* Bump `hostname` to v0.4 ([#956])
* Fix `tracing` message consistency ([#960])
* Bump minimum required `rustls` to v0.23.5 ([#958])
* Dropped use of `ref` syntax in the entire project ([#959])

[#956]: https://github.com/lettre/lettre/pull/956
[#958]: https://github.com/lettre/lettre/pull/958
[#959]: https://github.com/lettre/lettre/pull/959
[#960]: https://github.com/lettre/lettre/pull/960

<a name="v0.11.6"></a>
### v0.11.6 (2024-03-28)

#### Bug fixes

* Upgraded `email-encoding` to v0.3 - fixing multiple encoding bugs in the process ([#952])

#### Misc

* Updated copyright year in license ([#954])

[#952]: https://github.com/lettre/lettre/pull/952
[#954]: https://github.com/lettre/lettre/pull/954

<a name="v0.11.5"></a>
### v0.11.5 (2024-03-25)

#### Features

* Support SMTP SASL draft login challenge ([#911])
* Add conversion from SMTP response code to integer ([#941])

#### Misc

* Upgrade `rustls` to v0.23 ([#950])
* Bump `base64` to v0.22 ([#945])
* Fix typos in documentation ([#943], [#944])
* Add `Cargo.lock` ([#942])

[#911]: https://github.com/lettre/lettre/pull/911
[#941]: https://github.com/lettre/lettre/pull/941
[#942]: https://github.com/lettre/lettre/pull/942
[#943]: https://github.com/lettre/lettre/pull/943
[#944]: https://github.com/lettre/lettre/pull/944
[#945]: https://github.com/lettre/lettre/pull/945
[#950]: https://github.com/lettre/lettre/pull/950

<a name="v0.11.4"></a>
### v0.11.4 (2024-01-28)

#### Bug fixes

* Percent decode credentials in SMTP connect URL ([#932], [#934])
* Fix mimebody DKIM body-hash computation ([#923])

[#923]: https://github.com/lettre/lettre/pull/923
[#932]: https://github.com/lettre/lettre/pull/932
[#934]: https://github.com/lettre/lettre/pull/934

<a name="v0.11.3"></a>
### v0.11.3 (2024-01-02)

#### Features

* Derive `Clone` for `FileTransport` and `AsyncFileTransport` ([#924])
* Derive `Debug` for `SmtpTransport` ([#925])

#### Misc

* Upgrade `rustls` to v0.22 ([#921])
* Drop once_cell dependency in favor of OnceLock from std ([#928])

[#921]: https://github.com/lettre/lettre/pull/921
[#924]: https://github.com/lettre/lettre/pull/924
[#925]: https://github.com/lettre/lettre/pull/925
[#928]: https://github.com/lettre/lettre/pull/928

<a name="v0.11.2"></a>
### v0.11.2 (2023-11-23)

#### Upgrade notes

* MSRV is now 1.70 ([#916])

#### Misc

* Bump `idna` to v0.5 ([#918])
* Bump `boring` and `tokio-boring` to v4 ([#915])

[#915]: https://github.com/lettre/lettre/pull/915
[#916]: https://github.com/lettre/lettre/pull/916
[#918]: https://github.com/lettre/lettre/pull/918

<a name="v0.11.1"></a>
### v0.11.1 (2023-10-24)

#### Bug fixes

* Fix `webpki-roots` certificate store setup ([#909])

[#909]: https://github.com/lettre/lettre/pull/909

<a name="v0.11.0"></a>
### v0.11.0 (2023-10-15)

While this release technically contains breaking changes, we expect most projects
to be able to upgrade by only bumping the version in `Cargo.toml`.

#### Upgrade notes

* MSRV is now 1.65 ([#869] and [#881])
* `AddressError` is now marked as `#[non_exhaustive]` ([#839])

#### Features

* Improve mailbox parsing ([#839])
* Add construction of SMTP transport from URL ([#901])
* Add `From<Address>` implementation for `Mailbox` ([#879])

#### Misc

* Bump `socket2` to v0.5 ([#868])
* Bump `idna` to v0.4, `fastrand` to v2, `quoted_printable` to v0.5, `rsa` to v0.9 ([#882])
* Bump `webpki-roots` to v0.25 ([#884] and [#890])
* Bump `ed25519-dalek` to v2 fixing RUSTSEC-2022-0093 ([#896])
* Bump `boring`ssl crates to v3 ([#897])

[#839]: https://github.com/lettre/lettre/pull/839
[#868]: https://github.com/lettre/lettre/pull/868
[#869]: https://github.com/lettre/lettre/pull/869
[#879]: https://github.com/lettre/lettre/pull/879
[#881]: https://github.com/lettre/lettre/pull/881
[#882]: https://github.com/lettre/lettre/pull/882
[#884]: https://github.com/lettre/lettre/pull/884
[#890]: https://github.com/lettre/lettre/pull/890
[#896]: https://github.com/lettre/lettre/pull/896
[#897]: https://github.com/lettre/lettre/pull/897
[#901]: https://github.com/lettre/lettre/pull/901

<a name="v0.10.4"></a>
### v0.10.4 (2023-04-02)

#### Misc

* Bumped rustls to 0.21 and all related dependencies ([#867])

[#867]: https://github.com/lettre/lettre/pull/867

<a name="v0.10.3"></a>
### v0.10.3 (2023-02-20)

#### Announcements

It was found that what had been used until now as a basic lettre 0.10
`MessageBuilder::body` example failed to mention that for maximum
compatibility with various email clients a `Content-Type` header
should always be present in the message.

##### Before

```rust
Message::builder()
  // [...] some headers skipped for brevity
  .body(String::from("A plaintext or html body"))?
```

##### Patch

```diff
 Message::builder()
   // [...] some headers skipped for brevity
+  .header(ContentType::TEXT_PLAIN) // or `TEXT_HTML` if the body is html
   .body(String::from("A plaintext or html body"))?
```

#### Features

* Add support for rustls-native-certs when using rustls ([#843])

[#843]: https://github.com/lettre/lettre/pull/843

<a name="v0.10.2"></a>
### v0.10.2 (2023-01-29)

#### Upgrade notes

* MSRV is now 1.60 ([#828])

#### Features

* Allow providing a custom `tokio` stream for `AsyncSmtpTransport` ([#805])
* Return whole SMTP error message ([#821])

#### Bug fixes

* Mailbox displays wrongly when containing a comma and a non-ascii char in its name ([#827])
* Require `quoted_printable` ^0.4.6 in order to fix encoding of tabs and spaces at the end of line ([#837])

#### Misc

* Increase tracing ([#848])
* Bump `idna` to 0.3 ([#816])
* Update `base64` to 0.21 ([#840] and [#851])
* Update `rsa` to 0.8 ([#829] and [#852])

[#805]: https://github.com/lettre/lettre/pull/805
[#816]: https://github.com/lettre/lettre/pull/816
[#821]: https://github.com/lettre/lettre/pull/821
[#827]: https://github.com/lettre/lettre/pull/827
[#828]: https://github.com/lettre/lettre/pull/828
[#829]: https://github.com/lettre/lettre/pull/829
[#837]: https://github.com/lettre/lettre/pull/837
[#840]: https://github.com/lettre/lettre/pull/840
[#848]: https://github.com/lettre/lettre/pull/848
[#851]: https://github.com/lettre/lettre/pull/851
[#852]: https://github.com/lettre/lettre/pull/852

<a name="v0.10.1"></a>
### v0.10.1 (2022-07-20)

#### Features

* Add `boring-tls` support for `SmtpTransport` and `AsyncSmtpTransport`. The latter is only supported with the tokio runtime. ([#797]) ([#798])
* Make the minimum TLS version configurable. ([#799]) ([#800])

#### Bug Fixes

* Ensure connections are closed on abort. ([#801])
* Fix SMTP dot stuffing. ([#803])

[#797]: https://github.com/lettre/lettre/pull/797
[#798]: https://github.com/lettre/lettre/pull/798
[#799]: https://github.com/lettre/lettre/pull/799
[#800]: https://github.com/lettre/lettre/pull/800
[#801]: https://github.com/lettre/lettre/pull/801
[#803]: https://github.com/lettre/lettre/pull/803

<a name="v0.10.0"></a>
### v0.10.0 (2022-06-29)

#### Upgrade notes

Several breaking changes were made between 0.9 and 0.10, but changes should be straightforward:

* MSRV is now 1.56.0
* The `lettre_email` crate has been merged into `lettre`. To migrate, replace `lettre_email` with `lettre::message`
  and make sure to enable the `builder` feature (it's enabled by default).
* `SendableEmail` has been renamed to `Email` and `EmailBuilder::build()` produces it directly. To migrate,
  rename `SendableEmail` to `Email`.
* The `serde-impls` feature has been renamed to `serde`. To migrate, rename the feature.

#### Features

* Add `tokio` 1 support
* Add `rustls` support
* Add `async-std` support. NOTE: native-tls isn't supported when using async-std for the smtp transport.
* Allow enabling multiple SMTP authentication mechanisms
* Allow providing a custom message id
* Allow sending raw emails

#### Breaking Changes

* Merge `lettre_email` into `lettre`
* Merge `Email` and `SendableEmail` into `lettre::message::Email`
* SmtpTransport is now an high level SMTP client. It provides connection pooling and shortcuts for building clients using commonly desired values
* Refactor `TlsParameters` implementation to not expose the internal TLS library
* `FileTransport` writes emails into `.eml` instead of `.json`
* When the hostname feature is disabled or hostname cannot be fetched, `127.0.0.1` is used instead of `localhost` as EHLO parameter (for better RFC compliance and mail server compatibility)
* The `sendmail` and `file` transports aren't enabled by default anymore.
* The `new` method of `ClientId` is deprecated
* Rename `serde-impls` feature to `serde`
* The `SendmailTransport` now uses the `sendmail` command in current `PATH` by default instead of
  `/usr/bin/sendmail`.

#### Bug Fixes

* Fix argument injection in `SendmailTransport` (see [RUSTSEC-2020-0069](https://github.com/RustSec/advisory-db/blob/master/crates/lettre/RUSTSEC-2020-0069.md))
* Correctly encode header values containing non-ASCII characters
* Timeout bug causing infinite hang
* Fix doc tests in website
* Fix docs for `domain` field

#### Misc

* Improve documentation, examples and tests
* Replace `line-wrap`, `email`, `bufstream` with our own implementations
* Remove `bytes`
* Remove `time`
* Remove `fast_chemail`
* Update `base64` to 0.13
* Update `hostname` to 0.3
* Update to `nom` 6
* Replace `log` with `tracing`
* Move CI to GitHub Actions
* Use criterion for benchmarks

<a name="v0.9.2"></a>
### v0.9.2 (2019-06-11)

#### Bug Fixes

* **email:**
  * Fix compilation with Rust 1.36+ ([393ef8d](https://github.com/lettre/lettre/commit/393ef8dcd1b1c6a6119d0666d5f09b12f50f6b4b))

<a name="v0.9.1"></a>
### v0.9.1 (2019-05-05)

#### Features

* **email:**
  * Re-export mime crate ([a0c8fb9](https://github.com/lettre/lettre/commit/a0c8fb9))

<a name="v0.9.0"></a>
### v0.9.0 (2019-03-17)

#### Bug Fixes

* **email:**
  * Inserting 'from' from envelope into message headers ([058fa69](https://github.com/lettre/lettre/commit/058fa69))
  * Do not include Bcc addresses in headers ([ee31bbe](https://github.com/lettre/lettre/commit/ee31bbe))

* **transport:**
  * Write timeout is not set in smtp transport ([d71b560](https://github.com/lettre/lettre/commit/d71b560))
  * Client::read_response infinite loop ([72f3cd8](https://github.com/lettre/lettre/commit/72f3cd8))

#### Features

* **all:**
  * Update dependencies
  * Start using the failure crate for errors ([c10fe3d](https://github.com/lettre/lettre/commit/c10fe3d))

* **transport:**
  * Remove TLS 1.1 in accepted protocols by default (only allow TLS 1.2) ([4b48bdb](https://github.com/lettre/lettre/commit/4b48bdb))
  * Initial support for XOAUTH2 ([ed7c164](https://github.com/lettre/lettre/commit/ed7c164))
  * Remove support for CRAM-MD5 ([bc09aa2](https://github.com/lettre/lettre/commit/bc09aa2))
  * SMTP connection pool implementation with r2d2 ([434654e](https://github.com/lettre/lettre/commit/434654e))
  * Use md-5 and hmac instead of rust-crypto ([e7e0f34](https://github.com/lettre/lettre/commit/e7e0f34))
  * Gmail transport simple example ([a8d8e2a](https://github.com/lettre/lettre/commit/a8d8e2a))

* **email:**
  * Add In-Reply-To and References headers ([fc91bb6](https://github.com/lettre/lettre/commit/fc91bb6))
  * Remove non-chaining builder methods ([1baf8a9](https://github.com/lettre/lettre/commit/1baf8a9))

<a name="v0.8.2"></a>
### v0.8.2 (2018-05-03)


#### Bug Fixes

* **transport:**  Write timeout is not set in smtp transport ([cc3580a8](https://github.com/lettre/lettre/commit/cc3580a8942e11c2addf6677f05e16fb451c7ea0))

#### Style

* **all:**  Fix typos ([360c42ff](https://github.com/lettre/lettre/commit/360c42ffb8f706222eaad14e72619df1e4857814))

#### Features

* **all:**
  *  Add set -xe option to build scripts ([57bbabaa](https://github.com/lettre/lettre/commit/57bbabaa6a10cc1a4de6f379e25babfee7adf6ad))
  *  Move post-success scripts to separate files ([3177b58c](https://github.com/lettre/lettre/commit/3177b58c6d11ffae73c958713f6f0084173924e1))
  *  Add website upload to travis build script ([a5294df6](https://github.com/lettre/lettre/commit/a5294df63728e14e24eeb851bb4403abd6a7bd36))
  *  Add codecov upload in travis ([a03bfa00](https://github.com/lettre/lettre/commit/a03bfa008537b1d86ff789d0823e89ad5d99bd79))
  *  Update README to put useful links at the top ([1ebbe660](https://github.com/lettre/lettre/commit/1ebbe660f5e142712f702c02d5d1e45211763b42))
  *  Update badges in README and Cargo.toml ([f7ee5c42](https://github.com/lettre/lettre/commit/f7ee5c427ad71e4295f2f1d8e3e9e2dd850223e8))
  *  Move docs from hugo to gitbook ([27935e32](https://github.com/lettre/lettre/commit/27935e32ef097db8db004569f35cad1d6cd30eca))
* **transport:**  Use md-5 and hmac instead of rust-crypto ([0cf018a8](https://github.com/lettre/lettre/commit/0cf018a85e4ea1ad16c7216670da560cc915ec32))



<a name="v0.8.1"></a>
### v0.8.1 (2018-04-11)

#### Fix

* **all:**
  *  Replace skeptic by some custom rustdoc invocations ([81bad131](https://github.com/lettre/lettre/commit/81bad1317519d330c46ea02f2b7a266b97cc00dd))

#### Documentation

* **all:**
  *  Add changelog sections for style and docs ([b4d03ead](https://github.com/lettre/lettre/commit/b4d03ead8cce04e0c3d65a30e7a07acca9530f30))
  *  Use clog to generate changelogs ([8981a775](https://github.com/lettre/lettre/commit/8981a7758c89be69974ef204c4390744aea94e4f), closes [#233](https://github.com/lettre/lettre/issues/233))

#### Style

* **transport-smtp:**  Avoid useless empty format strings ([f3271715](https://github.com/lettre/lettre/commit/f3271715ecaf2793c9064462184867e4f22b0ead))



<a name="v0.8.0"></a>
### v0.8.0 (2018-03-31)

#### Added

* Support binary files as attachment
* Move doc to a dedicated website
* Add tests for the doc using skeptic
* Added a code of conduct
* Use hostname as `ClientId` when available

#### Changed

* Detail in SMTP Response is now an enum
* Use nom for parsing smtp responses
* `Envelope` was moved from `lettre_email` to `lettre`
* `EmailAddress::new()` now returns a `Result`
* `SendableEmail` replaces `from` and `to` by `envelope` that returns an `Envelope`
* `File` transport storage format has changed

#### Fixed

* Add missing "Bcc" headers when building the email
* Specify utf-8 charset for html
* Use parts for text and html methods to work with attachments

#### Removed

* `get_ehlo` and `reset` in SmtpTransport are now private

<a name="v0.7.0"></a>
### v0.7.0 (2017-10-08)

#### Added

* Allow validating server certificate
* Initial (incomplete) attachments support

#### Changed

* Split into the *lettre* and *lettre_email* crates
* A lot of small improvements
* Use *tls-native* instead of *openssl* in smtp transport

<a name="v0.6.2"></a>
### v0.6.2 (2017-02-18)

#### Changed

* Update env-logger crate to 0.4
* Update openssl crate to 0.9
* Update uuid crate to 0.4

<a name="v0.6.1"></a>
### v0.6.1 (2016-10-19)

#### Changes

* **documentation**
  * #91: Build separate docs for each release
  * #96: Add complete documentation information to README

#### Fixed

* #85: Use address-list for "To", "From" etc.
* #93: Force building tests before coverage computing

<a name="v0.6.0"></a>
### v0.6.0 (2016-05-05)

#### Changes

*  multipart support
*  add non-consuming methods for Email builders
* `add_header` does not return the builder anymore,
  for consistency with other methods. Use the `header`
  method instead
