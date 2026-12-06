use crate::Player;
use crate::avm1::Object as Avm1Object;
use crate::avm1::globals::netconnection::NetConnection as Avm1NetConnectionObject;
use crate::avm2::object::{
    NetConnectionObject as Avm2NetConnectionObject, NetGroupObject,
    ResponderObject as Avm2ResponderObject,
};
use crate::avm2::object::{ScriptObject as Avm2ScriptObject, TObject as _};
use crate::avm2::{
    Activation as Avm2Activation, Avm2, EventObject as Avm2EventObject, Object as Avm2Object,
    Value as Avm2Value,
};
use crate::backend::navigator::{
    DatagramEvent, ErrorResponse, FetchReason, NavigatorBackend, OwnedFuture, Request,
};
use crate::context::UpdateContext;
use crate::loader::Error;
use crate::player::PlayerRuntime;
use crate::string::AvmString;
use flash_lso::amf0::read::AMF0Decoder;
use flash_lso::amf3::read::AMF3Decoder;
use flash_lso::packet::{Header, Message, Packet};
use flash_lso::types::{AMFVersion, Value as AmfValue};
use gc_arena::{Collect, DynamicRoot, Gc, Rootable};
use rand::{TryRng, rngs::SysRng};
use ruffle_rtmfp::{Event as RtmfpEvent, GroupId, RandomError};
use slotmap::{SlotMap, new_key_type};
use std::fmt::{Debug, Formatter};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use web_time::Instant;

new_key_type! {
    pub struct NetConnectionHandle;
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResponderCallback {
    Result,
    Status,
}

#[derive(Clone)]
pub enum ResponderHandle {
    Avm2(DynamicRoot<Rootable![Avm2ResponderObject<'_>]>),
    Avm1(DynamicRoot<Rootable![Avm1Object<'_>]>),
}

impl Debug for ResponderHandle {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ResponderHandle::Avm2(_) => write!(f, "ResponderHandle::Avm2"),
            ResponderHandle::Avm1(_) => write!(f, "ResponderHandle::Avm1"),
        }
    }
}

impl ResponderHandle {
    pub fn call(
        &self,
        context: &mut UpdateContext<'_>,
        callback: ResponderCallback,
        message: AmfValue,
    ) {
        match self {
            ResponderHandle::Avm2(handle) => {
                let object = context.dynamic_root.fetch(handle);
                let mut activation = Avm2Activation::from_nothing(context);

                if let Err(err) = object.send_callback(&mut activation, callback, &message) {
                    Avm2::uncaught_error(
                        &mut activation,
                        None, // TODO we need to set this, but how?
                        err,
                        "Error running AVM2 NetConnection callback",
                    );
                }
            }
            ResponderHandle::Avm1(handle) => {
                let object = context.dynamic_root.fetch(handle);
                if let Err(e) =
                    Avm1NetConnectionObject::send_callback(context, *object, callback, &message)
                {
                    tracing::error!("Unhandled error sending {callback:?} callback: {e}");
                }
            }
        }
    }
}

#[derive(Copy, Clone, Collect)]
#[collect(no_drop)]
pub enum NetConnectionObject<'gc> {
    Avm2(Avm2NetConnectionObject<'gc>),
    Avm1(Avm1Object<'gc>),
}

impl NetConnectionObject<'_> {
    pub fn set_handle(&self, handle: Option<NetConnectionHandle>) -> Option<NetConnectionHandle> {
        match self {
            NetConnectionObject::Avm2(object) => object.set_handle(handle),
            NetConnectionObject::Avm1(object) => {
                if let Some(net_connection) = Avm1NetConnectionObject::cast((*object).into()) {
                    net_connection.set_handle(handle)
                } else {
                    None
                }
            }
        }
    }
}

impl<'gc> From<Avm2NetConnectionObject<'gc>> for NetConnectionObject<'gc> {
    fn from(value: Avm2NetConnectionObject<'gc>) -> Self {
        NetConnectionObject::Avm2(value)
    }
}

impl<'gc> From<Avm1Object<'gc>> for NetConnectionObject<'gc> {
    fn from(value: Avm1Object<'gc>) -> Self {
        NetConnectionObject::Avm1(value)
    }
}

/// Manages the collection of NetConnections.
#[derive(Collect)]
#[collect(no_drop)]
pub struct NetConnections<'gc> {
    connections: SlotMap<NetConnectionHandle, NetConnection<'gc>>,
}

impl Default for NetConnections<'_> {
    fn default() -> Self {
        Self {
            connections: SlotMap::with_key(),
        }
    }
}

/// The group address of a peer, which members of a group identify each other
/// by: the SHA-256 hash of the peer ID after its length and a type byte.
pub fn group_address(peer_id: &[u8]) -> String {
    // NOTE: Peer IDs are 32 bytes; the length of a longer one wraps around.
    let mut tagged = vec![(peer_id.len() as u8).wrapping_add(1), 0x0f];
    tagged.extend_from_slice(peer_id);
    ruffle_rtmfp::util::hex(&ruffle_rtmfp::crypto::sha256(&tagged))
}

impl<'gc> NetConnections<'gc> {
    pub fn connect_to_local<O: Into<NetConnectionObject<'gc>>>(
        context: &mut UpdateContext<'gc>,
        target: O,
    ) {
        let target = target.into();
        let connection = NetConnection {
            object: target,
            protocol: NetConnectionProtocol::Local,
            groups: vec![],
        };
        let handle = context.net_connections.connections.insert(connection);

        if let Some(existing_handle) = target.set_handle(Some(handle)) {
            NetConnections::close(context, existing_handle, false);
        }

        match target {
            NetConnectionObject::Avm2(object) => {
                let mut activation = Avm2Activation::from_nothing(context);
                let event = Avm2EventObject::net_status_event(
                    &mut activation,
                    [
                        ("code", "NetConnection.Connect.Success"),
                        ("level", "status"),
                    ],
                );
                Avm2::dispatch_event(activation.context, event, object.into());
            }
            NetConnectionObject::Avm1(object) => {
                if let Err(e) = Avm1NetConnectionObject::on_status_event(
                    context,
                    object,
                    "NetConnection.Connect.Success",
                ) {
                    tracing::error!("Unhandled error sending connection callback: {e}");
                }
            }
        }
    }

    pub fn connect_to_flash_remoting<O: Into<NetConnectionObject<'gc>>>(
        context: &mut UpdateContext<'gc>,
        target: O,
        url: String,
    ) {
        let target = target.into();
        let connection = NetConnection {
            object: target,
            protocol: NetConnectionProtocol::FlashRemoting(FlashRemoting {
                url,
                headers: vec![],
                outgoing_queue: vec![],
            }),
            groups: vec![],
        };
        let handle = context.net_connections.connections.insert(connection);

        if let Some(existing_handle) = target.set_handle(Some(handle)) {
            NetConnections::close(context, existing_handle, false);
        }

        // No open event here
    }

    /// Starts a connection to an RTMFP server, `rtmfp://host[:port]/app`.
    ///
    /// Returns `false` if the address is not a valid RTMFP address.
    pub fn connect_to_rtmfp(
        context: &mut UpdateContext<'gc>,
        target: Avm2NetConnectionObject<'gc>,
        url: String,
    ) -> bool {
        // The caller checked the scheme.
        let Some(rest) = url.get("rtmfp://".len()..) else {
            return false;
        };
        let (authority, app) = rest.split_once('/').unwrap_or((rest, ""));
        let (host, port) = match authority.strip_prefix('[') {
            // An IPv6 address, `[address]` or `[address]:port`.
            Some(bracketed) => match bracketed.split_once(']') {
                Some((host, "")) => (host, Some(1935)),
                Some((host, port)) => (host, port.strip_prefix(':').and_then(|p| p.parse().ok())),
                None => return false,
            },
            None => match authority.rsplit_once(':') {
                Some((host, port)) => (host, port.parse().ok()),
                None => (authority, Some(1935)),
            },
        };
        let Some(port) = port else {
            return false;
        };
        if host.is_empty() {
            return false;
        }

        // What the connect command reports about the player and the movie.
        let flash_version = context.system.get_version_string(context.player_version);
        let page_url = context.page_url.clone().unwrap_or_default();
        let swf_url = context.root_swf.url().to_string();
        // NOTE: An AIR application reports its movie relative to the application.
        let swf_url = match (context.avm2.player_runtime, swf_url.rsplit_once('/')) {
            (PlayerRuntime::AIR, Some((_, name))) if swf_url.starts_with("file:") => {
                format!("app:/{name}")
            }
            _ => swf_url,
        };

        let (outgoing, outgoing_receiver) = async_channel::unbounded();
        let (incoming_sender, incoming) = async_channel::unbounded();
        context.navigator.open_datagram_socket(
            host.to_string(),
            port,
            outgoing_receiver,
            incoming_sender,
        );

        let target = NetConnectionObject::Avm2(target);
        let connection = NetConnection {
            object: target,
            protocol: NetConnectionProtocol::Rtmfp(Box::new(Rtmfp {
                app: app.to_string(),
                swf_url,
                page_url,
                flash_version,
                url,
                outgoing,
                incoming,
                connection: None,
                start: Instant::now(),
                connected: false,
                failed: false,
                in_status_handler: 0,
            })),
            groups: vec![],
        };
        let handle = context.net_connections.connections.insert(connection);

        if let Some(existing_handle) = target.set_handle(Some(handle)) {
            NetConnections::close(context, existing_handle, false);
        }
        true
    }

    /// Joins a group through an RTMFP connection, for a `NetGroup` object.
    ///
    /// Returns `false` if the connection is not a connected RTMFP connection.
    pub fn join_group(
        context: &mut UpdateContext<'gc>,
        handle: NetConnectionHandle,
        group: NetGroupObject<'gc>,
        groupspec: &str,
    ) -> bool {
        let Some(connection) = context.net_connections.connections.get_mut(handle) else {
            return false;
        };
        let NetConnectionProtocol::Rtmfp(rtmfp) = &mut connection.protocol else {
            return false;
        };
        let now = rtmfp.now();
        let Some(id) = rtmfp
            .connection
            .as_mut()
            .and_then(|connection| connection.join_group(groupspec, now))
        else {
            return false;
        };
        rtmfp.flush();
        connection.groups.push(JoinedGroup { object: group, id });
        group.set_group(Some((handle, id)));
        true
    }

    /// Returns the RTMFP connection and group id of a `NetGroup` object.
    fn find_group(&mut self, group: NetGroupObject<'gc>) -> Option<(&mut Rtmfp, GroupId)> {
        let (handle, id) = group.group()?;
        match &mut self.connections.get_mut(handle)?.protocol {
            NetConnectionProtocol::Rtmfp(rtmfp) => Some((&mut **rtmfp, id)),
            _ => None,
        }
    }

    /// Sends a value to every neighbor in the group of a `NetGroup` object and
    /// returns the number of neighbors.
    pub fn send_to_all_neighbors(&mut self, group: NetGroupObject<'gc>, value: &[u8]) -> usize {
        let Some((rtmfp, id)) = self.find_group(group) else {
            return 0;
        };
        let now = rtmfp.now();
        let count = rtmfp.connection.as_mut().map_or(0, |connection| {
            connection.send_to_all_neighbors(id, value, now)
        });
        rtmfp.flush();
        count
    }

    /// Returns the number of neighbors in the group of a `NetGroup` object, or
    /// `None` if the object has no group.
    pub fn neighbor_count(&mut self, group: NetGroupObject<'gc>) -> Option<usize> {
        let (rtmfp, id) = self.find_group(group)?;
        Some(rtmfp.connection.as_ref()?.neighbor_count(id))
    }

    /// Leaves the group of a `NetGroup` object.
    pub fn leave_group(&mut self, group: NetGroupObject<'gc>) {
        if let Some((rtmfp, id)) = self.find_group(group) {
            let now = rtmfp.now();
            if let Some(connection) = &mut rtmfp.connection {
                connection.leave_group(id, now);
            }
            rtmfp.flush();
        }
        if let Some((handle, id)) = group.group()
            && let Some(connection) = self.connections.get_mut(handle)
        {
            connection.groups.retain(|joined| joined.id != id);
        }
        group.set_group(None);
    }

    /// Returns whether a `netStatus` event of the connection is being dispatched.
    pub fn in_status_handler(&self, handle: NetConnectionHandle) -> bool {
        self.connections
            .get(handle)
            .is_some_and(|connection| match &connection.protocol {
                NetConnectionProtocol::Rtmfp(rtmfp) => rtmfp.in_status_handler > 0,
                _ => false,
            })
    }

    /// Dispatches a `netStatus` event on a connection, and marks the connection
    /// as dispatching for the duration.
    fn dispatch_connection_status(
        context: &mut UpdateContext<'gc>,
        handle: NetConnectionHandle,
        target: Avm2Object<'gc>,
        info: Vec<(&'static str, Avm2Value<'gc>)>,
    ) {
        let counter = |context: &mut UpdateContext<'gc>, change: i32| {
            if let Some(connection) = context.net_connections.connections.get_mut(handle)
                && let NetConnectionProtocol::Rtmfp(rtmfp) = &mut connection.protocol
            {
                rtmfp.in_status_handler = rtmfp.in_status_handler.saturating_add_signed(change);
            }
        };
        counter(context, 1);
        Self::dispatch_status(context, target, info);
        counter(context, -1);
    }

    /// Dispatches a `netStatus` event with the given `info` properties.
    fn dispatch_status(
        context: &mut UpdateContext<'gc>,
        target: Avm2Object<'gc>,
        info: Vec<(&'static str, Avm2Value<'gc>)>,
    ) {
        let mut activation = Avm2Activation::from_nothing(context);
        let info_object = Avm2ScriptObject::new_object(activation.context);
        for (key, value) in info {
            let key = AvmString::new_utf8(activation.gc(), key);
            info_object.set_dynamic_property(key, value, activation.gc());
        }
        let event = Avm2EventObject::net_status_event_with_info(&mut activation, info_object);
        Avm2::dispatch_event(activation.context, event, target);
    }

    /// Handles an event from an RTMFP connection.
    fn rtmfp_event(
        context: &mut UpdateContext<'gc>,
        handle: NetConnectionHandle,
        event: RtmfpEvent,
    ) {
        let Some(connection) = context.net_connections.connections.get_mut(handle) else {
            return;
        };
        let NetConnectionObject::Avm2(object) = connection.object else {
            return;
        };
        let groups = connection.groups.clone();
        let group_object = |id: GroupId| {
            groups
                .iter()
                .find(|joined| joined.id == id)
                .map(|joined| joined.object)
        };
        let text = |context: &mut UpdateContext<'gc>, value: &str| -> Avm2Value<'gc> {
            AvmString::new_utf8(context.gc(), value).into()
        };
        match event {
            RtmfpEvent::Connected { .. } => {
                if let NetConnectionProtocol::Rtmfp(rtmfp) = &mut connection.protocol {
                    rtmfp.connected = true;
                }
                let info = vec![
                    ("level", text(context, "status")),
                    ("code", text(context, "NetConnection.Connect.Success")),
                    ("description", text(context, "Connection succeeded")),
                    ("objectEncoding", 3.into()),
                ];
                Self::dispatch_connection_status(context, handle, object.into(), info);
            }
            RtmfpEvent::Rejected { .. } | RtmfpEvent::Failed => {
                let code = if matches!(event, RtmfpEvent::Failed) {
                    "NetConnection.Connect.Failed"
                } else {
                    "NetConnection.Connect.Rejected"
                };
                if let NetConnectionProtocol::Rtmfp(rtmfp) = &mut connection.protocol {
                    rtmfp.connection = None;
                    rtmfp.connected = false;
                    rtmfp.failed = true;
                }
                let info = vec![
                    ("level", text(context, "error")),
                    ("code", text(context, code)),
                ];
                Self::dispatch_connection_status(context, handle, object.into(), info);
            }
            RtmfpEvent::Closed => {
                object.set_handle(None);
                Self::close(context, handle, false);
            }
            RtmfpEvent::GroupJoined { group } => {
                let Some(group) = group_object(group) else {
                    return;
                };
                let info = vec![
                    ("level", text(context, "status")),
                    ("code", text(context, "NetGroup.Connect.Success")),
                    ("group", Avm2Object::from(group).into()),
                ];
                Self::dispatch_connection_status(context, handle, object.into(), info);
            }
            RtmfpEvent::NeighborConnected { group, peer_id }
            | RtmfpEvent::NeighborDisconnected { group, peer_id } => {
                let Some(group) = group_object(group) else {
                    return;
                };
                let code = if matches!(event, RtmfpEvent::NeighborConnected { .. }) {
                    "NetGroup.Neighbor.Connect"
                } else {
                    "NetGroup.Neighbor.Disconnect"
                };
                let info = vec![
                    ("level", text(context, "status")),
                    ("code", text(context, code)),
                    ("neighbor", text(context, &group_address(&peer_id))),
                    ("peerID", text(context, &ruffle_rtmfp::util::hex(&peer_id))),
                ];
                Self::dispatch_status(context, group.into(), info);
            }
            RtmfpEvent::GroupMessage { group, from, data } => {
                let Some(group) = group_object(group) else {
                    return;
                };
                // A single value, either in AMF0 or in AMF3 after the AMF3 marker.
                let decoded = if data.first() == Some(&0x11) {
                    AMF3Decoder::default()
                        .parse_single_element(&data[1..])
                        .map(|(_, value)| value)
                        .ok()
                } else {
                    AMF0Decoder::default()
                        .parse_single_element(&data)
                        .map(|(_, value)| value)
                        .ok()
                };
                let Some(decoded) = decoded else {
                    tracing::warn!("A message from a group neighbor could not be read");
                    return;
                };
                let message = {
                    let mut activation = Avm2Activation::from_nothing(context);
                    match crate::avm2::amf::deserialize_value(&mut activation, &decoded) {
                        Ok(message) => message,
                        Err(_) => return,
                    }
                };
                let info = vec![
                    ("level", text(context, "status")),
                    ("code", text(context, "NetGroup.SendTo.Notify")),
                    ("message", message),
                    ("from", text(context, &group_address(&from))),
                    ("fromLocal", false.into()),
                ];
                Self::dispatch_status(context, group.into(), info);
            }
            _ => {}
        }
    }

    pub fn close(context: &mut UpdateContext<'gc>, handle: NetConnectionHandle, is_explicit: bool) {
        let Some(mut connection) = context.net_connections.connections.remove(handle) else {
            return;
        };
        if let NetConnectionProtocol::Rtmfp(rtmfp) = &mut connection.protocol {
            rtmfp.shutdown();
            // A connection that failed already said so, and has nothing to close.
            if rtmfp.failed {
                return;
            }
        }

        match connection.object {
            NetConnectionObject::Avm2(object) => {
                let mut activation = Avm2Activation::from_nothing(context);
                let event = Avm2EventObject::net_status_event(
                    &mut activation,
                    [
                        ("code", "NetConnection.Connect.Closed"),
                        ("level", "status"),
                    ],
                );
                Avm2::dispatch_event(activation.context, event, object.into());

                if is_explicit
                    && matches!(connection.protocol, NetConnectionProtocol::FlashRemoting(_))
                {
                    // [NA] I have no idea why, but a NetConnection receives a second and nonsensical event on close
                    let event = Avm2EventObject::net_status_event(
                        &mut activation,
                        [
                            ("code", ""),
                            ("description", ""),
                            ("details", ""),
                            ("level", "status"),
                        ],
                    );
                    Avm2::dispatch_event(activation.context, event, object.into());
                }
            }
            NetConnectionObject::Avm1(object) => {
                if let Err(e) = Avm1NetConnectionObject::on_status_event(
                    context,
                    object,
                    "NetConnection.Connect.Closed",
                ) {
                    tracing::error!("Unhandled error sending connection callback: {e}");
                }
                if is_explicit
                    && matches!(connection.protocol, NetConnectionProtocol::FlashRemoting(_))
                    && let Err(e) = Avm1NetConnectionObject::on_empty_status_event(context, object)
                {
                    tracing::error!("Unhandled error sending connection callback: {e}");
                }
            }
        }
    }

    pub fn update_connections(context: &mut UpdateContext<'gc>) {
        let player = context.player_handle();
        let mut events = vec![];
        for (handle, connection) in context.net_connections.connections.iter_mut() {
            connection.update(handle, context.navigator, &player);
            if let NetConnectionProtocol::Rtmfp(rtmfp) = &mut connection.protocol {
                events.extend(rtmfp.update().into_iter().map(|event| (handle, event)));
            }
        }
        for (handle, event) in events {
            Self::rtmfp_event(context, handle, event);
        }
    }

    pub fn send_without_response(
        context: &mut UpdateContext<'gc>,
        handle: NetConnectionHandle,
        command: String,
        message: AmfValue,
    ) {
        if let Some(connection) = context.net_connections.connections.get_mut(handle) {
            connection.send(command, None, message);
        }
    }

    pub fn send_avm2(
        context: &mut UpdateContext<'gc>,
        handle: NetConnectionHandle,
        command: String,
        message: AmfValue,
        responder: Avm2ResponderObject<'gc>,
    ) {
        let mc = context.gc();
        if let Some(connection) = context.net_connections.connections.get_mut(handle) {
            // TODO(moulins): it'd be nice to avoid the double indirection here...
            let responder_handle =
                ResponderHandle::Avm2(context.dynamic_root.stash(mc, Gc::new(mc, responder)));
            connection.send(command, Some(responder_handle), message);
        }
    }

    pub fn send_avm1(
        context: &mut UpdateContext<'gc>,
        handle: NetConnectionHandle,
        command: String,
        message: AmfValue,
        responder: Avm1Object<'gc>,
    ) {
        let mc = context.gc();
        if let Some(connection) = context.net_connections.connections.get_mut(handle) {
            // TODO(moulins): it'd be nice to avoid the double indirection here...
            let responder_handle =
                ResponderHandle::Avm1(context.dynamic_root.stash(mc, Gc::new(mc, responder)));
            connection.send(command, Some(responder_handle), message);
        }
    }

    pub fn set_header(&mut self, handle: NetConnectionHandle, header: Header) {
        if let Some(connection) = self.connections.get_mut(handle) {
            connection.set_header(header);
        }
    }

    pub fn is_connected(&self, handle: NetConnectionHandle) -> bool {
        self.connections
            .get(handle)
            .map(|c| c.is_connected())
            .unwrap_or_default()
    }

    pub fn get_connected_proxy_type(&self, handle: NetConnectionHandle) -> Option<&'static str> {
        self.connections
            .get(handle)
            .and_then(|c| c.connected_proxy_type())
    }

    pub fn get_far_id(&self, handle: NetConnectionHandle) -> Option<String> {
        self.connections.get(handle).and_then(|c| c.far_id())
    }

    pub fn get_far_nonce(&self, handle: NetConnectionHandle) -> Option<String> {
        self.connections.get(handle).and_then(|c| c.far_nonce())
    }

    pub fn get_near_id(&self, handle: NetConnectionHandle) -> Option<String> {
        self.connections.get(handle).and_then(|c| c.near_id())
    }

    pub fn get_near_nonce(&self, handle: NetConnectionHandle) -> Option<String> {
        self.connections.get(handle).and_then(|c| c.near_nonce())
    }

    pub fn get_protocol(&self, handle: NetConnectionHandle) -> Option<&'static str> {
        self.connections.get(handle).and_then(|c| c.protocol())
    }

    pub fn get_uri(&self, handle: NetConnectionHandle) -> Option<String> {
        self.connections.get(handle).and_then(|c| c.uri())
    }

    pub fn is_using_tls(&self, handle: NetConnectionHandle) -> Option<bool> {
        self.connections.get(handle).and_then(|c| c.using_tls())
    }
}

#[derive(Collect)]
#[collect(no_drop)]
pub struct NetConnection<'gc> {
    object: NetConnectionObject<'gc>,

    #[collect(require_static)]
    protocol: NetConnectionProtocol,

    /// The groups joined on this connection. Only used by RTMFP; kept here
    /// because the protocol's state holds no garbage-collected objects.
    groups: Vec<JoinedGroup<'gc>>,
}

/// A `NetGroup` object and the id of its group.
#[derive(Clone, Copy, Collect)]
#[collect(no_drop)]
struct JoinedGroup<'gc> {
    object: NetGroupObject<'gc>,
    #[collect(require_static)]
    id: GroupId,
}

impl NetConnection<'_> {
    pub fn is_connected(&self) -> bool {
        match &self.protocol {
            NetConnectionProtocol::Local => true,
            NetConnectionProtocol::FlashRemoting(_) => false,
            NetConnectionProtocol::Rtmfp(rtmfp) => rtmfp.connected,
        }
    }

    pub fn connected_proxy_type(&self) -> Option<&'static str> {
        match &self.protocol {
            NetConnectionProtocol::Local => Some("none"),
            NetConnectionProtocol::FlashRemoting(_) => None,
            NetConnectionProtocol::Rtmfp(rtmfp) => rtmfp.connected.then_some("none"),
        }
    }

    pub fn far_id(&self) -> Option<String> {
        match &self.protocol {
            NetConnectionProtocol::Local => Some(String::new()),
            NetConnectionProtocol::FlashRemoting(_) => None,
            NetConnectionProtocol::Rtmfp(rtmfp) => rtmfp
                .connection
                .as_ref()
                .filter(|_| rtmfp.connected)
                .and_then(|connection| connection.far_id())
                .map(|id| ruffle_rtmfp::util::hex(&id)),
        }
    }

    pub fn far_nonce(&self) -> Option<String> {
        match &self.protocol {
            NetConnectionProtocol::Local => {
                Some("0000000000000000000000000000000000000000000000000000000000000000".to_string())
            }
            NetConnectionProtocol::FlashRemoting(_) => None,
            NetConnectionProtocol::Rtmfp(rtmfp) => rtmfp
                .connection
                .as_ref()
                .filter(|_| rtmfp.connected)
                .and_then(|connection| connection.server_nonces())
                .map(|(_, far)| ruffle_rtmfp::util::hex(&far)),
        }
    }

    pub fn near_id(&self) -> Option<String> {
        match &self.protocol {
            NetConnectionProtocol::Local => Some(String::new()),
            NetConnectionProtocol::FlashRemoting(_) => None,
            NetConnectionProtocol::Rtmfp(rtmfp) => rtmfp
                .connection
                .as_ref()
                .filter(|_| rtmfp.connected)
                .map(|connection| ruffle_rtmfp::util::hex(&connection.peer_id())),
        }
    }

    pub fn near_nonce(&self) -> Option<String> {
        match &self.protocol {
            NetConnectionProtocol::Local => {
                Some("0000000000000000000000000000000000000000000000000000000000000000".to_string())
            }
            NetConnectionProtocol::FlashRemoting(_) => None,
            NetConnectionProtocol::Rtmfp(rtmfp) => rtmfp
                .connection
                .as_ref()
                .filter(|_| rtmfp.connected)
                .and_then(|connection| connection.server_nonces())
                .map(|(near, _)| ruffle_rtmfp::util::hex(&near)),
        }
    }

    pub fn protocol(&self) -> Option<&'static str> {
        match &self.protocol {
            NetConnectionProtocol::Local => Some("rtmp"),
            NetConnectionProtocol::FlashRemoting(_) => None,
            NetConnectionProtocol::Rtmfp(rtmfp) => rtmfp.connected.then_some("rtmfp"),
        }
    }

    pub fn uri(&self) -> Option<String> {
        match &self.protocol {
            NetConnectionProtocol::Local => Some("null".to_string()), // Yes, it's a string "null", not a real null.
            NetConnectionProtocol::FlashRemoting(remoting) => Some(remoting.url.to_string()),
            NetConnectionProtocol::Rtmfp(rtmfp) => Some(rtmfp.url.clone()),
        }
    }

    pub fn using_tls(&self) -> Option<bool> {
        match &self.protocol {
            NetConnectionProtocol::Local => Some(false),
            NetConnectionProtocol::FlashRemoting(_) => None,
            NetConnectionProtocol::Rtmfp(rtmfp) => rtmfp.connected.then_some(false),
        }
    }

    pub fn send(
        &mut self,
        command: String,
        responder_handle: Option<ResponderHandle>,
        message: AmfValue,
    ) {
        match &mut self.protocol {
            NetConnectionProtocol::Local => {}
            NetConnectionProtocol::FlashRemoting(remoting) => {
                remoting.send(command, responder_handle, message)
            }
            NetConnectionProtocol::Rtmfp(_) => {
                tracing::warn!("NetConnection.call over RTMFP is not implemented");
            }
        }
    }

    pub fn update(
        &mut self,
        self_handle: NetConnectionHandle,
        navigator: &mut dyn NavigatorBackend,
        player: &Arc<Mutex<Player>>,
    ) {
        match &mut self.protocol {
            NetConnectionProtocol::Local => {}
            NetConnectionProtocol::FlashRemoting(remoting) => {
                if remoting.has_pending_packet() {
                    navigator.spawn_future(remoting.flush_queue(self_handle, player.clone()));
                }
            }
            // RTMFP connections are updated separately.
            NetConnectionProtocol::Rtmfp(_) => {}
        }
    }

    pub fn set_header(&mut self, header: Header) {
        match &mut self.protocol {
            NetConnectionProtocol::Local => {}
            NetConnectionProtocol::FlashRemoting(remoting) => {
                remoting.set_header(header);
            }
            NetConnectionProtocol::Rtmfp(_) => {}
        }
    }
}

#[derive(Debug)]
pub enum NetConnectionProtocol {
    /// A "local" connection, caused by connecting to null
    Local,

    /// Flash Remoting protocol, caused by connecting to a `http://` address.
    FlashRemoting(FlashRemoting),

    /// RTMFP, caused by connecting to a `rtmfp://` address.
    Rtmfp(Box<Rtmfp>),
}

/// A connection to an RTMFP server: the protocol's state, and the datagram
/// socket the backend opened for it.
pub struct Rtmfp {
    url: String,
    app: String,
    swf_url: String,
    page_url: String,
    flash_version: String,
    outgoing: async_channel::Sender<(SocketAddr, Vec<u8>)>,
    incoming: async_channel::Receiver<DatagramEvent>,
    /// The protocol's state, once the socket is open.
    connection: Option<ruffle_rtmfp::Connection>,
    start: Instant,
    /// Whether the server has accepted the connection.
    connected: bool,
    /// Whether the connection failed or was rejected.
    failed: bool,
    /// The number of `netStatus` events of this connection being dispatched.
    /// `connect()` throws while this is not 0.
    in_status_handler: u32,
}

impl Debug for Rtmfp {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rtmfp")
            .field("url", &self.url)
            .field("connected", &self.connected)
            .finish()
    }
}

impl Rtmfp {
    /// The current time, in the protocol's milliseconds.
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Sends the datagrams queued by the protocol.
    fn flush(&mut self) {
        if let Some(connection) = &mut self.connection {
            while let Some(datagram) = connection.poll_transmit() {
                let _ = self.outgoing.try_send(datagram);
            }
        }
    }

    /// Processes received datagrams and timers, and returns the resulting
    /// events.
    fn update(&mut self) -> Vec<RtmfpEvent> {
        let now = self.now();
        let mut events = vec![];
        while let Ok(event) = self.incoming.try_recv() {
            match event {
                DatagramEvent::Opened { remote, local } => {
                    let config = ruffle_rtmfp::Config {
                        url: self.url.clone(),
                        app: self.app.clone(),
                        swf_url: self.swf_url.clone(),
                        page_url: self.page_url.clone(),
                        flash_version: self.flash_version.clone(),
                        local_addresses: local,
                    };
                    let random = Box::new(|bytes: &mut [u8]| {
                        SysRng {}.try_fill_bytes(bytes).map_err(|_| RandomError)
                    });
                    match ruffle_rtmfp::Connection::new(config, remote, random, now) {
                        Ok(connection) => self.connection = Some(connection),
                        Err(RandomError) => {
                            tracing::error!("No random numbers for an RTMFP connection");
                            events.push(RtmfpEvent::Failed);
                        }
                    }
                }
                DatagramEvent::Failed => events.push(RtmfpEvent::Failed),
                DatagramEvent::Received { from, data } => {
                    if let Some(connection) = &mut self.connection {
                        connection.handle_datagram(from, &data, now);
                    }
                }
            }
        }
        if let Some(connection) = &mut self.connection {
            connection.handle_timeout(now);
            while let Some(event) = connection.poll_event() {
                events.push(event);
            }
        }
        self.flush();
        events
    }

    /// Closes the sessions with the server and all peers.
    fn shutdown(&mut self) {
        let now = self.now();
        if let Some(connection) = &mut self.connection {
            connection.close(now);
        }
        self.flush();
        self.connected = false;
    }
}

#[derive(Debug)]
pub struct FlashRemoting {
    url: String,
    headers: Vec<Header>,
    outgoing_queue: Vec<(Message, Option<ResponderHandle>)>,
}

impl FlashRemoting {
    pub fn send(
        &mut self,
        command: String,
        responder_handle: Option<ResponderHandle>,
        message: AmfValue,
    ) {
        self.outgoing_queue.push((
            Message {
                target_uri: command,
                response_uri: format!("/{}", self.outgoing_queue.len() + 1), // Flash is 1-based... simplifies tests to stay the same
                contents: message,
            },
            responder_handle,
        ));
    }

    pub fn has_pending_packet(&self) -> bool {
        !self.outgoing_queue.is_empty()
    }

    pub fn set_header(&mut self, header: Header) {
        // Only one header of the same name (case insensitive) should exist
        self.headers
            .retain(|h| !h.name.eq_ignore_ascii_case(&header.name));

        self.headers.push(header);
    }

    pub fn flush_queue(
        &mut self,
        self_handle: NetConnectionHandle,
        player: Arc<Mutex<Player>>,
    ) -> OwnedFuture<(), Error> {
        let queue = std::mem::take(&mut self.outgoing_queue);
        let (messages, responder_handles): (Vec<_>, Vec<_>) = queue.into_iter().unzip();
        let packet = Packet {
            version: AMFVersion::AMF0,
            headers: self.headers.clone(),
            messages,
        };
        let url = self.url.clone();

        Box::pin(async move {
            let bytes = flash_lso::packet::write::write_to_bytes(&packet, true)
                .expect("Must be able to serialize a packet");
            let request = Request::post(url, Some((bytes, "application/x-amf".to_string())));
            let fetch = player.lock().unwrap().fetch(request, FetchReason::Other);
            let response: Result<_, ErrorResponse> = async {
                let response = fetch.await?;
                let url = response.url().to_string();
                let body = response
                    .body()
                    .await
                    .map_err(|error| ErrorResponse { url, error })?;

                Ok(body)
            }
            .await;
            let response = match response {
                Ok(response) => response,
                Err(response) => {
                    player.lock().unwrap().update(|uc| {
                        tracing::error!(
                            "Couldn't submit AMF Packet to {}: {:?}",
                            response.url,
                            response.error
                        );
                        if let Some(connection) = uc.net_connections.connections.get(self_handle) {
                            match connection.object {
                                NetConnectionObject::Avm2(object) => {
                                    let mut activation = Avm2Activation::from_nothing(uc);
                                    let event = Avm2EventObject::net_status_event(
                                        &mut activation,
                                        [
                                            ("code", "NetConnection.Call.Failed"),
                                            ("level", "error"),
                                            ("details", &response.url),
                                            ("description", "HTTP: Failed"),
                                        ],
                                    );
                                    Avm2::dispatch_event(activation.context, event, object.into());
                                }
                                NetConnectionObject::Avm1(object) => {
                                    if let Err(e) =
                                        Avm1NetConnectionObject::on_empty_status_event(uc, object)
                                    {
                                        tracing::error!(
                                            "Unhandled error sending connection callback: {e}"
                                        );
                                    }
                                }
                            }
                        }
                    });
                    return Ok(());
                }
            };

            // Flash completely ignores invalid responses, it seems
            if let Ok(response_packet) = flash_lso::packet::read::parse(&response) {
                player.lock().unwrap().update(|uc| {
                    for message in response_packet.messages {
                        if let Some(target_uri) = message.target_uri.strip_prefix('/') {
                            let mut responder = None;
                            if let Some(index) = target_uri
                                .strip_suffix("/onStatus")
                                .and_then(|str| str::parse::<usize>(str).ok())
                            {
                                responder = responder_handles
                                    .get(index.wrapping_sub(1))
                                    .cloned()
                                    .flatten()
                                    .map(|handle| (handle, ResponderCallback::Status));
                            } else if let Some(index) = target_uri
                                .strip_suffix("/onResult")
                                .and_then(|str| str::parse::<usize>(str).ok())
                            {
                                responder = responder_handles
                                    .get(index.wrapping_sub(1))
                                    .cloned()
                                    .flatten()
                                    .map(|handle| (handle, ResponderCallback::Result));
                            }

                            if let Some((responder_handle, callback)) = responder {
                                responder_handle.call(uc, callback, message.contents);
                            }
                        }
                    }
                });
            }

            Ok(())
        })
    }
}
