//! The JSON codec for RPC messages.

#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub use serde_json::{from_slice, from_str, value::RawValue, Deserializer, Error};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
mod sonic;

mod bounded;

pub use bounded::{to_compatible_string, BoundedWriter};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub use sonic::{from_slice, from_str, Deserializer, Error, RawValue};

#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub use serde_json::{to_string, to_writer};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub use sonic_rs::{to_string, to_writer};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub(crate) use sonic::{decode_error_message, Sequence, SequencePosition};

#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub(crate) fn decode_error_message(error: Error) -> String {
    error.to_string()
}

/// Encodes a value using the active codec and exposes it through the legacy raw-value API.
#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub fn to_json_raw_value<T: serde::Serialize + ?Sized>(
    value: &T,
) -> Result<Box<serde_json::value::RawValue>, serde_json::Error> {
    serde_json::value::RawValue::from_string(to_compatible_string(value)?)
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
