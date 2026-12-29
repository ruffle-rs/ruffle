use crate::avm1::property_decl::{DeclContext, PropertyOrder, StaticDeclarations, SystemClass};
use crate::avm1::{Activation, Error, ExecutionReason, NativeObject, Object, Value};
use crate::config::NetworkingAccessMode;
use crate::context::UpdateContext;
use crate::display_object::TDisplayObject;
use crate::socket::SocketHandle;
use crate::string::AvmString;
use gc_arena::{Collect, Gc};
use ruffle_macros::istr;
use std::cell::{Cell, RefCell, RefMut};
use std::collections::VecDeque;

#[derive(Clone, Debug, Collect)]
#[collect(require_static)]
struct XmlSocketData {
    handle: Cell<Option<SocketHandle>>,
    /// Connection timeout in milliseconds.
    timeout: Cell<u32>,
    read_buffer: RefCell<VecDeque<u8>>,
}

#[derive(Copy, Clone, Debug, Collect)]
#[collect(no_drop)]
pub struct XmlSocket<'gc>(Gc<'gc, XmlSocketData>);

impl<'gc> XmlSocket<'gc> {
    pub fn handle(self) -> Option<SocketHandle> {
        self.0.handle.get()
    }

    pub fn set_handle(self, handle: SocketHandle) -> Option<SocketHandle> {
        self.0.handle.replace(Some(handle))
    }

    pub fn timeout(self) -> u32 {
        self.0.timeout.get()
    }

    pub fn set_timeout(self, new_timeout: u32) {
        // FIXME: Check if flash player clamps this to 250 milliseconds like AS3 sockets.
        self.0.timeout.set(new_timeout);
    }

    pub fn read_buffer(&self) -> RefMut<'_, VecDeque<u8>> {
        self.0.read_buffer.borrow_mut()
    }

    pub fn cast(value: Value<'gc>) -> Option<Self> {
        if let Value::Object(object) = value
            && let NativeObject::XmlSocket(xml_socket) = object.native()
        {
            return Some(xml_socket);
        }
        None
    }
}

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "timeout" => property(get_timeout, set_timeout);
    "close" => method(close);
    "connect" => method(connect);
    "send" => method(send);
    "onConnect" => method(on_connect; DONT_ENUM | DONT_DELETE);
    "onClose" => method(on_close; DONT_ENUM | DONT_DELETE);
    "onData" => method(on_data; DONT_ENUM | DONT_DELETE);
    "onXML" => method(on_xml; DONT_ENUM | DONT_DELETE);
};

pub fn create_class<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
) -> SystemClass<'gc> {
    let class = context.class(constructor, super_proto, PropertyOrder::PrototypeLast);
    context.define_properties_on(class.proto, PROTO_DECLS(context));
    class
}

fn get_timeout<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(xml_socket) = XmlSocket::cast(this.into()) {
        Ok(xml_socket.timeout().into())
    } else {
        Ok(Value::Undefined)
    }
}

fn set_timeout<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(xml_socket) = XmlSocket::cast(this.into()) {
        let timeout = args
            .get(0)
            .unwrap_or(&Value::Undefined)
            .coerce_to_u32(activation)?;

        xml_socket.set_timeout(timeout);
    }

    Ok(Value::Undefined)
}

pub fn close<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(xml_socket) = XmlSocket::cast(this.into())
        && let Some(handle) = xml_socket.handle()
    {
        activation.context.sockets.close(handle)
    }

    Ok(Value::Undefined)
}

pub fn connect<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    // Compatibility shim for old AS1 SWFs (notably the FFDK socket library
    // used by the MyCokeGames / CokeMusic Flash titles) that hijack
    // `XMLSocket.prototype.connect` via a `__proto__` chain on a custom class
    // WITHOUT ever calling `new XMLSocket()` first. e.g.:
    //
    //     FFDK.Socket = function (session) {
    //         this._session = session;
    //         this._status = "closed";
    //     };
    //     FFDK.Socket.prototype.__proto__ = XMLSocket.prototype;
    //     FFDK.Socket.prototype.connectXMLSocket = XMLSocket.prototype.connect;
    //     // ...
    //     FFDK.Socket.prototype.connect = function (host, port) {
    //         this._status = "opening";
    //         return this.connectXMLSocket(host, port); // <-- this call
    //     };
    //
    // Native Flash Player attached the underlying socket state lazily on the
    // first `connect()` call, so the call would still succeed even though the
    // constructor was never run on the instance. Ruffle's constructor-based
    // attach otherwise makes `XmlSocket::cast` below silently fail and the
    // function returns `Undefined`, which the SWF interprets as a connection
    // failure with no observable error.
    //
    // To preserve compatibility we lazily attach the native data when `this`
    // is a plain AS1 Object (i.e. has no other native attached). Objects that
    // already carry another native (Date, MovieClip, ...) are left alone, so
    // this shim cannot accidentally clobber unrelated state.
    if matches!(this.native(), NativeObject::None) {
        let xml_socket = XmlSocket(Gc::new(
            activation.gc(),
            XmlSocketData {
                handle: Cell::new(None),
                timeout: Cell::new(20000),
                read_buffer: RefCell::new(VecDeque::new()),
            },
        ));
        this.set_native(activation.gc(), NativeObject::XmlSocket(xml_socket));
    }

    if XmlSocket::cast(this.into()).is_some() {
        let host = args.get(0).copied().unwrap_or(Value::Null);
        let host = if matches!(host, Value::Null | Value::Undefined) {
            let movie = activation.base_clip().movie();

            if let Ok(url) = url::Url::parse(movie.url()) {
                if url.scheme() == "file" {
                    istr!("localhost").into()
                } else if let Some(domain) = url.domain() {
                    AvmString::new_utf8(activation.gc(), domain).into()
                } else {
                    // no domain?
                    istr!("localhost").into()
                }
            } else {
                tracing::error!("XMLSocket::connect: Unable to parse movie URL");
                // should we just bail here instead?
                Value::Undefined
            }
        } else {
            host
        };
        let host = host.coerce_to_string(activation)?;
        let port = args
            .get(1)
            .unwrap_or(&Value::Undefined)
            .coerce_to_u16(activation)?;

        if activation.context.allow_networking == NetworkingAccessMode::None {
            return Ok(false.into());
        }

        let UpdateContext {
            sockets, navigator, ..
        } = activation.context;

        sockets.connect_avm1(*navigator, this, host.to_utf8_lossy().into_owned(), port);

        // NOTE: At this point we do not know if the connection will succeed
        //       because connecting is an asynchronous process, so we just return true.
        return Ok(true.into());
    }

    Ok(Value::Undefined)
}

pub fn send<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(xml_socket) = XmlSocket::cast(this.into())
        && let Some(handle) = xml_socket.handle()
    {
        let mut data = args
            .get(0)
            .unwrap_or(&Value::Undefined)
            .coerce_to_string(activation)?
            .to_string()
            .into_bytes();

        // The string needs to end with a null byte.
        data.push(0);

        activation.context.sockets.send(handle, data);
    }

    Ok(Value::Undefined)
}

fn on_connect<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    // No-op by default
    Ok(Value::Undefined)
}

fn on_close<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    // No-op by default
    Ok(Value::Undefined)
}

fn on_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Ok(xml) = activation.instantiate_class_as_script([istr!("XML")], args) {
        let _ = this.call_method(istr!("onXML"), &[xml], activation, ExecutionReason::Special)?;
    } else {
        tracing::warn!("default XMLSocket.onData() received invalid XML; message ignored");
    }

    Ok(Value::Undefined)
}

fn on_xml<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    // No-op by default
    Ok(Value::Undefined)
}

fn constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let xml_socket = XmlSocket(Gc::new(
        activation.gc(),
        XmlSocketData {
            handle: Cell::new(None),
            // Default timeout is 20_000 milliseconds (20 seconds)
            timeout: Cell::new(20000),
            read_buffer: RefCell::new(VecDeque::new()),
        },
    ));

    this.set_native(activation.gc(), NativeObject::XmlSocket(xml_socket));

    Ok(Value::Undefined)
}
