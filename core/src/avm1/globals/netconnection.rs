use crate::avm1::amf::{
    Amf0ReferenceCache, DeserializationContext, SerializationContext, deserialize_value,
    serialize_with_context_and_deferred_errors,
};
use crate::avm1::property_decl::{DeclContext, PropertyOrder, StaticDeclarations, SystemClass};
use crate::avm1::{
    Activation, ActivationIdentifier, Avm1, Error, ExecutionReason, NativeObject, Object, Value,
};
use crate::avm1_stub;
use crate::context::UpdateContext;
use crate::net_connection::{NetConnectionHandle, NetConnections, ResponderCallback};
use crate::string::AvmString;
use flash_lso::packet::Header;
use flash_lso::types::ObjectId;
use flash_lso::types::Value as AMFValue;
use gc_arena::{Collect, Gc};
use ruffle_macros::istr;
use ruffle_wstr::WStr;
use std::cell::Cell;

#[derive(Clone, Debug, Collect)]
#[collect(require_static)]
struct NetConnectionData {
    handle: Cell<Option<NetConnectionHandle>>,
}

#[derive(Copy, Clone, Debug, Collect)]
#[collect(no_drop)]
pub struct NetConnection<'gc>(Gc<'gc, NetConnectionData>);

impl<'gc> NetConnection<'gc> {
    pub fn handle(self) -> Option<NetConnectionHandle> {
        self.0.handle.get()
    }

    pub fn set_handle(self, handle: Option<NetConnectionHandle>) -> Option<NetConnectionHandle> {
        self.0.handle.replace(handle)
    }

    pub fn cast(value: Value<'gc>) -> Option<Self> {
        if let Value::Object(object) = value
            && let NativeObject::NetConnection(net_connection) = object.native()
        {
            return Some(net_connection);
        }
        None
    }

    pub fn on_status_event(
        context: &mut UpdateContext<'gc>,
        this: Object<'gc>,
        code: &'static str,
    ) -> Result<(), Error<'gc>> {
        let Some(root_clip) = context.stage.root_clip() else {
            tracing::warn!("Ignored NetConnection callback as there's no root movie");
            return Ok(());
        };
        let mut activation = Activation::from_nothing(
            context,
            ActivationIdentifier::root("[NetConnection connect]"),
            root_clip,
        );
        let constructor = activation.prototypes().object_constructor;
        let event = constructor
            .construct(&mut activation, &[])?
            .coerce_to_object_or_bare(&mut activation)?;
        let code = AvmString::new_utf8(activation.gc(), code);
        event.set(istr!("code"), code, &mut activation)?;
        event.set(istr!("level"), istr!("status"), &mut activation)?;
        this.call_method(
            istr!("onStatus"),
            &[event.into()],
            &mut activation,
            ExecutionReason::Special,
        )?;
        Ok(())
    }

    // [NA] I have no idea why this is a thing. It's similar in AVM2 too.
    pub fn on_empty_status_event(
        context: &mut UpdateContext<'gc>,
        this: Object<'gc>,
    ) -> Result<(), Error<'gc>> {
        let Some(root_clip) = context.stage.root_clip() else {
            tracing::warn!("Ignored NetConnection callback as there's no root movie");
            return Ok(());
        };
        let mut activation = Activation::from_nothing(
            context,
            ActivationIdentifier::root("[NetConnection connect]"),
            root_clip,
        );
        this.call_method(
            istr!("onStatus"),
            &[],
            &mut activation,
            ExecutionReason::Special,
        )?;
        Ok(())
    }

    pub fn send_callback(
        context: &mut UpdateContext<'gc>,
        responder: Object<'gc>,
        callback: ResponderCallback,
        message: &flash_lso::types::Value,
    ) -> Result<(), Error<'gc>> {
        let Some(root_clip) = context.stage.root_clip() else {
            tracing::warn!("Ignored NetConnection response as there's no root movie");
            return Ok(());
        };
        let mut activation = Activation::from_nothing(
            context,
            ActivationIdentifier::root("[NetConnection response]"),
            root_clip,
        );
        let method_name = match callback {
            ResponderCallback::Result => istr!("onResult"),
            ResponderCallback::Status => istr!("onStatus"),
        };
        let mut reference_cache = Amf0ReferenceCache::default();
        let mut deferred_dates = Vec::new();
        let value = deserialize_value(
            &mut activation,
            message,
            &mut reference_cache,
            DeserializationContext::NetConnection,
            &mut deferred_dates,
            None,
        );
        let callback_result = responder.call_method(
            method_name,
            &[value],
            &mut activation,
            ExecutionReason::Special,
        );
        if let Err(error) = callback_result {
            Avm1::handle_error(&mut activation, error);
            return Ok(());
        }

        // Flash initializes script-defined Date objects after the responder
        // callback returns successfully.
        for date in deferred_dates.into_iter().rev() {
            if let Err(error) = date.initialize(&mut activation) {
                Avm1::handle_deferred_date_constructor_error(&mut activation, error);
                break;
            }
        }
        Ok(())
    }
}

pub fn constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let net_connection = NetConnection(Gc::new(
        activation.gc(),
        NetConnectionData {
            handle: Cell::new(None),
        },
    ));

    this.set_native(activation.gc(), NativeObject::NetConnection(net_connection));
    Ok(Value::Undefined)
}

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "protocol" => property(protocol);
    "connect" => method(connect; DONT_ENUM | DONT_DELETE);
    "close" => method(close; DONT_ENUM | DONT_DELETE);
    "call" => method(call; DONT_ENUM | DONT_DELETE);
    "addHeader" => method(add_header; DONT_ENUM | DONT_DELETE);

        // TODO Looks like isConnected & uri are not built-in properties.
    "isConnected" => property(is_connected);
    "uri" => property(uri);
};

pub fn create_class<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
) -> SystemClass<'gc> {
    let class = context.class(constructor, super_proto, PropertyOrder::PrototypeFirst);
    context.define_properties_on(class.proto, PROTO_DECLS(context));
    class
}

fn is_connected<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(net_connection) = NetConnection::cast(this.into()) {
        return Ok(net_connection
            .handle()
            .is_some_and(|handle| activation.context.net_connections.is_connected(handle))
            .into());
    }
    Ok(Value::Undefined)
}

fn protocol<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(net_connection) = NetConnection::cast(this.into()) {
        return if let Some(protocol) = net_connection
            .handle()
            .and_then(|handle| activation.context.net_connections.get_protocol(handle))
        {
            Ok(AvmString::new_utf8(activation.gc(), protocol).into())
        } else {
            Ok(Value::Undefined)
        };
    }
    Ok(Value::Undefined)
}

fn uri<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(net_connection) = NetConnection::cast(this.into()) {
        return if let Some(uri) = net_connection
            .handle()
            .and_then(|handle| activation.context.net_connections.get_uri(handle))
        {
            Ok(Value::String(AvmString::new_utf8(activation.gc(), uri)))
        } else {
            Ok(Value::Undefined)
        };
    }
    Ok(Value::Undefined)
}

fn add_header<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(net_connection) = NetConnection::cast(this.into()) else {
        return Ok(Value::Undefined);
    };

    let name = args
        .get(0)
        .unwrap_or(&Value::Undefined)
        .coerce_to_string(activation)?;
    let must_understand = args
        .get(1)
        .unwrap_or(&Value::Bool(true))
        .as_bool(activation.swf_version());

    let mut serialization_error = None;
    let value = serialize_with_context_and_deferred_errors(
        activation,
        *args.get(2).unwrap_or(&Value::Null),
        SerializationContext::NetConnection,
        &mut serialization_error,
    )?;

    if let Some(handle) = net_connection.handle() {
        activation.context.net_connections.set_header(
            handle,
            Header {
                name: name.to_string(),
                must_understand,
                value,
            },
        );
    }

    if let Some(error) = serialization_error {
        return Err(error);
    }
    Ok(Value::Undefined)
}

fn call<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(net_connection) = NetConnection::cast(this.into()) else {
        return Ok(Value::Undefined);
    };

    let command = args
        .get(0)
        .unwrap_or(&Value::Undefined)
        .coerce_to_string(activation)?;
    let mut arguments = Vec::new();
    let mut serialization_error = None;

    if args.len() > 2 {
        for arg in args[2..].iter().rev() {
            arguments.push(serialize_with_context_and_deferred_errors(
                activation,
                *arg,
                SerializationContext::NetConnection,
                &mut serialization_error,
            )?);
        }
        arguments.reverse();
    }

    if let Some(handle) = net_connection.handle() {
        if let Some(responder) = args.get(1) {
            let responder = responder.coerce_to_object_or_bare(activation)?;
            NetConnections::send_avm1(
                activation.context,
                handle,
                command.to_string(),
                AMFValue::StrictArray {
                    id: ObjectId::INVALID,
                    values: arguments,
                },
                responder,
            );
        } else {
            NetConnections::send_without_response(
                activation.context,
                handle,
                command.to_string(),
                AMFValue::StrictArray {
                    id: ObjectId::INVALID,
                    values: arguments,
                },
            );
        }
    }

    if let Some(error) = serialization_error {
        return Err(error);
    }
    Ok(Value::Undefined)
}

fn close<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(net_connection) = NetConnection::cast(this.into())
        && let Some(previous_handle) = net_connection.set_handle(None)
    {
        NetConnections::close(activation.context, previous_handle, true);
    }
    Ok(Value::Undefined)
}

fn connect<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if matches!(args.get(0), None | Some(Value::Undefined | Value::Null)) {
        NetConnections::connect_to_local(activation.context, this);
        return Ok(Value::Undefined);
    }

    let url = args[0].coerce_to_string(activation)?;
    let url_lower = url.to_ascii_lowercase();

    if url_lower.starts_with(WStr::from_units(b"http://"))
        || url_lower.starts_with(WStr::from_units(b"https://"))
    {
        // HTTP(S) is for Flash Remoting, which is just POST requests to the URL.
        NetConnections::connect_to_flash_remoting(activation.context, this, url.to_string());
    } else {
        avm1_stub!(
            activation,
            "NetConnection",
            "connect",
            "with non-null, non-http command"
        );
    }

    Ok(Value::Undefined)
}
