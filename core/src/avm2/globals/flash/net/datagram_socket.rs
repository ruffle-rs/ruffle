use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::{Activation, Error, Value};
use crate::context::UpdateContext;
use crate::string::AvmString;
use std::net::{IpAddr, SocketAddr};

/// Returns whether the given string is a valid IP address.
pub fn is_address<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let text = args.get_string(activation, 0).to_utf8_lossy().into_owned();
    Ok(text.parse::<IpAddr>().is_ok().into())
}

/// Returns the local address used to reach the given address, or null if the
/// backend doesn't know.
pub fn route_address<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let text = args.get_string(activation, 0).to_utf8_lossy().into_owned();
    let route = text.parse::<IpAddr>().ok().and_then(|ip| {
        activation
            .context
            .navigator
            .datagram_route(SocketAddr::new(ip, 9))
    });
    Ok(match route {
        Some(route) => AvmString::new_utf8(activation.gc(), route.to_string()).into(),
        None => Value::Null,
    })
}

/// Binds a datagram socket for a `DatagramSocket` object and returns its id,
/// or -1 if it could not be bound.
pub fn bind_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let port = args.get_u32(0) as u16;
    let address = args.get_string(activation, 1).to_utf8_lossy().into_owned();
    let Ok(ip) = address.parse::<IpAddr>() else {
        return Ok((-1).into());
    };

    let UpdateContext {
        sockets, navigator, ..
    } = activation.context;
    let id = sockets.bind_datagram(*navigator, this, SocketAddr::new(ip, port));
    Ok(id.map_or(-1, |id| id as i32).into())
}

pub fn receive_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let id = args.get_u32(0) as usize;
    activation.context.sockets.receive_datagrams(id);
    Ok(Value::Undefined)
}

/// Sends a range of a ByteArray to the given address.
pub fn send_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let id = args.get_u32(0) as usize;
    let bytes = args.get_object(activation, 1, "bytes")?;
    let offset = args.get_u32(2) as usize;
    let length = args.get_u32(3) as usize;
    let address = args.get_string(activation, 4).to_utf8_lossy().into_owned();
    let port = args.get_u32(5) as u16;

    let data = match bytes.as_bytearray() {
        Some(bytes) => {
            let all = bytes.bytes();
            let start = offset.min(all.len());
            // A length of 0 means everything after the offset.
            let end = if length == 0 {
                all.len()
            } else {
                (start + length).min(all.len())
            };
            all[start..end].to_vec()
        }
        None => return Ok(Value::Undefined),
    };

    match address.parse::<IpAddr>() {
        Ok(ip) => activation
            .context
            .sockets
            .send_datagram(id, SocketAddr::new(ip, port), data),
        Err(_) => tracing::warn!("DatagramSocket.send: {address} is not an IP address"),
    }
    Ok(Value::Undefined)
}

pub fn close_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let id = args.get_u32(0) as usize;
    activation.context.sockets.close_datagram(id);
    Ok(Value::Undefined)
}

/// Returns the local port of a bound socket.
pub fn bound_port<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let id = args.get_u32(0) as usize;
    let port = activation.context.sockets.datagram_port(id);
    Ok(i32::from(port).into())
}
