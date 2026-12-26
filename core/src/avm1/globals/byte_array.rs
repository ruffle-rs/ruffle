//! flash.utils.ByteArray object for the AVM1 Stage3D bridge.

use crate::avm1::object::NativeObject;
use crate::avm1::parameters::ParametersExt;
use crate::avm1::property_decl::{DeclContext, PropertyOrder, StaticDeclarations, SystemClass};
use crate::avm1::{Activation, Error, Object, Value};
use crate::avm2::Avm2StrRepresentable;
use crate::avm2::bytearray::{ByteArrayError, ByteArrayStorage, CompressionAlgorithm, Endian};
use crate::avm2::object::ByteArrayObject;
use crate::string::AvmString;
use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE};

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "length" => property(length, set_length);
    "position" => property(position, set_position);
    "endian" => property(endian, set_endian);
    "bytesAvailable" => property(bytes_available; READ_ONLY);
    "readUTF" => method(read_utf);
    "readUTFBytes" => method(read_utf_bytes);
    "readMultiByte" => method(read_multi_byte);
    "readBytes" => method(read_bytes);
    "readBoolean" => method(read_boolean);
    "readByte" => method(read_byte);
    "readUnsignedByte" => method(read_unsigned_byte);
    "readShort" => method(read_short);
    "readUnsignedShort" => method(read_unsigned_short);
    "readInt" => method(read_int);
    "readUnsignedInt" => method(read_unsigned_int);
    "readFloat" => method(read_float);
    "readDouble" => method(read_double);
    "writeBytes" => method(write_bytes);
    "clear" => method(clear);
    "writeUTF" => method(write_utf);
    "writeUTFBytes" => method(write_utf_bytes);
    "writeMultiByte" => method(write_multi_byte);
    "writeByte" => method(write_byte);
    "writeBoolean" => method(write_boolean);
    "writeShort" => method(write_short);
    "writeUnsignedShort" => method(write_unsigned_short);
    "writeInt" => method(write_int);
    "writeUnsignedInt" => method(write_unsigned_int);
    "writeFloat" => method(write_float);
    "writeDouble" => method(write_double);
    "compress" => method(compress);
    "uncompress" => method(uncompress);
};

pub fn create_class<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
) -> SystemClass<'gc> {
    let class = context.native_class(
        constructor,
        None,
        super_proto,
        PropertyOrder::PrototypeFirst,
    );
    context.define_properties_on(class.proto, PROTO_DECLS(context));
    class
}

fn constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let storage = ByteArrayStorage::new(activation.context);
    let byte_array = ByteArrayObject::from_storage(activation.context, storage);
    this.set_native(
        activation.context.gc_context,
        NativeObject::ByteArray(byte_array),
    );
    Ok(this.into())
}

fn byte_array(this: Object<'_>) -> Option<ByteArrayObject<'_>> {
    if let NativeObject::ByteArray(byte_array) = this.native() {
        Some(byte_array)
    } else {
        None
    }
}

fn throw_error<'gc>(activation: &mut Activation<'_, 'gc>, message: &str) -> Error<'gc> {
    Error::ThrownValue(AvmString::new_utf8(activation.gc(), message).into())
}

fn write<'gc>(
    activation: &mut Activation<'_, 'gc>,
    result: Result<(), ByteArrayError>,
) -> Result<Value<'gc>, Error<'gc>> {
    result.map_err(|_| throw_error(activation, "ByteArray write out of range"))?;
    Ok(Value::Undefined)
}

fn read<'gc, T: Into<Value<'gc>>>(
    activation: &mut Activation<'_, 'gc>,
    result: Result<T, ByteArrayError>,
) -> Result<Value<'gc>, Error<'gc>> {
    result
        .map(Into::into)
        .map_err(|_| throw_error(activation, "ByteArray read out of range"))
}

fn bytes_available<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(byte_array(this)
        .map(|byte_array| byte_array.storage().bytes_available() as f64)
        .unwrap_or(0.0)
        .into())
}

fn length<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(byte_array(this)
        .map(|byte_array| byte_array.storage().len() as f64)
        .unwrap_or(0.0)
        .into())
}

fn set_length<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(byte_array) = byte_array(this) {
        let length = args.get_value(0).coerce_to_u32(activation)?;
        byte_array.storage_mut().set_length(length as usize);
    }
    Ok(Value::Undefined)
}

fn position<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(byte_array(this)
        .map(|byte_array| byte_array.storage().position() as f64)
        .unwrap_or(0.0)
        .into())
}

fn set_position<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(byte_array) = byte_array(this) {
        let position = args.get_value(0).coerce_to_u32(activation)?;
        byte_array.storage().set_position(position as usize);
    }
    Ok(Value::Undefined)
}

fn endian<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let value = byte_array(this).map_or("bigEndian", |byte_array| {
        match byte_array.storage().endian() {
            Endian::Big => "bigEndian",
            Endian::Little => "littleEndian",
        }
    });
    Ok(AvmString::new_utf8(activation.gc(), value).into())
}

fn set_endian<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(byte_array) = byte_array(this) {
        let value = args.get_value(0).coerce_to_string(activation)?;
        let endian = if value.as_wstr() == b"bigEndian" {
            Endian::Big
        } else if value.as_wstr() == b"littleEndian" {
            Endian::Little
        } else {
            return Err(throw_error(activation, "Invalid ByteArray endian"));
        };
        byte_array.storage_mut().set_endian(endian);
    }
    Ok(Value::Undefined)
}

fn read_utf<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let bytes = byte_array
        .storage()
        .read_utf()
        .map_err(|_| throw_error(activation, "ByteArray read out of range"))?
        .to_vec();
    Ok(AvmString::new_utf8_bytes(activation.gc(), &bytes).into())
}

fn read_utf_bytes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let length = args.get_value(0).coerce_to_u32(activation)? as usize;
    let bytes = {
        let storage = byte_array.storage();
        storage
            .read_utf_bytes(length)
            .map_err(|_| throw_error(activation, "ByteArray read out of range"))?
            .to_vec()
    };
    Ok(AvmString::new_utf8_bytes(activation.gc(), &bytes).into())
}

fn read_multi_byte<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let length = args.get_value(0).coerce_to_u32(activation)? as usize;
    let charset = args.get_value(1).coerce_to_string(activation)?;
    let bytes = byte_array
        .storage()
        .read_bytes(length)
        .map_err(|_| throw_error(activation, "ByteArray read out of range"))?
        .to_vec();
    let encoding = Encoding::for_label(charset.to_utf8_lossy().as_bytes()).unwrap_or(UTF_8);
    let (decoded, _, _) = encoding.decode(&bytes);
    let decoded = decoded.split('\0').next().unwrap_or_default().to_owned();
    Ok(AvmString::new_utf8(activation.gc(), &decoded).into())
}

fn read_bytes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(source) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let destination_object = args.get_object(activation, 0)?;
    let Some(destination) = byte_array(destination_object) else {
        return Err(throw_error(activation, "Parameter must be a ByteArray"));
    };
    let offset = args.get_i32(activation, 1)?;
    let length = args.get_i32(activation, 2)?;
    if offset < 0 || length < 0 {
        return Err(throw_error(activation, "Invalid ByteArray range"));
    }

    let amount = if length == 0 {
        source.storage().bytes_available()
    } else {
        length as usize
    };
    let bytes = source
        .storage()
        .read_bytes(amount)
        .map_err(|_| throw_error(activation, "ByteArray read out of range"))?
        .to_vec();
    destination
        .storage_mut()
        .write_at(&bytes, offset as usize)
        .map_err(|_| throw_error(activation, "ByteArray write out of range"))?;
    Ok(Value::Undefined)
}

fn read_boolean<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    read(activation, byte_array.storage().read_boolean())
}

fn read_byte<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    read(activation, byte_array.storage().read_byte())
}

fn read_unsigned_byte<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    read(activation, byte_array.storage().read_unsigned_byte())
}

fn read_short<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    read(activation, byte_array.storage().read_short())
}

fn read_unsigned_short<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    read(activation, byte_array.storage().read_unsigned_short())
}

fn read_int<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    read(activation, byte_array.storage().read_int())
}

fn read_unsigned_int<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    read(activation, byte_array.storage().read_unsigned_int())
}

fn read_float<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    read(activation, byte_array.storage().read_float())
}

fn read_double<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    read(activation, byte_array.storage().read_double())
}

fn write_bytes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(destination) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let source_object = args.get_object(activation, 0)?;
    let Some(source) = byte_array(source_object) else {
        return Err(throw_error(activation, "Parameter must be a ByteArray"));
    };
    let offset = args.get_i32(activation, 1)?;
    let length = args.get_i32(activation, 2)?;
    if offset < 0 || length < 0 {
        return Err(throw_error(activation, "Invalid ByteArray range"));
    }

    let source = source.storage();
    let offset = offset as usize;
    let length = if length == 0 {
        source.len().saturating_sub(offset)
    } else {
        length as usize
    };
    let bytes = source
        .read_at(length, offset)
        .map_err(|_| throw_error(activation, "ByteArray read out of range"))?
        .to_vec();
    drop(source);
    write(activation, destination.storage_mut().write_bytes(&bytes))
}

fn write_utf<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).coerce_to_string(activation)?;
    write(
        activation,
        byte_array.storage_mut().write_utf(&value.to_utf8_lossy()),
    )
}

fn write_utf_bytes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).coerce_to_string(activation)?;
    write(
        activation,
        byte_array
            .storage_mut()
            .write_bytes(value.to_utf8_lossy().as_bytes()),
    )
}

fn write_multi_byte<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).coerce_to_string(activation)?;
    let charset = args.get_value(1).coerce_to_string(activation)?;
    let encoding = Encoding::for_label(charset.to_utf8_lossy().as_bytes()).unwrap_or(UTF_8);
    let utf8 = value.to_utf8_lossy();
    let encoded = if encoding == UTF_16LE || encoding == UTF_16BE {
        let mut bytes = Vec::with_capacity(utf8.len() * 2);
        for character in utf8.encode_utf16() {
            let encoded = if encoding == UTF_16LE {
                character.to_le_bytes()
            } else {
                character.to_be_bytes()
            };
            bytes.extend_from_slice(&encoded);
        }
        std::borrow::Cow::Owned(bytes)
    } else {
        encoding.encode(&utf8).0
    };
    write(activation, byte_array.storage_mut().write_bytes(&encoded))
}

fn clear<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(byte_array) = byte_array(this) {
        let mut storage = byte_array.storage_mut();
        storage.clear();
        storage.shrink_to_fit();
    }
    Ok(Value::Undefined)
}

fn compression_algorithm<'gc>(
    activation: &mut Activation<'_, 'gc>,
    args: &[Value<'gc>],
) -> Result<CompressionAlgorithm, Error<'gc>> {
    let value = args.get_value(0).coerce_to_string(activation)?;
    CompressionAlgorithm::from_avm2_str(&value)
        .ok_or_else(|| throw_error(activation, "Invalid ByteArray compression algorithm"))
}

fn compress<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let algorithm = compression_algorithm(activation, args)?;
    let compressed = byte_array.storage_mut().compress(algorithm);
    if compressed.is_empty() {
        return Err(throw_error(activation, "ByteArray compression failed"));
    }

    let mut storage = byte_array.storage_mut();
    storage.clear();
    write(activation, storage.write_bytes(&compressed))?;
    storage.set_position(storage.len());
    Ok(Value::Undefined)
}

fn uncompress<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let algorithm = compression_algorithm(activation, args)?;
    let Some(decompressed) = byte_array.storage_mut().decompress(algorithm) else {
        return Err(throw_error(activation, "ByteArray decompression failed"));
    };

    let mut storage = byte_array.storage_mut();
    storage.clear();
    write(activation, storage.write_bytes(&decompressed))?;
    storage.set_position(0);
    Ok(Value::Undefined)
}

fn write_byte<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).coerce_to_i32(activation)? as i8 as u8;
    write(activation, byte_array.storage_mut().write_bytes(&[value]))
}

fn write_boolean<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).as_bool(activation.swf_version());
    write(activation, byte_array.storage_mut().write_boolean(value))
}

fn write_short<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).coerce_to_i32(activation)? as i16;
    write(activation, byte_array.storage_mut().write_short(value))
}

fn write_unsigned_short<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).coerce_to_u32(activation)? as u16;
    write(
        activation,
        byte_array.storage_mut().write_unsigned_short(value),
    )
}

fn write_int<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).coerce_to_i32(activation)?;
    write(activation, byte_array.storage_mut().write_int(value))
}

fn write_unsigned_int<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).coerce_to_u32(activation)?;
    write(
        activation,
        byte_array.storage_mut().write_unsigned_int(value),
    )
}

fn write_float<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).coerce_to_f64(activation)? as f32;
    write(activation, byte_array.storage_mut().write_float(value))
}

fn write_double<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(byte_array) = byte_array(this) else {
        return Ok(Value::Undefined);
    };
    let value = args.get_value(0).coerce_to_f64(activation)?;
    write(activation, byte_array.storage_mut().write_double(value))
}
