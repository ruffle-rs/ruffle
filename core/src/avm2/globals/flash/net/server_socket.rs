use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::{Activation, Error, Value};
use crate::context::UpdateContext;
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

/// Binds a listening socket for a `ServerSocket` object and returns its id,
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
    let id = sockets.bind_server(*navigator, this, SocketAddr::new(ip, port));
    Ok(id.map_or(-1, |id| id as i32).into())
}

pub fn listen_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let id = args.get_u32(0) as usize;
    let backlog = args.get_i32(1);
    activation.context.sockets.listen_server(id, backlog);
    Ok(Value::Undefined)
}

pub fn close_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let id = args.get_u32(0) as usize;
    activation.context.sockets.close_server(id);
    Ok(Value::Undefined)
}

/// Returns the local port of a bound socket.
pub fn bound_port<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let id = args.get_u32(0) as usize;
    let port = activation.context.sockets.server_port(id);
    Ok(i32::from(port).into())
}
