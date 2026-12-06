use crate::avm2::function::FunctionArgs;
use crate::avm2::object::ServerSocketObject;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::{Activation, Error, Value};
use crate::context::UpdateContext;
use crate::player::PlayerRuntime;
use std::net::{IpAddr, SocketAddr};

pub use super::datagram_socket::is_address;
pub use crate::avm2::object::server_socket_allocator;

fn socket(this: Value<'_>) -> Option<ServerSocketObject<'_>> {
    this.as_object().and_then(|this| this.as_server_socket())
}

pub fn is_supported_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let supported = activation.avm2().player_runtime == PlayerRuntime::AIR
        && activation.context.navigator.supports_server_sockets();
    Ok(supported.into())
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
        .bind_server(*navigator, socket, SocketAddr::new(ip, port))
        .into())
}

pub fn listen_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let backlog = args.get_i32(0);
    if let Some(handle) = socket(this).and_then(|socket| socket.handle()) {
        activation.context.sockets.listen_server(handle, backlog);
    }
    Ok(Value::Undefined)
}

pub fn close_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(handle) = socket(this).and_then(|socket| socket.handle()) {
        activation.context.sockets.close_server(handle);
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
        .and_then(|handle| activation.context.sockets.server_address(handle));
    Ok(address
        .map_or(0, |address| i32::from(address.port()))
        .into())
}
