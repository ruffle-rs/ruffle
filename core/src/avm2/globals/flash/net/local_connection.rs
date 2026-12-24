use crate::avm2::amf::serialize_value;
use crate::avm2::error::{
    Error2004Type, make_error_2004, make_error_2082, make_error_2083, make_error_2085,
    make_error_2146,
};
use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::{Activation, Error, Value};
use crate::config::NetworkingAccessMode;
use crate::string::AvmString;
use flash_lso::types::AMFVersion;
use std::collections::HashMap;

pub use crate::avm2::object::local_connection_allocator;
use crate::local_connection::LocalConnections;

/// Implements `domain` getter
pub fn get_domain<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let movie = &activation.context.root_swf;
    let domain = LocalConnections::get_domain(movie.url());

    Ok(Value::String(AvmString::new_utf8(activation.gc(), domain)))
}

/// Implements `LocalConnection.send`
pub fn send<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if activation.context.allow_networking == NetworkingAccessMode::None {
        return Err(make_error_2146(activation, "LocalConnection.send"));
    }

    let connection_name = args.get_string_non_null(activation, 0, "connectionName")?;
    let method_name = args.get_string_non_null(activation, 1, "methodName")?;

    if connection_name.is_empty() {
        return Err(make_error_2085(activation, "connectionName"));
    }
    if method_name.is_empty() {
        return Err(make_error_2085(activation, "methodName"));
    }
    if &method_name == b"send"
        || &method_name == b"connect"
        || &method_name == b"close"
        || &method_name == b"allowDomain"
        || &method_name == b"allowInsecureDomain"
        || &method_name == b"domain"
    {
        return Err(make_error_2004(activation, Error2004Type::ArgumentError));
    }

    let mut amf_arguments = Vec::with_capacity(args.len() - 2);
    for arg in args.get_slice_from(2..) {
        let value = serialize_value(activation, arg, AMFVersion::AMF0, &mut HashMap::default());
        amf_arguments.push(value);
    }

    if let Some(local_connection) = this.as_local_connection_object() {
        activation.context.local_connections.send(
            &LocalConnections::get_domain(activation.context.root_swf.url()),
            (activation.domain(), local_connection),
            connection_name,
            method_name,
            amf_arguments,
        );
    }

    Ok(Value::Undefined)
}

/// Implements `LocalConnection.connect`
pub fn connect<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let connection_name = args.get_string_non_null(activation, 0, "connectionName")?;
    if connection_name.is_empty() {
        return Err(make_error_2085(activation, "connectionName"));
    }
    if activation.context.allow_networking == NetworkingAccessMode::None {
        return Err(make_error_2146(activation, "LocalConnection.connect"));
    }
    if connection_name.contains(b':') {
        return Err(make_error_2004(activation, Error2004Type::ArgumentError));
    }

    if let Some(local_connection) = this.as_local_connection_object()
        && !local_connection.connect(activation, connection_name)
    {
        // This triggers both if this object is already connected, OR there's something else taking the name
        // (The error message is misleading, in that case!)
        return Err(make_error_2082(activation));
    }

    Ok(Value::Undefined)
}

/// Implements `LocalConnection.close`
pub fn close<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(local_connection) = this.as_local_connection_object() {
        if !local_connection.is_connected() {
            return Err(make_error_2083(activation));
        }

        local_connection.disconnect(activation);
    }

    Ok(Value::Undefined)
}

pub fn get_client<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(local_connection) = this.as_local_connection_object() {
        Ok(local_connection.client().into())
    } else {
        Ok(Value::Undefined)
    }
}

pub fn set_client<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(local_connection) = this.as_local_connection_object() {
        let client_obj = args.try_get_object(0);

        if let Some(client_obj) = client_obj {
            local_connection.set_client(activation.gc(), client_obj);
        } else {
            return Err(make_error_2004(activation, Error2004Type::TypeError));
        }
    }

    Ok(Value::Undefined)
}
