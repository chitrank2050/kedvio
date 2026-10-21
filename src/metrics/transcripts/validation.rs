//! Validate ignored subtrees without retaining their values.
use super::native::Invalid;
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use std::{collections::HashSet, fmt};

struct Check(usize);
impl<'de> DeserializeSeed<'de> for Check {
    type Value = ();
    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for Check {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bounded JSON")
    }
    fn visit_bool<E: de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E: de::Error>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<(), A::Error> {
        if self.0 >= 64 {
            return Err(de::Error::custom("depth"));
        }
        while a.next_element_seed(Check(self.0 + 1))?.is_some() {}
        Ok(())
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<(), A::Error> {
        if self.0 >= 64 {
            return Err(de::Error::custom("depth"));
        }
        let mut keys = HashSet::new();
        while let Some(key) = a.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(de::Error::custom("duplicate"));
            }
            a.next_value_seed(Check(self.0 + 1))?;
        }
        Ok(())
    }
}

pub(super) fn validate(line: &[u8]) -> Result<(), Invalid> {
    validate_sized(line, 1024 * 1024)
}
pub(super) fn validate_sized(line: &[u8], limit: usize) -> Result<(), Invalid> {
    if line.len() > limit {
        return Err(Invalid);
    }
    // Lexically bound every subtree, including those later skipped by derive.
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for &b in line {
        if quoted {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                quoted = false;
            }
        } else {
            match b {
                b'"' => quoted = true,
                b'[' | b'{' => {
                    depth += 1;
                    if depth > 64 {
                        return Err(Invalid);
                    }
                }
                b']' | b'}' => {
                    depth = depth.checked_sub(1).ok_or(Invalid)?;
                }
                _ => {}
            }
        }
    }
    let mut d = serde_json::Deserializer::from_slice(line);
    // The explicit bound is stricter than serde_json's default recursion limit.
    Check(0).deserialize(&mut d).map_err(|_| Invalid)?;
    d.end().map_err(|_| Invalid)
}
