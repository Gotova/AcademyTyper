# Vendored crates

## embedded-tls 0.19.0

From crates.io (MIT OR Apache-2.0, see `embedded-tls/LICENSE`), used through `[patch.crates-io]` in
`firmware/Cargo.toml`. Only the library is copied (no tests). Three changes, all in
`src/der_certificate.rs` and marked "AcademyTyper":

- `MAX_SAN_DNS_NAMES` is 128 instead of 3. Only the first three host names of a certificate were
  kept, so a host further down the list failed the name check (outlook.office365.com is one of 20
  names in Microsoft's certificate).
- A host name longer than `HOSTNAME_MAXLEN` (64) is skipped instead of failing the whole
  certificate.
- A certificate may have 24 extensions instead of 12. iCloud's has 14 (four of them Apple's own),
  and with more than 12 the whole certificate failed to decode.

Drop the copy once a release of embedded-tls lifts these limits.
