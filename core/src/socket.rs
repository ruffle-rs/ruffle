use crate::avm1::{
    Activation as Avm1Activation, ActivationIdentifier, ExecutionReason, Object as Avm1Object,
    globals::xml_socket::XmlSocket,
};
use crate::avm2::object::{CertificateStatus, EventObject, SocketObject};
use crate::avm2::{Activation as Avm2Activation, Avm2};
use crate::avm2::{Object as Avm2Object, Value as Avm2Value};
use crate::backend::navigator::NavigatorBackend;
use crate::backend::navigator::{AcceptedSocket, DatagramEvent};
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
    /// The local and remote addresses of a connection. Sent before the
    /// connection is reported as connected.
    Addresses(SocketHandle, SocketAddr, SocketAddr),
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

    /// The sockets of `DatagramSocket` objects, indexed by id. The slot of a
    /// closed socket is left empty.
    datagrams: Vec<Option<Datagram<'gc>>>,

    /// The sockets of `ServerSocket` objects, indexed the same way.
    servers: Vec<Option<Server<'gc>>>,

    /// Data received on connections accepted by listening sockets.
    #[collect(require_static)]
    inbound: Vec<(SocketHandle, Receiver<Vec<u8>>)>,

    /// Actions delayed by one update. See `update_sockets`.
    #[collect(require_static)]
    held: Vec<SocketAction>,
}

/// The native side of a `ServerSocket` object.
#[derive(Collect)]
#[collect(no_drop)]
struct Server<'gc> {
    object: Avm2Object<'gc>,
    /// Sending a backlog starts listening. Dropping it closes the socket.
    #[collect(require_static)]
    start: Sender<i32>,
    #[collect(require_static)]
    connections: Receiver<AcceptedSocket>,
    /// The address the socket is bound to.
    #[collect(require_static)]
    local: SocketAddr,
}

/// The native side of a `DatagramSocket` object.
#[derive(Collect)]
#[collect(no_drop)]
struct Datagram<'gc> {
    object: Avm2Object<'gc>,
    #[collect(require_static)]
    outgoing: Sender<(SocketAddr, Vec<u8>)>,
    #[collect(require_static)]
    events: Receiver<DatagramEvent>,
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
            datagrams: vec![],
            servers: vec![],
            inbound: vec![],
            held: vec![],
        }
    }

    /// Binds a listening socket for a `ServerSocket` object and returns its id,
    /// or `None` if the backend could not bind it.
    pub fn bind_server(
        &mut self,
        backend: &mut dyn NavigatorBackend,
        object: Avm2Object<'gc>,
        address: SocketAddr,
    ) -> Option<usize> {
        let (start, start_receiver) = unbounded();
        let (connections_sender, connections) = unbounded();
        let local = backend.bind_server_socket(address, start_receiver, connections_sender)?;
        self.servers.push(Some(Server {
            object,
            start,
            connections,
            local,
        }));
        Some(self.servers.len() - 1)
    }

    pub fn listen_server(&mut self, id: usize, backlog: i32) {
        if let Some(Some(server)) = self.servers.get(id) {
            let _ = server.start.try_send(backlog);
        }
    }

    pub fn close_server(&mut self, id: usize) {
        if let Some(server) = self.servers.get_mut(id) {
            // Dropping the sender ends the backend's task.
            *server = None;
        }
    }

    pub fn server_port(&self, id: usize) -> u16 {
        match self.servers.get(id) {
            Some(Some(server)) => server.local.port(),
            _ => 0,
        }
    }

    /// Creates a `Socket` for each accepted connection and dispatches the
    /// `connect` event on its `ServerSocket`, then forwards the data received
    /// on accepted connections.
    fn update_servers(context: &mut UpdateContext<'gc>) {
        let mut accepted = vec![];
        for server in context.sockets.servers.iter().flatten() {
            while let Ok(connection) = server.connections.try_recv() {
                accepted.push((server.object, connection));
            }
        }

        for (server, connection) in accepted {
            let mut activation = Avm2Activation::from_nothing(context);
            let socket_class = activation.avm2().classes().socket;
            let Ok(object) = socket_class.construct(&mut activation, &[]) else {
                continue;
            };
            let Some(target) = object.as_object().and_then(|object| object.as_socket()) else {
                continue;
            };

            let socket = Socket::new(SocketKind::Avm2(target), connection.outgoing);
            socket.connected.set(true);
            let handle = activation.context.sockets.sockets.insert(socket);
            target.set_handle(handle);
            target.set_addresses(Some((connection.local, connection.remote)));
            activation
                .context
                .sockets
                .inbound
                .push((handle, connection.incoming));

            let event_class = activation.avm2().classes().serversocketconnectevent;
            let args = [
                Avm2Value::from(AvmString::new_utf8(activation.gc(), "connect")),
                false.into(),
                false.into(),
                object,
            ];
            let event = EventObject::from_class_and_args(&mut activation, event_class, &args);
            Avm2::dispatch_event(activation.context, event, server);
        }

        // Queue the data received on accepted connections with the other socket actions.
        let sockets = &mut context.sockets;
        let sender = sockets.sender.clone();
        let live = &sockets.sockets;
        sockets.inbound.retain(|(handle, incoming)| {
            if !live.contains_key(*handle) {
                // The socket was closed locally.
                return false;
            }
            loop {
                match incoming.try_recv() {
                    Ok(data) => {
                        let _ = sender.try_send(SocketAction::Data(*handle, data));
                    }
                    Err(async_channel::TryRecvError::Empty) => return true,
                    Err(async_channel::TryRecvError::Closed) => {
                        let _ = sender.try_send(SocketAction::Close(*handle));
                        return false;
                    }
                }
            }
        });
    }

    /// Binds a datagram socket for a `DatagramSocket` object and returns its id,
    /// or `None` if the backend could not bind it.
    pub fn bind_datagram(
        &mut self,
        backend: &mut dyn NavigatorBackend,
        object: Avm2Object<'gc>,
        address: SocketAddr,
    ) -> Option<usize> {
        let (outgoing, outgoing_receiver) = unbounded();
        let (events_sender, events) = unbounded();
        let local = backend.bind_datagram_socket(address, outgoing_receiver, events_sender)?;
        self.datagrams.push(Some(Datagram {
            object,
            outgoing,
            events,
            receiving: false,
            local,
        }));
        Some(self.datagrams.len() - 1)
    }

    pub fn receive_datagrams(&mut self, id: usize) {
        if let Some(Some(datagram)) = self.datagrams.get_mut(id) {
            datagram.receiving = true;
        }
    }

    pub fn send_datagram(&mut self, id: usize, to: SocketAddr, data: Vec<u8>) {
        if let Some(Some(datagram)) = self.datagrams.get(id) {
            let _ = datagram.outgoing.try_send((to, data));
        }
    }

    pub fn close_datagram(&mut self, id: usize) {
        if let Some(datagram) = self.datagrams.get_mut(id) {
            // Dropping the sender ends the backend's task.
            *datagram = None;
        }
    }

    pub fn datagram_port(&self, id: usize) -> u16 {
        match self.datagrams.get(id) {
            Some(Some(datagram)) => datagram.local.port(),
            _ => 0,
        }
    }

    /// Dispatches received datagrams to their `DatagramSocket` objects.
    fn update_datagrams(context: &mut UpdateContext<'gc>) {
        let mut arrived = vec![];
        for datagram in context.sockets.datagrams.iter_mut().flatten() {
            while let Ok(event) = datagram.events.try_recv() {
                match event {
                    DatagramEvent::Received { from, data } if datagram.receiving => {
                        arrived.push((datagram.object, datagram.local, from, data));
                    }
                    // A bound socket sends no other event, and datagrams received before
                    // `receive()` are dropped.
                    _ => {}
                }
            }
        }

        for (object, local, from, data) in arrived {
            let mut activation = Avm2Activation::from_nothing(context);

            let Ok(bytes) = activation
                .avm2()
                .classes()
                .bytearray
                .construct(&mut activation, &[])
            else {
                continue;
            };
            let bytes = bytes.as_object().unwrap();
            {
                let mut storage = bytes.as_bytearray_mut().unwrap();
                storage.set_length(data.len());
                storage.bytes_mut().copy_from_slice(&data);
            }

            let text =
                |activation: &mut Avm2Activation<'_, 'gc>, value: String| -> Avm2Value<'gc> {
                    AvmString::new_utf8(activation.gc(), value).into()
                };
            let (local_address, local_port) = (local.ip().to_string(), local.port());
            let args = [
                text(&mut activation, "data".to_string()),
                false.into(),
                false.into(),
                text(&mut activation, from.ip().to_string()),
                i32::from(from.port()).into(),
                text(&mut activation, local_address),
                i32::from(local_port).into(),
                bytes.into(),
            ];
            let class = activation.avm2().classes().datagramsocketdataevent;
            let event = EventObject::from_class_and_args(&mut activation, class, &args);
            Avm2::dispatch_event(activation.context, event, object);
        }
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
        self.inbound.clear();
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
        Self::update_datagrams(context);

        // Apply address updates first, so that the handler of a `ServerSocket`
        // connect event can already read the addresses of the client socket.
        let mut arrived = vec![];
        while let Ok(action) = context.sockets.receiver.try_recv() {
            match action {
                SocketAction::Addresses(handle, local, remote) => {
                    if let Some(Socket {
                        target: SocketKind::Avm2(target),
                        ..
                    }) = context.sockets.sockets.get(handle)
                    {
                        target.set_addresses(Some((local, remote)));
                    }
                }
                other => arrived.push(other),
            }
        }

        Self::update_servers(context);
        // `update_servers` may have queued more actions.
        while let Ok(action) = context.sockets.receiver.try_recv() {
            arrived.push(action);
        }

        // NOTE: While a listening socket exists, connect events are delayed by one
        // update, along with any action that follows them. This way a movie that
        // connects to its own listening socket gets the `ServerSocket` connect
        // event before the `Socket` connect event, which is the order in AIR.
        let mut actions = std::mem::take(&mut context.sockets.held);
        let listening = context.sockets.servers.iter().any(Option::is_some);
        let mut holding = false;

        for action in arrived {
            if listening && matches!(action, SocketAction::Connect(_, ConnectionState::Connected)) {
                holding = true;
            }
            if holding {
                context.sockets.held.push(action);
            } else {
                actions.push(action)
            }
        }

        for action in actions {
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
                SocketAction::Addresses(handle, local, remote) => {
                    if let Some(Socket {
                        target: SocketKind::Avm2(target),
                        ..
                    }) = context.sockets.sockets.get(handle)
                    {
                        target.set_addresses(Some((local, remote)));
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
                            target.set_addresses(None);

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
