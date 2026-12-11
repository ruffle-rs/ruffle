//! LocalConnection class

use crate::avm1::activation::Activation;
use crate::avm1::amf::{
    Amf0ReferenceCache, DeserializationContext, SerializationContext,
    deserialize_local_connection_value, serialize_arguments_with_shared_references,
};
use crate::avm1::error::Error;
use crate::avm1::property_decl::{DeclContext, PropertyOrder, StaticDeclarations, SystemClass};
use crate::avm1::{ActivationIdentifier, Avm1, ExecutionReason, NativeObject, Object, Value};
use crate::avm1_stub;
use crate::context::UpdateContext;
use crate::display_object::TDisplayObject;
use crate::local_connection::{LocalConnectionHandle, LocalConnections};
use crate::string::AvmString;
use flash_lso::types::Value as AmfValue;
use gc_arena::{Collect, Gc};
use ruffle_macros::istr;
use std::cell::RefCell;

#[derive(Debug, Collect)]
#[collect(require_static)]
struct LocalConnectionData {
    handle: RefCell<Option<LocalConnectionHandle>>,
}

#[derive(Copy, Clone, Debug, Collect)]
#[collect(no_drop)]
pub struct LocalConnection<'gc>(Gc<'gc, LocalConnectionData>);

impl<'gc> LocalConnection<'gc> {
    pub fn cast(value: Value<'gc>) -> Option<Self> {
        if let Value::Object(object) = value
            && let NativeObject::LocalConnection(local_connection) = object.native()
        {
            return Some(local_connection);
        }
        None
    }

    pub fn is_connected(self) -> bool {
        self.0.handle.borrow().is_some()
    }

    pub fn connect(
        self,
        activation: &mut Activation<'_, 'gc>,
        name: AvmString<'gc>,
        this: Object<'gc>,
    ) -> bool {
        if self.is_connected() {
            return false;
        }

        let connection_handle = activation.context.local_connections.connect(
            &LocalConnections::get_domain(activation.context.root_swf.url()),
            this,
            &name,
        );
        let result = connection_handle.is_some();
        *self.0.handle.borrow_mut() = connection_handle;
        result
    }

    pub fn disconnect(self, activation: &mut Activation<'_, 'gc>) {
        if let Some(conn_handle) = self.0.handle.take() {
            activation.context.local_connections.close(conn_handle);
        }
    }

    pub fn send_status(
        context: &mut UpdateContext<'gc>,
        this: Object<'gc>,
        status: AvmString<'gc>,
    ) -> Result<(), Error<'gc>> {
        let Some(root_clip) = context.stage.root_clip() else {
            tracing::warn!("Ignored LocalConnection callback as there's no root movie");
            return Ok(());
        };
        let mut activation = Activation::from_nothing(
            context,
            ActivationIdentifier::root("[LocalConnection onStatus]"),
            root_clip,
        );
        let constructor = activation.prototypes().object_constructor;
        let event = constructor
            .construct(&mut activation, &[])?
            .coerce_to_object_or_bare(&mut activation)?;
        event.set(istr!("level"), status, &mut activation)?;
        this.call_method(
            istr!("onStatus"),
            &[event.into()],
            &mut activation,
            ExecutionReason::Special,
        )?;
        Ok(())
    }

    pub fn run_method(
        context: &mut UpdateContext<'gc>,
        this: Object<'gc>,
        method_name: AvmString<'gc>,
        amf_arguments: Vec<AmfValue>,
    ) -> Result<(), Error<'gc>> {
        let Some(root_clip) = context.stage.root_clip() else {
            tracing::warn!("Ignored LocalConnection callback as there's no root movie");
            return Ok(());
        };
        let mut activation = Activation::from_nothing(
            context,
            ActivationIdentifier::root("[LocalConnection call]"),
            root_clip,
        );
        let mut args = Vec::with_capacity(amf_arguments.len());
        let mut deferred_dates = Vec::new();
        let mut reference_cache = Amf0ReferenceCache::default();
        for (argument_index, arg) in amf_arguments.iter().enumerate().rev() {
            reference_cache.set_current_argument_index(argument_index);
            args.push(deserialize_local_connection_value(
                &mut activation,
                arg,
                DeserializationContext::LocalConnection,
                &mut deferred_dates,
                &mut reference_cache,
            ));
        }
        args.reverse();
        let callback_result = this.call_method(
            method_name,
            &args,
            &mut activation,
            ExecutionReason::Special,
        );
        if let Err(error) = callback_result {
            Avm1::handle_error(&mut activation, error);
            return Ok(());
        }

        // Flash initializes script-defined Date objects after the receiving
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

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "connect" => method(connect; DONT_DELETE | DONT_ENUM);
    "send" => method(send; DONT_DELETE | DONT_ENUM);
    "close" => method(close; DONT_DELETE | DONT_ENUM);
    "domain" => method(domain; DONT_DELETE | DONT_ENUM);
    "isPerUser" => property(is_per_user; DONT_DELETE | DONT_ENUM);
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
    this.set_native(
        activation.gc(),
        NativeObject::LocalConnection(LocalConnection(Gc::new(
            activation.gc(),
            LocalConnectionData {
                handle: RefCell::new(None),
            },
        ))),
    );
    Ok(this.into())
}

pub fn domain<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let movie = activation.base_clip().movie();
    let domain = LocalConnections::get_domain(movie.url());

    Ok(Value::String(AvmString::new_utf8(activation.gc(), domain)))
}

pub fn connect<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(Value::String(connection_name)) = args.get(0) else {
        // This is deliberately not a coercion, Flash tests the type
        return Ok(false.into());
    };
    if connection_name.is_empty() || connection_name.contains(b':') {
        return Ok(false.into());
    }

    if let Some(local_connection) = LocalConnection::cast(this.into()) {
        return Ok(local_connection
            .connect(activation, *connection_name, this)
            .into());
    }

    Ok(Value::Undefined)
}

pub fn send<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(Value::String(connection_name)) = args.get(0) else {
        // This is deliberately not a coercion, Flash tests the type
        return Ok(false.into());
    };
    let Some(Value::String(method_name)) = args.get(1) else {
        // This is deliberately not a coercion, Flash tests the type
        return Ok(false.into());
    };

    if connection_name.is_empty() || method_name.is_empty() {
        return Ok(false.into());
    }

    if method_name == b"send"
        || method_name == b"connect"
        || method_name == b"close"
        || method_name == b"allowDomain"
        || method_name == b"allowInsecureDomain"
        || method_name == b"domain"
    {
        return Ok(false.into());
    }

    let mut serialization_error = None;
    let amf_arguments = serialize_arguments_with_shared_references(
        activation,
        &args[2..],
        SerializationContext::LocalConnection,
        &mut serialization_error,
    )?;

    activation.context.local_connections.send(
        &LocalConnections::get_domain(activation.context.root_swf.url()),
        this,
        *connection_name,
        *method_name,
        amf_arguments,
    );

    if let Some(error) = serialization_error {
        return Err(error);
    }
    Ok(true.into())
}

pub fn close<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(local_connection) = LocalConnection::cast(this.into()) {
        local_connection.disconnect(activation);
    }
    Ok(Value::Undefined)
}

pub fn is_per_user<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "LocalConnection", "isPerUser");
    Ok(Value::Undefined)
}
