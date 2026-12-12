use super::Error;
use serde::Serialize;
use std::io;

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
use std::mem::MaybeUninit;

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
use sonic_rs::{
    format::{CompactFormatter, Formatter},
    writer::WriteExt,
};

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
use super::sonic::compat::Compatible;

/// Error while serializing or sending a streamed JSON response part.
#[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
pub type ResponseWriteError = Error;

/// Error while serializing or sending a streamed JSON response part.
#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
#[derive(Debug, thiserror::Error)]
pub enum ResponseWriteError {
    /// The response reached its byte limit or the receiver closed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// The active JSON codec failed to serialize the response.
    #[error(transparent)]
    Encode(#[from] Error),
}

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
impl ResponseWriteError {
    /// Returns the I/O error kind, if the response failed during a write.
    pub fn io_error_kind(&self) -> Option<io::ErrorKind> {
        match self {
            Self::Io(error) => Some(error.kind()),
            Self::Encode(error) => error.io_error_kind(),
        }
    }
}

/// Wraps an I/O error from writing a JSON-RPC response.
#[doc(hidden)]
pub fn response_io_error(error: io::Error) -> ResponseWriteError {
    #[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
    return error.into();

    #[cfg(not(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64"))))]
    Error::io(error)
}

/// JSON writer that rejects writes past its output limit.
#[derive(Debug)]
pub struct BoundedWriter {
    max_len: usize,
    buf: Vec<u8>,
}

impl BoundedWriter {
    /// Creates a writer for at most `max_len` bytes, with an initial capacity hint.
    pub fn new(max_len: usize, capacity: usize) -> Self {
        Self { max_len, buf: Vec::with_capacity(capacity.min(max_len)) }
    }

    /// Serializes a value using the active codec, including legacy Serde raw fragments.
    pub fn write_json<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        #[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
            let max_len = self.max_len;
            let mut serializer =
                sonic_rs::Serializer::with_formatter(self, BoundedFormatter { max_len });
            Compatible(value).serialize(&mut serializer)
        }

        #[cfg(not(all(
            feature = "sonic-rs",
            any(target_arch = "aarch64", target_arch = "x86_64")
        )))]
        serde_json::to_writer(self, value)
    }

    /// Consumes the writer and returns the bytes written so far.
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    #[inline]
    fn check_len(&self, additional: usize) -> io::Result<()> {
        if additional > self.max_len - self.buf.len() {
            return Err(limit_exceeded())
        }
        Ok(())
    }
}

impl io::Write for &mut BoundedWriter {
    #[inline]
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.write_all(buf)?;
        Ok(buf.len())
    }

    #[inline]
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.check_len(buf.len())?;
        self.buf.extend_from_slice(buf);
        Ok(())
    }

    #[inline]
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Serializes a complete JSON value, including legacy Serde raw fragments.
pub fn to_compatible_string<T: Serialize + ?Sized>(value: &T) -> Result<String, Error> {
    let mut writer = BoundedWriter::new(usize::MAX, 128);
    writer.write_json(value)?;
    // SAFETY: the JSON codecs produce UTF-8, and raw fragments are themselves UTF-8 strings.
    Ok(unsafe { String::from_utf8_unchecked(writer.into_bytes()) })
}

#[cold]
fn limit_exceeded() -> io::Error {
    io::Error::new(io::ErrorKind::OutOfMemory, "Memory capacity exceeded")
}

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
impl WriteExt for &mut BoundedWriter {
    #[inline]
    fn reserve_with(&mut self, additional: usize) -> io::Result<&mut [MaybeUninit<u8>]> {
        self.buf.reserve(additional);
        Ok(&mut self.buf.spare_capacity_mut()[..additional])
    }

    #[inline]
    unsafe fn flush_len(&mut self, additional: usize) -> io::Result<()> {
        self.check_len(additional)?;
        let len = self.buf.len() + additional;
        // SAFETY: WriteExt requires the caller to initialize these bytes after reserving them.
        unsafe { self.buf.set_len(len) };
        Ok(())
    }
}

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
#[derive(Clone)]
struct BoundedFormatter {
    max_len: usize,
}

#[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
impl Formatter for BoundedFormatter {
    #[inline]
    fn write_string_fast<W: WriteExt + ?Sized>(
        &mut self,
        writer: &mut W,
        mut value: &str,
        quote: bool,
    ) -> io::Result<()> {
        // Sonic reserves worst-case escape space before writing. Limit that temporary reserve
        // so an oversized string cannot cause an allocation proportional to its input length.
        const CHUNK: usize = 4096;
        if value.len().saturating_add(2 * usize::from(quote)) > self.max_len {
            return Err(limit_exceeded())
        }
        if value.len() <= CHUNK {
            return CompactFormatter.write_string_fast(writer, value, quote)
        }
        if quote {
            writer.write_all(b"\"")?;
        }
        while !value.is_empty() {
            let (chunk, rest) = value.split_at(value.floor_char_boundary(CHUNK));
            CompactFormatter.write_string_fast(writer, chunk, false)?;
            value = rest;
        }
        if quote {
            writer.write_all(b"\"")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request_codec::{to_string, to_value};
    use serde_json::value::RawValue;
    use std::collections::BTreeMap;

    #[test]
    fn nested_raw_values_keep_their_wire_bytes_and_only_struct_tokens_are_remapped() {
        #[derive(Serialize)]
        struct Payload<'a> {
            raw: Option<Vec<Result<&'a RawValue, &'a str>>>,
            ordinary: BTreeMap<&'a str, &'a str>,
        }

        let raw = RawValue::from_string(r#"{"n":1e+03, "n":"\u0061"}"#.to_owned()).unwrap();
        let payload = Payload {
            raw: Some(vec![Ok(&raw)]),
            ordinary: BTreeMap::from([("$serde_json::private::RawValue", "ordinary key")]),
        };
        let expected = r#"{"raw":[{"Ok":{"n":1e+03, "n":"\u0061"}}],"ordinary":{"$serde_json::private::RawValue":"ordinary key"}}"#;
        assert_eq!(to_compatible_string(&payload).unwrap(), expected);

        let mut writer = BoundedWriter::new(expected.len() - 1, 0);
        assert_eq!(
            writer.write_json(&payload).unwrap_err().io_error_kind(),
            Some(io::ErrorKind::OutOfMemory),
        );
    }

    #[cfg(all(feature = "sonic-rs", any(target_arch = "aarch64", target_arch = "x86_64")))]
    #[test]
    fn sonic_native_raw_values_and_numbers_keep_their_wire_bytes() {
        let raw = sonic_rs::from_str::<sonic_rs::OwnedLazyValue>(
            r#"{"value":1e+03, "escaped":"\u0061"}"#,
        )
        .unwrap();
        let number = sonic_rs::from_str::<sonic_rs::RawNumber>("184467440737095516160001").unwrap();
        assert_eq!(
            to_compatible_string(&(raw, number)).unwrap(),
            r#"[{"value":1e+03, "escaped":"\u0061"},184467440737095516160001]"#,
        );
    }

    #[test]
    fn bounded_raw_reply_preserves_bytes_and_enforces_the_limit() {
        let json = format!(r#"{{"text":"{}", "count":1e+03}}"#, "x".repeat(64 * 1024));
        let raw = crate::request_codec::RawValue::from_string(json.clone()).unwrap();
        let reply = Some(raw);
        let mut writer = BoundedWriter::new(json.len(), 0);
        writer.write_json(&reply).unwrap();
        assert_eq!(writer.into_bytes(), json.as_bytes());

        let mut writer = BoundedWriter::new(json.len() - 1, 0);
        assert_eq!(
            writer.write_json(&reply).unwrap_err().io_error_kind(),
            Some(io::ErrorKind::OutOfMemory),
        );
        assert!(writer.into_bytes().is_empty());
    }

    #[test]
    fn dynamic_value_embeds_raw_json_from_dependencies() {
        let raw = RawValue::from_string(r#"{"logs":[1,"two"]}"#.into()).unwrap();
        let value = to_value(vec![raw]).unwrap();
        assert_eq!(to_string(&value).unwrap(), r#"[{"logs":[1,"two"]}]"#);
    }

    #[test]
    fn escaped_strings_fit_at_the_exact_limit() {
        let text = "a".repeat(4095) + "🦀" + &"\u{0000}\\\n\"".repeat(1050);
        let expected = serde_json::to_string(&text).unwrap();
        let mut writer = BoundedWriter::new(expected.len(), 0);
        writer.write_json(&text).unwrap();
        assert_eq!(writer.into_bytes(), expected.as_bytes());

        let mut writer = BoundedWriter::new(expected.len() - 1, 0);
        assert_eq!(
            writer.write_json(&text).unwrap_err().io_error_kind(),
            Some(io::ErrorKind::OutOfMemory),
        );
    }

    #[test]
    fn oversized_single_string_does_not_allocate_for_the_input_length() {
        let text = "a".repeat(256 * 1024);
        let mut writer = BoundedWriter::new(75, 0);
        assert_eq!(
            writer.write_json(&text).unwrap_err().io_error_kind(),
            Some(io::ErrorKind::OutOfMemory),
        );
        assert!(writer.buf.capacity() <= 75);
    }
}
