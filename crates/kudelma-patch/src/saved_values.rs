//! Reads and writes a table of [`SavedValue`]s: a number as a number, and a
//! choice as its name in quotes.

use kudelma_core::SavedValue;
use serde::de::{Deserialize, Deserializer, Error, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};
use std::collections::BTreeMap;
use std::fmt;

/// One value of the table as the file writes it.
struct Entry(SavedValue);

impl Serialize for Entry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        write(&self.0, serializer)
    }
}

/// Writes one value.
fn write<S: Serializer>(value: &SavedValue, serializer: S) -> Result<S::Ok, S::Error> {
    match value {
        SavedValue::Number(number) => serializer.serialize_f32(*number),
        SavedValue::Choice(name) => serializer.serialize_str(name),
    }
}

impl<'de> Deserialize<'de> for Entry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Value).map(Self)
    }
}

/// Takes a number or a string.
struct Value;

impl Visitor<'_> for Value {
    type Value = SavedValue;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a number, or the name of a choice in quotes")
    }

    fn visit_f32<E: Error>(self, value: f32) -> Result<SavedValue, E> {
        Ok(SavedValue::Number(value))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<SavedValue, E> {
        Ok(SavedValue::Number(value as f32))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<SavedValue, E> {
        Ok(SavedValue::Number(value as f32))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<SavedValue, E> {
        Ok(SavedValue::Number(value as f32))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<SavedValue, E> {
        Ok(SavedValue::from(value))
    }
}

/// Writes the table.
pub fn serialize<S: Serializer>(values: &BTreeMap<String, SavedValue>, serializer: S) -> Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(Some(values.len()))?;
    for (name, value) in values {
        map.serialize_entry(name, &Entry(value.clone()))?;
    }
    map.end()
}

/// Reads the table.
pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, SavedValue>, D::Error> {
    let entries: BTreeMap<String, Entry> = BTreeMap::deserialize(deserializer)?;
    Ok(entries.into_iter().map(|(name, value)| (name, value.0)).collect())
}

#[cfg(test)]
mod tests;
