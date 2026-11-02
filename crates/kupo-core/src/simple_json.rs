use anyhow::{anyhow, bail, Context, Result};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read, Write};
use std::path::Path;

/// Binary tags matching `SimpleJSON.JSONBinaryTag` in Memoria (`JSONBinaryTag.cs`).
/// Note: Memoria writes these tags as 4-byte `Int32` in `JSONNode.Serialize` / `Deserialize`!
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonBinaryTag {
    Array = 1,
    Class = 2,
    Value = 3,
    IntValue = 4,
    DoubleValue = 5,
    BoolValue = 6,
    FloatValue = 7,
}

impl TryFrom<i32> for JsonBinaryTag {
    type Error = anyhow::Error;

    fn try_from(value: i32) -> Result<Self> {
        match value {
            1 => Ok(Self::Array),
            2 => Ok(Self::Class),
            3 => Ok(Self::Value),
            4 => Ok(Self::IntValue),
            5 => Ok(Self::DoubleValue),
            6 => Ok(Self::BoolValue),
            7 => Ok(Self::FloatValue),
            other => bail!("Unknown SimpleJSON binary tag: {}", other),
        }
    }
}

/// Represents a node in Memoria's binary `SimpleJSON` tree (`SavedData_ww_Memoria_*.dat`).
/// Preserves the exact binary tag on load so unmodified nodes round-trip byte-for-byte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SimpleJsonNode {
    Array(Vec<SimpleJsonNode>),
    Class(IndexMap<String, SimpleJsonNode>),
    Value(String),
    IntValue(i32),
    DoubleValue(f64),
    BoolValue(bool),
    FloatValue(f32),
}

impl SimpleJsonNode {
    /// Load a binary SimpleJSON tree from a file on disk (`JSONNode.LoadFromFile`).
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self> {
        let bytes = std::fs::read(path.as_ref())
            .with_context(|| format!("Failed to read Memoria save file {:?}", path.as_ref()))?;
        Self::from_bytes(&bytes)
    }

    /// Save a binary SimpleJSON tree to a file on disk (`JSONNode.SaveToFile`).
    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Result<()> {
        let bytes = self.to_bytes()?;
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path.as_ref(), &bytes)
            .with_context(|| format!("Failed to write Memoria save file {:?}", path.as_ref()))?;
        Ok(())
    }

    /// Deserialize from raw bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let mut cursor = Cursor::new(bytes);
        Self::deserialize(&mut cursor)
    }

    /// Serialize to raw bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut buf = Vec::new();
        self.serialize(&mut buf)?;
        Ok(buf)
    }

    pub fn deserialize<R: Read>(reader: &mut R) -> Result<Self> {
        let tag_raw = read_i32_le(reader)?;
        let tag = JsonBinaryTag::try_from(tag_raw)?;
        match tag {
            JsonBinaryTag::Array => {
                let count = read_i32_le(reader)?;
                if count < 0 {
                    bail!("Negative SimpleJSON array length: {}", count);
                }
                let mut items = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    items.push(Self::deserialize(reader)?);
                }
                Ok(Self::Array(items))
            }
            JsonBinaryTag::Class => {
                let count = read_i32_le(reader)?;
                if count < 0 {
                    bail!("Negative SimpleJSON class field count: {}", count);
                }
                let mut map = IndexMap::with_capacity(count as usize);
                for _ in 0..count {
                    let key = read_7bit_string(reader)?;
                    let val = Self::deserialize(reader)?;
                    map.insert(key, val);
                }
                Ok(Self::Class(map))
            }
            JsonBinaryTag::Value => {
                let s = read_7bit_string(reader)?;
                Ok(Self::Value(s))
            }
            JsonBinaryTag::IntValue => {
                let v = read_i32_le(reader)?;
                Ok(Self::IntValue(v))
            }
            JsonBinaryTag::DoubleValue => {
                let v = read_f64_le(reader)?;
                Ok(Self::DoubleValue(v))
            }
            JsonBinaryTag::BoolValue => {
                let mut b = [0u8; 1];
                reader.read_exact(&mut b)?;
                Ok(Self::BoolValue(b[0] != 0))
            }
            JsonBinaryTag::FloatValue => {
                let v = read_f32_le(reader)?;
                Ok(Self::FloatValue(v))
            }
        }
    }

    pub fn serialize<W: Write>(&self, writer: &mut W) -> Result<()> {
        match self {
            Self::Array(items) => {
                write_i32_le(writer, JsonBinaryTag::Array as i32)?;
                write_i32_le(writer, items.len() as i32)?;
                for item in items {
                    item.serialize(writer)?;
                }
            }
            Self::Class(map) => {
                write_i32_le(writer, JsonBinaryTag::Class as i32)?;
                write_i32_le(writer, map.len() as i32)?;
                for (k, v) in map {
                    write_7bit_string(writer, k)?;
                    v.serialize(writer)?;
                }
            }
            Self::Value(s) => {
                write_i32_le(writer, JsonBinaryTag::Value as i32)?;
                write_7bit_string(writer, s)?;
            }
            Self::IntValue(v) => {
                write_i32_le(writer, JsonBinaryTag::IntValue as i32)?;
                write_i32_le(writer, *v)?;
            }
            Self::DoubleValue(v) => {
                write_i32_le(writer, JsonBinaryTag::DoubleValue as i32)?;
                write_f64_le(writer, *v)?;
            }
            Self::BoolValue(v) => {
                write_i32_le(writer, JsonBinaryTag::BoolValue as i32)?;
                writer.write_all(&[if *v { 1u8 } else { 0u8 }])?;
            }
            Self::FloatValue(v) => {
                write_i32_le(writer, JsonBinaryTag::FloatValue as i32)?;
                write_f32_le(writer, *v)?;
            }
        }
        Ok(())
    }

    /// Constructs a leaf node using C#'s `JSONData.Serialize` type inference rules:
    /// In Memoria's `JsonParser.cs`, values are added as strings (e.g. `p.level.ToString()`),
    /// and `JSONData.Serialize` checks if the string matches `AsInt`, `AsFloat`, `AsDouble`, or `AsBool`.
    pub fn from_csharp_string(s: impl Into<String>) -> Self {
        let s = s.into();
        if let Ok(v) = s.parse::<i32>() {
            if v.to_string() == s {
                return Self::IntValue(v);
            }
        }
        if s == "True" || s == "true" {
            return Self::BoolValue(true);
        }
        if s == "False" || s == "false" {
            return Self::BoolValue(false);
        }
        Self::Value(s)
    }

    /// Returns the string representation of a leaf value, matching `JSONNode.Value` in C#.
    pub fn as_value_string(&self) -> Option<String> {
        match self {
            Self::Value(s) => Some(s.clone()),
            Self::IntValue(v) => Some(v.to_string()),
            Self::DoubleValue(v) => Some(v.to_string()),
            Self::BoolValue(v) => Some(if *v { "True" } else { "False" }.to_string()),
            Self::FloatValue(v) => Some(v.to_string()),
            _ => None,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::IntValue(v) => Some(*v),
            Self::FloatValue(v) => Some(*v as i32),
            Self::DoubleValue(v) => Some(*v as i32),
            Self::Value(s) => s.parse::<i32>().ok().or_else(|| s.parse::<f64>().ok().map(|f| f as i32)),
            _ => None,
        }
    }

    pub fn as_u32(&self) -> Option<u32> {
        match self {
            Self::IntValue(v) => Some(*v as u32),
            Self::FloatValue(v) => Some(*v as u32),
            Self::DoubleValue(v) => Some(*v as u32),
            Self::Value(s) => s
                .parse::<u32>()
                .ok()
                .or_else(|| s.parse::<i64>().ok().map(|i| i as u32))
                .or_else(|| s.parse::<f64>().ok().map(|f| f as u32)),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Self::IntValue(v) => Some(*v as u64),
            Self::FloatValue(v) => Some(*v as u64),
            Self::DoubleValue(v) => Some(*v as u64),
            Self::Value(s) => s
                .parse::<u64>()
                .ok()
                .or_else(|| s.parse::<i64>().ok().map(|i| i as u64))
                .or_else(|| s.parse::<f64>().ok().map(|f| f as u64)),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::DoubleValue(v) => Some(*v),
            Self::FloatValue(v) => Some(*v as f64),
            Self::IntValue(v) => Some(*v as f64),
            Self::Value(s) => s.parse::<f64>().ok(),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::BoolValue(v) => Some(*v),
            Self::IntValue(v) => Some(*v != 0),
            Self::Value(s) => match s.to_ascii_lowercase().as_str() {
                "true" | "1" => Some(true),
                "false" | "0" | "" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn as_class(&self) -> Option<&IndexMap<String, SimpleJsonNode>> {
        if let Self::Class(map) = self {
            Some(map)
        } else {
            None
        }
    }

    pub fn as_class_mut(&mut self) -> Option<&mut IndexMap<String, SimpleJsonNode>> {
        if let Self::Class(map) = self {
            Some(map)
        } else {
            None
        }
    }

    pub fn as_array(&self) -> Option<&Vec<SimpleJsonNode>> {
        if let Self::Array(arr) = self {
            Some(arr)
        } else {
            None
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<SimpleJsonNode>> {
        if let Self::Array(arr) = self {
            Some(arr)
        } else {
            None
        }
    }

    pub fn get(&self, key: &str) -> Option<&SimpleJsonNode> {
        self.as_class()?.get(key)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut SimpleJsonNode> {
        self.as_class_mut()?.get_mut(key)
    }

    /// Updates a leaf node in-place while preserving its existing binary tag type if compatible.
    pub fn set_scalar_preserving_tag(&mut self, new_str: String) {
        match self {
            Self::IntValue(v) => {
                if let Ok(parsed) = new_str.parse::<i32>() {
                    *v = parsed;
                } else {
                    *self = Self::from_csharp_string(new_str);
                }
            }
            Self::FloatValue(v) => {
                if let Ok(parsed) = new_str.parse::<f32>() {
                    *v = parsed;
                } else {
                    *self = Self::from_csharp_string(new_str);
                }
            }
            Self::DoubleValue(v) => {
                if let Ok(parsed) = new_str.parse::<f64>() {
                    *v = parsed;
                } else {
                    *self = Self::from_csharp_string(new_str);
                }
            }
            Self::BoolValue(v) => {
                if let Ok(parsed) = new_str.to_ascii_lowercase().parse::<bool>() {
                    *v = parsed;
                } else {
                    *self = Self::from_csharp_string(new_str);
                }
            }
            Self::Value(s) => {
                *s = new_str;
            }
            _ => {
                *self = Self::from_csharp_string(new_str);
            }
        }
    }
}

fn read_i32_le<R: Read>(reader: &mut R) -> Result<i32> {
    let mut buf = [0u8; 4];
    reader.read_exact(&mut buf)?;
    Ok(i32::from_le_bytes(buf))
}

fn read_f32_le<R: Read>(reader: &mut R) -> Result<f32> {
    let mut buf = [0u8; 4];
    reader.read_exact(&mut buf)?;
    Ok(f32::from_le_bytes(buf))
}

fn read_f64_le<R: Read>(reader: &mut R) -> Result<f64> {
    let mut buf = [0u8; 8];
    reader.read_exact(&mut buf)?;
    Ok(f64::from_le_bytes(buf))
}

fn write_i32_le<W: Write>(writer: &mut W, val: i32) -> Result<()> {
    writer.write_all(&val.to_le_bytes())?;
    Ok(())
}

fn write_f32_le<W: Write>(writer: &mut W, val: f32) -> Result<()> {
    writer.write_all(&val.to_le_bytes())?;
    Ok(())
}

fn write_f64_le<W: Write>(writer: &mut W, val: f64) -> Result<()> {
    writer.write_all(&val.to_le_bytes())?;
    Ok(())
}

/// Reads a .NET `BinaryReader.ReadString()` (7-bit encoded byte length prefix + UTF-8 bytes).
pub fn read_7bit_string<R: Read>(reader: &mut R) -> Result<String> {
    let mut len: usize = 0;
    let mut shift: u32 = 0;
    loop {
        if shift >= 35 {
            bail!("Invalid 7-bit encoded int in SimpleJSON stream");
        }
        let mut b = [0u8; 1];
        reader.read_exact(&mut b)?;
        let byte = b[0];
        len |= ((byte & 0x7F) as usize) << shift;
        if (byte & 0x80) == 0 {
            break;
        }
        shift += 7;
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|e| anyhow!("Invalid UTF-8 in SimpleJSON string: {}", e))
}

/// Writes a .NET `BinaryWriter.Write(String)` (7-bit encoded byte length prefix + UTF-8 bytes).
pub fn write_7bit_string<W: Write>(writer: &mut W, s: &str) -> Result<()> {
    let bytes = s.as_bytes();
    let mut v = bytes.len();
    while v >= 0x80 {
        writer.write_all(&[((v as u8) | 0x80)])?;
        v >>= 7;
    }
    writer.write_all(&[v as u8])?;
    writer.write_all(bytes)?;
    Ok(())
}
