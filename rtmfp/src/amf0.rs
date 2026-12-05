//! A minimal AMF0 implementation for the commands exchanged with the server.

use crate::util::{Reader, put_u16};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    Bool(bool),
    String(String),
    Object(Vec<(String, Value)>),
    Null,
    Undefined,
    /// Any type this module does not decode. Decoding stops at it.
    Unsupported(u8),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Number(number) => Some(*number),
            _ => None,
        }
    }

    /// A property of an object value.
    pub fn get(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Object(properties) => properties
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value),
            _ => None,
        }
    }
}

pub fn write(out: &mut Vec<u8>, value: &Value) {
    match value {
        Value::Number(number) => {
            out.push(0x00);
            out.extend_from_slice(&number.to_be_bytes());
        }
        Value::Bool(flag) => out.extend_from_slice(&[0x01, u8::from(*flag)]),
        Value::String(text) => {
            out.push(0x02);
            put_u16(out, text.len() as u16);
            out.extend_from_slice(text.as_bytes());
        }
        Value::Object(properties) => {
            out.push(0x03);
            for (name, value) in properties {
                put_u16(out, name.len() as u16);
                out.extend_from_slice(name.as_bytes());
                write(out, value);
            }
            out.extend_from_slice(&[0x00, 0x00, 0x09]);
        }
        Value::Null => out.push(0x05),
        Value::Undefined | Value::Unsupported(_) => out.push(0x06),
    }
}

fn read_properties(reader: &mut Reader<'_>) -> Option<Vec<(String, Value)>> {
    let mut properties = vec![];
    loop {
        let len = usize::from(reader.u16()?);
        let name = String::from_utf8_lossy(reader.bytes(len)?).into_owned();
        if len == 0 && reader.peek_u8() == Some(0x09) {
            reader.u8();
            return Some(properties);
        }
        properties.push((name, read(reader)?));
    }
}

pub fn read(reader: &mut Reader<'_>) -> Option<Value> {
    let marker = reader.u8()?;
    Some(match marker {
        0x00 => Value::Number(f64::from_be_bytes(reader.bytes(8)?.try_into().ok()?)),
        0x01 => Value::Bool(reader.u8()? != 0),
        0x02 => {
            let len = usize::from(reader.u16()?);
            Value::String(String::from_utf8_lossy(reader.bytes(len)?).into_owned())
        }
        0x03 => Value::Object(read_properties(reader)?),
        0x05 => Value::Null,
        0x06 => Value::Undefined,
        0x08 => {
            // An associative array: a count that is only a hint, then properties.
            reader.u32()?;
            Value::Object(read_properties(reader)?)
        }
        other => Value::Unsupported(other),
    })
}

/// Reads values until the data ends or an unsupported type is found.
pub fn read_all(data: &[u8]) -> Vec<Value> {
    let mut reader = Reader::new(data);
    let mut values = vec![];
    while !reader.is_empty() {
        match read(&mut reader) {
            Some(Value::Unsupported(_)) | None => break,
            Some(value) => values.push(value),
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let value = Value::Object(vec![
            ("app".to_string(), Value::String("live/example".to_string())),
            ("fpad".to_string(), Value::Bool(false)),
            ("objectEncoding".to_string(), Value::Number(3.0)),
        ]);
        let mut out = vec![];
        write(&mut out, &Value::String("connect".to_string()));
        write(&mut out, &Value::Number(1.0));
        write(&mut out, &value);
        assert_eq!(
            read_all(&out),
            [
                Value::String("connect".to_string()),
                Value::Number(1.0),
                value
            ]
        );
    }
}
