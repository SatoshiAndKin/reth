//! The JSON codec for RPC messages.

#[cfg(all(feature = "sonic-rs", not(any(target_arch = "aarch64", target_arch = "x86_64"))))]
compile_error!("the sonic-rs feature requires x86-64 or AArch64");

#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub use serde_json::{from_slice, from_str, value::RawValue, Deserializer, Error};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
mod sonic;

mod bounded;

pub use bounded::{response_io_error, to_compatible_string, BoundedWriter, ResponseWriteError};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub use sonic::{decode_error_message, from_slice, from_str, Deserializer, Error, RawValue};

#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub use serde_json::{to_string, to_value, to_writer, Value as JsonValue};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub use sonic_rs::{to_string, to_writer, Value as JsonValue};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub(crate) use sonic::{Sequence, SequencePosition};

/// Formats a decoder error for an RPC error response.
#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub fn decode_error_message(error: Error) -> String {
    error.to_string()
}

/// Converts a serializable value to a JSON value, including raw JSON from dependencies.
#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub fn to_value<T: serde::Serialize>(value: T) -> Result<JsonValue, Error> {
    from_str(&to_compatible_string(&value)?)
}

/// Encodes a value as raw JSON using the active codec.
#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub fn to_json_raw_value<T: serde::Serialize + ?Sized>(value: &T) -> Result<Box<RawValue>, Error> {
    RawValue::from_string(to_compatible_string(value)?)
}

#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub use serde_json::value::to_raw_value as to_json_raw_value;

/// A raw JSON value decoded from the request. Escaped string values can be owned.
#[derive(Debug)]
pub struct RawRequestValue<'a>(pub std::borrow::Cow<'a, RawValue>);

impl<'de: 'a, 'a> serde::Deserialize<'de> for RawRequestValue<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
        return sonic::deserialize_raw(deserializer).map(Self);

        #[cfg(not(all(
            feature = "sonic-rs",
            any(target_arch = "aarch64", target_arch = "x86_64")
        )))]
        <&RawValue>::deserialize(deserializer).map(|raw| Self(std::borrow::Cow::Borrowed(raw)))
    }
}
