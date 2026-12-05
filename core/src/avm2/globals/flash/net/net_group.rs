use crate::avm2::error::make_error_2126;
use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::{Activation, Error, Value};
use crate::net_connection::NetConnections;
use crate::string::AvmString;
use flash_lso::types::{AMFVersion, Element};

/// Joins the group described by a group specifier, on the given connection.
pub fn join<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let connection = args.get_object(activation, 0, "connection")?;
    let groupspec = args.get_string(activation, 1);

    let joined = connection
        .as_net_connection()
        .and_then(|connection| connection.handle())
        .is_some_and(|handle| {
            NetConnections::join_group(activation.context, handle, this, &groupspec.to_utf8_lossy())
        });
    if !joined {
        // A group can only be joined on a connected connection.
        return Err(make_error_2126(activation));
    }
    Ok(Value::Undefined)
}

pub fn leave<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    activation.context.net_connections.leave_group(this);
    Ok(Value::Undefined)
}

pub fn neighbor_count_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    // A NetGroup whose connection was closed has no neighbor count.
    let count = activation.context.net_connections.neighbor_count(this);
    Ok(count.map_or(f64::NAN, |count| count as f64).into())
}

/// Sends a value to every neighbor, as the AMF3 marker followed by the
/// value in AMF3.
pub fn send_to_all_neighbors_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let message = args.get_value(0);

    let amf = crate::avm2::amf::serialize_value(
        activation,
        message,
        AMFVersion::AMF3,
        &mut Default::default(),
    );
    let element = Element::new("", amf);
    let mut lso = flash_lso::types::Lso::new(vec![element], "", AMFVersion::AMF3);
    let bytes =
        flash_lso::write::write_to_bytes(&mut lso).map_err(|_| "Failed to serialize object")?;
    // Like Socket.writeObject, strip the header and padding around the value.
    let value = &bytes[flash_lso::write::header_length(&lso.header) + 7..bytes.len() - 1];
    let mut data = vec![0x11];
    data.extend_from_slice(value);

    let count = activation
        .context
        .net_connections
        .send_to_all_neighbors(this, &data);
    let result = if count > 0 { "sent" } else { "no route" };
    Ok(AvmString::new_utf8(activation.gc(), result).into())
}

/// Returns the group address of a peer, which is the SHA-256 hash of its
/// peer ID with a 2-byte prefix.
pub fn convert_peer_id_to_group_address<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let peer_id = args.get_string(activation, 0).to_utf8_lossy().into_owned();
    // NOTE: The string is not validated. It is read as pairs of hex digits and
    // hashed after a length byte and a type byte.
    let mut bytes = vec![];
    for pair in peer_id.as_bytes().chunks(2) {
        let digits = std::str::from_utf8(pair).unwrap_or("");
        bytes.push(u8::from_str_radix(digits, 16).unwrap_or(0));
    }
    let mut tagged = vec![bytes.len() as u8 + 1, 0x0f];
    tagged.extend_from_slice(&bytes);
    let address = ruffle_rtmfp::util::hex(&ruffle_rtmfp::crypto::sha256(&tagged));
    Ok(AvmString::new_utf8(activation.gc(), address).into())
}
