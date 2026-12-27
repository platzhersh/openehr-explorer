# Patched zbus 5.19.0

The crates.io release of [zbus](https://crates.io/crates/zbus) 5.19.0 (MIT, see `LICENSE`),
with the fix for [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724)
backported. The advisory is only fixed in 6.9.0, and the Tauri plugins and keyring still
require zbus 5.

## Changes

- `src/message/fields.rs`, `src/message/field_code.rs`: header fields with unknown codes are
  ignored instead of failing the message. Code 0 is still an error.
- `src/message/header.rs`: unknown header flags are ignored.
- `Cargo.toml`: examples, tests, benches and dev-dependencies removed.

`src-tauri/tests/dbus_unknown_header.rs` fails if this copy stops being used.

## When to remove

Delete this directory, the `[patch.crates-io]` entry, the test and the `zbus` dev-dependency
once nothing in `Cargo.lock` needs zbus 5.
