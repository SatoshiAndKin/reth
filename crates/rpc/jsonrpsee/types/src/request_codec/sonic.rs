//! Borrowed raw JSON for Sonic requests.
//! Adapted from the MIT/Apache-2.0 [SatoshiAndKin Alloy request codec].
//!
//! [SatoshiAndKin Alloy request codec]: https://github.com/SatoshiAndKin/alloy/blob/add32c6a24d69a62110817613b290b931f9d3d74/crates/json-rpc/src/codec/sonic.rs

use serde::{Deserialize, Serialize};
use sonic_rs::LazyValue;
use std::{borrow::Cow, fmt};

pub use sonic_rs::{from_str, Deserializer, Error};

/// Decodes a complete request and validates UTF-8 before borrowing any raw fields.
pub fn from_slice<'a, T: Deserialize<'a>>(data: &'a [u8]) -> Result<T, Error> {
    from_str(std::str::from_utf8(data).map_err(serde::de::Error::custom)?)
}

pub(crate) fn decode_error_message(error: Error) -> String {
    let mut message = error.to_string();
    // Keep the diagnostic on one line. Sonic appends the input excerpt after the location.
    if let Some(excerpt) = message.find("\n\n\t") {
        message.truncate(excerpt);
    }
    message
}

/// JSON text for a single value.
///
/// Sonic's borrowed lazy value captures the exact input text. The transparent view supports both
/// borrowed and boxed values and lets transports forward existing JSON bytes directly.
#[repr(transparent)]
pub struct RawValue(str);

impl RawValue {
    /// Returns the JSON text.
    pub const fn get(&self) -> &str {
        &self.0
    }

    /// Validates a single JSON value and takes ownership of its text.
    pub fn from_string(json: String) -> Result<Box<Self>, sonic_rs::Error> {
        let raw: LazyValue<'_> = sonic_rs::from_str(&json)?;
        if raw.as_raw_str().len() == json.len() {
            Ok(Self::boxed(json.into_boxed_str()))
        } else {
            Ok(Self::boxed(raw.as_raw_str().into()))
        }
    }

    const fn borrowed(json: &str) -> &Self {
        // SAFETY: RawValue is a transparent view of str with the same metadata.
        unsafe { &*(std::ptr::from_ref(json) as *const Self) }
    }

    fn boxed(json: Box<str>) -> Box<Self> {
        // SAFETY: RawValue is transparent over str. Box uses the same layout and metadata.
        unsafe { Box::from_raw(Box::into_raw(json) as *mut Self) }
    }
}

impl AsRef<Self> for RawValue {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl ToOwned for RawValue {
    type Owned = Box<Self>;

    fn to_owned(&self) -> Self::Owned {
        Self::boxed(self.get().into())
    }
}

impl Clone for Box<RawValue> {
    fn clone(&self) -> Self {
        (**self).to_owned()
    }
}

impl fmt::Debug for RawValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("RawValue").field(&self.get()).finish()
    }
}

impl fmt::Display for RawValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.get())
    }
}

impl Serialize for RawValue {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        let raw: LazyValue<'_> =
            sonic_rs::from_str(self.get()).map_err(serde::ser::Error::custom)?;
        raw.serialize(serializer)
    }
}

pub(super) fn deserialize_raw<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Cow<'de, RawValue>, D::Error> {
    let raw = LazyValue::deserialize(deserializer)?;
    Ok(match raw.as_raw_cow() {
        Cow::Borrowed(text) => Cow::Borrowed(RawValue::borrowed(text)),
        Cow::Owned(text) => Cow::Owned(RawValue::boxed(text.into_boxed_str())),
    })
}
