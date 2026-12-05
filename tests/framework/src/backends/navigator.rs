use crate::backends::TestLogBackend;
use crate::util::read_bytes;
use async_channel::{Receiver, Sender};
use percent_encoding::percent_decode_str;
use ruffle_core::backend::log::LogBackend;
use ruffle_core::backend::navigator::{
    AcceptedSocket, ErrorResponse, NavigationMethod, NavigatorBackend, NullExecutor, NullSpawner,
    OwnedFuture, Request, SuccessResponse, async_return, create_fetch_error,
};
use ruffle_core::indexmap::IndexMap;
use ruffle_core::loader::Error;
use ruffle_core::socket::{
    ConnectionState, DatagramHandle, ServerHandle, SocketAction, SocketHandle,
};
use ruffle_core::swf::Encoding;
use ruffle_socket_format::SocketEvent;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::num::NonZeroUsize;
use std::rc::Rc;
use std::time::Duration;
use url::{ParseError, Url};
use vfs::VfsPath;

struct TestResponse {
    url: String,
    body: Vec<u8>,
    /// The size of the chunks `next_chunk` returns, or `None` to return the
    /// whole body at once.
    chunk_size: Option<NonZeroUsize>,
    /// How many bytes of the body `next_chunk` returned so far, or `None` if
    /// it wasn't called yet.
    position: Option<usize>,
    /// Whether the length of the body is known before reading it, like with
    /// a `Content-Length` header.
    has_length: bool,
    /// After how many bytes of the body `next_chunk` returns an error, like
    /// when the connection breaks off. With `None` or a value larger than the
    /// body, the whole body is returned without an error.
    error_after: Option<usize>,
    status: u16,
    redirected: bool,
}

impl SuccessResponse for TestResponse {
    fn url(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.url)
    }

    fn set_url(&mut self, url: String) {
        self.url = url;
    }

    fn body(self: Box<Self>) -> OwnedFuture<Vec<u8>, Error> {
        Box::pin(async move { Ok(self.body) })
    }

    fn text_encoding(&self) -> Option<&'static Encoding> {
        None
    }

    fn status(&self) -> u16 {
        self.status
    }

    fn redirected(&self) -> bool {
        self.redirected
    }

    fn next_chunk(&mut self) -> OwnedFuture<Option<Vec<u8>>, Error> {
        let start = self.position.unwrap_or(0);

        if self
            .error_after
            .is_some_and(|error_after| start >= error_after)
        {
            let error = Error::FetchError(format!("Connection to {} broke off", self.url));

            return Box::pin(async move { Err(error) });
        }

        let body_len = match self.error_after {
            Some(error_after) => error_after.min(self.body.len()),
            None => self.body.len(),
        };

        // The first call always returns a chunk, even for an empty body.
        let chunk = if self.position.is_none() || start < body_len {
            let end = match self.chunk_size {
                Some(chunk_size) => (start + chunk_size.get()).min(body_len),
                None => body_len,
            };

            self.position = Some(end);

            Some(self.body[start..end].to_vec())
        } else {
            None
        };

        Box::pin(async move { Ok(chunk) })
    }

    fn expected_length(&self) -> Result<Option<u64>, Error> {
        Ok(self.has_length.then_some(self.body.len() as u64))
    }
}

/// The first port assigned to sockets that bind to port 0.
const FIRST_PICKED_PORT: u16 = 49152;

/// The datagram sockets bound by a movie. They can only reach each other,
/// so tests never use the real network.
#[derive(Default)]
struct TestDatagramNetwork {
    bound: HashMap<u16, (DatagramHandle, Sender<SocketAction>)>,
}

/// A listening socket bound by a movie.
struct TestServerSocket {
    handle: ServerHandle,
    /// Receives a backlog when the movie starts listening. Closed when the
    /// movie closes the socket.
    start: Receiver<i32>,
    listening: bool,
    sender: Sender<SocketAction>,
}

/// The listening sockets bound by a movie. Only the movie's own sockets
/// can connect to them.
#[derive(Default)]
struct TestServerNetwork {
    bound: HashMap<u16, TestServerSocket>,
    /// The number of connections made so far. Each one gets its own client port.
    connected: u16,
}

impl TestServerNetwork {
    /// Removes closed sockets and marks the ones that started listening.
    fn update(&mut self) {
        self.bound.retain(|_, server| {
            if server.start.try_recv().is_ok() {
                server.listening = true;
            }
            !server.start.is_closed()
        });
    }
}

/// A `NavigatorBackend` used by tests that supports logging fetch requests.
///
/// This can be used by tests that fetch data to verify that the request is correct.
///
/// Attempting to fetch URLs containing the following "hints" will cause a simulated response:
/// * "?debug-success" -> Simulates a successful fetch, with body "Hello, World!"
/// * "?debug-error-statuscode" -> Simulates a failed fetch due to a unsuccessful status
/// * "?debug-error-dns" -> Simulates a failed fetch due to a dns resolution error
/// * "?debug-chunk-size=<bytes>" -> Makes the response arrive in chunks of that size
/// * "?debug-no-content-length" -> Leaves the length of the response unknown until it's read
/// * "?debug-chunk-error-after=<bytes>" -> Makes reading the response fail after that many bytes
///
/// These are formatted as query params, rather than domains/whole URLs, so that real/real-invalid
/// URLs can be used in Flash Player when writing tests
pub struct TestNavigatorBackend {
    spawner: NullSpawner,
    relative_base_path: VfsPath,
    socket_events: Option<Vec<SocketEvent>>,
    datagrams: Rc<RefCell<TestDatagramNetwork>>,
    servers: Rc<RefCell<TestServerNetwork>>,
    log: Option<TestLogBackend>,
}

impl TestNavigatorBackend {
    pub fn new(
        path: VfsPath,
        executor: &NullExecutor,
        socket_events: Option<Vec<SocketEvent>>,
        log: Option<TestLogBackend>,
    ) -> Result<Self, std::io::Error> {
        Ok(Self {
            spawner: executor.spawner(),
            relative_base_path: path,
            socket_events,
            datagrams: Default::default(),
            servers: Default::default(),
            log,
        })
    }
}

impl NavigatorBackend for TestNavigatorBackend {
    fn navigate_to_url(
        &self,
        url: &str,
        target: &str,
        vars_method: Option<(NavigationMethod, IndexMap<String, String>)>,
    ) {
        // Log request.
        if let Some(log) = &self.log {
            log.avm_trace("Navigator::navigate_to_url:");
            log.avm_trace(&format!("  URL: {url}"));
            log.avm_trace(&format!("  Target: {target}"));
            if let Some((method, vars)) = vars_method {
                log.avm_trace(&format!("  Method: {method}"));
                for (key, value) in vars {
                    log.avm_trace(&format!("  Param: {key}={value}"));
                }
            }
        }
    }

    fn fetch(&self, request: Request) -> OwnedFuture<Box<dyn SuccessResponse>, ErrorResponse> {
        // Log request.
        if let Some(log) = &self.log {
            log.avm_trace("Navigator::fetch:");
            log.avm_trace(&format!("  URL: {}", request.url()));
            log.avm_trace(&format!("  Method: {}", request.method()));
            let headers = request.headers();
            if !headers.is_empty() {
                log.avm_trace(&format!(
                    "  Headers:\n{}",
                    headers
                        .iter()
                        .map(|(key, val)| format!("{key}: {val}"))
                        .collect::<Vec<_>>()
                        .join("\n")
                ))
            }
            if let Some((body, mime_type)) = request.body() {
                log.avm_trace(&format!("  Mime-Type: {mime_type}"));
                if mime_type == "application/x-www-form-urlencoded" {
                    log.avm_trace(&format!("  Body: {}", String::from_utf8_lossy(body)));
                } else if mime_type.starts_with("multipart/form-data") {
                    // Show the line endings, as they are part of the format.
                    let body = String::from_utf8_lossy(body).replace('\r', "\\r");
                    log.avm_trace(&format!("  Body: {body}"));
                } else {
                    log.avm_trace(&format!("  Body: {body:02X?}"));
                }
            }
        }

        if request.url().contains("?debug-success") {
            let body = if request.url().contains("?debug-success-empty") {
                Vec::new()
            } else {
                b"Hello, World!".to_vec()
            };

            return Box::pin(async move {
                let response: Box<dyn SuccessResponse> = Box::new(TestResponse {
                    url: request.url().to_string(),
                    body,
                    chunk_size: None,
                    position: None,
                    has_length: true,
                    error_after: None,
                    status: 200,
                    redirected: false,
                });

                Ok(response)
            });
        }

        if let Some((_, rest)) = request.url().split_once("?debug-error-statuscode") {
            // An optional status code can be given, e.g. `?debug-error-statuscode=404`.
            let status = rest
                .strip_prefix('=')
                .and_then(|code| code.parse().ok())
                .unwrap_or(0);

            return Box::pin(async move {
                Err(ErrorResponse {
                    url: request.url().to_string(),
                    error: Error::HttpNotOk(request.url().to_string(), status, false, 0),
                })
            });
        }

        if request.url().contains("?debug-error-dns") {
            return Box::pin(async move {
                Err(ErrorResponse {
                    url: request.url().to_string(),
                    error: Error::InvalidDomain(request.url().to_string()),
                })
            });
        }

        let url = match self.resolve_url(request.url()) {
            Ok(url) => url,
            Err(e) => return async_return(Err(create_fetch_error(request.url(), e))),
        };

        let base_path = self.relative_base_path.clone();

        // `?debug-chunk-size=<bytes>` makes the response arrive in chunks of
        // that size, like over a network.
        let chunk_size = url
            .query_pairs()
            .find(|(key, _)| key == "debug-chunk-size")
            .and_then(|(_, size)| size.parse().ok());

        // `?debug-no-content-length` leaves the length of the response
        // unknown until it's read, like without a `Content-Length` header.
        let has_length = !url
            .query_pairs()
            .any(|(key, _)| key == "debug-no-content-length");

        // `?debug-chunk-error-after=<bytes>` makes reading the response fail
        // after that many bytes, like when the connection breaks off.
        let error_after = url
            .query_pairs()
            .find(|(key, _)| key == "debug-chunk-error-after")
            .and_then(|(_, bytes)| bytes.parse().ok());

        Box::pin(async move {
            let path = if url.scheme() == "file" {
                // Flash supports query parameters with local urls.
                // SwfMovieData takes care of exposing those to ActionScript -
                // when we actually load a filesystem url, strip them out.
                let mut filesystem_url = url.clone();
                filesystem_url.set_query(None);

                base_path
                    .join(
                        percent_decode_str(filesystem_url.path())
                            .decode_utf8()
                            .map_err(|e| ErrorResponse {
                                url: url.to_string(),
                                error: Error::FetchError(e.to_string()),
                            })?,
                    )
                    .map_err(|e| ErrorResponse {
                        url: url.to_string(),
                        error: Error::FetchError(e.to_string()),
                    })?
            } else {
                // Turn a url like https://localhost/foo/bar to {base_path}/localhost/foo/bar
                let mut path = base_path.clone();
                if let Some(host) = url.host_str() {
                    path = path.join(host).map_err(|e| ErrorResponse {
                        url: url.to_string(),
                        error: Error::FetchError(e.to_string()),
                    })?;
                }
                if let Some(remaining) = url.path().strip_prefix('/') {
                    path = path
                        .join(percent_decode_str(remaining).decode_utf8().map_err(|e| {
                            ErrorResponse {
                                url: url.to_string(),
                                error: Error::FetchError(e.to_string()),
                            }
                        })?)
                        .map_err(|e| ErrorResponse {
                            url: url.to_string(),
                            error: Error::FetchError(e.to_string()),
                        })?;
                }
                path
            };

            let body = read_bytes(&path).map_err(|error| ErrorResponse {
                url: url.to_string(),
                error: Error::FetchError(error.to_string()),
            })?;

            let response: Box<dyn SuccessResponse> = Box::new(TestResponse {
                url: url.to_string(),
                body,
                chunk_size,
                position: None,
                has_length,
                error_after,
                status: 0,
                redirected: false,
            });

            Ok(response)
        })
    }

    fn resolve_url(&self, url: &str) -> Result<Url, ParseError> {
        let mut base_url = Url::parse("file:///")?;

        // Make sure we have a trailing slash, so that joining a request url like 'data.txt'
        // gets appended, rather than replacing the last component.
        base_url.path_segments_mut().unwrap().push("");
        if let Ok(parsed_url) = base_url.join(url) {
            Ok(self.pre_process_url(parsed_url))
        } else {
            match Url::parse(url) {
                Ok(parsed_url) => Ok(self.pre_process_url(parsed_url)),
                Err(error) => Err(error),
            }
        }
    }

    fn spawn_future(&mut self, future: OwnedFuture<(), Error>) {
        self.spawner.spawn_local(future);
    }

    fn pre_process_url(&self, url: Url) -> Url {
        url
    }

    fn supports_secure_sockets(&self) -> bool {
        true
    }

    fn supports_datagram_sockets(&self) -> bool {
        true
    }

    fn bind_datagram_socket(
        &mut self,
        address: SocketAddr,
        handle: DatagramHandle,
        outgoing: Receiver<(SocketAddr, Vec<u8>)>,
        sender: Sender<SocketAction>,
    ) -> Option<SocketAddr> {
        let port = {
            let mut network = self.datagrams.borrow_mut();
            let port = match address.port() {
                0 => {
                    (FIRST_PICKED_PORT..=u16::MAX).find(|port| !network.bound.contains_key(port))?
                }
                port if network.bound.contains_key(&port) => return None,
                port => port,
            };
            network.bound.insert(port, (handle, sender));
            port
        };

        // All sockets on this network are local.
        let from = if address.ip().is_unspecified() {
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)
        } else {
            SocketAddr::new(address.ip(), port)
        };
        let datagrams = self.datagrams.clone();
        self.spawn_future(Box::pin(async move {
            while let Ok((to, data)) = outgoing.recv().await {
                let target = datagrams.borrow().bound.get(&to.port()).cloned();
                if let Some((handle, sender)) = target {
                    let _ = sender.try_send(SocketAction::Datagram(handle, from, data));
                }
            }
            // The socket was closed.
            datagrams.borrow_mut().bound.remove(&port);
            Ok(())
        }));

        Some(SocketAddr::new(address.ip(), port))
    }

    fn supports_server_sockets(&self) -> bool {
        true
    }

    fn bind_server_socket(
        &mut self,
        address: SocketAddr,
        handle: ServerHandle,
        start: Receiver<i32>,
        sender: Sender<SocketAction>,
    ) -> Option<SocketAddr> {
        let mut network = self.servers.borrow_mut();
        network.update();
        let port = match address.port() {
            0 => (FIRST_PICKED_PORT..=u16::MAX).find(|port| !network.bound.contains_key(port))?,
            port if network.bound.contains_key(&port) => return None,
            port => port,
        };
        let server = TestServerSocket {
            handle,
            start,
            listening: false,
            sender,
        };
        network.bound.insert(port, server);
        Some(SocketAddr::new(address.ip(), port))
    }

    fn datagram_route(&self, _remote: SocketAddr) -> Option<IpAddr> {
        Some(IpAddr::V4(Ipv4Addr::LOCALHOST))
    }

    fn connect_socket(
        &mut self,
        host: String,
        port: u16,
        _timeout: Duration,
        _secure: bool,
        handle: SocketHandle,
        receiver: Receiver<Vec<u8>>,
        sender: Sender<SocketAction>,
    ) {
        if let Some(log) = &self.log {
            log.avm_trace("Navigator::connect_socket");
            log.avm_trace(&format!("    Host: {host}; Port: {port}"));
        }

        // A listening socket bound by the movie takes priority over socket.json.
        let listener = {
            let mut network = self.servers.borrow_mut();
            network.update();
            let server = network
                .bound
                .get(&port)
                .filter(|server| server.listening)
                .map(|server| (server.handle, server.sender.clone()));
            if server.is_some() {
                network.connected += 1;
            }
            server.map(|server| (server, network.connected))
        };
        if let Some(((server_handle, server_sender), number)) = listener {
            let server = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
            let client = SocketAddr::new(
                IpAddr::V4(Ipv4Addr::LOCALHOST),
                FIRST_PICKED_PORT.wrapping_add(number),
            );
            let (to_client, from_server) = async_channel::unbounded();
            let (attach, attached) = async_channel::unbounded();
            let accepted = AcceptedSocket {
                local: server,
                remote: client,
                outgoing: to_client,
                attach,
            };
            let _ = server_sender.try_send(SocketAction::Accepted(server_handle, accepted));
            let _ = sender.try_send(SocketAction::Addresses(handle, client, server));
            let _ = sender.try_send(SocketAction::Connect(handle, ConnectionState::Connected));

            self.spawn_future(Box::pin(async move {
                // The player gives the server's end a handle once it made a `Socket` for it.
                let Ok(server_end) = attached.recv().await else {
                    return Ok(());
                };
                while let Ok(data) = receiver.recv().await {
                    let _ = server_sender.try_send(SocketAction::Data(server_end, data));
                }
                // The client closed the connection.
                let _ = server_sender.try_send(SocketAction::Close(server_end));
                Ok(())
            }));
            self.spawn_future(Box::pin(async move {
                while let Ok(data) = from_server.recv().await {
                    let _ = sender.try_send(SocketAction::Data(handle, data));
                }
                // The server closed the connection.
                let _ = sender.try_send(SocketAction::Close(handle));
                Ok(())
            }));
        } else if let Some(events) = self.socket_events.clone() {
            self.spawn_future(Box::pin(async move {
                sender
                    .try_send(SocketAction::Connect(handle, ConnectionState::Connected))
                    .expect("working channel send");

                for event in events {
                    match event {
                        SocketEvent::Disconnect => {
                            sender
                                .try_send(SocketAction::Close(handle))
                                .expect("working channel send");
                        }
                        SocketEvent::WaitForDisconnect => {
                            match receiver.recv().await {
                                Err(_) => break,
                                Ok(_) => panic!("Expected client to disconnect, data was sent instead"),
                            }
                        }
                        SocketEvent::Receive { expected } => {
                            match receiver.recv().await {
                                Ok(val) => {
                                    if expected != val {
                                        panic!("Received data did not match expected data\nExpected: {expected:?}\nActual: {val:?}");
                                    }
                                }
                                Err(_) => panic!("Expected client to send data, but connection was closed instead"),
                            }
                        }
                        SocketEvent::Send { payload } => {
                            sender.try_send(SocketAction::Data(handle, payload)).expect("working channel send");
                        }
                    }
                }

                Ok(())
            }));
        } else {
            // Nothing is listening on this port.
            let _ = sender.try_send(SocketAction::Connect(handle, ConnectionState::Failed));
        }
    }
}
