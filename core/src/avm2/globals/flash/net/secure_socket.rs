use crate::avm2::function::FunctionArgs;
use crate::avm2::{Activation, Error, Value};
use crate::string::AvmString;

pub use crate::avm2::object::secure_socket_allocator;

pub fn is_supported_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(activation
        .context
        .navigator
        .supports_secure_sockets()
        .into())
}

pub fn get_server_certificate_status<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(socket) = this.as_socket() {
        let status = socket.certificate_status().as_str();
        return Ok(AvmString::new_utf8(activation.gc(), status).into());
    }

    Ok(Value::Undefined)
}
