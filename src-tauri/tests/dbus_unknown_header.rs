//! Regression test for RUSTSEC-2026-0724, fixed by the patched zbus in `vendor/zbus`.
//! The D-Bus specification asks unknown header fields and flags to be ignored.
#![cfg(target_os = "linux")]

use zbus::zvariant::{serialized::Context, serialized::Data, LE};

/// A little-endian method call: `Path = "/a"`, `Member = "M"`, plus one extra header field.
fn method_call(flags: u8, extra_code: u8) -> zbus::Result<zbus::Message> {
    #[rustfmt::skip]
    let bytes = vec![
        // endian, type, flags, version, body length, serial, length of the field array
        b'l', 1, flags, 1, 0, 0, 0, 0, 1, 0, 0, 0, 37, 0, 0, 0,
        // Path, then padding to the next 8-byte boundary
        1, 1, b'o', 0, 2, 0, 0, 0, b'/', b'a', 0, 0, 0, 0, 0, 0,
        // Member
        3, 1, b's', 0, 1, 0, 0, 0, b'M', 0, 0, 0, 0, 0, 0, 0,
        // the extra field (a byte variant), then padding before the body
        extra_code, 1, b'y', 0, 7, 0, 0, 0,
    ];
    let data = Data::new(bytes, Context::new_dbus(LE, 0));
    // SAFETY: the bytes are a D-Bus encoded message, which is what is being parsed.
    unsafe { zbus::Message::from_bytes(data) }
}

#[test]
fn ignores_unknown_header_fields() {
    let message = method_call(0, 200).expect("an unknown field must be skipped");
    assert_eq!(message.header().member().map(|m| m.as_str()), Some("M"));
}

#[test]
fn ignores_unknown_header_flags() {
    method_call(0x80, 200).expect("an unknown flag must be ignored");
}

#[test]
fn still_rejects_field_code_zero() {
    assert!(method_call(0, 0).is_err());
}
