use crate::avm2::error::make_error_2126;
use crate::avm2::function::FunctionArgs;
use crate::avm2::object::NetGroupObject;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::{Activation, Error, Value};
use crate::net_connection::{NetConnections, group_address};
use crate::string::AvmString;
use flash_lso::types::AMFVersion;

pub use crate::avm2::object::net_group_allocator;

fn group(this: Value<'_>) -> Option<NetGroupObject<'_>> {
    this.as_object().and_then(|this| this.as_net_group())
}

/// Joins the group described by a group specifier, on the given connection.
pub fn join<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let connection = args.get_object(activation, 0, "connection")?;
    let groupspec = args.get_string(activation, 1);

    let handle = connection
        .as_net_connection()
        .and_then(|connection| connection.handle());
    let joined = match (group(this), handle) {
        (Some(group), Some(handle)) => NetConnections::join_group(
            activation.context,
            handle,
            group,
            &groupspec.to_utf8_lossy(),
        ),
        _ => false,
    };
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
    if let Some(group) = group(this) {
        activation.context.net_connections.leave_group(group);
    }
    Ok(Value::Undefined)
}

pub fn neighbor_count_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    // A NetGroup whose connection was closed has no neighbor count.
    let count =
        group(this).and_then(|group| activation.context.net_connections.neighbor_count(group));
    Ok(count.map_or(f64::NAN, |count| count as f64).into())
}

/// Sends a value to every neighbor, as the AMF3 marker followed by the
/// value in AMF3.
pub fn send_to_all_neighbors_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let message = args.get_value(0);
    let value = crate::avm2::amf::serialize_value_bytes(activation, message, AMFVersion::AMF3)
        .ok_or("Failed to serialize object")?;
    let mut data = vec![0x11];
    data.extend_from_slice(&value);

    let count = group(this).map_or(0, |group| {
        activation
            .context
            .net_connections
            .send_to_all_neighbors(group, &data)
    });
    let result = if count > 0 { "sent" } else { "no route" };
    Ok(AvmString::new_utf8(activation.gc(), result).into())
}

pub fn convert_peer_id_to_group_address<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let peer_id = args.get_string(activation, 0).to_utf8_lossy().into_owned();
    // NOTE: The string is not validated. It is read as pairs of hex digits.
    let bytes: Vec<u8> = peer_id
        .as_bytes()
        .chunks(2)
        .map(|pair| {
            std::str::from_utf8(pair)
                .ok()
                .and_then(|digits| u8::from_str_radix(digits, 16).ok())
                .unwrap_or(0)
        })
        .collect();
    Ok(AvmString::new_utf8(activation.gc(), group_address(&bytes)).into())
}
