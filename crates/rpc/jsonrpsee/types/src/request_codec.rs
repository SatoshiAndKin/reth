//! The JSON codec for RPC messages.

#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub use serde_json::{from_slice, from_str, value::RawValue, Deserializer, Error};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
mod sonic;

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub use sonic::{from_slice, from_str, Deserializer, Error, RawValue};

#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub use serde_json::{to_string, to_writer};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub use sonic_rs::{to_string, to_writer};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub(crate) use sonic::{decode_error_message, Sequence};

#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub(crate) fn decode_error_message(error: Error) -> String {
    error.to_string()
}

/// Borrows validated raw JSON in the format understood by the active serializer.
#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub fn borrow_raw(raw: &serde_json::value::RawValue) -> Result<sonic_rs::LazyValue<'_>, Error> {
    from_str(raw.get())
}

/// Borrows validated raw JSON in the format understood by the active serializer.
#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub fn borrow_raw(
    raw: &serde_json::value::RawValue,
) -> Result<&serde_json::value::RawValue, Error> {
    Ok(raw)
}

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
