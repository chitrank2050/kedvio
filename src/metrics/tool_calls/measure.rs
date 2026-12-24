//! Measures a tool response while it is parsed. Keeping the parsed response instead can take
//! ninety times the size of a payload made of many small values.

use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::io::Write;

/// What is needed from one JSON value.
#[derive(Default)]
pub(super) struct Measure {
    /// Bytes of text the value adds to the conversation: a bare string, `text` in MCP text
    /// blocks, `resource.text` in embedded resources, or the serialized size of a structured
    /// result without content blocks. Image, audio and binary blocks count as zero: their size
    /// in tokens is not their encoded length.
    pub text_bytes: u64,
    /// Whether the value is an MCP result flagged with `isError` (`is_error` in some clients).
    pub reported_error: bool,
    /// Size as compact JSON.
    encoded: u64,
    /// Length, when the value is a string.
    string: Option<u64>,
    /// Length of the `text` field, when that is a string.
    text_field: Option<u64>,
    is_true: bool,
}

impl Measure {
    fn scalar(value: impl serde::Serialize) -> Self {
        let encoded = encoded(value);
        Self {
            text_bytes: encoded,
            encoded,
            ..Self::default()
        }
    }
}

fn encoded(value: impl serde::Serialize) -> u64 {
    struct Counter(u64);
    impl Write for Counter {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 += bytes.len() as u64;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut counter = Counter(0);
    serde_json::to_writer(&mut counter, &value).map_or(0, |()| counter.0)
}

impl<'de> Deserialize<'de> for Measure {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(MeasureVisitor)
    }
}

struct MeasureVisitor;

impl<'de> Visitor<'de> for MeasureVisitor {
    type Value = Measure;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Measure, E> {
        Ok(Measure {
            encoded: 4,
            ..Measure::default()
        })
    }

    fn visit_bool<E>(self, value: bool) -> Result<Measure, E> {
        Ok(Measure {
            is_true: value,
            ..Measure::scalar(value)
        })
    }

    fn visit_u64<E>(self, value: u64) -> Result<Measure, E> {
        Ok(Measure::scalar(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Measure, E> {
        Ok(Measure::scalar(value))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Measure, E> {
        Ok(Measure::scalar(value))
    }

    fn visit_str<E>(self, value: &str) -> Result<Measure, E> {
        let length = value.len() as u64;
        Ok(Measure {
            text_bytes: length,
            encoded: encoded(value),
            string: Some(length),
            ..Measure::default()
        })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Measure, A::Error> {
        let mut result = Measure::default();
        let mut count: u64 = 0;
        while let Some(item) = items.next_element::<Measure>()? {
            result.text_bytes += item.text_bytes;
            result.encoded += item.encoded;
            count += 1;
        }
        // Brackets, and a comma between items.
        result.encoded += 2 + count.saturating_sub(1);
        Ok(result)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Measure, A::Error> {
        let mut result = Measure::default();
        let mut count: u64 = 0;
        let (mut content, mut resource, mut has_type) = (None, None, false);
        let (mut camel_error, mut snake_error) = (None, None);
        while let Some(key) = fields.next_key::<String>()? {
            let value: Measure = fields.next_value()?;
            // The key, a colon and the value.
            result.encoded += encoded(&key) + 1 + value.encoded;
            count += 1;
            match key.as_str() {
                "text" => result.text_field = value.string,
                "content" => content = Some(value.text_bytes),
                "resource" => resource = Some(value.text_field.unwrap_or(0)),
                "type" => has_type = true,
                "isError" => camel_error = Some(value.is_true),
                "is_error" => snake_error = Some(value.is_true),
                _ => {}
            }
        }
        result.encoded += 2 + count.saturating_sub(1);
        result.reported_error = camel_error.or(snake_error).unwrap_or(false);
        // A content block of another kind, such as an image, audio or a resource link, adds none.
        result.text_bytes = result
            .text_field
            .or(content)
            .or(resource)
            .unwrap_or(if has_type { 0 } else { result.encoded });
        Ok(result)
    }
}

/// The fields of a hook payload that are used. The rest, such as the tool's input, is skipped.
#[derive(Default)]
pub(super) struct Call {
    pub hook_event_name: Option<String>,
    pub tool_name: Option<String>,
    pub tool_response: Option<Measure>,
    pub duration_ms: Option<u64>,
}

impl<'de> Deserialize<'de> for Call {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(CallVisitor)
    }
}

struct CallVisitor;

impl<'de> Visitor<'de> for CallVisitor {
    type Value = Call;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a hook payload")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Call, A::Error> {
        let mut call = Call::default();
        while let Some(key) = fields.next_key::<String>()? {
            match key.as_str() {
                "hook_event_name" => call.hook_event_name = fields.next_value()?,
                "tool_name" => call.tool_name = fields.next_value()?,
                "tool_response" => call.tool_response = Some(fields.next_value()?),
                "duration_ms" => {
                    call.duration_ms = fields.next_value::<serde_json::Value>()?.as_u64();
                }
                _ => {
                    fields.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(call)
    }
}
