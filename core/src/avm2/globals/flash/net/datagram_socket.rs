use crate::avm2::function::FunctionArgs;
use crate::avm2::object::DatagramSocketObject;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::{Activation, Error, Value};
use crate::context::UpdateContext;
use crate::player::PlayerRuntime;
use crate::string::AvmString;
use std::net::{IpAddr, SocketAddr};

pub use crate::avm2::object::datagram_socket_allocator;

fn socket(this: Value<'_>) -> Option<DatagramSocketObject<'_>> {
    this.as_object().and_then(|this| this.as_datagram_socket())
}

pub fn is_supported_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let supported = activation.avm2().player_runtime == PlayerRuntime::AIR
        && activation.context.navigator.supports_datagram_sockets();
    Ok(supported.into())
}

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

/// Binds the socket. Returns false if it could not be bound.
pub fn bind_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let port = args.get_u32(0) as u16;
    let address = args.get_string(activation, 1).to_utf8_lossy().into_owned();
    let (Some(socket), Ok(ip)) = (socket(this), address.parse::<IpAddr>()) else {
        return Ok(false.into());
    };
    if activation.avm2().player_runtime != PlayerRuntime::AIR {
        return Ok(false.into());
    }

    let UpdateContext {
        sockets, navigator, ..
    } = activation.context;
    Ok(sockets
        .bind_datagram(*navigator, socket, SocketAddr::new(ip, port))
        .into())
}

pub fn receive_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(handle) = socket(this).and_then(|socket| socket.handle()) {
        activation.context.sockets.receive_datagrams(handle);
    }
    Ok(Value::Undefined)
}

/// Sends a range of a ByteArray to the given address.
pub fn send_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let bytes = args.get_object(activation, 0, "bytes")?;
    let offset = args.get_u32(1) as usize;
    let length = args.get_u32(2) as usize;
    let address = args.get_string(activation, 3).to_utf8_lossy().into_owned();
    let port = args.get_u32(4) as u16;

    let Some(handle) = socket(this).and_then(|socket| socket.handle()) else {
        return Ok(Value::Undefined);
    };
    let Some(bytes) = bytes.as_bytearray() else {
        return Ok(Value::Undefined);
    };
    let all = bytes.bytes();
    let start = offset.min(all.len());
    // A length of 0 means everything after the offset.
    let end = if length == 0 {
        all.len()
    } else {
        start.saturating_add(length).min(all.len())
    };
    let data = all[start..end].to_vec();
    drop(bytes);

    match address.parse::<IpAddr>() {
        Ok(ip) => activation
            .context
            .sockets
            .send_datagram(handle, SocketAddr::new(ip, port), data),
        Err(_) => tracing::warn!("DatagramSocket.send: {address} is not an IP address"),
    }
    Ok(Value::Undefined)
}

pub fn close_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(handle) = socket(this).and_then(|socket| socket.handle()) {
        activation.context.sockets.close_datagram(handle);
    }
    Ok(Value::Undefined)
}

pub fn local_port_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let address = socket(this)
        .and_then(|socket| socket.handle())
        .and_then(|handle| activation.context.sockets.datagram_address(handle));
    Ok(address
        .map_or(0, |address| i32::from(address.port()))
        .into())
}
