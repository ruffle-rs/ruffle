use crate::avm1::{
    Activation as Avm1Activation, ActivationIdentifier, ExecutionReason, Object as Avm1Object,
    globals::xml_socket::XmlSocket,
};
use crate::avm2::object::{
    CertificateStatus, DatagramSocketObject, EventObject, ServerSocketObject, SocketObject,
};
use crate::avm2::{Activation as Avm2Activation, Avm2};
use crate::backend::navigator::{AcceptedSocket, NavigatorBackend};
use crate::context::UpdateContext;
use crate::string::AvmString;
use std::net::SocketAddr;

use async_channel::{Receiver, Sender, unbounded};
use gc_arena::Collect;
use ruffle_macros::istr;
use slotmap::{SlotMap, new_key_type};
use std::{
    cell::{Cell, RefCell},
    time::Duration,
};

new_key_type! {
    pub struct SocketHandle;
    pub struct DatagramHandle;
    pub struct ServerHandle;
}

#[derive(Copy, Clone, Collect)]
#[collect(no_drop)]
enum SocketKind<'gc> {
    Avm2(SocketObject<'gc>),
    Avm1(Avm1Object<'gc>),
}

#[derive(Collect)]
#[collect(no_drop)]
struct Socket<'gc> {
    target: SocketKind<'gc>,
    sender: RefCell<Sender<Vec<u8>>>,
    connected: Cell<bool>,
}

impl<'gc> Socket<'gc> {
    fn new(target: SocketKind<'gc>, sender: Sender<Vec<u8>>) -> Self {
        Self {
            target,
            sender: RefCell::new(sender),
            connected: Cell::new(false),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Connected,
    Failed,
    TimedOut,
    /// A secure socket reached the server, but the TLS handshake failed.
    InvalidCertificate,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SocketAction {
    Connect(SocketHandle, ConnectionState),
    Data(SocketHandle, Vec<u8>),
    Close(SocketHandle),
    /// A datagram socket received a datagram from an address.
    Datagram(DatagramHandle, SocketAddr, Vec<u8>),
    /// The local and remote addresses of a connection. Sent before the
    /// connection is reported as connected.
    Addresses(SocketHandle, SocketAddr, SocketAddr),
    /// A listening socket accepted a connection.
    Accepted(ServerHandle, AcceptedSocket),
}

impl SocketAction {
    /// The connection this action is about.
    fn socket(&self) -> Option<SocketHandle> {
        match self {
            Self::Connect(handle, _)
            | Self::Data(handle, _)
            | Self::Close(handle)
            | Self::Addresses(handle, _, _) => Some(*handle),
            Self::Datagram(..) | Self::Accepted(..) => None,
        }
    }
}

/// Manages the collection of Sockets.
#[derive(Collect)]
#[collect(no_drop)]
pub struct Sockets<'gc> {
    sockets: SlotMap<SocketHandle, Socket<'gc>>,

    #[collect(require_static)]
    receiver: Receiver<SocketAction>,
    #[collect(require_static)]
    sender: Sender<SocketAction>,

    datagrams: SlotMap<DatagramHandle, Datagram<'gc>>,

    servers: SlotMap<ServerHandle, Server<'gc>>,

    /// Actions held back until the next update. See `update_sockets`.
    #[collect(require_static)]
    held: Vec<SocketAction>,
}

/// The native side of a `ServerSocket` object.
#[derive(Collect)]
#[collect(no_drop)]
struct Server<'gc> {
    object: ServerSocketObject<'gc>,
    /// Sending a backlog starts listening. Dropping it closes the socket.
    #[collect(require_static)]
    start: Sender<i32>,
    /// The address the socket is bound to.
    #[collect(require_static)]
    local: SocketAddr,
}

/// The native side of a `DatagramSocket` object.
#[derive(Collect)]
#[collect(no_drop)]
struct Datagram<'gc> {
    object: DatagramSocketObject<'gc>,
    #[collect(require_static)]
    outgoing: Sender<(SocketAddr, Vec<u8>)>,
    /// Whether `receive()` was called. Datagrams received before that are dropped.
    receiving: bool,
    /// The address the socket is bound to.
    #[collect(require_static)]
    local: SocketAddr,
}

impl<'gc> Sockets<'gc> {
    pub fn empty() -> Self {
        let (sender, receiver) = unbounded();

        Self {
            sockets: SlotMap::with_key(),
            receiver,
            sender,
            datagrams: SlotMap::with_key(),
            servers: SlotMap::with_key(),
            held: vec![],
        }
    }

    /// Binds a datagram socket for a `DatagramSocket` object. Returns `false`
    /// if the backend could not bind it.
    pub fn bind_datagram(
        &mut self,
        backend: &mut dyn NavigatorBackend,
        object: DatagramSocketObject<'gc>,
        address: SocketAddr,
    ) -> bool {
        let (outgoing, outgoing_receiver) = unbounded();
        let handle = self.datagrams.insert(Datagram {
            object,
            outgoing,
            receiving: false,
            local: address,
        });
        match backend.bind_datagram_socket(address, handle, outgoing_receiver, self.sender.clone())
        {
            Some(local) => {
                self.datagrams[handle].local = local;
                object.set_handle(Some(handle));
                true
            }
            None => {
                self.datagrams.remove(handle);
                false
            }
        }
    }

    pub fn receive_datagrams(&mut self, handle: DatagramHandle) {
        if let Some(datagram) = self.datagrams.get_mut(handle) {
            datagram.receiving = true;
        }
    }

    pub fn send_datagram(&self, handle: DatagramHandle, to: SocketAddr, data: Vec<u8>) {
        if let Some(datagram) = self.datagrams.get(handle) {
            let _ = datagram.outgoing.try_send((to, data));
        }
    }

    pub fn close_datagram(&mut self, handle: DatagramHandle) {
        // Dropping the sender ends the backend's task.
        if let Some(datagram) = self.datagrams.remove(handle) {
            datagram.object.set_handle(None);
        }
    }

    /// The address a datagram socket is bound to.
    pub fn datagram_address(&self, handle: DatagramHandle) -> Option<SocketAddr> {
        self.datagrams.get(handle).map(|datagram| datagram.local)
    }

    /// Binds a listening socket for a `ServerSocket` object. Returns `false`
    /// if the backend could not bind it.
    pub fn bind_server(
        &mut self,
        backend: &mut dyn NavigatorBackend,
        object: ServerSocketObject<'gc>,
        address: SocketAddr,
    ) -> bool {
        let (start, start_receiver) = unbounded();
        let handle = self.servers.insert(Server {
            object,
            start,
            local: address,
        });
        match backend.bind_server_socket(address, handle, start_receiver, self.sender.clone()) {
            Some(local) => {
                self.servers[handle].local = local;
                object.set_handle(Some(handle));
                true
            }
            None => {
                self.servers.remove(handle);
                false
            }
        }
    }

    pub fn listen_server(&self, handle: ServerHandle, backlog: i32) {
        if let Some(server) = self.servers.get(handle) {
            let _ = server.start.try_send(backlog);
        }
    }

    pub fn close_server(&mut self, handle: ServerHandle) {
        // Dropping the sender ends the backend's task.
        if let Some(server) = self.servers.remove(handle) {
            server.object.set_handle(None);
        }
    }

    /// The address a listening socket is bound to.
    pub fn server_address(&self, handle: ServerHandle) -> Option<SocketAddr> {
        self.servers.get(handle).map(|server| server.local)
    }

    /// Whether a socket is connected to one of the movie's own listening sockets.
    fn connects_to_own_server(&self, handle: SocketHandle) -> bool {
        let Some(Socket {
            target: SocketKind::Avm2(target),
            ..
        }) = self.sockets.get(handle)
        else {
            return false;
        };
        let Some((_, remote)) = target.addresses() else {
            return false;
        };
        self.servers.values().any(|server| {
            server.local.port() == remote.port()
                && (server.local.ip().is_unspecified() || server.local.ip() == remote.ip())
        })
    }

    pub fn connect_avm2(
        &mut self,
        backend: &mut dyn NavigatorBackend,
        target: SocketObject<'gc>,
        host: String,
        port: u16,
    ) {
        let (sender, receiver) = unbounded();

        let socket = Socket::new(SocketKind::Avm2(target), sender);
        let handle = self.sockets.insert(socket);

        // NOTE: This call will send SocketAction::Connect to sender with connection status.
        backend.connect_socket(
            sanitize_host(&host).to_string(),
            port,
            Duration::from_millis(target.timeout().into()),
            target.is_secure(),
            handle,
            receiver,
            self.sender.clone(),
        );

        if let Some(existing_handle) = target.set_handle(handle) {
            // As written in the AS3 docs, we are supposed to close the existing connection,
            // when a new one is created.
            self.close(existing_handle)
        }
    }

    pub fn connect_avm1(
        &mut self,
        backend: &mut dyn NavigatorBackend,
        target: Avm1Object<'gc>,
        host: String,
        port: u16,
    ) {
        let (sender, receiver) = unbounded();

        let xml_socket = match XmlSocket::cast(target.into()) {
            Some(xml_socket) => xml_socket,
            None => return,
        };

        let socket = Socket::new(SocketKind::Avm1(target), sender);
        let handle = self.sockets.insert(socket);

        // NOTE: This call will send SocketAction::Connect to sender with connection status.
        backend.connect_socket(
            sanitize_host(&host).to_string(),
            port,
            Duration::from_millis(xml_socket.timeout().into()),
            false,
            handle,
            receiver,
            self.sender.clone(),
        );

        if let Some(existing_handle) = xml_socket.set_handle(handle) {
            // NOTE: AS2 docs don't specify what happens when connect is called with open connection,
            //       but we will close the existing connection anyway.
            self.close(existing_handle)
        }
    }

    pub fn is_connected(&self, handle: SocketHandle) -> bool {
        if let Some(socket) = self.sockets.get(handle) {
            socket.connected.get()
        } else {
            false
        }
    }

    pub fn send(&mut self, handle: SocketHandle, data: Vec<u8>) {
        if let Some(Socket { sender, .. }) = self.sockets.get_mut(handle) {
            // We use an unbounded socket, so this should only ever error if the channel is closed
            // (the receiver was dropped)
            if let Err(e) = sender.borrow().try_send(data) {
                tracing::error!("Failed to send data to socket: {:?}", e);
            }
        }
    }

    pub fn close_all(&mut self) {
        self.datagrams.clear();
        self.servers.clear();
        self.held.clear();
        for (_, socket) in self.sockets.drain() {
            Self::close_internal(socket);
        }
    }

    pub fn close(&mut self, handle: SocketHandle) {
        if let Some(socket) = self.sockets.remove(handle) {
            Self::close_internal(socket);
        }
    }

    fn close_internal(socket: Socket) {
        let Socket {
            sender,
            target,
            connected: _,
        } = socket;

        drop(sender); // NOTE: By dropping the sender, the reading task will close automatically.

        // Clear the buffers if the connection was closed.
        match target {
            SocketKind::Avm1(target) => {
                let target = XmlSocket::cast(target.into()).expect("target should be XmlSocket");

                target.read_buffer().clear();
            }
            SocketKind::Avm2(target) => {
                target.read_buffer().clear();
                target.write_buffer().clear();
                target.set_addresses(None);
            }
        }
    }

    pub fn update_sockets(context: &mut UpdateContext<'gc>) {
        // Actions held back by the last update come first, and aren't held again.
        let held = std::mem::take(&mut context.sockets.held);
        let mut actions: Vec<_> = held.into_iter().map(|action| (action, false)).collect();
        while let Ok(action) = context.sockets.receiver.try_recv() {
            // Addresses are applied first, so that the handler of a `ServerSocket`
            // connect event can already read the addresses of the client socket.
            if let SocketAction::Addresses(handle, local, remote) = action {
                if let Some(Socket {
                    target: SocketKind::Avm2(target),
                    ..
                }) = context.sockets.sockets.get(handle)
                {
                    target.set_addresses(Some((local, remote)));
                }
                continue;
            }
            actions.push((action, true));
        }

        // NOTE: A connection to one of the movie's own listening sockets is
        // reported one update late, along with what follows on that socket.
        // This way the `ServerSocket` connect event comes before the `Socket`
        // connect event, as in AIR.
        let mut holding = vec![];

        for (action, may_hold) in actions {
            if let Some(handle) = action.socket()
                && (holding.contains(&handle)
                    || (may_hold
                        && matches!(action, SocketAction::Connect(_, ConnectionState::Connected))
                        && context.sockets.connects_to_own_server(handle)))
            {
                holding.push(handle);
                context.sockets.held.push(action);
                continue;
            }

            match action {
                SocketAction::Connect(handle, ConnectionState::Connected) => {
                    let target = match context.sockets.sockets.get(handle) {
                        Some(socket) => {
                            socket.connected.set(true);
                            socket.target
                        }
                        // Socket must have been closed before we could send event.
                        None => continue,
                    };

                    match target {
                        SocketKind::Avm2(target) => {
                            if target.is_secure() {
                                // The backend only reports a secure socket as connected
                                // once the server's certificate has been checked.
                                target.set_certificate_status(CertificateStatus::Trusted);
                            }

                            let activation = Avm2Activation::from_nothing(context);

                            let connect_evt =
                                EventObject::bare_default_event(activation.context, "connect");
                            Avm2::dispatch_event(activation.context, connect_evt, target.into());
                        }
                        SocketKind::Avm1(target) => {
                            let mut activation = Avm1Activation::from_stub(
                                context,
                                ActivationIdentifier::root("[XMLSocket]"),
                            );

                            let _ = target.call_method(
                                istr!("onConnect"),
                                &[true.into()],
                                &mut activation,
                                ExecutionReason::Special,
                            );
                        }
                    }
                }
                SocketAction::Connect(
                    handle,
                    state @ (ConnectionState::Failed
                    | ConnectionState::TimedOut
                    | ConnectionState::InvalidCertificate),
                ) => {
                    let target = match context.sockets.sockets.get(handle) {
                        Some(socket) => socket.target,
                        // Socket must have been closed before we could send event.
                        None => continue,
                    };

                    match target {
                        SocketKind::Avm2(target) => {
                            if state == ConnectionState::InvalidCertificate {
                                target.set_certificate_status(CertificateStatus::Invalid);
                            }

                            let mut activation = Avm2Activation::from_nothing(context);

                            let io_error_evt = EventObject::io_error_event(
                                &mut activation,
                                "Error #2031: Socket Error.",
                                2031,
                            );

                            Avm2::dispatch_event(activation.context, io_error_evt, target.into());
                        }
                        // TODO: Not sure if avm1 xmlsocket has a way to notify a error. (Probably should just fire connect event with success as false).
                        SocketKind::Avm1(target) => {
                            let mut activation = Avm1Activation::from_stub(
                                context,
                                ActivationIdentifier::root("[XMLSocket]"),
                            );

                            let _ = target.call_method(
                                istr!("onConnect"),
                                &[false.into()],
                                &mut activation,
                                ExecutionReason::Special,
                            );
                        }
                    }
                }
                SocketAction::Data(handle, data) => {
                    let target = match context.sockets.sockets.get(handle) {
                        Some(socket) => socket.target,
                        // Socket must have been closed before we could send event.
                        None => continue,
                    };

                    match target {
                        SocketKind::Avm2(target) => {
                            let mut activation = Avm2Activation::from_nothing(context);

                            let bytes_loaded = data.len();
                            target.read_buffer().extend(data);

                            let progress_evt = EventObject::progress_event(
                                &mut activation,
                                "socketData",
                                bytes_loaded,
                                0, // NOTE: bytesTotal is not used by socketData event.
                            );

                            Avm2::dispatch_event(activation.context, progress_evt, target.into());
                        }
                        SocketKind::Avm1(target) => {
                            let mut activation = Avm1Activation::from_stub(
                                context,
                                ActivationIdentifier::root("[XMLSocket]"),
                            );

                            // NOTE: This is enforced in connect_avm1() function.
                            let xml_socket =
                                XmlSocket::cast(target.into()).expect("target should be XmlSocket");

                            // The read buffer should never contain null bytes at this point,
                            // since they are always processed immediately. Therefore, we
                            // only need to check the new data for null bytes.
                            let has_null = data.contains(&0);
                            xml_socket.read_buffer().extend(data);

                            if has_null {
                                // Process complete messages (null-terminated) one at a time.
                                // We release the buffer borrow before each AS call to avoid
                                // conflicts if AS code accesses the socket.
                                loop {
                                    let message = {
                                        let buffer = &mut *xml_socket.read_buffer();
                                        match buffer.iter().position(|&b| b == 0) {
                                            Some(pos) => {
                                                let msg: Vec<u8> = buffer.drain(..=pos).collect();
                                                Some(AvmString::new_utf8_bytes(
                                                    activation.gc(),
                                                    &msg[..msg.len() - 1],
                                                ))
                                            }
                                            None => None,
                                        }
                                    };

                                    match message {
                                        Some(msg) => {
                                            let _ = target.call_method(
                                                istr!("onData"),
                                                &[msg.into()],
                                                &mut activation,
                                                ExecutionReason::Special,
                                            );
                                        }
                                        None => break,
                                    }
                                }
                            }
                        }
                    }
                }
                SocketAction::Close(handle) => {
                    let target = match context.sockets.sockets.remove(handle) {
                        Some(socket) => {
                            socket.connected.set(false);
                            socket.target
                        }
                        // Socket must have been closed before we could send event.
                        None => continue,
                    };

                    match target {
                        SocketKind::Avm2(target) => {
                            // Clear the buffers if the connection was closed.
                            target.read_buffer().clear();
                            target.write_buffer().clear();

                            let close_evt = EventObject::bare_default_event(context, "close");
                            Avm2::dispatch_event(context, close_evt, target.into());
                        }
                        SocketKind::Avm1(target) => {
                            let mut activation = Avm1Activation::from_stub(
                                context,
                                ActivationIdentifier::root("[XMLSocket]"),
                            );

                            // Clear the read buffer if the connection was closed.
                            let socket =
                                XmlSocket::cast(target.into()).expect("target should be XmlSocket");

                            socket.read_buffer().clear();

                            let _ = target.call_method(
                                istr!("onClose"),
                                &[],
                                &mut activation,
                                ExecutionReason::Special,
                            );
                        }
                    }
                }
                SocketAction::Datagram(handle, from, data) => {
                    let Some(datagram) = context.sockets.datagrams.get(handle) else {
                        // The socket was closed.
                        continue;
                    };
                    // Datagrams received before `receive()` are dropped.
                    if !datagram.receiving {
                        continue;
                    }
                    let (object, local) = (datagram.object, datagram.local);

                    let mut activation = Avm2Activation::from_nothing(context);
                    let event =
                        EventObject::datagram_socket_data_event(&mut activation, from, local, data);
                    Avm2::dispatch_event(activation.context, event, object.into());
                }
                // Applied as they arrive, above.
                SocketAction::Addresses(..) => {}
                SocketAction::Accepted(server, accepted) => {
                    // Dropping a connection to a socket that was closed closes it.
                    let Some(server) = context.sockets.servers.get(server) else {
                        continue;
                    };
                    let server = server.object;

                    let mut activation = Avm2Activation::from_nothing(context);
                    let socket_class = activation.avm2().classes().socket;
                    let Ok(client) = socket_class.construct(&mut activation, &[]) else {
                        continue;
                    };
                    let Some(target) = client.as_object().and_then(|client| client.as_socket())
                    else {
                        continue;
                    };

                    let socket = Socket::new(SocketKind::Avm2(target), accepted.outgoing);
                    socket.connected.set(true);
                    let handle = activation.context.sockets.sockets.insert(socket);
                    target.set_handle(handle);
                    target.set_addresses(Some((accepted.local, accepted.remote)));
                    let _ = accepted.attach.try_send(handle);

                    let event =
                        EventObject::server_socket_connect_event(&mut activation, target.into());
                    Avm2::dispatch_event(activation.context, event, server.into());
                }
            }
        }
    }
}

/// Flash treats a socket host as a cstring, and stops reading at a null byte.
/// We need to account for this here.
fn sanitize_host(host: &str) -> &str {
    host.split('\0').next().unwrap()
}

#[cfg(test)]
mod tests {
    use super::sanitize_host;

    #[test]
    fn truncate_host_at_null() {
        assert_eq!(
            sanitize_host("1.2.3.4\0nonsense that gets dropped\0"),
            "1.2.3.4"
        );
        assert_eq!(sanitize_host("\0nonsense"), "");
        assert_eq!(sanitize_host("host\0"), "host");
    }

    #[test]
    fn normal_host() {
        assert_eq!(sanitize_host("1.2.3.4"), "1.2.3.4");
    }
}
